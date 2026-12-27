//! 界面：刘海窗口和里面的内容。

pub mod mascot;
pub mod tabs;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use futures::channel::mpsc::{self, UnboundedSender};
use futures::future::{self, Either};
use gpui::{
    ActivationPolicy, App, Context, Entity, FocusHandle, Focusable as _, KeyBinding, Menu,
    MenuItem, OsAction, Window, WindowAppearance, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions, actions, bounds, canvas, div, point, prelude::*, px, size,
};
use xhot_editor::{Editor, EditorEvent};
use xhot_ui::theme::blend;
use xhot_ui::{Appearance, FONT, Lang, Theme, shortcut, text_input};

use self::mascot::{Mascot, Mood};
use self::tabs::{Tab, TabBar, TabEvent};
use crate::i18n::texts;
use crate::notch::hotkey::{self, Hotkey};
use crate::notch::platform::{self, Native};
use crate::notch::state::Notch;
use crate::notch::{Eyes, MARGIN, Order, Screen};
use crate::notes::{Change, Library, NoteId};
use crate::settings::Settings;

const APP_NAME: &str = "XHot Notes";
/// 停止输入多久后保存。
const SAVE_DELAY: Duration = Duration::from_millis(200);
/// 没存上时，隔多久再试。
const SAVE_RETRY: Duration = Duration::from_secs(3);
/// 多久看一次笔记有没有被别的程序改过。
const POLL: Duration = Duration::from_secs(1);
/// 换主题时颜色过渡多久，秒。
const THEME_SHIFT: f32 = 0.22;

actions!(xhot_notes, [Quit, Dismiss]);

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
}

/// 打开刘海窗口。
pub fn open(folders: Folders, eyes: Box<dyn Eyes>, cx: &mut App) {
    text_input::bind_keys(cx);
    xhot_editor::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new(shortcut!("q"), Quit, None),
        KeyBinding::new(shortcut!("w"), Dismiss, None),
        KeyBinding::new("escape", Dismiss, Some("Shell")),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    // 不进程序坞，也不出现在切换列表里。
    cx.set_activation_policy(ActivationPolicy::Accessory);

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
        let native = window.update(cx, |_, window, _| Native::of(window));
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
            if let Either::Right((Some(Call::Toggle), _)) =
                future::select(timer, called.next()).await
            {
                let _ = window.update(cx, |shell, window, cx| shell.toggle(window, cx));
            }
        }
    })
    .detach();
}

pub struct Shell {
    settings: Settings,
    /// 设置存在哪个目录。
    state_dir: PathBuf,
    library: Library,
    editor: Entity<Editor>,
    /// 编辑器里是哪一篇。和当前笔记对不上时绝不能存，否则会写进另一篇。
    shown: NoteId,
    tabs: Entity<TabBar>,
    mascot: Mascot,
    polled: Instant,
    focus: FocusHandle,

    system: Appearance,
    theme: Theme,
    target: Theme,
    theme_shift: Option<(Theme, Instant)>,

    notch: Notch,
    hotkey: Hotkey,
    eyes: Box<dyn Eyes>,
    calls: UnboundedSender<Call>,
    /// 上次看外面、上次画动画是什么时候。
    watched: Instant,
    drawn: Instant,

    pending_save: Option<gpui::Task<()>>,
}

