//! 标签栏。只管显示和手势，增删改名都发事件出去，由外面去做。
//!
//! 位置全由自己算好再摆，这样宽度、换位、滚动才能一起平滑地动。

pub(super) mod card;
mod drag;
mod layout;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, Entity, EventEmitter, FileDropEvent,
    FocusHandle, Focusable as _, FontWeight, Hsla, MouseButton, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, ScrollEvent, SharedString,
    Subscription, TextRun, Window, canvas, div, font, linear_color_stop, linear_gradient, point,
    prelude::*, px, size,
};
use xhot_ui::menu::{Menu, MenuEvent, MenuItem};
use xhot_ui::ripple::ripple;
use xhot_ui::text_input::{InputEvent, TextInput};
use xhot_ui::theme::blend;
use xhot_ui::widgets::{icon, pressable, pressable_on};
use xhot_ui::{FONT, Lang, Theme, icons};

use self::drag::{Drag, Landing};
use self::layout::Want;
use crate::i18n::texts;
use crate::notch::MARGIN;
use crate::notch::motion::{Feel, Spring};
use crate::notes::NoteId;

/// 标签栏的高度，不含刘海那一条。
pub const HEIGHT: f32 = 36.;

const TAB: f32 = 28.;
const TOP: f32 = HEIGHT - TAB;
const CORNER: f32 = 8.;
/// 当前标签底部两侧的反向圆角。
const FOOT: f32 = 10.;
pub const TEXT: f32 = 14.;
/// 标题一行多高。
pub const LINE: f32 = 20.;
/// 标题左边、右边留多少；有 × 时右边留得多些。
const LEFT: f32 = 12.;
const RIGHT: f32 = 10.;
const CLOSE: f32 = 16.;
/// × 离标题和右边各多远，压到最窄时收紧一些，多露点标题。
const CLOSE_GAP: (f32, f32) = (4., 8.);
const CLOSE_GAP_NARROW: (f32, f32) = (2., 4.);
/// 标题放不下时，右端多长的一段渐隐。
const FADE: f32 = 18.;
/// 比原本窄这么多就算压到底了。
const SQUEEZE: f32 = 47.;
/// 压得比这窄的标签悬停时不出 ×，不然标题就看不见了。
const ROOM_FOR_CLOSE: f32 = 84.;
/// 改名时至少这么宽，不然没法打字。
const RENAMING: f32 = 160.;

/// 第一个标签离左边多远。
const LEAD: f32 = 14.;
const PLUS: f32 = 26.;
const EDGE: f32 = 8.;
const ARROW: f32 = 20.;
const ARROW_STEP: f32 = 100.;
/// 淡入淡出，秒。
const HOVER: f32 = 0.25;
/// 位置和宽度的动画，不回弹。
const GLIDE: Feel = Feel {
    response: 0.26,
    damping: 1.,
};
/// 名字最多多少个字，文件名再长系统也不收。
const NAME_LIMIT: usize = 80;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: NoteId,
    /// 空笔记是空字符串，由标签栏显示成「新笔记」。
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabEvent {
    Activate(NoteId),
    Close(NoteId),
    New,
    /// 挪到第几个，按挪走之后的顺序算。
    Reorder(NoteId, usize),
    Rename(NoteId, String),
    Duplicate(NoteId),
    Delete(NoteId),
    /// 拖到别的程序那里放下了，或者在外面取消了。
    DraggedOut,
}

/// 要把标签拖成文件时，存好最新内容并给出它的路径。空笔记没有文件。
pub type FileOf = Box<dyn Fn(NoteId, &mut App) -> Option<PathBuf>>;

/// 标题在窗口里的位置：左上角，和最多能露出多宽。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleSpot {
    pub left: f32,
    pub top: f32,
    pub room: f32,
}

/// 标题排成一行有多宽。
pub fn text_width(text: SharedString, size: f32, window: &Window) -> f32 {
    let mut font = font(FONT);
    font.weight = FontWeight::MEDIUM;
    let run = TextRun {
        len: text.len(),
        font,
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text, px(size), &[run], None);
    f32::from(line.width()).ceil()
}

/// 屏幕上的一个标签，包括正在缩回去的。
struct Slot {
    id: NoteId,
    title: SharedString,
    /// 标题排出来多宽，标题变了要重新量。
    text_width: Option<f32>,
    /// 从第一个标签的左边算起，不含滚动。
    x: Spring,
    width: Spring,
    /// 悬停的进度，匀速从 0 到 1。
    hover: f32,
    /// 刚加进来，还没摆过。
    new: bool,
    /// 已经关了，正在缩回去。
    leaving: bool,
}

