//! 快捷键，以及它们各做什么。

use gpui::{
    App, ClipboardItem, Context, Div, InteractiveElement as _, KeyBinding, Window, actions,
};
use xhot_ui::shortcut;
use xhot_ui::text_input::{Copy, Cut, Paste, SelectAll};

use crate::buffer::{Edit, Selection};
use crate::{Command, Editor, EditorEvent, commands, movement};

pub const CONTEXT: &str = "Editor";

actions!(
    editor,
    [
        Backspace,
        DeleteForward,
        DeleteWordBack,
        DeleteWordForward,
        DeleteToLineStart,
        DeleteToLineEnd,
        Left,
        Right,
        Up,
        Down,
        WordLeft,
        WordRight,
        LineStart,
        LineEnd,
        ParagraphUp,
        ParagraphDown,
        PageUp,
        PageDown,
        Top,
        Bottom,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectWordLeft,
        SelectWordRight,
        SelectLineStart,
        SelectLineEnd,
        SelectParagraphUp,
        SelectParagraphDown,
        SelectPageUp,
        SelectPageDown,
        SelectTop,
        SelectBottom,
        Enter,
        PlainEnter,
        Tab,
        Outdent,
        Escape,
        ToggleTask,
        Undo,
        Redo,
        Bold,
        Italic,
        Strikethrough,
        Code,
        Link,
        Heading1,
        Heading2,
        Heading3,
        Quote,
        BulletList,
        NumberedList,
        TaskList,
        CodeBlock,
    ]
);

/// 程序启动时调用一次。
pub fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("shift-backspace", Backspace, context),
        KeyBinding::new("delete", DeleteForward, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
        KeyBinding::new("home", LineStart, context),
        KeyBinding::new("end", LineEnd, context),
        KeyBinding::new("pageup", PageUp, context),
        KeyBinding::new("pagedown", PageDown, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-up", SelectUp, context),
        KeyBinding::new("shift-down", SelectDown, context),
        KeyBinding::new("shift-home", SelectLineStart, context),
        KeyBinding::new("shift-end", SelectLineEnd, context),
        KeyBinding::new("shift-pageup", SelectPageUp, context),
        KeyBinding::new("shift-pagedown", SelectPageDown, context),
        KeyBinding::new("enter", Enter, context),
        KeyBinding::new("shift-enter", PlainEnter, context),
        KeyBinding::new("tab", Tab, context),
        KeyBinding::new("shift-tab", Outdent, context),
        KeyBinding::new("escape", Escape, context),
        // 复制粘贴沿用输入框的动作，「编辑」菜单才对编辑器也有效。
        KeyBinding::new(shortcut!("a"), SelectAll, context),
        KeyBinding::new(shortcut!("x"), Cut, context),
        KeyBinding::new(shortcut!("c"), Copy, context),
        KeyBinding::new(shortcut!("v"), Paste, context),
        KeyBinding::new(shortcut!("z"), Undo, context),
        KeyBinding::new(shortcut!("shift-z"), Redo, context),
        KeyBinding::new(shortcut!("enter"), ToggleTask, context),
        KeyBinding::new(shortcut!("b"), Bold, context),
        KeyBinding::new(shortcut!("i"), Italic, context),
        KeyBinding::new(shortcut!("shift-x"), Strikethrough, context),
        KeyBinding::new(shortcut!("e"), Code, context),
        KeyBinding::new(shortcut!("k"), Link, context),
        KeyBinding::new(shortcut!("alt-1"), Heading1, context),
        KeyBinding::new(shortcut!("alt-2"), Heading2, context),
        KeyBinding::new(shortcut!("alt-3"), Heading3, context),
        KeyBinding::new(shortcut!("shift-7"), NumberedList, context),
        KeyBinding::new(shortcut!("shift-8"), BulletList, context),
        KeyBinding::new(shortcut!("shift-9"), TaskList, context),
        // 系统把 Shift 加数字报成上面的符号，不再带 Shift。
        KeyBinding::new(shortcut!("&"), NumberedList, context),
        KeyBinding::new(shortcut!("*"), BulletList, context),
        KeyBinding::new(shortcut!("("), TaskList, context),
        KeyBinding::new(shortcut!("shift-e"), CodeBlock, context),
        KeyBinding::new(shortcut!("shift-u"), Quote, context),
    ]);
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("alt-left", WordLeft, context),
        KeyBinding::new("alt-right", WordRight, context),
        KeyBinding::new("shift-alt-left", SelectWordLeft, context),
        KeyBinding::new("shift-alt-right", SelectWordRight, context),
        KeyBinding::new("alt-up", ParagraphUp, context),
        KeyBinding::new("alt-down", ParagraphDown, context),
        KeyBinding::new("shift-alt-up", SelectParagraphUp, context),
        KeyBinding::new("shift-alt-down", SelectParagraphDown, context),
        KeyBinding::new("cmd-left", LineStart, context),
        KeyBinding::new("cmd-right", LineEnd, context),
        KeyBinding::new("shift-cmd-left", SelectLineStart, context),
        KeyBinding::new("shift-cmd-right", SelectLineEnd, context),
        KeyBinding::new("cmd-up", Top, context),
        KeyBinding::new("cmd-down", Bottom, context),
        KeyBinding::new("shift-cmd-up", SelectTop, context),
        KeyBinding::new("shift-cmd-down", SelectBottom, context),
        KeyBinding::new("alt-backspace", DeleteWordBack, context),
        KeyBinding::new("alt-delete", DeleteWordForward, context),
        KeyBinding::new("cmd-backspace", DeleteToLineStart, context),
        // 系统输入框都有的 Emacs 式按键。
        KeyBinding::new("ctrl-a", LineStart, context),
        KeyBinding::new("ctrl-e", LineEnd, context),
        KeyBinding::new("ctrl-b", Left, context),
        KeyBinding::new("ctrl-f", Right, context),
        KeyBinding::new("ctrl-p", Up, context),
        KeyBinding::new("ctrl-n", Down, context),
        KeyBinding::new("ctrl-h", Backspace, context),
        KeyBinding::new("ctrl-d", DeleteForward, context),
        KeyBinding::new("ctrl-k", DeleteToLineEnd, context),
    ]);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-left", WordLeft, context),
        KeyBinding::new("ctrl-right", WordRight, context),
        KeyBinding::new("shift-ctrl-left", SelectWordLeft, context),
        KeyBinding::new("shift-ctrl-right", SelectWordRight, context),
        KeyBinding::new("ctrl-up", ParagraphUp, context),
        KeyBinding::new("ctrl-down", ParagraphDown, context),
        KeyBinding::new("shift-ctrl-up", SelectParagraphUp, context),
        KeyBinding::new("shift-ctrl-down", SelectParagraphDown, context),
        KeyBinding::new("ctrl-home", Top, context),
        KeyBinding::new("ctrl-end", Bottom, context),
        KeyBinding::new("shift-ctrl-home", SelectTop, context),
        KeyBinding::new("shift-ctrl-end", SelectBottom, context),
        KeyBinding::new("ctrl-backspace", DeleteWordBack, context),
        KeyBinding::new("ctrl-delete", DeleteWordForward, context),
        KeyBinding::new("ctrl-y", Redo, context),
        KeyBinding::new("ctrl-insert", Copy, context),
        KeyBinding::new("shift-insert", Paste, context),
        KeyBinding::new("shift-delete", Cut, context),
    ]);
}

