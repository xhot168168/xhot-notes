//! 只用临时目录，「废纸篓」也是临时目录。

use std::cell::Cell;
use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::disk::{HOOK, Step};
use super::*;

struct Desk {
    root: PathBuf,
}

impl Desk {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("xhot-notes-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("notes")).unwrap();
        fs::create_dir_all(root.join("trash")).unwrap();
        Self { root }
    }

    fn open(&self) -> Library {
        open_at(&self.root)
    }

    fn path(&self, file: &str) -> PathBuf {
        self.root.join("notes").join(file)
    }

    fn put(&self, file: &str, content: impl AsRef<[u8]>) {
        fs::write(self.path(file), content).unwrap();
    }

    fn get(&self, file: &str) -> String {
        fs::read_to_string(self.path(file)).unwrap()
    }

    /// 目录里的全部文件，包括隐藏的，能看出有没有留下临时文件。
    fn files(&self) -> Vec<String> {
        let entries = fs::read_dir(self.root.join("notes")).unwrap();
        let mut names: Vec<_> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn state(&self) -> PathBuf {
        self.root.join("state/notes.json")
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        HOOK.set(None);
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn open_at(root: &Path) -> Library {
    let trash = root.join("trash");
    Library::open_with(
        &root.join("notes"),
        &root.join("state"),
        Box::new(move |path| fs::rename(path, trash.join(path.file_name().unwrap()))),
    )
}

/// 新建一篇并存好。
fn write(library: &mut Library, text: &str) -> NoteId {
    let id = library.create(text);
    library.save().unwrap();
    id
}

fn fail(step: Step, kind: ErrorKind) {
    HOOK.set(Some(Box::new(move |now| {
        if now == step {
            Err(kind.into())
        } else {
            Ok(())
        }
    })));
}

fn recover() {
    HOOK.set(None);
}

fn titles(library: &Library) -> Vec<String> {
    let tabs = library.tabs().iter();
    tabs.map(|id| library.title(*id)).collect()
}

// 文件和名字

#[test]
fn files_hold_plain_markdown_named_after_the_title() {
    let desk = Desk::new("plain");
    let mut library = desk.open();
    let id = library.active();
    library.edit(id, "# 买菜\n\n- [ ] 鸡蛋\n".into());
    assert!(library.is_dirty());
    library.save().unwrap();
    assert!(!library.is_dirty());
    assert_eq!(desk.files(), ["买菜.md"]);
    assert_eq!(desk.get("买菜.md"), "# 买菜\n\n- [ ] 鸡蛋\n");

    library.edit(id, "# 周末/买菜\n".into());
    library.save().unwrap();
    assert_eq!(desk.files(), ["周末 买菜.md"]);
    assert_eq!(library.title(id), "周末/买菜");
    assert_eq!(library.file(id).unwrap(), desk.path("周末 买菜.md"));
}

#[test]
fn blank_notes_leave_no_file() {
    let desk = Desk::new("blank");
    let mut library = desk.open();
    let id = library.active();
    library.save().unwrap();
    library.edit(id, " \n\n".into());
    library.save().unwrap();
    assert!(desk.files().is_empty());
    assert!(!library.is_dirty());
    assert!(library.file(id).is_err());

    library.edit(id, "有字".into());
    library.save().unwrap();
    library.edit(id, String::new());
    library.save().unwrap();
    assert!(desk.files().is_empty());
    library.edit(id, "又有字".into());
    library.save().unwrap();
    assert_eq!(desk.files(), ["又有字.md"]);
}

#[test]
fn same_names_get_numbers_ignoring_case() {
    let desk = Desk::new("same");
    desk.put("PLAN.md", "# 大写");
    desk.put("读不懂.md", [0xff, 0xfe, 0x00]);
    let mut library = desk.open();
    write(&mut library, "plan");
    write(&mut library, "Plan\n另一篇");
    write(&mut library, "读不懂");
    assert_eq!(
        desk.files(),
        [
            "PLAN.md",
            "Plan 3.md",
            "plan 2.md",
            "读不懂 2.md",
            "读不懂.md"
        ]
    );
    assert_eq!(desk.get("PLAN.md"), "# 大写");
}

#[test]
fn letter_case_can_change() {
    let desk = Desk::new("case");
    let mut library = desk.open();
    let id = write(&mut library, "plan");
    library.edit(id, "Plan".into());
    library.save().unwrap();
    assert_eq!(desk.files(), ["Plan.md"]);
    assert_eq!(library.rename(id, "PLAN").unwrap(), "PLAN");
    assert_eq!(desk.files(), ["PLAN.md"]);
}

#[test]
fn chosen_names_stay_across_restarts() {
    let desk = Desk::new("chosen");
    let mut library = desk.open();
    let id = write(&mut library, "# 标题");
    let other = write(&mut library, "# 别的");
    assert_eq!(library.rename(id, "清单: 1/2").unwrap(), "清单 1 2");
    assert_eq!(library.rename(other, "清单 1 2").unwrap(), "清单 1 2 2");
    // 和标题一样也算手动取的。
    let third = write(&mut library, "# 固定");
    library.rename(third, "固定").unwrap();
    library.edit(id, "# 改了".into());
    library.edit(third, "# 也改了".into());
    library.save().unwrap();
    let files = ["固定.md", "清单 1 2 2.md", "清单 1 2.md"];
    assert_eq!(desk.files(), files);

    let mut library = desk.open();
    let third = *library.tabs().last().unwrap();
    assert_eq!(library.title(third), "固定");
    library.edit(third, "# 再改".into());
    library.save().unwrap();
    assert_eq!(desk.files(), files);

    // 清空名字就恢复成跟着内容变。
    assert_eq!(library.rename(third, " / ").unwrap(), "再改");
    assert_eq!(library.file(third).unwrap(), desk.path("再改.md"));
}

#[test]
fn blank_notes_can_be_named_first() {
    let desk = Desk::new("name-first");
    let mut library = desk.open();
    write(&mut library, "清单");
    let id = library.create("");
    assert_eq!(library.rename(id, "清单").unwrap(), "清单 2");
    assert_eq!(desk.files(), ["清单.md"]);
    library.edit(id, "鸡蛋".into());
    library.save().unwrap();
    assert_eq!(desk.get("清单 2.md"), "鸡蛋");
}

#[test]
fn line_endings_and_bom_are_kept() {
    let desk = Desk::new("newline");
    desk.put("甲.md", "\u{feff}甲\r\n一\r\n");
    desk.put("乙.md", "乙\r一\r");
    let mut library = desk.open();
    for (title, saved) in [("甲", "\u{feff}甲\r\n一\r\n二\r\n"), ("乙", "乙\r一\r二\r")] {
        let id = library.search(title)[0].id;
        assert_eq!(library.text(id), format!("{title}\n一\n"));
        library.edit(id, format!("{title}\n一\r\n二\n"));
        assert_eq!(library.text(id), format!("{title}\n一\n二\n"));
        library.save().unwrap();
        assert_eq!(desk.get(&format!("{title}.md")), saved);
    }
}

// 写盘安全

#[test]
fn failed_writes_keep_both_the_file_and_the_edit() {
    let desk = Desk::new("failed");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n旧");
    for (step, kind) in [
        (Step::Write, ErrorKind::StorageFull),
        (Step::Replace, ErrorKind::PermissionDenied),
        (Step::Read, ErrorKind::PermissionDenied),
    ] {
        fail(step, kind);
        library.edit(id, "标题\n新".into());
        assert_eq!(library.save().unwrap_err().kind(), kind);
        assert!(library.is_dirty());
        assert_eq!(library.text(id), "标题\n新");
        assert_eq!(desk.files(), ["标题.md"], "不留半个文件");
        assert_eq!(desk.get("标题.md"), "标题\n旧");
        library.poll();
        assert_eq!(library.text(id), "标题\n新");
    }
    recover();
    library.save().unwrap();
    assert_eq!(desk.get("标题.md"), "标题\n新");

    // 新建的那篇失败，不耽误别的。
    let new = library.create("新的一篇");
    fail(Step::Rename, ErrorKind::StorageFull);
    library.edit(id, "标题\n更新".into());
    assert!(library.save().is_err());
    assert_eq!(desk.files(), ["标题.md"]);
    assert_eq!(desk.get("标题.md"), "标题\n更新");
    recover();
    library.save().unwrap();
    assert!(library.file(new).unwrap().exists());
}

#[test]
fn failed_renames_save_the_content_first() {
    let desk = Desk::new("failed-rename");
    let mut library = desk.open();
    let id = write(&mut library, "旧名\n一");
    fail(Step::Rename, ErrorKind::PermissionDenied);
    library.edit(id, "新名\n二".into());
    assert!(library.save().is_err());
    assert_eq!(desk.files(), ["旧名.md"]);
    assert_eq!(desk.get("旧名.md"), "新名\n二");
    assert!(library.is_dirty(), "名字还没改成");
    assert!(library.rename(id, "手动").is_err());
    assert_eq!(library.title(id), "新名");

    // 这时被强制退出，重启后仍知道名字该跟着标题走。
    recover();
    drop(library);
    let mut library = desk.open();
    let id = library.active();
    assert_eq!(library.file(id).unwrap(), desk.path("新名.md"));
    assert_eq!(desk.files(), ["新名.md"]);
}

#[test]
fn failed_removals_are_retried() {
    let desk = Desk::new("failed-remove");
    let mut library = desk.open();
    let id = write(&mut library, "占用");
    library.edit(id, String::new());
    fail(Step::Remove, ErrorKind::PermissionDenied);
    assert!(library.save().is_err());
    assert_eq!(desk.get("占用.md"), "占用");
    recover();
    library.save().unwrap();
    assert!(desk.files().is_empty());
}

#[cfg(unix)]
#[test]
fn real_permission_errors_are_reported() {
    use std::os::unix::fs::PermissionsExt as _;
    let desk = Desk::new("permission");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n旧");
    let set = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    let dir = desk.root.join("notes");
    set(&dir, 0o555);
    library.edit(id, "标题\n新".into());
    let error = library.save().unwrap_err();
    set(&dir, 0o755);
    assert_eq!(error.kind(), ErrorKind::PermissionDenied);

    // 用户特意设成只读的文件，不绕过去。
    set(&desk.path("标题.md"), 0o444);
    assert!(library.save().is_err());
    assert_eq!(desk.get("标题.md"), "标题\n旧");
    set(&desk.path("标题.md"), 0o600);
    library.save().unwrap();
    assert_eq!(desk.get("标题.md"), "标题\n新");
    let mode = fs::metadata(desk.path("标题.md")).unwrap().permissions();
    assert_eq!(mode.mode() & 0o777, 0o600, "权限照旧");
}

#[cfg(target_os = "macos")]
#[test]
fn finder_tags_survive_saving() {
    let desk = Desk::new("tags");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n旧");
    let xattr = |arguments: &[&str]| {
        let output = Command::new("/usr/bin/xattr")
            .args(arguments)
            .arg(desk.path("标题.md"))
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    };
    xattr(&["-w", "com.example.tag", "red"]);
    library.edit(id, "标题\n新".into());
    library.save().unwrap();
    assert_eq!(desk.get("标题.md"), "标题\n新");
    assert_eq!(xattr(&["-p", "com.example.tag"]).trim(), "red");
}

/// 杀在哪一步：写了一半临时文件、替换前、内容存好但还没改名。
const HALTS: [Step; 3] = [Step::Write, Step::Replace, Step::Rename];

/// 由下一个测试作为子进程启动：不停地改和存，每存好一次报一个数，直到被杀掉。
/// 指定了步骤时，存过几次后停在那一步等着被杀。
#[test]
#[ignore = "只由 killing_never_loses_saved_text 启动"]
fn endless_writer() {
    let Some(root) = std::env::var_os("XHOT_NOTES_TEST_WRITER") else {
        return;
    };
    let mut library = open_at(Path::new(&root));
    let id = library.active();
    let halt = std::env::var("XHOT_NOTES_TEST_HALT").ok();
    let halt = halt.map(|at| HALTS[at.parse::<usize>().unwrap()]);
    let first = library.text(id).lines().count();
    let mut n = first;
    loop {
        n += 1;
        if n == first + 5 && halt.is_some() {
            HOOK.set(Some(Box::new(move |step| {
                if Some(step) == halt {
                    println!("halted");
                    std::io::stdout().flush()?;
                    std::thread::sleep(Duration::from_secs(60));
                }
                Ok(())
            })));
        }
        library.edit(id, body(n));
        library.save().unwrap();
        println!("saved {n}");
        std::io::stdout().flush().unwrap();
    }
}

/// 第 `n` 版有 `n` 行，标题每版都变，所以每次保存都要改名；缺一截就对不上。
fn body(n: usize) -> String {
    let mut text = format!("# 第 {n} 版\n");
    for line in 1..n {
        text += &format!("{line} {}\n", "内容".repeat(50));
    }
    text
}

#[test]
fn killing_never_loses_saved_text() {
    let desk = Desk::new("kill");
    let mut acknowledged = 0;
    for round in 0..12 {
        // 一半停在指定的步骤上杀，一半在全速写的时候随便杀。
        let halt = (round % 2 == 0).then_some(round / 2 % HALTS.len());
        let mut command = Command::new(std::env::current_exe().unwrap());
        if let Some(halt) = halt {
            command.env("XHOT_NOTES_TEST_HALT", halt.to_string());
        }
        let mut child = command
            .args(["notes::tests::endless_writer", "--exact", "--ignored"])
            .args(["--nocapture", "--test-threads=1"])
            .env("XHOT_NOTES_TEST_WRITER", &desk.root)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        let mut saves = 0;
        loop {
            line.clear();
            assert_ne!(output.read_line(&mut line).unwrap(), 0, "子进程提前退出");
            if let Some(n) = line.split("saved ").nth(1) {
                acknowledged = n.trim().parse().unwrap();
                saves += 1;
            }
            if line.contains("halted") || (halt.is_none() && saves == 4) {
                break;
            }
        }
        if halt.is_none() {
            std::thread::sleep(Duration::from_micros(700 * round as u64));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        for line in output.lines().map_while(Result::ok) {
            if let Some(n) = line.split("saved ").nth(1) {
                acknowledged = n.trim().parse().unwrap();
            }
        }

        let mut notes = desk.files();
        notes.retain(|file| !file.starts_with('.'));
        assert_eq!(notes.len(), 1, "{notes:?}");
        let text = desk.get(&notes[0]);
        let n = text.lines().count();
        assert_eq!(text, body(n), "不能是半个文件");
        assert!(
            n >= acknowledged,
            "已报告存好第 {acknowledged} 版，只剩 {n}"
        );
        acknowledged = n;
    }
    let mut library = desk.open();
    let id = library.active();
    library.file(id).unwrap();
    assert_eq!(desk.files(), [format!("第 {acknowledged} 版.md")]);
}

// 外部改动

#[test]
fn outside_edits_are_picked_up() {
    let desk = Desk::new("outside");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n一");
    assert_eq!(library.poll(), [], "自己写的不算");
    desk.put("标题.md", "标题\n别人改的");
    assert_eq!(library.poll(), [Change::Reloaded(id)]);
    assert_eq!(library.text(id), "标题\n别人改的");
    assert!(!library.is_dirty());
    assert_eq!(library.poll(), []);

    // 内容没变，只是碰了一下。
    desk.put("标题.md", "标题\n别人改的");
    assert_eq!(library.poll(), []);
    // 恰好改成一样的，不算冲突。
    library.edit(id, "标题\n一样".into());
    desk.put("标题.md", "标题\n一样");
    assert_eq!(library.poll(), []);
    assert!(!library.is_dirty());
}

#[test]
fn edits_that_restore_the_timestamp_are_noticed() {
    let desk = Desk::new("timestamp");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n一");
    let path = desk.path("标题.md");
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    desk.put("标题.md", "标题\n二");
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(modified).unwrap();
    // Windows 上看不出来，但保存前会重读，不会覆盖。
    if cfg!(unix) {
        assert_eq!(library.poll(), [Change::Reloaded(id)]);
    }
}

#[test]
fn both_sides_survive_a_conflict() {
    for found_by_poll in [true, false] {
        let desk = Desk::new("conflict");
        let mut library = desk.open();
        let ours = write(&mut library, "标题\n原来");
        desk.put("标题.md", "标题\n他们");
        library.edit(ours, "标题\n我们".into());
        if !found_by_poll {
            library.save().unwrap();
        }
        let changes = library.poll();
        let [Change::Conflicted { ours: a, theirs }] = changes[..] else {
            panic!("{changes:?}");
        };
        assert_eq!(a, ours);
        assert_eq!(library.text(ours), "标题\n我们");
        assert_eq!(library.text(theirs), "标题\n他们");
        assert_eq!(library.active(), ours);
        assert_eq!(desk.files(), ["标题 2.md", "标题.md"]);
        assert_eq!(desk.get("标题.md"), "标题\n他们");
        assert_eq!(desk.get("标题 2.md"), "标题\n我们");
        assert_eq!(library.poll(), []);
    }
}

#[test]
fn conflicts_survive_a_full_disk() {
    let desk = Desk::new("conflict-full");
    let mut library = desk.open();
    let ours = write(&mut library, "标题\n原来");
    library.rename(ours, "名字").unwrap();
    desk.put("名字.md", "他们");
    library.edit(ours, "我们".into());
    fail(Step::Write, ErrorKind::StorageFull);
    assert_eq!(library.poll().len(), 1);
    assert_eq!(library.text(ours), "我们");
    assert!(library.save().is_err());
    assert_eq!(desk.get("名字.md"), "他们");
    recover();
    library.save().unwrap();
    assert_eq!(library.title(ours), "名字 2");
    assert_eq!(desk.get("名字 2.md"), "我们");
}

#[test]
fn edits_landing_in_the_middle_of_a_save_are_not_overwritten() {
    let desk = Desk::new("race");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n原来");
    let path = desk.path("标题.md");
    let interrupted = Rc::new(Cell::new(false));
    let seen = interrupted.clone();
    // 已经确认过没人改、临时文件也写好了，替换前的一刻别人写了进来。
    HOOK.set(Some(Box::new(move |step| {
        if step == Step::Replace && !seen.replace(true) {
            fs::write(&path, "标题\n他们")?;
        }
        Ok(())
    })));
    library.edit(id, "标题\n我们".into());
    library.save().unwrap();
    assert!(interrupted.get());
    assert_eq!(desk.files(), ["标题 2.md", "标题.md"]);
    assert_eq!(desk.get("标题.md"), "标题\n他们");
    assert_eq!(desk.get("标题 2.md"), "标题\n我们");
}

#[test]
fn names_taken_at_the_last_moment_are_not_overwritten() {
    let desk = Desk::new("race-name");
    let mut library = desk.open();
    let path = desk.path("标题.md");
    HOOK.set(Some(Box::new(move |step| {
        if step == Step::Rename && !path.exists() {
            fs::write(&path, "他们")?;
        }
        Ok(())
    })));
    let id = library.create("标题\n我们");
    library.save().unwrap();
    assert_eq!(desk.get("标题.md"), "他们");
    assert_eq!(library.file(id).unwrap(), desk.path("标题 2.md"));
}

/// 另一个线程不停地改同一个文件：它最后写的和我们最后写的都得在。
#[test]
fn a_busy_neighbour_loses_nothing() {
    let desk = Desk::new("busy");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n原来");
    let path = desk.path("标题.md");
    let neighbour = std::thread::spawn(move || {
        for n in 0..200 {
            fs::write(&path, format!("标题\n他们 {n}")).unwrap();
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    let mut n = 0;
    while !neighbour.is_finished() {
        n += 1;
        library.edit(id, format!("标题\n我们 {n}"));
        library.save().unwrap();
        library.poll();
    }
    neighbour.join().unwrap();
    library.poll();
    let all: Vec<_> = desk.files().iter().map(|file| desk.get(file)).collect();
    assert!(all.contains(&"标题\n他们 199".into()), "{all:?}");
    assert!(all.contains(&format!("标题\n我们 {n}")), "{all:?}");
}

#[test]
fn files_removed_outside_vanish() {
    let desk = Desk::new("vanish");
    let mut library = desk.open();
    let kept = write(&mut library, "留下");
    let gone = write(&mut library, "删掉");
    fs::remove_file(desk.path("删掉.md")).unwrap();
    assert_eq!(library.poll(), [], "有的程序先删后建，等一次再确认");
    assert_eq!(library.poll(), [Change::Vanished(gone)]);
    assert!(!library.tabs().contains(&gone));
    assert_eq!(library.active(), kept);

    // 先删后建的不算。
    fs::remove_file(desk.path("留下.md")).unwrap();
    library.poll();
    desk.put("留下.md", "留下\n改了");
    assert_eq!(library.poll(), [Change::Reloaded(kept)]);

    // 有没保存的字，就重新建出来。
    library.edit(kept, "留下\n还在写".into());
    fs::remove_file(desk.path("留下.md")).unwrap();
    assert_eq!((library.poll(), library.poll()), (vec![], vec![]));
    library.save().unwrap();
    assert_eq!(desk.get("留下.md"), "留下\n还在写");
}

#[test]
fn an_unreachable_folder_is_not_a_mass_deletion() {
    let desk = Desk::new("unplugged");
    let mut library = desk.open();
    let id = write(&mut library, "笔记");
    let (here, away) = (desk.root.join("notes"), desk.root.join("away"));
    fs::rename(&here, &away).unwrap();
    for _ in 0..3 {
        assert_eq!(library.poll(), []);
    }
    library.edit(id, "笔记\n改".into());
    assert!(library.save().is_err());
    assert!(library.is_dirty());
    let state = fs::read(desk.state()).unwrap();
    fs::rename(&away, &here).unwrap();
    library.save().unwrap();
    assert_eq!(desk.get("笔记.md"), "笔记\n改");

    // 打开时就读不到：不能拿空的标签状态盖掉原来的。
    drop(library);
    fs::rename(&here, &away).unwrap();
    fs::write(&here, "占位，让目录建不出来").unwrap();
    let mut library = desk.open();
    let id = library.active();
    library.edit(id, "离线写的".into());
    assert!(library.save().is_err());
    let now: serde_json::Value = serde_json::from_slice(&fs::read(desk.state()).unwrap()).unwrap();
    let before: serde_json::Value = serde_json::from_slice(&state).unwrap();
    assert_eq!(now["tabs"], before["tabs"]);
}

#[test]
fn renames_outside_keep_the_same_note() {
    let desk = Desk::new("renamed");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n一");
    fs::rename(desk.path("标题.md"), desk.path("会议.md")).unwrap();
    assert_eq!(library.poll(), []);
    assert_eq!(library.title(id), "会议");
    library.edit(id, "别的标题".into());
    library.save().unwrap();
    assert_eq!(desk.files(), ["会议.md"], "别人取的名字不改回去");

    // 复制再删除的改名，编号变了，靠内容认。
    fs::copy(desk.path("会议.md"), desk.path("复制.md")).unwrap();
    fs::remove_file(desk.path("会议.md")).unwrap();
    assert_eq!(library.poll(), []);
    assert_eq!(library.title(id), "复制");

    // 还没轮到检查就要保存。
    fs::rename(desk.path("复制.md"), desk.path("又改.md")).unwrap();
    library.edit(id, "新内容".into());
    library.save().unwrap();
    assert_eq!(desk.files(), ["又改.md"]);
    assert_eq!(desk.get("又改.md"), "新内容");

    // 没运行时改的。
    drop(library);
    fs::rename(desk.path("又改.md"), desk.path("关着改.md")).unwrap();
    desk.put("最近的.md", "不该被打开");
    let library = desk.open();
    assert_eq!(titles(&library), ["关着改"]);
}

#[cfg(unix)]
#[test]
fn renamed_and_edited_outside() {
    let desk = Desk::new("renamed-edited");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n一");
    fs::rename(desk.path("标题.md"), desk.path("会议.md")).unwrap();
    desk.put("会议.md", "标题\n二");
    library.edit(id, "标题\n我们".into());
    library.save().unwrap();
    assert!(matches!(library.poll()[..], [Change::Conflicted { .. }]));
    assert_eq!(desk.files(), ["会议 2.md", "会议.md"]);
    assert_eq!(desk.get("会议.md"), "标题\n二");
    assert_eq!(desk.get("会议 2.md"), "标题\n我们");
}

#[test]
fn new_files_join_the_list() {
    let desk = Desk::new("new-file");
    let mut library = desk.open();
    desk.put("外来.md", "# 外来\n正文");
    assert_eq!(library.poll(), []);
    let found = library.search("");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "外来");
    assert_eq!(library.tabs().len(), 1, "不自动开标签");
}

#[test]
fn wanted_notes_are_reported_once() {
    let desk = Desk::new("wanted");
    let mut library = desk.open();
    let first = write(&mut library, "甲");
    desk.put("新的.md", "# 新的");
    // Windows 的 PowerShell 会带 BOM 和 CRLF；认不出的名字和路径不理。
    desk.put(
        ".xhot-open",
        "\u{feff}新的.md\r\n没有.md\r\n../新的.md\r\n甲.md\r\n",
    );
    let changes = library.poll();
    let [Change::Wanted(new), Change::Wanted(old)] = changes[..] else {
        panic!("{changes:?}");
    };
    assert_eq!((library.title(new), old), ("新的".into(), first));
    assert_eq!(desk.files(), ["新的.md", "甲.md"], "看过就删");
    assert_eq!(library.poll(), []);

    library.bring_first(new, false);
    assert_eq!(library.tabs()[0], new);
    assert_eq!(library.active(), first);
    let count = library.tabs().len();
    library.bring_first(first, true);
    assert_eq!(library.tabs()[..2], [first, new]);
    assert_eq!((library.active(), library.tabs().len()), (first, count));
}

#[test]
fn full_paths_go_to_the_shelf_unless_they_are_notes_or_on_the_network() {
    let desk = Desk::new("shelve");
    let mut library = desk.open();
    let note = write(&mut library, "甲");
    let picture = desk.root.join("图 1.png");
    let lines = [
        picture.to_str().unwrap(),
        desk.path("甲.md").to_str().unwrap(),
        r"\\server\share\图.png",
        "//server/share/图.png",
        "图.png",
        "",
    ]
    .join("\n");
    desk.put(".xhot-open", lines);
    let expected = [Change::Shelve(picture), Change::Wanted(note)];
    assert_eq!(library.poll(), expected);
}

#[test]
fn saving_never_swaps_text_behind_the_editor() {
    let desk = Desk::new("no-swap");
    let mut library = desk.open();
    let id = write(&mut library, "标题\n一");
    desk.put("标题.md", "标题\n别人");
    library.rename(id, "名字").unwrap();
    library.file(id).unwrap();
    assert_eq!(library.text(id), "标题\n一");
    assert_eq!(library.poll(), [Change::Reloaded(id)]);
    assert_eq!(library.text(id), "标题\n别人");
}

// 不该碰的

#[test]
fn unreadable_and_unrelated_files_are_left_alone() {
    let desk = Desk::new("alone");
    let gbk = [0xb1, 0xca, 0xbc, 0xc7];
    desk.put("乱码.md", gbk);
    desk.put("图片.png", "图");
    desk.put("._笔记.md", "苹果的附带文件");
    fs::create_dir(desk.path("文件夹.md")).unwrap();
    fs::create_dir(desk.path("子目录")).unwrap();
    desk.put("子目录/里面.md", "里面");
    let before = desk.files();
    let mut library = desk.open();
    assert!(library.search("").is_empty());
    library.save().unwrap();
    library.poll();
    assert_eq!(desk.files(), before);
    assert_eq!(fs::read(desk.path("乱码.md")).unwrap(), gbk);

    // 后来变得能读了，就收进来。
    desk.put("乱码.md", "转好了");
    library.poll();
    assert_eq!(library.search("").len(), 1);

    // 打开着的变得读不懂：不动它，我们的另存。
    let id = library.search("")[0].id;
    library.activate(id);
    desk.put("乱码.md", gbk);
    assert_eq!(library.poll(), []);
    library.edit(id, "接着写".into());
    library.save().unwrap();
    assert_eq!(fs::read(desk.path("乱码.md")).unwrap(), gbk);
    assert_eq!(library.file(id).unwrap(), desk.path("乱码 2.md"));
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    use std::os::unix::fs::symlink;
    let desk = Desk::new("symlink");
    let outside = desk.root.join("外面.md");
    fs::write(&outside, "外面").unwrap();
    symlink(&outside, desk.path("链接.md")).unwrap();
    symlink(&outside, desk.path(".xhot-notes.tmp")).unwrap();
    let mut library = desk.open();
    assert!(library.search("").is_empty());
    write(&mut library, "链接");
    assert_eq!(desk.files(), ["链接 2.md", "链接.md"]);

    // 笔记被换成了指向外面的链接。
    let id = library.active();
    fs::remove_file(desk.path("链接 2.md")).unwrap();
    symlink(&outside, desk.path("链接 2.md")).unwrap();
    library.edit(id, "链接\n改".into());
    library.save().unwrap();
    assert_eq!(fs::read_to_string(&outside).unwrap(), "外面");
    assert_eq!(desk.get("链接 3.md"), "链接\n改");
}

#[test]
fn broken_state_is_set_aside() {
    let desk = Desk::new("broken-state");
    let mut library = desk.open();
    write(&mut library, "一");
    let id = write(&mut library, "二");
    library.rename(id, "手动").unwrap();
    for round in 1..3 {
        fs::write(desk.state(), "{坏").unwrap();
        let library = desk.open();
        let mut names: Vec<_> = library.search("").into_iter().map(|it| it.title).collect();
        names.sort();
        assert_eq!(names, ["一", "手动"]);
        assert_eq!(library.tabs().len(), 1, "开着最近的一篇");
        let backup = desk.root.join(format!("state/notes.broken-{round}.json"));
        assert_eq!(fs::read_to_string(backup).unwrap(), "{坏");
    }
}

// 标签

#[test]
fn each_folder_keeps_its_own_tabs() {
    let desk = Desk::new("folders");
    let state = desk.root.join("state");
    let open = |name: &str| Library::open(&desk.root.join(name), &state);
    let mut home = open("home");
    write(&mut home, "一");
    write(&mut home, "二");
    write(&mut open("work"), "别处");
    assert_eq!(titles(&open("home")), ["一", "二"]);
}

#[test]
fn tabs_survive_a_restart() {
    let desk = Desk::new("tabs");
    let mut library = desk.open();
    let first = library.active();
    library.edit(first, "甲".into());
    library.save().unwrap();
    let [b, c, d] = ["乙", "丙", "丁"].map(|text| write(&mut library, text));
    library.reorder(d, 0);
    library.activate(b);
    library.close(c);
    // 不正常退出：没有再调用 save。
    drop(library);
    let mut library = desk.open();
    assert_eq!(titles(&library), ["丁", "甲", "乙"]);
    assert_eq!(library.title(library.active()), "乙");
    assert!(desk.path("丙.md").exists(), "关闭不删除");
    let c = library.search("丙")[0].id;
    library.activate(c);
    assert_eq!(titles(&library), ["丁", "甲", "乙", "丙"]);
}

#[test]
fn closing_saves_and_leaves_one_blank() {
    let desk = Desk::new("close");
    let mut library = desk.open();
    let id = library.active();
    library.edit(id, "没来得及保存".into());
    library.close(id);
    assert_eq!(desk.files(), ["没来得及保存.md"]);
    assert_eq!(titles(&library), [""]);
    let blank = library.active();
    library.close(blank);
    assert_eq!(library.notes.len(), 2, "关掉的空笔记不攒着");
}

#[test]
fn duplicates_sit_next_to_the_original() {
    let desk = Desk::new("duplicate");
    let mut library = desk.open();
    let id = library.active();
    library.edit(id, "# 标题\n正文".into());
    write(&mut library, "后面");
    let copy = library.duplicate(id, "副本").unwrap();
    assert_eq!(library.active(), copy);
    assert_eq!(titles(&library), ["标题", "标题 副本", "后面"]);
    library.duplicate(id, "副本").unwrap();
    library.duplicate(copy, "副本").unwrap();
    assert_eq!(
        titles(&library),
        ["标题", "标题 副本 2", "标题 副本", "标题 副本 3", "后面"]
    );
    assert_eq!(desk.get("标题 副本 3.md"), "# 标题\n正文");

    fail(Step::Write, ErrorKind::StorageFull);
    assert!(library.duplicate(id, "副本").is_err());
    assert_eq!(library.tabs().len(), 5);
}

#[test]
fn deleting_uses_the_trash_and_can_be_undone() {
    let desk = Desk::new("delete");
    let mut library = desk.open();
    let first = library.active();
    library.edit(first, "甲".into());
    let b = write(&mut library, "乙\n正文");
    write(&mut library, "丙");
    library.rename(b, "手动").unwrap();
    library.edit(b, "乙\n最新".into());
    library.delete(b).unwrap();
    let trashed = fs::read_to_string(desk.root.join("trash/手动.md")).unwrap();
    assert_eq!(trashed, "乙\n最新");
    assert_eq!(titles(&library), ["甲", "丙"]);
    assert_eq!(library.poll(), [], "自己删的不算");

    fail(Step::Write, ErrorKind::StorageFull);
    assert!(library.restore().is_err());
    recover();
    assert_eq!(library.restore().unwrap(), Some(b));
    assert_eq!(titles(&library), ["甲", "手动", "丙"]);
    assert_eq!(library.active(), b);
    assert_eq!(desk.get("手动.md"), "乙\n最新");
    assert_eq!(library.restore().unwrap(), None);
    assert_eq!(library.poll(), []);
}

#[test]
fn undoing_the_last_deletion_drops_the_filler() {
    let desk = Desk::new("filler");
    let mut library = desk.open();
    let id = write(&mut library, "唯一");
    let blank = library.tabs()[0];
    library.close(blank);
    library.delete(id).unwrap();
    assert_eq!(titles(&library), [""]);
    // 名字被占了也不覆盖。
    desk.put("唯一.md", "后来的");
    library.restore().unwrap();
    assert_eq!(titles(&library), ["唯一"]);
    assert_eq!(desk.get("唯一.md"), "后来的");
    assert_eq!(desk.get("唯一 2.md"), "唯一");
}

#[test]
fn a_failing_trash_changes_nothing() {
    let desk = Desk::new("trash-fails");
    let mut library = desk.open();
    let id = write(&mut library, "笔记");
    library.discard = Box::new(|_| Err(ErrorKind::PermissionDenied.into()));
    assert!(library.delete(id).is_err());
    assert!(library.tabs().contains(&id));
    assert_eq!(desk.get("笔记.md"), "笔记");
}

#[test]
fn deleting_keeps_what_others_just_wrote() {
    let desk = Desk::new("delete-latest");
    let mut library = desk.open();
    let id = write(&mut library, "笔记\n旧");
    desk.put("笔记.md", "笔记\n别人刚写的");
    library.delete(id).unwrap();
    library.restore().unwrap();
    assert_eq!(library.text(id), "笔记\n别人刚写的");
}

// 搜索

#[test]
fn search_ranks_titles_then_recent() {
    let desk = Desk::new("search");
    let old = SystemTime::now() - Duration::from_secs(1000);
    for (n, (file, text)) in [
        ("1.md", "# Rust 笔记\n正文"),
        ("2.md", "# 甲\n今天学 RUST，很有意思"),
        ("3.md", "# 乙\n也学 rust"),
        ("4.md", "# 丙\n无关"),
    ]
    .into_iter()
    .enumerate()
    {
        desk.put(file, text);
        let file = fs::File::options().write(true).open(desk.path(file));
        let modified = old + Duration::from_secs(n as u64);
        file.unwrap().set_modified(modified).unwrap();
    }
    let library = desk.open();
    let ids = |query: &str| -> Vec<_> {
        let found = library.search(query).into_iter();
        found.map(|it| it.title).collect()
    };
    assert_eq!(ids(""), ["4", "3", "2", "1"]);
    // 名字是「1」，标题里的 Rust 算正文。
    assert_eq!(ids(" Rust "), ["3", "2", "1"]);
    assert_eq!(ids("4"), ["4"]);
    assert!(ids("没有").is_empty());
    let hit = &library.search("rust")[1];
    assert_eq!(hit.excerpt, "今天学 RUST，很有意思");
    assert_eq!(hit.path, desk.path("2.md"));
    assert_eq!(hit.modified, old + Duration::from_secs(1));

    let mut library = library;
    write(&mut library, "# 学 rust\n开头");
    write(&mut library, "# 最新\nrust 在正文");
    let found = library.search("RUST");
    assert_eq!(found[0].title, "学 rust");
    assert_eq!(found[0].excerpt, "开头");
    assert_eq!(found[1].title, "最新");
}

#[test]
fn excerpts_centre_on_the_hit() {
    let long = format!("标题\n{}İ目标{}", "前".repeat(50), "后".repeat(200));
    let excerpt = excerpt(&long, "标题", "目标");
    assert!(excerpt.starts_with("…前"));
    assert!(excerpt.contains("前İ目标后"));
    assert!(excerpt.chars().count() <= 81);
}

// 性能：`cargo test --release -p xhot-notes measure -- --ignored --nocapture`

#[test]
#[ignore = "只用来测量"]
fn measure() {
    let desk = Desk::new("measure");
    for n in 0..500 {
        let line = format!("第 {n} 篇的正文，some English words too.\n");
        desk.put(
            &format!("笔记 {n}.md"),
            format!("# 笔记 {n}\n{}", line.repeat(60)),
        );
    }
    let report = |what: &str, rounds: u32, work: &mut dyn FnMut()| {
        let mut times: Vec<_> = (0..rounds)
            .map(|_| {
                let start = Instant::now();
                work();
                start.elapsed()
            })
            .collect();
        times.sort();
        let last = times.len() - 1;
        println!("{what}：中位 {:?}，最慢 {:?}", times[last / 2], times[last]);
    };
    report("打开 500 篇", 5, &mut || drop(desk.open()));
    let mut library = desk.open();
    library.poll();
    report("poll，没有变化", 500, &mut || {
        assert!(library.poll().is_empty())
    });
    let mut n = 0;
    report("poll，一篇被改", 100, &mut || {
        n += 1;
        desk.put("笔记 7.md", format!("# 笔记 7\n{n}"));
        assert_eq!(library.poll().len(), 1);
    });
    let id = library.active();
    report("改一篇并保存，10 KB", 100, &mut || {
        n += 1;
        library.edit(id, format!("# 固定标题\n{n}\n{}", "字".repeat(3400)));
        library.save().unwrap();
    });
    report("搜索正文，全部命中", 50, &mut || {
        assert!(library.search("english").len() > 400);
    });
}