impl Slot {
    /// 不挤的时候有多宽：跟着标题走，两侧留白，右边给 × 留位置。
    fn natural(&self) -> f32 {
        let title = self.text_width.unwrap_or(0.).min(layout::TITLE);
        (LEFT + title + CLOSE_GAP.0 + CLOSE + CLOSE_GAP.1).max(layout::MIN)
    }

    fn new(tab: &Tab) -> Self {
        Self {
            id: tab.id,
            title: tab.title.clone().into(),
            text_width: None,
            x: Spring::new(0.),
            width: Spring::new(0.),
            hover: 0.,
            new: true,
            leaving: false,
        }
    }

    /// 进来时先快后慢，出去时先慢后快，中途掉头不跳。
    fn glow(&self) -> f32 {
        1. - (1. - self.hover).powi(2)
    }
}

/// 标签露出来的那一段，横坐标从标签栏左边算起。
#[derive(Clone, Copy, Default)]
struct View {
    left: f32,
    right: f32,
    /// 放不下，要滚动。
    overflow: bool,
    max_scroll: f32,
}

struct OpenMenu {
    id: NoteId,
    menu: Entity<Menu>,
    _events: Subscription,
}

struct Rename {
    id: NoteId,
    input: Entity<TextInput>,
    original: String,
    /// 改完把键盘还给谁。
    previous: Option<FocusHandle>,
    _listeners: [Subscription; 2],
}

pub struct TabBar {
    tabs: Vec<Tab>,
    active: NoteId,
    theme: Theme,
    lang: Lang,
    file_of: FileOf,

    slots: Vec<Slot>,
    /// 标签栏在窗口里的位置，画过一次才知道。
    bar: Bounds<Pixels>,
    view: View,
    /// 第一个标签的左边，从标签栏左边算起，不含滚动。
    origin: Spring,
    scroll: Spring,
    plus: Spring,
    /// 直接摆到位，不要动画。
    snap: bool,
    /// 要滚到看得见的标签。
    reveal: Option<NoteId>,
    /// 连着点 × 时各标签保持的宽度。
    frozen: Option<HashMap<NoteId, f32>>,
    /// 上一帧动画的时刻，静止时没有。
    ticked: Option<Instant>,

    /// 鼠标在标签栏上的位置，不在时没有。
    mouse: Option<Point<Pixels>>,
    /// 上次在哪里按下。GPUI 要等鼠标动了才说开始拖，那时已经偏了一点。
    pressed: Point<Pixels>,
    /// 上一次点的是谁。关掉一个后补上来的标签不该被当成双击。
    clicked: Option<NoteId>,
    menu: Option<OpenMenu>,
    rename: Option<Rename>,
    drag: Option<Drag>,
    landing: Option<Landing>,
    /// 当前标签的标题正从刘海里飞过来，先空着；里面是其余的东西浮现了多少。
    lent: Option<f32>,
}

impl EventEmitter<TabEvent> for TabBar {}

impl TabBar {
    pub fn new(active: NoteId, theme: Theme, lang: Lang, file_of: FileOf) -> Self {
        Self {
            tabs: Vec::new(),
            active,
            theme,
            lang,
            file_of,
            slots: Vec::new(),
            bar: Bounds::default(),
            view: View::default(),
            origin: Spring::new(0.),
            scroll: Spring::new(0.),
            plus: Spring::new(0.),
            snap: true,
            reveal: Some(active),
            frozen: None,
            ticked: None,
            mouse: None,
            pressed: Point::default(),
            clicked: None,
            menu: None,
            rename: None,
            drag: None,
            landing: None,
            lent: None,
        }
    }

    /// 每次界面重画都会调用，没变时要什么也不做。
    pub fn set_tabs(&mut self, tabs: Vec<Tab>, active: NoteId, cx: &mut Context<Self>) {
        if self.tabs == tabs && self.active == active {
            return;
        }
        if self.active != active {
            self.reveal = Some(active);
        }
        self.tabs = tabs;
        self.active = active;
        self.match_slots();

        // 笔记可能被别的程序删了。
        let tabs = &self.tabs;
        let gone = |id: NoteId| !tabs.iter().any(|tab| tab.id == id);
        self.menu.take_if(|open| gone(open.id));
        self.rename.take_if(|rename| gone(rename.id));
        self.drag.take_if(|drag| gone(drag.id));
        cx.notify();
    }

