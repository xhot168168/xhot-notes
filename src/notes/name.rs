//! 标题怎么取，标题怎么变成两个系统都认的文件名。

use unicode_segmentation::UnicodeSegmentation as _;

/// 文件名（不含 `.md`）最多多少字节。系统上限约 255，留出余量给 Windows 的整条路径。
const STEM_BYTES: usize = 120;
/// 标题最多多少个字。第一行可能是一整段，标签和列表都用不上那么长。
const TITLE_CHARS: usize = 200;
/// 有内容但取不出名字时用，比如只写了一个 `#`。
const UNNAMED: &str = "Untitled";

/// 第一个 Markdown 标题，没有就取第一行有字的。
pub fn title_of(text: &str) -> String {
    let mut first = None;
    let mut fence = None;
    for line in text.lines() {
        let trimmed = line.trim();
        // 代码块里的 `# 注释` 不是标题。
        match fence {
            Some(mark) if trimmed.starts_with(mark) => {
                fence = None;
                continue;
            }
            None if trimmed.starts_with("```") || trimmed.starts_with("~~~") => {
                fence = Some(&trimmed[..3]);
                continue;
            }
            None => {
                if let Some(heading) = heading(line) {
                    let heading = plain(heading);
                    if !heading.is_empty() {
                        return shorten(&heading);
                    }
                    continue;
                }
            }
            Some(_) => {}
        }
        if first.is_none() {
            first = Some(plain(unmark(trimmed))).filter(|line| !line.is_empty());
        }
    }
    shorten(&first.unwrap_or_default())
}

fn heading(line: &str) -> Option<&str> {
    let body = line.trim_start_matches(' ');
    let rest = body.trim_start_matches('#');
    let level = body.len() - rest.len();
    let is_heading = line.len() - body.len() <= 3
        && (1..=6).contains(&level)
        && (rest.is_empty() || rest.starts_with([' ', '\t']));
    if !is_heading {
        return None;
    }
    let rest = rest.trim();
    // `# 标题 ##` 结尾的井号是装饰；`C#` 的不是。
    let bare = rest.trim_end_matches('#');
    Some(if bare.is_empty() || bare.ends_with([' ', '\t']) {
        bare.trim()
    } else {
        rest
    })
}

/// 去掉行首的引用、列表和待办符号；整行都是分割线的当作没字。
fn unmark(line: &str) -> &str {
    if line.chars().all(|c| matches!(c, '-' | '*' | '_' | ' ')) {
        return "";
    }
    let mut line = line;
    for mark in ["> ", "- ", "* ", "+ ", "[ ] ", "[x] ", "[X] "] {
        line = line.strip_prefix(mark).unwrap_or(line).trim_start();
    }
    line
}

/// 去掉粗体、删除线和行内代码的符号。
fn plain(text: &str) -> String {
    let text = text.replace("**", "").replace("~~", "").replace('`', "");
    text.trim().to_owned()
}

fn shorten(title: &str) -> String {
    title.graphemes(true).take(TITLE_CHARS).collect()
}

/// 把标题变成合法的文件名（不含 `.md`）。什么都不剩时返回空字符串。
pub fn stem_of(title: &str) -> String {
    let legal: String = title
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            // 换行类、改变文字方向的字符看不见，会让人认错文件名。
            '\u{2028}' | '\u{2029}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' => ' ',
            '\u{2066}'..='\u{2069}' | '\u{feff}' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let words: Vec<_> = legal.split_whitespace().collect();
    // 点开头的文件在 macOS 上是隐藏的。
    let stem = words.join(" ");
    let stem = stem.trim_start_matches(['.', ' ']);
    let stem = if is_reserved(stem) {
        format!("_{stem}")
    } else {
        stem.to_owned()
    };
    cut(&stem, STEM_BYTES).to_owned()
}

/// 给文件起名用，一定不为空。
pub fn stem_or_unnamed(title: &str) -> String {
    let stem = stem_of(title);
    if stem.is_empty() {
        UNNAMED.to_owned()
    } else {
        stem
    }
}

