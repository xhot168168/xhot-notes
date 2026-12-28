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

    pub bold: &'static str,
    pub italic: &'static str,
    pub strikethrough: &'static str,
    pub code: &'static str,
    pub link: &'static str,
    pub quote: &'static str,
    pub task: &'static str,
    pub bullets: &'static str,
    pub numbers: &'static str,

    pub saved: &'static str,
    /// 悬停在没存上的原因上时看到的全文，参数是系统给的原因。
    pub not_saved_more: fn(&str) -> String,
    /// 刘海里的短句。
    pub jotted: &'static str,
    pub no_permission: &'static str,
    pub disk_full: &'static str,
    pub read_only: &'static str,
    pub folder_missing: &'static str,

    pub deleted: fn(&str) -> String,
    pub undo: &'static str,
    pub failed: fn(&str) -> String,
    pub conflicted: fn(&str) -> String,
    pub vanished: fn(&str) -> String,

    pub all_notes: &'static str,
    pub search: &'static str,
    pub no_notes: &'static str,
    pub nothing_found: &'static str,
    pub opened: &'static str,
    pub back: &'static str,

    pub settings: &'static str,
    pub language: &'static str,
    pub appearance: &'static str,
    pub follow_system: &'static str,
    pub accent: &'static str,
    pub summon: &'static str,
    pub on_hover: &'static str,
    pub on_click: &'static str,
    pub on_demand: &'static str,
    pub drawn_notch: &'static str,
    pub drawn_notch_more: &'static str,
    pub panel_size: &'static str,
    pub sizes: [&'static str; 3],
    pub display: &'static str,
    pub follow_mouse: &'static str,
    pub hotkey: &'static str,
    pub hotkey_none: &'static str,
    pub hotkey_press: &'static str,
    pub hotkey_weak: &'static str,
    pub hotkey_taken: &'static str,
    pub hotkey_failed: &'static str,
    pub hotkey_clear: &'static str,
    pub folder: &'static str,
    pub folder_more: &'static str,
    pub folder_open: &'static str,
    pub folder_change: &'static str,
    pub folder_default: &'static str,
    pub folder_changed: &'static str,
    pub folder_unusable: fn(&str) -> String,
    /// 启动时设置里的目录用不了，先用了默认的。
    pub folder_fallback: fn(&str) -> String,
    pub save_first: &'static str,
    pub agent: &'static str,
    pub agent_more: &'static str,
    pub agent_copy: &'static str,
    pub agent_copied: &'static str,
    /// 复制给 AI 助手的话，后面接 Skill 全文。
    pub agent_prompt: &'static str,
    pub autostart: &'static str,
    pub autostart_unavailable: &'static str,
    pub autostart_blocked: &'static str,
    pub version: &'static str,

    pub tray_open: &'static str,
    pub new_note: &'static str,
    pub close_tab: &'static str,
    /// 拖动空笔记的标签时，写在卡片上。
    pub no_file: &'static str,

    /// 拖着文件到面板上时的提示。
    pub shelf_drop: &'static str,
    pub shelf_drop_more: &'static str,
    pub shelf_clear: &'static str,
    pub shelf_remove: &'static str,
    pub shelf_missing: &'static str,
    /// 参数是最多放几个、有几个没放进来。
    pub shelf_full: fn(usize, usize) -> String,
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

    bold: "粗体",
    italic: "斜体",
    strikethrough: "删除线",
    code: "行内代码",
    link: "链接",
    quote: "引用",
    task: "待办",
    bullets: "无序列表",
    numbers: "有序列表",

    saved: "已保存",
    not_saved_more: |reason| format!("没存上，内容还在，会自动再试。\n{reason}"),
    jotted: "已记下",
    no_permission: "没有写入权限",
    disk_full: "磁盘满了",
    read_only: "磁盘只读",
    folder_missing: "找不到文件夹",

    deleted: |title| format!("已删除「{title}」"),
    undo: "撤销",
    failed: |reason| format!("没做成：{reason}"),
    conflicted: |title| format!("「{title}」在别处也改过，两份都留着"),
    vanished: |title| format!("「{title}」的文件被移走或删除了"),

    all_notes: "全部笔记",
    search: "搜索标题和正文",
    no_notes: "还没有笔记",
    nothing_found: "没有找到",
    opened: "已打开",
    back: "返回",

    settings: "设置",
    language: "语言",
    appearance: "外观",
    follow_system: "跟随系统",
    accent: "主题",
    summon: "唤起方式",
    on_hover: "悬停",
    on_click: "点击",
    on_demand: "仅托盘和快捷键",
    drawn_notch: "画出刘海",
    drawn_notch_more: "用在没有真刘海的屏幕上",
    panel_size: "面板大小",
    sizes: ["小", "中", "大"],
    display: "显示器",
    follow_mouse: "跟随鼠标",
    hotkey: "快捷键",
    hotkey_none: "点这里设置",
    hotkey_press: "请按下组合键",
    hotkey_weak: if cfg!(target_os = "macos") {
        "要带上 ⌃、⌥ 或 ⌘"
    } else {
        "要带上 Ctrl、Alt 或 Win"
    },
    hotkey_taken: "被别的程序占用了，换一个试试",
    hotkey_failed: "系统不让用这个组合，换一个试试",
    hotkey_clear: "不用快捷键",
    folder: "笔记文件夹",
    folder_more: "更换后从新文件夹读取，原来的文件留在原处",
    folder_open: "打开",
    folder_change: "更换",
    folder_default: "恢复默认",
    folder_changed: "已换到新文件夹，原来的文件没有动",
    folder_unusable: |reason| format!("这个文件夹用不了：{reason}"),
    folder_fallback: |path| format!("读不到「{path}」，先用默认文件夹"),
    save_first: "当前笔记还没存上，先不换文件夹",
    agent: "AI 助手",
    agent_more: "发给 Claude Code、Codex 等，以后说「帮我记一下」就会存到这里。读到的内容会交给你用的 AI 服务",
    agent_copy: "复制提示词",
    agent_copied: "已复制，粘贴给 AI 助手就行",
    agent_prompt: "\
请帮我安装 XHot Notes（刘海笔记）的 Skill。以后我说「帮我记一下」「记到笔记」「记到刘海笔记」，你就直接存到 XHot Notes：

1. 把下面代码块里的全文原样存成 `xhot-notes/SKILL.md`，放进你的全局技能目录。Claude Code 是 `~/.claude/skills/`，Codex、Cursor 和其他助手一般是 `~/.agents/skills/`。目录不存在就新建，已有旧版就替换。
2. 按里面的方法找到笔记文件夹，只列出文件名，确认能读到。不要新建或修改笔记。
3. 告诉我 Skill 存在哪里、找到了几篇笔记。",
    autostart: "开机启动",
    autostart_unavailable: "安装后才能用",
    autostart_blocked: "要在系统设置的「登录项」里允许",
    version: "版本",

    tray_open: "打开",
    new_note: "新建笔记",
    close_tab: "关闭标签",
    no_file: "空笔记，还没有文件",

    shelf_drop: "松手暂存",
    shelf_drop_more: "只记下位置，原文件不动",
    shelf_clear: "清空暂存",
    shelf_remove: "从暂存里拿掉",
    shelf_missing: "找不到原文件了，可能被移走或删除",
    shelf_full: |limit, refused| format!("最多暂存 {limit} 个，有 {refused} 个没放进来"),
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

    bold: "Bold",
    italic: "Italic",
    strikethrough: "Strikethrough",
    code: "Inline code",
    link: "Link",
    quote: "Quote",
    task: "To-do",
    bullets: "Bulleted list",
    numbers: "Numbered list",

    saved: "Saved",
    not_saved_more: |reason| {
        format!("Not saved. Your text is still here and will be retried.\n{reason}")
    },
    jotted: "Saved",
    no_permission: "no permission",
    disk_full: "disk full",
    read_only: "read-only disk",
    folder_missing: "folder missing",

    deleted: |title| format!("Deleted “{title}”"),
    undo: "Undo",
    failed: |reason| format!("That didn’t work: {reason}"),
    conflicted: |title| format!("“{title}” also changed elsewhere. Both copies kept"),
    vanished: |title| format!("The file for “{title}” was moved or deleted"),

    all_notes: "All notes",
    search: "Search titles and text",
    no_notes: "No notes yet",
    nothing_found: "Nothing found",
    opened: "Open",
    back: "Back",

    settings: "Settings",
    language: "Language",
    appearance: "Appearance",
    follow_system: "Match system",
    accent: "Theme",
    summon: "Open with",
    on_hover: "Hover",
    on_click: "Click",
    on_demand: "Tray & shortcut",
    drawn_notch: "Draw a notch",
    drawn_notch_more: "On displays without a real one",
    panel_size: "Panel size",
    sizes: ["S", "M", "L"],
    display: "Display",
    follow_mouse: "Follow mouse",
    hotkey: "Shortcut",
    hotkey_none: "Click to set",
    hotkey_press: "Press the keys",
    hotkey_weak: if cfg!(target_os = "macos") {
        "Include ⌃, ⌥ or ⌘"
    } else {
        "Include Ctrl, Alt or Win"
    },
    hotkey_taken: "Used by another app. Try a different one",
    hotkey_failed: "The system refused it. Try a different one",
    hotkey_clear: "No shortcut",
    folder: "Notes folder",
    folder_more: "Changing it opens another folder. Existing files stay where they are",
    folder_open: "Open",
    folder_change: "Change",
    folder_default: "Use default",
    folder_changed: "Switched folders. Your old files were not moved",
    folder_unusable: |reason| format!("Can’t use that folder: {reason}"),
    folder_fallback: |path| format!("Can’t read “{path}”. Using the default folder for now"),
    save_first: "This note isn’t saved yet, so the folder was not changed",
    agent: "AI assistants",
    agent_more: "Send it to Claude Code or Codex, then just say “note this down”. What they read goes to your AI provider",
    agent_copy: "Copy prompt",
    agent_copied: "Copied. Paste it to your AI assistant",
    agent_prompt: "\
Please install the XHot Notes skill. From then on, when I say “note this down” or “save this to my notes”, save it to XHot Notes:

1. Save the full text in the code block below, unchanged, as `xhot-notes/SKILL.md` in your global skills folder. That is `~/.claude/skills/` for Claude Code, and usually `~/.agents/skills/` for Codex, Cursor and others. Create the folder if it is missing, and replace any older version.
2. Follow it to find my notes folder and list the file names only, to check that you can read it. Do not create or change any notes.
3. Tell me where you saved the skill and how many notes you found.",
    autostart: "Start at login",
    autostart_unavailable: "Available once installed",
    autostart_blocked: "Allow it in System Settings › Login Items",
    version: "Version",

    tray_open: "Open",
    new_note: "New note",
    close_tab: "Close tab",
    no_file: "Empty note, no file yet",

    shelf_drop: "Drop to keep here",
    shelf_drop_more: "Originals stay where they are",
    shelf_clear: "Clear shelf",
    shelf_remove: "Remove from shelf",
    shelf_missing: "The original was moved or deleted",
    shelf_full: |limit, refused| format!("The shelf holds {limit}; {refused} did not fit"),
};

pub fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::Zh => &ZH,
        Lang::En => &EN,
    }
}
