//! 排版：把每行原文变成要画的字，算好换行和坐标，并在原文下标和坐标之间换算。
//!
//! 只有变了的行重新排，其余沿用上次的结果。颜色不在这里定，换主题不用重排。

use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

use gpui::{
    Font, FontFallbacks, FontStyle, FontWeight, LineLayout, SharedString, TextRun,
    WindowTextSystem, font, px,
};
use icu_segmenter::{LineSegmenter, LineSegmenterBorrowed};
use unicode_segmentation::UnicodeSegmentation as _;
use xhot_ui::FONT;

use crate::calc;
use crate::markdown::{Block, Inline, Kind, Line, inlines, parse};

const MONO: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else {
    "Consolas"
};

/// 苹方没有斜体，系统也不会替它倾斜：西文换成形状相近的 Helvetica，中文按排印习惯用楷体。
/// 没装楷体的 Mac 上中文仍是正体。Windows 会自己把雅黑画斜。
const ITALIC: (&str, &[&str]) = if cfg!(target_os = "macos") {
    ("Helvetica Neue", &["Kaiti SC", "STKaiti"])
} else {
    (FONT, &[])
};

pub const BODY: f32 = 15.;
const CODE: f32 = 13.;
/// 圆圈、圆点、编号占的宽度。
pub const GUTTER: f32 = 26.;
/// 引用竖线占的宽度。
pub const QUOTE: f32 = 15.;
/// 代码块两侧的留白。
pub const CODE_PADDING: f32 = 12.;
/// 行内代码底色两侧的留白。
const CHIP: f32 = 5.;
/// 列表每缩进一个空格往右多少。
const INDENT: f32 = 10.;
/// 缩进再深，也至少留这么宽写字。
const MIN_WIDTH: f32 = 80.;

/// 中文标点不会落到行首，英文单词不会断开。
static BREAKS: LazyLock<LineSegmenterBorrowed<'static>> =
    LazyLock::new(|| LineSegmenter::new_for_non_complex_scripts(Default::default()));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
    /// Markdown 符号，颜色淡。
    pub marker: bool,
    /// 算式的结果，不在原文里。
    pub ghost: bool,
}

/// 一段样式相同的字。
struct Span {
    /// 在这行原文里的范围。收起的符号有原文，但不显示。
    source: Range<usize>,
    /// 在显示出来的文字里的范围。
    shown: Range<usize>,
    style: Style,
}

/// 哪些符号露出来。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Reveal {
    prefix: bool,
    /// `Row::inlines` 的下标。
    inlines: Vec<usize>,
}

/// 一小段排好的字。
pub struct Piece {
    pub x: f32,
    pub style: Style,
    pub layout: Arc<LineLayout>,
}

/// 屏幕上的一行。
pub struct Visual {
    /// 在显示出来的文字里的范围。
    shown: Range<usize>,
    /// 不换行时的横坐标，减去它就是在这一行里的位置。
    left: f32,
    pub pieces: Vec<Piece>,
}

/// 原文的一行，可能折成屏幕上的几行。
pub struct Row {
    source: String,
    pub line: Line,
    inlines: Vec<Inline>,
    reveal: Reveal,
    ghost: Option<String>,
    spans: Vec<Span>,
    /// 每个字的开头：显示文字的下标，和不换行时的横坐标。
    stops: Vec<(usize, f32)>,
    pub visuals: Vec<Visual>,
    /// 基线在这一行正中往下多少。
    baseline: f32,
    /// 正文从多右开始。
    pub indent: f32,
    pub line_height: f32,
    /// 和上一行、下一行的距离。
    pub above: f32,
    pub below: f32,
    /// 有序列表的编号。
    pub label: Option<Arc<LineLayout>>,
    /// 行内代码，显示文字的范围。
    chips: Vec<Range<usize>>,
}

/// 光标或字的位置，相对正文左上角。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub row: usize,
    pub visual: usize,
    pub x: f32,
    pub y: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Default)]
