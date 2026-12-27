//! 笔记：每篇一个 `.md` 文件，加上哪些开着、排成什么顺序。不依赖界面，可单独测试。
//!
//! 现在只有内存里的样子，用来固定接口；读写磁盘由后续任务补上。

use std::path::{Path, PathBuf};

/// 本次运行内不变，不写进磁盘。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteId(u64);

/// 列表和搜索结果里的一条。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub id: NoteId,
    pub title: String,
    pub path: PathBuf,
}

/// 磁盘上发生的、界面需要知道的变化。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// 别的程序改了内容，编辑器要换成新的。
    Reloaded(NoteId),
    /// 两边同时改了：磁盘上的版本另存成了一篇，这是它的编号。
    Conflicted { ours: NoteId, theirs: NoteId },
    /// 文件被别的程序删除或移走。
    Vanished(NoteId),
}

#[derive(Clone, Debug)]
struct Note {
    id: NoteId,
    text: String,
    /// 手动取的名字，不再跟着内容变。
    name: Option<String>,
}

pub struct Library {
    dir: PathBuf,
    notes: Vec<Note>,
    tabs: Vec<NoteId>,
    active: NoteId,
    next: u64,
}

impl Library {
    /// `dir` 放笔记，`state` 放标签顺序等状态。一篇都没有时建一篇空的，保证总有当前笔记。
    pub fn open(dir: &Path, _state: &Path) -> Self {
        let id = NoteId(0);
        Self {
            dir: dir.to_owned(),
            notes: vec![Note {
                id,
                text: String::new(),
                name: None,
            }],
            tabs: vec![id],
            active: id,
            next: 1,
        }
    }

    /// 开着的标签，按显示顺序。至少有一个。
    pub fn tabs(&self) -> &[NoteId] {
        &self.tabs
    }

    pub fn active(&self) -> NoteId {
        self.active
    }

    /// 切换到这一篇；没开着就在末尾开一个标签。
    pub fn activate(&mut self, id: NoteId) {
        if !self.tabs.contains(&id) {
            self.tabs.push(id);
        }
        self.active = id;
    }

    /// 收起标签，不删笔记。关掉最后一个时补一篇空的。
    pub fn close(&mut self, id: NoteId) {
        let Some(at) = self.tabs.iter().position(|tab| *tab == id) else {
            return;
        };
        self.tabs.remove(at);
        if self.tabs.is_empty() {
            self.create("");
        } else if self.active == id {
            self.active = self.tabs[at.min(self.tabs.len() - 1)];
        }
    }

    /// 把标签挪到第 `to` 个位置。
    pub fn reorder(&mut self, id: NoteId, to: usize) {
        if let Some(at) = self.tabs.iter().position(|tab| *tab == id) {
            self.tabs.remove(at);
            self.tabs.insert(to.min(self.tabs.len()), id);
        }
    }

    /// 新建并切换过去。
    pub fn create(&mut self, text: &str) -> NoteId {
        let id = NoteId(self.next);
        self.next += 1;
        self.notes.push(Note {
            id,
            text: text.to_owned(),
            name: None,
        });
        self.activate(id);
        id
    }

    pub fn text(&self, id: NoteId) -> &str {
        self.note(id).map_or("", |note| &note.text)
    }

    /// 标签上的名字：手动取的，或第一个 Markdown 标题，或第一行。空笔记返回空字符串。
    pub fn title(&self, id: NoteId) -> String {
        let Some(note) = self.note(id) else {
            return String::new();
        };
        note.name.clone().unwrap_or_else(|| {
            let first = note.text.lines().find(|line| !line.trim().is_empty());
            first
                .unwrap_or("")
                .trim_start_matches('#')
                .trim()
                .to_owned()
        })
    }

    /// 编辑器里的文字变了。只记在内存里，由 [`Self::save`] 写盘。
    pub fn edit(&mut self, id: NoteId, text: String) {
        if let Some(note) = self.notes.iter_mut().find(|note| note.id == id) {
            note.text = text;
        }
    }

    /// 有没有还没写进磁盘的改动。
    pub fn is_dirty(&self) -> bool {
        false
    }

    /// 把改动写进磁盘。
    pub fn save(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    /// 给别的程序用的文件，先存好最新内容再返回路径。
    pub fn file(&mut self, id: NoteId) -> std::io::Result<PathBuf> {
        self.save()?;
        Ok(self.dir.join(format!("{}.md", self.title(id))))
    }

    /// 改名，文件名一起改，之后不再跟着内容变。重名时自动加序号，返回实际用的名字。
    pub fn rename(&mut self, id: NoteId, name: &str) -> std::io::Result<String> {
        if let Some(note) = self.notes.iter_mut().find(|note| note.id == id) {
            note.name = Some(name.to_owned());
        }
        Ok(name.to_owned())
    }

    /// 生成「标题 副本」，排在原来的旁边并切换过去。`suffix` 是「副本」或「copy」。
    pub fn duplicate(&mut self, id: NoteId, suffix: &str) -> std::io::Result<NoteId> {
        let (text, name) = (self.text(id).to_owned(), self.title(id));
        let at = self.tabs.iter().position(|tab| *tab == id);
        let copy = self.create(&text);
        self.reorder(copy, at.map_or(usize::MAX, |at| at + 1));
        self.rename(copy, format!("{name} {suffix}").trim())?;
        Ok(copy)
    }

    /// 移到系统废纸篓。可以用 [`Self::restore`] 撤销最近一次。
    pub fn delete(&mut self, id: NoteId) -> std::io::Result<()> {
        self.close(id);
        self.notes.retain(|note| note.id != id);
        Ok(())
    }

    /// 撤销最近一次删除，放回原来的标签位置。没有可撤销的返回 `None`。
    pub fn restore(&mut self) -> std::io::Result<Option<NoteId>> {
        Ok(None)
    }

    /// 全部笔记，最近改过的在前；`query` 非空时按标题和正文筛选，不分大小写。
    pub fn search(&self, query: &str) -> Vec<Summary> {
        let query = query.to_lowercase();
        self.notes
            .iter()
            .filter(|note| note.text.to_lowercase().contains(&query))
            .map(|note| Summary {
                id: note.id,
                title: self.title(note.id),
                path: self.dir.join(format!("{}.md", self.title(note.id))),
            })
            .collect()
    }

    /// 看看磁盘上有没有被别的程序改过。由界面定时调用，要快。
    pub fn poll(&mut self) -> Vec<Change> {
        Vec::new()
    }

    fn note(&self, id: NoteId) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }
}
