//! 界面：刘海窗口和里面的内容。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{
    ActivationPolicy, App, Context, Entity, FocusHandle, Focusable as _, KeyBinding, Menu,
    MenuItem, OsAction, Window, WindowAppearance, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions, actions, bounds, canvas, div, point, prelude::*, px, size,
};
use xhot_editor::{Editor, EditorEvent};
use xhot_ui::theme::blend;
use xhot_ui::{Appearance, FONT, Lang, Theme, shortcut, text_input};

use crate::i18n::texts;
use crate::notch::motion::{CLOSE, Feel, OPEN, Spring};
use crate::notch::platform::{self, Native};
use crate::notch::shape::Outline;
use crate::notch::trigger::{Phase, Seen, Trigger};
use crate::notch::{Cursor, MARGIN, Order, Screen};
use crate::notes::Library;
use crate::settings::{Settings, Summon};

const APP_NAME: &str = "XHot Notes";
/// 停止输入多久后保存。
const SAVE_DELAY: Duration = Duration::from_millis(200);
/// 换主题时颜色过渡多久，秒。
const THEME_SHIFT: f32 = 0.22;
/// 鼠标在刘海附近、或面板没收好时，多久看一次鼠标；平时放慢，几乎不占用。
const WATCHFUL: Duration = Duration::from_millis(16);
const IDLE: Duration = Duration::from_millis(100);
/// 离屏幕顶边多近算「附近」。
const NEAR: f32 = 160.;
/// 多久重新看一次接了哪些显示器。
const SCREEN_CHECK: Duration = Duration::from_secs(1);
/// 鼠标探头时变宽多少。
const PEEK: (f32, f32) = (64., 2.);

actions!(xhot_notes, [Quit, Dismiss]);

pub struct Folders {
    pub notes: PathBuf,
    pub state: PathBuf,
}

/// 从哪里得知鼠标的位置和按键。演示和测试用脚本代替真鼠标。
pub type Eyes = Box<dyn Fn() -> (Option<Cursor>, bool)>;

pub fn real_mouse() -> Eyes {
    Box::new(|| (platform::cursor(), platform::is_pressed()))
}

/// 打开刘海窗口。
pub fn open(folders: Folders, eyes: Eyes, cx: &mut App) {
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
    let area = window_size(&settings);
    let options = WindowOptions {
        kind: WindowKind::PopUp,
        titlebar: None,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(bounds(
            point(px(0.), px(0.)),
            size(px(area.0), px(area.1)),
        ))),
        ..Default::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        cx.new(|cx| Shell::new(folders, settings, window, cx))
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
            let (cursor, pressed) = eyes();
            let step = window.update(cx, |shell, window, cx| {
                shell.watch(cursor, pressed, window, cx)
            });
            let Ok(pause) = step else { break };
            let orders = window.update(cx, |shell, _, _| std::mem::take(&mut shell.orders));
            for order in orders.into_iter().flatten() {
                native.carry_out(&order);
            }
            cx.background_executor().timer(pause).await;
        }
    })
    .detach();
}

/// 能装下面板和四周一圈的窗口。
fn window_size(settings: &Settings) -> (f32, f32) {
    let (width, height) = settings.panel.size();
    (width + MARGIN.0 * 2., height + MARGIN.1)
}

pub struct Shell {
    settings: Settings,
    library: Library,
    editor: Entity<Editor>,
    focus: FocusHandle,

    system: Appearance,
    theme: Theme,
    target: Theme,
    theme_shift: Option<(Theme, Instant)>,

    trigger: Trigger,
    screens: Vec<Screen>,
    screens_seen: Option<Instant>,
    /// 现在在哪块屏上。
    screen: Option<Screen>,
    /// 已经下达过的位置和穿透状态，没变就不重复下达。
    placed: Option<Order>,
    pass_through: bool,
    orders: Vec<Order>,
    pressed: bool,
    watched: Instant,

    width: Spring,
    height: Spring,
    /// 0 是黑色的刘海，1 是主题底色的面板。
    reveal: Spring,
    drawn: Instant,

