//! 标签栏。只管显示和手势，增删改名都发事件出去，由外面去做。

use std::path::PathBuf;

use gpui::{App, Context, EventEmitter, Window, div, prelude::*, px};
use xhot_ui::{Lang, Theme};

use crate::notes::NoteId;

/// 标签栏的高度，不含刘海那一条。
pub const HEIGHT: f32 = 36.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: NoteId,
    /// 空笔记是空字符串，由标签栏显示成「新笔记」。
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabEvent {
    Activate(NoteId),
    Close(NoteId),
    New,
    /// 挪到第几个，按挪走之后的顺序算。
    Reorder(NoteId, usize),
    Rename(NoteId, String),
    Duplicate(NoteId),
    Delete(NoteId),
}

/// 要把标签拖成文件时，存好最新内容并给出它的路径。空笔记没有文件。
pub type FileOf = Box<dyn Fn(NoteId, &mut App) -> Option<PathBuf>>;

pub struct TabBar {
    tabs: Vec<Tab>,
    active: NoteId,
    theme: Theme,
    #[allow(dead_code, reason = "标签栏完成后使用")]
    lang: Lang,
    #[allow(dead_code, reason = "标签栏完成后使用")]
    file_of: FileOf,
}

impl EventEmitter<TabEvent> for TabBar {}

impl TabBar {
    pub fn new(active: NoteId, theme: Theme, lang: Lang, file_of: FileOf) -> Self {
        Self {
            tabs: Vec::new(),
            active,
            theme,
            lang,
            file_of,
        }
    }

    /// 每次界面重画都会调用，没变时要什么也不做。
    pub fn set_tabs(&mut self, tabs: Vec<Tab>, active: NoteId, cx: &mut Context<Self>) {
        if self.tabs != tabs || self.active != active {
            self.tabs = tabs;
            self.active = active;
            cx.notify();
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    pub fn set_lang(&mut self, lang: Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        cx.notify();
    }

    /// 开着菜单、正在改名或拖动。这时面板不能收回。
    pub fn is_busy(&self) -> bool {
        false
    }
}

impl Render for TabBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .h(px(HEIGHT))
            .px(px(14.))
            .flex()
            .gap(px(12.))
            .children(self.tabs.iter().map(|tab| {
                let id = tab.id;
                div()
                    .id(("tab", id.number()))
                    .when(id == self.active, |it| it.text_color(self.theme.accent))
                    .child(tab.title.clone())
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(TabEvent::Activate(id))))
            }))
    }
}
