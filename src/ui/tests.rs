//! 面板里的完整流程。用假的鼠标和临时目录，不碰用户的废纸篓、全局快捷键和登录项。

use std::cell::Cell;
use std::fs;
use std::rc::Rc;

use gpui::{
    Entity, Modifiers, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase,
    VisualTestContext,
};
use xhot_ui::{Accent, Appearance, Theme};

use super::all_notes::AllNotesEvent;
use super::tabs::TabEvent;
use super::toast::Toast;
#[cfg(unix)]
use super::writing::SAVE_RETRY;
use super::writing::{Failure, POLL, Saved, file_of};
use super::*;
use crate::notch::cover::Cover;
use crate::notch::{Cursor, Mouse, Screen};
use crate::notes::NoteId;
use crate::settings::{PanelSize, Settings, Summon};
use crate::shelf::Shelf;

/// 鼠标停在哪，没有就是不在屏幕上；和一共按过几次。
#[derive(Clone, Default)]
struct Nobody(Rc<Cell<Option<(f32, f32)>>>, Rc<Cell<u32>>);

impl Eyes for Nobody {
    fn mouse(&mut self) -> Mouse {
        let at = self.0.get().map(|at| Cursor {
            screen: "屏".into(),
            at,
        });
        Mouse {
            at,
            clicks: self.1.get(),
            ..Mouse::default()
        }
    }

    fn screens(&mut self) -> Vec<Screen> {
        vec![Screen {
            id: "屏".into(),
            name: "屏".into(),
            size: (1440., 900.),
            notch: None,
            menu_bar: 0.,
            primary: true,
        }]
    }

    fn cover(&mut self, _: &Screen) -> Cover {
        Cover::default()
    }
}

struct Bench {
    root: PathBuf,
    shell: Entity<Shell>,
    mouse: Nobody,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Bench {
    fn new<'a>(name: &str, cx: &'a mut TestAppContext) -> (Self, &'a mut VisualTestContext) {
        Self::with(name, |_, _| {}, cx)
    }

    /// `prepare` 在打开之前改设置、放文件。
    fn with<'a>(
        name: &str,
        prepare: impl FnOnce(&std::path::Path, &mut Settings),
        cx: &'a mut TestAppContext,
    ) -> (Self, &'a mut VisualTestContext) {
        let root =
            std::env::temp_dir().join(format!("xhot-notes-ui-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folders = Folders {
            notes: root.join("notes"),
            state: root.clone(),
        };
        // 不注册全局快捷键，免得测试时占用真的。
        let mut settings = Settings {
            hotkey: None,
            lang: Some(Lang::Zh),
            ..Settings::default()
        };
        fs::create_dir_all(&folders.notes).unwrap();
        prepare(&root, &mut settings);
        cx.update(bind_keys);
        let (calls, _) = mpsc::unbounded();
        let mouse = Nobody::default();
        let eyes = Box::new(mouse.clone());
        let (shell, cx) =
            cx.add_window_view(|window, cx| Shell::new(folders, settings, eyes, calls, window, cx));
        (Self { root, shell, mouse }, cx)
    }

    /// 展开并点进去，把动画走完。
    fn open(&self, cx: &mut VisualTestContext) {
        self.shell.update_in(cx, |shell, window, cx| {
            shell.toggle(window, cx);
            assert!(shell.is_open());
            for _ in 0..200 {
                shell.notch.tick(0.02);
            }
        });
        self.settle(cx);
    }

    /// 换了尺寸之后，把刘海的动画走完。
    fn open_fully(&self, cx: &mut VisualTestContext) {
        self.shell.update_in(cx, |shell, window, cx| {
            shell.watch(window, cx);
            for _ in 0..200 {
                shell.notch.tick(0.02);
            }
        });
        self.settle(cx);
    }

    /// 页面滑动按真实时间走，等它停。
    fn settle(&self, cx: &mut VisualTestContext) {
        self.shell.update(cx, |shell, cx| {
            shell.finish_slide();
            cx.notify();
        });
        cx.run_until_parked();
    }

    fn page(&self, cx: &mut VisualTestContext) -> Page {
        self.shell.read_with(cx, |shell, _| shell.page())
    }

    fn toast(&self, cx: &mut VisualTestContext) -> Option<String> {
        self.shell
            .read_with(cx, |shell, _| Some(shell.toast.as_ref()?.text.to_string()))
    }

    /// 新建几篇存好，返回按标签顺序的编号，停在最后一篇。
    fn fill(&self, titles: &[&str], cx: &mut VisualTestContext) -> Vec<NoteId> {
        for (at, title) in titles.iter().enumerate() {
            if at > 0 {
                self.shell
                    .update_in(cx, |shell, window, cx| shell.new_note(window, cx));
            }
            self.write(title, cx);
        }
        self.save(cx);
        self.shell
            .read_with(cx, |shell, _| shell.library.tabs().to_vec())
    }

    fn active(&self, cx: &mut VisualTestContext) -> NoteId {
        self.shell.read_with(cx, |shell, _| shell.library.active())
    }

    fn change(&self, cx: &mut VisualTestContext, change: impl FnOnce(&mut Settings)) {
        self.shell.update_in(cx, |shell, window, cx| {
            shell.change_settings(change, window, cx);
        });
        cx.run_until_parked();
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
        self.shell.update(cx, |shell, cx| {
            shell.save(cx);
        });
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

fn read(file: PathBuf) -> String {
    fs::read_to_string(file).unwrap_or_default()
}

fn wait(milliseconds: u64, cx: &mut VisualTestContext) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(milliseconds));
    cx.run_until_parked();
}

#[gpui::test]
fn typing_is_saved_half_a_second_after_the_last_key(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("typing", cx);
    bench.write("# 买菜", cx);
    wait(400, cx);
    bench.write("# 买菜\n番茄", cx);
    wait(490, cx);
    assert!(!bench.note("买菜.md").exists(), "还没停够半秒");
    wait(20, cx);
    assert_eq!(read(bench.note("买菜.md")), "# 买菜\n番茄");
}

