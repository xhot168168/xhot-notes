//! 屏幕顶部的刘海：窗口怎么放、什么时候展开、形状怎么变。不知道面板里装的是什么。

pub mod cover;
pub mod hotkey;
pub mod motion;
pub mod shape;
pub mod state;
pub mod trigger;

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(windows, path = "windows.rs")]
pub mod platform;

use cover::Cover;
use gpui::Window;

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
    /// 顶部菜单栏占多高，最大化的窗口都在它下面。Windows 没有，自动隐藏时也是 0。
    pub menu_bar: f32,
    /// 主屏。
    pub primary: bool,
}

/// 没有真刘海时画的那个。有菜单栏时和它一样高，不用这里的高度。
pub const DRAWN: (f32, f32) = if cfg!(windows) {
    (170., 26.)
} else {
    (190., 30.)
};

#[derive(Clone, Debug, PartialEq)]
pub struct Cursor {
    /// 在哪块屏上，对应 [`Screen::id`]。
    pub screen: String,
    pub at: (f32, f32),
}

/// 鼠标此刻的样子。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mouse {
    pub at: Option<Cursor>,
    /// 左键或右键正按着。
    pub pressed: bool,
    /// 到现在为止一共按下过几次。隔一会儿才看一次鼠标，只看有没有按着会漏掉快速点击。
    pub clicks: u32,
    /// 正拖着文件。
    pub files: bool,
}

/// 窗口此刻的画面，每个像素依次是蓝绿红和不透明度。
pub struct Picture {
    /// 一行多少个像素。
    pub width: usize,
    pub pixels: Vec<u8>,
}

/// 从哪里得知外面的情况。演示和测试用脚本代替真的。
pub trait Eyes {
    fn mouse(&mut self) -> Mouse;
    fn screens(&mut self) -> Vec<Screen>;
    /// 这块屏幕顶部中央被什么窗口占着。
    fn cover(&mut self, screen: &Screen) -> Cover;
    /// 拍下自己的窗口，拍不到时没有。
    fn picture(&mut self, _: &Window) -> Option<Picture> {
        None
    }
    /// 演示时用户可能正在别处打字，不能真的把键盘拿走。
    fn may_take_keyboard(&self) -> bool {
        true
    }
}

/// 窗口比面板多出来的一圈，放反向圆角和阴影：左右各这么宽，底部这么高。
pub const MARGIN: (f32, f32) = (36., 44.);

/// 对系统窗口的操作。界面代码只排队，由主循环在 GPUI 的更新之外执行：
/// 这些系统调用会当场回调 GPUI，在更新里调用会撞上它自己的借用。
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// 贴住这块屏的顶边居中，宽高如下。已经在那里时什么也不做。
    Place { screen: String, size: (f32, f32) },
    /// 显示或整个撤走。透明窗口盖着全屏应用，会让它多耗电。
    Show(bool),
    /// 鼠标是否穿过窗口。
    PassThrough(bool),
    /// 接收键盘输入，但不让原来的应用退到后台（Windows 做不到后半句）。
    TakeKeyboard,
    /// 把键盘还给原来的应用。
    ReturnKeyboard,
}
