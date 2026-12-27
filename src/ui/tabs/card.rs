//! 标签拖出标签栏后变成的文件卡片。

use std::path::Path;
use std::time::Instant;

use gpui::{
    Context, Div, Entity, FontWeight, Pixels, Point, SharedString, Window, div, prelude::*, px,
};
use xhot_ui::{FONT, Lang, Theme};

use super::TabBar;

/// 鼠标抓着卡片的哪里。
pub const GRIP: Point<Pixels> = gpui::point(px(20.), px(18.));
/// 出现要多久，秒。
const APPEAR: f32 = 0.14;

/// 卡片上写什么。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: SharedString,
    badge: SharedString,
    /// 空笔记没有文件，拖出去什么也不会发生。
    pub empty: bool,
}

impl Card {
    pub fn new(file: Option<&Path>, label: SharedString) -> Self {
        let name = file.and_then(Path::file_name);
        Self {
            name: name.map_or(label, |name| name.to_string_lossy().into_owned().into()),
            badge: file.map_or("MD".into(), badge_of),
            empty: file.is_none(),
        }
    }

    pub fn render(&self, theme: &Theme, lang: Lang) -> Div {
        let badge = if self.empty {
            theme.text.opacity(0.12)
        } else {
            theme.accent
        };
        let card = div()
            .flex()
            .items_center()
            .gap(px(9.))
            .h(px(40.))
            .max_w(px(280.))
            .px(px(12.))
            .rounded(px(10.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .font_family(FONT)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(theme.text)
            .whitespace_nowrap()
            .child(
                div()
                    .flex_none()
                    .px(px(5.))
                    .rounded(px(4.))
                    .bg(badge)
                    .text_size(px(10.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if self.empty {
                        theme.secondary
                    } else {
                        theme.on_accent
                    })
                    .child(self.badge.clone()),
            );
        if self.empty {
            card.border_dashed()
                .border_color(theme.secondary.opacity(0.5))
                .text_color(theme.secondary)
                .child(crate::i18n::texts(lang).no_file)
        } else {
            card.shadow_lg()
                .child(div().min_w_0().truncate().child(self.name.clone()))
        }
    }
}

/// 用扩展名当标记，看一眼就知道是什么。
pub fn badge_of(file: &Path) -> SharedString {
    let kind = file.extension().map(|kind| kind.to_string_lossy());
    match kind {
        Some(kind) if kind.chars().count() <= 5 => kind.to_uppercase().into(),
        _ => "…".into(),
    }
}

/// 跟着鼠标的那一层，由 GPUI 画在最上面。标签还在栏里时什么也不画。
pub struct Follower {
    pub bar: Entity<TabBar>,
    /// 按在标签的哪里。GPUI 按它摆这一层，要扣掉才能让鼠标抓在卡片固定的位置。
    pub offset: Point<Pixels>,
}

impl Render for Follower {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = self.bar.read(cx);
        let torn = bar.drag.as_ref().and_then(|drag| drag.torn.as_ref());
        div().children(torn.map(|torn| {
            let t = (since(torn.at) / APPEAR).min(1.);
            if t < 1. {
                window.request_animation_frame();
            }
            torn.card
                .render(&bar.theme, bar.lang)
                .absolute()
                .left(self.offset.x - GRIP.x)
                .top(self.offset.y - GRIP.y + px(6. * (1. - t)))
                .opacity(t)
        }))
    }
}

pub fn since(at: Instant) -> f32 {
    at.elapsed().as_secs_f32()
}
