//! 格式命令和回车、缩进。都是「旧文字加选区，换新文字加选区」，不碰窗口。

use std::ops::Range;

use crate::Command;
use crate::buffer::Selection;
use crate::markdown::{Block, Kind, Line, inlines, parse};
use crate::movement::line_range;

/// 新的全文和选区；`None` 表示什么都不用做。
pub type Outcome = Option<(String, Selection)>;

/// 换掉一小段。
struct Patch {
    range: Range<usize>,
    text: String,
    /// 光标正好在这里时留在前面，用于右侧的符号。
    trailing: bool,
}

impl Patch {
    fn new(range: Range<usize>, text: impl Into<String>) -> Self {
        Self {
            range,
            text: text.into(),
            trailing: false,
        }
    }

    fn trailing(range: Range<usize>, text: impl Into<String>) -> Self {
        Self {
            trailing: true,
            ..Self::new(range, text)
        }
    }
}

fn patch(text: &str, selection: Selection, mut patches: Vec<Patch>) -> Outcome {
    if patches.is_empty() {
        return None;
    }
    patches.sort_by_key(|patch| (patch.range.start, patch.range.end));
    let mut out = String::with_capacity(text.len() + 16);
    let mut from = 0;
    for patch in &patches {
        out.push_str(&text[from..patch.range.start]);
        out.push_str(&patch.text);
        from = patch.range.end;
    }
    out.push_str(&text[from..]);
    let selection = selection.map(|offset| {
        let mut moved = offset;
        for Patch {
            range,
            text,
            trailing,
        } in &patches
        {
            if offset > range.end || (offset == range.end && !(*trailing && range.is_empty())) {
                moved = moved + text.len() - range.len();
            } else if offset > range.start {
                moved = moved - (offset - range.start) + text.len().min(offset - range.start);
            }
        }
        moved
    });
    Some((out, selection))
}

/// 各行的位置和结构。
struct Lines {
    ranges: Vec<Range<usize>>,
    parsed: Vec<Line>,
}

impl Lines {
    fn new(text: &str) -> Self {
        let mut from = 0;
        let ranges = text
            .split('\n')
            .map(|line| {
                let range = from..from + line.len();
                from = range.end + 1;
                range
            })
            .collect();
        Self {
            ranges,
            parsed: parse(text),
        }
    }

    fn at(&self, offset: usize) -> usize {
        self.ranges.partition_point(|range| range.end < offset)
    }

    /// 选区碰到的行。末尾停在行首时不算那一行。
    fn selected(&self, selection: Selection) -> Range<usize> {
        let range = selection.range();
        let first = self.at(range.start);
        let last = self.at(range.end);
        let excluded = last > first && self.ranges[last].start == range.end;
        first..last + usize::from(!excluded)
    }

    /// 某一行里的一段，换成全文下标。
    fn span(&self, index: usize, range: Range<usize>) -> Range<usize> {
        let start = self.ranges[index].start;
        start + range.start..start + range.end
    }
}

pub fn run(command: Command, text: &str, selection: Selection) -> Outcome {
    let lines = Lines::new(text);
    let verbatim = lines.parsed[lines.at(selection.head)].block.is_verbatim();
    match command {
        Command::CodeBlock => code_block(text, selection, &lines),
        _ if verbatim => None,
        Command::Bold => inline(text, selection, &lines, &Kind::Bold, "**"),
        Command::Italic => inline(text, selection, &lines, &Kind::Italic, "*"),
        Command::Strikethrough => inline(text, selection, &lines, &Kind::Strike, "~~"),
        Command::Code => inline(text, selection, &lines, &Kind::Code, "`"),
        Command::Link => link(text, selection, &lines),
        Command::Heading(_)
        | Command::BulletList
        | Command::NumberedList
        | Command::TaskList
        | Command::Quote => block(command, text, selection, &lines),
        Command::Divider => divider(text, selection),
        Command::Undo | Command::Redo => None,
    }
}

