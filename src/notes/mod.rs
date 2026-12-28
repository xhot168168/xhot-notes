//! 笔记：每篇一个 `.md` 文件，加上哪些开着、排成什么顺序。不依赖界面，可单独测试。
//!
//! 文件里只有 Markdown 原文。两条底线：没确认过内容的文件绝不覆盖；写盘失败时内存里的内容不丢。

mod disk;
mod name;
mod state;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use disk::{Format, Found, Loaded, Stamp};
use state::{Record, State};

/// 本次运行内不变，不写进磁盘。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteId(u64);

impl NoteId {
    /// 给界面元素当编号用。
    pub fn number(self) -> u64 {
        self.0
    }
}

/// 列表和搜索结果里的一条。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub id: NoteId,
    pub title: String,
    pub path: PathBuf,
    /// 搜到的那一行里命中处的前后文；没有搜索词、或只有标题命中时是正文开头。
    pub excerpt: String,
    pub modified: SystemTime,
}

/// AI 助手存完东西，在笔记目录里用这个文件告诉我们，一行一个，看过就删：
/// 笔记的文件名是要打开它，别处文件的完整路径是要放上暂存架。
/// 放在笔记目录里，它不用再要一次别处的写权限。写法也在 `skills/xhot-notes/SKILL.md` 里。
const WANTED: &str = ".xhot-open";

/// 磁盘上发生的、界面需要知道的变化。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// 别的程序改了内容，编辑器要换成新的。
    Reloaded(NoteId),
    /// 两边同时改了：磁盘上的版本另存成了一篇，这是它的编号。
    Conflicted { ours: NoteId, theirs: NoteId },
    /// 文件被别的程序删除或移走。
    Vanished(NoteId),
    /// 别的程序想让人看到这一篇。
    Wanted(NoteId),
    /// 别的程序想把这个文件放上暂存架。
    Shelve(PathBuf),
}

/// 把文件丢进废纸篓的办法。测试换成别的，不碰用户真正的废纸篓。
type Discard = Box<dyn FnMut(&Path) -> io::Result<()>>;

#[derive(Clone, Debug)]
struct Note {
    id: NoteId,
    text: String,
    /// 从内容取的标题。每次绘制都要用，存着免得反复算。
    heading: String,
    /// 手动取的名字，不再跟着内容变。和文件名一致。
    name: Option<String>,
    /// 目录里的文件名；空笔记和还没存过的没有。
    file: Option<String>,
    /// 上次读到或写下的文件是什么样；`None` 表示下次检查时要重读。
    stamp: Option<Stamp>,
    format: Format,
    /// 现在的内容，和磁盘上那份内容的指纹。
    digest: u64,
    saved: u64,
    modified: SystemTime,
    /// 内容变过，文件名可能要跟着变。
    rename_due: bool,
    /// 上次检查时文件不在。有的程序保存时先删后建，隔一次再确认。
    missing: bool,
}

impl Note {
    fn new(id: NoteId, text: String) -> Self {
        Self {
            id,
            heading: name::title_of(&text),
            digest: disk::digest(&text),
            saved: 0,
            text,
            name: None,
            file: None,
            stamp: None,
            format: Format::default(),
            modified: SystemTime::now(),
            rename_due: false,
            missing: false,
        }
    }

    fn loaded(id: NoteId, file: String, loaded: Loaded) -> Self {
        let mut note = Self::new(id, String::new());
        note.file = Some(file);
        note.accept(loaded);
        note
    }

    /// 换成磁盘上的内容。
    fn accept(&mut self, loaded: Loaded) {
        self.set_text(loaded.text);
        self.saved = self.digest;
        self.format = loaded.format;
        self.modified = loaded.stamp.modified;
        self.stamp = Some(loaded.stamp);
    }

    fn set_text(&mut self, text: String) {
        self.digest = disk::digest(&text);
        self.heading = name::title_of(&text);
        self.text = text;
    }

    fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    fn is_dirty(&self) -> bool {
        match self.file {
            Some(_) => self.digest != self.saved,
            None => !self.is_blank(),
        }
    }

    /// 内容存好了但文件名没改成，也算没做完。
    fn is_misnamed(&self) -> bool {
        let stem = self.file.as_deref().and_then(disk::stem);
        self.rename_due
            && self.name.is_none()
            && stem.is_some_and(|stem| !name::follows(stem, &self.heading))
    }