impl Shell {
    fn new(
        folders: Folders,
        settings: Settings,
        eyes: Box<dyn Eyes>,
        calls: UnboundedSender<Call>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let system = system_appearance(window);
        let theme = Theme::new(settings.appearance.unwrap_or(system), settings.accent);
        let lang = settings.lang.unwrap_or_else(Lang::system);
        let dir = settings.notes_dir.clone().unwrap_or(folders.notes);
        let library = Library::open(&dir, &folders.state);
        let shown = library.active();
        let text = library.text(shown).to_owned();
        let editor = cx.new(|cx| {
            let mut editor = Editor::new(&text, theme, window, cx);
            editor.set_lang(lang, cx);
            editor
        });
        set_menus(lang, cx);

        let shell = cx.weak_entity();
        let tabs = cx.new(|_| {
            let file_of = move |id, cx: &mut App| {
                let file = shell.update(cx, |this, _| this.library.file(id));
                file.ok()?
                    .inspect_err(|error| eprintln!("拖不出去：{error}"))
                    .ok()
            };
            TabBar::new(shown, theme, lang, Box::new(file_of))
        });
        cx.subscribe(&tabs, |this, _, event, cx| this.on_tab(event, cx))
            .detach();
        cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            EditorEvent::Changed => this.on_edit(window, cx),
            EditorEvent::Escaped => this.dismiss(window, cx),
        })
        .detach();
        cx.observe_window_appearance(window, |this, window, cx| {
            this.system = system_appearance(window);
            this.refresh_theme(cx);
        })
        .detach();
        cx.observe_displays({
            let shell = cx.weak_entity();
            move |_, cx| {
                let _ = shell.update(cx, |this, _| {
                    this.notch.check_soon();
                    this.call_now();
                });
            }
        })
        .detach();
        cx.on_app_quit(|this, cx| {
            this.save(cx);
            async {}
        })
        .detach();

        let mut hotkey = Hotkey::new({
            let calls = calls.clone();
            move || {
                let _ = calls.unbounded_send(Call::Toggle);
            }
        });
        hotkey.set(settings.hotkey.as_deref());

        let now = Instant::now();
        Self {
            notch: Notch::new(settings.clone()),
            settings,
            state_dir: folders.state,
            library,
            editor,
            shown,
            tabs,
            mascot: Mascot::default(),
            polled: now,
            focus: cx.focus_handle(),
            system,
            theme,
            target: theme,
            theme_shift: None,
            hotkey,
            eyes,
            calls,
            watched: now,
            drawn: now,
            pending_save: None,
        }
    }

    fn on_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).text();
        self.library.edit(self.shown, text);
        self.save_after(SAVE_DELAY, window, cx);
        cx.notify();
    }

    fn save_after(&mut self, delay: Duration, window: &Window, cx: &mut Context<Self>) {
        self.pending_save = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |this, cx| this.save(cx));
        }));
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.pending_save = None;
        let had_changes = self.library.is_dirty();
        match self.library.save() {
            Ok(()) if had_changes => self.mascot.set_mood(Mood::Happy),
            Ok(()) => {}
            Err(error) => {
                eprintln!("保存失败：{error}");
                self.mascot.set_mood(Mood::Worried);
            }
        }
        cx.notify();
    }

    fn on_tab(&mut self, event: &TabEvent, cx: &mut Context<Self>) {
        let library = &mut self.library;
        let done = match event {
            TabEvent::Activate(id) => {
                library.activate(*id);
                Ok(())
            }
            TabEvent::Close(id) => {
                library.close(*id);
                Ok(())
            }
            TabEvent::New => {
                library.create("");
                Ok(())
            }
            TabEvent::Reorder(id, to) => {
                library.reorder(*id, *to);
                Ok(())
            }
            TabEvent::Rename(id, name) => library.rename(*id, name).map(drop),
            TabEvent::Duplicate(id) => {
                let lang = self.settings.lang.unwrap_or_else(Lang::system);
                library.duplicate(*id, texts(lang).copy_suffix).map(drop)
            }
            TabEvent::Delete(id) => library.delete(*id),
        };
        if let Err(error) = done {
            eprintln!("没做成：{error}");
        }
        self.show_active(cx);
    }

    fn update_tabs(&self, cx: &mut Context<Self>) {
        let library = &self.library;
        let tabs = library.tabs().iter().map(|id| Tab {
            id: *id,
            title: library.title(*id),
        });
        let (tabs, active) = (tabs.collect(), library.active());
        self.tabs
            .update(cx, |bar, cx| bar.set_tabs(tabs, active, cx));
    }

    /// 切换、新建、关闭、删除笔记之后调用，让编辑器换成当前这一篇。
    fn show_active(&mut self, cx: &mut Context<Self>) {
        let active = self.library.active();
        if self.shown != active {
            self.shown = active;
            self.refill(cx);
        }
        cx.notify();
    }

    fn refill(&mut self, cx: &mut Context<Self>) {
        let text = self.library.text(self.shown).to_owned();
        self.editor
            .update(cx, |editor, cx| editor.set_text(&text, cx));
    }

    /// 定时看看笔记有没有被别的程序改过，没存上的再存一次。
    fn check_notes(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.polled.elapsed() < POLL || self.editor.read(cx).is_busy() {
            return;
        }
        self.polled = Instant::now();
        for change in self.library.poll() {
            if change == Change::Reloaded(self.shown) {
                self.refill(cx);
            }
        }
        if self.shown != self.library.active() {
            self.show_active(cx);
        }
        if self.library.is_dirty() && self.pending_save.is_none() {
            self.save_after(SAVE_RETRY, window, cx);
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// 接着的显示器，给设置里「固定在哪块」列出来选。
    pub fn screens(&self) -> &[Screen] {
        self.notch.screens()
    }

    pub fn hotkey_status(&self) -> hotkey::Status {
        self.hotkey.status()
    }

    /// 改设置并存盘，外观、刘海和快捷键立即生效。换笔记目录不在这里处理。
    pub fn change_settings(
        &mut self,
        change: impl FnOnce(&mut Settings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let old = self.settings.clone();
        change(&mut self.settings);
        if self.settings == old {
            return;
        }
        if let Err(error) = self.settings.save(&self.state_dir) {
            eprintln!("设置没存上：{error}");
        }
        if self.settings.hotkey != old.hotkey {
            self.hotkey.set(self.settings.hotkey.as_deref());
        }
        if self.settings.lang != old.lang {
            let lang = self.settings.lang.unwrap_or_else(Lang::system);
            self.editor
                .update(cx, |editor, cx| editor.set_lang(lang, cx));
            self.tabs.update(cx, |tabs, cx| tabs.set_lang(lang, cx));
            set_menus(lang, cx);
        }
        let settings = self.settings.clone();
        self.steer(window, cx, |notch, _| notch.set_settings(settings));
        self.refresh_theme(cx);
    }

    /// 展开并拿到键盘；已经在编辑时收起。快捷键和托盘用。
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let busy = self.is_busy(cx);
        self.steer(window, cx, |notch, window| {
            notch.toggle(busy, window.is_window_active());
        });
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let busy = self.is_busy(cx);
        self.steer(window, cx, |notch, _| notch.dismiss(busy));
    }

    /// 这时不能收回：组字、开着菜单、拖着东西。
    fn is_busy(&self, cx: &App) -> bool {
        cx.has_active_drag() || self.is_occupied(cx)
    }

    fn is_occupied(&self, cx: &App) -> bool {
        self.editor.read(cx).is_busy() || self.tabs.read(cx).is_busy()
    }

    /// 让主循环马上看一眼，把排好的窗口操作执行掉。
    fn call_now(&self) {
        let _ = self.calls.unbounded_send(Call::Now);
    }

    /// 看一眼外面。返回多久以后再看，和要对窗口做的事。
    fn watch(&mut self, window: &mut Window, cx: &mut Context<Self>) -> (Duration, Vec<Order>) {
        let elapsed = self.watched.elapsed().as_secs_f32();
        self.watched = Instant::now();
        self.check_notes(window, cx);
        let busy = self.is_occupied(cx);
        let dragging = cx.has_active_drag();
        let pause = self.react(window, cx, |this, _| {
            this.notch.watch(&mut *this.eyes, elapsed, busy, dragging)
        });
        let mut orders = self.notch.take_orders();
        if !self.eyes.may_take_keyboard() {
            orders.retain(|order| *order != Order::TakeKeyboard);
        }
        (pause, orders)
    }

    /// 由界面这边改变刘海的状态，窗口操作马上执行。
    fn steer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Notch, &Window),
    ) {
        self.react(window, cx, |this, window| change(&mut this.notch, window));
        self.call_now();
    }

    /// 刘海的状态变了之后，面板里要跟着做的事。
    fn react<R>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Self, &Window) -> R,
    ) -> R {
        let (open, engaged) = (self.notch.is_open(), self.notch.is_engaged());
        let moving = self.notch.is_moving();
        let result = change(self, window);
        if self.notch.is_engaged() && !engaged {
            window.focus(&self.editor.focus_handle(cx), cx);
        } else if open && !self.notch.is_open() {
            // 下次只是悬停展开时，编辑器里不该还有光标。
            window.focus(&self.focus, cx);
            self.save(cx);
        }
        if self.notch.is_moving() {
            if !moving {
                self.drawn = Instant::now();
            }
            cx.notify();
        }
        result
    }

    fn refresh_theme(&mut self, cx: &mut Context<Self>) {
        let appearance = self.settings.appearance.unwrap_or(self.system);
        let target = Theme::new(appearance, self.settings.accent);
        if target != self.target {
            self.target = target;
            self.theme_shift = Some((self.theme, Instant::now()));
        }
        cx.notify();
    }

    fn tick(&mut self, window: &Window, cx: &mut Context<Self>) {
        let elapsed = self.drawn.elapsed().as_secs_f32();
        self.drawn = Instant::now();
        self.notch.tick(elapsed);
        self.mascot.tick(elapsed);
        if let Some((from, since)) = self.theme_shift {
            let t = (since.elapsed().as_secs_f32() / THEME_SHIFT).min(1.);
            self.theme = from.blend(&self.target, t);
            if t >= 1. {
                self.theme = self.target;
                self.theme_shift = None;
            }
            let theme = self.theme;
            self.editor
                .update(cx, |editor, cx| editor.set_theme(theme, cx));
            self.tabs.update(cx, |tabs, cx| tabs.set_theme(theme, cx));
        }
        if self.notch.is_moving() || self.mascot.is_moving() || self.theme_shift.is_some() {
            window.request_animation_frame();
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick(window, cx);
        self.update_tabs(cx);
        let theme = self.theme;
        let outline = self.notch.outline();
        let reveal = self.notch.reveal();
        let fill = blend(gpui::black(), theme.background, reveal);
        let inset = self.notch.top_inset();
        let panel = self.settings.panel.size();
        // 内容在后半段淡入，展开途中不会看到被切开的文字。
        let content = ((reveal - 0.45) / 0.55).clamp(0., 1.);

        div()
            .size_full()
            .relative()
            .font_family(FONT)
            .text_size(px(15.))
            .line_height(px(22.))
            .text_color(theme.text)
            .key_context("Shell")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)))
            .when(outline.height > 0., |root| {
                root.child(
                    canvas(
                        |_, _, _| {},
                        move |area, (), window, _| {
                            let top = point(area.center().x, area.top());
                            if let Some(path) = outline.path(top) {
                                window.paint_path(path, fill);
                            }
                        },
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .when(content > 0., |root| {
                root.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(px(MARGIN.0 + (panel.0 - outline.width) / 2.))
                        .w(px(outline.width))
                        .h(px(outline.height))
                        .overflow_hidden()
                        .opacity(content)
                        .capture_any_mouse_down(cx.listener(|this, _, window, cx| {
                            this.steer(window, cx, |notch, _| notch.press_inside());
                        }))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px((outline.width - panel.0) / 2.))
                                .w(px(panel.0))
                                .h(px(panel.1))
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex_none()
                                        .pt(px(inset))
                                        .bg(theme.text.opacity(0.07))
                                        .child(self.tabs.clone()),
                                )
                                .child(div().flex_1().min_h_0().child(self.editor.clone())),
                        ),
                )
            })
    }
}

fn system_appearance(window: &Window) -> Appearance {
    match window.appearance() {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
        WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
    }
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

#[cfg(test)]
mod tests;