#[gpui::test]
fn every_way_of_switching_saves_first(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("switch", cx);
    let ids = bench.fill(&["甲", "乙", "丙"], cx);
    bench.open(cx);
    type Switch<'a> = (&'a str, &'a dyn Fn(&mut VisualTestContext));
    let on_tab = |event: TabEvent, cx: &mut VisualTestContext| {
        bench.shell.update(cx, |shell, cx| shell.on_tab(&event, cx));
    };
    let ways: [Switch; 7] = [
        ("点标签", &|cx| on_tab(TabEvent::Activate(ids[1]), cx)),
        ("Ctrl+Tab", &|cx| cx.simulate_keystrokes("ctrl-tab")),
        ("左右滑", &|cx| {
            slide_over_editor(&[(0., 0.)], TouchPhase::Started, cx);
            slide_over_editor(&[(12., 0.); 30], TouchPhase::Moved, cx);
            slide_over_editor(&[(0., 0.)], TouchPhase::Ended, cx);
        }),
        ("全部笔记", &|cx| {
            bench.shell.update_in(cx, |shell, window, cx| {
                shell.on_all_notes(AllNotesEvent::Open(ids[0]), window, cx);
            });
        }),
        ("新建", &|cx| cx.simulate_keystrokes(&main_key("n"))),
        ("复制", &|cx| on_tab(TabEvent::Duplicate(ids[0]), cx)),
        ("关闭", &|cx| cx.simulate_keystrokes(&main_key("w"))),
    ];
    for (name, switch) in ways {
        // 每次都从丙出发，接着写几个字。
        on_tab(TabEvent::Activate(ids[2]), cx);
        let text = format!("丙\n{name}之前写的");
        bench.write(&text, cx);
        assert_ne!(read(bench.note("丙.md")), text);
        switch(cx);
        assert_ne!(bench.active(cx), ids[2], "{name}");
        assert_eq!(read(bench.note("丙.md")), text, "{name}");
        let waiting = bench
            .shell
            .read_with(cx, |shell, _| shell.pending_save.is_some());
        assert!(!waiting, "{name}：已经存过，不用再等");
    }
}

