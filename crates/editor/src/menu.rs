//! 输入 `/` 弹出的插入菜单：有哪些项、怎么筛、什么时候开。怎么画在 `view.rs`。

use gpui::ScrollHandle;
use xhot_ui::Lang;

use crate::Command;
use crate::buffer::Selection;
use crate::commands;
use crate::markdown::parse;
use crate::movement::line_start;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Run(Command),
    Today,
    Now,
}

pub struct Item {
    zh: &'static str,
    en: &'static str,
    /// 另外能搜到它的词，包括拼音和拼音首字母，不用切出中文输入法。
    keywords: &'static str,
    pub action: Action,
}

impl Item {
    pub fn name(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Zh => self.zh,
            Lang::En => self.en,
        }
    }
}

const fn item(zh: &'static str, en: &'static str, keywords: &'static str, action: Action) -> Item {
    Item {
        zh,
        en,
        keywords,
        action,
    }
}

pub const ITEMS: [Item; 12] = [
    item(
        "标题 1",
        "Heading 1",
        "h1 title biaoti1 bt1",
        Action::Run(Command::Heading(1)),
    ),
    item(
        "标题 2",
        "Heading 2",
        "h2 title biaoti2 bt2",
        Action::Run(Command::Heading(2)),
    ),
    item(
        "标题 3",
        "Heading 3",
        "h3 title biaoti3 bt3",
        Action::Run(Command::Heading(3)),
    ),
    item(
        "待办",
        "To-do",
        "todo task check 任务 daiban db renwu rw",
        Action::Run(Command::TaskList),
    ),
    item(
        "无序列表",
        "Bulleted list",
        "ul list wuxuliebiao wxlb liebiao lb",
        Action::Run(Command::BulletList),
    ),
    item(
        "有序列表",
        "Numbered list",
        "ol list youxuliebiao yxlb liebiao lb",
        Action::Run(Command::NumberedList),
    ),
    item("引用", "Quote", "yinyong yy", Action::Run(Command::Quote)),
    item(
        "代码块",
        "Code block",
        "daimakuai dmk",
        Action::Run(Command::CodeBlock),
    ),
    item(
        "分隔线",
        "Divider",
        "hr line 分割线 fengexian fgx",
        Action::Run(Command::Divider),
    ),
    item(
        "今天",
        "Today",
        "date 日期 jintian jt riqi rq",
        Action::Today,
    ),
    item(
        "现在时间",
        "Current time",
        "time now 时间 xianzaishijian xzsj shijian sj",
        Action::Now,
    ),
    item(
        "链接",
        "Link",
        "url 网址 lianjie lj wangzhi wz",
        Action::Run(Command::Link),
    ),
];

/// 按输入的字筛选，开头就对上的排前面。
pub fn filter(query: &str) -> Vec<usize> {
    // 组字中的拼音带空格或撇号。
    let query: String = query
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '\''))
        .flat_map(char::to_lowercase)
        .collect();
    let squeeze = |name: &str| name.to_lowercase().replace([' ', '-'], "");
    let mut found: Vec<(bool, usize)> = ITEMS
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            let names = [squeeze(item.zh), squeeze(item.en)];
            let starts = names.iter().any(|name| name.starts_with(&query))
                || item
                    .keywords
                    .split(' ')
                    .any(|word| word.starts_with(&query));
            let inside = names.iter().any(|name| name.contains(&query));
            (starts || inside).then_some((!starts, i))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, i)| i).collect()
}

pub struct Menu {
    /// 斜杠的位置。
    slash: usize,
    /// 筛出来的项，`ITEMS` 的下标。
    pub matches: Vec<usize>,
    pub selected: usize,
    pub scroll: ScrollHandle,
}

impl Menu {
    /// 刚输入完一个字，看看该不该弹出。
    ///
    /// macOS 的中文输入法按 `/` 出的是「、」，也算。
    pub fn open(text: &str, head: usize, typed: &str) -> Option<Self> {
        if !matches!(typed, "/" | "、") {
            return None;
        }
        let slash = head.checked_sub(typed.len())?;
        let start = line_start(text, slash);
        let line = parse(&text[..head]).pop()?;
        let fresh =
            slash == start + line.content || text[start..slash].ends_with(char::is_whitespace);
        (fresh && !line.block.is_verbatim()).then(|| Self {
            slash,
            matches: filter(""),
            selected: 0,
            scroll: ScrollHandle::new(),
        })
    }

