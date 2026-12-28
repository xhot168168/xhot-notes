//! 刘海窗口布置好以后，按键还得能送到界面里。
//!
//! 换窗口样式时 AppKit 会让视图不再是第一响应者，窗口照样能拿到键盘，字却打不进去。
//! 系统的程序对象建得比 GPUI 读键盘布局晚，就用不了输入法，只能打出字母。
//! 系统的窗口只能在主线程用，所以不用默认的测试框架。

#[cfg(target_os = "macos")]
fn main() {
    use std::sync::atomic::Ordering::Relaxed;

    use gpui::AppContext as _;
    use objc2::rc::Retained;
    use objc2::runtime::NSObjectProtocol;
    use objc2::{msg_send, sel};
    use objc2_app_kit::{NSView, NSWindow};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use xhot_notes::notch::platform::Native;

    fn view_of(window: &gpui::Window) -> &NSView {
        let handle = HasWindowHandle::window_handle(window).unwrap().as_raw();
        let RawWindowHandle::AppKit(handle) = handle else {
            panic!("不是 macOS 的窗口");
        };
        // SAFETY: 句柄来自仍打开着的窗口，这里是主线程。
        unsafe { handle.ns_view.cast::<NSView>().as_ref() }
    }

    fn takes_keys(window: &gpui::Window) -> bool {
        let view = view_of(window);
        let native: Retained<NSWindow> = view.window().unwrap();
        native
            .firstResponder()
            .is_some_and(|first| std::ptr::addr_eq(&raw const *first, &raw const *view))
    }

    /// 输入法照这个决定候选条放在第几层，答不上来就会被面板盖住。
    fn tells_its_level(window: &gpui::Window) -> bool {
        let view = view_of(window);
        if !view.respondsToSelector(sel!(windowLevel)) {
            return false;
        }
        // SAFETY: 刚确认有这个方法，它没有参数，返回整数。
        let level: isize = unsafe { msg_send![view, windowLevel] };
        level == view.window().unwrap().level()
    }

    let app = xhot_notes::ui::application();
    if !early::READ_AFTER_APP.load(Relaxed) {
        eprintln!("读键盘布局时还没有程序对象，会用不了输入法");
        std::process::exit(1);
    }

    app.run(|cx| {
        let options = gpui::WindowOptions {
            kind: gpui::WindowKind::PopUp,
            titlebar: None,
            show: false,
            focus: false,
            ..Default::default()
        };
        let opened = cx.open_window(options, |_, cx| cx.new(|_| gpui::Empty));
        cx.spawn(async move |cx| {
            let window = opened.await.expect("开不了窗口");
            let (before, after, level) = window
                .update(cx, |_, window, _| {
                    let before = takes_keys(window);
                    Native::of(window).expect("拿不到系统窗口").prepare();
                    (before, takes_keys(window), tells_its_level(window))
                })
                .unwrap();
            if !(before && after) {
                eprintln!("按键送不到界面里：布置前 {before}，布置后 {after}");
            }
            if !level {
                eprintln!("输入法问不到窗口在第几层，候选条会被盖住");
            }
            // 不等 GPUI 走完退出流程，免得丢了结果。
            std::process::exit(i32::from(!(before && after && level)));
        })
        .detach();
    });
}

/// 顶替系统的同名函数，记下 GPUI 第一次读键盘布局时程序对象建好了没有，再照常去读。
#[cfg(target_os = "macos")]
mod early {
    use std::ffi::c_void;
    use std::sync::Once;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

    pub static READ_AFTER_APP: AtomicBool = AtomicBool::new(false);
    static FIRST: Once = Once::new();

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        static NSApp: *const c_void;
    }

    #[unsafe(no_mangle)]
    extern "C" fn TISCopyCurrentKeyboardLayoutInputSource() -> *const c_void {
        // SAFETY: 系统的全局变量，只在主线程读写。
        FIRST.call_once(|| READ_AFTER_APP.store(!unsafe { NSApp }.is_null(), Relaxed));
        let name = c"TISCopyCurrentKeyboardLayoutInputSource".as_ptr();
        // SAFETY: 找到的是系统里的同名函数，没有参数，返回一个指针。
        unsafe {
            let real = libc::dlsym(libc::RTLD_NEXT, name);
            assert!(!real.is_null());
            std::mem::transmute::<*mut c_void, extern "C" fn() -> *const c_void>(real)()
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}