fn block(command: Command, text: &str, selection: Selection, lines: &Lines) -> Outcome {
    let selected = lines.selected(selection);
    let only = selected.len() == 1;
    let targets: Vec<usize> = selected
        .filter(|i| !lines.parsed[*i].block.is_verbatim())
        .filter(|i| only || !text[lines.ranges[*i].clone()].trim().is_empty())
        .collect();
    let already = |line: &Line| match command {
        Command::Heading(level) => line.block == Block::Heading(level.clamp(1, 3)),
        Command::Quote => line.is_quote(),
        Command::BulletList => line.block == Block::Bullet,
        Command::NumberedList => matches!(line.block, Block::Numbered(_)),
        _ => matches!(line.block, Block::Task(_)),
    };
    let remove = targets.iter().all(|i| already(&lines.parsed[*i]));
    let mut number = 0;
    let patches = targets
        .iter()
        .map(|&i| {
            let line = &lines.parsed[i];
            let source = &text[lines.ranges[i].clone()];
            if command == Command::Quote {
                let (range, mark) = if remove {
                    (0..line.quote, "")
                } else {
                    (0..0, "> ")
                };
                return Patch::new(lines.span(i, range), mark);
            }
            let body = &source[line.content..];
            let spaces = body.len() - body.trim_start().len();
            // 标题不缩进；普通文字前的空格变成列表的缩进。
            let start = match command {
                Command::Heading(_) => line.quote,
                _ if line.block == Block::Text => line.quote + spaces,
                _ => line.marker,
            };
            let mark = match command {
                _ if remove => String::new(),
                Command::Heading(level) => "#".repeat(level.clamp(1, 3).into()) + " ",
                Command::BulletList => "- ".to_owned(),
                Command::NumberedList => {
                    number += 1;
                    format!("{number}. ")
                }
                _ => "- [ ] ".to_owned(),
            };
            let end = if line.block == Block::Divider {
                source.len()
            } else {
                line.content + spaces
            };
            Patch::new(lines.span(i, start..end), mark)
        })
        .collect();
    let numbered = command == Command::NumberedList
        || (targets.iter()).any(|i| matches!(lines.parsed[*i].block, Block::Numbered(_)));
    let (text, selection) = patch(text, selection, patches)?;
    // 没动过编号时不碰旁边的列表，它可能特意从 5 开始。
    Some(if numbered {
        renumber(text, selection)
    } else {
        (text, selection)
    })
}

fn divider(text: &str, selection: Selection) -> Outcome {
    let line = line_range(text, selection.head);
    let blank = text[line.clone()].trim().is_empty();
    let last = line.end == text.len();
    let mark = match (blank, last) {
        (true, true) => "---\n",
        (true, false) => "---",
        (false, true) => "\n---\n",
        (false, false) => "\n---",
    };
    let range = if blank { line } else { line.end..line.end };
    let caret = range.start + mark.len() + usize::from(!last);
    let mut out = text.to_owned();
    out.replace_range(range, mark);
    Some((out, Selection::at(caret)))
}

fn code_block(text: &str, selection: Selection, lines: &Lines) -> Outcome {
    let selected = lines.selected(selection);
    if lines.parsed[selected.start].block.is_verbatim() {
        // 已经在代码块里：去掉头尾两行。
        let is = |i: &usize, wanted| lines.parsed[*i].block == Block::Fence { opening: wanted };
        let open = (0..=selected.start).rev().find(|i| is(i, true))?;
        let close = (open + 1..lines.parsed.len()).find(|i| is(i, false));
        let mut patches = vec![Patch::new(
            lines.ranges[open].start..(lines.ranges[open].end + 1).min(text.len()),
            "",
        )];
        if let Some(close) = close {
            let range = &lines.ranges[close];
            // 空代码块的头尾两行紧挨着，不能重复删中间的换行。
            let start = if close == open + 1 {
                range.start
            } else {
                range.start - 1
            };
            patches.push(Patch::new(start..range.end, ""));
        }
        return patch(text, selection, patches);
    }
    let start = lines.ranges[selected.start].start;
    let end = lines.ranges[selected.end - 1].end;
    patch(
        text,
        selection,
        vec![
            Patch::new(start..start, "```\n"),
            Patch::trailing(end..end, "\n```"),
        ],
    )
}

