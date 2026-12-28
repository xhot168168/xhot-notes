//! 各处共用的小控件。

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyView, App, Bounds, BoxShadow, Context, Div, ElementId, Hsla, Pixels, SharedString, Stateful,
    Svg, Window, canvas, div, ease_out_quint, fill, point, prelude::*, px, size, svg,
};

use crate::ripple::ripple;
use crate::theme::blend;
use crate::{FONT, Theme};

/// 滑块从哪里滑到哪里，相对它所在的控件。
struct Slide {
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    since: Option<Instant>,
}

/// 滑块这一帧画在哪里。`target` 变了就从眼下的位置滑过去，第一次直接就位。只能在绘制时调用。
fn slide(
    id: &'static str,
    target: Bounds<Pixels>,
    lasts: Duration,
    ease: impl Fn(f32) -> f32,
    window: &mut Window,
    cx: &mut App,
) -> Bounds<Pixels> {
    let state = window.use_keyed_state(id, cx, |_, _| Slide {
        from: target,
        to: target,
        since: None,
    });
    let (now, moving) = state.update(cx, |slide, _| slide.step(target, lasts, ease));
    if moving {
        window.request_animation_frame();
    }
    now
}

impl Slide {
    fn step(
        &mut self,
        target: Bounds<Pixels>,
        lasts: Duration,
        ease: impl Fn(f32) -> f32,
    ) -> (Bounds<Pixels>, bool) {
        let t = self.since.map_or(1., |since| {
            (since.elapsed().as_secs_f32() / lasts.as_secs_f32()).min(1.)
        });
        let share = ease(t);
        let mix = |from: Pixels, to: Pixels| from + (to - from) * share;
        let (from, to) = (self.from, self.to);
        let now = Bounds::new(
            point(
                mix(from.origin.x, to.origin.x),
                mix(from.origin.y, to.origin.y),
            ),
            size(
                mix(from.size.width, to.size.width),
                mix(from.size.height, to.size.height),
            ),
        );
        if target != self.to {
            *self = Self {
                from: now,
                to: target,
                since: Some(Instant::now()),
            };
            return (now, true);
        }
        (now, t < 1.)
    }
}

pub fn icon(data: &'static str, side: f32, color: Hsla) -> Svg {
    svg()
        .data(data.as_bytes())
        .size(px(side))
        .flex_none()
        .text_color(color)
}

/// 鼠标悬停时的底色。
pub fn hover_fill(theme: &Theme) -> Hsla {
    theme.text.opacity(0.06)
}

/// 带涟漪和悬停底色的可点击区域，尺寸和内容由调用方补上。
pub fn pressable(id: impl Into<ElementId>, corner: f32, theme: &Theme) -> Stateful<Div> {
    pressable_on(id, corner, hover_fill(theme), theme.text)
}

/// 同上，用于自己有底色的控件：`hover` 是悬停时的底色，`wave` 是涟漪颜色。
/// 悬停样式只能设一次，调用方不要再调 `hover`。
pub fn pressable_on(
    id: impl Into<ElementId>,
    corner: f32,
    hover: Hsla,
    wave: Hsla,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .rounded(px(corner))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(ripple("ripple", px(corner), wave))
}

pub fn icon_button(
    id: impl Into<ElementId>,
    data: &'static str,
    label: impl Into<SharedString>,
    color: Hsla,
    theme: &Theme,
) -> Stateful<Div> {
    tool(id, label, theme).child(icon(data, 16., color))
}

/// 28 px 见方的按钮，内容居中，由调用方放入。
pub fn tool(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: &Theme,
) -> Stateful<Div> {
    pressable(id, 7., theme)
        .size(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .aria_label(label)
}

/// 分段开关里的一段。几段放进 [`segments`]，选中的底色由它画。
pub fn segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    chosen: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let color = if chosen { theme.text } else { theme.secondary };
    blank_segment(id, chosen, theme)
        .text_color(color)
        .child(label.into())
}

/// 同上，内容由调用方放入。
pub fn blank_segment(id: impl Into<ElementId>, chosen: bool, theme: &Theme) -> Stateful<Div> {
    let hover = if chosen {
        gpui::transparent_black()
    } else {
        hover_fill(theme)
    };
    pressable_on(id, 6., hover, theme.text)
        .h(px(24.))
        .px(px(10.))
        .flex()
        .flex_none()
        .items_center()
}

/// `chosen` 是选中的那一段排第几，底色从原来那一段滑过来。
pub fn segments(id: &'static str, chosen: usize, theme: &Theme) -> Div {
    // 用淡色底配正文颜色，八种主题色都看得清。
    let tint = theme.accent.opacity(0.24);
    let spot = Rc::new(Cell::new(Bounds::default()));
    let highlight = canvas(|_, _, _| (), {
        let spot = spot.clone();
        move |area, (), window, cx| {
            let target = spot.get() - area.origin;
            let lasts = Duration::from_millis(320);
            let now = slide(id, target, lasts, ease_out_quint(), window, cx);
            window.paint_quad(fill(now + area.origin, tint).corner_radii(px(6.)));
        }
    });
    div()
        .on_children_prepainted(move |children, _, _| {
            // 第一个是底色自己。
            if let Some(bounds) = children.get(chosen + 1) {
                spot.set(*bounds);
            }
        })
        .relative()
        .child(highlight.absolute().inset_0())
        .flex()
        .flex_none()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(8.))
        .bg(hover_fill(theme))
        .text_size(px(13.))
        .line_height(px(18.))
}