    pending_save: Option<gpui::Task<()>>,
}

impl Shell {
    fn new(
        folders: Folders,
        settings: Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let system = system_appearance(window);
        let theme = Theme::new(settings.appearance.unwrap_or(system), settings.accent);
        let lang = settings.lang.unwrap_or_else(Lang::system);
        let dir = settings.notes_dir.clone().unwrap_or(folders.notes);
        let library = Library::open(&dir, &folders.state);
        let text = library.text(library.active()).to_owned();
        let editor = cx.new(|cx| Editor::new(&text, theme, window, cx));
        set_menus(lang, cx);

        cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            EditorEvent::Changed => this.on_edit(window, cx),
            EditorEvent::Escaped => this.dismiss(cx),
        })
        .detach();
        cx.observe_window_appearance(window, |this, window, cx| {
            this.system = system_appearance(window);
            this.refresh_theme(cx);
        })
        .detach();
        cx.on_app_quit(|this, cx| {
            this.save(cx);
            async {}
        })
        .detach();

        let now = Instant::now();
        Self {
            settings,
            library,
            editor,
            focus: cx.focus_handle(),
            system,
            theme,
            target: theme,
            theme_shift: None,
            trigger: Trigger::default(),
            screens: Vec::new(),
            screens_seen: None,
            screen: None,
            placed: None,
            pass_through: true,
            orders: Vec::new(),
            pressed: false,
            watched: now,
            width: Spring::new(0.),
            height: Spring::new(0.),
            reveal: Spring::new(0.),
            drawn: now,
            pending_save: None,
        }
    }

    fn on_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.trigger.open(true);
        let text = self.editor.read(cx).text();
        self.library.edit(self.library.active(), text);
        self.pending_save = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            let _ = this.update(cx, |this, cx| this.save(cx));
        }));
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.pending_save = None;
        if let Err(error) = self.library.save() {
            eprintln!("保存失败：{error}");
        }
        cx.notify();
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.trigger.close();
        cx.notify();
    }

    /// 看一眼鼠标，决定展开还是收回。返回多久以后再看。
    fn watch(
        &mut self,
        cursor: Option<Cursor>,
        pressed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Duration {
        let elapsed = self.watched.elapsed().as_secs_f32();
        self.watched = Instant::now();
        let before = self.trigger.phase();
        if self
            .screens_seen
            .is_none_or(|seen| seen.elapsed() >= SCREEN_CHECK)
        {
            self.screens = platform::screens();
            self.screens_seen = Some(Instant::now());
        }
        // 展开着的时候不跟着鼠标换屏幕。
        if before == Phase::Resting && !self.is_moving() {
            self.settle_on_screen(cursor.as_ref());
        }

        let near = cursor.as_ref().is_some_and(|cursor| cursor.at.1 < NEAR);
        let over = self.is_over(cursor.as_ref());
        let busy = self.editor.read(cx).is_busy();
        // 看不见的刘海不响应悬停，否则像是凭空弹出来。
        let summon = if self.is_invisible() {
            Summon::Manual
        } else {
            self.settings.summon
        };
        self.trigger.advance(elapsed, Seen { over, busy }, summon);
        if pressed && !self.pressed {
            if over && self.trigger.phase() != Phase::Resting {
                self.trigger.press();
            } else if !over {
                self.trigger.press_outside(busy);
            }
        }
        self.pressed = pressed;

        let phase = self.trigger.phase();
        if phase != before {
            self.change_phase(before, phase, window, cx);
        }
        // 只有鼠标在形状上时窗口才接鼠标，四周的透明部分不挡底下的东西。
        let pass_through = !over || phase == Phase::Resting;
        if pass_through != self.pass_through {
            self.pass_through = pass_through;
            self.orders.push(Order::PassThrough(pass_through));
        }
        if near || phase != Phase::Resting || self.is_moving() {
            WATCHFUL
        } else {
            IDLE
        }
    }

    fn settle_on_screen(&mut self, cursor: Option<&Cursor>) {
        let find = |id: &str| self.screens.iter().find(|screen| screen.id == id);
        let fixed = self.settings.display.as_deref().and_then(find);
        let followed = cursor.and_then(|cursor| find(&cursor.screen));
        let primary = self.screens.iter().find(|screen| screen.primary);
        let Some(screen) = fixed.or(followed).or(primary).cloned() else {
            return;
        };
        let place = Order::Place {
            screen: screen.id.clone(),
            size: window_size(&self.settings),
        };
        if self.placed.as_ref() != Some(&place) {
            let (width, height) = screen.resting();
            self.width = Spring::new(width);
            self.height = Spring::new(height);
            self.orders.push(place.clone());
            self.placed = Some(place);
        }
        self.screen = Some(screen);
    }

    fn is_over(&self, cursor: Option<&Cursor>) -> bool {
        let (Some(cursor), Some(screen)) = (cursor, &self.screen) else {
            return false;
        };
        let slack = if self.trigger.phase() == Phase::Open {
            10.
        } else {
            0.
        };
        cursor.screen == screen.id
            && self
                .outline()
                .contains((cursor.at.0 - screen.size.0 / 2., cursor.at.1), slack)
    }

    fn change_phase(
        &mut self,
        before: Phase,
        phase: Phase,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(screen) = &self.screen else { return };
        let rest = screen.resting();
        let (width, height) = match phase {
            Phase::Resting => rest,
            Phase::Peeking => (rest.0 + PEEK.0, rest.1 + PEEK.1),
            Phase::Open => self.settings.panel.size(),
        };
        self.width.aim(width);
        self.height.aim(height);
        self.reveal.aim(if phase == Phase::Open { 1. } else { 0. });
        if phase == Phase::Open {
            self.orders.push(Order::TakeKeyboard);
            window.focus(&self.editor.focus_handle(cx), cx);
        } else if before == Phase::Open {
            self.orders.push(Order::ReturnKeyboard);
            self.save(cx);
        }
        self.drawn = Instant::now();
        cx.notify();
    }

    /// 屏幕没有真刘海，又选了不画。
    fn is_invisible(&self) -> bool {
        let bare = self.screen.as_ref().is_none_or(|s| s.notch.is_none());
        bare && !self.settings.drawn_notch
    }

    fn is_moving(&self) -> bool {
        self.width.is_moving() || self.height.is_moving() || self.reveal.is_moving()
    }

    fn feel(&self) -> Feel {
        if self.trigger.phase() == Phase::Resting {
            CLOSE
        } else {
            OPEN
        }
    }

    fn outline(&self) -> Outline {
        let reveal = self.reveal.value.clamp(0., 1.);
        Outline {
            width: self.width.value,
            height: self.height.value,
            ear: 6. + 6. * reveal,
            corner: 10. + 14. * reveal,
        }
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
        let feel = self.feel();
        self.width.advance(elapsed, feel, 300.);
        self.height.advance(elapsed, feel, 300.);
        self.reveal.advance(elapsed, feel, 1.);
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
        }
        if self.is_moving() || self.theme_shift.is_some() {
            window.request_animation_frame();
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick(window, cx);
        let theme = self.theme;
        let outline = self.outline();
        let reveal = self.reveal.value.clamp(0., 1.);
        let fill = blend(gpui::black(), theme.background, reveal);
        let resting = self.screen.as_ref().map(Screen::resting);
        let panel = self.settings.panel.size();
        // 收着时没有真刘海、又不让画，就什么都不画。
        let hidden =
            self.is_invisible() && !self.is_moving() && self.trigger.phase() == Phase::Resting;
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
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.dismiss(cx)))
            .when(!hidden, |root| {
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
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px((outline.width - panel.0) / 2.))
                                .w(px(panel.0))
                                .h(px(panel.1))
                                .pt(px(resting.map_or(0., |size| size.1)))
                                .child(self.editor.clone()),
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
