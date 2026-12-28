//! 键盘、鼠标和输入法的完整流程。测试里每个字宽 0.6 em（占两个 UTF-16 单位的加倍）。

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    ClipboardItem, Entity, EntityInputHandler as _, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px, size,
};
use xhot_ui::{Accent, Appearance, Lang, Theme};

use crate::{BLINK, BLINKS, Command, Editor, EditorEvent};

struct Fixture<'a> {
    editor: Entity<Editor>,
    events: Rc<RefCell<Vec<EditorEvent>>>,
    cx: &'a mut VisualTestContext,
}

fn open<'a>(text: &str, cx: &'a mut TestAppContext) -> Fixture<'a> {
    cx.update(crate::bind_keys);
    let theme = Theme::new(Appearance::Light, Accent::Teal);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(text, theme, window, cx));
    cx.simulate_resize(size(px(480.), px(300.)));
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|window, cx| {
        window.focus(&editor.read(cx).focus.clone(), cx);
        window.activate_window();
        let events = events.clone();
        cx.subscribe(&editor, move |_, event: &EditorEvent, _| {
            events.borrow_mut().push(*event);
        })
        .detach();
    });
    cx.run_until_parked();
    Fixture { editor, events, cx }
}

impl Fixture<'_> {
    fn keys(&mut self, keys: &str) -> &mut Self {
        self.cx.simulate_keystrokes(keys);
        self
    }

    fn type_text(&mut self, text: &str) -> &mut Self {
        for ch in text.chars() {
            let text = ch.to_string();
            self.with(|editor, window, cx| editor.replace_text_in_range(None, &text, window, cx));
        }
        self
    }

    fn with<R>(
        &mut self,
        f: impl FnOnce(&mut Editor, &mut gpui::Window, &mut gpui::Context<Editor>) -> R,
    ) -> R {
        let editor = self.editor.clone();
        let result = self
            .cx
            .update(|window, cx| editor.update(cx, |editor, cx| f(editor, window, cx)));
        self.cx.run_until_parked();
        result
    }

    fn compose(&mut self, text: &str) {
        self.with(|editor, window, cx| {
            editor.replace_and_mark_text_in_range(None, text, None, window, cx);
        });
    }

    fn commit(&mut self, text: &str) {
        self.with(|editor, window, cx| editor.replace_text_in_range(None, text, window, cx));
    }

    fn text(&mut self) -> String {
        self.with(|editor, _, _| editor.text())
    }

    /// 选区用 `|` 标出来的文字。
    fn shown(&mut self) -> String {
        self.with(|editor, _, _| {
            let mut text = editor.buffer.text().to_owned();
            let range = editor.buffer.selection.range();
            text.insert(range.end, '|');
            if !range.is_empty() {
                text.insert(range.start, '|');
            }
            text
        })
    }

    fn put_caret(&mut self, offset: usize) -> &mut Self {
        self.with(|editor, window, cx| editor.move_to(offset, false, false, window, cx));
        self
    }

    /// 某个字左边的中点，窗口坐标。
    fn spot(&mut self, offset: usize) -> gpui::Point<gpui::Pixels> {
        self.with(|editor, window, _| {
            editor.ensure_layout(window);
            let place = editor.layout.place(offset, false);
            editor.content_offset() + point(px(place.x), px(place.y + place.height / 2.))
        })
    }

    fn click(&mut self, position: gpui::Point<gpui::Pixels>, count: usize, shift: bool) {
        let modifiers = Modifiers {
            shift,
            ..Modifiers::default()
        };
        self.cx.simulate_event(MouseDownEvent {
            position,
            modifiers,
            button: MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        self.cx.simulate_event(MouseUpEvent {
            position,
            modifiers,
            button: MouseButton::Left,
            click_count: count,
        });
        self.cx.run_until_parked();
    }

    fn changes(&self) -> usize {
        let events = self.events.borrow();
        events
            .iter()
            .filter(|event| **event == EditorEvent::Changed)
            .count()
    }
}

const PRIMARY: &str = if cfg!(target_os = "macos") {
    "cmd"
} else {
    "ctrl"
};

#[gpui::test]
fn typing_a_list(cx: &mut TestAppContext) {
    let mut page = open("", cx);
    page.type_text("- [ ] 买菜").keys("enter");
    assert_eq!(page.shown(), "- [ ] 买菜\n- [ ] |");
    page.type_text("做饭").keys("enter tab");
    assert_eq!(page.shown(), "- [ ] 买菜\n- [ ] 做饭\n  - [ ] |");
    page.keys("shift-tab enter");
    assert_eq!(page.shown(), "- [ ] 买菜\n- [ ] 做饭\n|");
}

#[gpui::test]
fn chinese_composition(cx: &mut TestAppContext) {
    let mut page = open("- 写", cx);
    page.put_caret(5);
    page.compose("f");
    page.compose("fang an");
    assert_eq!(page.shown(), "- 写fang an|");
    assert_eq!(page.text(), "- 写", "没确认的拼音不能保存");
    assert_eq!(page.changes(), 0);
    assert!(page.with(|editor, _, _| editor.is_busy()));
    let marked = page.with(|editor, window, cx| editor.marked_text_range(window, cx));
    assert_eq!(marked, Some(3..10));

    page.commit("方案");
    assert_eq!(page.shown(), "- 写方案|");
    assert_eq!(page.changes(), 1);
    assert!(!page.with(|editor, _, _| editor.is_busy()));
    page.keys(&format!("{PRIMARY}-z"));
    assert_eq!(page.shown(), "- 写|");
}

#[gpui::test]
fn cancelling_composition_changes_nothing(cx: &mut TestAppContext) {
    let mut page = open("写", cx);
    page.put_caret(3);
    page.compose("ni");
    page.compose("");
    assert_eq!(page.shown(), "写|");
    assert_eq!(page.changes(), 0);
    assert!(!page.with(|editor, _, _| editor.is_busy()));
}

#[gpui::test]
fn composing_over_a_selection(cx: &mut TestAppContext) {
    let mut page = open("旧的字", cx);
    page.keys(&format!("{PRIMARY}-a"));
    page.compose("xin");
    assert_eq!(page.text(), "旧的字");
    page.commit("新");
    assert_eq!(page.text(), "新");
    page.keys(&format!("{PRIMARY}-z"));
    assert_eq!(page.shown(), "|旧的字|");
}

#[gpui::test]
fn enter_and_escape_belong_to_the_input_method_while_composing(cx: &mut TestAppContext) {
    let mut page = open("", cx);
    page.compose("ni");
    page.keys("enter escape tab");
    assert_eq!(page.shown(), "ni|");
    assert!(page.events.borrow().is_empty());
}

#[gpui::test]
fn clicking_elsewhere_keeps_the_composed_text(cx: &mut TestAppContext) {
    let mut page = open("一\n二", cx);
    page.put_caret(3);
    page.compose("san");
    let start = page.spot(0);
    page.click(start, 1, false);
    assert_eq!(page.shown(), "|一san\n二");
    assert_eq!(page.changes(), 1);
}

#[gpui::test]
fn candidate_window_sits_under_the_composed_text(cx: &mut TestAppContext) {
    let mut page = open("一\n二", cx);
    page.put_caret(7);
    page.compose("san");
    let expected = page.spot(7);
    let area = page.with(|editor, window, cx| {
        let bounds = editor.bounds.unwrap();
        editor.bounds_for_range(3..4, bounds, window, cx).unwrap()
    });
    assert_eq!(area.origin.x, expected.x);
    assert_eq!(area.center().y, expected.y);
    assert_eq!(area.size.width, px(9.));
}

#[gpui::test]
fn emoji_move_and_delete_as_one_character(cx: &mut TestAppContext) {
    let mut page = open("a👨‍👩‍👧山🎉", cx);
    page.keys("right right");
    assert_eq!(page.shown(), "a👨‍👩‍👧|山🎉");
    page.keys("right right");
    assert_eq!(page.shown(), "a👨‍👩‍👧山🎉|");
    page.keys("backspace left backspace");
    assert_eq!(page.shown(), "a|山");
    page.keys("shift-right");
    assert_eq!(page.shown(), "a|山|");
}

#[gpui::test]
fn vertical_moves_keep_the_column(cx: &mut TestAppContext) {
    let mut page = open("一二三四五\n六\n七八九十百", cx);
    page.put_caret(12).keys("down");
    assert_eq!(page.shown(), "一二三四五\n六|\n七八九十百");
    page.keys("down");
    assert_eq!(page.shown(), "一二三四五\n六\n七八九十|百");
    page.keys("down up up");
    assert_eq!(page.shown(), "一二三四|五\n六\n七八九十百");
    page.keys("up");
    assert_eq!(page.shown(), "|一二三四五\n六\n七八九十百");
}

#[gpui::test]
fn wrapped_lines(cx: &mut TestAppContext) {
    // 宽 432，每字 9，一行 48 个字。
    let mut page = open(&"字".repeat(100), cx);
    page.keys("down");
    assert_eq!(page.with(|editor, _, _| editor.buffer.selection.head), 144);
    page.keys("end");
    let (head, upstream) = page.with(|e, _, _| (e.buffer.selection.head, e.upstream));
    assert_eq!(
        (head, upstream),
        (288, true),
        "停在这一行末尾，而不是下一行开头"
    );
    page.keys("home");
    assert_eq!(page.with(|editor, _, _| editor.buffer.selection.head), 144);
}

#[gpui::test]
fn home_stops_at_the_text_before_the_marker(cx: &mut TestAppContext) {
    let mut page = open("- 买菜", cx);
    page.put_caret(5).keys("home");
    assert_eq!(page.shown(), "- |买菜");
    page.keys("home");
    assert_eq!(page.shown(), "|- 买菜");
}

#[gpui::test]
fn mouse_selection(cx: &mut TestAppContext) {
    let mut page = open("明天发布 Design\n第二行", cx);
    let inside = page.spot(15);
    page.click(inside, 2, false);
    assert_eq!(page.shown(), "明天发布 |Design|\n第二行");
    page.click(inside, 3, false);
    assert_eq!(page.shown(), "|明天发布 Design\n|第二行");
    let (from, to) = (page.spot(6), page.spot(23));
    page.click(from, 1, false);
    page.click(to, 1, true);
    assert_eq!(page.shown(), "明天|发布 Design\n第|二行");

    page.cx
        .simulate_mouse_down(to, MouseButton::Left, Modifiers::default());
    page.cx
        .simulate_mouse_move(from, MouseButton::Left, Modifiers::default());
    page.cx
        .simulate_mouse_up(from, MouseButton::Left, Modifiers::default());
    assert_eq!(page.shown(), "明天|发布 Design\n第|二行");
    let head = page.with(|editor, _, _| editor.buffer.selection.head);
    assert_eq!(head, 6, "往回拖时光标在前面");
}

#[gpui::test]
fn clicking_the_circle_toggles_a_task(cx: &mut TestAppContext) {
    let mut page = open("一\n- [ ] 二", cx);
    let circle = page.spot(10) - point(px(17.), px(0.));
    page.click(circle, 1, false);
    assert_eq!(page.shown(), "|一\n- [x] 二", "光标不动");
    page.click(circle, 1, false);
    assert_eq!(page.text(), "一\n- [ ] 二");
    assert_eq!(page.changes(), 2);
}

#[gpui::test]
fn marks_show_only_around_the_caret(cx: &mut TestAppContext) {
    let mut page = open("写 **方案** 好", cx);
    let width = |page: &mut Fixture| page.spot("写 **方案** 好".len()).x;
    let folded = width(&mut page);
    page.put_caret(6);
    assert_eq!(width(&mut page) - folded, px(36.), "露出四个星号");
    page.put_caret(0);
    assert_eq!(width(&mut page), folded);
}

#[gpui::test]
fn copy_and_paste_keep_markdown(cx: &mut TestAppContext) {
    let mut page = open("- **粗**", cx);
    page.keys(&format!("{PRIMARY}-a {PRIMARY}-c right enter"));
    page.keys(&format!("{PRIMARY}-v"));
    assert_eq!(page.text(), "- **粗**\n- - **粗**");
    page.keys(&format!("{PRIMARY}-a {PRIMARY}-x"));
    assert_eq!(page.text(), "");
    page.cx
        .write_to_clipboard(ClipboardItem::new_string("甲\r\n乙".to_owned()));
    page.keys(&format!("{PRIMARY}-v"));
    assert_eq!(page.text(), "甲\n乙");
}

#[gpui::test]
fn undo_and_redo(cx: &mut TestAppContext) {
    let mut page = open("", cx);
    page.type_text("你好 world");
    page.with(|editor, window, cx| editor.run(Command::Heading(1), window, cx));
    assert_eq!(page.text(), "# 你好 world");
    page.keys(&format!("{PRIMARY}-z"));
    assert_eq!(page.text(), "你好 world");
    page.keys(&format!("{PRIMARY}-z"));
    assert_eq!(page.text(), "");
    page.keys(&format!("{PRIMARY}-shift-z {PRIMARY}-shift-z"));
    assert_eq!(page.shown(), "# 你好 world|");
}

#[gpui::test]
fn slash_menu(cx: &mut TestAppContext) {
    let mut page = open("", cx);
    page.type_text("/标题");
    assert!(page.with(|editor, _, _| editor.is_busy()));
    page.keys("down enter");
    assert_eq!(page.shown(), "## |");
    assert!(!page.with(|editor, _, _| editor.is_busy()));

    page.type_text("/");
    page.keys("escape");
    assert!(!page.with(|editor, _, _| editor.is_busy()));
    assert_eq!(page.text(), "## /");
    assert!(!page.events.borrow().contains(&EditorEvent::Escaped));
    page.keys("escape");
    assert!(page.events.borrow().contains(&EditorEvent::Escaped));
}

#[gpui::test]
fn slash_menu_works_inside_the_input_method(cx: &mut TestAppContext) {
    let mut page = open("", cx);
    page.compose("/");
    page.commit("/");
    page.compose("dai ban");
    let matches = page.with(|editor, _, _| editor.menu.as_ref().map(|m| m.matches.len()));
    assert_eq!(matches, Some(1));
    page.commit("待办");
    page.keys("enter");
    assert_eq!(page.shown(), "- [ ] |");
}

#[gpui::test]
fn slash_menu_can_be_clicked_and_stays_inside(cx: &mut TestAppContext) {
    let mut page = open("一\n二\n三\n四\n五\n六\n七", cx);
    page.with(|editor, _, cx| editor.set_lang(Lang::En, cx));
    page.keys(&format!("{PRIMARY}-a right enter"));
    page.type_text("/code");
    // 光标靠近底边，菜单翻到上面；唯一的一项在它的正中。
    let caret = page.spot(33);
    page.click(caret - point(px(0.), px(37.)), 1, false);
    assert_eq!(page.shown(), "一\n二\n三\n四\n五\n六\n七\n```\n|\n```");
}

#[gpui::test]
fn tab_fills_in_the_answer(cx: &mut TestAppContext) {
    let mut page = open("", cx);
    page.type_text("机票 1280 + 酒店 460 × 2 =").keys("tab");
    assert_eq!(page.shown(), "机票 1280 + 酒店 460 × 2 = 2200|");
    page.keys("enter").type_text("1 / 0 =").keys("tab");
    assert!(page.text().ends_with("1 / 0 =  "));
}

#[gpui::test]
fn dragging_past_the_edge_scrolls(cx: &mut TestAppContext) {
    let mut page = open(&"行\n".repeat(100), cx);
    let from = page.spot(0);
    let below = point(px(100.), px(400.));
    page.cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    page.cx
        .simulate_mouse_move(below, MouseButton::Left, Modifiers::default());
    let before = page.with(|editor, _, _| editor.buffer.selection.head);
    for _ in 0..5 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        page.with(|_, _, cx| cx.notify());
    }
    let (scrolled, head) =
        page.with(|editor, _, _| (editor.scroll.offset(), editor.buffer.selection.head));
    assert!(scrolled > 60., "{scrolled}");
    assert!(head > before);
    page.cx
        .simulate_mouse_up(below, MouseButton::Left, Modifiers::default());
    assert!(page.with(|editor, _, _| editor.drag.is_none()));
}