    fn title(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.heading)
    }

    /// 文件应该叫什么，不含序号。
    fn stem(&self) -> String {
        name::stem_or_unnamed(self.title())
    }

    /// 文件名不是从标题来的，说明有人特意取过名字，以后就不去改它。
    fn infer_name(&mut self) {
        let stem = self.file.as_deref().and_then(disk::stem);
        self.name = stem
            .filter(|stem| !name::follows(stem, &self.heading))
            .map(str::to_owned);
    }
}

/// 最近一次删除，撤销时用。
struct Deleted {
    note: Note,
    tab: Option<usize>,
    /// 删掉最后一个标签时补的空笔记，撤销后就用不上了。
    filler: Option<NoteId>,
}

pub struct Library {
    dir: PathBuf,
    state_dir: PathBuf,
    notes: Vec<Note>,
    tabs: Vec<NoteId>,
    active: NoteId,
    next: u64,
    discard: Discard,
    deleted: Option<Deleted>,
    /// 读不懂的文件，没变就不再读。
    skipped: HashMap<String, Stamp>,
    /// 保存途中发现的变化，等下一次 [`Self::poll`] 交给界面。
    changes: Vec<Change>,
    /// 已经写进磁盘的标签状态，没变就不写。
    remembered: Option<State>,
    /// 打开时读不到笔记目录（比如移动硬盘没插）。这时记下的标签是空的，不能拿去盖掉原来的。
    offline: bool,
}

impl Library {
    /// `dir` 放笔记，`state` 放标签顺序等状态。一篇都没有时建一篇空的，保证总有当前笔记。
    pub fn open(dir: &Path, state: &Path) -> Self {
        Self::open_with(dir, state, Box::new(discard))
    }

    fn open_with(dir: &Path, state_dir: &Path, discard: Discard) -> Self {
        let mut library = Self {
            dir: dir.to_owned(),
            state_dir: state_dir.to_owned(),
            notes: Vec::new(),
            tabs: Vec::new(),
            active: NoteId(0),
            next: 0,
            discard,
            deleted: None,
            skipped: HashMap::new(),
            changes: Vec::new(),
            remembered: None,
            offline: false,
        };
        let scan = std::fs::create_dir_all(dir).and_then(|()| disk::scan(dir));
        match scan {
            Ok(scan) => {
                disk::clean(dir);
                library.load(&scan, &State::load(state_dir, dir));
            }
            Err(error) => {
                eprintln!("读不到笔记目录：{error}");
                library.offline = true;
            }
        }
        if library.tabs.is_empty() {
            let latest = library.notes.iter().max_by_key(|note| note.modified);
            match latest.map(|note| note.id) {
                Some(id) => library.activate(id),
                None => _ = library.create(""),
            }
        }
        library
    }

    fn load(&mut self, scan: &[(String, Stamp)], state: &State) {
        let present: HashSet<&str> = scan.iter().map(|(file, _)| &**file).collect();
        // 没运行时被改了名的，按文件编号找回原来的记录。
        let moved: HashMap<u64, &String> = state
            .notes
            .iter()
            .filter(|(file, _)| !present.contains(&***file))
            .map(|(file, record)| (record.key, file))
            .collect();
        let mut ids = HashMap::new();
        for (file, stamp) in scan {
            let Some(id) = self.add(file, *stamp) else {
                continue;
            };
            if let Some(record) = state.notes.get(file) {
                let stem = disk::stem(file).map(str::to_owned);
                if let Some(note) = self.notes.last_mut() {
                    note.name = stem.filter(|_| record.pinned);
                }
                ids.insert(file, id);
            } else if let Some(old) = moved.get(&stamp.key) {
                ids.insert(old, id);
            }
        }
        for file in &state.tabs {
            if let Some(id) = ids.get(file)
                && !self.tabs.contains(id)
            {
                self.tabs.push(*id);
            }
        }
        if let Some(first) = self.tabs.first() {
            let active = state.active.as_ref().and_then(|file| ids.get(file));
            self.active = *active.filter(|id| self.tabs.contains(id)).unwrap_or(first);
            self.remember();
        }
    }

