//! 右键和下拉菜单。高亮跟着鼠标或方向键走，松开才算选中，淡出之后才告诉外面。
//!
//! 打开的一方持有 [`Menu`] 并把它放进自己的界面，收到 [`MenuEvent`] 后去掉。

use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Size, Subscription,
    TextRun, Window, anchored, deferred, div, font, point, prelude::*, px, size,
};

use crate::{FONT, Theme};

const APPEAR: Duration = Duration::from_millis(200);
const VANISH: Duration = Duration::from_millis(150);
/// 高亮从一项滑到另一项。
const SLIDE: Duration = Duration::from_millis(90);

const ITEM: f32 = 34.;
const PADDING: f32 = 6.;
const INSET: f32 = 15.;
const MIN_WIDTH: f32 = 160.;
const TEXT: f32 = 14.;
/// 打开后鼠标移动超过这么多，松开才算选中。原地松开的是打开它的那一下。
const SLACK: f32 = 4.;

pub struct MenuItem {
    label: SharedString,
    danger: bool,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            danger: false,
        }
    }

    /// 会丢东西的操作，用警示色。
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    /// 选了第几项。
    Chosen(usize),
    Dismissed,
}

pub struct Menu {
    items: Vec<MenuItem>,
    theme: Theme,
    area: Bounds<Pixels>,
    opened_at: Point<Pixels>,
    /// 松开鼠标算不算选中。
    armed: bool,
    selected: Option<usize>,
    /// 高亮从哪个高度、什么时候开始滑。
    slide: (f32, Instant),
    opened: Instant,
    closing: Option<Instant>,
    focus: FocusHandle,
    /// 关掉后把键盘还给谁。
    previous: Option<FocusHandle>,
    _listeners: [Subscription; 2],
}

impl EventEmitter<MenuEvent> for Menu {}

impl Focusable for Menu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Menu {
    /// 在 `at` 打开，不超出 `within`，都是窗口里的坐标。会拿走键盘，关掉时归还。
    pub fn new(
        items: Vec<MenuItem>,
        at: Point<Pixels>,
        within: Bounds<Pixels>,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let widest = items
            .iter()
            .map(|item| f32::from(measure(&item.label, window)))
            .fold(0., f32::max);
        let size = size(
            px((widest.ceil() + INSET * 2.).max(MIN_WIDTH)),
            px(ITEM * items.len() as f32 + PADDING * 2.),
        );
        let previous = window.focused(cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);

        // 不用按键绑定：外层可能绑了 Esc，会先被它拿走。
        let menu = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let stroke = &event.keystroke;
            if stroke.modifiers.modified() {
                return;
            }
            let used = menu.update(cx, |menu, cx| menu.press(&stroke.key, window, cx));
            if used.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        let leave = cx.observe_window_activation(window, |menu, window, cx| {
            if !window.is_window_active() {
                menu.close(None, window, cx);
            }
        });
        let now = Instant::now();
        Self {
            items,
            theme,
            area: place(at, size, within),
            opened_at: at,
            armed: false,
            selected: None,
            slide: (0., now),
            opened: now,
            closing: None,
            focus,
            previous,
            _listeners: [keys, leave],
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// 第几项在窗口里的位置。
    pub fn item_bounds(&self, index: usize) -> Bounds<Pixels> {
        Bounds::new(
            self.area.origin + point(px(0.), px(top_of(index))),
            size(self.area.size.width, px(ITEM)),
        )
    }

    fn item_at(&self, position: Point<Pixels>) -> Option<usize> {
        (0..self.items.len()).find(|index| self.item_bounds(*index).contains(&position))
    }

    /// 高亮现在的高度，和是否还在滑。
    fn lit(&self, index: usize) -> (f32, bool) {
        let t = progress(self.slide.1, SLIDE);
        let from = self.slide.0;
        (from + (top_of(index) - from) * ease_out(t), t < 1.)
    }

    fn select(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.selected == index || self.closing.is_some() {
            return;
        }
        // 刚进菜单时直接出现在那一项，不从别处滑来。
        let from = match (self.selected, index) {
            (Some(old), _) => self.lit(old).0,
            (None, Some(new)) => top_of(new),
            (None, None) => 0.,
        };
        self.slide = (from, Instant::now());
        self.selected = index;
        cx.notify();
    }

    /// 返回这个键是不是归菜单管。
    fn press(&mut self, key: &str, window: &Window, cx: &mut Context<Self>) -> bool {
        let count = self.items.len();
        match key {
            "down" => self.select(Some(self.selected.map_or(0, |at| (at + 1) % count)), cx),
            "up" => {
                let at = self.selected.unwrap_or(0);
                self.select(Some((at + count - 1) % count), cx);
            }
            "enter" => {
                if self.selected.is_some() {
                    self.close(self.selected, window, cx);
                }
            }
            "escape" => self.close(None, window, cx),
            _ => return false,
        }
        true
    }

    fn on_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let away = (event.position - self.opened_at).magnitude();
        // 菜单可能正好出现在鼠标底下，没动过就不算在选。
        if self.armed || away > f64::from(SLACK) {
            self.armed = true;
            self.select(self.item_at(event.position), cx);
        }
    }

    fn on_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self.area.contains(&event.position) {
            self.armed = true;
            self.select(self.item_at(event.position), cx);
        } else {
            self.close(None, window, cx);
        }
    }