/// 选区落在第 `i` 行正文里的部分，去掉两头的空格。
fn piece(text: &str, selection: Selection, lines: &Lines, i: usize) -> Range<usize> {
    let content = lines.span(i, lines.parsed[i].content..lines.ranges[i].len());
    let range = selection.range();
    let start = range.start.clamp(content.start, content.end);
    let end = range.end.clamp(start, content.end);
    let inside = &text[start..end];
    let start = end - inside.trim_start().len();
    start..start + text[start..end].trim_end().len()
}

fn inline(text: &str, selection: Selection, lines: &Lines, kind: &Kind, mark: &str) -> Outcome {
    let same_kind = |i: usize| {
        let content = lines.span(i, lines.parsed[i].content..lines.ranges[i].len());
        inlines(text, content)
            .into_iter()
            .filter(|inline| inline.kind == *kind)
            .collect::<Vec<_>>()
    };
    if selection.is_empty() {
        let head = selection.head;
        let around = same_kind(lines.at(head))
            .into_iter()
            .rfind(|inline| inline.touches(head));
        if let Some(inline) = around {
            return patch(
                text,
                selection,
                vec![Patch::new(inline.open, ""), Patch::new(inline.close, "")],
            );
        }
        // 刚插入一对空符号又按了一次。`**|**` 是空的粗体，不是斜体。
        let before = text[..head].len() - text[..head].trim_end_matches(&mark[..1]).len();
        let empty = text[..head].ends_with(mark)
            && text[head..].starts_with(mark)
            && (mark != "*" || before % 2 == 1);
        let mut out = text.to_owned();
        return if empty {
            out.replace_range(head - mark.len()..head + mark.len(), "");
            Some((out, Selection::at(head - mark.len())))
        } else {
            let head = head.max(
                lines
                    .span(lines.at(head), lines.parsed[lines.at(head)].content..0)
                    .start,
            );
            out.insert_str(head, &mark.repeat(2));
            Some((out, Selection::at(head + mark.len())))
        };
    }

    let pieces: Vec<(Range<usize>, Vec<_>)> = lines
        .selected(selection)
        .filter(|i| {
            !lines.parsed[*i].block.is_verbatim() && lines.parsed[*i].block != Block::Divider
        })
        .map(|i| (piece(text, selection, lines, i), same_kind(i)))
        .filter(|(piece, _)| !piece.is_empty())
        .collect();
    let covering = |piece: &Range<usize>, inline: &crate::markdown::Inline| {
        inline.open.start <= piece.start && piece.end <= inline.close.end
    };
    let remove = pieces
        .iter()
        .all(|(piece, spans)| spans.iter().any(|inline| covering(piece, inline)));
    let mut patches = Vec::new();
    for (piece, spans) in pieces {
        let mut wrap = piece.clone();
        for inline in spans {
            let whole = inline.whole();
            if whole.start < piece.end && piece.start < whole.end {
                // 只选中了一部分粗体时，把整段都变粗。
                wrap = wrap.start.min(whole.start)..wrap.end.max(whole.end);
                patches.push(Patch::new(inline.open, ""));
                patches.push(Patch::trailing(inline.close, ""));
            }
        }
        if !remove {
            patches.push(Patch::new(wrap.start..wrap.start, mark));
            patches.push(Patch::trailing(wrap.end..wrap.end, mark));
        }
    }
    patch(text, selection, patches)
}

