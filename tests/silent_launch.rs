//! 启动时不能在程序坞里闪一下，也不能因此开不了窗口。
//!
//! GPUI 默认先登记成普通程序，等我们的代码运行时再改就晚了，所以要在启动之前说好。
//! 系统的程序对象只能在主线程用，所以不用默认的测试框架。

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    xhot_notes::ui::application().run(|cx| {
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        let quiet = app.activationPolicy() == NSApplicationActivationPolicy::Accessory;
        if !quiet {
            eprintln!("启动时登记成了要进程序坞的程序");
            std::process::exit(1);
        }
        open_a_window(cx);
    });
}

#[cfg(windows)]
fn main() {
    xhot_notes::ui::application().run(open_a_window);
}

#[cfg(not(any(target_os = "macos", windows)))]
fn main() {}

/// 开一个不显示的窗口，然后带着结果退出。
#[cfg(any(target_os = "macos", windows))]
fn open_a_window(cx: &mut gpui::App) {
    use gpui::AppContext as _;

    let options = gpui::WindowOptions {
        show: false,
        focus: false,
        ..Default::default()
    };
    let opened = cx.open_window(options, |_, cx| cx.new(|_| gpui::Empty));
    cx.spawn(async move |_| {
        let result = opened.await;
        if let Err(error) = &result {
            eprintln!("开不了窗口：{error}");
        }
        // 不等 GPUI 走完退出流程，免得丢了结果。
        std::process::exit(i32::from(result.is_err()));
    })
    .detach();
}