    fn on_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self.armed
            && let Some(index) = self.item_at(event.position)
        {
            self.select(Some(index), cx);
            self.close(Some(index), window, cx);
        }
    }

    /// 淡出，完了再告诉外面。
    fn close(&mut self, chosen: Option<usize>, window: &Window, cx: &mut Context<Self>) {
        if self.closing.is_some() {
            return;
        }
        self.closing = Some(Instant::now());
        cx.notify();
        cx.spawn_in(window, async move |menu, cx| {
            cx.background_executor().timer(VANISH).await;
            let _ = menu.update_in(cx, |menu, window, cx| {
                // 途中焦点去了别处就不抢回来。
                if menu.focus.is_focused(window) {
                    match &menu.previous {
                        Some(previous) => window.focus(previous, cx),
                        None => window.blur(cx),
                    }
                }
                cx.emit(chosen.map_or(MenuEvent::Dismissed, MenuEvent::Chosen));
            });
        })
        .detach();
    }
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let shown = ease_out(progress(self.opened, APPEAR));
        let gone = self.closing.map_or(0., |since| progress(since, VANISH));
        let lit = self.selected.map(|index| (index, self.lit(index)));
        let sliding = lit.is_some_and(|(_, (_, sliding))| sliding);
        if shown < 1. || self.closing.is_some() && gone < 1. || sliding {
            window.request_animation_frame();
        }
        let tone = |danger: bool| -> Hsla { if danger { theme.danger } else { theme.accent } };
        let area = self.area;
        let screen = window.viewport_size();

        let panel = div()
            .absolute()
            .left(area.left())
            .top(area.top() - px(4. * (1. - shown)))
            .w(area.size.width)
            .h(area.size.height)
            .rounded(px(12.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .shadow_lg()
            .overflow_hidden()
            .opacity(shown * (1. - gone))
            .font_family(FONT)
            .text_size(px(TEXT))
            .line_height(px(20.))
            .text_color(theme.text)
            .when_some(lit, |panel, (index, (top, _))| {
                panel.child(
                    div()
                        .absolute()
                        // 绝对定位从边框里侧算起。
                        .top(px(top - 1.))
                        .left_0()
                        .w_full()
                        .h(px(ITEM))
                        .bg(tone(self.items[index].danger).opacity(0.1)),
                )
            })
            .children(self.items.iter().enumerate().map(|(index, item)| {
                div()
                    .absolute()
                    .top(px(top_of(index) - 1.))
                    .left_0()
                    .w_full()
                    .h(px(ITEM))
                    .px(px(INSET - 1.))
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .when(item.danger, |it| it.text_color(theme.danger))
                    .child(item.label.clone())
            }));

        // 铺满窗口接住所有鼠标，点外面只关菜单，不碰到底下的东西。
        deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .relative()
                    .w(screen.width)
                    .h(screen.height)
                    .occlude()
                    .cursor_default()
                    .track_focus(&self.focus)
                    .on_mouse_move(cx.listener(Self::on_move))
                    .on_any_mouse_down(cx.listener(Self::on_down))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_up))
                    .on_mouse_up(MouseButton::Right, cx.listener(Self::on_up))
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .child(panel),
            ),
        )
        .with_priority(10)
    }
}

fn measure(text: &SharedString, window: &Window) -> Pixels {
    let mut font = font(FONT);
    font.weight = FontWeight::NORMAL;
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
        .shape_line(text.clone(), px(TEXT), &[run], None);
    line.width()
}

fn top_of(index: usize) -> f32 {
    PADDING + ITEM * index as f32
}

