//! 光标往哪里走：按字、按词、按段。

use std::ops::Range;
use std::sync::LazyLock;

use icu_segmenter::{WordSegmenter, WordSegmenterBorrowed};
use unicode_segmentation::UnicodeSegmentation as _;

/// 带词典的分词。只按 Unicode 规则的话，中文每个字都是一个词，双击只能选中一个字。
static WORDS: LazyLock<WordSegmenterBorrowed<'static>> =
    LazyLock::new(|| WordSegmenter::new_dictionary(Default::default()));

pub fn line_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind('\n').map_or(0, |at| at + 1)
}

pub fn line_end(text: &str, offset: usize) -> usize {
    text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at)
}

pub fn line_range(text: &str, offset: usize) -> Range<usize> {
    line_start(text, offset)..line_end(text, offset)
}

pub fn previous(text: &str, offset: usize) -> usize {
    let start = line_start(text, offset);
    text[start..offset]
        .grapheme_indices(true)
        .next_back()
        .map_or(start.saturating_sub(1), |(at, _)| start + at)
}

pub fn next(text: &str, offset: usize) -> usize {
    let end = line_end(text, offset);
    text[offset..end]
        .graphemes(true)
        .next()
        .map_or((end + 1).min(text.len()), |grapheme| {
            offset + grapheme.len()
        })
}

/// 一行里的各段：范围，以及是不是词（而不是空格和标点）。
fn pieces(text: &str, line: Range<usize>) -> Vec<(Range<usize>, bool)> {
    let mut from = line.start;
    WORDS
        .segment_str(&text[line.clone()])
        .iter_with_word_type()
        .filter_map(|(at, kind)| {
            let piece = from..line.start + at;
            from = piece.end;
            (!piece.is_empty()).then(|| (piece, kind.is_word_like()))
        })
        .collect()
}

pub fn previous_word(text: &str, offset: usize) -> usize {
    let line = line_range(text, offset);
    if offset == line.start {
        return previous(text, offset);
    }
    pieces(text, line.clone())
        .into_iter()
        .rfind(|(piece, word)| *word && piece.start < offset)
        .map_or(line.start, |(piece, _)| piece.start)
}

/// 下一个词的结尾，macOS 的习惯。
pub fn next_word_end(text: &str, offset: usize) -> usize {
    let line = line_range(text, offset);
    if offset == line.end {
        return next(text, offset);
    }
    pieces(text, line.clone())
        .into_iter()
        .find(|(piece, word)| *word && piece.end > offset)
        .map_or(line.end, |(piece, _)| piece.end)
}

/// 下一个词的开头，Windows 的习惯。
pub fn next_word_start(text: &str, offset: usize) -> usize {
    let line = line_range(text, offset);
    if offset == line.end {
        return next(text, offset);
    }
    pieces(text, line.clone())
        .into_iter()
        .find(|(piece, word)| *word && piece.start > offset)
        .map_or(line.end, |(piece, _)| piece.start)
}

/// 双击选中的范围。
pub fn word_at(text: &str, offset: usize) -> Range<usize> {
    let pieces = pieces(text, line_range(text, offset));
    pieces
        .iter()
        .find(|(piece, _)| piece.contains(&offset))
        .or(pieces.last())
        .map_or(offset..offset, |(piece, _)| piece.clone())
}

pub fn paragraph_up(text: &str, offset: usize) -> usize {
    let start = line_start(text, offset);
    if offset > start {
        start
    } else {
        line_start(text, start.saturating_sub(1))
    }
}

/// macOS 停在段尾。
pub fn paragraph_end(text: &str, offset: usize) -> usize {
    let end = line_end(text, offset);
    if offset < end {
        end
    } else {
        line_end(text, (end + 1).min(text.len()))
    }
}

/// Windows 停在下一段开头。
pub fn paragraph_down(text: &str, offset: usize) -> usize {
    (line_end(text, offset) + 1).min(text.len())
}

/// 输入法用 UTF-16 计数，这里用字节。越界时停在末尾。
fn from_utf16(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (at, ch) in text.char_indices() {
        if units >= offset {
            return at;
        }
        units += ch.len_utf16();
    }
    text.len()
}

pub fn range_from_utf16(text: &str, range: Range<usize>) -> Range<usize> {
    let start = from_utf16(text, range.start);
    start..from_utf16(text, range.end).max(start)
}

pub fn range_to_utf16(text: &str, range: Range<usize>) -> Range<usize> {
    let units = |text: &str| text.chars().map(char::len_utf16).sum::<usize>();
    let start = units(&text[..range.start]);
    start..start + units(&text[range])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_over_whole_characters_and_lines() {
        let text = "a山👨‍👩‍👧\n好";
        let family = "👨‍👩‍👧".len();
        let mut stops = vec![0];
        while *stops.last().unwrap() < text.len() {
            stops.push(next(text, *stops.last().unwrap()));
        }
        assert_eq!(
            stops,
            [0, 1, 4, 4 + family, 5 + family, 8 + family],
            "逐字往右"
        );
        for pair in stops.windows(2) {
            assert_eq!(previous(text, pair[1]), pair[0]);
        }
        assert_eq!(previous(text, 0), 0);
        assert_eq!(next(text, text.len()), text.len());
    }

    #[test]
    fn chinese_words_come_from_the_dictionary() {
        let text = "明天发布新版本 Design review，下周";
        assert_eq!(&text[word_at(text, 0)], "明天");
        assert_eq!(&text[word_at(text, 6)], "发布");
        let design = text.find("Design").unwrap();
        assert_eq!(&text[word_at(text, design + 2)], "Design");
        assert_eq!(previous_word(text, design + 2), design);
        assert_eq!(next_word_end(text, design), design + 6);
        assert_eq!(next_word_start(text, design), design + 7);
        assert_eq!(&text[word_at(text, text.len())], "下周");
        assert_eq!(word_at("a\n\nb", 2), 2..2);
    }

    #[test]
    fn words_cross_line_ends() {
        let text = "one\ntwo";
        assert_eq!(previous_word(text, 4), 3);
        assert_eq!(next_word_end(text, 3), 4);
        assert_eq!(next_word_start(text, 0), 3);
    }

    #[test]
    fn paragraphs() {
        let text = "一二\n三四\n五";
        assert_eq!(paragraph_up(text, 10), 7);
        assert_eq!(paragraph_up(text, 7), 0);
        assert_eq!(paragraph_end(text, 0), 6);
        assert_eq!(paragraph_end(text, 6), 13);
        assert_eq!(paragraph_down(text, 3), 7);
        assert_eq!(paragraph_down(text, text.len()), text.len());
    }

    #[test]
    fn utf16_ranges_round_trip() {
        let text = "a山🎉b";
        assert_eq!(range_from_utf16(text, 1..2), 1..4);
        assert_eq!(range_from_utf16(text, 2..4), 4..8);
        assert_eq!(range_to_utf16(text, 4..8), 2..4);
        assert_eq!(range_from_utf16(text, 3..99), 8..9);
    }
}
