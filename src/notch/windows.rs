//! Windows 的窗口操作。系统接口用的是物理像素，这里换算成逻辑像素。

use std::cell::Cell;
use std::mem::{size_of, zeroed};

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MONITORINFOEXW, MonitorFromPoint,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, LWA_ALPHA, MONITORINFOF_PRIMARY, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP, WS_THICKFRAME, WS_VISIBLE,
};

use super::cover::{Cover, Front, Rect, judge};
use super::{Cursor, Mouse, Order, Screen};

pub struct Native {
    window: HWND,
    /// 拿走键盘之前在前台的窗口。
    previous: Cell<HWND>,
}

impl Native {
    pub fn of(window: &Window) -> Option<Self> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        Some(Self {
            window: handle.hwnd.get() as HWND,
            previous: Cell::new(std::ptr::null_mut()),
        })
    }

    /// 建好窗口后调用一次。
    pub fn prepare(&self) {
        // SAFETY: 句柄来自仍打开着的窗口。
        unsafe {
            SetWindowLongPtrW(self.window, GWL_STYLE, (WS_POPUP | WS_VISIBLE) as isize);
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED;
            SetWindowPos(self.window, HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
        self.pass_through(true);
    }

    pub fn carry_out(&self, order: &Order) {
        match order {
            Order::Place { screen, size } => {
                if let Some(monitor) = monitors().into_iter().find(|m| m.id == *screen) {
                    self.place(&monitor, *size);
                }
            }
            // SAFETY: 句柄来自仍打开着的窗口。
            Order::Show(show) => unsafe {
                ShowWindow(self.window, if *show { SW_SHOWNOACTIVATE } else { SW_HIDE });
            },
            Order::PassThrough(pass) => {
                // 点进面板时系统会先把它换到前台，到那时再记就晚了。
                self.remember_front();
                self.pass_through(*pass);
            }
            Order::TakeKeyboard => {
                self.remember_front();
                // SAFETY: 句柄来自仍打开着的窗口。
                unsafe { SetForegroundWindow(self.window) };
            }
            // SAFETY: 句柄来自仍打开着的窗口；别的程序的窗口先确认还在。
            Order::ReturnKeyboard => unsafe {
                let previous = self.previous.replace(std::ptr::null_mut());
                if GetForegroundWindow() == self.window && IsWindow(previous) != 0 {
                    SetForegroundWindow(previous);
                }
            },
        }
    }

    fn remember_front(&self) {
        // SAFETY: 只读取前台是哪个窗口。
        let front = unsafe { GetForegroundWindow() };
        if front != self.window {
            self.previous.set(front);
        }
    }

    /// 穿透需要「分层」样式配合，否则点击只会落到同一个程序的窗口上。
    fn pass_through(&self, pass: bool) {
        // SAFETY: 句柄来自仍打开着的窗口。
        unsafe {
            let style = GetWindowLongPtrW(self.window, GWL_EXSTYLE);
            let both = (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
            let wanted = if pass { style | both } else { style & !both };
            if wanted != style {
                SetWindowLongPtrW(self.window, GWL_EXSTYLE, wanted);
                if pass {
                    SetLayeredWindowAttributes(self.window, 0, 255, LWA_ALPHA);
                }
            }
        }
    }

    fn place(&self, monitor: &Monitor, (width, height): (f32, f32)) {
        let area = monitor.area;
        let (width, height) = (width * monitor.scale, height * monitor.scale);
        let left = area.left as f32 + ((area.right - area.left) as f32 - width) / 2.;
        let (left, top) = (left.round() as i32, area.top);
        let (width, height) = (width.round() as i32, height.round() as i32);
        let wanted = (left, top, left + width, top + height);
        // 换到缩放不同的屏幕时，系统会当场按新缩放再改一次大小，所以可能要摆两次。
        for _ in 0..2 {
            // SAFETY: 句柄来自仍打开着的窗口。
            unsafe {
                let mut now: RECT = zeroed();
                GetWindowRect(self.window, &raw mut now);
                if (now.left, now.top, now.right, now.bottom) == wanted {
                    return;
                }
                SetWindowPos(
                    self.window,
                    HWND_TOPMOST,
                    left,
                    top,
                    width,
                    height,
                    SWP_NOACTIVATE,
                );
            }
        }
    }
}

struct Monitor {
    id: String,
    area: RECT,
    /// 除去任务栏。
    work: RECT,
    scale: f32,
    primary: bool,
}

fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        list: LPARAM,
    ) -> i32 {
        // SAFETY: 指针来自下面同步的调用，枚举结束前一直有效。
        unsafe { (*(list as *mut Vec<HMONITOR>)).push(monitor) };
        1
    }
    let mut handles: Vec<HMONITOR> = Vec::new();
    // SAFETY: 回调只在这次调用期间使用 `handles`。
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(collect),
            (&raw mut handles) as LPARAM,
        );
    }
    handles.into_iter().filter_map(describe).collect()
}

fn describe(handle: HMONITOR) -> Option<Monitor> {
    // SAFETY: 结构按系统要求填好大小，其余清零。
    unsafe {
        let mut info: MONITORINFOEXW = zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(handle, (&raw mut info).cast::<MONITORINFO>()) == 0 {
            return None;
        }
        let (mut dpi, mut same) = (96, 96);
        GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &raw mut dpi, &raw mut same);
        let name = info.szDevice;
        let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
        Some(Monitor {
            id: String::from_utf16_lossy(&name[..end]),
            area: info.monitorInfo.rcMonitor,
            work: info.monitorInfo.rcWork,
            scale: dpi as f32 / 96.,
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        })
    }
}