pub struct Layout {
    pub rows: Vec<Rc<Row>>,
    /// 每行在全文里的开头。
    pub starts: Vec<usize>,
    /// 每行文字的顶边。
    pub tops: Vec<f32>,
    pub height: f32,
    width: f32,
    version: Option<u64>,
    /// 上次露出符号的那一行。
    caret_row: usize,
    /// 一共排过多少行，测试和测速用。
    pub shaped: usize,
}

/// 排版要看的全部东西。
pub struct Input<'a> {
    pub text: &'a str,
    pub version: u64,
    pub width: f32,
    /// 符号在光标这里露出来；没有焦点时都收起。
    pub caret: Option<usize>,
    pub composing: bool,
}

impl Layout {
    pub fn update(&mut self, input: &Input, system: &WindowTextSystem) {
        let same_text = self.version == Some(input.version) && self.width == input.width;
        if !same_text {
            self.rebuild(input, system);
        }
        let caret_row = input.caret.map_or(0, |caret| self.row_at(caret));
        let mut changed = !same_text;
        for i in [self.caret_row.min(self.rows.len() - 1), caret_row] {
            changed |= self.refresh(i, input, system);
        }
        self.caret_row = caret_row;
        if changed {
            self.stack();
        }
    }

    /// 文字或宽度变了：头尾没变的行沿用，中间的重排。
    fn rebuild(&mut self, input: &Input, system: &WindowTextSystem) {
        let sources: Vec<&str> = input.text.split('\n').collect();
        let lines = parse(input.text);
        let old = if self.width == input.width {
            std::mem::take(&mut self.rows)
        } else {
            Vec::new()
        };
        let same = |(row, source): &(&Rc<Row>, &&str)| row.source == **source;
        let head = old.iter().zip(&sources).take_while(same).count();
        let tail = old[head..]
            .iter()
            .rev()
            .zip(sources[head..].iter().rev())
            .take_while(same)
            .count();
        self.width = input.width;
        self.version = Some(input.version);
        self.starts.clear();
        let mut start = 0;
        let mut rows = Vec::with_capacity(sources.len());
        for (i, (source, line)) in sources.iter().zip(lines).enumerate() {
            self.starts.push(start);
            let kept = if i < head {
                old.get(i)
            } else if i >= sources.len() - tail {
                old.get(old.len() - (sources.len() - i))
            } else {
                None
            };
            // 上面多了一行 ``` 时，文字没变但意思变了。
            let row = match kept.filter(|row| row.line == line) {
                Some(row) => row.clone(),
                None => {
                    let caret = caret_in(input, start, source);
                    self.shaped += 1;
                    Rc::new(Row::new(source, line, caret, input, system))
                }
            };
            rows.push(row);
            start += source.len() + 1;
        }
        self.rows = rows;
    }

    /// 光标进出这一行时，符号露出或收起。
    fn refresh(&mut self, i: usize, input: &Input, system: &WindowTextSystem) -> bool {
        let row = &self.rows[i];
        let caret = caret_in(input, self.starts[i], &row.source);
        if row.reveal == Reveal::new(&row.line, &row.inlines, caret)
            && row.ghost == ghost(&row.source, &row.line, input.composing)
        {
            return false;
        }
        self.shaped += 1;
        self.rows[i] = Rc::new(Row::new(&row.source, row.line, caret, input, system));
        true
    }

    fn stack(&mut self) {
        self.tops.clear();
        let mut y = 0.;
        for (i, row) in self.rows.iter().enumerate() {
            if i > 0 {
                y += row.above;
            }
            self.tops.push(y);
            y += row.height() + row.below;
        }
        self.height = y;
    }

    pub fn row_at(&self, offset: usize) -> usize {
        self.starts
            .partition_point(|start| *start <= offset)
            .saturating_sub(1)
    }

    /// 和这段高度有交集的行。
    pub fn visible(&self, from: f32, to: f32) -> Range<usize> {
        let first = self
            .tops
            .partition_point(|top| *top <= from)
            .saturating_sub(1);
        let last = self.tops.partition_point(|top| *top < to);
        // 行间距画在相邻的行上，上下各多带一行。
        first.saturating_sub(1)..(last + 1).min(self.rows.len())
    }

