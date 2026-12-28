//! 界面：开窗口、主循环和快捷键。面板本身在 [`shell`]，其余每个文件是面板的一部分。

mod all_notes;
#[cfg(windows)]
mod drag_out;
mod footer;
mod genie;
mod headline;
mod keys;
pub mod mascot;
mod peek;
mod picker;
mod puff;
mod settings_page;
mod shelf;
mod shell;
mod swipe;
pub mod tabs;
#[cfg(test)]
mod tests;
mod toast;
mod writing;

use std::path::PathBuf;

use futures::StreamExt as _;
use futures::channel::mpsc;
use futures::future::{self, Either};
use gpui::{
    App, Application, KeyBinding, Menu, MenuItem, OsAction, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, actions, bounds, point, prelude::*, px, size,
};
use xhot_ui::{Lang, shortcut, text_input};

pub use self::shell::{Page, Shell};
use crate::i18n::texts;
use crate::notch::Eyes;
use crate::notch::platform::{self, Native};
use crate::notch::state::Notch;
use crate::settings::Settings;
use crate::tray;

const APP_NAME: &str = "XHot Notes";

actions!(
    xhot_notes,
    [
        Quit,
        Dismiss,
        NewNote,
        CloseNote,
        NextTab,
        PreviousTab,
        AllNotesKey,
        OpenSettings,
    ]
);

pub struct Folders {
    pub notes: PathBuf,
    pub state: PathBuf,
}

pub fn real_mouse() -> Box<dyn Eyes> {
    Box::new(platform::Eyes::default())
}

/// 主循环平时隔一会儿才看一次外面，这些事不能等。
enum Call {
    /// 有命令要马上执行。
    Now,
    Toggle,
    Tray(tray::Event),
}

fn bind_keys(cx: &mut App) {
    text_input::bind_keys(cx);
    xhot_editor::bind_keys(cx);
    all_notes::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new(shortcut!("q"), Quit, None),
        KeyBinding::new("escape", Dismiss, Some("Shell")),
        KeyBinding::new(shortcut!("n"), NewNote, Some("Shell")),
        KeyBinding::new(shortcut!("w"), CloseNote, Some("Shell")),
        KeyBinding::new(shortcut!("p"), AllNotesKey, Some("Shell")),
        KeyBinding::new(shortcut!(","), OpenSettings, Some("Shell")),
        KeyBinding::new("ctrl-tab", NextTab, Some("Shell")),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, Some("Shell")),
    ]);
}

/// 程序本身，还没有启动。在 macOS 上不进程序坞，也不出现在切换列表里。
///
/// 要在启动前就说好：GPUI 默认先登记成普通程序，启动后再改，程序坞里会闪一下。
/// 「无界面」只在 macOS 上是这个意思，照样能开窗口；Windows 上是真的开不了窗口，不能用。
/// 那边靠窗口样式不上任务栏。
pub fn application() -> Application {
    #[cfg(target_os = "macos")]
    register_with_input_methods();
    let app = gpui_platform::application();
    #[cfg(target_os = "macos")]
    let app = app.with_windowing(gpui::WindowingRequest::Headless);
    app
}

/// 先建好系统的程序对象，再让 GPUI 读键盘布局。
///
/// GPUI 是反过来的，系统会因此认为这个程序不用输入法，要等它换到前台才改正。
/// 刘海窗口从不把程序换到前台，就一直切不到中文，只能打出字母。
#[cfg(target_os = "macos")]
fn register_with_input_methods() {
    use objc2::runtime::{AnyClass, AnyObject};

    // 必须是 GPUI 自己的子类：程序对象只建一次，它之后要往里面存东西。
    if let Some(class) = AnyClass::get(c"GPUIApplication") {
        // SAFETY: 这是 NSApplication 的子类，程序刚启动，在主线程。
        let _: *mut AnyObject = unsafe { objc2::msg_send![class, sharedApplication] };
    }
}

/// 打开刘海窗口。
pub fn open(folders: Folders, eyes: Box<dyn Eyes>, cx: &mut App) {
    bind_keys(cx);
    cx.on_action(|_: &Quit, cx| cx.quit());

    let settings = Settings::load(&folders.state);
    let area = Notch::window_size(&settings);
    let (calls, mut called) = mpsc::unbounded();
    let options = WindowOptions {
        kind: WindowKind::PopUp,
        titlebar: None,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        // 悬停展开时键盘还在别的应用，GPUI 默认会把这样的窗口降到每秒 30 帧。
        inactive_frame_interval: None,
        window_bounds: Some(WindowBounds::Windowed(bounds(
            point(px(0.), px(0.)),
            size(px(area.0), px(area.1)),
        ))),
        ..Default::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        cx.new(|cx| Shell::new(folders, settings, eyes, calls, window, cx))
    });
    cx.spawn(async move |cx| {
        let window = match opened.await {
            Ok(window) => window,
            Err(error) => {
                eprintln!("打不开窗口：{error}");
                cx.update(|cx| cx.quit());
                return;
            }
        };
        let native = window.update(cx, |shell, window, _| {
            shell.add_tray();
            Native::of(window)
        });
        let Ok(Some(native)) = native else {
            eprintln!("拿不到系统窗口");
            cx.update(|cx| cx.quit());
            return;
        };
        native.prepare();
        loop {
            let step = window.update(cx, |shell, window, cx| shell.watch(window, cx));
            let Ok((pause, orders)) = step else { break };
            for order in &orders {
                native.carry_out(order);
            }
            let timer = cx.background_executor().timer(pause);
            if let Either::Right((Some(call), _)) = future::select(timer, called.next()).await {
                let _ = window.update(cx, |shell, window, cx| shell.answer(call, window, cx));
            }
        }
    })
    .detach();
}

/// macOS 的系统菜单；没有它，复制粘贴等系统快捷键在菜单里找不到。
fn set_menus(lang: Lang, cx: &App) {
    let texts = texts(lang);
    cx.set_menus([
        Menu::new(APP_NAME).items([MenuItem::action(texts.quit, Quit)]),
        Menu::new(texts.edit).items([
            MenuItem::os_action(texts.cut, text_input::Cut, OsAction::Cut),
            MenuItem::os_action(texts.copy, text_input::Copy, OsAction::Copy),
            MenuItem::os_action(texts.paste, text_input::Paste, OsAction::Paste),
            MenuItem::os_action(texts.select_all, text_input::SelectAll, OsAction::SelectAll),
        ]),
    ]);
}
