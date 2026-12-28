//! 用脚本代替真鼠标，把刘海完整演一遍，不影响正在用电脑的人。
//!
//!     cargo run --release --example demo -- <屏幕名片段> [keyboard]
//!
//! 环境变量 `XHOT_NOTES_DEMO` 换一段：不设是刘海的唤起规则，`panel` 是面板里的各个页面，
//! `small` 是小号面板，`peek` 是探头，`genie` 是神奇效果，`shelf` 是暂存架，`undo` 是删除后的倒计时，`save`、`save-small`、
//! `save-shelf`、`save-undo` 是存好后冒出的「已保存」，`memory`、`rest` 和
//! `typing` 用来量内存，`readme` 和 `readme-en` 是 README 配图用的中英文深色画面。
//!
//! 到了值得看的时刻打印「看 名字」，配合截图脚本用；环境变量 `XHOT_NOTES_SHOTS` 设成一个目录，就把那一刻的
//! 窗口存成「名字.png」。数据放在临时目录。
//! 默认不真的拿走键盘；加上 `keyboard` 才拿，自动构建的机器上总是拿。

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AsyncApp, Context, ExternalPaths, FileDropEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent,
    TouchPhase, Window, WindowHandle, point, prelude::*, px,
};
use xhot_notes::notch::cover::Cover;
use xhot_notes::notch::{Cursor, Eyes, MARGIN, Mouse, Picture, Screen, platform};
use xhot_notes::notes::NoteId;
use xhot_notes::settings::{PanelSize, Settings, Summon};
use xhot_notes::ui::tabs::TabEvent;
use xhot_notes::ui::{self, Page, Shell};
use xhot_ui::{Accent, Appearance, Lang, shortcut};