    /// 光标画在哪里。`upstream` 表示停在折行处时算上一行的末尾。
    pub fn place(&self, offset: usize, upstream: bool) -> Place {
        let i = self.row_at(offset);
        let row = &self.rows[i];
        let shown = row.shown(offset - self.starts[i]);
        let visual = row.visual_at(shown, upstream);
        let x = row.x_at(shown) - row.visuals[visual].left;
        Place {
            row: i,
            visual,
            // 行尾的空格可能伸出去，光标不跟着出界。
            x: (row.indent + x).min(self.width),
            y: self.tops[i] + visual as f32 * row.line_height,
            height: row.line_height,
        }
    }

    /// 离这一点最近的光标位置，以及是不是算上一行的末尾。
    pub fn hit(&self, x: f32, y: f32) -> (usize, bool) {
        let i = self
            .tops
            .iter()
            .zip(&self.rows)
            .position(|(top, row)| y < top + row.height() + row.below)
            .unwrap_or(self.rows.len() - 1);
        let row = &self.rows[i];
        let visual = ((y - self.tops[i]) / row.line_height).max(0.) as usize;
        self.hit_visual(i, visual.min(row.visuals.len() - 1), x)
    }

    fn hit_visual(&self, i: usize, visual: usize, x: f32) -> (usize, bool) {
        let row = &self.rows[i];
        let (at, upstream) = row.hit(visual, x - row.indent);
        (self.starts[i] + at, upstream)
    }

    /// 往上或往下一行，横坐标尽量不变。到头时返回 `None`。
    pub fn vertical(&self, from: Place, x: f32, down: bool) -> Option<(usize, bool)> {
        let (row, visual) = if down {
            if from.visual + 1 < self.rows[from.row].visuals.len() {
                (from.row, from.visual + 1)
            } else {
                (from.row + 1, 0)
            }
        } else if from.visual > 0 {
            (from.row, from.visual - 1)
        } else {
            let row = from.row.checked_sub(1)?;
            (row, self.rows[row].visuals.len() - 1)
        };
        (row < self.rows.len()).then(|| self.hit_visual(row, visual, x))
    }

    /// 屏幕上这一行的开头和末尾。
    pub fn visual_edges(&self, place: Place) -> (usize, (usize, bool)) {
        let start = self.hit_visual(place.row, place.visual, f32::MIN).0;
        let end = self.hit_visual(place.row, place.visual, f32::MAX);
        (start, end)
    }

    /// 一段原文在屏幕上占的方块，每个折行一块。
    pub fn rects(&self, i: usize, range: Range<usize>) -> Vec<Rect> {
        let row = &self.rows[i];
        let start = self.starts[i];
        let range = range.start.saturating_sub(start)..range.end.saturating_sub(start);
        let end = range.end.min(row.source.len());
        if range.start > end {
            return Vec::new();
        }
        self.shown_rects(i, row.shown(range.start)..row.shown(end))
    }

    fn shown_rects(&self, i: usize, range: Range<usize>) -> Vec<Rect> {
        let row = &self.rows[i];
        row.visuals
            .iter()
            .enumerate()
            .filter_map(|(n, visual)| {
                let from = range.start.max(visual.shown.start);
                let to = range.end.min(visual.shown.end);
                (from < to).then(|| {
                    let x = row.x_at(from) - visual.left;
                    let right = (row.x_at(to) - visual.left).min(self.width - row.indent);
                    Rect {
                        x: row.indent + x,
                        y: self.tops[i] + n as f32 * row.line_height,
                        width: right - x,
                        height: row.line_height,
                    }
                })
            })
            .collect()
    }

    pub fn chips(&self, i: usize) -> Vec<Rect> {
        let chips = self.rows[i].chips.iter();
        chips
            .flat_map(|chip| self.shown_rects(i, chip.clone()))
            .collect()
    }

    /// 画删除线和链接下划线的地方。
    pub fn styled(&self, i: usize, wanted: impl Fn(Style) -> bool) -> Vec<Rect> {
        self.rows[i]
            .spans
            .iter()
            .filter(|span| wanted(span.style) && !span.shown.is_empty())
            .flat_map(|span| self.shown_rects(i, span.shown.clone()))
            .collect()
    }

