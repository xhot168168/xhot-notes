//! 用程序内的鼠标事件把标签栏的各种样子走一遍，不碰真鼠标。
//!
//!     cargo run --release --example tabs
//!
//! 到了值得看的时刻打印「看 名字」，配合截图脚本用。笔记放在临时目录，走完自动退出。
//! 不会真的拖到窗口外面，也不会删除笔记。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{
    App, AsyncApp, Bounds, Context, Entity, InputEvent, KeyDownEvent, Keystroke, Modifiers,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point,
    Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div,
    point, prelude::*, px, size,
};
use xhot_notes::notch::platform::Native;
use xhot_notes::notch::{MARGIN, Order};
use xhot_notes::notes::{Library, NoteId};
use xhot_notes::ui::tabs::{FileOf, Tab, TabBar, TabEvent};
use xhot_ui::{Accent, Appearance, FONT, Lang, Theme, text_input};

const PANEL: (f32, f32) = (480., 300.);
const INSET: f32 = 32.;
const TITLES: [&str; 12] = [
    "灵感",
    "今日计划",
    "会议纪要",
    "周报草稿",
    "Reading list",
    "一个特别特别长的标题，长到无论如何也放不下",
    "买菜",
    "",
    "旅行",
    "Release notes",
    "密码提示",
    "待办",
];

struct Demo {
    root: PathBuf,
    library: Library,
    bar: Entity<TabBar>,
    theme: Theme,
    frames: Vec<Instant>,
}

impl Demo {
    fn on_event(&mut self, event: &TabEvent, cx: &mut Context<Self>) {
        println!("  {event:?}");
        let library = &mut self.library;
        match event {
            TabEvent::Activate(id) => library.activate(*id),
            TabEvent::Close(id) => library.close(*id),
            TabEvent::New => drop(library.create("")),
            TabEvent::Reorder(id, to) => library.reorder(*id, *to),
            TabEvent::Rename(id, name) => drop(library.rename(*id, name)),
            TabEvent::Duplicate(id) => drop(library.duplicate(*id, "副本")),
            TabEvent::Delete(_) | TabEvent::DraggedOut => {}
        }
        cx.notify();
    }

    /// 换成这几篇笔记，当前是第 `active` 篇。
    fn fill(&mut self, titles: &[&str], active: usize, cx: &mut Context<Self>) {
        let old = self.library.tabs().to_vec();
        let new: Vec<NoteId> = titles.iter().map(|it| self.library.create(it)).collect();
        for id in old {
            self.library.close(id);
        }
        self.library.activate(new[active]);
        cx.notify();
    }

    fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.bar.update(cx, |bar, cx| bar.set_theme(theme, cx));
        cx.notify();
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.frames.push(Instant::now());
        let library = &self.library;
        let tab = |id: &NoteId| Tab {
            id: *id,
            title: library.title(*id),
        };
        let (tabs, active) = (library.tabs().iter().map(tab).collect(), library.active());
        self.bar
            .update(cx, |bar, cx| bar.set_tabs(tabs, active, cx));
        let theme = self.theme;
        div().size_full().font_family(FONT).child(
            div()
                .absolute()
                .left(px(MARGIN.0))
                .w(px(PANEL.0))
                .h(px(PANEL.1))
                .rounded_b(px(24.))
                .overflow_hidden()
                .bg(theme.background)
                .child(
                    div()
                        .pt(px(INSET))
                        .bg(theme.text.opacity(0.07))
                        .child(self.bar.clone()),
                )
                .child(
                    div()
                        .p(px(24.))
                        .text_size(px(22.))
                        .text_color(theme.text)
                        .child(self.library.title(active)),
                ),
        )
    }
}

struct Actor<'a> {
    window: WindowHandle<Demo>,
    cx: &'a mut AsyncApp,
}

