//! 屏幕顶部的刘海：窗口怎么放、什么时候展开、形状怎么变。不知道面板里装的是什么。

pub mod motion;
pub mod shape;
pub mod trigger;

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(windows, path = "windows.rs")]
pub mod platform;

/// 以下坐标都是逻辑像素，原点在所在屏幕的左上角。
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// 重启后仍能认出同一块屏。
    pub id: String,
    /// 给人看的名字。
    pub name: String,
    pub size: (f32, f32),
    /// 真刘海的宽高。
    pub notch: Option<(f32, f32)>,
    /// 主屏。
    pub primary: bool,
}

/// 没有真刘海时画的那个。
const DRAWN: (f32, f32) = if cfg!(windows) {
    (170., 26.)
} else {
    (190., 30.)
};

impl Screen {
    /// 收起时的刘海宽高。
    pub fn resting(&self) -> (f32, f32) {
        self.notch.unwrap_or(DRAWN)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cursor {
    /// 在哪块屏上，对应 [`Screen::id`]。
    pub screen: String,
    pub at: (f32, f32),
}

/// 窗口比面板多出来的一圈，放反向圆角和阴影：左右各这么宽，底部这么高。
pub const MARGIN: (f32, f32) = (36., 44.);

/// 对系统窗口的操作。界面代码只排队，由主循环在 GPUI 的更新之外执行：
/// 这些系统调用会当场回调 GPUI，在更新里调用会撞上它自己的借用。
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// 贴住这块屏的顶边居中，宽高如下。
    Place { screen: String, size: (f32, f32) },
    /// 鼠标是否穿过窗口。
    PassThrough(bool),
    /// 接收键盘输入，但不让原来的应用退到后台（Windows 做不到后半句）。
    TakeKeyboard,
    /// 把键盘还给原来的应用。
    ReturnKeyboard,
}
