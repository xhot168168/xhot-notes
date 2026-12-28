//! 边写边排版的 Markdown 编辑器。只认识文字和主题，不知道刘海、标签和文件。

mod buffer;
mod calc;
mod commands;
mod ime;
mod keys;
mod layout;
mod markdown;
mod menu;
mod movement;
mod scroll;
#[cfg(test)]
mod tests;
mod view;

use std::ops::Range;
use std::time::{Duration, Instant};

use gpui::{
    Bounds, Context, EventEmitter, FocusHandle, Focusable, Pixels, Point, Subscription, Task,
    Window, div, point, prelude::*, px,
};
use xhot_ui::{Lang, Theme};

use buffer::{Buffer, Edit, Selection};
use commands::Outcome;
use layout::{Input, Layout};
use menu::Menu;
use scroll::Scroll;

pub use keys::bind_keys;

/// 正文四周的留白。
const PADDING_X: f32 = 24.;
const PADDING_TOP: f32 = 16.;
const PADDING_BOTTOM: f32 = 20.;
/// 勾选待办时删除线划过去要多久。
const STRIKE: Duration = Duration::from_millis(260);
/// 光标亮灭各多久。闪着时显卡驱动一直占着约 190 MB 内存，所以不用键盘时要停。
const BLINK: Duration = Duration::from_millis(530);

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

/// 正在拖着选字。
struct Drag {
    /// 按下时选中的字、词或行，拖动时总包含它。
    anchor: Range<usize>,
    unit: Unit,
    position: Point<Pixels>,
}

#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Character,
    Word,
    Line,
}

pub struct Editor {
    focus: FocusHandle,
    theme: Theme,
    lang: Lang,
    buffer: Buffer,
    layout: Layout,
    /// 上一次画在哪里。
    bounds: Option<Bounds<Pixels>>,
    scroll: Scroll,
    scrolled: Instant,
    /// 下次绘制时滚到看得见光标。
    follow: bool,
    /// 光标停在折行处时，算上一行的末尾。
    upstream: bool,
    /// 连续按上下键时想保持的横坐标。
    goal_x: Option<f32>,
    /// 符号在这里露出来。拖选时不跟着光标变，免得字在鼠标底下移动。
    reveal_at: usize,
    drag: Option<Drag>,
    /// 按下的复选框，松开还在上面才切换。
    pressed_task: Option<usize>,
    /// 刚勾上的待办：那一行的开头和时刻。
    struck: Option<(usize, Instant)>,
    menu: Option<Menu>,
    /// 光标正闪到灭的那一下。
    dark: bool,
    _blinking: Option<Task<()>>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<EditorEvent> for Editor {}

impl Focusable for Editor {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Editor {
    pub fn new(text: &str, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let subscriptions = [
            cx.on_focus(&focus, window, |this, window, cx| {
                this.blink(window, cx);
                cx.notify();
            }),
            cx.on_blur(&focus, window, |this, window, cx| {
                this.menu = None;
                this.drag = None;
                this.finish_composition(window, cx);
                this.blink(window, cx);
                cx.notify();
            }),
            cx.observe_window_activation(window, |this, window, cx| {
                // 点了别的程序：开着菜单会让面板以为还在忙，收不回去。
                if !window.is_window_active() {
                    this.menu = None;
                }
                this.blink(window, cx);
                cx.notify();
            }),
        ];
        Self {
            focus,
            theme,
            lang: Lang::system(),
            buffer: Buffer::new(text),
            layout: Layout::default(),
            bounds: None,
            scroll: Scroll::default(),
            scrolled: Instant::now(),
            follow: false,
            upstream: false,
            goal_x: None,
            reveal_at: 0,
            drag: None,
            pressed_task: None,
            struck: None,
            menu: None,
            dark: false,
            _blinking: None,
            _subscriptions: subscriptions,
        }
    }

    /// 完整的 Markdown 原文，换行统一为 `\n`，不含还没确认的组字。
    pub fn text(&self) -> String {
        self.buffer.settled_text()
    }

    /// 换成另一篇，或磁盘上的新内容。不发 `Changed`，清空撤销记录，光标尽量留在原处。
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.buffer.reset(text);
        self.menu = None;
        self.drag = None;
        self.struck = None;
        self.goal_x = None;
        self.upstream = false;
        self.reveal_at = self.buffer.selection.head;
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// `/` 菜单用什么语言。默认跟随系统。
    pub fn set_lang(&mut self, lang: Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        cx.notify();
    }

    /// 正在组字或开着菜单。这时面板不能收回。
    pub fn is_busy(&self) -> bool {
        self.buffer.marked().is_some() || self.menu.is_some()
    }

    pub fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_composition(window, cx);
        // 从格式栏点过来时，接着打字应该还在笔记里。
        window.focus(&self.focus, cx);
        match command {
            Command::Undo => {
                let changed = self.buffer.undo();
                self.after_edit(changed, window, cx);
            }
            Command::Redo => {
                let changed = self.buffer.redo();
                self.after_edit(changed, window, cx);
            }
            _ => {
                let result = commands::run(command, self.buffer.text(), self.buffer.selection);
                self.apply(result, window, cx);
            }
        }
    }

    fn finish_composition(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.marked().is_some() {
            let changed = self.buffer.settle(Instant::now());
            self.after_edit(changed, window, cx);
        }
    }

    fn edit(
        &mut self,
        range: Range<usize>,
        text: &str,
        kind: Edit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changed = self.buffer.replace(range, text, kind, Instant::now());
        self.after_edit(changed, window, cx);
    }

