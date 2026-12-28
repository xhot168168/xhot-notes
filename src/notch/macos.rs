//! macOS 的窗口操作。全部在主线程调用。

use gpui::Window;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{MainThreadMarker, ffi, sel};
use objc2_app_kit::{
    NSApplication, NSEvent, NSPasteboard, NSPasteboardNameDrag, NSPasteboardTypeFileURL, NSScreen,
    NSView, NSWindow, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGEventSource, CGEventSourceStateID,
    CGEventType, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo, CGRectNull, CGWindowImageOption,
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGColorSpaceDisplayP3,
};
use objc2_foundation::{
    NSArray, NSDictionary, NSNumber, NSPoint, NSRect, NSSize, NSString, ns_string,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::cover::{Cover, Front, Rect, judge};
use super::{Cursor, Mouse, Order, Picture, Screen};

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
        tell_input_methods_the_level();
        // 带标题栏样式的窗口会被系统压到菜单栏下面，换成无边框才能贴住屏幕顶边。
        // 换样式时系统会让视图不再接收按键，要还给它，不然拿到键盘也打不进字。
        let keys_go_to = self.0.firstResponder();
        self.0
            .setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
        self.0.makeFirstResponder(keys_go_to.as_deref());
        self.0.setHasShadow(false);
        // 默认的淡入淡出会让还键盘时的收走再放回闪约 0.15 秒。
        self.0.setAnimationBehavior(NSWindowAnimationBehavior::None);
        // 每个桌面和全屏应用上都在；打开调度中心时留在原处，不跟着缩小。
        self.0.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        self.0.setIgnoresMouseEvents(true);
    }

    pub fn carry_out(&self, order: &Order) {
        match order {
            Order::Place { screen, size } => {
                if let Some(screen) = screens_raw().into_iter().find(|raw| id(raw) == *screen) {
                    self.place(screen.frame(), *size);
                }
            }
            Order::Show(true) => self.0.orderFrontRegardless(),
            Order::Show(false) => self.0.orderOut(None),
            Order::PassThrough(pass) => self.0.setIgnoresMouseEvents(*pass),
            Order::TakeKeyboard => self.0.makeKeyWindow(),
            Order::ReturnKeyboard => {
                // 接住拖来的文件时，GPUI 会把整个应用换到前台。
                if let Some(thread) = MainThreadMarker::new() {
                    let app = NSApplication::sharedApplication(thread);
                    if app.isActive() {
                        app.deactivate();
                    }
                }
                if self.0.isKeyWindow() {
                    // 收走再放回来，系统会把键盘还给前台应用的窗口。
                    self.0.orderOut(None);
                    self.0.orderFrontRegardless();
                }
            }
        }
    }

    /// 只拍自己的窗口，不需要录屏权限。
    fn picture(&self) -> Option<Picture> {
        // 系统推荐的新接口没有录屏权限就不能用，拍自己也不行。
        #[allow(deprecated)]
        let image = objc2_core_graphics::CGWindowListCreateImage(
            // SAFETY: 系统的常量，一直有效。
            unsafe { CGRectNull },
            CGWindowListOption::OptionIncludingWindow,
            self.0.windowNumber().try_into().ok()?,
            CGWindowImageOption::BoundsIgnoreFraming | CGWindowImageOption::BestResolution,
        )?;
        let (width, height) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
        // GPUI 按 Display P3 上色，画面却是屏幕自己的颜色，要转回来。
        // SAFETY: 系统的常量，一直有效。
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceDisplayP3 }))?;
        let mut pixels = vec![0; width * height * 4];
        let layout = CGImageByteOrderInfo::Order32Little.0 | CGImageAlphaInfo::PremultipliedFirst.0;
        // SAFETY: 缓冲区正好装得下，画布在它之前释放。
        let canvas = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width,
                height,
                8,
                width * 4,
                Some(&space),
                layout,
            )
        }?;
        let area = NSRect::new(NSPoint::ZERO, NSSize::new(width as f64, height as f64));
        CGContext::draw_image(Some(&canvas), area, Some(&image));
        drop(canvas);
        Some(Picture { width, pixels })
    }

    fn place(&self, screen: NSRect, (width, height): (f32, f32)) {
        let size = NSSize::new(width.into(), height.into());
        // 取整，免得半个点的偏移让边缘发虚。
        let left = (screen.origin.x + (screen.size.width - size.width) / 2.).round();
        let bottom = screen.origin.y + screen.size.height - size.height;
        let frame = NSRect::new(NSPoint::new(left, bottom), size);
        if self.0.frame() != frame {
            self.0.setFrame_display(frame, true);
        }
    }
}