/// 随便乱按，不能崩，撤销到底要回到原样，坐标和下标要对得上。
#[gpui::test]
fn random_editing_never_breaks(cx: &mut TestAppContext) {
    let start = "# 标题\n- [x] **粗** `码` [链](https://a.b)\n> 1. 引\n```\n码\n```\n1 + 2 =";
    let mut page = open(start, cx);
    let mut seed = 20261227_u64;
    let mut random = move |below: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % below
    };
    let bits = [
        "字",
        "**",
        "`",
        "~~",
        "[",
        "](",
        ")",
        "- ",
        "1. ",
        "> ",
        "\n",
        " ",
        "/",
        "=",
        "🎉",
        "```",
        "👨‍👩‍👧",
        "# ",
        "\t",
        "*",
        "长长的一段文字，用来换行 with words ",
    ];
    let keys = [
        "enter",
        "backspace",
        "delete",
        "tab",
        "shift-tab",
        "left",
        "right",
        "up",
        "down",
        "home",
        "end",
        "shift-left",
        "shift-up",
        "shift-down",
        "shift-end",
        "pagedown",
        "escape",
    ];
    let commands = [
        Command::Bold,
        Command::Italic,
        Command::Code,
        Command::Link,
        Command::Heading(2),
        Command::Quote,
        Command::BulletList,
        Command::NumberedList,
        Command::TaskList,
        Command::CodeBlock,
        Command::Divider,
        Command::Undo,
        Command::Redo,
    ];
    for round in 1..=4000 {
        match random(10) {
            0..=3 => page.commit(bits[random(bits.len())]),
            4 => page.compose(["ni", "ni hao", ""][random(3)]),
            5 => {
                let command = commands[random(commands.len())];
                page.with(|editor, window, cx| editor.run(command, window, cx));
            }
            6 => {
                let spot = point(px(random(480) as f32), px(random(300) as f32));
                page.click(spot, 1 + random(3), random(2) == 0);
            }
            _ => {
                page.keys(keys[random(keys.len())]);
            }
        }
        page.with(|editor, window, _| {
            editor.ensure_layout(window);
            let text = editor.buffer.text();
            let selection = editor.buffer.selection;
            assert!(
                text.is_char_boundary(selection.anchor) && text.is_char_boundary(selection.head)
            );
            let place = editor.layout.place(selection.head, editor.upstream);
            let (hit, _) = editor.layout.hit(place.x, place.y + 1.);
            assert!(text.is_char_boundary(hit));
            let again = editor.layout.place(hit, editor.upstream);
            assert!(again.row == place.row, "{text:?} {selection:?} {hit}");
        });
        if round % 400 == 0 {
            while page.with(|editor, _, _| editor.buffer.undo()) {}
            assert_eq!(page.text(), start, "第 {round} 步以后撤销到底");
        }
    }
}

