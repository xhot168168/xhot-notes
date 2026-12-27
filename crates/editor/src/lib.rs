//! 边写边排版的 Markdown 编辑器。只认识文字和主题，不知道刘海、标签和文件。

use gpui::{Context, EventEmitter, FocusHandle, Focusable, Window, div, prelude::*, px};
use xhot_ui::Theme;

/// 格式栏、快捷键和 `/` 菜单共用的命令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Bold,
    Italic,
    Strikethrough,
    Code,
    Link,
    /// 1 到 3 级；已经是这一级时改回正文。
    Heading(u8),
    Quote,
    BulletList,
    NumberedList,
    TaskList,
    CodeBlock,
    Divider,
    Undo,
    Redo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorEvent {
    /// 文字变了。输入法组字过程中不发，确认后才发。
    Changed,
    /// 按了 Esc，且编辑器自己没有要关掉的东西（菜单、组字）。
    Escaped,
}

pub struct Editor {
    focus: FocusHandle,
    text: String,
    theme: Theme,
}

impl EventEmitter<EditorEvent> for Editor {}

impl Focusable for Editor {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

/// 程序启动时调用一次。
pub fn bind_keys(_: &mut gpui::App) {}

impl Editor {
    pub fn new(text: &str, theme: Theme, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: text.to_owned(),
            theme,
        }
    }

    /// 完整的 Markdown 原文，换行统一为 `\n`，不含还没确认的组字。
    pub fn text(&self) -> String {
        self.text.clone()
    }

    /// 换成另一篇，或磁盘上的新内容。不发 `Changed`，清空撤销记录，光标尽量留在原处。
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        text.clone_into(&mut self.text);
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// 正在组字或开着菜单。这时面板不能收回。
    pub fn is_busy(&self) -> bool {
        false
    }

    pub fn run(&mut self, _: Command, _: &mut Window, _: &mut Context<Self>) {}
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(24.))
            .track_focus(&self.focus)
            .text_color(self.theme.text)
            .child(self.text.clone())
    }
}