    /// `offset` 处链接的网址。
    pub fn link_at(&self, offset: usize) -> Option<&str> {
        let i = self.row_at(offset);
        let row = &self.rows[i];
        let at = offset - self.starts[i];
        row.inlines.iter().find_map(|inline| {
            let whole = inline.whole();
            let target = match &inline.kind {
                Kind::Link(target) => target.clone(),
                Kind::Url => whole.clone(),
                _ => return None,
            };
            whole.contains(&at).then(|| &row.source[target])
        })
    }

    /// 光标在算式末尾时，按 Tab 该填进去的结果。
    pub fn ghost_at(&self, offset: usize) -> Option<&str> {
        let i = self.row_at(offset);
        let row = &self.rows[i];
        (offset - self.starts[i] == row.source.len())
            .then_some(row.ghost.as_deref())
            .flatten()
    }
}

fn caret_in(input: &Input, start: usize, source: &str) -> Option<usize> {
    input
        .caret
        .and_then(|caret| caret.checked_sub(start))
        .filter(|at| *at <= source.len())
}

/// 算式的结果。原文里等号前有空格时，等号后也空一格。
fn ghost(source: &str, line: &Line, composing: bool) -> Option<String> {
    if composing || line.block.is_verbatim() {
        return None;
    }
    let result = calc::evaluate(&source[line.content..])?;
    let spaced = source
        .trim_end()
        .trim_end_matches(['=', '＝'])
        .ends_with(' ')
        && !source.ends_with(' ');
    Some(if spaced { format!(" {result}") } else { result })
}

impl Reveal {
    fn new(line: &Line, inlines: &[Inline], caret: Option<usize>) -> Self {
        let Some(caret) = caret else {
            return Self::default();
        };
        Self {
            prefix: match line.block {
                Block::Heading(_) | Block::Divider | Block::Fence { .. } => true,
                _ => caret < line.content,
            },
            inlines: (0..inlines.len())
                .filter(|i| inlines[*i].touches(caret))
                .collect(),
        }
    }
}

impl Row {
    fn new(
        source: &str,
        line: Line,
        caret: Option<usize>,
        input: &Input,
        system: &WindowTextSystem,
    ) -> Self {
        let inlines = if line.block.is_verbatim() || line.block == Block::Divider {
            Vec::new()
        } else {
            inlines(source, line.content..source.len())
        };
        let reveal = Reveal::new(&line, &inlines, caret);
        let ghost = ghost(source, &line, input.composing);
        let (size, line_height, above, below) = match line.block {
            Block::Heading(1) => (22., 32., 10., 5.),
            Block::Heading(2) => (18., 28., 9., 4.),
            Block::Heading(_) => (16., 25., 7., 3.5),
            Block::Code => (CODE, 20., 0., 0.),
            Block::Fence { opening: true } => (11., 20., 5., 0.),
            Block::Fence { opening: false } => (11., 16., 0., 7.),
            _ => (BODY, 24., 3.5, 3.5),
        };

        let mut row = Self {
            source: source.to_owned(),
            line,
            inlines,
            reveal,
            ghost,
            spans: Vec::new(),
            stops: Vec::new(),
            visuals: Vec::new(),
            baseline: baseline(line.block, size, system),
            indent: 0.,
            line_height,
            above,
            below,
            label: None,
            chips: Vec::new(),
        };
        let quotes = source[..line.quote].matches('>').count();
        if !(row.reveal.prefix && row.line.is_quote()) {
            row.indent = quotes as f32 * QUOTE;
        }
        if line.block.is_verbatim() {
            row.indent = CODE_PADDING;
        } else if line.block.is_list() && !row.reveal.prefix {
            let columns: usize = source[line.quote..line.marker]
                .chars()
                .map(|c| if c == '\t' { 4 } else { 1 })
                .sum();
            row.indent += columns as f32 * INDENT + GUTTER;
            if matches!(line.block, Block::Numbered(_)) {
                let number = source[line.marker..line.content].trim_end();
                let label = shape(number, Style::default(), false, size, system);
                // 三位数的编号比别的宽。
                row.indent += (f32::from(label.width) + 7. - GUTTER).max(0.);
                row.label = Some(label);
            }
        }
        row.indent = row.indent.min((input.width - MIN_WIDTH).max(0.));
        let shown = row.collect_spans();
        row.shape(&shown, size, input.width, system);
        row
    }

