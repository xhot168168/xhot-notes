//! 界面文案。

use xhot_ui::Lang;

pub struct Texts {
    pub quit: &'static str,
    pub edit: &'static str,
    pub cut: &'static str,
    pub copy: &'static str,
    pub paste: &'static str,
    pub select_all: &'static str,
    pub untitled: &'static str,
    pub rename: &'static str,
    pub duplicate: &'static str,
    pub delete: &'static str,
    /// 复制出来的笔记名字后面加的词。
    pub copy_suffix: &'static str,
}

const ZH: Texts = Texts {
    quit: "退出 XHot Notes",
    edit: "编辑",
    cut: "剪切",
    copy: "拷贝",
    paste: "粘贴",
    select_all: "全选",
    untitled: "新笔记",
    rename: "重命名",
    duplicate: "复制 Note",
    delete: "删除 Note",
    copy_suffix: "副本",
};

const EN: Texts = Texts {
    quit: "Quit XHot Notes",
    edit: "Edit",
    cut: "Cut",
    copy: "Copy",
    paste: "Paste",
    select_all: "Select All",
    untitled: "New note",
    rename: "Rename",
    duplicate: "Duplicate Note",
    delete: "Delete Note",
    copy_suffix: "copy",
};

pub fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::Zh => &ZH,
        Lang::En => &EN,
    }
}