pub fn screens() -> Vec<Screen> {
    let describe = |(index, monitor): (usize, Monitor)| {
        let area = monitor.area;
        let logical = |length: i32| length as f32 / monitor.scale;
        Screen {
            name: format!(
                "{} · {}×{}",
                index + 1,
                area.right - area.left,
                area.bottom - area.top
            ),
            size: (
                logical(area.right - area.left),
                logical(area.bottom - area.top),
            ),
            id: monitor.id,
            notch: None,
            menu_bar: 0.,
            primary: monitor.primary,
        }
    };
    monitors().into_iter().enumerate().map(describe).collect()
}

fn cursor() -> Option<Cursor> {
    // SAFETY: 只写入传进去的结构。
    let (mouse, monitor) = unsafe {
        let mut mouse: POINT = zeroed();
        if GetCursorPos(&raw mut mouse) == 0 {
            return None;
        }
        (mouse, MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST))
    };
    let monitor = describe(monitor)?;
    let logical = |length: i32| length as f32 / monitor.scale;
    Some(Cursor {
        at: (
            logical(mouse.x - monitor.area.left),
            logical(mouse.y - monitor.area.top),
        ),
        screen: monitor.id,
    })
}

/// 真的鼠标、显示器和窗口。
#[derive(Default)]
pub struct Eyes {
    pressed: bool,
    clicks: u32,
}

impl super::Eyes for Eyes {
    fn mouse(&mut self) -> Mouse {
        // 左右手习惯不影响：两个键都看。
        // SAFETY: 只读取按键状态。
        let keys = unsafe { [VK_LBUTTON, VK_RBUTTON].map(|key| GetAsyncKeyState(key as i32)) };
        let pressed = keys.iter().any(|key| *key < 0);
        // 最低位表示上次查看之后按下过，但可能被别的程序先读走，所以也看是不是刚按下。
        let tapped = keys.iter().any(|key| key & 1 != 0);
        if tapped || pressed && !self.pressed {
            self.clicks = self.clicks.wrapping_add(1);
        }
        self.pressed = pressed;
        Mouse {
            at: cursor(),
            pressed,
            clicks: self.clicks,
            // 系统不告诉旁人在拖什么，等拖到窗口上由 GPUI 认出来。
            files: false,
        }
    }

    fn screens(&mut self) -> Vec<Screen> {
        screens()
    }

    fn cover(&mut self, screen: &Screen) -> Cover {
        let monitor = monitors().into_iter().find(|m| m.id == screen.id);
        monitor.map_or(Cover::Clear, |monitor| {
            judge(
                rect(monitor.area),
                rect(monitor.work),
                monitor.scale,
                windows().into_iter().filter_map(front),
            )
        })
    }
}

fn rect(area: RECT) -> Rect {
    Rect {
        left: area.left as f32,
        top: area.top as f32,
        right: area.right as f32,
        bottom: area.bottom as f32,
    }
}

/// 所有顶层窗口，从最前面的排起。
fn windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> i32 {
        // SAFETY: 指针来自下面同步的调用，枚举结束前一直有效。
        unsafe { (*(list as *mut Vec<HWND>)).push(window) };
        1
    }
    let mut list: Vec<HWND> = Vec::new();
    // SAFETY: 回调只在这次调用期间使用 `list`。
    unsafe { EnumWindows(Some(collect), (&raw mut list) as LPARAM) };
    list
}

/// 看得见的普通窗口；自己的、悬浮层和桌面都不算。
fn front(window: HWND) -> Option<Front> {
    // SAFETY: 只读取窗口信息，窗口中途关掉时各调用会返回失败。
    unsafe {
        if IsWindowVisible(window) == 0 || IsIconic(window) != 0 {
            return None;
        }
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        if style & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 {
            return None;
        }
        let mut process = 0;
        GetWindowThreadProcessId(window, &raw mut process);
        if process == GetCurrentProcessId() {
            return None;
        }
        // 别的虚拟桌面上的、挂起的商店应用，系统说可见，其实藏着。
        let mut cloaked = 0u32;
        let size = size_of::<u32>() as u32;
        let kind = DWMWA_CLOAKED as u32;
        DwmGetWindowAttribute(window, kind, (&raw mut cloaked).cast(), size);
        if cloaked != 0 {
            return None;
        }
        // 桌面本身也是盖满屏幕的窗口。
        let mut class = [0u16; 32];
        let length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);
        if class == "Progman" || class == "WorkerW" {
            return None;
        }
        // 普通的窗口矩形含看不见的边框，优先用实际画出来的范围。
        let mut area: RECT = zeroed();
        let size = size_of::<RECT>() as u32;
        let kind = DWMWA_EXTENDED_FRAME_BOUNDS as u32;
        if DwmGetWindowAttribute(window, kind, (&raw mut area).cast(), size) < 0
            && GetWindowRect(window, &raw mut area) == 0
        {
            return None;
        }
        // 浏览器从最大化进全屏时，「最大化」的标记可能还在，但边框已经去掉。
        let framed = GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_THICKFRAME != 0;
        Some(Front {
            area: rect(area),
            zoomed: framed && IsZoomed(window) != 0,
        })
    }
}