/// 坐标从屏幕顶边中点算起。
enum Do {
    Move(f32, f32),
    /// 按下又马上松开，快到看鼠标时已经松了。
    Click(f32, f32),
    DragFiles(f32, f32),
    Drop,
    Cover(Cover),
    /// 相当于按快捷键。
    Toggle,
    Set(fn(&mut Settings)),
    /// 以下都由程序内部派发，不碰真的键盘和鼠标。
    Go(Page),
    Keys(&'static str),
    Type(&'static str),
    /// 一个字一个字地写，每个字隔几秒。
    Write(&'static str, f32),
    /// 点面板里的一处，从面板左上角算起。
    Press(f32, f32),
    /// 触控板在正文上滑一段，不松手。
    Swipe(f32, f32),
    LetGo,
    /// 新建一篇空的再删掉。只删空笔记：它没有文件，不会动到真的废纸篓。
    DeleteBlank,
    /// 在页面里竖着滚。
    ScrollBy(f32),
    /// 像别的程序那样删掉文件，路径相对笔记目录。
    RemoveFile(&'static str),
    /// 从别处拖着示例文件到面板上，由程序内部派发。
    CarryIn,
    LetFilesGo,
    /// 笔记目录可不可写。
    Writable(bool),
    /// 拔掉演示用的屏幕；只有一块屏时没有效果。
    Unplug,
    Plug,
    /// 当作没有菜单栏，macOS 上也能看到细边。
    HideMenuBar,
    ShowMenuBar,
    /// 只为了在这一刻看一眼。
    Look,
}
use Do::*;

const SHOT: Duration = Duration::from_millis(350);
/// 做什么、等几秒、那一刻叫什么。
type Script = &'static [(Do, f32, &'static str)];

const NOTCH: Script = &[
    (Move(0., 500.), 0.9, "收着"),
    (Move(0., 10.), 0.7, "悬停展开"),
    (Move(0., 700.), 0.8, "移开后收回"),
    (DragFiles(0., 60.), 0.7, "拖着文件靠近"),
    (Drop, 0., ""),
    (Move(0., 700.), 0.7, ""),
    (Set(|s| s.summon = Summon::Click), 0., ""),
    (Move(0., 10.), 0.6, "点击模式只探头"),
    (Click(0., 10.), 0.6, "点击后展开"),
    (Click(0., 700.), 0.6, ""),
    (Set(|s| s.summon = Summon::Hover), 0., ""),
    (Cover(Cover::Maximized), 1.5, "最大化时"),
    (HideMenuBar, 1.5, "没有菜单栏时的细边"),
    (Move(0., 2.), 0.3, "细边上悬停"),
    (Move(0., 700.), 0.5, ""),
    (ShowMenuBar, 1.2, ""),
    (Cover(Cover::Fullscreen), 1.5, "全屏时"),
    (Move(0., 1.), 0.7, "全屏时悬停"),
    (Toggle, 0.7, "全屏时按快捷键"),
    (Set(|s| s.panel = PanelSize::Large), 0.7, "换成大号"),
    (Set(|s| s.panel = PanelSize::Medium), 0.5, ""),
    (Cover(Cover::Clear), 0., ""),
    (Move(0., 700.), 0.1, ""),
    (Unplug, 1.6, "拔掉屏幕后"),
    (Plug, 1.6, "插回来"),
    (Set(|s| s.drawn_notch = false), 0.6, "关掉画的刘海"),
    (Move(0., 0.), 0.05, "关掉后碰到顶边"),
    (Look, 0.4, "关掉后仍能展开"),
    (Move(0., 700.), 0.8, ""),
    (Set(|s| s.drawn_notch = true), 0.6, ""),
    (Move(0., 10.), 0.5, ""),
    (Click(0., 200.), 0.1, ""),
    (Move(0., 700.), 0.8, "点过以后移开"),
    (Click(0., 700.), 1., "点外面后"),
    (Look, 4., "结束"),
];

fn light(settings: &mut Settings) {
    settings.lang = Some(Lang::Zh);
    settings.appearance = Some(Appearance::Light);
    settings.accent = Accent::Teal;
}

fn dark(settings: &mut Settings) {
    settings.lang = Some(Lang::En);
    settings.appearance = Some(Appearance::Dark);
    settings.accent = Accent::Orange;
}

fn readme(settings: &mut Settings) {
    settings.lang = Some(Lang::Zh);
    settings.accent = Accent::Teal;
}

/// 只记下位置，不真的换过去，用来看多出来的「恢复默认」。
fn own_folder(settings: &mut Settings) {
    settings.notes_dir = Some("笔记".into());
}

const PANEL: Script = &[
    (Set(light), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 0.9, "浅色"),
    (Go(Page::Settings), 0.12, "滑到一半"),
    (Look, 0.6, "设置"),
    (Press(240., 300.), 0.1, ""),
    (Go(Page::Notes), 0.5, ""),
    (Keys(shortcut!("p")), 0.6, "全部笔记"),
    (Type("番茄"), 0.3, "搜索"),
    (Keys("down"), 0.3, "选下一条"),
    (Type("没有"), 0.3, "没找到"),
    (Keys("escape"), 0.5, ""),
    (DeleteBlank, 0.6, "删除后"),
    (Swipe(50., 1.), 0.05, "滑动跟手"),
    (Swipe(120., 1.), 0.02, "切换途中"),
    (LetGo, 0.6, ""),
    (RemoveFile("周报.md"), 2.6, "文件被删"),
    (Set(dark), 0.1, "换主题途中"),
    (Look, 0.7, "深色"),
    (Go(Page::Settings), 0.7, "深色设置"),
    (Set(|s| s.accent = Accent::Ink), 0.4, "墨色深色设置"),
    (Set(dark), 0.3, ""),
    (Go(Page::AllNotes), 0.7, ""),
    (Type("tomato"), 0.4, "深色搜索"),
    (Keys("escape"), 0.5, ""),
    (Writable(false), 0., ""),
    (Type("x"), 0.6, "没存上"),
    (Writable(true), 0., ""),
    (Look, 3.6, "又存上了"),
    (Keys("escape"), 0.6, "点外面后"),
    (Look, 4., "结束"),
];

const SMALL: Script = &[
    (Set(light), 0., ""),
    (Set(|s| s.panel = PanelSize::Small), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 0.9, "小号"),
    (Go(Page::Settings), 0.6, "小号设置"),
    (ScrollBy(-300.), 0.4, "往下滚"),
    (ScrollBy(-900.), 0.4, "滚到底"),
    (Set(own_folder), 0., ""),
    (ScrollBy(-900.), 0.4, "自选文件夹"),
    (Go(Page::AllNotes), 0.6, "小号全部笔记"),
    (Go(Page::Notes), 0.5, ""),
    (DeleteBlank, 0.6, "小号删除后"),
    (Set(dark), 0.6, "小号英文"),
    (Go(Page::Settings), 0.6, "英文设置"),
    (ScrollBy(-300.), 0.4, "英文往下滚"),
    (ScrollBy(-900.), 0.4, "英文滚到底"),
    (Set(|s| s.notes_dir = None), 0., ""),
    (Go(Page::AllNotes), 0.6, "英文全部笔记"),
    (Go(Page::Notes), 0.5, ""),
    (Writable(false), 0., ""),
    (Type("x"), 0.6, "英文没存上"),
    (Writable(true), 0., ""),
    (Set(|s| s.panel = PanelSize::Large), 0.8, "大号"),
    (Go(Page::Settings), 0.6, "大号设置"),
    (Look, 0.3, "结束"),
];

/// 展开和收起的神奇效果：第一次没有画面可用，第二次有。
const GENIE: Script = &[
    (Set(light), 0., ""),
    (Move(0., 500.), 1., "收着"),
    (Toggle, 1.2, "第一次展开"),
    (Keys("escape"), 1.2, "收起"),
    (Toggle, 1.2, "再次展开"),
    (Keys("escape"), 0.12, "收到一半"),
    (Toggle, 1., "又展开"),
    (Set(dark), 0.5, ""),
    (Keys("escape"), 1.2, "深色收起"),
    (Set(|s| s.summon = Summon::Click), 0.3, ""),
    (Move(0., 10.), 0.6, "等着点"),
    (Click(0., 10.), 1.2, "点击展开"),
    (Keys("escape"), 1.2, "结束"),
];

const PEEK: Script = &[
    (Set(light), 0., ""),
    (Set(|s| s.summon = Summon::Click), 0., ""),
    (Move(0., 500.), 0.8, "收着"),
    (Move(0., 10.), 0.5, "等着点"),
    (Click(0., 10.), 0.02, "展开途中"),
    (Look, 0.6, "点击后展开"),
    (Type("记一笔"), 0.05, ""),
    (Keys("escape"), 0.12, "收起途中"),
    (Look, 0.2, "收起后"),
    (Move(0., 500.), 1.6, "又收好了"),
    (Toggle, 0.5, ""),
    (Keys(shortcut!("n")), 0.2, ""),
    (
        Type("一个特别特别长的标题刘海里放不下要滚一遍才看得完"),
        0.8,
        "",
    ),
    (Set(dark), 0.5, ""),
    (Keys("escape"), 0.2, ""),
    (Move(0., 500.), 2.5, ""),
    (Move(0., 10.), 0.4, "长标题"),
    (Look, 1.2, "长标题滚动中"),
    (Look, 7., "长标题滚完"),
    (Click(0., 10.), 0.02, "长标题展开途中"),
    (Look, 0.6, "长标题落到标签上"),
    (Look, 0.3, "结束"),
];

const SHELF: Script = &[
    (Set(light), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 0.7, ""),
    (CarryIn, 0.3, "拖着文件到面板上"),
    (LetFilesGo, 0.1, "正在长出"),
    (Look, 0.6, "放好了"),
    (RemoveFile("../合同 2026 终稿.pdf"), 0.2, ""),
    (Keys("escape"), 0.6, ""),
    (Toggle, 0.8, "原文件不见了"),
    (Set(dark), 0.6, "深色暂存"),
    (CarryIn, 0.3, "深色拖入"),
    (LetFilesGo, 0.3, ""),
    (Set(|s| s.panel = PanelSize::Small), 0.7, "小号暂存"),
    (Look, 0.3, "结束"),
];

/// 「已保存」冒出来的过程。两次之间要隔 3.5 秒，所以每种情形单独一段。
const SAVE: Script = &[
    (Set(light), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 0.8, ""),
    (Type("一"), 0.56, "刚冒出"),
    (Look, 0.02, "升到一半"),
    (Look, 0.05, "变淡"),
    (Look, 1., "没有了"),
    (Type("二"), 0.7, "3.5 秒内不再冒"),
    (Look, 1.5, ""),
    (Type("三"), 0.6, "过了 3.5 秒又冒"),
];

const SAVE_SMALL: Script = &[
    (Set(dark), 0., ""),
    (Set(|s| s.panel = PanelSize::Small), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 0.8, ""),
    (Type("1"), 0.56, "小号英文刚冒出"),
    (Look, 0.05, "小号英文升到一半"),
];

const SAVE_SHELF: Script = &[
    (Set(dark), 0., ""),
    (Set(|s| s.panel = PanelSize::Small), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 0.7, ""),
    (CarryIn, 0.3, ""),
    (LetFilesGo, 1., ""),
    (Type("1"), 0.56, "有暂存架时刚冒出"),
    (Look, 0.05, "有暂存架时升到一半"),
];

/// 删除后的倒计时条，浅色和深色各看几个时刻。
const UNDO: Script = &[
    (Set(light), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 0.8, ""),
    (DeleteBlank, 0.4, "刚删除"),
    (Look, 1.5, "倒计时过半"),
    (Look, 1.3, "快没了"),
    (Look, 1.2, "提示走了"),
    (Set(dark), 0.6, ""),
    (DeleteBlank, 1.5, "深色英文倒计时"),
];

const SAVE_UNDO: Script = &[
    (Set(light), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 0.8, ""),
    (DeleteBlank, 0.5, ""),
    (Type("一"), 0.56, "有撤销提示时刚冒出"),
    (Look, 0.05, "有撤销提示时升到一半"),
];

/// README 的配图。先设好样子再展开，每一张都等动画停稳。
const README: Script = &[
    (Set(dark), 0., ""),
    (Set(readme), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 1.2, ""),
    // 先删掉算式再打一遍，顶图用这三张演示打字和勾选。
    (Press(400., 260.), 0.2, ""),
    (Keys("shift-home"), 0.1, ""),
    (Keys("backspace"), 0.5, "panel"),
    (Write("机票 1280 + 酒店 460 × 2 =", 0.03), 0.5, "typed"),
    (Press(32., 167.), 0.8, "ticked"),
    (CarryIn, 0.3, ""),
    (LetFilesGo, 1., "shelf"),
    (Go(Page::AllNotes), 1., "all-notes"),
    (Go(Page::Settings), 1., "settings"),
];

const README_EN: Script = &[
    (Set(dark), 0., ""),
    (Set(|s| s.accent = Accent::Teal), 0., ""),
    (Move(0., 500.), 0.3, ""),
    (Toggle, 1.2, ""),
    // 先删掉算式再打一遍，顶图用这三张演示打字和勾选。
    (Press(400., 260.), 0.2, ""),
    (Keys("shift-home"), 0.1, ""),
    (Keys("backspace"), 0.5, "panel-en"),
    (
        Write("Flight 1280 + hotel 460 × 2 =", 0.03),
        0.5,
        "typed-en",
    ),
    (Press(32., 167.), 0.8, "ticked-en"),
    (CarryIn, 0.3, ""),
    (LetFilesGo, 1., "shelf-en"),
    (Go(Page::AllNotes), 1., "all-notes-en"),
    (Go(Page::Settings), 1., "settings-en"),
];

/// 打完字停着，看内存多久降下来。
const REST: Script = &[
    (Set(light), 0., ""),
    (Move(0., 500.), 1., ""),
    (Toggle, 1.5, "展开"),
    (Type("一"), 14., "打字后停着"),
];

/// 不停地打字，再停下来，看内存怎么变。
const TYPING: Script = &[
    (Set(light), 0., ""),
    (Move(0., 500.), 1., ""),
    (Toggle, 5., "展开"),
    (
        Write(
            "持续输入一会儿看看内存怎么变一边写一边存每个字隔零点二秒大概写上十秒左右再停下来等着它慢慢降回去",
            0.2,
        ),
        8.,
        "打字后停着",
    ),
];

/// 量内存用：每个阶段都停得够久。
const MEMORY: Script = &[
    (Move(0., 500.), 3., "收着"),
    (Toggle, 0.1, "展开途中"),
    (Look, 3., "展开停稳"),
    (Keys("escape"), 10., "收起 10 秒后"),
    (Toggle, 2., "再次展开"),
    (Go(Page::Settings), 1.5, "设置"),
    (Go(Page::Notes), 0.5, ""),
    (Keys("escape"), 10., "又收起 10 秒后"),
    (Look, 0.5, "结束"),
];

const DROPPED: [&str; 4] = [
    "../截图 1.png",
    "../合同 2026 终稿.pdf",
    "../一个名字特别特别长的会议录音文件.m4a",
    "../Makefile",
];

const DROPPED_ENGLISH: [&str; 3] = ["../Mockup.png", "../Contract 2026.pdf", "../Interview.m4a"];

struct World {
    notes: PathBuf,
    english: bool,
    screen: Screen,
    screens: Vec<Screen>,
    unplugged: bool,
    no_menu_bar: bool,
    mouse: Mouse,
    cover: Cover,
    keyboard: bool,
}

impl World {
    /// 演示里拖进来的文件。
    fn dropped(&self) -> impl Iterator<Item = PathBuf> {
        let files: &[&str] = if self.english {
            &DROPPED_ENGLISH
        } else {
            &DROPPED
        };
        files.iter().map(|file| self.notes.join(file))
    }
}

struct Scripted(Rc<RefCell<World>>);

impl Eyes for Scripted {
    fn mouse(&mut self) -> Mouse {
        self.0.borrow().mouse.clone()
    }

    fn screens(&mut self) -> Vec<Screen> {
        let world = self.0.borrow();
        let mut screens = world.screens.clone();
        screens.retain(|screen| !world.unplugged || *screen != world.screen);
        if world.no_menu_bar {
            for screen in &mut screens {
                screen.menu_bar = 0.;
            }
        }
        screens
    }

    fn cover(&mut self, _: &Screen) -> Cover {
        self.0.borrow().cover
    }

    fn picture(&mut self, window: &Window) -> Option<Picture> {
        platform::Eyes::default().picture(window)
    }

    fn may_take_keyboard(&self) -> bool {
        self.0.borrow().keyboard
    }
}

fn shell(cx: &mut AsyncApp) -> WindowHandle<Shell> {
    let windows = cx.update(|cx| cx.windows());
    windows[0].downcast::<Shell>().expect("只有刘海窗口")
}

fn with(cx: &mut AsyncApp, act: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)) {
    let _ = shell(cx).update(cx, act);
}

fn save(window: &Window, path: &Path) {
    let picture = platform::Eyes::default().picture(window);
    let Picture { width, mut pixels } = picture.expect("拍不到窗口");
    // 拍到的是蓝绿红，图片要红绿蓝。
    let (dots, _) = pixels.as_chunks_mut::<4>();
    dots.iter_mut().for_each(|it| it.swap(0, 2));
    let height = pixels.len() / 4 / width;
    let file = fs::File::create(path).expect("存不了截图");
    let mut image = png::Encoder::new(file, width as u32, height as u32);
    image.set_color(png::ColorType::Rgba);
    let mut image = image.write_header().expect("存不了截图");
    image.write_image_data(&pixels).expect("存不了截图");
}

fn send(event: PlatformInput, cx: &mut AsyncApp) {
    let window = shell(cx).into();
    let _ = cx.update_window(window, |_, window, cx| window.dispatch_event(event, cx));
}

fn strike(key: Keystroke, cx: &mut AsyncApp) {
    let window = shell(cx).into();
    let _ = cx.update_window(window, |_, window, cx| window.dispatch_keystroke(key, cx));
}

fn write(text: &str, cx: &mut AsyncApp) {
    let key = Keystroke {
        key: text.into(),
        key_char: Some(text.into()),
        ..Default::default()
    };
    strike(key, cx);
}

fn inside(x: f32, y: f32) -> Point<Pixels> {
    point(px(MARGIN.0 + x), px(y))
}

fn scroll(delta: (f32, f32), touch_phase: TouchPhase, cx: &mut AsyncApp) {
    let event = ScrollEvent {
        position: inside(200., 200.),
        delta: ScrollDelta::Pixels(point(px(delta.0), px(delta.1))),
        modifiers: Modifiers::default(),
        touch_phase,
        ..Default::default()
    };
    send(PlatformInput::Scroll(event), cx);
}

fn act(world: &RefCell<World>, step: &Do, cx: &mut AsyncApp) {
    let mut world = world.borrow_mut();
    match *step {
        Move(x, y) | Click(x, y) | DragFiles(x, y) => {
            world.mouse.at = Some(Cursor {
                screen: world.screen.id.clone(),
                at: (world.screen.size.0 / 2. + x, y),
            });
            world.mouse.clicks += u32::from(matches!(step, Click(..)));
            world.mouse.files = matches!(step, DragFiles(..));
            world.mouse.pressed = world.mouse.files;
        }
        Drop => {
            world.mouse.files = false;
            world.mouse.pressed = false;
        }
        Cover(cover) => world.cover = cover,
        Unplug => world.unplugged = true,
        Plug => world.unplugged = false,
        HideMenuBar => world.no_menu_bar = true,
        ShowMenuBar => world.no_menu_bar = false,
        Look => {}
        Go(page) => {
            drop(world);
            with(cx, |shell, window, cx| shell.go(page, window, cx));
        }
        Keys(keys) => {
            drop(world);
            strike(Keystroke::parse(keys).expect("按键写错了"), cx);
        }
        Type(text) => {
            drop(world);
            write(text, cx);
        }
        // 要隔一会儿写一个字，在外面的循环里做。
        Write(..) => {}
        Press(x, y) => {
            drop(world);
            let position = inside(x, y);
            let down = MouseDownEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            };
            let up = MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            };
            send(PlatformInput::MouseDown(down), cx);
            send(PlatformInput::MouseUp(up), cx);
        }
        Swipe(x, y) => {
            drop(world);
            scroll((0., 0.), TouchPhase::Started, cx);
            scroll((x, y), TouchPhase::Moved, cx);
        }
        LetGo => {
            drop(world);
            scroll((0., 0.), TouchPhase::Ended, cx);
        }
        ScrollBy(y) => {
            drop(world);
            scroll((0., y), TouchPhase::Moved, cx);
        }
        DeleteBlank => {
            drop(world);
            strike(Keystroke::parse(shortcut!("n")).expect("按键写错了"), cx);
            with(cx, |shell, _, cx| {
                let blank: NoteId = shell.shown_blank().expect("只能删刚新建的空笔记");
                shell
                    .tab_bar()
                    .update(cx, |_, cx| cx.emit(TabEvent::Delete(blank)));
            });
        }
        CarryIn => {
            let paths = ExternalPaths(world.dropped().collect());
            drop(world);
            let position = inside(200., 200.);
            let event = FileDropEvent::Entered { position, paths };
            send(PlatformInput::FileDrop(event), cx);
        }
        LetFilesGo => {
            let paths: Vec<_> = world.dropped().collect();
            drop(world);
            // 不发真的松手：GPUI 会把应用换到前台，打断正在用电脑的人。
            send(PlatformInput::FileDrop(FileDropEvent::Exited), cx);
            with(cx, |shell, window, cx| shell.shelve(&paths, window, cx));
        }
        RemoveFile(file) => fs::remove_file(world.notes.join(file)).expect("删不掉示例文件"),
        Writable(on) => {
            let mut rights = fs::metadata(&world.notes)
                .expect("没有笔记目录")
                .permissions();
            rights.set_readonly(!on);
            fs::set_permissions(&world.notes, rights).expect("改不了权限");
        }
        Toggle => {
            drop(world);
            let _ = shell(cx).update(cx, |shell, window, cx| shell.toggle(window, cx));
        }
        Set(change) => {
            drop(world);
            let _ = shell(cx).update(cx, |shell, window, cx| {
                shell.change_settings(change, window, cx)
            });
        }
    }
}