fn link(text: &str, selection: Selection, lines: &Lines) -> Outcome {
    let i = lines.at(selection.range().start);
    let content = lines.span(i, lines.parsed[i].content..lines.ranges[i].len());
    let piece = piece(text, selection, lines, i);
    let existing = inlines(text, content).into_iter().find(|inline| {
        matches!(inline.kind, Kind::Link(_))
            && inline.touches(piece.start)
            && inline.touches(piece.end)
    });
    if let Some(link) = existing {
        return patch(
            text,
            selection,
            vec![Patch::new(link.open, ""), Patch::new(link.close, "")],
        );
    }
    let label = &text[piece.clone()];
    let is_url = label.starts_with("https://") || label.starts_with("http://");
    let (inserted, caret) = if is_url {
        (format!("[]({label})"), 1)
    } else if label.is_empty() {
        ("[]()".to_owned(), 1)
    } else {
        (format!("[{label}]()"), label.len() + 3)
    };
    let mut out = text.to_owned();
    out.replace_range(piece.clone(), &inserted);
    Some((out, Selection::at(piece.start + caret)))
}

/// 回车：续上列表和引用，空的一项则退出。
pub fn enter(text: &str, selection: Selection) -> (String, Selection) {
    let mut out = text.to_owned();
    let range = selection.range();
    out.replace_range(range.clone(), "");
    let head = range.start;
    let lines = Lines::new(&out);
    let i = lines.at(head);
    let (line, start) = (lines.parsed[i], lines.ranges[i].start);
    let source = out[lines.ranges[i].clone()].to_owned();

    let insert = |mut out: String, new: &str, caret: usize| {
        out.insert_str(head, new);
        (out, Selection::at(head + caret))
    };
    if line.block == Block::Code {
        let spaces = source.len() - source.trim_start_matches([' ', '\t']).len();
        let new = format!("\n{}", &source[..spaces.min(head - start)]);
        return insert(out, &new, new.len());
    }
    if line.block == (Block::Fence { opening: true }) && head == lines.ranges[i].end {
        // 补上结尾，免得后面的笔记全变成代码。
        let closing = Block::Fence { opening: false };
        if !lines.parsed[i + 1..]
            .iter()
            .any(|line| line.block == closing)
        {
            return insert(out, "\n\n```", 1);
        }
    }
    let continues = line.block.is_list() || line.is_quote();
    if !continues || head < start + line.content {
        return insert(out, "\n", 1);
    }
    if source[line.content..].trim().is_empty() && range.is_empty() {
        let removed = if !line.block.is_list() {
            0..source.len()
        } else if line.marker > line.quote {
            let indent = &source[line.quote..line.marker];
            line.quote..line.quote + outdent_width(indent, line.block)
        } else {
            line.marker..source.len()
        };
        return remove_marker(&out, start + removed.start..start + removed.end, head, line);
    }
    let mark = &source[line.marker..line.content];
    let mark = match line.block {
        Block::Numbered(number) => {
            format!("{}{}", number.saturating_add(1), &mark[mark.len() - 2..])
        }
        Block::Task(_) => format!("{} [ ] ", &mark[..1]),
        Block::Bullet => mark.to_owned(),
        _ => String::new(),
    };
    let quote = &source[..line.quote];
    // 「>文字」下一行也补成「> 」。
    let space = if quote.is_empty() || quote.ends_with(' ') {
        ""
    } else {
        " "
    };
    let new = format!("\n{quote}{space}{}{mark}", &source[line.quote..line.marker]);
    let (out, selection) = insert(out, &new, new.len());
    if matches!(line.block, Block::Numbered(_)) {
        renumber(out, selection)
    } else {
        (out, selection)
    }
}

/// 一级缩进有几个空格：要够到上一级文字的开头，别的软件才认得出层级。
fn unit(block: Block) -> usize {
    if matches!(block, Block::Numbered(_)) {
        3
    } else {
        2
    }
}

fn outdent_width(indent: &str, block: Block) -> usize {
    if indent.starts_with('\t') {
        return 1;
    }
    let spaces = indent.bytes().take_while(|b| *b == b' ').count();
    spaces.min(unit(block))
}

