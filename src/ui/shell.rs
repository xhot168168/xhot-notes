//! 面板本身：状态、刘海怎么跟着动、各部分怎么拼在一起。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use futures::channel::mpsc::UnboundedSender;
use gpui::{
    App, Bounds, ContentMask, Context, DispatchPhase, Entity, FocusHandle, Focusable as _,
    ScrollDelta, ScrollEvent, Task, Window, WindowAppearance, canvas, div, point, prelude::*, px,
    size,
};
use xhot_editor::{Editor, EditorEvent};
use xhot_ui::sun_moon::SunMoon;
use xhot_ui::theme::blend;
use xhot_ui::{Appearance, FONT, Lang, Theme};

use super::all_notes::AllNotes;
use super::genie::{self, Snapshot};
use super::headline::{Flight, Headline};
use super::mascot::{Mascot, Mood};
use super::puff::Puff;
use super::settings_page::SettingsPage;
use super::shelf::ShelfRow;
use super::swipe::Swipe;
use super::tabs::{self, TabBar};
use super::toast::Toast;
use super::writing::{Saved, file_of, starting_folder};
use super::{
    AllNotesKey, Call, CloseNote, Dismiss, Folders, NewNote, NextTab, OpenSettings, PreviousTab,
    footer, set_menus,
};
use crate::i18n::{Texts, texts};
use crate::notch::hotkey::{self, Hotkey};
use crate::notch::motion::{Feel, Spring};
use crate::notch::state::Notch;
use crate::notch::{Eyes, MARGIN, Order, Screen};
use crate::notes::{Library, NoteId};
use crate::settings::Settings;
use crate::shelf::Shelf;
use crate::tray::{self, Tray};

/// 换主题时颜色过渡多久，秒。
const THEME_SHIFT: f32 = 0.22;
/// 页面滑进滑出。
const SLIDE: Feel = Feel {
    response: 0.28,
    damping: 1.,
};
/// 触控板多久没动静就当手指离开了：系统偶尔不说。
const SWIPE_REST: Duration = Duration::from_millis(350);
/// 点托盘图标时，面板可能刚因为「点了外面」收起，这么近的都算同一下。
const SAME_CLICK: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Notes,
    Settings,
    AllNotes,
}

pub struct Shell {
    pub(super) settings: Settings,
    /// 设置存在哪个目录。
    pub(super) state_dir: PathBuf,
    pub(super) default_notes: PathBuf,
    pub(super) notes_dir: PathBuf,
    pub(super) library: Library,
    pub(super) editor: Entity<Editor>,
    /// 编辑器里是哪一篇。和当前笔记对不上时绝不能存，否则会写进另一篇。
    pub(super) shown: NoteId,
    pub(super) tabs: Entity<TabBar>,
    pub(super) all_notes: Entity<AllNotes>,
    pub(super) settings_page: SettingsPage,
    pub(super) toast: Option<Toast>,
    pub(super) shelf: ShelfRow,

    page: Page,
    /// 滑出去的途中还要画着的那一页。
    drawn_page: Page,
    /// 0 是笔记，1 是别的页面。
    slide: Spring,
    swipe: Swipe,
    swipe_rest: Option<Task<()>>,

    pub(super) mascot: Mascot,
    mascot_moved: Instant,
    /// 静止之后叫醒它眨眼。
    mascot_wake: Option<Task<()>>,
    /// 因为收起面板而存下了内容，正在刘海里说一声。
    pub(super) announced: bool,
    /// 探头时右侧的笔记标题，和展开时正飞向标签的那个。
    /// 上次收起时拍下的面板，展开和收起的途中用。
    pub(super) snapshot: Option<Snapshot>,
    pub(super) headline: Option<Headline>,
    pub(super) flight: Option<Flight>,
    pub(super) saved: Saved,
    /// XHot 头顶正冒着的「已保存」。
    pub(super) puff: Option<Puff>,
    /// 上一次冒字是什么时候。
    pub(super) puffed: Option<Instant>,
    pub(super) pending_save: Option<Task<()>>,
    pub(super) polled: Instant,
    focus: FocusHandle,

    system: Appearance,
    pub(super) theme: Theme,
    pub(super) target: Theme,
    theme_shift: Option<(Theme, Instant)>,
    pub(super) sun_moon: SunMoon,

