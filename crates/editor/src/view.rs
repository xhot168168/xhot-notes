//! 画正文、光标和菜单，处理鼠标。

use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Context, CursorStyle, DecorationRun,
    DispatchPhase, Element, ElementId, ElementInputHandler, Entity, GlobalElementId, Hitbox,
    HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, ScrollDelta, ScrollEvent, Style,
    TextAlign, Window, div, fill, point, prelude::*, px, relative, size, svg,
};
use xhot_ui::theme::blend;
use xhot_ui::widgets::hover_fill;
use xhot_ui::{FONT, Theme};

use crate::buffer::Selection;
use crate::layout::{GUTTER, Place, QUOTE, Rect, Row};
use crate::markdown::Block;
use crate::menu::{Action, ITEMS};
use crate::{Command, Drag, Editor, PADDING_X, STRIKE, Unit, blink, movement};

const CARET: f32 = 2.;
/// 待办圆圈的直径。
const CIRCLE: f32 = 17.;
const MENU_WIDTH: f32 = 188.;
const MENU_ITEM: f32 = 30.;
const MENU_PADDING: f32 = 5.;
/// 菜单一次最多露出几项，露半项表示下面还有。
const MENU_ITEMS: f32 = 7.5;

pub struct Page {
    pub editor: Entity<Editor>,
}

/// 这一帧要画的东西，先从编辑器里取出来，画的时候不用一直借着它。
pub struct Frame {
    hitbox: Hitbox,
    /// 正文左上角。
    origin: Point<Pixels>,
    theme: Theme,
    rows: Vec<Line>,
    /// 代码块和引用竖线，跨行连成一片。
    code: Vec<Rect>,
    quotes: Vec<Rect>,
    selection: Vec<Rect>,
    composing: Vec<Rect>,
    caret: Place,
    /// 复选框所在的行，和它能点的范围。
    tasks: Vec<(usize, Hitbox)>,
    menu: Option<AnyElement>,
}

/// 看得见的一行。
struct Line {
    row: Rc<Row>,
    top: f32,
    chips: Vec<Rect>,
    strikes: Vec<Rect>,
    links: Vec<Rect>,
    /// 0 是没做完，1 是做完了；刚勾上时在中间。
    done: f32,
}

impl Element for Page {
    type RequestLayoutState = ();
    type PrepaintState = Frame;

    fn id(&self) -> Option<ElementId> {
        Some("page".into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Frame {
        self.editor
            .update(cx, |editor, cx| editor.prepare(bounds, window, cx))
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        frame: &mut Frame,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.editor.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.editor.clone()),
            cx,
        );
        let caret = self
            .editor
            .update(cx, |editor, cx| editor.caret_opacity(window, cx));
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            frame.paint(caret, window, cx);
            if let Some(menu) = &mut frame.menu {
                menu.paint(window, cx);
            }
        });
        window.set_cursor_style(CursorStyle::IBeam, &frame.hitbox);
        for (_, hitbox) in &frame.tasks {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
        self.listen_mouse(frame, window);
    }
}

impl Page {
    fn listen_mouse(&self, frame: &mut Frame, window: &mut Window) {
        let editor = self.editor.clone();
        let hitbox = frame.hitbox.clone();
        let tasks = std::mem::take(&mut frame.tasks);
        window.on_mouse_event({
            let (editor, hitbox, tasks) = (editor.clone(), hitbox.clone(), tasks.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    // 点在编辑器外面，比如格式栏。
                    if !hitbox.bounds.contains(&event.position) {
                        editor.update(cx, |editor, cx| editor.close_menu(cx));
                    }
                } else if event.button == MouseButton::Left && hitbox.is_hovered(window) {
                    let task = tasks.iter().find(|(_, hitbox)| hitbox.is_hovered(window));
                    let task = task.map(|(offset, _)| *offset);
                    editor.update(cx, |editor, cx| editor.mouse_down(event, task, window, cx));
                }
            }
        });
        // 拖动时鼠标可能移到编辑器外面，所以不看是否悬停。
        window.on_mouse_event({
            let editor = editor.clone();
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    editor.update(cx, |editor, cx| editor.mouse_move(event, window, cx));
                }
            }
        });
        window.on_mouse_event({
            let editor = editor.clone();
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let task = tasks.iter().find(|(_, hitbox)| hitbox.is_hovered(window));
                    let task = task.map(|(offset, _)| *offset);
                    editor.update(cx, |editor, cx| editor.mouse_up(task, window, cx));
                }
            }
        });
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) {
                editor.update(cx, |editor, cx| editor.wheel(event, cx));
            }
        });
    }
}

