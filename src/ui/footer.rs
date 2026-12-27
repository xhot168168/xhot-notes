//! 底栏：左边是格式按钮，右边是 XHot、保存状态和两个入口。

use gpui::{Context, MouseButton, div, prelude::*, px};
use xhot_editor::Command;
use xhot_ui::widgets::{hint, icon_button};
use xhot_ui::{Theme, icons};

use super::keys;
use super::shell::{Page, Shell};
use super::writing::Saved;

pub const HEIGHT: f32 = 40.;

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
        ];
        let formats = formats.map(|(id, picture, command, name, shift, key)| {
            icon_button(id, picture, name, theme.secondary, &theme)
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
            icon_button(id, picture, name, theme.secondary, &theme)
                .tooltip(hint(keys::hint(name, false, key), &theme))
                .on_click(cx.listener(move |this, _, window, cx| this.go(page, window, cx)))
        });
        div()
            .flex_none()
            .h(px(HEIGHT))
            .mx(px(14.))
            .border_t_1()
            .border_color(theme.text.opacity(0.1))
            .flex()
            .items_center()
            .gap(px(2.))
            // 点底栏不能让编辑器失去焦点。
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .children(formats)
            .child(div().flex_1().min_w(px(8.)))
            .child(
                div()
                    .flex_none()
                    .child(self.mascot.render(22., theme.text, theme.background)),
            )
            .children(self.render_saved(&theme))
            .child(div().w(px(4.)).flex_none())
            .children(doors)
    }

    fn render_saved(&self, theme: &Theme) -> Option<impl IntoElement + use<>> {
        let texts = self.texts();
        let (label, color, more) = match &self.saved {
            Saved::Yes if self.is_blank() => return None,
            Saved::Yes => (texts.saved.to_owned(), theme.secondary, None),
            Saved::Soon => (texts.saving.to_owned(), theme.secondary, None),
            Saved::No(error) => (
                (texts.not_saved)(&error.short(texts)),
                theme.danger,
                Some((texts.not_saved_more)(&error.full)),
            ),
        };
        Some(
            div()
                .id("saved")
                .min_w_0()
                .pl(px(5.))
                .truncate()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(color)
                .child(label)
                .when_some(more, |it, more| it.tooltip(hint(more, theme))),
        )
    }
}