    pub fn height(&self) -> f32 {
        self.visuals.len() as f32 * self.line_height
    }

    /// 列表的符号换成了圆圈、圆点或编号。
    pub fn has_gutter(&self) -> bool {
        self.line.block.is_list() && !self.reveal.prefix
    }

    pub fn shows_prefix(&self) -> bool {
        self.reveal.prefix
    }

    /// 一行里字体、字号不一时，往下挪多少才对齐基线。
    ///
    /// GPUI 按每段字自己的高度居中，混进代码或表情时会忽高忽低。
    pub fn shift(&self, layout: &LineLayout) -> f32 {
        let own = (f32::from(layout.ascent) - f32::from(layout.descent)) / 2.;
        self.baseline - own
    }

    /// 决定显示哪些字、各是什么样子。返回显示出来的文字。
    fn collect_spans(&mut self) -> String {
        let source = std::mem::take(&mut self.source);
        let line = self.line;
        let marker = Style {
            marker: true,
            ..Style::default()
        };
        let mut shown = String::with_capacity(source.len());
        let mut push = |spans: &mut Vec<Span>, range: Range<usize>, style, visible: bool| {
            if range.is_empty() {
                return;
            }
            let from = shown.len();
            if visible {
                shown.push_str(&source[range.clone()]);
            }
            spans.push(Span {
                source: range,
                shown: from..shown.len(),
                style,
            });
        };
        let mut spans = Vec::new();
        let all = 0..source.len();
        match line.block {
            Block::Code => push(
                &mut spans,
                all,
                Style {
                    code: true,
                    ..Style::default()
                },
                true,
            ),
            Block::Divider => push(&mut spans, all, marker, self.reveal.prefix),
            Block::Fence { opening } => {
                // 平时只留语言名。
                let ticks = source.len() - source.trim_start_matches([' ', '`']).len();
                push(&mut spans, 0..ticks, marker, self.reveal.prefix);
                push(
                    &mut spans,
                    ticks..source.len(),
                    marker,
                    opening || self.reveal.prefix,
                );
            }
            _ => {
                push(&mut spans, 0..line.content, marker, self.reveal.prefix);
                let mut edges = vec![line.content, source.len()];
                for inline in &self.inlines {
                    edges.extend([
                        inline.open.start,
                        inline.open.end,
                        inline.close.start,
                        inline.close.end,
                    ]);
                }
                edges.sort_unstable();
                edges.dedup();
                for edge in edges.windows(2) {
                    let range = edge[0]..edge[1];
                    let mut style = Style::default();
                    let mut visible = true;
                    for (i, inline) in self.inlines.iter().enumerate() {
                        let whole = inline.whole();
                        if whole.start > range.start || whole.end < range.end {
                            continue;
                        }
                        match inline.kind {
                            Kind::Bold => style.bold = true,
                            Kind::Italic => style.italic = true,
                            Kind::Strike => style.strike = true,
                            Kind::Code => style.code = true,
                            Kind::Link(_) | Kind::Url => style.link = true,
                            Kind::Escape => {}
                        }
                        let inner = inline.inner();
                        if range.start < inner.start || range.end > inner.end {
                            style.marker = true;
                            visible &= self.reveal.inlines.contains(&i);
                        }
                    }
                    push(&mut spans, range, style, visible);
                }
            }
        }
        let of = |range: Range<usize>, spans: &[Span]| {
            let inside =
                |span: &&Span| range.start <= span.source.start && span.source.end <= range.end;
            let first = spans.iter().find(inside).map(|span| span.shown.start);
            let last = spans.iter().rfind(inside).map(|span| span.shown.end);
            first.zip(last).map(|(from, to)| from..to)
        };
        self.chips = self
            .inlines
            .iter()
            .filter(|inline| inline.kind == Kind::Code)
            .filter_map(|inline| of(inline.whole(), &spans))
            .collect();
        if let Some(ghost) = &self.ghost {
            let from = shown.len();
            shown.push_str(ghost);
            spans.push(Span {
                source: source.len()..source.len(),
                shown: from..shown.len(),
                style: Style {
                    ghost: true,
                    bold: true,
                    ..Style::default()
                },
            });
        }
        self.spans = spans;
        self.source = source;
        shown
    }