    /// 读进一个还不认识的文件。读不懂的跳过，不改动。
    fn add(&mut self, file: &str, stamp: Stamp) -> Option<NoteId> {
        match disk::read(&self.dir.join(file)) {
            Ok(Found::Text(loaded)) => Some(self.add_loaded(file, loaded)),
            Ok(Found::Foreign) => {
                self.skipped.insert(file.to_owned(), stamp);
                None
            }
            // 被占用或刚好没了，下次检查再试。
            Ok(Found::Missing) | Err(_) => None,
        }
    }

    fn add_loaded(&mut self, file: &str, loaded: Loaded) -> NoteId {
        let id = self.new_id();
        let mut note = Note::loaded(id, file.to_owned(), loaded);
        note.infer_name();
        self.notes.push(note);
        id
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
        if self.position(id).is_none() {
            return;
        }
        if !self.tabs.contains(&id) {
            self.tabs.push(id);
        }
        self.active = id;
        self.remember();
    }

    /// 收起标签，不删笔记。关掉最后一个时补一篇空的。
    pub fn close(&mut self, id: NoteId) {
        if !self.tabs.contains(&id) {
            return;
        }
        // 存不下就留在内存里，由下一次 `save` 再试并报告。
        if let Some(at) = self.position(id) {
            let _ = self.save_note(at);
        }
        self.drop_tab(id);
        // 空笔记关掉就没了，不然「全部笔记」里会攒下一堆空的。
        self.notes
            .retain(|note| note.id != id || note.file.is_some() || !note.is_blank());
        self.remember();
    }

    /// 去掉标签，返回它原来的位置，和为了保证至少有一个标签而补的空笔记。
    fn drop_tab(&mut self, id: NoteId) -> (Option<usize>, Option<NoteId>) {
        let Some(at) = self.tabs.iter().position(|tab| *tab == id) else {
            return (None, None);
        };
        self.tabs.remove(at);
        let mut filler = None;
        if self.tabs.is_empty() {
            filler = Some(self.create(""));
        } else if self.active == id {
            self.active = self.tabs[at.min(self.tabs.len() - 1)];
        }
        (Some(at), filler)
    }

    /// 把标签挪到第 `to` 个位置。
    pub fn reorder(&mut self, id: NoteId, to: usize) {
        if let Some(at) = self.tabs.iter().position(|tab| *tab == id) {
            self.tabs.remove(at);
            self.tabs.insert(to.min(self.tabs.len()), id);
            self.remember();
        }
    }

    /// 排成第一个标签，没开着就打开。`show` 表示同时切换过去。
    pub fn bring_first(&mut self, id: NoteId, show: bool) {
        if self.position(id).is_none() {
            return;
        }
        self.tabs.retain(|tab| *tab != id);
        self.tabs.insert(0, id);
        if show {
            self.active = id;
        }
        self.remember();
    }

    /// 新建并切换过去。
    pub fn create(&mut self, text: &str) -> NoteId {
        let id = self.new_id();
        self.notes.push(Note::new(id, disk::unify(text)));
        self.activate(id);
        id
    }

    pub fn text(&self, id: NoteId) -> &str {
        self.note(id).map_or("", |note| &note.text)
    }

    /// 标签上的名字：手动取的，或第一个 Markdown 标题，或第一行。空笔记返回空字符串。
    pub fn title(&self, id: NoteId) -> String {
        self.note(id).map_or("", Note::title).to_owned()
    }

    /// 编辑器里的文字变了。只记在内存里，由 [`Self::save`] 写盘。
    pub fn edit(&mut self, id: NoteId, text: String) {
        let Some(at) = self.position(id) else { return };
        let note = &mut self.notes[at];
        let text = if text.contains('\r') {
            disk::unify(&text)
        } else {
            text
        };
        if text != note.text {
            note.set_text(text);
            note.modified = SystemTime::now();
            note.rename_due = true;
        }
    }

    /// 有没有还没写进磁盘的改动。
    pub fn is_dirty(&self) -> bool {
        self.notes
            .iter()
            .any(|note| note.is_dirty() || note.is_misnamed())
    }

    /// 有没有还没写进磁盘的文字；只差改文件名的不算。
    pub fn has_new_text(&self) -> bool {
        self.notes.iter().any(Note::is_dirty)
    }