    /// 让屏幕上的标签跟上 `tabs`，关掉的留在原处缩回去。
    fn match_slots(&mut self) {
        let mut old = std::mem::take(&mut self.slots);
        let order: Vec<NoteId> = old.iter().map(|slot| slot.id).collect();
        for tab in &self.tabs {
            let slot = match old.iter().position(|slot| slot.id == tab.id) {
                Some(at) => {
                    let mut slot = old.remove(at);
                    slot.leaving = false;
                    if slot.title != tab.title {
                        slot.title = tab.title.clone().into();
                        slot.text_width = None;
                    }
                    slot
                }
                None => {
                    // 新标签要有自己的宽度，不能再保持原样。
                    self.frozen = None;
                    Slot::new(tab)
                }
            };
            self.slots.push(slot);
        }
        for mut slot in old {
            slot.leaving = true;
            let at = order.iter().position(|id| *id == slot.id).unwrap_or(0);
            let before = order[..at].last();
            let after = before.and_then(|id| self.slots.iter().position(|slot| slot.id == *id));
            self.slots.insert(after.map_or(0, |at| at + 1), slot);
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        if let Some(open) = &self.menu {
            open.menu.update(cx, |menu, cx| menu.set_theme(theme, cx));
        }
        cx.notify();
    }

    pub fn set_lang(&mut self, lang: Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        for slot in &mut self.slots {
            slot.text_width = None;
        }
        cx.notify();
    }

    /// 开着菜单、正在改名或拖动。这时面板不能收回。
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn is_busy(&self) -> bool {
        self.menu.is_some() || self.rename.is_some() || self.drag.is_some()
    }

    pub fn lend_title(&mut self, lent: Option<f32>, cx: &mut Context<Self>) {
        if self.lent != lent {
            self.lent = lent;
            cx.notify();
        }
    }

    /// 除了当前标签的标题，其余的有多清楚。
    fn others(&self) -> f32 {
        self.lent.unwrap_or(1.)
    }

    /// 当前标签的标题该在哪。`bar` 是标签栏在窗口里的位置：展开时它可能还没画过，先照着摆好。
    pub fn title_spot(&mut self, bar: Bounds<Pixels>, window: &Window) -> Option<TitleSpot> {
        if self.bar.size.width != bar.size.width {
            self.bar = bar;
            self.snap = true;
            self.reveal.get_or_insert(self.active);
            self.measure(window);
            self.arrange();
        }
        let slot = self.slot(self.active)?;
        let left = self.screen_x(slot) + LEFT;
        let narrow = ((slot.natural() - slot.width.value) / SQUEEZE).clamp(0., 1.);
        let (room, _) = title_room(slot.width.value, narrow, 1.);
        Some(TitleSpot {
            left: f32::from(bar.left()) + left,
            top: f32::from(bar.top()) + TOP + 4.,
            room: room.min(self.view.right - left).max(0.),
        })
    }

    fn slot(&self, id: NoteId) -> Option<&Slot> {
        self.slots.iter().find(|slot| slot.id == id)
    }

    fn label(&self, slot: &Slot) -> SharedString {
        if slot.title.is_empty() {
            texts(self.lang).untitled.into()
        } else {
            slot.title.clone()
        }
    }

    /// 标签的左边，从标签栏左边算起。
    fn screen_x(&self, slot: &Slot) -> f32 {
        self.origin.value + slot.x.value - self.scroll.value
    }

    /// 某个标签在窗口里的位置。示例和测试用它找到该点哪里。
    pub fn tab_bounds(&self, id: NoteId) -> Option<Bounds<Pixels>> {
        let slot = self.slot(id)?;
        Some(Bounds::new(
            self.bar.origin + point(px(self.screen_x(slot)), px(TOP)),
            size(px(slot.width.value), px(TAB)),
        ))
    }

    /// 菜单第几项在窗口里的位置。
    pub fn menu_item_bounds(&self, index: usize, cx: &App) -> Option<Bounds<Pixels>> {
        let open = self.menu.as_ref()?;
        Some(open.menu.read(cx).item_bounds(index))
    }

    fn close(&mut self, id: NoteId, cx: &mut Context<Self>) {
        let kept = self.slots.iter().filter(|slot| !slot.leaving);
        self.frozen = Some(kept.map(|slot| (slot.id, slot.width.target())).collect());
        cx.emit(TabEvent::Close(id));
        cx.notify();
    }

    fn click(&mut self, id: NoteId, count: usize, window: &mut Window, cx: &mut Context<Self>) {
        let again = self.clicked.replace(id) == Some(id);
        if count >= 2 && again {
            self.start_rename(id, window, cx);
        } else if id != self.active {
            cx.emit(TabEvent::Activate(id));
        }
    }

    fn open_menu(
        &mut self,
        id: NoteId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy() {
            return;
        }
        let texts = texts(self.lang);
        let items = vec![
            MenuItem::new(texts.rename),
            MenuItem::new(texts.duplicate),
            MenuItem::new(texts.delete).danger(),
        ];
        // 菜单不能伸到面板外面，那里是透明的，也接不到鼠标。
        let bottom = window.viewport_size().height - px(MARGIN.1);
        let within = Bounds::from_corners(
            point(self.bar.left(), px(0.)),
            point(self.bar.right(), bottom),
        );
        let menu = cx.new(|cx| Menu::new(items, at, within, self.theme, window, cx));
        let events = cx.subscribe_in(&menu, window, move |bar, _, event, window, cx| {
            bar.menu = None;
            match event {
                MenuEvent::Chosen(0) => bar.start_rename(id, window, cx),
                MenuEvent::Chosen(1) => cx.emit(TabEvent::Duplicate(id)),
                MenuEvent::Chosen(_) => cx.emit(TabEvent::Delete(id)),
                MenuEvent::Dismissed => {}
            }
            cx.notify();
        });
        self.menu = Some(OpenMenu {
            id,
            menu,
            _events: events,
        });
        cx.notify();
    }

    fn start_rename(&mut self, id: NoteId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(slot) = self.slot(id).filter(|_| !self.is_busy()) else {
            return;
        };
        let original = slot.title.to_string();
        let input = cx.new(|cx| {
            let mut input = TextInput::new(&original, NAME_LIMIT, cx);
            input.set_placeholder(texts(self.lang).untitled);
            input.select_everything(cx);
            input
        });
        let previous = window.focused(cx);
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
        let keys = cx.subscribe_in(&input, window, |bar, _, event, window, cx| match event {
            InputEvent::Submit => bar.finish_rename(true, window, cx),
            InputEvent::Cancel => bar.finish_rename(false, window, cx),
            InputEvent::Change | InputEvent::Commit { .. } => {}
        });
        let blur = cx.on_blur(&focus, window, |bar, window, cx| {
            bar.finish_rename(true, window, cx);
        });
        self.rename = Some(Rename {
            id,
            input,
            original,
            previous,
            _listeners: [keys, blur],
        });
        self.reveal = Some(id);
        cx.notify();
    }

    fn finish_rename(&mut self, confirm: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        let input = rename.input.read(cx);
        let name = input.text().trim().to_owned();
        // 点了别处的话，焦点已经在那边了，不抢回来。
        if input.focus_handle(cx).is_focused(window) {
            match &rename.previous {
                Some(previous) => window.focus(previous, cx),
                None => window.blur(cx),
            }
        }
        // 没改过就不发：发了会把名字固定住，不再跟着标题走。
        if confirm && name != rename.original {
            cx.emit(TabEvent::Rename(rename.id, name));
        }
        cx.notify();
    }

    fn scroll_by(&mut self, distance: f32, smooth: bool, cx: &mut Context<Self>) {
        let to = (self.scroll.target() + distance).clamp(0., self.view.max_scroll);
        if smooth {
            self.scroll.aim(to);
        } else {
            self.scroll = Spring::new(to);
        }
        cx.notify();
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.view.overflow {
            return;
        }
        let delta = event.delta.pixel_delta(px(20.));
        let along = if delta.x.abs() > delta.y.abs() {
            delta.x
        } else {
            delta.y
        };
        self.scroll_by(-f32::from(along), !event.delta.precise(), cx);
        cx.stop_propagation();
    }

    fn on_move(
        &mut self,
        event: &MouseMoveEvent,
        inside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drag.is_some() {
            self.drag_to(event, window, cx);
            return;
        }
        let mouse = inside.then_some(event.position);
        let leaves = !layout::keeps_frozen(self.bar, event.position);
        let thaw = leaves && self.frozen.take().is_some();
        let before = self.hovered();
        self.mouse = mouse;
        if thaw || self.hovered() != before {
            cx.notify();
        }
    }

    fn on_exit(&mut self, cx: &mut Context<Self>) {
        let (mouse, frozen) = (self.mouse.take(), self.frozen.take());
        if mouse.is_some() || frozen.is_some() {
            cx.notify();
        }
    }

    fn hovered(&self) -> Option<NoteId> {
        if let Some(open) = &self.menu {
            return Some(open.id);
        }
        if self.drag.is_some() {
            return None;
        }
        let x = f32::from(self.mouse?.x - self.bar.left());
        let y = f32::from(self.mouse?.y - self.bar.top());
        if y < TOP || !(self.view.left..self.view.right).contains(&x) {
            return None;
        }
        let on = |slot: &&Slot| {
            let left = self.screen_x(slot);
            !slot.leaving && (left..left + slot.width.value).contains(&x)
        };
        self.slots.iter().find(on).map(|slot| slot.id)
    }

    fn measure(&mut self, window: &Window) {
        let untitled = texts(self.lang).untitled;
        for slot in &mut self.slots {
            slot.text_width.get_or_insert_with(|| {
                let text = if slot.title.is_empty() {
                    untitled.into()
                } else {
                    slot.title.clone()
                };
                text_width(text, TEXT, window)
            });
        }
    }

    fn want(&self, slot: &Slot) -> Want {
        if self.rename.as_ref().is_some_and(|it| it.id == slot.id) {
            return Want {
                natural: RENAMING.max(slot.width.target()),
                floor: RENAMING,
            };
        }
        if let Some(width) = self.frozen.as_ref().and_then(|kept| kept.get(&slot.id)) {
            return Want {
                natural: *width,
                floor: *width,
            };
        }
        Want {
            natural: slot.natural(),
            floor: layout::MIN,
        }
    }

    /// 算出每个标签该在哪、该多宽，动画朝那里去。
    fn arrange(&mut self) {
        let bar = f32::from(self.bar.size.width);
        let live: Vec<usize> = (0..self.slots.len())
            .filter(|at| !self.slots[*at].leaving)
            .collect();
        let wants: Vec<Want> = live.iter().map(|at| self.want(&self.slots[*at])).collect();
        let room = bar - LEAD - 4. - PLUS - EDGE;
        let widths = layout::fit(&wants, room);
        let total: f32 = widths.iter().sum();
        // 连着关的时候箭头也先留着，不然标签会整排挪一下。
        let overflow = total > room.floor() || self.frozen.is_some() && self.view.overflow;
        let origin = if overflow {
            let (left, right) = (EDGE + ARROW, bar - EDGE - PLUS - ARROW);
            self.view = View {
                left,
                right,
                overflow,
                max_scroll: (total + FOOT * 2. - (right - left)).max(0.),
            };
            left + FOOT
        } else {
            self.view = View {
                left: 0.,
                right: bar,
                overflow,
                max_scroll: 0.,
            };
            LEAD
        };
        self.origin.aim(origin);
        self.plus.aim(if overflow {
            self.view.right + ARROW
        } else {
            origin + total + 4.
        });
        let mut width_of: HashMap<usize, f32> = live.into_iter().zip(widths).collect();

        let mut order: Vec<usize> = (0..self.slots.len()).collect();
        let held = self.place_dragged(&mut order, &width_of, total);
        let mut x = 0.;
        for at in order {
            let width = width_of.remove(&at).unwrap_or(0.);
            let slot = &mut self.slots[at];
            if held != Some(at) {
                slot.x.aim(x);
                if slot.new {
                    slot.x = Spring::new(x);
                }
            }
            slot.new = false;
            slot.width.aim(width);
            x += width;
        }

        if let Some(id) = self.reveal.take()
            && let Some(slot) = self.slot(id)
        {
            let view = self.view.right - self.view.left;
            let (left, width) = (slot.x.target(), slot.width.target() + FOOT * 2.);
            let to = layout::scroll_to_show(self.scroll.target(), left, width, view);
            self.scroll.aim(to);
        }
        let limit = self.view.max_scroll;
        self.scroll.aim(self.scroll.target().clamp(0., limit));

        if self.snap {
            let springs = self
                .slots
                .iter_mut()
                .flat_map(|it| [&mut it.x, &mut it.width]);
            for spring in springs.chain([&mut self.origin, &mut self.scroll, &mut self.plus]) {
                *spring = Spring::new(spring.target());
            }
        }
    }

    /// 动画走一步。还没停就安排下一帧，停了就不再重画。
    fn tick(&mut self, window: &Window) {
        let now = Instant::now();
        // 刚开始动的那一帧没有上一帧可比，按 120 Hz 算。
        let elapsed = self
            .ticked
            .map_or(1. / 120., |last| (now - last).as_secs_f32());
        let hovered = self.hovered();
        let mut moving = self.pull_scroll(elapsed);
        for slot in &mut self.slots {
            slot.x.advance(elapsed, GLIDE, 100.);
            slot.width.advance(elapsed, GLIDE, 100.);
            let on = hovered == Some(slot.id) && !slot.leaving;
            let step = if on { elapsed } else { -elapsed } / HOVER;
            slot.hover = (slot.hover + step).clamp(0., 1.);
            moving |= slot.x.is_moving() || slot.width.is_moving();
            moving |= slot.hover != if on { 1. } else { 0. };
        }
        self.slots
            .retain(|slot| !slot.leaving || slot.width.is_moving());
        for spring in [&mut self.origin, &mut self.scroll, &mut self.plus] {
            spring.advance(elapsed, GLIDE, 100.);
            moving |= spring.is_moving();
        }
        self.landing.take_if(|landing| landing.is_over());
        moving |= self.landing.is_some();
        self.ticked = moving.then_some(now);
        if moving {
            window.request_animation_frame();
        }
    }

    /// 标签栏本身的底色，由外面画好，这里算出来给渐隐用。
    fn floor(&self) -> Hsla {
        blend(self.theme.background, self.theme.text, 0.07)
    }

    fn render_tab(&self, slot: &Slot, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = slot.id;
        let width = slot.width.value.max(0.);
        let active = id == self.active;
        let held = self.drag.as_ref().is_some_and(|drag| drag.holds(id));
        // 拖出去的是副本，原来的标签留在原处，变淡。
        let away = self
            .drag
            .as_ref()
            .is_some_and(|it| it.id == id && !it.holds(id));
        let rename = self.rename.as_ref().filter(|rename| rename.id == id);

        let glow = slot.glow();
        // 压得越窄越难看清，底色深一点。
        let narrow = ((slot.natural() - width) / SQUEEZE).clamp(0., 1.);
        let shade = (0.06 + 0.04 * narrow) * glow;
        let fill = if active {
            theme.background
        } else if held {
            theme.surface
        } else {
            blend(self.floor(), theme.text, shade)
        };

        let closable = if slot.leaving || rename.is_some() {
            0.
        } else if active {
            1.
        } else if narrow == 0. || width >= ROOM_FOR_CLOSE {
            glow
        } else {
            0.
        };
        let (room, edge) = title_room(width, narrow, closable);
        let cut = slot.text_width.is_some_and(|text| text > room);
        let color = match (active, slot.title.is_empty()) {
            (true, _) => theme.accent,
            (false, true) => theme.secondary,
            (false, false) => theme.text,
        };
        let wave = if active { 0.06 } else { 0.1 };
        let strength = if away { 0.4 } else { 1. };

        let title = div()
            .absolute()
            .left(px(LEFT))
            .top(px(4.))
            .w(px(room))
            .h(px(LINE))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_color(color.opacity(strength))
            .when(active, |title| {
                title.debug_selector(|| "active-title".into())
            })
            .when(active && self.lent.is_some(), |title| title.invisible())
            .child(self.label(slot))
            .when(cut, |title| {
                title.child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .w(px(FADE.min(room * 0.45)))
                        .h_full()
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(fill.opacity(0.), 0.),
                            linear_color_stop(fill, 1.),
                        )),
                )
            });

        let tab = div()
            .id(("tab", id.number()))
            .absolute()
            .left(px(self.screen_x(slot) - self.view.left))
            .top(px(TOP))
            .w(px(width))
            .h(px(TAB))
            // 长出和缩回时，内容跟着淡入淡出。
            .opacity((width / layout::MIN).min(1.) * if active { 1. } else { self.others() })
            .when(active, |tab| {
                tab.child(
                    canvas(
                        |_, _, _| {},
                        move |area, (), window, _| paint_active(area, fill, window),
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .when(!active && (held || shade > 0.), |tab| {
                tab.child(pill().bg(fill).when(held, |pill| pill.shadow_md()))
            });

        if let Some(rename) = rename {
            return tab.child(self.render_rename(rename, width, cx)).into_any();
        }
        if slot.leaving {
            return tab.child(title).into_any();
        }
        tab.child(title)
            // 开始拖就收起涟漪，不然它会一直盖在标签上。
            .when(!held && !away, |tab| {
                tab.child(pill().child(ripple(
                    "ripple",
                    px(CORNER),
                    // 涟漪自己是 12%，换算成想要的浓度。
                    theme.text.opacity(wave / 0.12),
                )))
            })
            .when(closable > 0., |tab| {
                tab.child(
                    pressable_on("close", CLOSE / 2., theme.text.opacity(0.1), theme.text)
                        .absolute()
                        .right(px(edge))
                        .top(px((TAB - CLOSE) / 2.))
                        .size(px(CLOSE))
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(closable * strength * self.others())
                        .aria_label(texts(self.lang).close_tab)
                        .child(icon(icons::CLOSE, 12., theme.text.opacity(0.65)))
                        // 按在 × 上不该开始拖标签。
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |bar, _, _, cx| {
                            cx.stop_propagation();
                            bar.close(id, cx);
                        })),
                )
            })
            .on_click(
                cx.listener(move |bar, event: &gpui::ClickEvent, window, cx| {
                    bar.click(id, event.click_count(), window, cx);
                }),
            )
            .on_aux_click(cx.listener(move |bar, event: &gpui::ClickEvent, _, cx| {
                if event.is_middle_click() {
                    bar.close(id, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |bar, event: &MouseDownEvent, window, cx| {
                    bar.open_menu(id, event.position, window, cx);
                }),
            )
            .map(|tab| drag::draggable(tab, id, cx))
            .into_any()
    }

    fn render_rename(&self, rename: &Rename, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        rename.input.update(cx, |input, _| {
            input.set_colors(theme.accent, theme.secondary);
        });
        div()
            .id("rename")
            .absolute()
            .left(px(5.))
            .top(px(2.))
            .w(px((width - 10.).max(0.)))
            .h(px(24.))
            .px(px(6.))
            .py(px(1.))
            .rounded(px(6.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.accent)
            .text_color(theme.text)
            .overflow_hidden()
            // 标签不接键盘，点它们不会让输入框失焦，所以另外看有没有点到外面。
            .on_mouse_down_out(cx.listener(|bar, _, window, cx| {
                bar.finish_rename(true, window, cx);
            }))
            .child(rename.input.clone())
            .into_any()
    }

    /// 标签之间的细线，挨着当前或悬停的标签时不画。
    fn render_lines(&self) -> Vec<AnyElement> {
        let quiet = |slot: &Slot| {
            let held = self.drag.as_ref().is_some_and(|drag| drag.holds(slot.id));
            if slot.id == self.active || held {
                0.
            } else {
                1. - slot.glow()
            }
        };
        let mut shown: Vec<&Slot> = self.slots.iter().filter(|slot| !slot.leaving).collect();
        shown.sort_by(|a, b| a.x.value.total_cmp(&b.x.value));
        let line = |(at, slot): (usize, &&Slot)| {
            let next = shown.get(at + 1).map_or(1., |next| quiet(next));
            let alpha = quiet(slot).min(next) * self.others();
            (alpha > 0.).then(|| {
                let x = self.screen_x(slot) + slot.width.value - self.view.left;
                div()
                    .absolute()
                    .left(px(x - 0.75))
                    .top(px(TOP + 7.))
                    .w(px(1.5))
                    .h(px(14.))
                    .bg(self.theme.text.opacity(0.18 * alpha))
                    .into_any()
            })
        };
        shown.iter().enumerate().filter_map(line).collect()
    }

    fn render_arrow(&self, forward: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (data, step, left) = if forward {
            (icons::NEXT, ARROW_STEP, self.view.right)
        } else {
            (icons::PREVIOUS, -ARROW_STEP, self.view.left - ARROW)
        };
        let to = self.scroll.target();
        let usable = if forward {
            to < self.view.max_scroll
        } else {
            to > 0.
        };
        let color = theme.text.opacity(if usable { 0.75 } else { 0.25 });
        pressable(("arrow", usize::from(forward)), 6., &theme)
            .absolute()
            .left(px(left))
            .top(px(TOP + 2.))
            .w(px(ARROW))
            .h(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .child(icon(data, 14., color))
            .on_click(cx.listener(move |bar, _, _, cx| bar.scroll_by(step, true, cx)))
            .into_any()
    }

    /// 还能往那边滚时，那一端渐隐，不把字切成半个。
    fn render_edge(&self, forward: bool) -> Option<AnyElement> {
        let more = if forward {
            self.view.max_scroll - self.scroll.value
        } else {
            self.scroll.value
        };
        let alpha = (more / FOOT).clamp(0., 1.);
        let floor = self.floor();
        let (from, to) = if forward { (0., alpha) } else { (alpha, 0.) };
        (alpha > 0.).then(|| {
            div()
                .absolute()
                .top_0()
                // 底下是正文，当前标签和它连着的那几像素不盖。
                .h(px(HEIGHT - 2.))
                .w(px(FADE))
                .map(|it| if forward { it.right_0() } else { it.left_0() })
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(floor.opacity(from), 0.),
                    linear_color_stop(floor.opacity(to), 1.),
                ))
                .into_any()
        })
    }

    /// 记下标签栏的位置，并在整个窗口里听鼠标：拖动和冻结都要知道标签栏外面的事。
    fn listener(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (seen, heard) = (cx.entity(), cx.weak_entity());
        canvas(
            move |area, window, cx| {
                seen.update(cx, |bar, cx| {
                    if bar.bar != area {
                        // 面板变宽窄时直接摆好，不要让标签自己再动一遍。
                        bar.snap = bar.bar.size.width != area.size.width;
                        bar.bar = area;
                        if bar.snap {
                            bar.reveal.get_or_insert(bar.active);
                            let bar = cx.entity();
                            window.on_next_frame(move |_, cx| bar.update(cx, |_, cx| cx.notify()));
                        }
                    }
                });
                window.insert_hitbox(area, gpui::HitboxBehavior::Normal)
            },
            move |_, hitbox, window, _| {
                window.on_mouse_event({
                    let bar = heard.clone();
                    move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture {
                            let inside = hitbox.is_hovered(window);
                            let _ = bar.update(cx, |bar, cx| {
                                bar.on_move(event, inside, window, cx);
                            });
                        }
                    }
                });
                window.on_mouse_event({
                    let bar = heard.clone();
                    move |event: &MouseDownEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            let _ = bar.update(cx, |bar, _| bar.pressed = event.position);
                        }
                    }
                });
                window.on_mouse_event({
                    let bar = heard.clone();
                    move |event: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                            let _ = bar.update(cx, |bar, cx| bar.drop_dragged(cx));
                        }
                    }
                });
                window.on_mouse_event({
                    let bar = heard.clone();
                    move |_: &MouseExitEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            let _ = bar.update(cx, |bar, cx| bar.on_exit(cx));
                        }
                    }
                });
                window.on_mouse_event(move |event: &FileDropEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && matches!(event, FileDropEvent::Ended) {
                        let _ = heard.update(cx, |bar, cx| bar.end_drag(cx));
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }
}