impl Actor<'_> {
    fn send(&mut self, event: impl InputEvent) {
        let event: PlatformInput = event.to_platform_input();
        // 事件要在窗口自己没被借着的时候派发，和真的一样。
        let _ = self.cx.update_window(self.window.into(), |_, window, cx| {
            window.dispatch_event(event, cx);
        });
    }

    async fn wait(&mut self, millis: u64) {
        let pause = Duration::from_millis(millis);
        self.cx.background_executor().timer(pause).await;
    }

    async fn look(&mut self, name: &str) {
        println!("看 {name}");
        self.wait(450).await;
    }

    fn change<R>(&mut self, change: impl FnOnce(&mut Demo, &mut Context<Demo>) -> R) -> R {
        let done = self.window.update(self.cx, |demo, _, cx| change(demo, cx));
        done.expect("窗口开着")
    }

    /// 第几个标签，按现在的顺序。
    fn tab(&mut self, index: usize) -> Bounds<Pixels> {
        self.change(|demo, cx| {
            let id = demo.library.tabs()[index];
            demo.bar.read(cx).tab_bounds(id).expect("画过了")
        })
    }

    fn move_to(&mut self, position: Point<Pixels>, pressed_button: Option<MouseButton>) {
        self.send(MouseMoveEvent {
            position,
            pressed_button,
            modifiers: Modifiers::none(),
        });
    }

    fn down(&mut self, position: Point<Pixels>, button: MouseButton, click_count: usize) {
        self.send(MouseDownEvent {
            position,
            button,
            modifiers: Modifiers::none(),
            click_count,
            first_mouse: false,
        });
    }

    fn up(&mut self, position: Point<Pixels>, button: MouseButton, click_count: usize) {
        self.send(MouseUpEvent {
            position,
            button,
            modifiers: Modifiers::none(),
            click_count,
        });
    }

    fn click(&mut self, at: Point<Pixels>) {
        self.move_to(at, None);
        self.down(at, MouseButton::Left, 1);
        self.up(at, MouseButton::Left, 1);
    }

    /// 按着左键匀速移过去，每 8 毫秒一步。
    async fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>, steps: u32) {
        for step in 1..=steps {
            let at = from + (to - from) * (step as f32 / steps as f32);
            self.move_to(at, Some(MouseButton::Left));
            self.wait(8).await;
        }
    }

    /// 像真的打字那样，会进输入框。
    fn type_text(&mut self, text: &'static str) {
        for key in text.split("") {
            let Ok(key) = Keystroke::parse(key) else {
                continue;
            };
            let _ = self.cx.update_window(self.window.into(), |_, window, cx| {
                window.dispatch_keystroke(key, cx);
            });
        }
    }

    fn key(&mut self, key: &'static str) {
        self.send(KeyDownEvent {
            keystroke: Keystroke::parse(key).expect("写对了"),
            is_held: false,
            prefer_character_input: false,
        });
    }
}

async fn play(actor: &mut Actor<'_>) {
    let left = Some(MouseButton::Left);
    let away = point(px(260.), px(250.));
    let cross = |tab: Bounds<Pixels>| point(tab.right() - px(16.), tab.center().y);

    actor.change(|demo, cx| demo.fill(&TITLES[1..2], 0, cx));
    actor.wait(600).await;
    actor.look("一个标签").await;
    actor.change(|demo, cx| demo.fill(&TITLES[..4], 1, cx));
    actor.wait(120).await;
    actor.look("正在长出").await;
    actor.wait(500).await;
    actor.look("四个标签").await;

    let third = actor.tab(2).center();
    actor.move_to(third, None);
    actor.wait(400).await;
    actor.look("悬停").await;
    actor.down(third, MouseButton::Left, 1);
    actor.wait(150).await;
    actor.look("按下的涟漪").await;
    actor.up(third, MouseButton::Left, 1);
    actor.wait(400).await;
    actor.look("松开后切换").await;

    let first = actor.tab(0).center();
    let to = first + point(px(170.), px(2.));
    actor.move_to(first, None);
    actor.down(first, MouseButton::Left, 1);
    actor.change(|demo, _| demo.frames.clear());
    actor.drag(first, to, 40).await;
    let frames = actor.change(|demo, _| std::mem::take(&mut demo.frames));
    report("拖动换位", &frames);
    actor.look("拖动换位").await;
    let below = to + point(px(-30.), px(110.));
    actor.drag(to, below, 20).await;
    actor.wait(300).await;
    actor.look("文件卡片").await;
    actor.up(below, MouseButton::Left, 1);
    actor.wait(60).await;
    actor.look("卡片飞回").await;
    actor.wait(300).await;

    let second = actor.tab(1).center();
    actor.down(second, MouseButton::Right, 1);
    actor.up(second, MouseButton::Right, 1);
    actor.key("down");
    actor.wait(300).await;
    actor.look("右键菜单").await;
    actor.key("up");
    actor.wait(200).await;
    actor.look("菜单选中删除").await;
    actor.key("escape");
    actor.wait(300).await;
    let last = actor.tab(3);
    let corner = point(last.right() - px(4.), last.center().y);
    actor.down(corner, MouseButton::Right, 1);
    actor.up(corner, MouseButton::Right, 1);
    actor.wait(300).await;
    actor.look("靠右的菜单").await;
    actor.key("down");
    actor.key("enter");
    actor.wait(700).await;
    actor.look("改名").await;
    actor.type_text("weekly");
    actor.wait(100).await;
    actor.look("改名输入中").await;
    actor.key("enter");
    actor.move_to(away, None);
    actor.wait(500).await;
    actor.look("改名之后").await;

    actor.change(|demo, cx| demo.fill(&TITLES[..6], 5, cx));
    actor.wait(700).await;
    actor.look("六个压缩").await;
    let at = cross(actor.tab(5));
    actor.move_to(at, None);
    actor.click(at);
    actor.wait(600).await;
    actor.look("关掉后宽度不变").await;
    actor.move_to(away, None);
    actor.wait(600).await;
    actor.look("离开后重排").await;

    actor.change(|demo, cx| demo.fill(&TITLES, 11, cx));
    actor.wait(800).await;
    actor.look("十二个滚到末尾").await;
    let arrow = point(px(MARGIN.0 + 18.), px(INSET + 22.));
    for _ in 0..2 {
        actor.click(arrow);
        actor.wait(500).await;
    }
    actor.look("点箭头往回滚").await;
    let tab = actor.tab(5).center();
    actor.move_to(tab, None);
    actor.wait(400).await;
    actor.look("最窄时悬停").await;
    actor.down(tab, MouseButton::Left, 1);
    let edge = point(px(MARGIN.0 + 34.), tab.y);
    actor.drag(tab, edge, 20).await;
    for _ in 0..90 {
        actor.move_to(edge, left);
        actor.wait(8).await;
    }
    actor.look("拖到边上自动滚动").await;
    actor.up(edge, MouseButton::Left, 1);
    actor.wait(400).await;
    actor.look("放下之后").await;

    let dark = Theme::new(Appearance::Dark, Accent::Orange);
    actor.change(|demo, cx| {
        demo.bar.update(cx, |bar, cx| bar.set_lang(Lang::En, cx));
        demo.set_theme(dark, cx);
        demo.fill(&["Ideas", "Today", "", "Meeting"], 1, cx);
    });
    actor.wait(700).await;
    let third = actor.tab(3).center();
    actor.move_to(third, None);
    actor.wait(400).await;
    actor.look("深色").await;
    actor.down(third, MouseButton::Right, 1);
    actor.up(third, MouseButton::Right, 1);
    actor.key("down");
    actor.wait(300).await;
    actor.look("深色菜单").await;
    actor.key("escape");
    actor.wait(300).await;
    for (index, name) in [(1, "深色卡片"), (2, "空笔记的卡片")] {
        let from = actor.tab(index).center();
        let to = from + point(px(20.), px(120.));
        actor.down(from, MouseButton::Left, 1);
        actor.drag(from, to, 20).await;
        actor.wait(250).await;
        actor.look(name).await;
        actor.up(to, MouseButton::Left, 1);
        actor.wait(400).await;
    }
    let at = actor.tab(1).center();
    actor.down(at, MouseButton::Left, 1);
    actor.up(at, MouseButton::Left, 1);
    actor.down(at, MouseButton::Left, 2);
    actor.up(at, MouseButton::Left, 2);
    actor.wait(400).await;
    actor.look("深色改名").await;
    actor.key("escape");
    actor.move_to(away, None);

    actor.wait(800).await;
    actor.change(|demo, _| demo.frames.clear());
    actor.wait(2000).await;
    let still = actor.change(|demo, _| demo.frames.len());
    println!("静止 2 秒重画 {still} 次");
}