    fn shape(&mut self, shown: &str, size: f32, width: f32, system: &WindowTextSystem) {
        let heading = matches!(self.line.block, Block::Heading(_));
        // 先不管换行，量出每个字的位置。
        let mut x = 0.;
        let mut lines = Vec::with_capacity(self.spans.len());
        for span in &self.spans {
            if span.shown.is_empty() {
                continue;
            }
            let chip_starts = self.chips.iter().any(|chip| chip.start == span.shown.start);
            let chip_ends = self.chips.iter().any(|chip| chip.end == span.shown.end);
            let text = &shown[span.shown.clone()];
            let layout = shape_line(text, span.style, heading, size, system);
            let left = x + if chip_starts { CHIP } else { 0. };
            let mut glyphs: Vec<(usize, f32)> = layout
                .runs
                .iter()
                .flat_map(|run| run.glyphs.iter())
                .map(|glyph| (glyph.index, f32::from(glyph.position.x)))
                .collect();
            glyphs.sort_by_key(|glyph| glyph.0);
            let mut next = glyphs.iter().peekable();
            for (at, _) in text.grapheme_indices(true) {
                while next.next_if(|glyph| glyph.0 < at).is_some() {}
                let glyph = next.peek().map_or(f32::from(layout.width), |glyph| glyph.1);
                let stop = if at == 0 { x } else { left + glyph };
                self.stops.push((span.shown.start + at, stop));
            }
            x = left + f32::from(layout.width) + if chip_ends { CHIP } else { 0. };
            lines.push((span.shown.clone(), span.style, left, layout));
        }
        self.stops.push((shown.len(), x));

        let breaks = self.wrap(shown, width - self.indent);
        self.visuals = breaks
            .windows(2)
            .map(|edge| Visual {
                shown: edge[0]..edge[1],
                left: self.x_at(edge[0]),
                pieces: Vec::new(),
            })
            .collect();
        // 再按换行切开。
        let mut n = 0;
        for (range, style, left, layout) in lines {
            let mut cursor = layout.cursor();
            let mut from = range.start;
            while from < range.end {
                while self.visuals[n].shown.end <= from {
                    n += 1;
                }
                let visual = &mut self.visuals[n];
                let to = visual.shown.end.min(range.end);
                let x = left + f32::from(cursor.x_offset()) - visual.left;
                let piece = cursor.take_until(to - range.start);
                visual.pieces.push(Piece {
                    x,
                    style,
                    layout: (*piece).clone(),
                });
                from = to;
            }
        }
    }

    /// 在哪些下标处换行，包括头和尾。
    fn wrap(&self, shown: &str, width: f32) -> Vec<usize> {
        let mut breaks = vec![0];
        if self.stops.last().is_none_or(|stop| stop.1 <= width) {
            breaks.push(shown.len());
            return breaks;
        }
        let mut left = 0.;
        let mut from = 0;
        for to in BREAKS.segment_str(shown).filter(|at| *at > 0) {
            // 行尾的空格不占地方。
            let solid = from + shown[from..to].trim_end_matches([' ', '\t']).len();
            if self.x_at(solid) - left > width {
                if from > *breaks.last().unwrap_or(&0) {
                    breaks.push(from);
                    left = self.x_at(from);
                }
                // 一个词比整行还宽，只好从中间断开。
                let first = self.stops.partition_point(|stop| stop.0 <= from);
                for pair in self.stops[first..].windows(2) {
                    let ((at, x), (_, right)) = (pair[0], pair[1]);
                    if at >= solid {
                        break;
                    }
                    if right - left > width {
                        breaks.push(at);
                        left = x;
                    }
                }
            }
            from = to;
        }
        breaks.push(shown.len());
        breaks
    }

