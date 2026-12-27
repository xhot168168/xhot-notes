//! 各处共用的小控件。

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyView, App, Context, Div, ElementId, Hsla, SharedString,
    Stateful, Svg, Window, div, ease_out_quint, prelude::*, px, svg,
};

use crate::ripple::ripple;
use crate::{FONT, Theme};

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

/// 分段开关里的一段，选中的有底色。几段放进 [`segments`]。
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
    // 用淡色底配正文颜色，八种主题色都看得清。
    let tint = theme.accent.opacity(0.24);
    let (fill, hover) = if chosen {
        (tint, tint)
    } else {
        (gpui::transparent_black(), hover_fill(theme))
    };
    pressable_on(id, 6., hover, theme.text)
        .h(px(24.))
        .px(px(10.))
        .flex()
        .flex_none()
        .items_center()
        .bg(fill)
}

pub fn segments(theme: &Theme) -> Div {
    div()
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

/// 开关。不能用时变淡，点击由调用方处理。
pub fn switch(id: &'static str, on: bool, enabled: bool, theme: &Theme) -> Stateful<Div> {
    let (from, to) = if on { (0., 1.) } else { (1., 0.) };
    let (pill, knob) = switch_colors(on, theme);
    div()
        .id(id)
        .w(px(38.))
        .h(px(22.))
        .flex_none()
        .relative()
        .rounded_full()
        .bg(pill)
        .when(enabled, |it| it.cursor_pointer())
        .when(!enabled, |it| it.opacity(0.4))
        .child(
            div()
                .absolute()
                .top(px(3.))
                .size(px(16.))
                .rounded_full()
                .bg(knob)
                .with_animation(
                    // 状态写进编号，每次切换都从头滑一次。
                    (id, usize::from(on)),
                    Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                    move |knob, t| knob.left(px(3. + 16. * (from + (to - from) * t))),
                ),
        )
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
}