fn report(name: &str, frames: &[Instant]) {
    let mut gaps: Vec<f32> = frames
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).as_secs_f32() * 1000.)
        .collect();
    gaps.sort_by(f32::total_cmp);
    if let (Some(middle), Some(longest)) = (gaps.get(gaps.len() / 2), gaps.last()) {
        let count = frames.len();
        println!("{name}：{count} 帧，中位 {middle:.1} ms，最长 {longest:.1} ms");
    }
}

fn main() {
    let root = std::env::temp_dir().join(format!("xhot-notes-tabs-{}", std::process::id()));
    gpui_platform::application().run(move |cx: &mut App| {
        text_input::bind_keys(cx);
        let options = WindowOptions {
            kind: WindowKind::PopUp,
            titlebar: None,
            focus: false,
            is_movable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            inactive_frame_interval: None,
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(60.), px(500.)),
                size(px(PANEL.0 + MARGIN.0 * 2.), px(PANEL.1 + MARGIN.1)),
            ))),
            ..Default::default()
        };
        let opened = cx.open_window(options, {
            let root = root.clone();
            move |_, cx| {
                cx.new(|cx| {
                    let library = Library::open(&root.join("notes"), &root);
                    let theme = Theme::new(Appearance::Light, Accent::Teal);
                    let demo = cx.weak_entity();
                    let file_of: FileOf = Box::new(move |id, cx| {
                        let file = demo.update(cx, |demo: &mut Demo, _| demo.library.file(id));
                        file.ok()?.ok()
                    });
                    let bar = cx.new(|_| TabBar::new(library.active(), theme, Lang::Zh, file_of));
                    cx.subscribe(&bar, |demo: &mut Demo, _, event, cx| {
                        demo.on_event(event, cx);
                    })
                    .detach();
                    Demo {
                        root,
                        library,
                        bar,
                        theme,
                        frames: Vec::new(),
                    }
                })
            }
        });
        cx.spawn(async move |cx| {
            let window = opened.await.expect("打不开窗口");
            // 真鼠标可能正好经过，让它穿过去，不然会打断演示。
            let native = window.update(cx, |_, window, _| Native::of(window));
            if let Ok(Some(native)) = native {
                native.carry_out(&Order::PassThrough(true));
            }
            let mut actor = Actor { window, cx };
            actor.wait(500).await;
            play(&mut actor).await;
            let root = actor.change(|demo, _| demo.root.clone());
            let _ = std::fs::remove_dir_all(root);
            std::process::exit(0);
        })
        .detach();
    });
}
