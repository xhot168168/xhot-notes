//! 底栏：左边是格式按钮，右边是 XHot 和两个入口。没存上时 XHot 旁边写着原因。

use gpui::{Context, MouseButton, div, prelude::*, px};
use xhot_editor::Command;
use xhot_ui::widgets::{hint, icon, tool};
use xhot_ui::{Theme, icons};

use super::keys;
use super::shell::{Page, Shell};
use super::writing::Saved;

pub const HEIGHT: f32 = 40.;
/// 比别处的图标大一点，这一排常用。
const ICON: f32 = 18.;
const MASCOT: f32 = 22.;

impl Shell {
    pub(super) fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let texts = self.texts();
        let formats = [
            ("bold", icons::BOLD, Command::Bold, texts.bold, false, "B"),
            (
                "italic",
                icons::ITALIC,
                Command::Italic,
                texts.italic,
                false,
                "I",
            ),
            (
                "strikethrough",
                icons::STRIKETHROUGH,
                Command::Strikethrough,
                texts.strikethrough,
                true,
                "X",
            ),
            ("code", icons::CODE, Command::Code, texts.code, false, "E"),
            (
                "quote",
                icons::QUOTE,
                Command::Quote,
                texts.quote,
                true,
                "U",
            ),
            (
                "task",
                icons::TASK,
                Command::TaskList,
                texts.task,
                true,
                "9",
            ),
            (
                "bullets",
                icons::BULLETS,
                Command::BulletList,
                texts.bullets,
                true,
                "8",
            ),
            (
                "numbers",
                icons::NUMBERS,
                Command::NumberedList,
                texts.numbers,
                true,
                "7",
            ),
            ("link", icons::LINK, Command::Link, texts.link, false, "K"),
        ];
        let formats = formats.map(|(id, picture, command, name, shift, key)| {
            tool(id, name, &theme)
                .debug_selector(|| id.into())
                .child(icon(picture, ICON, theme.secondary))
                .tooltip(hint(keys::hint(name, shift, key), &theme))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.editor
                        .update(cx, |editor, cx| editor.run(command, window, cx));
                }))
        });
        let doors = [
            (
                "all-notes",
                icons::NOTES,
                texts.all_notes,
                "P",
                Page::AllNotes,
            ),
            ("settings", icons::GEAR, texts.settings, ",", Page::Settings),
        ];
        let doors = doors.map(|(id, picture, name, key, page)| {
            tool(id, name, &theme)
                .debug_selector(|| id.into())
                .child(icon(picture, ICON, theme.secondary))
                .tooltip(hint(keys::hint(name, false, key), &theme))
                .on_click(cx.listener(move |this, _, window, cx| this.go(page, window, cx)))
        });
        div()
            .debug_selector(|| "footer".into())
            .flex_none()
            .h(px(HEIGHT))
            .mx(px(14.))
            .border_t_1()
            .border_color(theme.text.opacity(0.1))
            .flex()
            .items_center()
            // 点底栏不能让编辑器失去焦点。
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .children(formats)
            .child(div().flex_1().min_w(px(4.)))
            .child(
                div()
                    .debug_selector(|| "xhot".into())
                    .flex_none()
                    .relative()
                    .child(self.mascot.render(MASCOT, theme.text, theme.background))
                    .children(self.render_puff(MASCOT, cx)),
            )
            .children(self.render_trouble(&theme))
            .child(div().w(px(4.)).flex_none())
            .children(doors)
    }

    /// 没存上的原因，一直写着，直到存上为止。
    fn render_trouble(&self, theme: &Theme) -> Option<impl IntoElement + use<>> {
        let Saved::No(failure) = &self.saved else {
            return None;
        };
        let texts = self.texts();
        let more = (texts.not_saved_more)(&failure.full);
        Some(
            div()
                .id("trouble")
                .debug_selector(|| "trouble".into())
                .min_w_0()
                .pl(px(4.))
                .truncate()
                .text_size(px(11.))
                .line_height(px(18.))
                .text_color(theme.danger)
                .child(capitalized(&failure.short(texts)))
                .tooltip(hint(more, theme)),
        )
    }
}

/// 原因平时写在句子中间，单独放时首字母大写。
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