    /// 把改动写进磁盘。某一篇失败不耽误其他的；失败的留在内存里，下次再试。
    pub fn save(&mut self) -> io::Result<()> {
        let mut result = Ok(());
        for at in 0..self.notes.len() {
            let saved = self.save_note(at);
            result = result.and(saved);
        }
        self.remember();
        result
    }

    /// 给别的程序用的文件，先存好最新内容再返回路径。空笔记没有文件，返回错误。
    pub fn file(&mut self, id: NoteId) -> io::Result<PathBuf> {
        let at = self.position(id).ok_or(ErrorKind::NotFound)?;
        self.notes[at].rename_due = true;
        self.detach_if_gone(at)?;
        self.save_note(at)?;
        self.remember();
        let file = self.notes[at].file.as_ref().ok_or(ErrorKind::NotFound)?;
        Ok(self.dir.join(file))
    }

    /// 改名，文件名一起改，之后不再跟着内容变。重名时自动加序号，返回实际用的名字。
    /// 名字留空表示恢复成跟着内容变。
    pub fn rename(&mut self, id: NoteId, name: &str) -> io::Result<String> {
        let at = self.position(id).ok_or(ErrorKind::NotFound)?;
        // 先把内容存稳，再动文件名。
        self.detach_if_gone(at)?;
        self.save_content(at)?;
        let stem = name::stem_of(name);
        if stem.is_empty() {
            self.notes[at].name = None;
            self.notes[at].rename_due = true;
            self.follow_title(at)?;
        } else if self.notes[at].file.is_some() {
            self.rename_file(at, &stem)?;
            let file = self.notes[at].file.as_deref();
            self.notes[at].name = file.and_then(disk::stem).map(str::to_owned);
        } else {
            let taken = self.taken(id);
            let free = (1..).map(|n| name::numbered(&stem, n));
            self.notes[at].name = { free }.find(|stem| !taken.contains(&stem.to_lowercase()));
        }
        self.remember();
        Ok(self.title(id))
    }

    /// 生成「标题 副本」，排在原来的旁边并切换过去。`suffix` 是「副本」或「copy」。
    pub fn duplicate(&mut self, id: NoteId, suffix: &str) -> io::Result<NoteId> {
        let source = self.note(id).ok_or(ErrorKind::NotFound)?;
        let mut copy = Note::new(NoteId(self.next), source.text.clone());
        copy.name = Some(name::copy_of(source.title(), suffix));
        copy.format = source.format;
        let copy_id = self.new_id();
        self.notes.push(copy);
        if let Err(error) = self.save_note(self.notes.len() - 1) {
            // 原来那篇还在，留一个存不下的副本只会让人困惑。
            self.notes.pop();
            return Err(error);
        }
        let tab = self.tabs.iter().position(|tab| *tab == id);
        self.tabs
            .insert(tab.map_or(self.tabs.len(), |tab| tab + 1), copy_id);
        self.activate(copy_id);
        Ok(copy_id)
    }

    /// 移到系统废纸篓。可以用 [`Self::restore`] 撤销最近一次。
    pub fn delete(&mut self, id: NoteId) -> io::Result<()> {
        let at = self.position(id).ok_or(ErrorKind::NotFound)?;
        // 先保存，废纸篓里才是最新的内容。
        self.save_note(at)?;
        let mut latest = None;
        if let Some(file) = &self.notes[at].file {
            let path = self.dir.join(file);
            let found = disk::read(&path)?;
            if !matches!(found, Found::Missing) {
                (self.discard)(&path)?;
            }
            if let Found::Text(loaded) = found {
                latest = Some(loaded);
            }
        }
        let (tab, filler) = self.drop_tab(id);
        let mut note = self.notes.remove(at);
        if let Some(loaded) = latest {
            // 别的程序可能刚改过，撤销时要还原的是被丢掉的那一份。
            note.accept(loaded);
        }
        self.deleted = Some(Deleted { note, tab, filler });
        self.remember();
        Ok(())
    }