/// 开关的胶囊和圆钮各是什么颜色。主题色和灰色压在底色上都看得清，
/// 所以圆钮一律用底色，八种主题色、深浅两套下都分明。
fn switch_colors(on: bool, theme: &Theme) -> (Hsla, Hsla) {
    let pill = if on { theme.accent } else { theme.done };
    (pill, theme.background)
}

// From Uiverse.io by gharsh11032000 - https://uiverse.io/gharsh11032000/green-liger-89
// MIT License, Copyright (c) gharsh11032000 (Harsh Gupta)
/// 开关。圆钮和胶囊一样高，滑过头一点再弹回来，颜色跟着主题。不能用时变淡，点击由调用方处理。
pub fn switch(id: &'static str, on: bool, enabled: bool, theme: &Theme) -> Stateful<Div> {
    const HEIGHT: f32 = 22.;
    const TRAVEL: f32 = 17.6;
    let (off_pill, knob) = switch_colors(false, theme);
    let (on_pill, _) = switch_colors(true, theme);
    let paint = move |area: Bounds<Pixels>, (), window: &mut Window, cx: &mut App| {
        let x = if on { TRAVEL } else { 0. };
        let target = Bounds::new(point(px(x), px(0.)), size(px(HEIGHT), px(HEIGHT)));
        let lasts = Duration::from_millis(400);
        let now = slide(id, target, lasts, ease_out_back, window, cx);
        let share = (now.origin.x / px(TRAVEL)).clamp(0., 1.);
        let round = px(HEIGHT / 2.);
        let pill = blend(off_pill, on_pill, share);
        window.paint_quad(fill(area, pill).corner_radii(round));
        let shadow = BoxShadow {
            color: gpui::black().opacity(0.4),
            offset: point(px(0.), px(6.5)),
            blur_radius: px(13.),
            spread_radius: px(0.),
            inset: false,
        };
        let now = now + area.origin;
        window.paint_drop_shadows(now, round.into(), &[shadow]);
        // 圆钮和页面底色一样，没有这圈边会像胶囊缺了一块。
        let knob = fill(now, knob).corner_radii(round);
        window.paint_quad(knob.border_widths(px(2.)).border_color(pill));
    };
    div()
        .id(id)
        .w(px(38.5))
        .h(px(HEIGHT))
        .flex_none()
        .when(enabled, |it| it.cursor_pointer())
        .when(!enabled, |it| it.opacity(0.4))
        .child(canvas(|_, _, _| (), paint).size_full())
}

/// 冲过头约一成再回来，就是 CSS 的 `cubic-bezier(0.175, 0.885, 0.32, 1.275)`。
fn ease_out_back(t: f32) -> f32 {
    const BACK: f32 = 1.70158;
    let rest = t - 1.;
    1. + (BACK + 1.) * rest.powi(3) + BACK * rest.powi(2)
}

/// 给 `tooltip` 用的说明。
pub fn hint(
    text: impl Into<SharedString>,
    theme: &Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let (text, theme) = (text.into(), *theme);
    move |_, cx| {
        let text = text.clone();
        cx.new(|_| Hint { text, theme }).into()
    }
}

/// 悬停时显示的全文。
pub struct Hint {
    pub text: SharedString,
    pub theme: Theme,
}

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        div()
            .max_w(px(300.))
            .px(px(10.))
            .py(px(7.))
            .rounded(px(8.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .shadow_md()
            .font_family(FONT)
            .text_size(px(13.))
            .line_height(px(19.))
            .text_color(theme.text)
            .child(self.text.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::contrast;
    use crate::{Accent, Appearance};

    #[test]
    fn the_knob_stands_out_in_every_theme() {
        let mut poor = vec![];
        for appearance in [Appearance::Light, Appearance::Dark] {
            for accent in Accent::ALL {
                for on in [true, false] {
                    let theme = Theme::new(appearance, accent);
                    let (pill, knob) = switch_colors(on, &theme);
                    let ratio = contrast(pill.into(), knob.into());
                    if ratio < 3. {
                        poor.push(format!("{appearance:?} {accent:?} {on} {ratio:.2}"));
                    }
                }
            }
        }
        assert!(poor.is_empty(), "{poor:#?}");
    }

    #[test]
    fn a_slide_starts_in_place_and_turns_from_where_it_is() {
        let at = |x: f32| Bounds::new(point(px(x), px(0.)), size(px(10.), px(10.)));
        let lasts = Duration::from_secs(1);
        let ago = |millis| Instant::now().checked_sub(Duration::from_millis(millis));
        let mut slide = Slide {
            from: at(0.),
            to: at(0.),
            since: None,
        };
        assert_eq!(slide.step(at(0.), lasts, |t| t), (at(0.), false));
        assert_eq!(slide.step(at(100.), lasts, |t| t), (at(0.), true));
        slide.since = ago(500);
        let (turned, _) = slide.step(at(0.), lasts, |t| t);
        assert!((50. ..60.).contains(&f32::from(turned.origin.x)));
        assert_eq!(slide.from, turned, "半路改主意，从眼下的位置往回");
        slide.since = ago(2000);
        assert_eq!(slide.step(at(0.), lasts, |t| t), (at(0.), false));
    }
}
