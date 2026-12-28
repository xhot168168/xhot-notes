//! 编辑器和笔记库之间的事：保存、切换、删除、搜索、换文件夹。

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{App, Context, PathPromptOptions, Window};

use super::all_notes::AllNotesEvent;
use super::mascot::Mood;
use super::picker::Front;
use super::shell::{Page, Shell};
use super::swipe::Turn;
use super::tabs::{Tab, TabEvent};
use crate::i18n::Texts;
use crate::notes::{Change, Library, NoteId};

/// 停止输入多久后保存。
pub(super) const SAVE_DELAY: Duration = Duration::from_millis(500);
/// 没存上时，隔多久再试。
pub(super) const SAVE_RETRY: Duration = Duration::from_secs(3);
/// 多久看一次笔记有没有被别的程序改过。
pub(super) const POLL: Duration = Duration::from_secs(1);

/// 上一次保存成了没有。
#[derive(Debug)]
pub(super) enum Saved {
    Yes,
    No(Failure),
}

#[derive(Debug)]
pub(super) struct Failure {
    kind: ErrorKind,
    pub full: String,
}

impl Failure {
    pub(super) fn new(error: &io::Error) -> Self {
        Self {
            kind: error.kind(),
            full: error.to_string(),
        }
    }

    /// 底栏放得下的说法，放在句子里用。
    pub fn short(&self, texts: &Texts) -> String {
        reason(self.kind).map_or_else(|| self.full.clone(), |pick| pick(texts).to_owned())
    }
}

fn reason(kind: ErrorKind) -> Option<fn(&Texts) -> &'static str> {
    Some(match kind {
        ErrorKind::PermissionDenied => |texts| texts.no_permission,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => |texts| texts.disk_full,
        ErrorKind::ReadOnlyFilesystem => |texts| texts.read_only,
        ErrorKind::NotFound | ErrorKind::NotADirectory => |texts| texts.folder_missing,
        _ => return None,
    })
}

