//! 各处共用的小控件。

use gpui::{
    Context, Div, ElementId, Hsla, SharedString, Stateful, Svg, Window, div, prelude::*, px, svg,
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