    /// 撤销最近一次删除，放回原来的标签位置。没有可撤销的返回 `None`。
    ///
    /// 内容是重新写出来的：macOS 不提供从废纸篓取回的接口，那里会多留一份。
    pub fn restore(&mut self) -> io::Result<Option<NoteId>> {
        let Some(deleted) = &self.deleted else {
            return Ok(None);
        };
        let mut note = deleted.note.clone();
        let id = note.id;
        note.file = None;
        note.stamp = None;
        self.notes.push(note);
        if let Err(error) = self.save_note(self.notes.len() - 1) {
            // `deleted` 还留着，可以再撤销一次。
            self.notes.pop();
            return Err(error);
        }
        let deleted = self.deleted.take();
        let (tab, filler) = deleted.map_or((None, None), |it| (it.tab, it.filler));
        if let Some(tab) = tab {
            self.tabs.insert(tab.min(self.tabs.len()), id);
            self.active = id;
        }
        if let Some(filler) = filler
            && self
                .note(filler)
                .is_some_and(|note| note.is_blank() && note.file.is_none())
        {
            self.tabs.retain(|tab| *tab != filler);
            self.notes.retain(|note| note.id != filler);
        }
        self.remember();
        Ok(Some(id))
    }

    /// 全部笔记，最近改过的在前；`query` 非空时按标题和正文筛选，不分大小写，标题命中的在前。
    pub fn search(&self, query: &str) -> Vec<Summary> {
        let query = query.trim().to_lowercase();
        let mut found: Vec<_> = self
            .notes
            .iter()
            .filter(|note| note.file.is_some() || !note.is_blank())
            .filter_map(|note| {
                let in_title = note.title().to_lowercase().contains(&query);
                (in_title || contains(&note.text, &query)).then_some((in_title, note))
            })
            .collect();
        found.sort_by_key(|(in_title, note)| std::cmp::Reverse((*in_title, note.modified)));
        found
            .into_iter()
            .map(|(_, note)| Summary {
                id: note.id,
                title: note.title().to_owned(),
                path: self.dir.join(match &note.file {
                    Some(file) => file.clone(),
                    None => note.stem() + disk::EXTENSION,
                }),
                excerpt: excerpt(&note.text, note.title(), &query),
                modified: note.modified,
            })
            .collect()
    }

    /// 看看磁盘上有没有被别的程序改过。由界面定时调用，要快。
    pub fn poll(&mut self) -> Vec<Change> {
        // 要在列目录之前看：笔记先写好才留的话，看到话时笔记一定列得到。
        let wanted = self.take_wanted();
        // 目录暂时读不到（硬盘拔了）不等于笔记都被删了。
        let Ok(scan) = disk::scan(&self.dir) else {
            return std::mem::take(&mut self.changes);
        };
        self.adopt(&scan);
        let present: HashMap<&str, Stamp> =
            scan.iter().map(|(file, stamp)| (&**file, *stamp)).collect();
        let mut gone = Vec::new();
        for at in 0..self.notes.len() {
            let note = &mut self.notes[at];
            let Some(file) = &note.file else { continue };
            match present.get(&**file) {
                Some(stamp) => {
                    note.missing = false;
                    if note.stamp != Some(*stamp) {
                        self.reread(at, *stamp);
                    }
                }
                None if !note.missing => note.missing = true,
                // 还有没保存的字，留着，下次保存时重新建文件。
                None if note.is_dirty() => note.file = None,
                None => gone.push(note.id),
            }
        }
        for id in gone {
            self.drop_tab(id);
            self.notes.retain(|note| note.id != id);
            self.changes.push(Change::Vanished(id));
        }
        for line in wanted.lines().map(str::trim) {
            let path = Path::new(line);
            // 笔记也可能写成完整路径。
            let file = path.strip_prefix(&self.dir).unwrap_or(path).to_str();
            let note = self.notes.iter().find(|it| it.file.as_deref() == file);
            // 不要网络路径：在 Windows 上看一眼就会拿用户的账号去登录那台机器。
            let local = path.is_absolute() && !line.starts_with(r"\\") && !line.starts_with("//");
            if let Some(note) = note {
                self.changes.push(Change::Wanted(note.id));
            } else if local {
                self.changes.push(Change::Shelve(path.to_owned()));
            }
        }
        self.remember();
        std::mem::take(&mut self.changes)
    }

    fn take_wanted(&self) -> String {
        let path = self.dir.join(WANTED);
        match disk::read(&path) {
            // 删不掉就不理，不然每秒都要打开一次。
            Ok(Found::Text(loaded)) if std::fs::remove_file(&path).is_ok() => loaded.text,
            _ => String::new(),
        }
    }