#[gpui::test]
fn dragging_a_tab_out_takes_the_latest_words(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("drag-latest", cx);
    let ids = bench.fill(&["甲"], cx);
    bench.open(cx);
    bench.write("甲\n刚打的字", cx);
    let shell = bench.shell.downgrade();
    let file = cx.update(|_, cx| file_of(&shell, ids[0], cx)).unwrap();
    assert_eq!(read(file), "甲\n刚打的字");
    let waiting = bench
        .shell
        .read_with(cx, |shell, _| shell.pending_save.is_some());
    assert!(!waiting);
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
fn notes_from_assistants_open_first_without_interrupting(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("wanted", cx);
    let leave = |name: &str| {
        fs::write(bench.note(&format!("{name}.md")), format!("# {name}")).unwrap();
        fs::write(bench.note(".xhot-open"), format!("{name}.md\n")).unwrap();
    };
    let titles = |cx: &mut VisualTestContext| {
        bench.shell.read_with(cx, |shell, _| {
            let tabs = shell.library.tabs().iter();
            tabs.map(|id| shell.title(*id)).collect::<Vec<_>>()
        })
    };
    bench.write("# 甲", cx);
    leave("乙");
    bench.check(cx);
    assert_eq!(titles(cx), ["乙", "甲"]);
    assert_eq!(bench.shown(cx), "# 乙");
    assert_eq!(read(bench.note("甲.md")), "# 甲", "切走前先存好");

    bench.open(cx);
    leave("丙");
    bench.check(cx);
    assert_eq!(titles(cx), ["丙", "乙", "甲"]);
    assert_eq!(bench.shown(cx), "# 乙", "正在用面板，不切走");
}

#[gpui::test]
fn files_from_assistants_wait_on_the_shelf_without_turning_the_page(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("handed", cx);
    bench.open(cx);
    bench.shell.update_in(cx, |shell, window, cx| {
        shell.go(Page::Settings, window, cx);
    });
    let picture = bench.root.join("图.png");
    fs::write(&picture, "图").unwrap();
    fs::write(bench.note(".xhot-open"), picture.to_str().unwrap()).unwrap();
    bench.check(cx);
    assert_eq!(bench.page(cx), Page::Settings);
    let held = Shelf::load(&bench.root);
    assert_eq!(held.files(), [picture]);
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

/// macOS 用 Cmd，其他用 Ctrl。
fn main_key(key: &str) -> String {
    let held = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{held}-{key}")
}

#[gpui::test]
fn shortcuts_open_pages_and_escape_steps_back(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("shortcuts", cx);
    bench.open(cx);
    for (key, page) in [("p", Page::AllNotes), (",", Page::Settings)] {
        cx.simulate_keystrokes(&main_key(key));
        bench.settle(cx);
        assert_eq!(bench.page(cx), page);
        cx.simulate_keystrokes("escape");
        bench.settle(cx);
        assert_eq!(bench.page(cx), Page::Notes);
        let open = bench.shell.read_with(cx, |shell, _| shell.is_open());
        assert!(open, "先返回，不收面板");
    }
    // 回来以后接着能打字。
    cx.simulate_input("买菜");
    assert_eq!(bench.shown(cx), "买菜");
    cx.simulate_keystrokes("escape");
    let open = bench.shell.read_with(cx, |shell, _| shell.is_open());
    assert!(!open);
}

#[gpui::test]
fn tabs_can_be_driven_from_the_keyboard(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("tab-keys", cx);
    let ids = bench.fill(&["甲", "乙", "丙"], cx);
    bench.open(cx);
    cx.simulate_keystrokes("ctrl-tab");
    assert_eq!(bench.active(cx), ids[0], "到头从另一头接着");
    cx.simulate_keystrokes("ctrl-tab");
    assert_eq!(bench.shown(cx), "乙");
    cx.simulate_keystrokes("ctrl-shift-tab");
    assert_eq!(bench.shown(cx), "甲");
    cx.simulate_keystrokes(&main_key("n"));
    assert_eq!(bench.shown(cx), "");
    cx.simulate_keystrokes(&main_key("w"));
    let tabs = bench
        .shell
        .read_with(cx, |shell, _| shell.library.tabs().to_vec());
    assert_eq!(tabs, ids, "关的是刚新建的那个，面板还开着");
    assert!(bench.shell.read_with(cx, |shell, _| shell.is_open()));
}

#[gpui::test]
fn a_written_note_comes_back_whole(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("undo-written", cx);
    bench.open(cx);
    bench.write("# 甲\n甲的内容", cx);
    bench.shell.update(cx, |shell, cx| {
        shell.on_tab(&TabEvent::New, cx);
        shell.on_tab(&TabEvent::Reorder(shell.library.active(), 0), cx);
    });
    bench.write("# 乙\n乙的内容", cx);
    let note = bench.shell.read_with(cx, |shell, _| shell.library.active());
    // 没等自动保存就删，最后打的字也要能找回来。
    bench
        .shell
        .update(cx, |shell, cx| shell.on_tab(&TabEvent::Delete(note), cx));
    assert!(!bench.note("乙.md").exists());
    assert!(bench.root.join("trash/乙.md").exists());
    assert_eq!(bench.shown(cx), "# 甲\n甲的内容");

    bench
        .shell
        .update_in(cx, |shell, window, cx| shell.undo_delete(window, cx));
    assert_eq!(bench.shown(cx), "# 乙\n乙的内容");
    assert_eq!(
        fs::read_to_string(bench.note("乙.md")).unwrap(),
        "# 乙\n乙的内容"
    );
    let first = bench
        .shell
        .read_with(cx, |shell, _| shell.library.tabs()[0]);
    assert_eq!(first, note, "回到原来的位置");
}

#[gpui::test]
fn deleting_can_be_undone_from_the_toast(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("undo", cx);
    let ids = bench.fill(&["甲"], cx);
    bench.open(cx);
    // 只删没有文件的空笔记：删有文件的会真的丢进用户的废纸篓。
    cx.simulate_keystrokes(&main_key("n"));
    let blank = bench.active(cx);
    bench
        .shell
        .update(cx, |shell, cx| shell.on_tab(&TabEvent::Delete(blank), cx));
    assert_eq!(bench.active(cx), ids[0]);
    assert_eq!(bench.toast(cx).unwrap(), "已删除「新笔记」");
    bench
        .shell
        .update_in(cx, |shell, window, cx| shell.undo_delete(window, cx));
    assert_eq!(bench.active(cx), blank, "回到原来的标签");
}

#[gpui::test]
fn the_undo_bar_shrinks_evenly_and_waits_for_the_mouse(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("countdown", cx);
    bench.open(cx);
    bench.open_fully(cx);
    bench.shell.update(cx, |shell, cx| {
        shell.say("没有撤销的".into(), false, cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("countdown").is_none());
    bench.shell.update(cx, |shell, cx| {
        shell.say("已删除「甲」".into(), true, cx);
    });
    let bar = |after: u64, cx: &mut VisualTestContext| {
        wait(after, cx);
        bench.shell.update(cx, |shell, cx| {
            // 淡入按真实时间走，直接让它走完。
            for _ in 0..100 {
                shell.toast.as_mut().unwrap().tick(0.02);
            }
            cx.notify();
        });
        cx.run_until_parked();
        cx.debug_bounds("countdown").unwrap()
    };
    let full = bar(0, cx);
    for part in [0.8, 0.6] {
        let now = bar(1_000, cx);
        assert_eq!(now.left(), full.left(), "左端不动");
        let rest = now.size.width / full.size.width;
        assert!((rest - part).abs() < 0.02, "{rest}");
    }
    bench
        .shell
        .update(cx, |shell, cx| shell.hover_toast(true, cx));
    let held = bar(0, cx);
    assert_eq!(bar(9_000, cx), held, "鼠标停在上面就不走");
    bench
        .shell
        .update(cx, |shell, cx| shell.hover_toast(false, cx));
    assert_eq!(bar(0, cx), held, "从停住的地方接着走");
    let leaving = |cx: &mut VisualTestContext| {
        bench.shell.read_with(cx, |shell, _| {
            shell.toast.as_ref().is_none_or(Toast::is_leaving)
        })
    };
    assert!(bar(2_900, cx).size.width < full.size.width * 0.04);
    assert!(!leaving(cx));
    wait(200, cx);
    assert!(leaving(cx), "条走完，提示就走");
}

#[gpui::test]
fn toasts_leave_after_a_while(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("toast", cx);
    bench.shell.update(cx, |shell, cx| {
        shell.say("收着时说的".into(), false, cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(20));
    assert!(bench.toast(cx).is_some(), "没展开时不计时");
    bench.open(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(4));
    cx.run_until_parked();
    let leaving = |cx: &mut VisualTestContext| {
        bench.shell.update(cx, |shell, _| {
            shell.toast.as_mut().is_none_or(|toast| {
                for _ in 0..200 {
                    toast.tick(0.02);
                }
                toast.is_gone()
            })
        })
    };
    assert!(!leaving(cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    assert!(leaving(cx));
}

#[gpui::test]
fn search_finds_and_opens_a_closed_note(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("search", cx);
    let ids = bench.fill(&["# 买菜\n番茄和鸡蛋", "# 周报\n番茄钟", "# 灵感"], cx);
    bench
        .shell
        .update(cx, |shell, cx| shell.on_tab(&TabEvent::Close(ids[0]), cx));
    bench.open(cx);
    cx.simulate_keystrokes(&main_key("p"));
    bench.settle(cx);
    cx.simulate_input("番茄和");
    cx.simulate_keystrokes("down down up enter");
    bench.settle(cx);
    assert_eq!(bench.page(cx), Page::Notes);
    assert_eq!(bench.active(cx), ids[0]);
    assert_eq!(bench.shown(cx), "# 买菜\n番茄和鸡蛋");

    // 每次打开都从头找起，没有结果时回车什么也不做。
    cx.simulate_keystrokes(&main_key("p"));
    bench.settle(cx);
    let query = bench
        .shell
        .read_with(cx, |shell, cx| shell.all_notes.read(cx).query(cx));
    assert_eq!(query, "");
    cx.simulate_input("没有这个");
    cx.simulate_keystrokes("enter");
    assert_eq!(bench.page(cx), Page::AllNotes);
}

#[gpui::test]
fn language_and_theme_apply_at_once_and_are_saved(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("theme", cx);
    bench.open(cx);
    cx.simulate_keystrokes(&main_key(","));
    bench.settle(cx);
    bench.change(cx, |settings| {
        settings.lang = Some(Lang::En);
        settings.appearance = Some(Appearance::Dark);
        settings.accent = Accent::Orange;
    });
    bench.shell.read_with(cx, |shell, _| {
        assert_eq!(shell.texts().settings, "Settings");
        assert_eq!(shell.target, Theme::new(Appearance::Dark, Accent::Orange));
        assert_eq!(&Settings::load(&bench.root), shell.settings());
    });
}

/// 点一下有 `debug_selector` 的控件。
fn click_on(name: &'static str, cx: &mut VisualTestContext) {
    let area = cx
        .debug_bounds(name)
        .unwrap_or_else(|| panic!("没有画出 {name}"));
    cx.simulate_click(area.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn choices_with_the_same_word_do_not_move_together(cx: &mut TestAppContext) {
    let texts = crate::i18n::texts(Lang::Zh);
    assert_eq!(Lang::Zh.name(), texts.sizes[1], "两组里都有「中」");
    let (bench, cx) = Bench::new("same-word", cx);
    bench.open(cx);
    bench.change(cx, |settings| settings.panel = PanelSize::Small);
    cx.simulate_keystrokes(&main_key(","));
    bench.settle(cx);
    let now = |cx: &mut VisualTestContext| {
        bench
            .shell
            .read_with(cx, |shell, _| shell.settings().clone())
    };

    let before = now(cx);
    click_on("panel-1", cx);
    let medium = Settings {
        panel: PanelSize::Medium,
        ..before.clone()
    };
    assert_eq!(now(cx), medium, "只有尺寸变");

    bench.change(cx, |settings| settings.panel = PanelSize::Small);
    click_on("lang-0", cx);
    assert_eq!(now(cx), before, "点语言不动尺寸");
    click_on("lang-1", cx);
    let english = Settings {
        lang: Some(Lang::En),
        ..before
    };
    assert_eq!(now(cx), english, "只有语言变");
}

#[gpui::test]
fn the_copied_prompt_carries_the_whole_skill(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("agent-prompt", cx);
    bench.open(cx);
    cx.simulate_keystrokes(&main_key(","));
    bench.settle(cx);
    let skill = include_str!("../../skills/xhot-notes/SKILL.md");
    assert!(!skill.contains("````"), "会提前结束提示词里的代码块");
    for lang in [Lang::Zh, Lang::En] {
        bench.change(cx, |settings| settings.lang = Some(lang));
        bench.shell.update(cx, |shell, cx| {
            shell.settings_page.scroll.scroll_to_bottom();
            cx.notify();
        });
        bench.settle(cx);
        click_on("copy-prompt", cx);
        let copied = cx.read_from_clipboard().and_then(|it| it.text()).unwrap();
        let texts = crate::i18n::texts(lang);
        assert!(copied.starts_with(texts.agent_prompt));
        assert!(copied.contains(skill));
        assert_eq!(bench.toast(cx).as_deref(), Some(texts.agent_copied));
    }
}

#[gpui::test]
fn changing_the_folder_saves_first_and_moves_nothing(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("folder", cx);
    let other = bench.root.join("other");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("别处.md"), "# 别处").unwrap();
    bench.open(cx);
    bench.write("# 买菜\n还没存", cx);
    let go = |dir: Option<PathBuf>, cx: &mut VisualTestContext| {
        bench.shell.update_in(cx, |shell, window, cx| {
            shell.change_notes_dir(dir, window, cx);
        });
        cx.run_until_parked();
    };
    go(Some(other.clone()), cx);
    assert_eq!(bench.shown(cx), "# 别处");
    assert_eq!(
        fs::read_to_string(bench.note("买菜.md")).unwrap(),
        "# 买菜\n还没存"
    );
    assert_eq!(fs::read_dir(&other).unwrap().count(), 1, "不留下试写的文件");
    assert_eq!(Settings::load(&bench.root).notes_dir, Some(other.clone()));

    // 用不了的位置：留在原处并说明。
    fs::write(bench.root.join("file"), "").unwrap();
    go(Some(bench.root.join("file")), cx);
    assert!(bench.toast(cx).unwrap().contains("用不了"));
    assert_eq!(bench.shown(cx), "# 别处");
    assert_eq!(Settings::load(&bench.root).notes_dir, Some(other));

    go(None, cx);
    assert_eq!(bench.shown(cx), "# 买菜\n还没存");
    assert_eq!(Settings::load(&bench.root).notes_dir, None);
}

#[gpui::test]
fn picking_a_folder_folds_the_panel_and_returns_to_settings(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("picker", cx);
    let other = bench.root.join("other");
    fs::create_dir_all(&other).unwrap();
    bench.open(cx);
    cx.simulate_keystrokes(&main_key(","));
    bench.settle(cx);
    bench
        .shell
        .update_in(cx, |shell, window, cx| shell.pick_notes_dir(window, cx));
    assert!(!bench.shell.read_with(cx, |shell, _| shell.is_open()));
    let chosen = other.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![chosen]));
    cx.run_until_parked();
    bench.shell.read_with(cx, |shell, _| {
        assert!(shell.is_open());
        assert_eq!(shell.page(), Page::Settings);
        assert_eq!(shell.notes_dir(), other);
    });
}

#[gpui::test]
fn a_missing_folder_falls_back_and_says_so(cx: &mut TestAppContext) {
    let missing = |root: &std::path::Path| root.join("移动硬盘/笔记");
    let (bench, cx) = Bench::with(
        "missing",
        |root, settings| settings.notes_dir = Some(missing(root)),
        cx,
    );
    assert!(bench.toast(cx).unwrap().contains("先用默认文件夹"));
    bench.write("# 买菜", cx);
    bench.save(cx);
    assert!(bench.note("买菜.md").exists());
    assert!(
        !missing(&bench.root).exists(),
        "不在没插的硬盘的位置上建目录"
    );
}

fn slide_over_editor(steps: &[(f32, f32)], phase: TouchPhase, cx: &mut VisualTestContext) {
    let position: Point<Pixels> = point(px(260.), px(220.));
    for (x, y) in steps {
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(*x), px(*y))),
            touch_phase: phase,
            modifiers: Modifiers::default(),
            ..Default::default()
        });
    }
}

#[gpui::test]
fn sideways_swipes_turn_one_tab_at_a_time(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("swipe", cx);
    let ids = bench.fill(&["甲", "乙", "丙"], cx);
    bench.open(cx);
    let swipe = |step: (f32, f32), cx: &mut VisualTestContext| {
        slide_over_editor(&[(0., 0.)], TouchPhase::Started, cx);
        slide_over_editor(&[step; 30], TouchPhase::Moved, cx);
        slide_over_editor(&[(0., 0.)], TouchPhase::Ended, cx);
        // 惯性。
        slide_over_editor(&[step; 30], TouchPhase::Moved, cx);
        bench.active(cx)
    };
    assert_eq!(swipe((12., 1.), cx), ids[1]);
    assert_eq!(swipe((2., 15.), cx), ids[1], "竖着滚不切");
    assert_eq!(swipe((12., 0.), cx), ids[0]);
    assert_eq!(swipe((12., 0.), cx), ids[0], "第一篇左边没有了");
    assert_eq!(swipe((-12., 0.), cx), ids[1]);
}

#[gpui::test]
fn format_buttons_keep_typing_in_the_note(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("format", cx);
    bench.open(cx);
    cx.simulate_input("买菜");
    // 底栏第一个按钮：面板 480×408，四周另有一圈。
    let bold = point(px(36. + 14. + 14.), px(408. - 20.));
    cx.simulate_click(bold, Modifiers::default());
    cx.simulate_input("粗");
    assert_eq!(bench.shown(cx), "买菜**粗**");
    assert!(bench.shell.read_with(cx, |shell, _| shell.is_open()));
}

#[gpui::test]
fn recording_a_shortcut_holds_the_panel_and_escape_gives_up(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("record", cx);
    bench.open(cx);
    cx.simulate_keystrokes(&main_key(","));
    bench.settle(cx);
    bench
        .shell
        .update(cx, |shell, cx| shell.start_recording(cx));
    let occupied =
        |cx: &mut VisualTestContext| bench.shell.read_with(cx, |shell, cx| shell.is_occupied(cx));
    assert!(occupied(cx), "录的时候不能收回");
    // 不带修饰键的不收，也不会漏到别处去。
    cx.simulate_keystrokes("n");
    assert!(occupied(cx));
    cx.simulate_keystrokes("escape");
    assert!(!occupied(cx));
    assert_eq!(bench.page(cx), Page::Settings, "这次 Esc 只是不录了");
    bench
        .shell
        .read_with(cx, |shell, _| assert_eq!(shell.settings().hotkey, None));
}

#[gpui::test]
fn closing_right_after_typing_nods(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("nod", cx);
    bench
        .shell
        .update_in(cx, |shell, window, cx| shell.watch(window, cx));
    bench.open(cx);
    cx.simulate_input("买菜");
    cx.simulate_keystrokes("escape");
    let side = |cx: &mut VisualTestContext| {
        bench.shell.update_in(cx, |shell, window, cx| {
            shell.watch(window, cx);
            for _ in 0..200 {
                shell.notch.tick(0.02);
            }
            shell.notch.side()
        })
    };
    assert!(bench.note("买菜.md").exists());
    assert!(side(cx) > 40., "收起后还探着头");
    bench.shell.update(cx, |shell, _| {
        assert!(shell.announced && shell.is_peeking());
        shell.watched -= std::time::Duration::from_secs(2);
    });
    assert_eq!(side(cx), 0., "过一会儿收回去");
}

#[cfg(unix)]
#[gpui::test]
fn failed_saves_say_why(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let (bench, cx) = Bench::new("why", cx);
    bench.write("# 买菜", cx);
    bench.save(cx);
    let allow = |mode| {
        fs::set_permissions(bench.root.join("notes"), fs::Permissions::from_mode(mode)).unwrap();
    };
    allow(0o500);
    bench.write("# 买菜\n番茄", cx);
    bench.save(cx);
    bench.shell.read_with(cx, |shell, _| {
        let Saved::No(failure) = &shell.saved else {
            panic!("{:?}", shell.saved);
        };
        assert_eq!(failure.short(shell.texts()), "没有写入权限");
    });
    allow(0o700);
    bench.save(cx);
    bench
        .shell
        .read_with(cx, |shell, _| assert!(matches!(shell.saved, Saved::Yes)));
}

#[gpui::test]
fn escape_leaves_a_tab_menu_or_rename_before_the_panel(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("tab-menu", cx);
    bench.fill(&["甲"], cx);
    bench.open(cx);
    let busy = |cx: &mut VisualTestContext| {
        bench
            .shell
            .read_with(cx, |shell, cx| (shell.is_open(), shell.is_occupied(cx)))
    };
    let tab = gpui::point(px(crate::notch::MARGIN.0 + 34.), px(20.));
    let menu = |cx: &mut VisualTestContext| {
        cx.simulate_mouse_down(tab, gpui::MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(tab, gpui::MouseButton::Right, Modifiers::none());
    };
    let fade = |cx: &mut VisualTestContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    };
    cx.simulate_click(tab, Modifiers::none());
    cx.simulate_input("丙");
    assert!(bench.shown(cx).contains('丙'), "点标签后接着能打字");

    menu(cx);
    assert_eq!(busy(cx), (true, true), "菜单开着");
    cx.simulate_keystrokes("escape");
    fade(cx);
    assert_eq!(busy(cx), (true, false), "只关菜单");

    menu(cx);
    cx.simulate_keystrokes("down enter");
    fade(cx);
    assert_eq!(busy(cx), (true, true), "正在改名");
    cx.simulate_keystrokes("escape");
    assert_eq!(busy(cx), (true, false), "只退出改名");
    cx.simulate_input("乙");
    assert!(bench.shown(cx).contains('乙'), "键盘回到正文");
    cx.simulate_keystrokes("escape");
    assert!(!busy(cx).0);
}

#[gpui::test]
fn dropped_files_stay_on_the_shelf_until_taken_off(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("shelf", cx);
    let files = ["图 1.png", "合同.pdf"].map(|name| bench.root.join(name));
    for file in &files {
        fs::write(file, "内容").unwrap();
    }
    bench.open(cx);
    let on_shelf = |cx: &mut VisualTestContext| {
        bench
            .shell
            .read_with(cx, |shell, _| shell.shelf.shelf.files().to_vec())
    };
    let position = gpui::point(px(crate::notch::MARGIN.0 + 200.), px(200.));
    let drop = |cx: &mut VisualTestContext| {
        let paths = gpui::ExternalPaths(files.iter().cloned().collect());
        cx.simulate_event(gpui::FileDropEvent::Entered { position, paths });
        bench
            .shell
            .read_with(cx, |shell, cx| assert!(shell.is_busy(cx), "拖着时不收"));
        cx.simulate_event(gpui::FileDropEvent::Submit { position });
        cx.run_until_parked();
    };

    // 在设置页也能放，放完回到笔记。
    bench
        .shell
        .update_in(cx, |shell, window, cx| shell.go(Page::Settings, window, cx));
    bench.settle(cx);
    // 刚打过字也要接得住。
    cx.simulate_keystrokes("left");
    drop(cx);
    assert_eq!(on_shelf(cx), files);
    assert_eq!(bench.page(cx), Page::Notes);
    drop(cx);
    assert_eq!(on_shelf(cx), files, "同一个不重复放");
    assert_eq!(Shelf::load(&bench.root).files(), files, "马上存盘");

    bench
        .shell
        .update(cx, |shell, cx| shell.unshelve(&files[0], cx));
    assert_eq!(on_shelf(cx), files[1..]);
    bench.shell.update(cx, |shell, cx| shell.clear_shelf(cx));
    assert!(on_shelf(cx).is_empty());
    assert!(files.iter().all(|file| file.exists()), "原文件一直没动");
}

#[gpui::test]
fn dragging_a_tab_back_in_does_not_shelve_it(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("shelf-self", cx);
    bench.open(cx);
    bench
        .shell
        .update(cx, |shell, _| shell.shelf.set_leaving(true));
    bench.settle(cx);
    let position = gpui::point(px(crate::notch::MARGIN.0 + 200.), px(200.));
    let paths = gpui::ExternalPaths([bench.root.join("a.md")].into_iter().collect());
    cx.simulate_event(gpui::FileDropEvent::Entered { position, paths });
    cx.simulate_event(gpui::FileDropEvent::Submit { position });
    bench.shell.read_with(cx, |shell, _| {
        assert!(shell.shelf.shelf.files().is_empty());
    });
}

fn is_puffing(bench: &Bench, cx: &mut VisualTestContext) -> bool {
    bench.shell.read_with(cx, |shell, _| shell.puff.is_some())
}

/// 冒字按真实时间走，直接让它走完。
fn let_puff_go(bench: &Bench, cx: &mut VisualTestContext) {
    bench.shell.update(cx, |shell, cx| {
        let puff = shell.puff.as_mut().expect("正冒着");
        puff.tick(2.);
        assert!(puff.is_gone());
        shell.puff = None;
        cx.notify();
    });
    cx.run_until_parked();
}

#[gpui::test]
fn saving_is_shown_now_and_then(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("puff", cx);
    let ids = bench.fill(&["甲", "乙"], cx);
    bench.open(cx);
    bench.write("乙\n一", cx);
    assert!(!is_puffing(&bench, cx), "还没存");
    wait(510, cx);
    assert!(is_puffing(&bench, cx));
    let_puff_go(&bench, cx);

    // 3.5 秒里不管怎么存、切不切标签，都不再冒。
    wait(1_000, cx);
    bench.write("乙\n二", cx);
    bench.shell.update(cx, |shell, cx| {
        shell.on_tab(&TabEvent::Activate(ids[0]), cx);
    });
    assert_eq!(read(bench.note("乙.md")), "乙\n二");
    assert!(!is_puffing(&bench, cx));
    wait(1_500, cx);
    bench.write("甲\n三", cx);
    wait(510, cx);
    assert_eq!(read(bench.note("甲.md")), "甲\n三");
    assert!(!is_puffing(&bench, cx));

    wait(1_000, cx);
    assert!(!is_puffing(&bench, cx), "没冒的不攒着补");
    bench.save(cx);
    assert!(!is_puffing(&bench, cx), "没有新内容");
    bench.write("甲\n四", cx);
    wait(510, cx);
    assert!(is_puffing(&bench, cx), "过了 3.5 秒又能冒");
}

#[gpui::test]
fn saving_unseen_shows_nothing_and_does_not_count(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("puff-closed", cx);
    bench.write("甲", cx);
    wait(510, cx);
    assert!(bench.note("甲.md").exists());
    assert!(!is_puffing(&bench, cx), "面板收着");
    bench.open(cx);
    bench.write("甲\n一", cx);
    wait(510, cx);
    assert!(is_puffing(&bench, cx), "收着时存的不占用间隔");
    cx.simulate_keystrokes("escape");
    assert!(!bench.shell.read_with(cx, |shell, _| shell.is_open()));
    assert!(!is_puffing(&bench, cx), "收起时不留着");
}

#[cfg(unix)]
#[gpui::test]
fn trouble_shows_at_once_and_leaves_once_saved(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;

    use super::mascot::Mood;
    let (bench, cx) = Bench::new("trouble", cx);
    bench.fill(&["甲"], cx);
    bench.open(cx);
    let allow = |mode| {
        fs::set_permissions(bench.root.join("notes"), fs::Permissions::from_mode(mode)).unwrap();
    };
    let mood =
        |cx: &mut VisualTestContext| bench.shell.read_with(cx, |shell, _| shell.mascot.mood());
    bench.write("甲\n一", cx);
    wait(510, cx);
    assert!(is_puffing(&bench, cx));

    // 刚冒过字，没存上照样马上说。
    allow(0o500);
    bench.write("甲\n二", cx);
    wait(510, cx);
    assert_eq!(mood(cx), Mood::Worried);
    assert!(cx.debug_bounds("trouble").is_some());
    assert!(!is_puffing(&bench, cx), "不能一边说存好了一边发愁");
    bench.check(cx);
    wait(3_100, cx);
    assert!(
        cx.debug_bounds("trouble").is_some(),
        "再试还是不行，一直写着"
    );

    allow(0o700);
    bench.check(cx);
    wait(3_100, cx);
    assert_eq!(read(bench.note("甲.md")), "甲\n二");
    assert_eq!(mood(cx), Mood::Calm);
    assert!(cx.debug_bounds("trouble").is_none());
    assert!(is_puffing(&bench, cx), "存上了说一声");
}

#[gpui::test]
fn the_puff_moves_nothing_and_covers_no_other_words(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("puff-place", cx);
    bench.open(cx);
    const BUTTONS: [&str; 5] = ["bold", "numbers", "xhot", "all-notes", "settings"];
    let places = |cx: &mut VisualTestContext| BUTTONS.map(|name| cx.debug_bounds(name).unwrap());
    // 从冒出到快消失，字都在哪。
    let trip = |cx: &mut VisualTestContext| {
        [0., 0.5, 0.45].map(|elapsed| {
            bench.shell.update(cx, |shell, cx| {
                shell.puff.get_or_insert_default().tick(elapsed);
                cx.notify();
            });
            cx.run_until_parked();
            cx.debug_bounds("puff").unwrap()
        })
    };
    for lang in [Lang::Zh, Lang::En] {
        for size in [PanelSize::Small, PanelSize::Medium] {
            bench.change(cx, |settings| {
                settings.lang = Some(lang);
                settings.panel = size;
            });
            bench.open_fully(cx);
            let before = places(cx);
            let footer = cx.debug_bounds("footer").unwrap();
            let head = cx.debug_bounds("xhot").unwrap();
            for word in trip(cx) {
                assert!(word.bottom() <= head.top() + px(2.), "在头顶");
                assert!((word.center().x - head.center().x).abs() < px(1.));
                assert!(word.right() <= footer.right());
            }
            assert_eq!(places(cx), before, "什么都不挪");
            bench.shell.update(cx, |shell, cx| {
                shell.puff = None;
                shell.say("已删除「甲」".into(), true, cx);
            });
            for word in trip(cx) {
                assert!(word.top() >= footer.top() && word.bottom() <= footer.bottom());
                assert!(word.right() <= head.left());
                assert!(word.left() >= before[1].right(), "不压着按钮");
            }
            // 有暂存架时提示条在架子上面，头顶始终空着。
            bench.shell.update_in(cx, |shell, window, cx| {
                shell.puff = None;
                shell.shelve(&[bench.root.join("合同.pdf")], window, cx);
                (0..40).for_each(|_| shell.shelf.tick(0.05));
            });
            bench.open_fully(cx);
            let undo = cx.debug_bounds("countdown").unwrap();
            for word in trip(cx) {
                assert!(word.bottom() <= head.top() + px(2.), "有暂存架也在头顶");
                assert!((word.center().x - head.center().x).abs() < px(1.));
                assert!(word.top() >= undo.bottom(), "不压着提示条");
            }
            bench.shell.update(cx, |shell, cx| {
                shell.clear_shelf(cx);
                (0..40).for_each(|_| shell.shelf.tick(0.05));
            });
            bench.shell.update(cx, |shell, _| {
                shell.puff = None;
                shell.toast = None;
            });
        }
    }
}

#[gpui::test]
fn the_small_footer_has_room_for_everything(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("small-footer", cx);
    bench.open(cx);
    for lang in [Lang::Zh, Lang::En] {
        bench.change(cx, |settings| {
            settings.panel = PanelSize::Small;
            settings.lang = Some(lang);
        });
        bench.shell.update(cx, |shell, cx| {
            shell.saved = Saved::No(Failure::new(&std::io::ErrorKind::PermissionDenied.into()));
            cx.notify();
        });
        bench.open_fully(cx);
        let footer = cx.debug_bounds("footer").unwrap();
        let row = [
            "bold",
            "italic",
            "strikethrough",
            "code",
            "quote",
            "task",
            "bullets",
            "numbers",
            "link",
            "xhot",
            "trouble",
            "all-notes",
            "settings",
        ];
        let row = row.map(|name| cx.debug_bounds(name).unwrap());
        for pair in row.windows(2) {
            assert!(
                pair[0].right() <= pair[1].left() + px(0.5),
                "{lang:?} 叠在一起了"
            );
        }
        assert!(row[0].left() >= footer.left() && row[12].right() <= footer.right());
        assert!(row[10].size.width > px(40.), "{lang:?} 原因看不清");
    }
}

#[gpui::test]
fn list_buttons_make_lists(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("lists", cx);
    bench.open(cx);
    for (button, text) in [("bullets", "- 买菜"), ("numbers", "1. 买菜")] {
        bench.write("", cx);
        cx.simulate_input("买菜");
        click_on(button, cx);
        assert_eq!(bench.shown(cx), text);
        click_on(button, cx);
        assert_eq!(bench.shown(cx), "买菜", "再点一次取消");
    }
}

/// 鼠标移到 `at`，过 `seconds` 秒，刘海的动画走 `steps` 步。
fn hover(
    bench: &Bench,
    at: Option<(f32, f32)>,
    seconds: f32,
    steps: usize,
    cx: &mut VisualTestContext,
) {
    bench.mouse.0.set(at);
    bench.shell.update_in(cx, |shell, window, cx| {
        shell.watched -= std::time::Duration::from_secs_f32(seconds);
        shell.watch(window, cx);
        for _ in 0..steps {
            shell.notch.tick(0.01);
        }
        cx.notify();
    });
    cx.run_until_parked();
}

fn click_to_open(settings: &mut Settings) {
    settings.summon = Summon::Click;
}

/// 点一下鼠标，刘海的动画走 `steps` 步。
fn tap(bench: &Bench, at: Option<(f32, f32)>, steps: usize, cx: &mut VisualTestContext) {
    bench.mouse.1.set(bench.mouse.1.get() + 1);
    hover(bench, at, 0.01, steps, cx);
}

#[gpui::test]
fn hovering_opens_without_showing_anything_in_the_notch(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("straight", cx);
    bench.fill(&["买菜"], cx);
    let top = Some((720., 10.));
    hover(&bench, None, 1., 200, cx);
    hover(&bench, top, 0.01, 20, cx);
    let quiet = |cx: &mut VisualTestContext| {
        assert!(cx.debug_bounds("headline").is_none());
        bench.shell.read_with(cx, |shell, _| {
            assert!(!shell.is_peeking() && shell.headline.is_none() && shell.flight.is_none());
        });
    };
    quiet(cx);
    hover(&bench, top, 0.2, 1, cx);
    assert!(bench.shell.read_with(cx, |shell, _| shell.is_open()));
    for _ in 0..40 {
        quiet(cx);
        hover(&bench, top, 0.01, 1, cx);
    }
}

#[gpui::test]
fn the_title_in_the_notch_lands_on_the_open_tab(cx: &mut TestAppContext) {
    let top = Some((720., 10.));
    for (at, titles) in [
        ["买菜", "周报"],
        ["甲", "一个特别特别长的标题刘海里和标签上都放不下"],
    ]
    .into_iter()
    .enumerate()
    {
        let (bench, cx) = Bench::new(&format!("headline-{at}"), cx);
        bench.fill(&titles, cx);
        bench.change(cx, click_to_open);
        hover(&bench, None, 1., 200, cx);
        assert!(cx.debug_bounds("headline").is_none(), "平时不出现");

        hover(&bench, top, 0.01, 200, cx);
        let start = cx.debug_bounds("headline").expect("探头时看得见");
        bench.shell.read_with(cx, |shell, _| {
            assert!(!shell.is_open() && shell.headline.is_some());
        });

        // 面板从来没画过，也知道往哪飞。
        tap(&bench, top, 1, cx);
        assert!(bench.shell.read_with(cx, |shell, _| shell.is_open()));
        let near = |a: Pixels, b: Pixels, slack: f32| (a - b).abs() < px(slack);
        let first = cx.debug_bounds("headline").unwrap();
        assert!(near(first.left(), start.left(), 12.), "从原处起飞");

        // 快落地时和标签上的标题重合，换过去才看不出来。
        bench.shell.update(cx, |shell, cx| {
            while shell.notch.reveal() < 1. {
                shell.notch.tick(0.002);
            }
            assert!(shell.notch.is_moving());
            cx.notify();
        });
        cx.run_until_parked();
        let (flying, tab) = (
            cx.debug_bounds("headline").unwrap(),
            cx.debug_bounds("active-title").unwrap(),
        );
        assert!(near(flying.left(), tab.left(), 0.6), "{flying:?} {tab:?}");
        assert!(near(flying.top(), tab.top(), 0.6), "{flying:?} {tab:?}");
        assert!(near(flying.right(), tab.right(), 0.6), "{flying:?} {tab:?}");

        hover(&bench, top, 0.01, 200, cx);
        assert!(cx.debug_bounds("headline").is_none(), "落地后由标签自己画");
        bench
            .shell
            .read_with(cx, |shell, _| assert!(shell.flight.is_none()));
    }
}

#[gpui::test]
fn closing_on_the_way_gives_the_title_back(cx: &mut TestAppContext) {
    let (bench, cx) = Bench::new("headline-back", cx);
    bench.fill(&["买菜"], cx);
    bench.change(cx, click_to_open);
    hover(&bench, None, 1., 200, cx);
    hover(&bench, Some((720., 10.)), 0.01, 200, cx);
    tap(&bench, Some((720., 10.)), 5, cx);
    bench.shell.update_in(cx, |shell, window, cx| {
        assert!(shell.flight.is_some());
        shell.dismiss_panel(window, cx);
    });
    cx.run_until_parked();
    bench.shell.read_with(cx, |shell, _| {
        assert!(!shell.is_open() && shell.flight.is_none() && shell.headline.is_none());
    });
    // 用快捷键直接展开时没有标题可飞。
    bench.open(cx);
    assert!(cx.debug_bounds("headline").is_none());
}
