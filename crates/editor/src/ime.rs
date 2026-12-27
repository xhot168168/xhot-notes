//! 系统输入法和编辑器之间的约定。打字也从这里进来。

use std::ops::Range;
use std::time::Instant;

use gpui::{
    Bounds, ClipboardItem, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window,
    point, px, size,
};

use crate::Editor;
use crate::buffer::Edit;
use crate::movement::{range_from_utf16, range_to_utf16};

impl Editor {
    /// 输入法要改哪里：它指定的范围，否则是正在组的字，否则是选区。
    fn target(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .map(|range| range_from_utf16(self.buffer.text(), range))
            .or_else(|| self.buffer.marked())
            .unwrap_or_else(|| self.buffer.selection.range())
    }
}

impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let text = self.buffer.text();
        let range = range_from_utf16(text, range);
        *adjusted = Some(range_to_utf16(text, range.clone()));
        Some(text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let selection = self.buffer.selection;
        Some(UTF16Selection {
            range: range_to_utf16(self.buffer.text(), selection.range()),
            reversed: selection.head < selection.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer
            .marked()
            .map(|range| range_to_utf16(self.buffer.text(), range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.marked().is_some() {
            let changed = self.buffer.settle(Instant::now());
            self.after_edit(changed, window, cx);
        }
    }

    fn paste(&mut self, item: ClipboardItem, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = item.text() {
            self.paste_text(&text, window, cx);
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.target(range);
        if self.buffer.marked().is_some() {
            self.buffer.compose(range, text, text.len()..text.len());
            let changed = self.buffer.settle(Instant::now());
            self.after_edit(changed, window, cx);
        } else {
            let kind = if text.is_empty() {
                Edit::Deleting
            } else {
                Edit::Typing
            };
            self.edit(range, text, kind, window, cx);
        }
        self.maybe_open_menu(text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.target(range);
        let selected = selected.map_or(text.len()..text.len(), |selected| {
            range_from_utf16(text, selected)
        });
        self.buffer.compose(range, text, selected);
        // 删光了拼音就是取消组字。原来选中的字已经被替换掉，那也算一次改动。
        let changed = text.is_empty() && self.buffer.settle(Instant::now());
        self.after_edit(changed, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.ensure_layout(window);
        let range = range_from_utf16(self.buffer.text(), range);
        let start = self.layout.place(range.start, false);
        let end = self.layout.place(range.end, true);
        // 组字折行时，候选窗跟着开头那一行。
        let same_line = (start.row, start.visual) == (end.row, end.visual);
        let width = if same_line { end.x - start.x } else { 0. };
        let origin = bounds.origin + self.content_offset();
        Some(Bounds::new(
            origin + point(px(start.x), px(start.y)),
            size(px(width.max(0.)), px(start.height)),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        self.ensure_layout(window);
        let offset = self.offset_at(position)?.0;
        Some(range_to_utf16(self.buffer.text(), 0..offset).end)
    }
}