const SAMPLE: &str = "# 今日计划
- [x] 发布 XHot Todo
- [ ] 写 **XHot Notes** 方案
- [ ] 看 `GPUI` 弹窗
> 灵感来了先记下，晚点再整理

机票 1280 + 酒店 460 × 2 =
";

/// 中文 README 的配图用：顶图里 AI 助手刚记的那篇。
const TRIP: &str = "# 周五出差
- [ ] 订机票
- [ ] 订酒店
- [ ] 带合同

机票 1280 + 酒店 460 × 2 =
";

const OTHERS: &[(&str, &str)] = &[
    (
        "灵感.md",
        "# 灵感\n番茄钟可以住进刘海里\n\n- 倒计时\n- 白噪音\n",
    ),
    ("周报.md", "# 周报\n- [x] 编辑器\n- [ ] 标签栏\n"),
    ("买菜.md", "# 买菜\n番茄、鸡蛋、小葱，顺路取快递\n"),
    (
        "Recipe.md",
        "# Recipe\nSlow roasted tomato soup, two cloves of garlic\n",
    ),
    (
        "会议纪要.md",
        "# 会议纪要\n下周三之前定好发布时间，番茄色的图标再改一版\n",
    ),
];

/// 英文 README 的配图用，前三篇是打开的标签，停在第一篇。
const ENGLISH: &[(&str, &str)] = &[
    (
        "Friday trip.md",
        "# Friday trip
- [ ] Book flight
- [ ] Book hotel
- [ ] Bring contract

Flight 1280 + hotel 460 × 2 =
",
    ),
    (
        "Today.md",
        "# Today\n- [x] Ship XHot Todo\n- [ ] Plan **XHot Notes**\n",
    ),
    ("Weekly.md", "# Weekly\n- [x] Editor\n- [ ] Tab bar\n"),
    (
        "Groceries.md",
        "# Groceries\nTomatoes, eggs and scallions\n",
    ),
    (
        "Recipe.md",
        "# Recipe\nSlow roasted tomato soup, two cloves of garlic\n",
    ),
    (
        "Meeting.md",
        "# Meeting\nPick a release date before next Wednesday\n",
    ),
];