impl Render for TabBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let first = self.bar.size.width == px(0.);
        if !first {
            self.measure(window);
            self.arrange();
            self.snap = false;
            self.tick(window);
        }

        let theme = self.theme;
        let view = self.view;
        // 当前标签的反向圆角要盖住邻居，拖着的在最上面。
        let mut order: Vec<&Slot> = self.slots.iter().collect();
        order.sort_by_key(|slot| {
            let held = self.drag.as_ref().is_some_and(|drag| drag.holds(slot.id));
            (held, slot.id == self.active)
        });
        let tabs: Vec<AnyElement> = order
            .into_iter()
            .map(|slot| self.render_tab(slot, cx))
            .collect();

        div()
            .id("tabs")
            .relative()
            .h(px(HEIGHT))
            .w_full()
            .font_family(FONT)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(TEXT))
            .line_height(px(20.))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(self.listener(cx))
            .when(!first, |bar| {
                bar.child(
                    div()
                        .absolute()
                        .left(px(view.left))
                        .top_0()
                        .w(px(view.right - view.left))
                        .h_full()
                        .overflow_hidden()
                        .children(self.render_lines())
                        .children(tabs)
                        .children(self.render_edge(false))
                        .children(self.render_edge(true)),
                )
                .when(view.overflow, |bar| {
                    bar.child(self.render_arrow(false, cx))
                        .child(self.render_arrow(true, cx))
                })
                .child(
                    pressable("new", CORNER, &theme)
                        .absolute()
                        .left(px(self.plus.value))
                        .top(px(TOP + 1.))
                        .size(px(PLUS))
                        .opacity(self.others())
                        .flex()
                        .items_center()
                        .justify_center()
                        .aria_label(texts(self.lang).new_note)
                        .child(icon(icons::PLUS, 18., theme.text))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(TabEvent::New))),
                )
            })
            .children(self.render_landing())
            .children(self.menu.as_ref().map(|open| open.menu.clone()))
    }
}