/// Tab 和 Shift-Tab。
pub fn indent(text: &str, selection: Selection, outdent: bool) -> Outcome {
    let lines = Lines::new(text);
    let selected = lines.selected(selection);
    if !outdent && selected.len() == 1 && !lines.parsed[selected.start].block.is_list() {
        let range = selection.range();
        let mut out = text.to_owned();
        out.replace_range(range.clone(), "  ");
        return Some((out, Selection::at(range.start + 2)));
    }
    let patches = selected
        .filter_map(|i| {
            let line = &lines.parsed[i];
            let source = &text[lines.ranges[i].clone()];
            let at = line.quote;
            if outdent {
                let width = outdent_width(&source[at..], line.block);
                (width > 0).then(|| Patch::new(lines.span(i, at..at + width), ""))
            } else {
                let blank = source[at..].trim().is_empty();
                (!blank).then(|| Patch::new(lines.span(i, at..at), " ".repeat(unit(line.block))))
            }
        })
        .collect();
    let (text, selection) = patch(text, selection, patches)?;
    Some(renumber(text, selection))
}

/// 在列表、引用的文字开头按退格：去掉这一行的符号。
pub fn strip_marker(text: &str, head: usize) -> Outcome {
    let line = line_range(text, head);
    let lines = Lines::new(text);
    let parsed = lines.parsed[lines.at(head)];
    let hidden = parsed.block.is_list() || (parsed.block == Block::Text && parsed.is_quote());
    if !hidden || head != line.start + parsed.content {
        return None;
    }
    let from = if parsed.block.is_list() {
        parsed.quote
    } else {
        0
    };
    Some(remove_marker(text, line.start + from..head, head, parsed))
}

/// 去掉一项的符号，剩下的编号跟着调整。
fn remove_marker(text: &str, range: Range<usize>, head: usize, line: Line) -> (String, Selection) {
    let mut out = text.to_owned();
    let head = if head >= range.end {
        head - range.len()
    } else {
        range.start
    };
    out.replace_range(range, "");
    if matches!(line.block, Block::Numbered(_)) {
        renumber(out, Selection::at(head))
    } else {
        (out, Selection::at(head))
    }
}

/// 勾选或取消 `offset` 所在的待办。
pub fn toggle_task(text: &str, offset: usize, selection: Selection) -> Outcome {
    let lines = Lines::new(text);
    let i = lines.at(offset);
    let line = &lines.parsed[i];
    let Block::Task(done) = line.block else {
        return None;
    };
    let at = lines.ranges[i].start + line.marker + 3;
    let mut out = text.to_owned();
    out.replace_range(at..at + 1, if done { " " } else { "x" });
    Some((out, selection))
}