fn progress(since: Instant, whole: Duration) -> f32 {
    (since.elapsed().as_secs_f32() / whole.as_secs_f32()).min(1.)
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

/// 默认在鼠标右下方；右边放不下换到左边，下面放不下换到上面，还放不下就贴边。
fn place(at: Point<Pixels>, size: Size<Pixels>, within: Bounds<Pixels>) -> Bounds<Pixels> {
    const EDGE: Pixels = px(6.);
    let fit = |at: Pixels, length: Pixels, low: Pixels, high: Pixels| {
        let start = if at + length > high { at - length } else { at };
        start.min(high - length).max(low)
    };
    let origin = point(
        fit(
            at.x,
            size.width,
            within.left() + EDGE,
            within.right() - EDGE,
        ),
        fit(
            at.y,
            size.height,
            within.top() + EDGE,
            within.bottom() - EDGE,
        ),
    );
    Bounds::new(origin, size)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::{Accent, Appearance};

    fn area(x: f32, y: f32) -> (f32, f32) {
        let within = Bounds::new(point(px(0.), px(0.)), size(px(480.), px(400.)));
        let placed = place(point(px(x), px(y)), size(px(160.), px(120.)), within);
        (placed.left().into(), placed.top().into())
    }

    #[test]
    fn stays_inside_and_flips_near_edges() {
        assert_eq!(area(100., 30.), (100., 30.));
        assert_eq!(area(470., 30.), (310., 30.), "右边放不下，换到左边");
        assert_eq!(area(100., 390.), (100., 270.), "下面放不下，换到上面");
        assert_eq!(area(0., 0.), (6., 6.));
        assert_eq!(area(600., 30.), (314., 30.), "在外面打开也要收进来");
    }

    struct Host {
        menu: Option<Entity<Menu>>,
        focus: FocusHandle,
        below: usize,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .track_focus(&self.focus)
                .on_any_mouse_down(cx.listener(|host, _, _, _| host.below += 1))
                .children(self.menu.clone())
        }
    }

    type Log = Rc<RefCell<Vec<MenuEvent>>>;
    const AT: Point<Pixels> = point(px(50.), px(50.));

    fn open(cx: &mut TestAppContext) -> (Entity<Host>, Entity<Menu>, Log, &mut VisualTestContext) {
        let (host, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Host {
                menu: None,
                focus,
                below: 0,
            }
        });
        let log = Log::default();
        let menu = host.update_in(cx, |host, window, cx| {
            let theme = Theme::new(Appearance::Light, Accent::Teal);
            let within = Bounds::new(point(px(0.), px(0.)), size(px(480.), px(400.)));
            let items = vec![
                MenuItem::new("甲"),
                MenuItem::new("乙"),
                MenuItem::new("丙").danger(),
            ];
            let menu = cx.new(|cx| Menu::new(items, AT, within, theme, window, cx));
            let events = log.clone();
            cx.subscribe(&menu, move |host, _, event, cx| {
                events.borrow_mut().push(*event);
                host.menu = None;
                cx.notify();
            })
            .detach();
            host.menu = Some(menu.clone());
            cx.notify();
            menu
        });
        cx.run_until_parked();
        (host, menu, log, cx)
    }

    fn center(menu: &Entity<Menu>, index: usize, cx: &mut VisualTestContext) -> Point<Pixels> {
        menu.read_with(cx, |menu, _| menu.item_bounds(index).center())
    }

    fn fade(cx: &mut VisualTestContext) {
        cx.executor().advance_clock(VANISH);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn pressing_sliding_and_releasing_chooses(cx: &mut TestAppContext) {
        let (host, menu, log, cx) = open(cx);
        let none = Modifiers::none();
        cx.simulate_mouse_up(AT, MouseButton::Right, none);
        fade(cx);
        assert!(log.borrow().is_empty(), "原地松开不算");
        let at = center(&menu, 1, cx);
        cx.simulate_mouse_move(at, MouseButton::Right, none);
        cx.simulate_mouse_up(at, MouseButton::Right, none);
        assert!(log.borrow().is_empty(), "淡出完才执行");
        fade(cx);
        assert_eq!(*log.borrow(), [MenuEvent::Chosen(1)]);
        host.update_in(cx, |host, window, _| {
            assert!(host.focus.is_focused(window), "键盘还回去");
        });
    }

    #[gpui::test]
    fn pressing_outside_only_closes(cx: &mut TestAppContext) {
        let (host, _, log, cx) = open(cx);
        cx.simulate_click(point(px(400.), px(300.)), Modifiers::none());
        fade(cx);
        assert_eq!(*log.borrow(), [MenuEvent::Dismissed]);
        assert_eq!(host.read_with(cx, |host, _| host.below), 0);
    }

    #[gpui::test]
    fn keyboard_works(cx: &mut TestAppContext) {
        let (_, menu, log, cx) = open(cx);
        cx.simulate_keystrokes("enter");
        cx.simulate_keystrokes("up");
        assert_eq!(menu.read_with(cx, |menu, _| menu.selected), Some(2));
        cx.simulate_keystrokes("down down enter");
        fade(cx);
        assert_eq!(*log.borrow(), [MenuEvent::Chosen(1)]);
    }

    #[gpui::test]
    fn escape_dismisses(cx: &mut TestAppContext) {
        let (_, _, log, cx) = open(cx);
        cx.simulate_keystrokes("down escape enter");
        fade(cx);
        assert_eq!(*log.borrow(), [MenuEvent::Dismissed], "淡出途中不再响应");
    }
}