fn next_word(text: &str, offset: usize) -> usize {
    if cfg!(target_os = "macos") {
        movement::next_word_end(text, offset)
    } else {
        movement::next_word_start(text, offset)
    }
}

fn next_paragraph(text: &str, offset: usize) -> usize {
    if cfg!(target_os = "macos") {
        movement::paragraph_end(text, offset)
    } else {
        movement::paragraph_down(text, offset)
    }
}

/// 从光标出发走到哪里。
type Step = fn(&str, usize) -> usize;

impl Editor {
    pub(crate) fn listen_keys(&self, root: Div, cx: &mut Context<Self>) -> Div {
        // 光标移动：不选和选中两个版本只差一个参数。
        macro_rules! moves {
            ($root:expr, $($action:ident, $select:ident => $step:expr;)*) => {
                $root$(
                    .on_action(cx.listener(|this, _: &$action, window, cx| {
                        this.step($step, false, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &$select, window, cx| {
                        this.step($step, true, window, cx);
                    }))
                )*
            };
        }
        macro_rules! formats {
            ($root:expr, $($action:ident => $command:expr;)*) => {
                $root$(.on_action(cx.listener(|this, _: &$action, window, cx| {
                    this.run($command, window, cx);
                })))*
            };
        }
        let root = moves!(root,
            WordLeft, SelectWordLeft => movement::previous_word;
            WordRight, SelectWordRight => next_word;
            ParagraphUp, SelectParagraphUp => movement::paragraph_up;
            ParagraphDown, SelectParagraphDown => next_paragraph;
            Top, SelectTop => |_, _| 0;
            Bottom, SelectBottom => |text, _| text.len();
        );
        let root = formats!(root,
            Undo => Command::Undo;
            Redo => Command::Redo;
            Bold => Command::Bold;
            Italic => Command::Italic;
            Strikethrough => Command::Strikethrough;
            Code => Command::Code;
            Link => Command::Link;
            Heading1 => Command::Heading(1);
            Heading2 => Command::Heading(2);
            Heading3 => Command::Heading(3);
            Quote => Command::Quote;
            BulletList => Command::BulletList;
            NumberedList => Command::NumberedList;
            TaskList => Command::TaskList;
            CodeBlock => Command::CodeBlock;
        );
        root.on_action(cx.listener(|this, _: &Left, window, cx| {
            this.sideways(movement::previous, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &Right, window, cx| {
            this.sideways(movement::next, false, window, cx);
        }))
        .on_action(cx.listener(|this, _: &SelectLeft, window, cx| {
            this.step(movement::previous, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &SelectRight, window, cx| {
            this.step(movement::next, true, window, cx);
        }))
        .on_action(
            cx.listener(|this, _: &Up, window, cx| match &mut this.menu {
                Some(menu) => {
                    menu.step(-1);
                    cx.notify();
                }
                None => this.vertical(-1, false, window, cx),
            }),
        )
        .on_action(
            cx.listener(|this, _: &Down, window, cx| match &mut this.menu {
                Some(menu) => {
                    menu.step(1);
                    cx.notify();
                }
                None => this.vertical(1, false, window, cx),
            }),
        )
        .on_action(cx.listener(|this, _: &SelectUp, window, cx| {
            this.vertical(-1, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &SelectDown, window, cx| {
            this.vertical(1, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &PageUp, window, cx| {
            this.page(-1, false, window, cx);
        }))
        .on_action(cx.listener(|this, _: &PageDown, window, cx| {
            this.page(1, false, window, cx);
        }))
        .on_action(cx.listener(|this, _: &SelectPageUp, window, cx| {
            this.page(-1, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &SelectPageDown, window, cx| {
            this.page(1, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &LineStart, window, cx| {
            this.line_edge(false, false, window, cx);
        }))
        .on_action(cx.listener(|this, _: &LineEnd, window, cx| {
            this.line_edge(true, false, window, cx);
        }))
        .on_action(cx.listener(|this, _: &SelectLineStart, window, cx| {
            this.line_edge(false, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &SelectLineEnd, window, cx| {
            this.line_edge(true, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
            let all = Selection::new(0, this.buffer.text().len());
            this.select(all, false, window, cx);
            // 全选不该让画面跳到末尾。
            this.follow = false;
        }))
        .on_action(cx.listener(Self::backspace))
        .on_action(cx.listener(|this, _: &DeleteForward, window, cx| {
            this.delete(movement::next, window, cx);
        }))
        .on_action(cx.listener(|this, _: &DeleteWordBack, window, cx| {
            this.delete(movement::previous_word, window, cx);
        }))
        .on_action(cx.listener(|this, _: &DeleteWordForward, window, cx| {
            this.delete(movement::next_word_end, window, cx);
        }))
        .on_action(cx.listener(|this, _: &DeleteToLineStart, window, cx| {
            let head = this.buffer.selection.head;
            let start = this.line_edge_offset(false, window).0;
            // 已经在行首时，再按一次接到上一行。
            let to = if start == head {
                movement::previous(this.buffer.text(), head)
            } else {
                start
            };
            this.delete_to(to, window, cx);
        }))
        .on_action(cx.listener(|this, _: &DeleteToLineEnd, window, cx| {
            let end = |text: &str, offset| match movement::line_end(text, offset) {
                end if end == offset => movement::next(text, offset),
                end => end,
            };
            this.delete(end, window, cx);
        }))
        .on_action(cx.listener(Self::enter))
        .on_action(cx.listener(|this, _: &PlainEnter, window, cx| {
            if this.buffer.marked().is_none() {
                this.insert("\n", window, cx);
            }
        }))
        .on_action(cx.listener(Self::tab))
        .on_action(cx.listener(|this, _: &Outdent, window, cx| {
            let result = commands::indent(this.buffer.text(), this.buffer.selection, true);
            this.apply(result, window, cx);
        }))
        .on_action(cx.listener(Self::escape))
        .on_action(cx.listener(|this, _: &ToggleTask, window, cx| {
            this.toggle_task(this.buffer.selection.head, window, cx);
        }))
        .on_action(cx.listener(|this, _: &Copy, _, cx| {
            this.copy(cx);
        }))
        .on_action(cx.listener(|this, _: &Cut, window, cx| {
            if this.copy(cx) {
                this.insert("", window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &Paste, window, cx| {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                this.paste_text(&text, window, cx);
            }
        }))
    }

    fn step(&mut self, step: Step, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        let to = step(self.buffer.text(), self.buffer.selection.head);
        self.move_to(to, false, select, window, cx);
    }

    /// 左右方向键：有选区时先收到选区的一头。
    fn sideways(&mut self, step: Step, left: bool, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.buffer.selection.range();
        if range.is_empty() {
            self.step(step, false, window, cx);
        } else {
            let to = if left { range.start } else { range.end };
            self.move_to(to, false, false, window, cx);
        }
    }

    fn vertical(&mut self, by: i32, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_layout(window);
        let selection = self.buffer.selection;
        // 有选区时从选区的上沿往上、下沿往下，和系统一致。
        let (from, upstream) = match (select || selection.is_empty(), by < 0) {
            (true, _) => (selection.head, self.upstream),
            (false, true) => (selection.range().start, false),
            (false, false) => (selection.range().end, false),
        };
        let mut place = self.layout.place(from, upstream);
        let x = self.goal_x.unwrap_or(place.x);
        let mut target = None;
        for _ in 0..by.unsigned_abs() {
            let Some((offset, upstream)) = self.layout.vertical(place, x, by > 0) else {
                break;
            };
            target = Some((offset, upstream));
            place = self.layout.place(offset, upstream);
        }
        let edge = if by < 0 { 0 } else { self.buffer.text().len() };
        let (offset, upstream) = target.unwrap_or((edge, false));
        self.move_to(offset, upstream, select, window, cx);
        self.goal_x = Some(x);
    }

    fn page(&mut self, by: i32, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_layout(window);
        let head = self.buffer.selection.head;
        let line = self.layout.place(head, self.upstream).height;
        let lines = (self.viewport_height() / line).floor().max(2.) as i32 - 1;
        self.vertical(by * lines, select, window, cx);
    }

    /// 屏幕上这一行的开头或末尾。已经在正文开头时，再按一次到符号前面。
    fn line_edge_offset(&mut self, end: bool, window: &mut Window) -> (usize, bool) {
        self.ensure_layout(window);
        let head = self.buffer.selection.head;
        let place = self.layout.place(head, self.upstream);
        let (start, last) = self.layout.visual_edges(place);
        if end {
            last
        } else if head == start && place.visual == 0 {
            (self.layout.starts[place.row], false)
        } else {
            (start, false)
        }
    }

    fn line_edge(&mut self, end: bool, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (offset, upstream) = self.line_edge_offset(end, window);
        self.move_to(offset, upstream, select, window, cx);
    }

    fn delete(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        let to = step(self.buffer.text(), self.buffer.selection.head);
        self.delete_to(to, window, cx);
    }

    fn delete_to(&mut self, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.buffer.selection;
        let range = if selection.is_empty() {
            Selection::new(selection.head, to).range()
        } else {
            selection.range()
        };
        self.edit(range, "", Edit::Deleting, window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.buffer.selection;
        let stripped = selection
            .is_empty()
            .then(|| commands::strip_marker(self.buffer.text(), selection.head))
            .flatten();
        if stripped.is_some() {
            self.apply(stripped, window, cx);
        } else {
            self.delete(movement::previous, window, cx);
        }
    }

    fn enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.marked().is_some() {
            return;
        }
        if self.menu.is_some() {
            self.choose_menu_item(window, cx);
            return;
        }
        let result = commands::enter(self.buffer.text(), self.buffer.selection);
        self.apply(Some(result), window, cx);
    }

    fn tab(&mut self, _: &Tab, window: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.marked().is_some() {
            return;
        }
        if self.menu.is_some() {
            self.choose_menu_item(window, cx);
            return;
        }
        self.ensure_layout(window);
        let selection = self.buffer.selection;
        let ghost = self.layout.ghost_at(selection.head).map(str::to_owned);
        if let Some(ghost) = ghost.filter(|_| selection.is_empty()) {
            self.insert(&ghost, window, cx);
            return;
        }
        let result = commands::indent(self.buffer.text(), selection, false);
        self.apply(result, window, cx);
    }

    fn escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.marked().is_some() {
            return;
        }
        if self.menu.take().is_some() {
            cx.notify();
        } else {
            cx.emit(EditorEvent::Escaped);
        }
    }

    /// 返回有没有东西可复制。
    fn copy(&self, cx: &mut Context<Self>) -> bool {
        let range = self.buffer.selection.range();
        if range.is_empty() {
            return false;
        }
        let text = self.buffer.text()[range].to_owned();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }
}
