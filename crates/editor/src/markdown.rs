//! 逐行认 Markdown。
//!
//! 没有用 pulldown-cmark：笔记里一行就是一段，而 CommonMark 会把相邻的行并成一段、
//! 把「文字下面的 ---」当成标题；它的强调规则还认不出 `**说明：**后面` 这种中文写法。

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Text,
    Heading(u8),
    Bullet,
    Numbered(u32),
    Task(bool),
    Divider,
    /// 代码块的头尾。
    Fence {
        opening: bool,
    },
    Code,
}

impl Block {
    pub fn is_list(self) -> bool {
        matches!(self, Self::Bullet | Self::Numbered(_) | Self::Task(_))
    }

    /// 原样显示，不认行内格式。
    pub fn is_verbatim(self) -> bool {
        matches!(self, Self::Fence { .. } | Self::Code)
    }
}

/// 一行的结构。下标都是行内的字节位置：
/// `0..quote` 是引用符号，`marker..content` 是标题、列表等符号，中间是缩进。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub block: Block,
    pub quote: usize,
    pub marker: usize,
    pub content: usize,
}

impl Line {
    pub fn is_quote(&self) -> bool {
        self.quote > 0
    }
}

/// 依次认各行，记着是否在代码块里。
#[derive(Default)]
pub struct Blocks {
    /// 当前代码块开头有几个反引号。
    fence: Option<usize>,
}

impl Blocks {
    pub fn next(&mut self, line: &str) -> Line {
        let whole = |block| Line {
            block,
            quote: 0,
            marker: 0,
            content: 0,
        };
        let trimmed = line.trim();
        let ticks = run(trimmed, b'`');
        if let Some(opened) = self.fence {
            if ticks >= opened && ticks == trimmed.len() {
                self.fence = None;
                return whole(Block::Fence { opening: false });
            }
            return whole(Block::Code);
        }
        if ticks >= 3 && !trimmed[ticks..].contains('`') {
            self.fence = Some(ticks);
            return whole(Block::Fence { opening: true });
        }
        plain_line(line)
    }
}

/// 认出全文每一行。
pub fn parse(text: &str) -> Vec<Line> {
    let mut blocks = Blocks::default();
    text.split('\n').map(|line| blocks.next(line)).collect()
}

fn run(text: &str, byte: u8) -> usize {
    text.bytes().take_while(|b| *b == byte).count()
}

fn plain_line(line: &str) -> Line {
    let mut quote = 0;
    loop {
        let rest = &line[quote..];
        let gap = run(rest, b' ');
        if !rest[gap..].starts_with('>') {
            break;
        }
        quote += gap + 1;
        if line[quote..].starts_with(' ') {
            quote += 1;
        }
    }
    let body = &line[quote..];
    let marker = quote + body.len() - body.trim_start_matches([' ', '\t']).len();
    let rest = &line[marker..];
    let at = |block, length| Line {
        block,
        quote,
        marker,
        content: marker + length,
    };

    if is_divider(rest) {
        return at(Block::Divider, 0);
    }
    let hashes = run(rest, b'#');
    if (1..=6).contains(&hashes) && rest[hashes..].starts_with(' ') {
        return at(Block::Heading(hashes.min(3) as u8), hashes + 1);
    }
    if rest.starts_with(['-', '*', '+']) && rest[1..].starts_with(' ') {
        let item = &rest[2..];
        for (mark, done) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
            if let Some(after) = item.strip_prefix(mark)
                && (after.is_empty() || after.starts_with(' '))
            {
                return at(Block::Task(done), 5 + usize::from(!after.is_empty()));
            }
        }
        return at(Block::Bullet, 2);
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=9).contains(&digits)
        && rest[digits..].starts_with(['.', ')'])
        && rest[digits + 1..].starts_with(' ')
        && let Ok(number) = rest[..digits].parse()
    {
        return at(Block::Numbered(number), digits + 2);
    }
    // 普通文字前的空格照原样显示。
    Line {
        block: Block::Text,
        quote,
        marker: quote,
        content: quote,
    }
}