    /// 文字或光标变了。返回菜单要不要继续开着。
    pub fn update(&mut self, text: &str, selection: Selection, composing: bool) -> bool {
        let typed = text
            .get(self.slash..selection.head)
            .and_then(|typed| typed.strip_prefix(['/', '、']));
        let Some(query) = typed else { return false };
        if !selection.is_empty() && !composing {
            return false;
        }
        if composing {
            // 拼音没写完时筛不到是正常的，先留着上一次的结果。
            let matches = filter(query);
            if !matches.is_empty() {
                self.set(matches);
            }
            return !query.contains('\n');
        }
        if query.contains(char::is_whitespace) {
            return false;
        }
        self.set(filter(query));
        !self.matches.is_empty()
    }

    fn set(&mut self, matches: Vec<usize>) {
        if self.matches != matches {
            self.matches = matches;
            self.selected = 0;
            self.scroll.scroll_to_item(0);
        }
    }

    pub fn step(&mut self, by: isize) {
        let count = self.matches.len() as isize;
        self.selected = (self.selected as isize + by).rem_euclid(count) as usize;
        self.scroll.scroll_to_item(self.selected);
    }

    /// 去掉输入的斜杠和筛选词，换成选中的内容。
    pub fn choose(&self, text: &str, head: usize) -> (String, Selection) {
        let mut out = text.to_owned();
        out.replace_range(self.slash..head, "");
        let at = Selection::at(self.slash);
        let stamp = |format| jiff::Zoned::now().strftime(format).to_string();
        let insert = match ITEMS[self.matches[self.selected]].action {
            Action::Run(command) => {
                return commands::run(command, &out, at).unwrap_or((out, at));
            }
            Action::Today => stamp("%Y-%m-%d"),
            Action::Now => stamp("%H:%M"),
        };
        out.insert_str(self.slash, &insert);
        (out, Selection::at(self.slash + insert.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(query: &str) -> Vec<&'static str> {
        filter(query).into_iter().map(|i| ITEMS[i].zh).collect()
    }

    #[test]
    fn filtering_in_both_languages() {
        assert_eq!(names("").len(), ITEMS.len());
        assert_eq!(names("标题"), ["标题 1", "标题 2", "标题 3"]);
        assert_eq!(names("标题2"), ["标题 2"]);
        assert_eq!(names("H2"), ["标题 2"]);
        assert_eq!(names("todo"), ["待办"]);
        assert_eq!(names("to-do"), ["待办"]);
        assert_eq!(names("列表"), ["无序列表", "有序列表"]);
        assert_eq!(names("code"), ["代码块"]);
        assert_eq!(names("jin'tian"), ["今天"]);
        assert_eq!(names("biao ti"), ["标题 1", "标题 2", "标题 3"]);
        assert_eq!(names("没有这个"), Vec::<&str>::new());
    }

    #[test]
    fn opens_only_at_a_fresh_spot() {
        let opens = |text: &str| Menu::open(text, text.len(), "/").is_some();
        assert!(opens("/"));
        assert!(opens("第一行\n/"));
        assert!(opens("- [ ] /"));
        assert!(opens("写 /"));
        assert!(!opens("写/"));
        assert!(!opens("https:/"));
        assert!(!opens("```\n/"));
        assert!(Menu::open("、", 3, "、").is_some());
        assert!(Menu::open("写、", 6, "、").is_none());
    }

    #[test]
    fn stays_open_while_the_query_matches() {
        let mut menu = Menu::open("写 /", 5, "/").unwrap();
        let mut update = |text: &str, composing| {
            let open = menu.update(text, Selection::at(text.len()), composing);
            (open, menu.matches.len())
        };
        assert!(update("写 /h", false).0);
        assert_eq!(update("写 /h1", false), (true, 1));
        assert_eq!(update("写 /h1zz", true), (true, 1), "组字时不关");
        assert!(!update("写 /h1zz", false).0);
        assert!(!update("写 / 4", false).0);
        assert!(!update("写 ", false).0);
    }

    #[test]
    fn choosing_replaces_the_query() {
        let mut menu = Menu::open("/", 1, "/").unwrap();
        menu.update("/h2", Selection::at(3), false);
        assert_eq!(menu.choose("/h2", 3), ("## ".to_owned(), Selection::at(3)));
        menu.update("/today", Selection::at(6), false);
        let (text, selection) = menu.choose("/today", 6);
        assert_eq!(text.len(), 10);
        assert_eq!(selection, Selection::at(10));
        menu.step(-1);
        assert_eq!(menu.selected, menu.matches.len() - 1, "从头往上绕到末尾");
    }
}