    /// 处理目录里多出来的文件：可能是某一篇被改了名，也可能是新的。
    fn adopt(&mut self, scan: &[(String, Stamp)]) {
        let known: HashSet<&str> = self
            .notes
            .iter()
            .filter_map(|note| note.file.as_deref())
            .collect();
        let fresh: Vec<_> = scan
            .iter()
            .filter(|(file, stamp)| {
                !known.contains(&**file) && self.skipped.get(file) != Some(stamp)
            })
            .collect();
        if fresh.is_empty() {
            return;
        }
        let present: HashSet<&str> = scan.iter().map(|(file, _)| &**file).collect();
        let mut lost: Vec<usize> = (0..self.notes.len())
            .filter(|at| {
                let file = self.notes[*at].file.as_deref();
                file.is_some_and(|file| !present.contains(file))
            })
            .collect();
        for (file, stamp) in fresh {
            let same = lost.iter().position(|at| {
                let old = self.notes[*at].stamp;
                old.is_some_and(|old| old.is_same_file(stamp))
            });
            if let Some(same) = same {
                self.follow_rename(lost.swap_remove(same), file);
                continue;
            }
            match disk::read(&self.dir.join(file)) {
                Ok(Found::Text(loaded)) => {
                    // 有的程序改名是复制再删除，编号会变，只能认内容。
                    let digest = disk::digest(&loaded.text);
                    let blank = loaded.text.trim().is_empty();
                    let same = lost
                        .iter()
                        .position(|at| !blank && self.notes[*at].saved == digest);
                    match same {
                        Some(same) => self.follow_rename(lost.swap_remove(same), file),
                        None => _ = self.add_loaded(file, loaded),
                    }
                }
                Ok(Found::Foreign) => _ = self.skipped.insert(file.clone(), *stamp),
                Ok(Found::Missing) | Err(_) => {}
            }
        }
    }

    fn follow_rename(&mut self, at: usize, file: &str) {
        let note = &mut self.notes[at];
        note.file = Some(file.to_owned());
        note.infer_name();
        // 内容可能也变了，留给下次检查去读，不在保存途中换掉编辑器里的字。
        note.stamp = None;
        note.missing = false;
    }

    /// 文件看着和上次不一样，读出来比一比。
    fn reread(&mut self, at: usize, stamp: Stamp) {
        let Some(file) = &self.notes[at].file else {
            return;
        };
        match disk::read(&self.dir.join(file)) {
            Ok(Found::Text(loaded)) => {
                let note = &mut self.notes[at];
                let digest = disk::digest(&loaded.text);
                if digest == note.saved {
                    note.stamp = Some(loaded.stamp);
                } else if digest == note.digest {
                    note.accept(loaded);
                } else if note.is_dirty() {
                    self.split(at, loaded);
                    // 尽快让两份都在磁盘上；存不下也还在内存里。
                    let _ = self.save_note(at);
                } else {
                    note.accept(loaded);
                    self.changes.push(Change::Reloaded(note.id));
                }
            }
            // 被改成了读不懂的东西：不动它，内存里的先留着。
            Ok(Found::Foreign) => self.notes[at].stamp = Some(stamp),
            Ok(Found::Missing) | Err(_) => {}
        }
    }

    /// 两边都改了：文件归磁盘上的版本，成为新的一篇；我们的另取名字保存。
    /// 不碰那个文件，正在写它的程序之后再写也不会冲掉我们的。
    fn split(&mut self, at: usize, loaded: Loaded) {
        let theirs = self.new_id();
        let ours = &mut self.notes[at];
        let Some(file) = ours.file.take() else { return };
        ours.stamp = None;
        let mut note = Note::loaded(theirs, file, loaded);
        note.name.clone_from(&ours.name);
        self.changes.push(Change::Conflicted {
            ours: ours.id,
            theirs,
        });
        self.notes.push(note);
    }

    /// 文件已经不在了就和它脱钩，之后保存会重新建。
    fn detach_if_gone(&mut self, at: usize) -> io::Result<()> {
        let Some(file) = self.notes[at].file.clone() else {
            return Ok(());
        };
        if !matches!(disk::read(&self.dir.join(&file))?, Found::Missing) {
            return Ok(());
        }
        // 也许只是刚被改了名。
        self.adopt(&disk::scan(&self.dir)?);
        if self.notes[at].file.as_ref() == Some(&file) {
            self.notes[at].file = None;
        }
        Ok(())
    }