    fn x_at(&self, shown: usize) -> f32 {
        let i = self.stops.partition_point(|stop| stop.0 < shown);
        self.stops[i.min(self.stops.len() - 1)].1
    }

    fn visual_at(&self, shown: usize, upstream: bool) -> usize {
        let i = self
            .visuals
            .partition_point(|visual| visual.shown.start <= shown)
            .saturating_sub(1);
        if upstream && i > 0 && self.visuals[i].shown.start == shown {
            i - 1
        } else {
            i
        }
    }

    /// 原文下标换成显示出来的下标。
    fn shown(&self, at: usize) -> usize {
        let span = self.spans.iter().find(|span| at <= span.source.end);
        span.map_or(0, |span| {
            if span.shown.len() == span.source.len() {
                span.shown.start + at.saturating_sub(span.source.start)
            } else {
                span.shown.start
            }
        })
    }

    /// 反过来。
    fn source_at(&self, shown: usize) -> usize {
        let text_end = self
            .spans
            .iter()
            .rfind(|span| !span.style.ghost)
            .map_or(0, |span| span.shown.end);
        if shown >= text_end {
            return self.source.len();
        }
        let span = self
            .spans
            .iter()
            .find(|span| !span.shown.is_empty() && shown <= span.shown.end);
        span.map_or(self.source.len(), |span| {
            span.source.start + shown.saturating_sub(span.shown.start)
        })
    }

    fn hit(&self, visual: usize, x: f32) -> (usize, bool) {
        let line = &self.visuals[visual];
        let x = x + line.left;
        let first = self.stops.partition_point(|stop| stop.0 < line.shown.start);
        let last = self.stops.partition_point(|stop| stop.0 < line.shown.end);
        let stops = &self.stops[first..=last.min(self.stops.len() - 1)];
        let i = stops.partition_point(|stop| stop.1 < x);
        let nearer = i > 0
            && stops
                .get(i)
                .is_none_or(|stop| x - stops[i - 1].1 < stop.1 - x);
        let i = if nearer { i - 1 } else { i };
        let shown = stops[i].0;
        let upstream = visual + 1 < self.visuals.len() && shown == line.shown.end;
        (self.source_at(shown).max(self.first_offset()), upstream)
    }

    /// 符号收起时，点最左边落在正文开头，而不是符号前面。
    fn first_offset(&self) -> usize {
        if self.reveal.prefix || self.line.block.is_verbatim() {
            0
        } else {
            self.line.content
        }
    }
}

/// 用正文字体量，不受这一行实际有什么字影响。
fn baseline(block: Block, size: f32, system: &WindowTextSystem) -> f32 {
    let style = Style {
        code: block == Block::Code,
        ..Style::default()
    };
    let sample = shape("x", style, false, size, system);
    (f32::from(sample.ascent) - f32::from(sample.descent)) / 2.
}

fn style_font(style: Style, heading: bool) -> Font {
    let mut font = font(if style.code { MONO } else { FONT });
    if style.bold || heading {
        font.weight = FontWeight::BOLD;
    }
    if style.italic {
        font.style = FontStyle::Italic;
        if !style.code {
            font.family = ITALIC.0.into();
            let fallbacks = ITALIC.1.iter().map(ToString::to_string).collect();
            font.fallbacks = Some(FontFallbacks::from_fonts(fallbacks));
        }
    }
    font
}

fn shape_line(
    text: &str,
    style: Style,
    heading: bool,
    size: f32,
    system: &WindowTextSystem,
) -> gpui::ShapedLine {
    // 等宽字体看着比正文大，行内代码缩一点。
    let size = if style.code && size > CODE {
        size * CODE / BODY
    } else {
        size
    };
    let run = TextRun {
        len: text.len(),
        font: style_font(style, heading),
        ..TextRun::default()
    };
    system.shape_line(SharedString::new(text), px(size), &[run], None)
}

fn shape(
    text: &str,
    style: Style,
    heading: bool,
    size: f32,
    system: &WindowTextSystem,
) -> Arc<LineLayout> {
    (*shape_line(text, style, heading, size, system)).clone()
}