#[gpui::test]
fn set_text_is_silent(cx: &mut TestAppContext) {
    let mut page = open("甲\n乙", cx);
    page.put_caret(4);
    page.compose("bing");
    page.with(|editor, _, cx| editor.set_text("新\r\n甲\n乙", cx));
    assert_eq!(page.text(), "新\n甲\n乙");
    assert_eq!(page.changes(), 0);
    page.keys(&format!("{PRIMARY}-z"));
    assert_eq!(page.text(), "新\n甲\n乙", "换了内容就不能再撤销");
    page.with(|editor, _, cx| editor.set_text("", cx));
    assert_eq!(page.shown(), "|");
}

#[gpui::test]
fn caret_stays_visible(cx: &mut TestAppContext) {
    let mut page = open(&"行\n".repeat(100), cx);
    let bottom = if cfg!(target_os = "macos") {
        "cmd-down"
    } else {
        "ctrl-end"
    };
    page.keys(bottom);
    let caret = page.spot(400);
    assert!(caret.y > px(200.) && caret.y < px(300.), "{caret:?}");
    page.cx.simulate_event(ScrollEvent {
        position: point(px(100.), px(100.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(500.))),
        ..Default::default()
    });
    assert!(page.spot(400).y > px(600.), "滚走以后不能马上被拉回来");
    page.type_text("字");
    let caret = page.spot(400);
    assert!(caret.y > px(200.) && caret.y < px(300.), "{caret:?}");
    page.keys("pageup");
    let head = page.with(|editor, _, _| editor.buffer.selection.head);
    assert!(head < 380 && head > 320, "{head}");
}