impl Editor {
    fn prepare(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Frame {
        self.bounds = Some(bounds);
        self.auto_scroll(window, cx);
        self.ensure_layout(window);
        if std::mem::take(&mut self.follow) {
            self.follow_caret();
        }
        self.scroll.limit(self.scroll_limit());
        let elapsed = self.scrolled.elapsed().as_secs_f32();
        self.scrolled = Instant::now();
        // 停了很久以后的第一帧不能一步跳完。
        if self.scroll.advance(elapsed.min(1. / 30.)) {
            window.request_animation_frame();
        }

        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let offset = self.content_offset();
        let from = -f32::from(offset.y);
        let visible = self
            .layout
            .visible(from, from + f32::from(bounds.size.height));
        let origin = bounds.origin + offset;
        let caret = self.layout.place(self.buffer.selection.head, self.upstream);
        let rows: Vec<Line> = visible.clone().map(|i| self.line(i, window)).collect();
        let circles: Vec<_> = visible
            .clone()
            .zip(&rows)
            .filter_map(|(i, line)| {
                let (center, start) = (circle(line)?, self.layout.starts[i]);
                let half = px(CIRCLE / 2. + 4.);
                let corner = point(half, half);
                let center = origin + center;
                Some((
                    start,
                    Bounds::from_corners(center - corner, center + corner),
                ))
            })
            .collect();
        let tasks = window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let insert =
                |(start, area)| (start, window.insert_hitbox(area, HitboxBehavior::Normal));
            circles.into_iter().map(insert).collect()
        });
        let menu = self.prepare_menu(bounds, origin, caret, window, cx);
        Frame {
            hitbox,
            origin,
            theme: self.theme,
            code: self.bands(visible.clone(), |row| row.line.block.is_verbatim()),
            quotes: self.bands(visible.clone(), |row| row.line.is_quote()),
            selection: self.selection_rects(visible.clone()),
            composing: self.buffer.marked().map_or_else(Vec::new, |marked| {
                visible
                    .flat_map(|i| self.layout.rects(i, marked.clone()))
                    .collect()
            }),
            rows,
            caret,
            tasks,
            menu,
        }
    }

    fn line(&self, i: usize, window: &Window) -> Line {
        let row = self.layout.rows[i].clone();
        let is_done = row.line.block == Block::Task(true);
        let mut done = if is_done { 1. } else { 0. };
        if is_done
            && let Some((start, since)) = self.struck
            && start == self.layout.starts[i]
        {
            let t = (since.elapsed().as_secs_f32() / STRIKE.as_secs_f32()).min(1.);
            done = 1. - (1. - t).powi(3);
            if t < 1. {
                window.request_animation_frame();
            }
        }
        let mut strikes = self.layout.styled(i, |style| style.strike || is_done);
        if is_done {
            sweep(&mut strikes, done);
        }
        Line {
            top: self.layout.tops[i],
            chips: self.layout.chips(i),
            links: self.layout.styled(i, |style| style.link && !style.marker),
            strikes,
            done,
            row,
        }
    }

    /// 相邻的几行都符合时连成一整条。
    fn bands(&self, visible: Range<usize>, wanted: impl Fn(&Row) -> bool) -> Vec<Rect> {
        let mut bands: Vec<Rect> = Vec::new();
        let mut last = None;
        for i in visible {
            let row = &self.layout.rows[i];
            if !wanted(row) {
                continue;
            }
            let bottom = self.layout.tops[i] + row.height();
            match bands.last_mut() {
                // 两个代码块紧挨着时要分开。
                Some(band)
                    if last == Some(i.wrapping_sub(1))
                        && row.line.block != (Block::Fence { opening: true }) =>
                {
                    band.height = bottom - band.y;
                }
                _ => bands.push(Rect {
                    x: 0.,
                    y: self.layout.tops[i],
                    width: 0.,
                    height: row.height(),
                }),
            }
            last = Some(i);
        }
        bands
    }

    fn selection_rects(&self, visible: Range<usize>) -> Vec<Rect> {
        let range = self.buffer.selection.range();
        if range.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for i in visible {
            let row = &self.layout.rows[i];
            let start = self.layout.starts[i];
            let end = self
                .layout
                .starts
                .get(i + 1)
                .map_or(self.buffer.text().len(), |next| next - 1);
            if range.end < start || range.start > end {
                continue;
            }
            let mut rects = self.layout.rects(i, range.clone());
            // 选中了换行时，行尾多画一截，空行也看得出被选中。
            if range.start <= end && range.end > end {
                let place = self.layout.place(end, false);
                match rects.last_mut() {
                    Some(last) => last.width += 5.,
                    None => rects.push(Rect {
                        x: place.x,
                        y: place.y,
                        width: 5.,
                        height: place.height,
                    }),
                }
            }
            // 填满行距，几行选区连成一片。
            if range.start < start
                && let Some(first) = rects.first_mut()
                && i > 0
            {
                first.y -= row.above;
                first.height += row.above;
            }
            if range.end > end
                && let Some(last) = rects.last_mut()
            {
                last.height += row.below;
            }
            found.extend(rects);
        }
        found
    }

    /// 光标现在有多亮，并约好下次什么时候再画。
    fn caret_opacity(&mut self, window: &Window, cx: &mut Context<Self>) -> f32 {
        self.blink_timer = None;
        if !self.focus.is_focused(window) || !self.buffer.selection.is_empty() {
            return 0.;
        }
        // 别的窗口在用键盘：淡淡地标出位置，不闪。
        if !window.is_window_active() {
            return 0.45;
        }
        let (opacity, wait) = blink::caret(self.rested.elapsed());
        if let Some(wait) = wait {
            self.blink_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }));
        }
        opacity
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        task: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.menu = None;
        if task.is_some() {
            self.pressed_task = task;
            return;
        }
        self.ensure_layout(window);
        let Some((offset, upstream)) = self.offset_at(event.position) else {
            return;
        };
        if event.modifiers.secondary(cx)
            && let Some(url) = self.layout.link_at(offset)
            && ["https://", "http://", "mailto:"]
                .iter()
                .any(|scheme| url.starts_with(scheme))
        {
            cx.open_url(url);
            return;
        }
        let unit = match event.click_count {
            0 | 1 => Unit::Character,
            2 => Unit::Word,
            _ => Unit::Line,
        };
        let anchor = if event.modifiers.shift {
            let anchor = self.buffer.selection.anchor;
            anchor..anchor
        } else {
            self.unit_at(unit, offset)
        };
        self.drag = Some(Drag {
            anchor,
            unit,
            position: event.position,
        });
        self.drag_to(offset, upstream, window, cx);
    }

    /// `offset` 所在的字、词或行。
    fn unit_at(&self, unit: Unit, offset: usize) -> Range<usize> {
        let text = self.buffer.text();
        match unit {
            Unit::Character => offset..offset,
            Unit::Word => movement::word_at(text, offset),
            Unit::Line => {
                let line = movement::line_range(text, offset);
                line.start..(line.end + 1).min(text.len())
            }
        }
    }

    fn drag_to(
        &mut self,
        offset: usize,
        upstream: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = &self.drag else { return };
        let anchor = drag.anchor.clone();
        let here = self.unit_at(drag.unit, offset);
        let selection = if here.start < anchor.start {
            Selection::new(anchor.end, here.start)
        } else {
            Selection::new(anchor.start, here.end.max(anchor.end))
        };
        self.select(selection, upstream, window, cx);
        // 鼠标在哪里，用户就看着哪里，不用跟着光标滚。
        self.follow = false;
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.drag.is_none() {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            // 在别的窗口上松开时收不到松开事件。
            self.end_drag(cx);
            return;
        }
        self.ensure_layout(window);
        if let Some(drag) = &mut self.drag {
            drag.position = event.position;
        }
        if let Some((offset, upstream)) = self.offset_at(event.position) {
            self.drag_to(offset, upstream, window, cx);
        }
    }

    fn mouse_up(&mut self, task: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pressed) = self.pressed_task.take()
            && task == Some(pressed)
        {
            self.toggle_task(pressed, window, cx);
        }
        if self.drag.is_some() {
            self.end_drag(cx);
        }
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
        self.reveal_at = self.buffer.selection.head;
        cx.notify();
    }

    /// 拖选到了编辑器外面：接着往那边滚，越远越快。
    fn auto_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(drag), Some(bounds)) = (&self.drag, self.bounds) else {
            return;
        };
        let position = drag.position;
        let above = f32::from(bounds.top() - position.y).max(0.);
        let below = f32::from(position.y - bounds.bottom()).max(0.);
        if above == 0. && below == 0. {
            return;
        }
        let elapsed = self.scrolled.elapsed().min(Duration::from_millis(33));
        let speed = (below - above) * 12. + (below - above).signum() * 60.;
        let target = self.scroll.offset() + speed * elapsed.as_secs_f32();
        self.ensure_layout(window);
        let target = target.clamp(0., self.scroll_limit());
        if target != self.scroll.offset() {
            self.scroll.jump(target);
            if let Some((offset, upstream)) = self.offset_at(position) {
                self.drag_to(offset, upstream, window, cx);
            }
            window.request_animation_frame();
        }
    }

    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let (delta, precise) = match event.delta {
            ScrollDelta::Pixels(delta) => (delta, true),
            ScrollDelta::Lines(lines) => (lines.map(|lines| px(lines * 20.)), false),
        };
        // 横着滑留给外面切换笔记。
        if delta.x.abs() > delta.y.abs() {
            return;
        }
        let before = self.scroll.position();
        self.scroll.wheel(
            delta.y.into(),
            self.scroll_limit(),
            precise,
            event.touch_phase,
        );
        if self.scroll.position() != before {
            self.follow = false;
            cx.stop_propagation();
        }
        cx.notify();
    }

    fn prepare_menu(
        &self,
        bounds: Bounds<Pixels>,
        origin: Point<Pixels>,
        caret: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        const EDGE: f32 = 8.;
        let wanted =
            MENU_ITEM * (menu.matches.len() as f32).min(MENU_ITEMS) + MENU_PADDING * 2. + 2.;
        let top = origin.y + px(caret.y);
        let bottom = top + px(caret.height + 4.);
        let below = f32::from(bounds.bottom() - bottom) - EDGE;
        let above = f32::from(top - bounds.top()) - EDGE - 4.;
        let flipped = below < wanted && above > below;
        let height = wanted.min(if flipped { above } else { below }).max(0.);
        let width = MENU_WIDTH.min(f32::from(bounds.size.width) - EDGE * 2.);
        let x = (origin.x + px(caret.x) - px(12.))
            .min(bounds.right() - px(width + EDGE))
            .max(bounds.left() + px(EDGE));
        let y = if flipped {
            top - px(4. + height)
        } else {
            bottom
        };
        let mut element = self.render_menu(width, height, cx).into_any_element();
        element.prepaint_as_root(
            point(x, y),
            size(
                AvailableSpace::Definite(px(width)),
                AvailableSpace::Definite(px(height)),
            ),
            window,
            cx,
        );
        Some(element)
    }

    fn render_menu(&self, width: f32, height: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let menu = self.menu.as_ref();
        let matches = menu.map_or(&[][..], |menu| &menu.matches);
        let selected = menu.map_or(0, |menu| menu.selected);
        let items = matches.iter().enumerate().map(|(n, &i)| {
            let item = &ITEMS[i];
            div()
                .id(n)
                .flex_none()
                .h(px(MENU_ITEM))
                .px(px(8.))
                .gap(px(10.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .cursor_pointer()
                .when(n == selected, |row| row.bg(hover_fill(theme)))
                // 菜单弹在静止的鼠标底下时不抢选中，鼠标动了才跟。
                .on_mouse_move(cx.listener(move |this, _, _, cx| {
                    if let Some(menu) = &mut this.menu
                        && menu.selected != n
                    {
                        menu.selected = n;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(menu) = &mut this.menu {
                        menu.selected = n;
                    }
                    this.choose_menu_item(window, cx);
                }))
                .child(symbol(item.action, theme.secondary))
                .child(item.name(self.lang))
        });
        let list = div()
            .id("slash-list")
            .size_full()
            .p(px(MENU_PADDING))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .when_some(menu, |list, menu| list.track_scroll(&menu.scroll))
            .children(items);
        div()
            .occlude()
            .w(px(width))
            .h(px(height))
            .rounded(px(10.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .shadow_lg()
            .overflow_hidden()
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(theme.text)
            .child(list)
    }
}

/// 只留前面 `share` 这么长，折行的从第一行开始划。
fn sweep(rects: &mut Vec<Rect>, share: f32) {
    let mut left = rects.iter().map(|rect| rect.width).sum::<f32>() * share;
    rects.retain_mut(|rect| {
        rect.width = rect.width.min(left);
        left -= rect.width;
        rect.width > 0.
    });
}

/// 待办圆圈的圆心，相对正文左上角。
fn circle(line: &Line) -> Option<Point<Pixels>> {
    let row = &line.row;
    let shown = matches!(row.line.block, Block::Task(_)) && row.has_gutter();
    shown.then(|| {
        point(
            px(row.indent - GUTTER + CIRCLE / 2.),
            px(line.top + row.line_height / 2.),
        )
    })
}

impl Frame {
    fn area(&self, rect: Rect) -> Bounds<Pixels> {
        Bounds::new(
            self.origin + point(px(rect.x), px(rect.y)),
            size(px(rect.width), px(rect.height)),
        )
    }

    fn paint(&self, caret: f32, window: &mut Window, cx: &mut App) {
        let theme = &self.theme;
        let width = f32::from(self.hitbox.bounds.size.width) - PADDING_X * 2.;
        for band in &self.code {
            let area = self.area(Rect { width, ..*band });
            window.paint_quad(fill(area, theme.text.opacity(0.05)).corner_radii(px(8.)));
        }
        for band in &self.quotes {
            let bar = Rect {
                y: band.y + 1.,
                width: 3.,
                height: band.height - 2.,
                ..*band
            };
            window.paint_quad(fill(self.area(bar), theme.accent).corner_radii(px(1.5)));
        }
        for line in &self.rows {
            for chip in &line.chips {
                let area = self.area(Rect {
                    x: chip.x + 1.,
                    y: chip.y + 2.5,
                    width: chip.width - 2.,
                    height: chip.height - 5.,
                });
                window.paint_quad(fill(area, theme.text.opacity(0.08)).corner_radii(px(5.)));
            }
        }
        for rect in &self.selection {
            window.paint_quad(fill(self.area(*rect), theme.accent.opacity(0.22)));
        }
        for line in &self.rows {
            self.paint_line(line, width, window, cx);
        }
        for rect in &self.composing {
            let underline = Rect {
                y: rect.y + rect.height - 3.,
                height: 1.,
                ..*rect
            };
            window.paint_quad(fill(self.area(underline), theme.text));
        }
        if caret > 0. {
            let height = (self.caret.height - 4.).min(26.);
            let area = self.area(Rect {
                x: self.caret.x - 0.5,
                y: self.caret.y + (self.caret.height - height) / 2.,
                width: CARET,
                height,
            });
            window.paint_quad(fill(area, theme.accent.opacity(caret)).corner_radii(px(1.)));
        }
    }

    fn paint_line(&self, line: &Line, width: f32, window: &mut Window, cx: &mut App) {
        let theme = &self.theme;
        let row = &line.row;
        let base = match row.line.block {
            Block::Task(_) => blend(theme.text, theme.done, line.done),
            _ if row.line.is_quote() => theme.secondary,
            _ => theme.text,
        };
        self.paint_gutter(line, width, window, cx);

        let origin = self.origin + point(px(row.indent), px(line.top));
        let mask = window.content_mask().bounds;
        for (n, visual) in row.visuals.iter().enumerate() {
            let y = origin.y + px(n as f32 * row.line_height);
            // 一段很长的文字也只画看得见的几行。
            if y > mask.bottom() || y + px(row.line_height) < mask.top() {
                continue;
            }
            for piece in &visual.pieces {
                let style = piece.style;
                let color = if style.marker {
                    theme.secondary.opacity(0.6)
                } else if style.ghost {
                    theme.accent.opacity(0.75)
                } else if style.link {
                    theme.accent
                } else {
                    base
                };
                let at = point(origin.x + px(piece.x), y + px(row.shift(&piece.layout)));
                paint_text(&piece.layout, at, row.line_height, color, window, cx);
            }
        }
        for rect in &line.links {
            let underline = Rect {
                y: rect.y + rect.height - 3.,
                height: 1.,
                ..*rect
            };
            window.paint_quad(fill(self.area(underline), theme.accent.opacity(0.35)));
        }
        for rect in &line.strikes {
            let strike = Rect {
                y: rect.y + rect.height / 2. + 0.5,
                height: 1.25,
                ..*rect
            };
            window.paint_quad(fill(self.area(strike), base));
        }
    }

    /// 正文左边的圆圈、圆点、编号，以及分隔线。
    fn paint_gutter(&self, line: &Line, width: f32, window: &mut Window, cx: &mut App) {
        let theme = &self.theme;
        let row = &line.row;
        let middle = line.top + row.line_height / 2.;
        if row.line.block == Block::Divider && !row.shows_prefix() {
            let x = if row.line.is_quote() { QUOTE } else { 0. };
            let rule = self.area(Rect {
                x,
                y: middle,
                width: width - x,
                height: 1.,
            });
            window.paint_quad(fill(rule, theme.text.opacity(0.16)));
            return;
        }
        if !row.has_gutter() {
            return;
        }
        let left = row.indent - GUTTER;
        match row.line.block {
            Block::Bullet => {
                let side = 5.;
                let dot = self.area(Rect {
                    x: left + (CIRCLE - side) / 2.,
                    y: middle - side / 2.,
                    width: side,
                    height: side,
                });
                window.paint_quad(fill(dot, theme.accent).corner_radii(px(side / 2.)));
            }
            Block::Numbered(_) => {
                if let Some(label) = &row.label {
                    // 编号靠右，一位数和两位数的正文对齐。
                    let x = row.indent - 7. - f32::from(label.width);
                    let at = self.origin + point(px(x), px(line.top + row.shift(label)));
                    paint_text(label, at, row.line_height, theme.secondary, window, cx);
                }
            }
            Block::Task(_) => {
                if let Some(center) = circle(line) {
                    paint_circle(self.origin + center, line.done, theme, window);
                }
            }
            _ => {}
        }
    }
}

fn paint_text(
    layout: &gpui::LineLayout,
    at: Point<Pixels>,
    line_height: f32,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let run = DecorationRun {
        len: layout.len as u32,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let height = px(line_height);
    if let Err(error) = layout.paint(at, height, TextAlign::Left, None, &[run], window, cx) {
        eprintln!("画正文失败：{error}");
    }
}

fn paint_circle(center: Point<Pixels>, done: f32, theme: &Theme, window: &mut Window) {
    let disc = |radius: f32| {
        let corner = point(px(radius), px(radius));
        Bounds::from_corners(center - corner, center + corner)
    };
    let radius = CIRCLE / 2.;
    if done < 1. {
        let ring = gpui::outline(disc(radius), theme.secondary, gpui::BorderStyle::Solid)
            .corner_radii(px(radius))
            .border_widths(px(1.5));
        window.paint_quad(ring);
    }
    if done == 0. {
        return;
    }
    let filled = radius * (0.4 + 0.6 * done);
    window.paint_quad(fill(disc(filled), theme.accent.opacity(done)).corner_radii(px(filled)));
    let mut check = PathBuilder::stroke(px(1.8));
    let at = |x: f32, y: f32| center + point(px(x * done), px(y * done));
    check.move_to(at(-3.6, 0.3));
    check.line_to(at(-1.1, 2.9));
    check.line_to(at(3.7, -2.7));
    if let Ok(check) = check.build() {
        window.paint_path(check, theme.on_accent.opacity(done));
    }
}

macro_rules! icon {
    ($body:literal) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">"##,
            $body,
            "</svg>"
        )
    };
}

/// 菜单项左边的小图标。
fn symbol(action: Action, color: Hsla) -> AnyElement {
    let data = match action {
        Action::Run(Command::Heading(level)) => {
            return div()
                .w(px(18.))
                .flex_none()
                .text_size(px(12.))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(color)
                .child(format!("H{level}"))
                .into_any_element();
        }
        Action::Run(Command::TaskList) => {
            icon!(r#"<circle cx="12" cy="12" r="8.5"/><path d="m8.4 12.3 2.5 2.5 4.8-5.3"/>"#)
        }
        Action::Run(Command::BulletList) => {
            icon!(
                r#"<path d="M9.5 6.5H20M9.5 12H20M9.5 17.5H20M4.8 6.5h.01M4.8 12h.01M4.8 17.5h.01"/>"#
            )
        }
        Action::Run(Command::NumberedList) => {
            icon!(
                r#"<path d="M10.5 6.5H20M10.5 12H20M10.5 17.5H20M4 5.2l1.5-.9v5M3.8 14.8c.6-1.2 2.9-1 2.7.5-.1 1-1.6 1.7-2.7 3.2h2.9"/>"#
            )
        }
        Action::Run(Command::Quote) => {
            icon!(r#"<path d="M5 5v14M10 8h10M10 12h10M10 16h6"/>"#)
        }
        Action::Run(Command::CodeBlock) => {
            icon!(r#"<path d="m8.5 7.5-4.5 4.5 4.5 4.5M15.5 7.5 20 12l-4.5 4.5"/>"#)
        }
        Action::Run(Command::Divider) => icon!(r#"<path d="M4 12h16"/>"#),
        Action::Today => {
            icon!(
                r#"<rect x="4" y="5.5" width="16" height="14.5" rx="2.5"/><path d="M4 10h16M8.5 3.5v4M15.5 3.5v4"/>"#
            )
        }
        Action::Now => icon!(r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7.2V12l3 2"/>"#),
        Action::Run(_) => {
            icon!(
                r#"<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>"#
            )
        }
    };
    svg()
        .data(data.as_bytes())
        .size(px(18.))
        .flex_none()
        .text_color(color)
        .into_any_element()
}