/// Windows 不许用的设备名，后面跟扩展名也不行。
fn is_reserved(stem: &str) -> bool {
    let device = stem.split('.').next().unwrap_or("").trim_end();
    let device = device.to_uppercase();
    if matches!(
        &*device,
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let port = device
        .strip_prefix("COM")
        .or_else(|| device.strip_prefix("LPT"));
    let mut rest = port.unwrap_or("").chars();
    let digit = rest.next();
    rest.next().is_none()
        && digit.is_some_and(|c| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
}

/// 截到不超过 `bytes` 字节，不切坏字和 emoji，也不留下结尾的点和空格。
fn cut(stem: &str, bytes: usize) -> &str {
    let end = stem
        .grapheme_indices(true)
        .map(|(at, grapheme)| at + grapheme.len())
        .take_while(|end| *end <= bytes)
        .last()
        .unwrap_or(0);
    stem[..end].trim_end_matches(['.', ' '])
}

/// 第 `n` 个重名的：「标题」「标题 2」「标题 3」……
pub fn numbered(stem: &str, n: usize) -> String {
    if n < 2 {
        return stem.to_owned();
    }
    let number = format!(" {n}");
    format!("{}{number}", cut(stem, STEM_BYTES - number.len()))
}

/// 「标题 副本」。已经是副本的不再叠加，交给序号去区分。
pub fn copy_of(title: &str, suffix: &str) -> String {
    let stem = stem_of(title);
    let suffix = stem_of(suffix);
    let bare = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    let bare = if bare.len() < stem.len() {
        bare.trim_end()
    } else {
        &stem
    };
    if !suffix.is_empty() && bare.ends_with(&format!(" {suffix}")) {
        return bare.to_owned();
    }
    // 留出序号的位置，免得以后加序号时把「副本」截掉。
    let room = STEM_BYTES.saturating_sub(suffix.len() + 8);
    stem_or_unnamed(&format!("{} {suffix}", cut(&stem, room)))
}

/// 文件名是不是由标题来的（含加了序号的）。不是就说明有人特意取过名字。
pub fn follows(stem: &str, title: &str) -> bool {
    let base = stem_or_unnamed(title);
    let number = stem.rsplit_once(' ').and_then(|(_, n)| n.parse().ok());
    stem == base || number.is_some_and(|n: usize| n >= 2 && numbered(&base, n) == stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_prefers_the_first_heading() {
        for (text, title) in [
            ("", ""),
            ("  \n\n", ""),
            ("买菜\n鸡蛋", "买菜"),
            ("前言\n\n## 计划 ##\n# 别的", "计划"),
            ("#标签 不是标题", "#标签 不是标题"),
            ("# 学 C#", "学 C#"),
            ("#\n正文", "正文"),
            ("#", ""),
            ("---\n正文", "正文"),
            ("```sh\n# 注释\n```\n# 真标题", "真标题"),
            ("```\ncode\n```", "code"),
            ("    # 缩进四格是代码", "# 缩进四格是代码"),
            ("- [ ] 买**牛奶**", "买牛奶"),
            ("> 引用", "引用"),
            ("# **重点** `code`", "重点 code"),
        ] {
            assert_eq!(title_of(text), title, "{text:?}");
        }
        assert_eq!(title_of(&"长".repeat(9999)).chars().count(), TITLE_CHARS);
    }

    #[test]
    fn stems_are_legal_on_both_systems() {
        for (title, stem) in [
            ("a/b\\c:d*e?f\"g<h>i|j", "a b c d e f g h i j"),
            ("2026/12/27: 例会", "2026 12 27 例会"),
            ("a\tb\u{0}c\u{7f}d", "a b c d"),
            ("结尾... ", "结尾"),
            (" . .隐藏", "隐藏"),
            ("CON", "_CON"),
            ("con.txt", "_con.txt"),
            ("Aux .x", "_Aux .x"),
            ("com1", "_com1"),
            ("LPT²", "_LPT²"),
            ("COM10", "COM10"),
            ("console", "console"),
            ("???", ""),
            ("txt\u{202e}dm.exe", "txt dm.exe"),
            ("👨‍👩‍👧 家", "👨‍👩‍👧 家"),
        ] {
            assert_eq!(stem_of(title), stem, "{title:?}");
        }
        assert_eq!(stem_or_unnamed("???"), UNNAMED);
    }

    #[test]
    fn long_stems_are_cut_between_characters() {
        let family = "👨‍👩‍👧";
        for unit in ["长", family, "a", "é", ". ", "字."] {
            let stem = stem_of(&format!("x{}", unit.repeat(200)));
            assert!(stem.len() <= STEM_BYTES);
            assert!(!stem.ends_with(['.', ' ']));
            for n in [2, 10, 12345] {
                let name = numbered(&stem, n);
                assert!(name.len() <= STEM_BYTES);
                assert!(name.ends_with(&format!(" {n}")));
            }
        }
        let families = stem_of(&family.repeat(20));
        assert_eq!(families.len() % family.len(), 0, "emoji 不能被切开");
    }

    #[test]
    fn copies_do_not_pile_up() {
        assert_eq!(copy_of("标题", "副本"), "标题 副本");
        assert_eq!(copy_of("标题 副本", "副本"), "标题 副本");
        assert_eq!(copy_of("标题 副本 2", "副本"), "标题 副本");
        assert_eq!(copy_of("2026", "copy"), "2026 copy");
        assert_eq!(copy_of("", "副本"), "副本");
        let long = copy_of(&"长".repeat(200), "副本");
        assert!(numbered(&long, 99).ends_with(" 副本 99"));
    }

    #[test]
    fn tells_derived_names_from_chosen_ones() {
        assert!(follows("计划", "计划"));
        assert!(follows("计划 2", "计划"));
        assert!(!follows("计划 1", "计划"));
        assert!(!follows("会议", "计划"));
        assert!(follows("a b", "a/b"));
        assert!(follows("Untitled", ""));
    }
}