#[gpui::test]
fn only_changed_lines_are_laid_out(cx: &mut TestAppContext) {
    let mut page = open(&"一行 **字**\n".repeat(500), cx);
    page.put_caret(15 * 250);
    let before = page.with(|editor, _, _| editor.layout.shaped);
    page.type_text("改");
    let after = page.with(|editor, _, _| editor.layout.shaped);
    assert!(after - before <= 2, "重排了 {} 行", after - before);
    page.keys("enter");
    let last = page.with(|editor, _, _| editor.layout.shaped);
    assert!(last - after <= 4, "重排了 {} 行", last - after);
}

/// 一直重画，显卡驱动就一直占着约 190 MB。
#[gpui::test]
fn nothing_is_redrawn_while_resting(cx: &mut TestAppContext) {
    let mut page = open("一", cx);
    page.type_text("二");
    // 等光标闪完。
    for _ in 0..BLINKS {
        page.cx.executor().advance_clock(BLINK);
        page.cx.run_until_parked();
    }
    let drawn = Rc::new(std::cell::Cell::new(0));
    let count = drawn.clone();
    let editor = page.editor.clone();
    let _watch = page
        .cx
        .update(|_, cx| cx.observe(&editor, move |_, _| count.set(count.get() + 1)));
    for _ in 0..30 {
        page.cx.executor().advance_clock(Duration::from_millis(100));
        page.cx.run_until_parked();
    }
    assert_eq!(drawn.get(), 0);
}

#[gpui::test]
fn the_caret_blinks_for_a_while_then_stays_lit(cx: &mut TestAppContext) {
    let mut page = open("", cx);
    page.type_text("一");
    let mut seen = Vec::new();
    for _ in 0..BLINKS + 4 {
        page.cx.executor().advance_clock(BLINK);
        page.cx.run_until_parked();
        seen.push(page.with(|editor, _, _| editor.dark));
    }
    assert_eq!(seen[..3], [true, false, true]);
    assert!(seen[BLINKS - 1..].iter().all(|dark| !dark), "最后常亮");

    page.type_text("二");
    page.cx.executor().advance_clock(BLINK);
    page.cx.run_until_parked();
    assert!(page.with(|editor, _, _| editor.dark), "再打字又开始闪");
    page.type_text("三");
    assert!(!page.with(|editor, _, _| editor.dark), "打字时一直亮着");
}