impl Shell {
    pub(super) fn on_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).text();
        self.library.edit(self.shown, text);
        self.save_after(SAVE_DELAY, window, cx);
        cx.notify();
    }

    fn save_after(&mut self, delay: Duration, window: &Window, cx: &mut Context<Self>) {
        self.pending_save = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |this, cx| this.save(cx));
        }));
    }

    /// 返回是不是真的写下了新内容。
    pub(super) fn save(&mut self, cx: &mut Context<Self>) -> bool {
        self.pending_save = None;
        let had_new_text = self.library.has_new_text();
        let result = self.library.save();
        let wrote = had_new_text && result.is_ok();
        match result {
            Ok(()) => {
                if matches!(self.saved, Saved::No(_)) {
                    self.saved = Saved::Yes;
                    self.set_mood(Mood::Calm);
                }
                if wrote {
                    self.show_saved(cx);
                }
            }
            Err(error) => {
                eprintln!("保存失败：{error}");
                self.puff = None;
                self.set_mood(Mood::Worried);
                self.saved = Saved::No(Failure::new(&error));
            }
        }
        cx.notify();
        wrote
    }

    /// 切到别的笔记之前先存好这一篇。没存上的留在笔记库里，照常隔一会儿再试。
    fn save_before_switching(&mut self, cx: &mut Context<Self>) {
        if self.library.is_dirty() {
            self.save(cx);
        }
    }

    pub(super) fn is_blank(&self) -> bool {
        self.library.text(self.shown).trim().is_empty()
    }

    /// 给人看的名字，空笔记叫「新笔记」。
    pub(super) fn title(&self, id: NoteId) -> String {
        let title = self.library.title(id);
        if title.is_empty() {
            self.texts().untitled.into()
        } else {
            title
        }
    }

    pub(super) fn on_tab(&mut self, event: &TabEvent, cx: &mut Context<Self>) {
        match event {
            TabEvent::Activate(id) if *id == self.library.active() => {}
            TabEvent::Activate(_) | TabEvent::Close(_) | TabEvent::New | TabEvent::Duplicate(_) => {
                self.save_before_switching(cx)
            }
            // 删除前笔记库自己会存。
            TabEvent::Delete(_)
            | TabEvent::DraggedOut
            | TabEvent::Reorder(..)
            | TabEvent::Rename(..) => {}
        }
        let library = &mut self.library;
        let done = match event {
            TabEvent::Activate(id) => {
                library.activate(*id);
                Ok(())
            }
            TabEvent::Close(id) => {
                library.close(*id);
                Ok(())
            }
            TabEvent::DraggedOut => {
                self.notch.dragged_out();
                return;
            }
            TabEvent::New => {
                library.create("");
                Ok(())
            }
            TabEvent::Reorder(id, to) => {
                library.reorder(*id, *to);
                Ok(())
            }
            TabEvent::Rename(id, name) => library.rename(*id, name).map(drop),
            TabEvent::Duplicate(id) => {
                let suffix = self.texts().copy_suffix;
                self.library.duplicate(*id, suffix).map(drop)
            }
            TabEvent::Delete(id) => {
                let title = self.title(*id);
                let done = self.library.delete(*id);
                if done.is_ok() {
                    self.say((self.texts().deleted)(&title), true, cx);
                }
                done
            }
        };
        if let Err(error) = done {
            self.say_failed(&error, cx);
        }
        self.show_active(cx);
    }

    pub(super) fn say_failed(&mut self, error: &io::Error, cx: &mut Context<Self>) {
        let texts = self.texts();
        let reason = Failure::new(error).short(texts);
        self.say((texts.failed)(&reason), false, cx);
    }

    pub(super) fn undo_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_before_switching(cx);
        match self.library.restore() {
            Ok(restored) => {
                self.hide_toast(cx);
                if restored.is_some_and(|id| self.library.active() == id) {
                    self.go(Page::Notes, window, cx);
                }
            }
            // 笔记库还留着它，提示条也留着，可以再撤销一次。
            Err(error) => {
                let texts = self.texts();
                let reason = Failure::new(&error).short(texts);
                self.say((texts.failed)(&reason), true, cx);
            }
        }
        self.show_active(cx);
        self.list_notes(false, cx);
    }

    pub(super) fn new_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_tab(&TabEvent::New, cx);
        self.go(Page::Notes, window, cx);
    }

    /// 切到第几个之后的标签，到头从另一头接着。
    pub(super) fn cycle(&mut self, by: isize, cx: &mut Context<Self>) {
        let tabs = self.library.tabs();
        let active = self.library.active();
        if let Some(at) = tabs.iter().position(|id| *id == active) {
            let to = (at as isize + by).rem_euclid(tabs.len() as isize) as usize;
            let id = tabs[to];
            self.on_tab(&TabEvent::Activate(id), cx);
        }
    }

    /// 当前标签左右两边有没有别的。
    pub(super) fn neighbours(&self) -> (bool, bool) {
        let tabs = self.library.tabs();
        let active = Some(&self.library.active());
        (tabs.first() != active, tabs.last() != active)
    }

    pub(super) fn turn(&mut self, turn: Turn, cx: &mut Context<Self>) {
        self.cycle(if turn == Turn::Next { 1 } else { -1 }, cx);
    }

    pub(super) fn update_tabs(&self, cx: &mut Context<Self>) {
        let library = &self.library;
        let tabs = library.tabs().iter().map(|id| Tab {
            id: *id,
            title: library.title(*id),
        });
        let (tabs, active) = (tabs.collect(), library.active());
        self.tabs
            .update(cx, |bar, cx| bar.set_tabs(tabs, active, cx));
    }

    /// 切换、新建、关闭、删除笔记之后调用，让编辑器换成当前这一篇。
    pub(super) fn show_active(&mut self, cx: &mut Context<Self>) {
        let active = self.library.active();
        if self.shown != active {
            self.shown = active;
            self.refill(cx);
        }
        cx.notify();
    }

    fn refill(&mut self, cx: &mut Context<Self>) {
        let text = self.library.text(self.shown).to_owned();
        self.editor
            .update(cx, |editor, cx| editor.set_text(&text, cx));
    }

    /// 定时看看笔记有没有被别的程序改过，没存上的再存一次。
    pub(super) fn check_notes(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.polled.elapsed() < POLL || self.editor.read(cx).is_busy() {
            return;
        }
        self.polled = Instant::now();
        // 查完之后被删的就问不到名字了。
        let tabs = self.library.tabs().iter();
        let titles: Vec<_> = tabs.map(|id| (*id, self.title(*id))).collect();
        let changes = self.library.poll();
        for change in &changes {
            match change {
                Change::Reloaded(id) if *id == self.shown => self.refill(cx),
                Change::Reloaded(_) => {}
                Change::Conflicted { theirs, .. } => {
                    let title = self.title(*theirs);
                    self.say((self.texts().conflicted)(&title), false, cx);
                }
                // 没开着的不打扰。
                Change::Vanished(id) => {
                    if let Some((_, title)) = titles.iter().find(|(tab, _)| tab == id) {
                        self.say((self.texts().vanished)(title), false, cx);
                    }
                }
                Change::Wanted(id) => {
                    self.save_before_switching(cx);
                    // 正在面板里写字就只排到最前，不切走，免得接下来的字打进别的笔记。
                    let show = !self.notch.is_engaged();
                    self.library.bring_first(*id, show);
                }
                Change::Shelve(file) => self.hold(std::slice::from_ref(file), cx),
            }
        }
        if !changes.is_empty() {
            self.list_notes(false, cx);
        }
        if self.shown != self.library.active() {
            self.show_active(cx);
        }
        if !self.library.is_dirty() {
            // 拖出去、改名时笔记库自己存上了，把「没存上」去掉。
            if matches!(self.saved, Saved::No(_)) {
                self.save(cx);
            }
        } else if self.pending_save.is_none() {
            self.save_after(SAVE_RETRY, window, cx);
        }
    }

    /// 重新找一遍，把结果放进「全部笔记」页。`restart` 表示换了搜索词。
    pub(super) fn list_notes(&mut self, restart: bool, cx: &mut Context<Self>) {
        if self.page() != Page::AllNotes {
            return;
        }
        let rows = self.library.search(&self.all_notes.read(cx).query(cx));
        let opened = self.library.tabs().iter().copied().collect();
        self.all_notes
            .update(cx, |page, cx| page.set_rows(rows, opened, restart, cx));
    }

    pub(super) fn on_all_notes(
        &mut self,
        event: AllNotesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            AllNotesEvent::Search => self.list_notes(true, cx),
            AllNotesEvent::Open(id) => {
                self.save_before_switching(cx);
                self.library.activate(id);
                self.show_active(cx);
                self.go(Page::Notes, window, cx);
            }
            AllNotesEvent::Back => self.go(Page::Notes, window, cx),
        }
    }

    /// 笔记现在放在哪。
    pub fn notes_dir(&self) -> &Path {
        &self.notes_dir
    }

    /// 换笔记文件夹，`None` 是恢复默认。只是改从那里读写，不搬动任何文件。
    pub fn change_notes_dir(
        &mut self,
        dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dir = dir.filter(|dir| *dir != self.default_notes);
        let target = dir.clone().unwrap_or_else(|| self.default_notes.clone());
        let texts = self.texts();
        if target != self.notes_dir {
            self.save(cx);
            if self.library.is_dirty() {
                self.say(texts.save_first.into(), false, cx);
                return;
            }
            if let Err(error) = try_folder(&target) {
                let reason = Failure::new(&error).short(texts);
                self.say((texts.folder_unusable)(&reason), false, cx);
                return;
            }
            self.library = Library::open(&target, &self.state_dir);
            self.notes_dir = target;
            // 两个库各自从头编号，编号一样也不是同一篇。
            self.shown = self.library.active();
            self.refill(cx);
            self.say(texts.folder_changed.into(), false, cx);
        }
        self.change_settings(|settings| settings.notes_dir = dir, window, cx);
    }

    /// 让用户挑一个文件夹。面板浮在最上层会挡住系统的窗口，先收起来，挑完再展开。
    pub(super) fn pick_notes_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let front = Front::now();
        self.picking = true;
        self.dismiss_panel(window, cx);
        cx.activate(true);
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(self.texts().folder_change.into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await;
            front.restore();
            let _ = this.update_in(cx, |this, window, cx| {
                if !this.is_open() {
                    this.toggle(window, cx);
                }
                this.picking = false;
                match chosen {
                    Ok(Ok(Some(paths))) => {
                        if let Some(dir) = paths.into_iter().next() {
                            this.change_notes_dir(Some(dir), window, cx);
                        }
                    }
                    Ok(Err(error)) => {
                        let text = (this.texts().failed)(&error.to_string());
                        this.say(text, false, cx);
                    }
                    // 取消了。
                    Ok(Ok(None)) | Err(_) => {}
                }
            });
        })
        .detach();
    }

    pub(super) fn show_notes_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.open_with_system(&self.notes_dir);
        // 让开，不然会挡住刚打开的窗口。
        self.dismiss_panel(window, cx);
    }
}

/// 要把标签拖成文件时用。
pub(super) fn file_of(
    shell: &gpui::WeakEntity<Shell>,
    id: NoteId,
    cx: &mut App,
) -> Option<PathBuf> {
    let file = shell.update(cx, |this, cx| {
        this.save_before_switching(cx);
        this.library.file(id)
    });
    file.ok()?
        .inspect_err(|error| eprintln!("拖不出去：{error}"))
        .ok()
}

/// 启动时用哪个文件夹。选过的读不到时先用默认的，不去把它建出来：多半是移动硬盘没插。
pub(super) fn starting_folder(chosen: Option<&Path>, default: &Path) -> (PathBuf, bool) {
    match chosen {
        Some(dir) if fs::read_dir(dir).is_ok() => (dir.to_owned(), true),
        Some(_) => (default.to_owned(), false),
        None => (default.to_owned(), true),
    }
}

/// 能不能在里面读写。
fn try_folder(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::read_dir(dir)?;
    let probe = dir.join(format!(".xhot-notes-{}", std::process::id()));
    fs::File::create_new(&probe)?;
    fs::remove_file(probe)
}