/// 让输入法的候选条显示在面板上面。
///
/// 输入法会问文字视图在第几层，GPUI 没有回答，候选条就放在第 20 层，被第 101 层的面板盖住。
fn tell_input_methods_the_level() {
    extern "C-unwind" fn level(view: &NSView, _: Sel) -> isize {
        view.window().map_or(0, |window| window.level())
    }

    if let Some(class) = AnyClass::get(c"GPUIView") {
        // SAFETY: 签名和 NSTextInputClient 的 windowLevel 一致。已经有这个方法时什么也不做。
        unsafe {
            let level =
                std::mem::transmute::<extern "C-unwind" fn(&NSView, Sel) -> isize, Imp>(level);
            let class = std::ptr::from_ref(class).cast_mut();
            ffi::class_addMethod(class, sel!(windowLevel), level, c"q@:".as_ptr());
        }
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

/// 真的鼠标、显示器和窗口。全都不需要额外的系统权限。
#[derive(Default)]
pub struct Eyes {
    pressed: bool,
    /// 上次没按着鼠标时，拖放剪贴板是第几版。按着的时候变了，说明正拖着东西。
    drags: isize,
}

impl super::Eyes for Eyes {
    fn mouse(&mut self) -> Mouse {
        let pressed = NSEvent::pressedMouseButtons() & 0b11 != 0;
        if self.pressed && !pressed {
            self.drags = drag_pasteboard().changeCount();
        }
        self.pressed = pressed;
        let count = |kind| {
            CGEventSource::counter_for_event_type(CGEventSourceStateID::CombinedSessionState, kind)
        };
        Mouse {
            at: cursor(),
            pressed,
            clicks: count(CGEventType::LeftMouseDown)
                .wrapping_add(count(CGEventType::RightMouseDown)),
            files: pressed && self.is_dragging_files(),
        }
    }

    fn screens(&mut self) -> Vec<Screen> {
        if !self.pressed {
            self.drags = drag_pasteboard().changeCount();
        }
        screens()
    }

    fn cover(&mut self, screen: &Screen) -> Cover {
        cover(screen).unwrap_or_default()
    }

    fn picture(&mut self, window: &Window) -> Option<Picture> {
        Native::of(window)?.picture()
    }
}

impl Eyes {
    fn is_dragging_files(&self) -> bool {
        let board = drag_pasteboard();
        board.changeCount() != self.drags
            && board.types().is_some_and(|types| {
                // SAFETY: 系统的常量，一直有效。
                types.containsObject(unsafe { NSPasteboardTypeFileURL })
            })
    }
}

/// 系统把拖动中的东西放在这里。
fn drag_pasteboard() -> Retained<NSPasteboard> {
    // SAFETY: 系统的常量，一直有效。
    NSPasteboard::pasteboardWithName(unsafe { NSPasteboardNameDrag })
}

fn cover(screen: &Screen) -> Option<Cover> {
    let screens = screens_raw();
    // 窗口列表的坐标从主屏左上角往下算，屏幕的从主屏左下角往上算。
    let base = screens.first()?.frame().size.height;
    let raw = screens.iter().find(|raw| id(raw) == screen.id)?;
    let flip = |frame: NSRect| Rect {
        left: frame.origin.x as f32,
        top: (base - frame.origin.y - frame.size.height) as f32,
        right: (frame.origin.x + frame.size.width) as f32,
        bottom: (base - frame.origin.y) as f32,
    };
    let list = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    )?;
    // SAFETY: CFArray 和 NSArray 可以直接互换，里面都是以字符串为键的字典。
    let list = unsafe { &*(&raw const *list).cast::<NSArray<NSDictionary<NSString, AnyObject>>>() };
    let windows = list.iter().filter_map(|window| {
        let number = |key: &NSString| window.objectForKey(key)?.downcast::<NSNumber>().ok();
        // 只看普通窗口，菜单栏、程序坞和各种悬浮层都不在第 0 层。
        if number(ns_string!("kCGWindowLayer"))?.as_i64() != 0
            || number(ns_string!("kCGWindowAlpha"))?.as_f64() == 0.
        {
            return None;
        }
        let bounds = window.objectForKey(ns_string!("kCGWindowBounds"))?;
        let bounds = bounds.downcast::<NSDictionary>().ok()?;
        let side = |key: &NSString| {
            let side = bounds.objectForKey(key)?.downcast::<NSNumber>().ok()?;
            Some(side.as_f64() as f32)
        };
        let (left, top) = (side(ns_string!("X"))?, side(ns_string!("Y"))?);
        Some(Front {
            area: Rect {
                left,
                top,
                right: left + side(ns_string!("Width"))?,
                bottom: top + side(ns_string!("Height"))?,
            },
            zoomed: false,
        })
    });
    Some(judge(
        flip(raw.frame()),
        flip(raw.visibleFrame()),
        1.,
        windows,
    ))
}

pub fn screens() -> Vec<Screen> {
    let screens = screens_raw();
    let describe = |(index, screen): (usize, &Retained<NSScreen>)| {
        let (frame, visible) = (screen.frame(), screen.visibleFrame());
        let size = frame.size;
        let menu_bar = (frame.origin.y + size.height) - (visible.origin.y + visible.size.height);
        let top = screen.safeAreaInsets().top;
        let sides =
            screen.auxiliaryTopLeftArea().size.width + screen.auxiliaryTopRightArea().size.width;
        let has_notch = top > 0. && sides > 0. && sides < size.width;
        Screen {
            id: id(screen),
            name: screen.localizedName().to_string(),
            size: (size.width as f32, size.height as f32),
            notch: has_notch.then_some(((size.width - sides) as f32, top as f32)),
            menu_bar: menu_bar.max(0.) as f32,
            // 系统把主屏排在第一个。
            primary: index == 0,
        }
    };
    screens.iter().enumerate().map(describe).collect()
}

fn cursor() -> Option<Cursor> {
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
