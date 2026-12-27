//! 文字、选区、撤销记录和没确认的组字。

use std::ops::Range;
use std::time::{Duration, Instant};

/// 停顿超过这么久，接着打的字算新的一步。
const PAUSE: Duration = Duration::from_secs(2);
const MAX_UNDO: usize = 1000;

/// 选区，字节下标。光标在 `head`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub fn at(offset: usize) -> Self {
        Self {
            anchor: offset,
            head: offset,
        }
    }

    pub fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head }
    }

    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }

    pub fn map(self, f: impl Fn(usize) -> usize) -> Self {
        Self {
            anchor: f(self.anchor),
            head: f(self.head),
        }
    }
}

/// 决定这次改动能不能和上一次并成一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Typing,
    Deleting,
    Other,
}

struct Step {
    at: usize,
    removed: String,
    inserted: String,
    before: Selection,
    after: Selection,
    kind: Edit,
    time: Instant,
}

/// 输入法还没确认的部分。
struct Composition {
    /// 与确认过的文字不一样的范围。
    region: Range<usize>,
    /// 这个范围里原来的文字。
    original: String,
    /// 带下划线的部分，在 `region` 里。
    marked: Range<usize>,
    before: Selection,
}

#[derive(Default)]
pub struct Buffer {
    text: String,
    pub selection: Selection,
    undo: Vec<Step>,
    redo: Vec<Step>,
    composition: Option<Composition>,
    /// 每改一次加一。
    version: u64,
}

impl Buffer {
    pub fn new(text: &str) -> Self {
        Self {
            text: normalize(text),
            ..Self::default()
        }
    }

    /// 包括正在组的字。
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// 不包括正在组的字。
    pub fn settled_text(&self) -> String {
        match &self.composition {
            None => self.text.clone(),
            Some(composition) => {
                let mut text = self.text.clone();
                text.replace_range(composition.region.clone(), &composition.original);
                text
            }
        }
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.composition.as_ref().map(|c| c.marked.clone())
    }

    /// 换成另一份文字，光标留在对应的位置，清空撤销记录。
    pub fn reset(&mut self, text: &str) {
        self.settle(Instant::now());
        let text = normalize(text);
        let (start, removed, inserted) = difference(&self.text, &text);
        self.selection = self.selection.map(|offset| {
            let moved = if offset <= start {
                offset
            } else if offset >= start + removed {
                offset - removed + inserted
            } else {
                offset.min(start + inserted)
            };
            text.floor_char_boundary(moved)
        });
        self.text = text;
        self.undo.clear();
        self.redo.clear();
        self.version += 1;
    }

    /// 把 `range` 换成 `text`，光标落在后面。返回文字有没有变。
    pub fn replace(&mut self, range: Range<usize>, text: &str, kind: Edit, now: Instant) -> bool {
        let text = normalize(text);
        let after = Selection::at(range.start + text.len());
        self.settle(now);
        let removed = self.splice(range.clone(), &text);
        let before = std::mem::replace(&mut self.selection, after);
        self.record(Step {
            at: range.start,
            removed,
            inserted: text,
            before,
            after,
            kind,
            time: now,
        })
    }

    /// 换成命令算好的全文和选区，只记录真正变了的那一段。
    pub fn apply(&mut self, text: &str, selection: Selection, now: Instant) -> bool {
        self.settle(now);
        let (start, removed, inserted) = difference(&self.text, text);
        let new = &text[start..start + inserted];
        let removed = self.splice(start..start + removed, new);
        let before = std::mem::replace(&mut self.selection, selection);
        self.record(Step {
            at: start,
            removed,
            inserted: new.to_owned(),
            before,
            after: selection,
            kind: Edit::Other,
            time: now,
        })
    }

    fn splice(&mut self, range: Range<usize>, text: &str) -> String {
        let removed = self.text[range.clone()].to_owned();
        self.text.replace_range(range, text);
        self.version += 1;
        removed
    }

    fn record(&mut self, step: Step) -> bool {
        if step.removed == step.inserted {
            return false;
        }
        self.redo.clear();
        if let Some(last) = self.undo.last_mut()
            && last.absorb(&step)
        {
            return true;
        }
        if self.undo.len() == MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push(step);
        true
    }

    pub fn undo(&mut self) -> bool {
        self.settle(Instant::now());
        let Some(step) = self.undo.pop() else {
            return false;
        };
        self.splice(step.at..step.at + step.inserted.len(), &step.removed);
        self.selection = step.before;
        self.redo.push(step);
        true
    }