    fn save_note(&mut self, at: usize) -> io::Result<()> {
        self.save_content(at)?;
        self.follow_title(at)
    }

    fn save_content(&mut self, at: usize) -> io::Result<()> {
        if !self.notes[at].is_dirty() {
            return Ok(());
        }
        self.detach_if_gone(at)?;
        loop {
            // 写之前一定重读一遍：两次检查之间别人可能改过。
            let mut seen = None;
            if let Some(file) = &self.notes[at].file {
                match disk::read(&self.dir.join(file))? {
                    Found::Text(loaded) => {
                        let digest = disk::digest(&loaded.text);
                        if digest == self.notes[at].saved {
                            seen = Some(loaded.stamp);
                        } else if digest == self.notes[at].digest {
                            self.notes[at].accept(loaded);
                        } else {
                            self.split(at, loaded);
                        }
                    }
                    Found::Foreign | Found::Missing => self.notes[at].file = None,
                }
            }
            if !self.notes[at].is_dirty() || self.write(at, seen)? {
                return Ok(());
            }
        }
    }

    /// 写下内存里的内容。`seen` 是文件现在的样子，没有文件时是 `None`。
    /// 途中文件又被别人改了就什么都不做，返回 `false`。
    fn write(&mut self, at: usize, seen: Option<Stamp>) -> io::Result<bool> {
        let note = &self.notes[at];
        let (stamp, file) = match (&note.file, seen) {
            (Some(file), Some(_)) if note.is_blank() => {
                disk::remove(&self.dir.join(file))?;
                (None, None)
            }
            (Some(file), Some(seen)) => {
                let replaced = disk::replace(&self.dir, file, &note.text, note.format, seen)?;
                if replaced.is_none() {
                    return Ok(false);
                }
                (replaced, Some(file.clone()))
            }
            _ => {
                // 目录可能在运行时被删了。只补这一层，免得在没插的硬盘的位置上建出一串目录。
                let _ = std::fs::create_dir(&self.dir);
                let staged = disk::stage(&self.dir, &note.text, note.format, None)?;
                let placed = disk::stamp(&staged)
                    .and_then(|stamp| Ok((stamp, self.claim(&staged, &note.stem(), note)?)));
                match placed {
                    Ok((stamp, file)) => (Some(stamp.moved_to(&self.dir.join(&file))), Some(file)),
                    Err(error) => {
                        disk::clean(&self.dir);
                        return Err(error);
                    }
                }
            }
        };
        let note = &mut self.notes[at];
        if let Some(stamp) = stamp {
            note.modified = stamp.modified;
        }
        if note.name.is_some()
            && let Some(file) = &file
        {
            // 重名时加了序号，标签上显示的也要一致。
            note.name = disk::stem(file).map(str::to_owned);
        }
        note.saved = note.digest;
        note.stamp = stamp;
        note.file = file;
        note.missing = false;
        Ok(true)
    }

    /// 标题变了，文件名跟上。内容这时已经存好，失败了也只是名字旧一点，下次再试。
    fn follow_title(&mut self, at: usize) -> io::Result<()> {
        let note = &self.notes[at];
        if !note.rename_due {
            return Ok(());
        }
        if note.name.is_none() && note.file.is_some() {
            self.rename_file(at, &note.stem())?;
        }
        self.notes[at].rename_due = false;
        Ok(())
    }

    fn rename_file(&mut self, at: usize, stem: &str) -> io::Result<()> {
        let note = &self.notes[at];
        let Some(file) = &note.file else {
            return Ok(());
        };
        let renamed = self.claim(&self.dir.join(file), stem, note)?;
        let note = &mut self.notes[at];
        let path = self.dir.join(&renamed);
        note.stamp = note.stamp.map(|stamp| stamp.moved_to(&path));
        note.file = Some(renamed);
        Ok(())
    }

