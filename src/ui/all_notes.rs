//! 「全部笔记」页：搜索、选择、打开。不认识笔记库，要找什么发事件出去，由外面把结果放进来。

use std::collections::HashSet;
use std::ops::Range;
use std::time::SystemTime;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, HighlightStyle, KeyBinding,
    ScrollStrategy, StyledText, UniformListScrollHandle, Window, actions, div, prelude::*, px,
    uniform_list,
};

use jiff::{Timestamp, Zoned};
use xhot_ui::text_input::{InputEvent, TextInput};
use xhot_ui::widgets::{hover_fill, icon, pressable_on};
use xhot_ui::{Lang, Theme, icons};

use crate::i18n::texts;
use crate::notes::{NoteId, Summary};

const CONTEXT: &str = "AllNotes";
const ROW: f32 = 54.;
const LONGEST_QUERY: usize = 80;

actions!(all_notes, [Previous, Next]);

pub fn bind_keys(cx: &mut App) {
    // 输入框把上下键当成跳到头尾，这里要用来选笔记；写得更具体的优先。
    let context = Some("AllNotes > TextInput");
    cx.bind_keys([
        KeyBinding::new("up", Previous, context),
        KeyBinding::new("down", Next, context),
    ]);
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("ctrl-p", Previous, context),
        KeyBinding::new("ctrl-n", Next, context),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllNotesEvent {
    /// 要找的字变了，用 [`AllNotes::query`] 取。
    Search,
    Open(NoteId),
    Back,
}

pub struct AllNotes {
    input: Entity<TextInput>,
    rows: Vec<Summary>,
    /// 开着标签的。
    opened: HashSet<NoteId>,
    selected: usize,
    scroll: UniformListScrollHandle,
    theme: Theme,
    lang: Lang,
}

impl EventEmitter<AllNotesEvent> for AllNotes {}

impl Focusable for AllNotes {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl AllNotes {
    pub fn new(theme: Theme, lang: Lang, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("", LONGEST_QUERY, cx));
        cx.subscribe(&input, |this, _, event, cx| match event {
            InputEvent::Change => cx.emit(AllNotesEvent::Search),
            InputEvent::Commit { .. } => {}
            InputEvent::Submit => {
                if let Some(row) = this.rows.get(this.selected) {
                    cx.emit(AllNotesEvent::Open(row.id));
                }
            }
            InputEvent::Cancel => cx.emit(AllNotesEvent::Back),
        })
        .detach();
        let mut this = Self {
            input,
            rows: Vec::new(),
            opened: HashSet::new(),
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            theme,
            lang,
        };
        this.dress_input(cx);
        this
    }

    pub fn query(&self, cx: &App) -> String {
        self.input.read(cx).text().to_owned()
    }

    pub fn is_composing(&self, cx: &App) -> bool {
        self.input.read(cx).is_composing()
    }

    /// 每次打开这一页从头找起。
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.set_text("", cx));
    }

    /// 换了搜索词就回到第一条。
    pub fn set_rows(
        &mut self,
        rows: Vec<Summary>,
        opened: HashSet<NoteId>,
        restart: bool,
        cx: &mut Context<Self>,
    ) {
        let chosen = self.rows.get(self.selected).map(|row| row.id);
        let kept = rows.iter().position(|row| Some(row.id) == chosen);
        self.selected = if restart {
            0
        } else {
            kept.unwrap_or(self.selected.min(rows.len().saturating_sub(1)))
        };
        (self.rows, self.opened) = (rows, opened);
        if restart {
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.dress_input(cx);
        cx.notify();
    }

    pub fn set_lang(&mut self, lang: Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        self.dress_input(cx);
        cx.notify();
    }

    fn dress_input(&mut self, cx: &mut Context<Self>) {
        let (theme, search) = (self.theme, texts(self.lang).search);
        self.input.update(cx, |input, _| {
            input.set_colors(theme.accent, theme.done);
            input.set_placeholder(search);
        });
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.rows.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(by).min(last);
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn render_row(
        &self,
        at: usize,
        query: &str,
        now: &Zoned,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = &self.theme;
        let row = &self.rows[at];
        let id = row.id;
        let chosen = at == self.selected;
        let texts = texts(self.lang);
        let fill = if chosen {
            theme.accent.opacity(0.13)
        } else {
            gpui::transparent_black()
        };
        let hover = if chosen { fill } else { hover_fill(theme) };
        let lit = |text: String| {
            let style = HighlightStyle {
                color: Some(theme.accent),
                ..Default::default()
            };
            let hits = hits(&text, query).into_iter().map(|hit| (hit, style));
            let hits: Vec<_> = hits.collect();
            StyledText::new(text).with_highlights(hits)
        };
        let title = if row.title.is_empty() {
            texts.untitled.to_owned()
        } else {
            row.title.clone()
        };
        let line = || div().flex().items_center().gap(px(8.));
        let note = pressable_on(("note", id.number()), 8., hover, theme.text)
            .h(px(ROW))
            .px(px(12.))
            .flex()
            .flex_col()
            .justify_center()
            .bg(fill)
            .child(
                line()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(14.))
                            .line_height(px(21.))
                            .child(lit(title)),
                    )
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(theme.text)
                    .when(self.opened.contains(&id), |line| {
                        line.child(
                            div()
                                .flex_none()
                                .text_color(theme.accent)
                                .child(texts.opened),
                        )
                    })
                    .child(div().flex_none().text_color(theme.secondary).child(when(
                        row.modified,
                        now,
                        self.lang,
                    ))),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(theme.secondary)
                    .child(lit(row.excerpt.clone())),
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(AllNotesEvent::Open(id))));
        div().w_full().px(px(10.)).child(note)
    }
}