/// 让光标所在的那片列表重新按顺序编号。
fn renumber(text: String, selection: Selection) -> (String, Selection) {
    let lines = Lines::new(&text);
    let head = lines.at(selection.head);
    let is_list = |i: &usize| lines.parsed[*i].block.is_list();
    let neighbor = (head + 1 < lines.parsed.len()).then_some(head + 1);
    // 刚退出列表时，光标那行已经不是列表，后面剩下的从头编号。
    let Some(anchor) = Some(head).filter(is_list).or(neighbor.filter(is_list)) else {
        return (text, selection);
    };
    let first = (0..=anchor)
        .rev()
        .take_while(is_list)
        .last()
        .unwrap_or(anchor);
    let mut levels: Vec<(usize, Option<u32>)> = Vec::new();
    let mut patches = Vec::new();
    for i in (first..lines.parsed.len()).take_while(is_list) {
        let line = &lines.parsed[i];
        let source = &text[lines.ranges[i].clone()];
        let column = source[..line.marker]
            .chars()
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum();
        while levels.last().is_some_and(|(level, _)| *level > column) {
            levels.pop();
        }
        let sibling = levels.pop_if(|(level, _)| *level == column);
        let Block::Numbered(number) = line.block else {
            levels.push((column, None));
            continue;
        };
        let expected = match sibling {
            Some((_, Some(last))) => last.saturating_add(1),
            _ if levels.is_empty() && i == first && anchor == head => number,
            _ => 1,
        };
        levels.push((column, Some(expected)));
        if expected != number {
            let digits = source[line.marker..line.content].len() - 2;
            patches.push(Patch::new(
                lines.span(i, line.marker..line.marker + digits),
                expected.to_string(),
            ));
        }
    }
    patch(&text, selection, patches).unwrap_or((text, selection))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` 是光标；有两个时，中间是选中的部分。
    fn marked(text: &str) -> (String, Selection) {
        let first = text.find('|').expect("没有写光标");
        let rest = text.replacen('|', "", 1);
        let second = rest.find('|');
        (
            rest.replace('|', ""),
            Selection::new(first, second.unwrap_or(first)),
        )
    }

    fn show((mut text, selection): (String, Selection)) -> String {
        let range = selection.range();
        text.insert(range.end, '|');
        if !range.is_empty() {
            text.insert(range.start, '|');
        }
        text
    }

    #[track_caller]
    fn check(command: Command, before: &str, after: &str) {
        let (text, selection) = marked(before);
        let result = run(command, &text, selection).unwrap_or((text, selection));
        assert_eq!(show(result), after);
    }

    #[track_caller]
    fn check_enter(before: &str, after: &str) {
        let (text, selection) = marked(before);
        assert_eq!(show(enter(&text, selection)), after);
    }

    #[track_caller]
    fn check_tab(outdent: bool, before: &str, after: &str) {
        let (text, selection) = marked(before);
        let result = indent(&text, selection, outdent).unwrap_or((text, selection));
        assert_eq!(show(result), after);
    }

    #[test]
    fn enter_continues_lists() {
        check_enter("- 买菜|", "- 买菜\n- |");
        check_enter("  * 买|菜", "  * 买\n  * |菜");
        check_enter("- [x] 写好|", "- [x] 写好\n- [ ] |");
        check_enter("> 引用|", "> 引用\n> |");
        check_enter("> - 引用|", "> - 引用\n> - |");
        check_enter("普通|", "普通\n|");
        check_enter("# 标题|", "# 标题\n|");
        check_enter("|- 买菜", "\n|- 买菜");
        check_enter("- 买|菜|", "- 买\n- |");
    }

    #[test]
    fn enter_numbers_the_items_that_follow() {
        check_enter("1. 一|\n2. 二\n3. 三", "1. 一\n2. |\n3. 二\n4. 三");
        check_enter("9) 一|", "9) 一\n10) |");
        check_enter(
            "1. 一\n   1. 甲|\n   2. 乙\n2. 二",
            "1. 一\n   1. 甲\n   2. |\n   3. 乙\n2. 二",
        );
    }

    #[test]
    fn enter_on_an_empty_item_leaves_the_list() {
        check_enter("- 买菜\n- |", "- 买菜\n|");
        check_enter("- 买菜\n  - |", "- 买菜\n- |");
        check_enter("- [ ] |", "|");
        check_enter("> 引用\n> |", "> 引用\n|");
        check_enter("> - |", "> |");
        check_enter("1. 一\n2. |\n3. 三", "1. 一\n|\n1. 三");
    }

    #[test]
    fn enter_in_code() {
        check_enter("```\n  let a;|\n```", "```\n  let a;\n  |\n```");
        check_enter("```rust|\n后面", "```rust\n|\n```\n后面");
        check_enter("```rust|\n```", "```rust\n|\n```");
    }

    #[test]
    fn tab_moves_list_items() {
        check_tab(false, "- 一\n- 二|", "- 一\n  - 二|");
        check_tab(true, "- 一\n  - 二|", "- 一\n- 二|");
        check_tab(true, "- 一|", "- 一|");
        check_tab(false, "1. 一\n2. 二|\n3. 三", "1. 一\n   1. 二|\n2. 三");
        check_tab(true, "1. 一\n   1. 二|\n2. 三", "1. 一\n2. 二|\n3. 三");
        check_tab(false, "- |一\n- 二|", "  - |一\n  - 二|");
        check_tab(false, "写|字", "写  |字");
    }

    #[test]
    fn backspace_at_the_start_of_an_item() {
        let strip = |text: &str| {
            let (text, selection) = marked(text);
            strip_marker(&text, selection.head).map(show)
        };
        assert_eq!(strip("- [ ] |写").as_deref(), Some("|写"));
        assert_eq!(strip("> |写").as_deref(), Some("|写"));
        assert_eq!(strip("> - |写").as_deref(), Some("> |写"));
        assert_eq!(strip("- 写|"), None);
        assert_eq!(strip("# |写"), None);
    }

    #[test]
    fn headings() {
        check(Command::Heading(1), "标|题", "# 标|题");
        check(Command::Heading(2), "# 标|题", "## 标|题");
        check(Command::Heading(2), "## 标|题", "标|题");
        check(Command::Heading(1), "- [ ] 标|题", "# 标|题");
        check(Command::Heading(1), "|", "# |");
    }

    #[test]
    fn lists() {
        check(Command::BulletList, "|一\n\n二|", "- |一\n\n- 二|");
        check(Command::TaskList, "- 一|", "- [ ] 一|");
        check(Command::BulletList, "- 一|", "一|");
        check(Command::NumberedList, "|一\n二|", "1. |一\n2. 二|");
        check(Command::NumberedList, "1. 一\n二|", "1. 一\n2. 二|");
        check(Command::Quote, "- 一|", "> - 一|");
        check(Command::Quote, "> 一|", "一|");
        check(Command::Quote, "一|\n5. 五", "> 一|\n5. 五");
    }

    #[test]
    fn selection_ending_at_a_line_start_leaves_that_line_alone() {
        check(Command::BulletList, "|一\n|二", "- |一\n|二");
    }

    #[test]
    fn inline_marks_toggle() {
        check(Command::Bold, "写|方案|", "写**|方案|**");
        check(Command::Bold, "写**|方案|**", "写|方案|");
        check(Command::Bold, "写|**方案**|", "写|方案|");
        check(Command::Bold, "写**方|案**", "写方|案");
        check(Command::Bold, "|", "**|**");
        check(Command::Bold, "**|**", "|");
        check(Command::Italic, "**|**", "***|***");
        check(Command::Italic, "**|粗|**", "***|粗|***");
        check(Command::Code, "看 |GPUI |弹窗", "看 `|GPUI` |弹窗");
        check(
            Command::Strikethrough,
            "- |一\n- 二|",
            "- ~~|一~~\n- ~~二|~~",
        );
        check(Command::Bold, "**一|二**三|", "**一|二三|**");
        check(Command::Bold, "```\n|a|\n```", "```\n|a|\n```");
    }

    #[test]
    fn links() {
        check(Command::Link, "看|文档|", "看[文档](|)");
        check(Command::Link, "|", "[|]()");
        check(Command::Link, "|https://a.b|", "[|](https://a.b)");
        check(Command::Link, "[文|档](https://a.b)", "文|档");
    }

    #[test]
    fn dividers_and_code_blocks() {
        check(Command::Divider, "上面|", "上面\n---\n|");
        check(Command::Divider, "|\n下面", "---\n|下面");
        check(Command::Divider, "上|面\n下面", "上面\n---\n|下面");
        check(Command::CodeBlock, "|", "```\n|\n```");
        check(Command::CodeBlock, "|一\n二|", "```\n|一\n二|\n```");
        check(Command::CodeBlock, "```\n一|\n```\n后", "一|\n后");
        check(Command::CodeBlock, "```|\n```", "|");
    }

    #[test]
    fn tasks_toggle_without_moving_the_caret() {
        let (text, selection) = marked("- [ ] 一\n- [x] 二|");
        let (text, selection) = toggle_task(&text, 0, selection).unwrap();
        let (text, selection) = toggle_task(&text, 12, selection).unwrap();
        assert_eq!(show((text, selection)), "- [x] 一\n- [ ] 二|");
        assert_eq!(toggle_task("- 一", 0, Selection::at(0)), None);
    }
}
