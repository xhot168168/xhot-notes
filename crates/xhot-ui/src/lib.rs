//! XHot 各个应用共用的界面：主题、涟漪、日月开关、小控件。
//!
//! 最初来自 XHot Todo。这里不认识任何具体应用。

/// 主修饰键组合：macOS 用 Cmd，其他系统用 Ctrl。
#[macro_export]
macro_rules! shortcut {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

pub mod icons;
pub mod lang;
pub mod menu;
pub mod ripple;
pub mod sprite;
pub mod sun_moon;
pub mod text_input;
pub mod theme;
pub mod widgets;

pub use lang::Lang;
pub use theme::{Accent, Appearance, Theme};

/// 界面字体，用系统自带的。
pub const FONT: &str = if cfg!(target_os = "macos") {
    "PingFang SC"
} else {
    "Microsoft YaHei UI"
};