fn is_divider(text: &str) -> bool {
    ['-', '*', '_'].into_iter().any(|mark| {
        text.chars().filter(|c| *c == mark).count() >= 3
            && text.chars().all(|c| c == mark || c == ' ')
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Bold,
    Italic,
    Strike,
    Code,
    /// 文字和网址分开写的链接，网址在这个范围里。
    Link(Range<usize>),
    /// 直接写出来的网址。
    Url,
    /// 反斜杠转义。
    Escape,
}

/// 一段行内格式：`open` 和 `close` 是两头的符号，`inner` 是中间的文字。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inline {
    pub kind: Kind,
    pub open: Range<usize>,
    pub close: Range<usize>,
}

impl Inline {
    pub fn inner(&self) -> Range<usize> {
        self.open.end..self.close.start
    }

    pub fn whole(&self) -> Range<usize> {
        self.open.start..self.close.end
    }

    /// 光标挨着它，就该把符号露出来。
    pub fn touches(&self, offset: usize) -> bool {
        self.open.start <= offset && offset <= self.close.end
    }
}

/// 还没配对的强调符号。
struct Delimiter {
    mark: u8,
    at: usize,
    len: usize,
    /// 两边都贴着字，既能当开头也能当结尾。
    both: bool,
}

/// 认出 `text` 里 `range` 这段的行内格式，按开头位置排列，外层在前。
pub fn inlines(text: &str, range: Range<usize>) -> Vec<Inline> {
    let mut found = Vec::new();
    scan(text, range, &mut found);
    found.sort_by_key(|inline| (inline.open.start, usize::MAX - inline.close.end));
    found
}

fn scan(text: &str, range: Range<usize>, found: &mut Vec<Inline>) {
    let (base, end) = (range.start, range.end);
    let bytes = text.as_bytes();
    let before = |at: usize| text[base..at].chars().next_back();
    let after = |at: usize| text[at..end].chars().next();
    let mut waiting: Vec<Delimiter> = Vec::new();
    let mut at = base;
    while at < end {
        let mark = bytes[at];
        match mark {
            b'\\' if at + 1 < end && bytes[at + 1].is_ascii_punctuation() => {
                found.push(Inline {
                    kind: Kind::Escape,
                    open: at..at + 1,
                    close: at + 2..at + 2,
                });
                at += 2;
            }
            b'`' => {
                let ticks = run(&text[at..end], b'`');
                let from = at + ticks;
                at = match closing_ticks(&text[from..end], ticks) {
                    Some(length) if !text[from..from + length].trim().is_empty() => {
                        let close = from + length..from + length + ticks;
                        let next = close.end;
                        found.push(Inline {
                            kind: Kind::Code,
                            open: at..from,
                            close,
                        });
                        next
                    }
                    _ => from,
                };
            }
            b'[' => match link(text, at, end) {
                Some(link) => {
                    scan(text, link.inner(), found);
                    at = link.close.end;
                    found.push(link);
                }
                None => at += 1,
            },
            b'h' if !before(at).is_some_and(|c| c.is_ascii_alphanumeric()) => {
                let length = url_length(&text[at..end]);
                if length > 0 {
                    found.push(Inline {
                        kind: Kind::Url,
                        open: at..at,
                        close: at + length..at + length,
                    });
                }
                at += length.max(1);
            }
            b'*' | b'_' | b'~' => {
                let mut left = run(&text[at..end], mark);
                let next = at + left;
                let (previous, following) = (before(at), after(next));
                let mut opens = following.is_some_and(|c| !c.is_whitespace());
                let mut closes = previous.is_some_and(|c| !c.is_whitespace());
                match mark {
                    b'_' => {
                        opens &= !previous.is_some_and(char::is_alphanumeric);
                        closes &= !following.is_some_and(char::is_alphanumeric);
                    }
                    // 「2*3*4」是乘法。
                    b'*' if previous.is_some_and(|c| c.is_ascii_digit() || c == ')')
                        && following.is_some_and(|c| c.is_ascii_digit() || c == '(') =>
                    {
                        (opens, closes) = (false, false);
                    }
                    b'~' if left != 2 => (opens, closes) = (false, false),
                    _ => {}
                }
                let both = opens && closes;
                let total = left;
                while closes && left > 0 {
                    // CommonMark 的「三的倍数」规则：`**粗*斜*粗**` 里的单个星号不和双星号配对。
                    let clashes = |open: &Delimiter| {
                        let sum = open.len + total;
                        (both || open.both) && sum.is_multiple_of(3) && !total.is_multiple_of(3)
                    };
                    let Some(index) = waiting.iter().rposition(|open| {
                        open.mark == mark && open.at + open.len < at && !clashes(open)
                    }) else {
                        break;
                    };
                    let open = &mut waiting[index];
                    let width = open.len.min(left).min(2);
                    let edge = open.at + open.len;
                    found.push(Inline {
                        kind: match (mark, width) {
                            (b'~', _) => Kind::Strike,
                            (_, 2) => Kind::Bold,
                            _ => Kind::Italic,
                        },
                        open: edge - width..edge,
                        close: at..at + width,
                    });
                    open.len -= width;
                    let used_up = open.len == 0;
                    waiting.truncate(if used_up { index } else { index + 1 });
                    at += width;
                    left -= width;
                }
                if opens && left > 0 {
                    waiting.push(Delimiter {
                        mark,
                        at,
                        len: left,
                        both,
                    });
                }
                at = next;
            }
            _ => at += 1,
        }
    }
}

/// 到下一串同样多的反引号有多远。
fn closing_ticks(text: &str, ticks: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(found) = text[at..].find('`') {
        at += found;
        let length = run(&text[at..], b'`');
        if length == ticks {
            return Some(at);
        }
        at += length;
    }
    None
}

fn link(text: &str, start: usize, end: usize) -> Option<Inline> {
    let close = matching(&text[start..end], b'[', b']')? + start;
    if close == start + 1 || !text[close + 1..end].starts_with('(') {
        return None;
    }
    let last = matching(&text[close + 1..end], b'(', b')')? + close + 1;
    let target = close + 2..last;
    if target.is_empty() || text[target.clone()].contains(char::is_whitespace) {
        return None;
    }
    Some(Inline {
        kind: Kind::Link(target),
        open: start..start + 1,
        close: close..last + 1,
    })
}

/// 与开头的括号配对的那个括号在哪里。
fn matching(text: &str, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0;
    let mut escaped = false;
    for (at, byte) in text.bytes().enumerate() {
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == open {
            depth += 1;
        } else if byte == close {
            depth -= 1;
            if depth == 0 {
                return Some(at);
            }
        }
    }
    None
}

fn url_length(text: &str) -> usize {
    let Some(scheme) = ["https://", "http://"]
        .into_iter()
        .find(|scheme| text.starts_with(scheme))
    else {
        return 0;
    };
    let length = text
        .bytes()
        .take_while(|b| b.is_ascii_graphic() && !b"<>\"`[]".contains(b))
        .count();
    let url = text[..length].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '\'', '*', '~']);
    if url.len() > scheme.len() {
        url.len()
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(line: &str) -> (Block, &str) {
        let parsed = Blocks::default().next(line);
        (parsed.block, &line[parsed.content..])
    }

    fn spans(text: &str) -> Vec<(Kind, &str)> {
        inlines(text, 0..text.len())
            .into_iter()
            .map(|inline| (inline.kind.clone(), &text[inline.inner()]))
            .collect()
    }

    #[test]
    fn blocks() {
        assert_eq!(block("# 今日计划"), (Block::Heading(1), "今日计划"));
        assert_eq!(block("###### 小"), (Block::Heading(3), "小"));
        assert_eq!(block("#话题"), (Block::Text, "#话题"));
        assert_eq!(block("- 买菜"), (Block::Bullet, "买菜"));
        assert_eq!(block("- [ ] 写"), (Block::Task(false), "写"));
        assert_eq!(block("  * [X] 写"), (Block::Task(true), "写"));
        assert_eq!(block("- [ ]"), (Block::Task(false), ""));
        assert_eq!(block("- [ ]写"), (Block::Bullet, "[ ]写"));
        assert_eq!(block("12. 第"), (Block::Numbered(12), "第"));
        assert_eq!(block("3.14"), (Block::Text, "3.14"));
        assert_eq!(block("-5 度"), (Block::Text, "-5 度"));
        assert_eq!(block("---"), (Block::Divider, "---"));
        assert_eq!(block("- - -"), (Block::Divider, "- - -"));
        assert_eq!(block("  缩进"), (Block::Text, "  缩进"));
    }

    #[test]
    fn quotes_can_hold_other_blocks() {
        let line = "> > - [x] 好";
        let parsed = Blocks::default().next(line);
        assert_eq!((parsed.quote, parsed.marker), (4, 4));
        assert_eq!(block(line), (Block::Task(true), "好"));
        assert_eq!(Blocks::default().next(">").quote, 1);
        assert!(!Blocks::default().next("a > b").is_quote());
    }

    #[test]
    fn code_blocks_hide_everything_inside() {
        let kinds: Vec<Block> = parse("```rust\n# 不是标题\n```\n- 是列表\n````\n```\n````")
            .into_iter()
            .map(|line| line.block)
            .collect();
        let (open, close) = (
            Block::Fence { opening: true },
            Block::Fence { opening: false },
        );
        assert_eq!(
            kinds,
            [
                open,
                Block::Code,
                close,
                Block::Bullet,
                open,
                Block::Code,
                close
            ]
        );
        assert_eq!(block("```行内```").0, Block::Text);
    }

    #[test]
    fn emphasis() {
        assert_eq!(spans("写 **XHot** 方案"), [(Kind::Bold, "XHot")]);
        assert_eq!(
            spans("*斜* 和 _体_"),
            [(Kind::Italic, "斜"), (Kind::Italic, "体")]
        );
        assert_eq!(spans("~~删~~ ~留~"), [(Kind::Strike, "删")]);
        assert_eq!(
            spans("***都要***"),
            [(Kind::Italic, "**都要**"), (Kind::Bold, "都要")]
        );
        assert_eq!(
            spans("**粗*斜*粗**"),
            [(Kind::Bold, "粗*斜*粗"), (Kind::Italic, "斜")]
        );
    }

    #[test]
    fn emphasis_next_to_chinese_punctuation() {
        assert_eq!(spans("**说明：**后面"), [(Kind::Bold, "说明：")]);
        assert_eq!(spans("前面**「引」**后面"), [(Kind::Bold, "「引」")]);
    }

    #[test]
    fn things_that_only_look_like_emphasis() {
        for text in [
            "2*3*4=",
            "2 * 3 * 4",
            "snake_case_name",
            "****",
            "**没有结尾",
            "a ** b",
        ] {
            assert_eq!(spans(text), [], "{text}");
        }
    }

    #[test]
    fn code_wins_over_emphasis() {
        assert_eq!(spans("看 `**GPUI**` 弹窗"), [(Kind::Code, "**GPUI**")]);
        assert_eq!(spans("``a`b``"), [(Kind::Code, "a`b")]);
        assert_eq!(spans("`没有结尾 **粗**"), [(Kind::Bold, "粗")]);
    }

    #[test]
    fn links_and_escapes() {
        let text = "看[**文档**](https://a.b/c_(d))。";
        let found = inlines(text, 0..text.len());
        let Kind::Link(target) = &found[0].kind else {
            panic!("{found:?}");
        };
        assert_eq!(&text[target.clone()], "https://a.b/c_(d)");
        assert_eq!(found[1].kind, Kind::Bold);
        assert_eq!(
            spans("去 https://a.b/x_y_z，好"),
            [(Kind::Url, "https://a.b/x_y_z")]
        );
        assert_eq!(spans("https:// 空"), []);
        assert_eq!(
            spans(r"\*不斜\*"),
            [(Kind::Escape, "*"), (Kind::Escape, "*")]
        );
        assert_eq!(spans("[x] [y]()"), []);
    }
}