    pub(super) notch: Notch,
    pub(super) hotkey: Hotkey,
    pub(super) eyes: Box<dyn Eyes>,
    calls: UnboundedSender<Call>,
    /// 上次看外面是什么时候。
    pub(super) watched: Instant,
    /// 上次画动画是什么时候；没在动时是空的。
    drawn: Option<Instant>,
    closed: Option<Instant>,
    /// 系统的选文件夹窗口开着。
    pub(super) picking: bool,
    tray: Option<Tray>,
    /// 按下托盘图标时面板是不是开着。
    tray_found_open: bool,
}

impl Shell {
    pub(super) fn new(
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
        let (dir, found) = starting_folder(settings.notes_dir.as_deref(), &folders.notes);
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
            let file_of = move |id, cx: &mut App| file_of(&shell, id, cx);
            TabBar::new(shown, theme, lang, Box::new(file_of))
        });
        cx.subscribe(&tabs, |this, _, event, cx| this.on_tab(event, cx))
            .detach();
        let all_notes = cx.new(|cx| AllNotes::new(theme, lang, cx));
        cx.subscribe_in(&all_notes, window, |this, _, event, window, cx| {
            this.on_all_notes(*event, window, cx);
        })
        .detach();
        cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            EditorEvent::Changed => this.on_edit(window, cx),
            EditorEvent::Escaped => this.dismiss_panel(window, cx),
        })
        .detach();
        cx.observe_window_appearance(window, |this, window, cx| {
            this.system = system_appearance(window);
            this.refresh_theme(cx);
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            // 切去了别的程序：再录就会录到别处的按键，也收不回去。
            if !window.is_window_active() {
                this.stop_recording(cx);
            }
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
            // Windows 上不主动去掉，图标会一直留到鼠标划过。
            this.tray = None;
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
        let mut shell = Self {
            notch: Notch::new(settings.clone()),
            settings,
            shelf: ShelfRow::new(Shelf::load(&folders.state)),
            state_dir: folders.state,
            default_notes: folders.notes,
            notes_dir: dir,
            library,
            editor,
            shown,
            tabs,
            all_notes,
            settings_page: SettingsPage::default(),
            toast: None,
            page: Page::Notes,
            drawn_page: Page::Settings,
            slide: Spring::new(0.),
            swipe: Swipe::default(),
            swipe_rest: None,
            mascot: Mascot::default(),
            mascot_moved: now,
            mascot_wake: None,
            announced: false,
            snapshot: None,
            headline: None,
            flight: None,
            saved: Saved::Yes,
            puff: None,
            puffed: None,
            pending_save: None,
            polled: now,
            focus: cx.focus_handle(),
            system,
            theme,
            target: theme,
            theme_shift: None,
            sun_moon: SunMoon::new(theme.appearance == Appearance::Light),
            hotkey,
            eyes,
            calls,
            watched: now,
            drawn: None,
            closed: None,
            picking: false,
            tray: None,
            tray_found_open: false,
        };
        if !found && let Some(dir) = &shell.settings.notes_dir {
            let text = (shell.texts().folder_fallback)(&dir.display().to_string());
            shell.say(text, false, cx);
        }
        shell
    }

    /// 托盘图标要等程序启动完成才能建。
    pub(super) fn add_tray(&mut self) {
        let calls = self.calls.clone();
        let tray = Tray::new(self.lang(), move |event| {
            let _ = calls.unbounded_send(Call::Tray(event));
        });
        match tray {
            Ok(tray) => self.tray = Some(tray),
            Err(error) => eprintln!("放不了托盘图标：{error}"),
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub(super) fn lang(&self) -> Lang {
        self.settings.lang.unwrap_or_else(Lang::system)
    }

    pub(super) fn texts(&self) -> &'static Texts {
        texts(self.lang())
    }

    /// 接着的显示器，给设置里「固定在哪块」列出来选。
    pub fn screens(&self) -> &[Screen] {
        self.notch.screens()
    }

    pub fn hotkey_status(&self) -> hotkey::Status {
        self.hotkey.status()
    }

    pub fn page(&self) -> Page {
        self.page
    }

    /// 给演示用。
    pub fn tab_bar(&self) -> &Entity<TabBar> {
        &self.tabs
    }

    /// 当前是空笔记时返回它的编号，给演示用。
    pub fn shown_blank(&self) -> Option<NoteId> {
        self.is_blank().then_some(self.shown)
    }

    pub(super) fn is_open(&self) -> bool {
        self.notch.is_open()
    }

    /// 改设置并存盘，外观、刘海和快捷键立即生效。
    /// 换笔记文件夹用 [`Self::change_notes_dir`]，这里只记下位置。
    pub fn change_settings(
        &mut self,
        change: impl FnOnce(&mut Settings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let old = self.settings.clone();
        let old_lang = self.lang();
        change(&mut self.settings);
        if self.settings == old {
            return;
        }
        if let Err(error) = self.settings.save(&self.state_dir) {
            self.say_failed(&error, cx);
        }
        if self.settings.hotkey != old.hotkey {
            self.hotkey.set(self.settings.hotkey.as_deref());
        }
        let lang = self.lang();
        if lang != old_lang {
            self.editor
                .update(cx, |editor, cx| editor.set_lang(lang, cx));
            self.tabs.update(cx, |tabs, cx| tabs.set_lang(lang, cx));
            self.all_notes
                .update(cx, |page, cx| page.set_lang(lang, cx));
            if let Some(tray) = &self.tray {
                tray.set_lang(lang);
            }
            set_menus(lang, cx);
        }
        let settings = self.settings.clone();
        self.steer(window, cx, |notch, _| notch.set_settings(settings));
        self.refresh_theme(cx);
    }

    /// 换到另一页，在面板里滑过去。
    pub fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if page != self.page {
            self.stop_recording(cx);
            self.page = page;
            self.slide.aim(if page == Page::Notes { 0. } else { 1. });
            match page {
                Page::Notes => {}
                Page::Settings => {
                    self.settings_page.scroll.set_offset(point(px(0.), px(0.)));
                    self.settings_page.refresh();
                }
                Page::AllNotes => {
                    self.all_notes.update(cx, |page, cx| page.clear(cx));
                    self.list_notes(true, cx);
                }
            }
            if page != Page::Notes {
                self.drawn_page = page;
            }
        }
        self.focus_page(window, cx);
        cx.notify();
    }

    /// 键盘给当前这一页。没点进来时面板只是悬停展开，不该有光标。
    fn focus_page(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = match self.page {
            _ if !self.notch.is_engaged() => self.focus.clone(),
            Page::Notes => self.editor.focus_handle(cx),
            Page::Settings => self.focus.clone(),
            Page::AllNotes => self.all_notes.focus_handle(cx),
        };
        window.focus(&focus, cx);
    }

    /// 展开并拿到键盘；已经在编辑时收起。快捷键和托盘用。
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let busy = self.is_busy(cx);
        self.steer(window, cx, |notch, window| {
            notch.toggle(busy, window.is_window_active());
        });
    }

    /// 展开并拿到键盘；已经这样就不动。
    fn summon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !(self.notch.is_engaged() && window.is_window_active()) {
            self.toggle(window, cx);
        }
    }

    pub(super) fn dismiss_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let busy = self.is_busy(cx);
        self.steer(window, cx, |notch, _| notch.dismiss(busy));
    }

    /// Esc：先退回笔记，再按才收起。
    fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Notes {
            self.dismiss_panel(window, cx);
        } else {
            self.go(Page::Notes, window, cx);
        }
    }

    fn close_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Notes {
            self.on_tab(&tabs::TabEvent::Close(self.library.active()), cx);
        } else {
            self.go(Page::Notes, window, cx);
        }
    }

    pub(super) fn answer(&mut self, call: Call, window: &mut Window, cx: &mut Context<Self>) {
        match call {
            Call::Now => {}
            Call::Toggle => self.toggle(window, cx),
            Call::Tray(event) => match event {
                tray::Event::Press => {
                    let just_closed = self.closed.is_some_and(|at| at.elapsed() < SAME_CLICK);
                    self.tray_found_open = self.is_open() || just_closed;
                }
                tray::Event::Click if std::mem::take(&mut self.tray_found_open) => {
                    self.dismiss_panel(window, cx);
                }
                tray::Event::Click | tray::Event::Open => self.summon(window, cx),
                tray::Event::New => {
                    self.summon(window, cx);
                    self.new_note(window, cx);
                }
                tray::Event::Settings => {
                    self.summon(window, cx);
                    self.go(Page::Settings, window, cx);
                }
                tray::Event::Quit => cx.quit(),
            },
        }
    }

    /// 这时不能收回：组字、开着菜单、拖着东西。
    pub(super) fn is_busy(&self, cx: &App) -> bool {
        cx.has_active_drag() || self.is_occupied(cx)
    }

    /// 正把标签或暂存的文件往外拖。
    pub(super) fn is_dragging_out(&self, cx: &App) -> bool {
        self.shelf.is_busy() || self.tabs.read(cx).is_dragging()
    }

    pub(super) fn is_occupied(&self, cx: &App) -> bool {
        self.editor.read(cx).is_busy()
            || self.tabs.read(cx).is_busy()
            || self.shelf.is_busy()
            || self.settings_page.is_recording()
            || self.all_notes.read(cx).is_composing(cx)
    }

    /// 让主循环马上看一眼，把排好的窗口操作执行掉。
    fn call_now(&self) {
        let _ = self.calls.unbounded_send(Call::Now);
    }

    /// 看一眼外面。返回多久以后再看，和要对窗口做的事。
    pub(super) fn watch(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Duration, Vec<Order>) {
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
        let (open, engaged) = (self.is_open(), self.notch.is_engaged());
        let peeking = self.notch.is_peeking();
        let result = change(self, window);
        if !open && self.is_open() {
            self.announced = false;
            // 上次停在别的页面，再展开时还是先看到笔记；去选文件夹的除外。
            if !self.picking && self.page != Page::Notes {
                self.page = Page::Notes;
                self.slide = Spring::new(0.);
            }
            self.check_snapshot(window, cx);
            self.launch_headline(cx);
            self.toast_seen(cx);
            self.check_shelf(cx);
        }
        if self.notch.is_engaged() && !engaged {
            self.focus_page(window, cx);
        } else if open && !self.is_open() {
            self.closed = Some(Instant::now());
            // 要赶在下面改动界面之前。
            self.take_snapshot(window, cx);
            self.stop_recording(cx);
            // 下次只是悬停展开时，编辑器里不该还有光标。
            window.focus(&self.focus, cx);
            self.puff = None;
            self.announced = self.save(cx);
            if self.announced {
                self.set_mood(Mood::Happy);
                self.notch.announce();
            }
        }
        if self.notch.is_peeking() && !peeking {
            self.advance_mascot();
            self.mascot.glance();
            self.start_headline();
        }
        if self.notch.is_moving() {
            cx.notify();
        }
        result
    }

    /// 表情按真实时间走，换表情前先补上中间过去的时间。
    pub(super) fn set_mood(&mut self, mood: Mood) {
        self.advance_mascot();
        self.mascot.set_mood(mood);
    }

    pub(super) fn nod(&mut self) {
        self.advance_mascot();
        self.mascot.nod();
    }

    fn advance_mascot(&mut self) {
        // 看不见的时候没人叫它，再久也不会错过什么。
        let elapsed = self.mascot_moved.elapsed().as_secs_f32().min(60.);
        self.mascot_moved = Instant::now();
        self.mascot.tick(elapsed);
    }

    /// 底栏或刘海里看得见 XHot。
    fn sees_mascot(&self) -> bool {
        self.is_peeking() || self.notch.reveal() > 0. && self.page == Page::Notes
    }

    fn refresh_theme(&mut self, cx: &mut Context<Self>) {
        let appearance = self.settings.appearance.unwrap_or(self.system);
        let target = Theme::new(appearance, self.settings.accent);
        if target != self.target {
            self.target = target;
            self.theme_shift = Some((self.theme, Instant::now()));
            self.sun_moon.set(appearance == Appearance::Light);
        }
        cx.notify();
    }

    #[cfg(test)]
    pub(super) fn finish_slide(&mut self) {
        self.slide = Spring::new(self.slide.target());
    }

    /// 动画往前走一步，还在动就约下一帧。
    fn tick(&mut self, window: &Window, cx: &mut Context<Self>) {
        // 停了很久以后的第一帧从零算起，不然会一步跳过去。
        let now = Instant::now();
        let elapsed = self.drawn.map_or(0., |at| (now - at).as_secs_f32());
        self.notch.tick(elapsed);
        self.slide.advance(elapsed, SLIDE, 1.);
        self.swipe.tick(elapsed);
        self.shelf.tick(elapsed);
        if let Some(toast) = &mut self.toast {
            toast.tick(elapsed);
            if toast.is_gone() {
                self.toast = None;
            }
        }
        if let Some(puff) = &mut self.puff {
            puff.tick(elapsed);
            if puff.is_gone() {
                self.puff = None;
            }
        }
        self.advance_mascot();
        let rolling = self.tick_headline(elapsed, window, cx);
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
            self.all_notes
                .update(cx, |page, cx| page.set_theme(theme, cx));
        }
        let sees_mascot = self.sees_mascot();
        let still = sees_mascot && !self.mascot.is_moving();
        let wake = self.mascot.next_wake().filter(|_| still);
        self.mascot_wake = wake.map(|wait| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
        });
        let moving = self.notch.is_moving()
            || self.slide.is_moving()
            || self.swipe.is_moving() && !self.swipe.is_held()
            || self.shelf.is_moving()
            || self.toast.as_ref().is_some_and(Toast::is_moving)
            || self.is_open() && self.toast.as_ref().is_some_and(Toast::is_counting)
            || self.puff.is_some()
            || rolling
            || sees_mascot && self.mascot.is_moving()
            || self.theme_shift.is_some()
            || self.sun_moon.is_moving() && self.page == Page::Settings;
        self.drawn = moving.then_some(now);
        if moving {
            window.request_animation_frame();
        }
    }

    /// 触控板在编辑区滑动。返回要不要拦下，不让编辑器跟着滚。
    pub(super) fn on_swipe(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) -> bool {
        // 滚轮一格一格的，不是手指在滑。
        let ScrollDelta::Pixels(delta) = event.delta else {
            return false;
        };
        let delta = (delta.x.into(), delta.y.into());
        let moved = self
            .swipe
            .scroll(delta, event.touch_phase, self.neighbours());
        if let Some(turn) = moved.turn {
            self.turn(turn, cx);
        }
        if self.swipe.is_held() {
            self.swipe_rest = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SWIPE_REST).await;
                let _ = this.update(cx, |this, cx| {
                    this.swipe.release();
                    cx.notify();
                });
            }));
        } else {
            self.swipe_rest = None;
        }
        if moved.taken {
            cx.notify();
        }
        moved.taken
    }

    fn render_editor(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shell = cx.entity();
        let offset = self.swipe.offset();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(offset))
                    .size_full()
                    .opacity(1. - (offset.abs() / 90.).min(0.6))
                    .child(self.editor.clone()),
            )
            .child(
                // 要抢在编辑器前面看：它滚动后就不再往外传，横竖就判断不准了。
                canvas(
                    |_, _, _| {},
                    move |area, (), window, _| {
                        window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture
                                && area.contains(&event.position)
                                && shell.update(cx, |shell, cx| {
                                    shell.page == Page::Notes && shell.on_swipe(event, cx)
                                })
                            {
                                cx.stop_propagation();
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
    }

    /// 面板里的全部内容，按面板最终的大小排好。
    fn render_panel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let slide = self.slide.value.clamp(0., 1.);
        // 先淡出再淡入，两页的字不会叠在一起。
        let notes = (1. - slide * 2.2).max(0.);
        let page = ((slide - 0.3) / 0.7).max(0.);
        let inset = self.notch.top_inset();
        let layer = || {
            div()
                .absolute()
                .top_0()
                .size_full()
                .flex()
                .flex_col()
                .pt(px(inset))
        };
        let bottom = if self.page == Page::Notes {
            footer::HEIGHT + self.shelf.height() + 10.
        } else {
            16.
        };
        div()
            .relative()
            .size_full()
            .when(notes > 0., |panel| {
                panel.child(
                    layer()
                        .left(px(-22. * slide))
                        .opacity(notes)
                        .child(div().flex_none().child(self.tabs.clone()))
                        .child(self.render_editor(cx))
                        .children(self.render_shelf(cx))
                        .child(self.render_footer(cx)),
                )
            })
            .when(page > 0., |panel| {
                let layer = layer().left(px(34. * (1. - slide))).opacity(page).occlude();
                let body = div().flex_1().min_h_0();
                panel.child(if self.drawn_page == Page::AllNotes {
                    layer
                        .child(self.render_page_header(self.texts().all_notes, cx))
                        .child(body.child(self.all_notes.clone()))
                } else {
                    layer
                        .child(self.render_page_header(self.texts().settings, cx))
                        .child(body.child(self.render_settings(cx)))
                })
            })
            .children(self.render_toast(bottom, cx))
            .child(self.render_catcher(self.notch.outline().corner, cx))
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick(window, cx);
        self.update_tabs(cx);
        // 点标签或空白处时，焦点会落到最外层，转给这一页该收键盘的地方。
        if self.focus.is_focused(window) {
            self.focus_page(window, cx);
        }
        let theme = self.theme;
        let outline = self.notch.outline();
        let fill = blend(gpui::black(), theme.background, self.tint());
        let panel = self.settings.panel.size();
        let content = self.content_opacity();
        let picture = self.moving_picture();
        // 标题正飞向标签栏，画面里的那一条不画，不然会有两个。
        let skip = if self.flight.is_some() {
            self.notch.top_inset() + tabs::HEIGHT
        } else {
            0.
        };
        // 标签栏那一条深一些，连同两侧的反向圆角一起上色。
        // 画面里已经有这一条；标题飞着、画面没画它时，要先露出来等着。
        let banded = if self.flight.is_some() {
            content.max(self.notch.reveal().powi(2))
        } else {
            content
        };
        let band = theme.text.opacity(0.07 * banded);
        // 漏斗还没完全张开时，内容不能露到肩膀外面。
        let inside = outline.body(self.notch.top_inset());
        let band_height = self.notch.top_inset() + tabs::HEIGHT;

        div()
            .size_full()
            .relative()
            .font_family(FONT)
            .text_size(px(15.))
            .line_height(px(22.))
            .text_color(theme.text)
            .key_context("Shell")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.step_back(window, cx)))
            .on_action(cx.listener(|this, _: &NewNote, window, cx| this.new_note(window, cx)))
            .on_action(cx.listener(|this, _: &CloseNote, window, cx| this.close_note(window, cx)))
            .on_action(cx.listener(|this, _: &NextTab, _, cx| this.cycle(1, cx)))
            .on_action(cx.listener(|this, _: &PreviousTab, _, cx| this.cycle(-1, cx)))
            .on_action(cx.listener(|this, _: &AllNotesKey, window, cx| {
                this.go(Page::AllNotes, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.go(Page::Settings, window, cx);
            }))
            .when(outline.height > 0., |root| {
                root.child(
                    canvas(
                        |_, _, _| {},
                        move |area, (), window, _| {
                            let top = point(area.center().x, area.top());
                            let Some(path) = outline.path(top) else {
                                return;
                            };
                            window.paint_path(path.clone(), fill);
                            let strip =
                                Bounds::new(area.origin, size(area.size.width, px(band_height)));
                            window.with_content_mask(
                                Some(ContentMask { bounds: strip }),
                                |window| {
                                    window.paint_path(path, band);
                                },
                            );
                        },
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .children(picture.map(|(image, opacity)| {
                canvas(
                    |_, _, _| {},
                    move |area, (), window, _| {
                        let top = point(area.center().x, area.top());
                        genie::paint(&image, &outline, panel.1, skip, top, window);
                    },
                )
                .absolute()
                .size_full()
                .opacity(opacity)
            }))
            .children(self.render_peek())
            .when(content > 0., |root| {
                root.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(px(MARGIN.0 + (panel.0 - inside) / 2.))
                        .w(px(inside))
                        .h(px(outline.height))
                        .overflow_hidden()
                        .opacity(content)
                        .capture_any_mouse_down(cx.listener(|this, _, window, cx| {
                            this.stop_recording(cx);
                            this.steer(window, cx, |notch, _| notch.press_inside());
                        }))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px((inside - panel.0) / 2.))
                                .w(px(panel.0))
                                .h(px(panel.1))
                                .child(self.render_panel(cx)),
                        ),
                )
            })
            .when(outline.funnel.is_some(), |root| {
                root.child(
                    canvas(
                        |_, _, _| {},
                        move |area, (), window, _| {
                            let top = point(area.center().x, area.top());
                            if let Some(path) = outline.path(top) {
                                genie::paint_shade(&outline, path, window);
                            }
                        },
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .children(self.render_headline(
                fill,
                blend(fill, theme.text, 0.07 * banded),
                window,
                cx,
            ))
    }
}

fn system_appearance(window: &Window) -> Appearance {
    match window.appearance() {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
        WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
    }
}