    /// 用 `text` 换掉选区，单独算一步。
    fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.buffer.selection.range();
        self.edit(range, text, Edit::Other, window, cx);
    }

    fn paste_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_composition(window, cx);
        self.insert(text, window, cx);
    }

    fn apply(&mut self, result: Outcome, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((text, selection)) = result {
            let changed = self.buffer.apply(&text, selection, Instant::now());
            self.after_edit(changed, window, cx);
        }
    }

    /// 文字、选区或组字变了以后。`changed` 表示确认过的文字变了。
    fn after_edit(&mut self, changed: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.upstream = false;
        self.goal_x = None;
        self.follow = true;
        self.reveal_at = self.buffer.selection.head;
        self.struck = None;
        self.blink(window, cx);
        self.update_menu();
        cx.notify();
        window.notify_text_input_changed(&self.focus);
        if changed {
            cx.emit(EditorEvent::Changed);
        }
    }

    fn move_to(
        &mut self,
        offset: usize,
        upstream: bool,
        select: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let anchor = if select {
            self.buffer.selection.anchor
        } else {
            offset
        };
        self.select(Selection::new(anchor, offset), upstream, window, cx);
    }

    fn select(
        &mut self,
        selection: Selection,
        upstream: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 确认组字会改版本但不改文字，算好的位置仍然有效。
        self.finish_composition(window, cx);
        self.buffer.selection = selection;
        self.upstream = upstream;
        self.goal_x = None;
        self.follow = true;
        if self.drag.is_none() {
            self.reveal_at = selection.head;
        }
        self.blink(window, cx);
        self.update_menu();
        cx.notify();
        window.notify_text_selection_changed(&self.focus);
    }

    /// 光标刚动过：先亮着，再从头闪。没在用键盘时不闪。
    fn blink(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.dark = false;
        let typing = self.focus.is_focused(window) && window.is_window_active();
        self._blinking = typing.then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(BLINK).await;
                    let blinked = this.update(cx, |this, cx| {
                        this.dark = !this.dark;
                        cx.notify();
                    });
                    if blinked.is_err() {
                        break;
                    }
                }
            })
        });
    }

    fn update_menu(&mut self) {
        let composing = self.buffer.marked().is_some();
        if let Some(menu) = &mut self.menu
            && !menu.update(self.buffer.text(), self.buffer.selection, composing)
        {
            self.menu = None;
        }
    }

    fn maybe_open_menu(&mut self, typed: &str, cx: &mut Context<Self>) {
        if self.menu.is_none() {
            self.menu = Menu::open(self.buffer.text(), self.buffer.selection.head, typed);
            cx.notify();
        }
    }

    fn choose_menu_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu.take() {
            let result = menu.choose(self.buffer.text(), self.buffer.selection.head);
            self.apply(Some(result), window, cx);
        }
    }

    fn toggle_task(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let result = commands::toggle_task(self.buffer.text(), offset, self.buffer.selection);
        if result.is_some() {
            let reveal_at = self.reveal_at;
            self.apply(result, window, cx);
            self.reveal_at = reveal_at;
            // 勾的可能不是光标那一行，不要滚过去。
            self.follow = false;
            let start = movement::line_start(self.buffer.text(), offset);
            self.struck = Some((start, Instant::now()));
        }
    }

    fn viewport_height(&self) -> f32 {
        self.bounds.map_or(0., |bounds| bounds.size.height.into())
    }

    /// 最多能往下滚多远。
    fn scroll_limit(&self) -> f32 {
        (PADDING_TOP + self.layout.height + PADDING_BOTTOM - self.viewport_height()).max(0.)
    }

    /// 正文左上角相对编辑器左上角的位置。
    fn content_offset(&self) -> Point<Pixels> {
        point(px(PADDING_X), px(PADDING_TOP - self.scroll.position()))
    }

    /// 让排版跟上文字。改完字还没重画时，也能算出正确的坐标。
    fn ensure_layout(&mut self, window: &Window) {
        let width = self.bounds.map_or(480., |bounds| bounds.size.width.into());
        let input = Input {
            text: self.buffer.text(),
            version: self.buffer.version(),
            width: (width - PADDING_X * 2.).max(1.),
            caret: self.focus.is_focused(window).then_some(self.reveal_at),
            composing: self.buffer.marked().is_some(),
        };
        self.layout.update(&input, window.text_system());
    }

    fn follow_caret(&mut self) {
        let place = self.layout.place(self.buffer.selection.head, self.upstream);
        let top = PADDING_TOP + place.y;
        let height = self.viewport_height();
        // 上下各留一点，光标不贴着边。
        let margin = 8_f32.min((height - place.height).max(0.) / 2.);
        let offset = self
            .scroll
            .offset()
            .min(top - margin)
            .max(top + place.height + margin - height);
        // 回到第一行时，把上面的留白也露出来。
        let offset = if place.y == 0. { 0. } else { offset };
        if offset != self.scroll.offset() {
            self.scroll.jump(offset);
        }
    }

    /// 窗口里的一点对应哪个字。
    fn offset_at(&self, position: Point<Pixels>) -> Option<(usize, bool)> {
        let at = position - self.bounds?.origin - self.content_offset();
        Some(self.layout.hit(at.x.into(), at.y.into()))
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .size_full()
            .key_context(keys::CONTEXT)
            .track_focus(&self.focus);
        self.listen_keys(root, cx).child(view::Page {
            editor: cx.entity(),
        })
    }
}
