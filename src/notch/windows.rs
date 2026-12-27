//! Windows 的窗口操作。系统接口用的是物理像素，这里换算成逻辑像素。

use std::cell::Cell;
use std::mem::{size_of, zeroed};

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MONITORINFOEXW, MonitorFromPoint,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, HWND_TOPMOST,
    IsWindow, LWA_ALPHA, MONITORINFOF_PRIMARY, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetForegroundWindow, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos,
    WS_EX_LAYERED, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

use super::{Cursor, Order, Screen};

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
            Order::PassThrough(pass) => self.pass_through(*pass),
            // SAFETY: 句柄来自仍打开着的窗口；别的程序的窗口先确认还在。
            Order::TakeKeyboard => unsafe {
                let front = GetForegroundWindow();
                if front != self.window {
                    self.previous.set(front);
                    SetForegroundWindow(self.window);
                }
            },
            Order::ReturnKeyboard => unsafe {
                let previous = self.previous.replace(std::ptr::null_mut());
                if GetForegroundWindow() == self.window && IsWindow(previous) != 0 {
                    SetForegroundWindow(previous);
                }
            },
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
        // SAFETY: 句柄来自仍打开着的窗口。
        unsafe {
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                left.round() as i32,
                area.top,
                width.round() as i32,
                height.round() as i32,
                SWP_NOACTIVATE,
            );
        }
    }
}

struct Monitor {
    id: String,
    area: RECT,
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
            primary: monitor.primary,
        }
    };
    monitors().into_iter().enumerate().map(describe).collect()
}

pub fn cursor() -> Option<Cursor> {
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

/// 鼠标左键或右键此刻是否按着。左右手习惯不影响：两个键都看。
pub fn is_pressed() -> bool {
    // SAFETY: 只读取按键状态。
    unsafe { [VK_LBUTTON, VK_RBUTTON].map(|key| GetAsyncKeyState(key as i32) < 0) }.contains(&true)
}
