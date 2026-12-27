//! 弹系统的选文件夹窗口要先把自己切到前台，挑完把前台还给原来的程序。
//! 平时面板不切到前台也能打字，所以只有这里需要。

#[cfg(target_os = "macos")]
mod system {
    use objc2::rc::Retained;
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};

    pub struct Front(Option<Retained<NSRunningApplication>>);

    impl Front {
        pub fn now() -> Self {
            Self(NSWorkspace::sharedWorkspace().frontmostApplication())
        }

        pub fn restore(self) {
            if let Some(app) = self.0 {
                app.activateWithOptions(NSApplicationActivationOptions::empty());
            }
        }
    }
}

/// Windows 关掉窗口后会自己回到之前的程序。
#[cfg(windows)]
mod system {
    pub struct Front;

    impl Front {
        pub fn now() -> Self {
            Self
        }

        pub fn restore(self) {}
    }
}

pub use system::Front;
