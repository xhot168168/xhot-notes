//! 编辑器和笔记库有没有对上。用假的鼠标和临时目录。

use std::fs;

use gpui::{TestAppContext, VisualTestContext};

use super::*;
use crate::notch::Mouse;
use crate::notch::cover::Cover;

struct Nobody;

impl Eyes for Nobody {
    fn mouse(&mut self) -> Mouse {
        Mouse::default()
    }

    fn screens(&mut self) -> Vec<Screen> {
        Vec::new()
    }

    fn cover(&mut self, _: &Screen) -> Cover {
        Cover::default()
    }
}

struct Bench {
    root: PathBuf,
    shell: Entity<Shell>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Bench {
    fn new<'a>(name: &str, cx: &'a mut TestAppContext) -> (Self, &'a mut VisualTestContext) {
        let root =
            std::env::temp_dir().join(format!("xhot-notes-ui-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folders = Folders {
            notes: root.join("notes"),
            state: root.clone(),
        };
        // 不注册全局快捷键，免得测试时占用真的。
        let settings = Settings {
            hotkey: None,
            ..Settings::default()
        };
        let (calls, _) = mpsc::unbounded();
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(folders, settings, Box::new(Nobody), calls, window, cx)
        });
        (Self { root, shell }, cx)
    }

    fn note(&self, file: &str) -> PathBuf {
        self.root.join("notes").join(file)
    }

    /// 像用户输入那样改掉整篇。
    fn write(&self, text: &str, cx: &mut VisualTestContext) {
        self.shell.update_in(cx, |shell, window, cx| {
            shell
                .editor
                .update(cx, |editor, cx| editor.set_text(text, cx));
            shell.on_edit(window, cx);
        });
    }

    fn save(&self, cx: &mut VisualTestContext) {
        self.shell.update(cx, |shell, cx| shell.save(cx));
    }

    fn check(&self, cx: &mut VisualTestContext) {
        self.shell.update_in(cx, |shell, window, cx| {
            shell.polled -= POLL;
            shell.check_notes(window, cx);
        });
    }

    fn shown(&self, cx: &mut VisualTestContext) -> String {
        self.shell
            .read_with(cx, |shell, cx| shell.editor.read(cx).text())
    }
}

#[gpui::test]
fn typing_is_saved_shortly_after(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("typing", cx);
    bench.write("# 买菜\n番茄", cx);
    cx.executor().advance_clock(SAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(bench.note("买菜.md")).unwrap(),
        "# 买菜\n番茄"
    );
}

#[gpui::test]
fn outside_edits_reach_the_editor(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("outside", cx);
    bench.write("# 买菜\n番茄", cx);
    bench.save(cx);
    fs::write(bench.note("买菜.md"), "# 买菜\n番茄和鸡蛋").unwrap();
    bench.check(cx);
    assert_eq!(bench.shown(cx), "# 买菜\n番茄和鸡蛋");
}

#[gpui::test]
fn typing_after_a_note_vanished_never_lands_in_another(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("vanish", cx);
    bench.write("# 甲\n甲的内容", cx);
    bench.shell.update(cx, |shell, cx| {
        shell.library.create("# 乙\n乙的内容");
        shell.show_active(cx);
    });
    bench.save(cx);
    assert_eq!(bench.shown(cx), "# 乙\n乙的内容");

    fs::remove_file(bench.note("乙.md")).unwrap();
    // 连着两次都不在才算删了。
    bench.check(cx);
    bench.check(cx);
    assert_eq!(bench.shown(cx), "# 甲\n甲的内容");

    bench.write("# 甲\n接着写", cx);
    bench.save(cx);
    assert_eq!(
        fs::read_to_string(bench.note("甲.md")).unwrap(),
        "# 甲\n接着写"
    );
    assert!(!bench.note("乙.md").exists());
}

#[cfg(unix)]
#[gpui::test]
fn failed_saves_are_retried(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let (bench, cx) = Bench::new("retry", cx);
    bench.write("# 买菜", cx);
    bench.save(cx);
    let allow = |mode| {
        fs::set_permissions(bench.root.join("notes"), fs::Permissions::from_mode(mode)).unwrap();
    };
    allow(0o500);
    bench.write("# 买菜\n番茄", cx);
    bench.save(cx);
    allow(0o700);
    bench.check(cx);
    cx.executor().advance_clock(SAVE_RETRY * 2);
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(bench.note("买菜.md")).unwrap(),
        "# 买菜\n番茄"
    );
}