impl Render for AllNotes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let texts = texts(self.lang);
        let query = self.query(cx).trim().to_owned();
        let search = div()
            .flex_none()
            .mx(px(14.))
            .mt(px(12.))
            .mb(px(8.))
            .h(px(34.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(9.))
            .bg(hover_fill(theme))
            .text_size(px(14.))
            .child(icon(icons::SEARCH, 15., theme.secondary))
            .child(div().flex_1().min_w_0().child(self.input.clone()));
        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Previous, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &Next, _, cx| this.step(1, cx)))
            .child(search);
        if self.rows.is_empty() {
            let empty = if query.is_empty() {
                texts.no_notes
            } else {
                texts.nothing_found
            };
            return page.child(
                div()
                    .flex_1()
                    .pb(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .text_color(theme.secondary)
                    .child(empty),
            );
        }
        page.child(
            uniform_list(
                "notes",
                self.rows.len(),
                cx.processor(move |this, range: Range<usize>, _, cx| {
                    let now = Zoned::now();
                    range
                        .map(|at| this.render_row(at, &query, &now, cx))
                        .collect()
                }),
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .pb(px(10.)),
        )
    }
}

/// `text` 里每一处命中的范围，不分大小写。
fn hits(text: &str, query: &str) -> Vec<Range<usize>> {
    let wanted: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    // 变小写后一个字可能变成几个，记下每个来自原文哪里。
    let lowered: Vec<(char, Range<usize>)> = text
        .char_indices()
        .flat_map(|(at, c)| {
            c.to_lowercase()
                .map(move |low| (low, at..at + c.len_utf8()))
        })
        .collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at + wanted.len() <= lowered.len() {
        let here = &lowered[at..at + wanted.len()];
        if here.iter().map(|(c, _)| c).eq(&wanted) {
            found.push(here[0].1.start..here[here.len() - 1].1.end);
            at += wanted.len();
        } else {
            at += 1;
        }
    }
    found
}

/// 今天的显示时间，其他的显示日期，不是今年的带上年份。
fn when(modified: SystemTime, now: &Zoned, lang: Lang) -> String {
    let Ok(at) = Timestamp::try_from(modified) else {
        return String::new();
    };
    let at = at.to_zoned(now.time_zone().clone());
    let format = if at.date() == now.date() {
        "%H:%M"
    } else if at.year() != now.year() {
        "%Y/%-m/%-d"
    } else if lang == Lang::Zh {
        "%-m月%-d日"
    } else {
        "%b %-d"
    };
    at.strftime(format).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_ignore_case_and_keep_offsets() {
        assert_eq!(hits("看 GPUI 和 gpui", "gpui"), [4..8, 13..17]);
        assert_eq!(hits("番茄炒番茄", "番茄"), [0..6, 9..15]);
        assert_eq!(hits("İx x", "x"), [2..3, 4..5], "变小写会变长的字");
        assert!(hits("番茄", "").is_empty());
        assert!(hits("番", "番茄").is_empty());
    }

    #[test]
    fn recent_notes_show_the_time_and_older_ones_the_date() {
        let now: Zoned = "2026-12-27T20:00:00[UTC]".parse().unwrap();
        let show = |at: &str, lang| {
            let at: Timestamp = at.parse().unwrap();
            when(at.into(), &now, lang)
        };
        assert_eq!(show("2026-12-27T09:05:00Z", Lang::Zh), "09:05");
        assert_eq!(show("2026-12-03T09:05:00Z", Lang::Zh), "12月3日");
        assert_eq!(show("2026-12-03T09:05:00Z", Lang::En), "Dec 3");
        assert_eq!(show("2025-12-03T09:05:00Z", Lang::En), "2025/12/3");
    }
}