fn main() {
    let script = match std::env::var("XHOT_NOTES_DEMO").as_deref() {
        Ok("panel") => PANEL,
        Ok("small") => SMALL,
        Ok("peek") => PEEK,
        Ok("genie") => GENIE,
        Ok("save") => SAVE,
        Ok("save-small") => SAVE_SMALL,
        Ok("save-shelf") => SAVE_SHELF,
        Ok("save-undo") => SAVE_UNDO,
        Ok("shelf") => SHELF,
        Ok("undo") => UNDO,
        Ok("memory") => MEMORY,
        Ok("rest") => REST,
        Ok("typing") => TYPING,
        Ok("readme") => README,
        Ok("readme-en") => README_EN,
        _ => NOTCH,
    };
    let mut args = std::env::args().skip(1);
    let wanted = args.next().unwrap_or_default();
    let keyboard = args.any(|arg| arg == "keyboard") || std::env::var_os("CI").is_some();
    let state = std::env::temp_dir().join(format!("xhot-notes-demo-{}", std::process::id()));
    let folders = ui::Folders {
        notes: state.join("notes"),
        state: state.clone(),
    };
    fs::create_dir_all(&folders.notes).expect("建不了临时目录");
    let english = std::ptr::eq(script, README_EN);
    if !english {
        fs::write(folders.notes.join("今日计划.md"), SAMPLE).expect("写不了示例笔记");
    }
    if !std::ptr::eq(script, NOTCH) {
        for file in DROPPED.iter().chain(&DROPPED_ENGLISH) {
            fs::write(folders.notes.join(file), "示例").expect("写不了示例文件");
        }
        for (file, text) in if english { ENGLISH } else { OTHERS } {
            fs::write(folders.notes.join(file), text).expect("写不了示例笔记");
        }
        let (open, active) = if english {
            (["Friday trip.md", "Today.md", "Weekly.md"], 0)
        } else if std::ptr::eq(script, README) {
            fs::write(folders.notes.join("周五出差.md"), TRIP).expect("写不了示例笔记");
            (["周五出差.md", "今日计划.md", "周报.md"], 0)
        } else {
            (["灵感.md", "今日计划.md", "周报.md"], 1)
        };
        let mut tabs = serde_json::Map::new();
        tabs.insert(
            folders.notes.to_string_lossy().into_owned(),
            serde_json::json!({
                "tabs": open,
                "active": open[active],
                "notes": {open[0]: {}, open[1]: {}, open[2]: {}},
            }),
        );
        let tabs = serde_json::Value::Object(tabs).to_string();
        fs::write(state.join("notes.json"), tabs).expect("写不了标签");
    }
    let notes = folders.notes.clone();
    ui::application().run(move |cx| {
        let screens = platform::screens();
        let screen = screens
            .iter()
            .find(|screen| screen.name.contains(&wanted))
            .expect("没有这块屏幕")
            .clone();
        println!("{screen:?}");
        let started = Instant::now();
        let real = platform::Eyes::default().cover(&screen);
        println!("真实的顶部窗口：{real:?}，判断用了 {:?}", started.elapsed());

        let world = Rc::new(RefCell::new(World {
            notes,
            english,
            screen,
            screens,
            unplugged: false,
            no_menu_bar: false,
            mouse: Mouse::default(),
            cover: Cover::Clear,
            keyboard,
        }));
        ui::open(folders, Box::new(Scripted(world.clone())), cx);
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let status = shell(cx).update(cx, |shell, _, _| shell.hotkey_status());
            println!("快捷键：{status:?}");
            for (step, seconds, name) in script {
                act(&world, step, cx);
                if let Write(text, every) = step {
                    for letter in text.split_inclusive(|_| true) {
                        write(letter, cx);
                        let pause = Duration::from_secs_f32(*every);
                        cx.background_executor().timer(pause).await;
                    }
                }
                let pause = Duration::from_secs_f32(*seconds);
                cx.background_executor().timer(pause).await;
                if !name.is_empty() {
                    println!("看 {name}");
                    if let Some(folder) = std::env::var_os("XHOT_NOTES_SHOTS") {
                        let path = PathBuf::from(folder).join(format!("{name}.png"));
                        with(cx, |_, window, _| save(window, &path));
                    }
                    // 等截图脚本拍完再往下演。
                    cx.background_executor().timer(SHOT).await;
                }
            }
            let _ = fs::remove_dir_all(state);
            std::process::exit(0);
        })
        .detach();
    });
}