    pub fn redo(&mut self) -> bool {
        self.settle(Instant::now());
        let Some(step) = self.redo.pop() else {
            return false;
        };
        self.splice(step.at..step.at + step.removed.len(), &step.inserted);
        self.selection = step.after;
        self.undo.push(step);
        true
    }

    /// 输入法改了组字内容。`selection` 是相对 `text` 开头的选区。
    pub fn compose(&mut self, range: Range<usize>, text: &str, selection: Range<usize>) {
        let text = normalize(text);
        let before = self.selection;
        let composition = self.composition.get_or_insert_with(|| Composition {
            region: range.start..range.start,
            original: String::new(),
            marked: 0..0,
            before,
        });
        // 输入法可以指定改哪里，超出原来的范围时把那部分的原文也记下。
        let region = &mut composition.region;
        if range.start < region.start {
            composition
                .original
                .insert_str(0, &self.text[range.start..region.start]);
            region.start = range.start;
        }
        if range.end > region.end {
            composition
                .original
                .push_str(&self.text[region.end..range.end]);
            region.end = range.end;
        }
        region.end = region.end - range.len() + text.len();
        composition.marked = range.start..range.start + text.len();
        self.selection = Selection::new(range.start + selection.start, range.start + selection.end);
        self.splice(range, &text);
    }

    /// 确认组字：现在的文字就是结果。返回文字有没有变。
    pub fn settle(&mut self, now: Instant) -> bool {
        let Some(composition) = self.composition.take() else {
            return false;
        };
        self.version += 1;
        self.record(Step {
            at: composition.region.start,
            removed: composition.original,
            inserted: self.text[composition.region].to_owned(),
            before: composition.before,
            after: self.selection,
            kind: Edit::Typing,
            time: now,
        })
    }
}

impl Step {
    /// 接着上一次打字或删除时并进来。
    fn absorb(&mut self, next: &Self) -> bool {
        let follows =
            self.kind == next.kind && self.after == next.before && next.time - self.time < PAUSE;
        if !follows {
            return false;
        }
        match self.kind {
            // 换行和一整段粘贴各算一步；选中后打字也从新的一步开始。
            Edit::Typing
                if next.removed.is_empty()
                    && !next.inserted.contains('\n')
                    && !self.inserted.contains('\n')
                    && next.at == self.at + self.inserted.len() =>
            {
                self.inserted.push_str(&next.inserted);
            }
            Edit::Deleting if next.at + next.removed.len() == self.at => {
                self.removed.insert_str(0, &next.removed);
                self.at = next.at;
            }
            Edit::Deleting if next.at == self.at => self.removed.push_str(&next.removed),
            _ => return false,
        }
        self.after = next.after;
        self.time = next.time;
        true
    }
}

fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// 两份文字从哪里开始不同，旧的去掉几个字节，新的加几个字节。
fn difference(old: &str, new: &str) -> (usize, usize, usize) {
    let shared = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let start = old
        .floor_char_boundary(shared)
        .min(new.floor_char_boundary(shared));
    let tail = old[start..]
        .bytes()
        .rev()
        .zip(new[start..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let end = old.ceil_char_boundary(old.len() - tail);
    let tail = old.len() - end;
    (start, end - start, new.len() - tail - start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_text(buffer: &mut Buffer, text: &str, now: Instant) {
        for ch in text.chars() {
            let range = buffer.selection.range();
            buffer.replace(range, &ch.to_string(), Edit::Typing, now);
        }
    }

    #[test]
    fn typing_is_undone_as_one_step() {
        let now = Instant::now();
        let mut buffer = Buffer::new("");
        type_text(&mut buffer, "今天🎉", now);
        type_text(&mut buffer, "\n", now);
        type_text(&mut buffer, "好", now);
        assert_eq!(buffer.text(), "今天🎉\n好");
        buffer.undo();
        assert_eq!(buffer.text(), "今天🎉\n");
        buffer.undo();
        assert_eq!(buffer.text(), "今天🎉");
        buffer.undo();
        assert_eq!(buffer.text(), "");
        assert!(!buffer.undo());
        while buffer.redo() {}
        assert_eq!(buffer.text(), "今天🎉\n好");
        assert_eq!(buffer.selection, Selection::at(buffer.text().len()));
    }

    #[test]
    fn pauses_and_caret_moves_start_a_new_step() {
        let now = Instant::now();
        let mut buffer = Buffer::new("");
        type_text(&mut buffer, "ab", now);
        type_text(&mut buffer, "c", now + PAUSE);
        buffer.undo();
        assert_eq!(buffer.text(), "ab");
        buffer.selection = Selection::at(0);
        type_text(&mut buffer, "x", now);
        buffer.undo();
        assert_eq!(buffer.text(), "ab");
    }

    #[test]
    fn deleting_is_undone_as_one_step() {
        let now = Instant::now();
        let mut buffer = Buffer::new("一二三四");
        buffer.selection = Selection::at(6);
        buffer.replace(3..6, "", Edit::Deleting, now);
        buffer.replace(0..3, "", Edit::Deleting, now);
        assert_eq!(buffer.text(), "三四");
        buffer.undo();
        assert_eq!(buffer.text(), "一二三四");
        assert_eq!(buffer.selection, Selection::at(6));
    }

    #[test]
    fn a_new_edit_drops_redo() {
        let now = Instant::now();
        let mut buffer = Buffer::new("");
        type_text(&mut buffer, "a", now);
        buffer.undo();
        type_text(&mut buffer, "b", now);
        assert!(!buffer.redo());
        assert_eq!(buffer.text(), "b");
    }

    #[test]
    fn composition_is_invisible_until_settled() {
        let now = Instant::now();
        let mut buffer = Buffer::new("写方案");
        buffer.selection = Selection::new(3, 9);
        buffer.compose(3..9, "ni", 2..2);
        buffer.compose(3..5, "ni hao", 6..6);
        assert_eq!(buffer.text(), "写ni hao");
        assert_eq!(buffer.settled_text(), "写方案");
        assert_eq!(buffer.marked(), Some(3..9));
        buffer.compose(3..9, "你好", 6..6);
        assert!(buffer.settle(now));
        assert_eq!(buffer.settled_text(), "写你好");
        buffer.undo();
        assert_eq!(buffer.text(), "写方案");
        assert_eq!(buffer.selection, Selection::new(3, 9));
    }

    #[test]
    fn cancelled_composition_leaves_no_trace() {
        let mut buffer = Buffer::new("甲乙");
        buffer.selection = Selection::at(3);
        buffer.compose(3..3, "yi", 2..2);
        buffer.compose(3..5, "", 0..0);
        assert!(!buffer.settle(Instant::now()));
        assert_eq!(buffer.text(), "甲乙");
        assert!(!buffer.undo());
    }

    #[test]
    fn composition_can_reach_outside_its_first_range() {
        let mut buffer = Buffer::new("abcdef");
        buffer.compose(3..3, "X", 1..1);
        buffer.compose(2..5, "YZ", 2..2);
        assert_eq!(buffer.text(), "abYZef");
        assert_eq!(buffer.settled_text(), "abcdef");
    }

    #[test]
    fn composed_words_merge_with_typing() {
        let now = Instant::now();
        let mut buffer = Buffer::new("");
        type_text(&mut buffer, "a", now);
        buffer.compose(1..1, "hao", 3..3);
        buffer.compose(1..4, "好", 3..3);
        buffer.settle(now);
        type_text(&mut buffer, "b", now);
        assert_eq!(buffer.text(), "a好b");
        buffer.undo();
        assert_eq!(buffer.text(), "");
    }

    #[test]
    fn reset_keeps_the_caret_next_to_the_same_text() {
        let mut buffer = Buffer::new("甲\r\n乙\n丙");
        assert_eq!(buffer.text(), "甲\n乙\n丙");
        buffer.selection = Selection::at(8);
        buffer.reset("新的一行\n甲\n乙\n丙");
        assert_eq!(
            &buffer.text()[..buffer.selection.head],
            "新的一行\n甲\n乙\n"
        );
        buffer.reset("短");
        assert!(buffer.text().is_char_boundary(buffer.selection.head));
        assert!(!buffer.undo());
    }

    #[test]
    fn difference_never_splits_a_character() {
        // 「一」和「丁」、「山」和「屲」各有相同的字节。
        for (old, new) in [("一", "丁"), ("a山b", "a屲b"), ("aa", "aaa"), ("", "好")] {
            let (start, removed, inserted) = difference(old, new);
            let mut text = old.to_owned();
            text.replace_range(start..start + removed, &new[start..start + inserted]);
            assert_eq!(text, new);
        }
    }
}