    /// 把 `from` 挪到第一个没人用的名字上，返回文件名。绝不覆盖已有的文件。
    fn claim(&self, from: &Path, stem: &str, note: &Note) -> io::Result<String> {
        let taken = self.taken(note.id);
        // 有的磁盘会一直说「已存在」，别无止境地试下去。
        for n in 1..10_000 {
            let stem = name::numbered(stem, n);
            let file = format!("{stem}{}", disk::EXTENSION);
            let to = self.dir.join(&file);
            let current = note.file.as_deref();
            if current == Some(&file) {
                return Ok(file);
            }
            if taken.contains(&stem.to_lowercase()) {
                continue;
            }
            // 只改大小写时系统会说目标已存在，其实就是它自己。
            let is_self = current.is_some_and(|it| it.to_lowercase() == file.to_lowercase());
            let is_self = is_self && disk::is_same(from, &to);
            let renamed = if is_self {
                std::fs::rename(from, &to)
            } else {
                disk::rename_new(from, &to)
            };
            match renamed {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
                Ok(()) => return Ok(file),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    /// 别的笔记占用的名字，一律小写：两个系统默认都不分大小写。
    fn taken(&self, except: NoteId) -> HashSet<String> {
        let others = self.notes.iter().filter(|note| note.id != except);
        others
            .filter_map(|note| {
                let stem = note.file.as_deref().and_then(disk::stem);
                stem.or(note.name.as_deref()).map(str::to_lowercase)
            })
            .collect()
    }

    /// 记下标签。随时可能被强制退出，所以一变就写；写不下只影响标签，不打扰用户，下次再试。
    fn remember(&mut self) {
        if self.offline {
            return;
        }
        let file = |id: &NoteId| self.note(*id)?.file.clone();
        let state = State {
            tabs: self.tabs.iter().filter_map(file).collect(),
            active: file(&self.active),
            notes: self
                .notes
                .iter()
                .filter_map(|note| {
                    let record = Record {
                        pinned: note.name.is_some(),
                        key: note.stamp.map_or(0, |stamp| stamp.key),
                    };
                    Some((note.file.clone()?, record))
                })
                .collect(),
        };
        if self.remembered.as_ref() == Some(&state) {
            return;
        }
        match state.save(&self.state_dir, &self.dir) {
            Ok(()) => self.remembered = Some(state),
            Err(error) => eprintln!("记不下标签状态：{error}"),
        }
    }

    fn new_id(&mut self) -> NoteId {
        self.next += 1;
        NoteId(self.next - 1)
    }

    fn position(&self, id: NoteId) -> Option<usize> {
        self.notes.iter().position(|note| note.id == id)
    }

    fn note(&self, id: NoteId) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }
}

#[cfg(not(test))]
fn discard(path: &Path) -> io::Result<()> {
    #[allow(unused_mut)]
    let mut trash = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos as _};
        // 默认的办法是指挥访达，会弹权限请求、还会响一声。
        trash.set_delete_method(DeleteMethod::NsFileManager);
    }
    trash.delete(path).map_err(io::Error::other)
}

/// `query` 必须已经是小写。
fn contains(text: &str, query: &str) -> bool {
    text.to_lowercase().contains(query)
}

/// 命中处前后各留一点，凑成一行。
fn excerpt(text: &str, title: &str, query: &str) -> String {
    const BEFORE: usize = 16;
    const LENGTH: usize = 80;
    let hit = text
        .lines()
        .filter(|_| !query.is_empty())
        .filter_map(|line| Some((line, line.to_lowercase().find(query)?)))
        .find(|(line, _)| name::title_of(line) != title);
    let Some((line, hit)) = hit else {
        let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
        let line = lines.find(|line| name::title_of(line) != title);
        return line.unwrap_or("").chars().take(LENGTH).collect();
    };
    // 变小写后长度可能不同，按字数回原文里的位置。
    let mut lowered = 0;
    let at = line
        .chars()
        .take_while(|c| {
            lowered += c.to_lowercase().map(char::len_utf8).sum::<usize>();
            lowered <= hit
        })
        .count();
    let start = at.saturating_sub(BEFORE);
    let body: String = line.chars().skip(start).take(LENGTH).collect();
    let dots = if start > 0 { "…" } else { "" };
    format!("{dots}{}", body.trim())
}

/// 测试时丢进笔记目录旁边的「trash」，无论从哪里删都碰不到用户真正的废纸篓。
#[cfg(test)]
fn discard(path: &Path) -> io::Result<()> {
    let trash = path.with_file_name("../trash");
    std::fs::create_dir_all(&trash)?;
    std::fs::rename(path, trash.join(path.file_name().unwrap_or_default()))
}
