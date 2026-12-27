//! macOS 的窗口操作。全部在主线程调用。

use gpui::Window;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSScreen, NSView, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSNumber, NSPoint, NSRect, NSSize, ns_string};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::{Cursor, Order, Screen};

pub struct Native(Retained<NSWindow>);

impl Native {
    pub fn of(window: &Window) -> Option<Self> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return None;
        };
        // SAFETY: 句柄来自仍打开着的窗口，GPUI 只在主线程调用界面代码。
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        view.window().map(Self)
    }

    /// 建好窗口后调用一次。
    pub fn prepare(&self) {
        // 带标题栏样式的窗口会被系统压到菜单栏下面，换成无边框才能贴住屏幕顶边。
        self.0
            .setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
        self.0.setHasShadow(false);
        self.0.setIgnoresMouseEvents(true);
    }

    pub fn carry_out(&self, order: &Order) {
        match order {
            Order::Place { screen, size } => {
                if let Some(screen) = screens_raw().into_iter().find(|raw| id(raw) == *screen) {
                    self.place(screen.frame(), *size);
                }
            }
            Order::PassThrough(pass) => self.0.setIgnoresMouseEvents(*pass),
            Order::TakeKeyboard => self.0.makeKeyWindow(),
            Order::ReturnKeyboard => {
                if self.0.isKeyWindow() {
                    // 收走再放回来，系统会把键盘还给前台应用的窗口。
                    self.0.orderOut(None);
                    self.0.orderFrontRegardless();
                }
            }
        }
    }

    fn place(&self, screen: NSRect, (width, height): (f32, f32)) {
        let size = NSSize::new(width.into(), height.into());
        // 取整，免得半个点的偏移让边缘发虚。
        let left = (screen.origin.x + (screen.size.width - size.width) / 2.).round();
        let bottom = screen.origin.y + screen.size.height - size.height;
        self.0
            .setFrame_display(NSRect::new(NSPoint::new(left, bottom), size), true);
    }
}

fn screens_raw() -> Vec<Retained<NSScreen>> {
    MainThreadMarker::new().map_or_else(Vec::new, |marker| NSScreen::screens(marker).to_vec())
}

fn id(screen: &NSScreen) -> String {
    let number = screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"))
        .and_then(|number| number.downcast::<NSNumber>().ok());
    // 编号换个接口可能会变，配上名字更稳。
    let number = number.map_or(0, |number| number.as_u32());
    format!("{} #{number}", screen.localizedName())
}

pub fn screens() -> Vec<Screen> {
    let screens = screens_raw();
    let describe = |(index, screen): (usize, &Retained<NSScreen>)| {
        let size = screen.frame().size;
        let top = screen.safeAreaInsets().top;
        let sides =
            screen.auxiliaryTopLeftArea().size.width + screen.auxiliaryTopRightArea().size.width;
        let has_notch = top > 0. && sides > 0. && sides < size.width;
        Screen {
            id: id(screen),
            name: screen.localizedName().to_string(),
            size: (size.width as f32, size.height as f32),
            notch: has_notch.then_some(((size.width - sides) as f32, top as f32)),
            // 系统把主屏排在第一个。
            primary: index == 0,
        }
    };
    screens.iter().enumerate().map(describe).collect()
}

pub fn cursor() -> Option<Cursor> {
    let mouse = NSEvent::mouseLocation();
    // 顶边那一行的纵坐标正好等于上沿，也算在屏幕里。
    let screen = screens_raw().into_iter().find(|screen| {
        let frame = screen.frame();
        (frame.origin.x..frame.origin.x + frame.size.width).contains(&mouse.x)
            && mouse.y > frame.origin.y
            && mouse.y <= frame.origin.y + frame.size.height
    })?;
    let frame = screen.frame();
    Some(Cursor {
        screen: id(&screen),
        at: (
            (mouse.x - frame.origin.x) as f32,
            (frame.origin.y + frame.size.height - mouse.y) as f32,
        ),
    })
}

/// 鼠标左键或右键此刻是否按着。
pub fn is_pressed() -> bool {
    NSEvent::pressedMouseButtons() & 0b11 != 0
}
