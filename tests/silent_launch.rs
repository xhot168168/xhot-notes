//! 启动时不能在程序坞里闪一下。
//!
//! GPUI 默认先登记成普通程序，等我们的代码运行时再改就晚了，所以要在启动之前说好。
//! 系统的程序对象只能在主线程用，所以不用默认的测试框架。

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    xhot_notes::ui::application().run(|_| {
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        let quiet = app.activationPolicy() == NSApplicationActivationPolicy::Accessory;
        if !quiet {
            eprintln!("启动时登记成了要进程序坞的程序");
        }
        // 不等 GPUI 走完退出流程，免得丢了结果。
        std::process::exit(i32::from(!quiet));
    });
}

#[cfg(not(target_os = "macos"))]
fn main() {}