/// 标题能占多宽，和 × 离右边多远。`narrow` 是压窄的程度，`closable` 是 × 露出的程度。
fn title_room(width: f32, narrow: f32, closable: f32) -> (f32, f32) {
    let mix = |wide: f32, tight: f32| wide + (tight - wide) * narrow;
    let gap = mix(CLOSE_GAP.0, CLOSE_GAP_NARROW.0);
    let edge = mix(CLOSE_GAP.1, CLOSE_GAP_NARROW.1);
    let right = RIGHT + (gap + CLOSE + edge - RIGHT) * closable;
    ((width - LEFT - right).max(0.), edge)
}

/// 悬停的底色和涟漪都在这一块里。底部让开一点，不和正文粘在一起。
fn pill() -> gpui::Div {
    div()
        .absolute()
        .left(px(1.))
        .right(px(1.))
        .top(px(2.))
        .h(px(TAB - 4.))
        .rounded(px(CORNER))
}

/// 当前标签：上面两个圆角，底部向两侧弯出去，和下面的正文连成一片。
fn paint_active(area: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let (width, height) = (f32::from(area.size.width), f32::from(area.size.height));
    let at = |x: f32, y: f32| area.origin + point(px(x), px(y));
    let corner = CORNER.min(width / 2.);
    let mut path = PathBuilder::fill();
    path.move_to(at(-FOOT, height));
    path.curve_to(at(0., height - FOOT), at(0., height));
    path.line_to(at(0., corner));
    path.curve_to(at(corner, 0.), at(0., 0.));
    path.line_to(at(width - corner, 0.));
    path.curve_to(at(width, corner), at(width, 0.));
    path.line_to(at(width, height - FOOT));
    path.curve_to(at(width + FOOT, height), at(width, height));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

#[cfg(test)]
mod tests;
