//! 刘海窗口布置好以后，按键还得能送到界面里。
//!
//! 换窗口样式时 AppKit 会让视图不再是第一响应者，窗口照样能拿到键盘，字却打不进去。
//! 系统的窗口只能在主线程用，所以不用默认的测试框架。

#[cfg(target_os = "macos")]
fn main() {
    use gpui::AppContext as _;
    use objc2::rc::Retained;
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

    xhot_notes::ui::application().run(|cx| {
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
            let (before, after) = window
                .update(cx, |_, window, _| {
                    let before = takes_keys(window);
                    Native::of(window).expect("拿不到系统窗口").prepare();
                    (before, takes_keys(window))
                })
                .unwrap();
            if !(before && after) {
                eprintln!("按键送不到界面里：布置前 {before}，布置后 {after}");
            }
            // 不等 GPUI 走完退出流程，免得丢了结果。
            std::process::exit(i32::from(!(before && after)));
        })
        .detach();
    });
}

#[cfg(not(target_os = "macos"))]
fn main() {}
