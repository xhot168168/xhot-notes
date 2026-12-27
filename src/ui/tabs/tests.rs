//! 用程序内的鼠标和键盘事件走一遍各种手势。笔记库用临时目录，绝不删除笔记，免得进真的废纸篓。

use std::fs;

use gpui::{EntityInputHandler as _, Modifiers, TestAppContext, VisualTestContext};
use xhot_ui::{Accent, Appearance, text_input};

use super::*;
use crate::notes::Library;

const WIDTH: f32 = 480.;

struct Host {
    root: PathBuf,
    library: Library,
    bar: Entity<TabBar>,
    log: Vec<TabEvent>,
    focus: FocusHandle,
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Host {
    fn on_event(&mut self, event: &TabEvent, cx: &mut Context<Self>) {
        self.log.push(event.clone());
        match event {
            TabEvent::Activate(id) => self.library.activate(*id),
            TabEvent::Close(id) => self.library.close(*id),
            TabEvent::Reorder(id, to) => self.library.reorder(*id, *to),
            _ => {}
        }
        cx.notify();
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let library = &self.library;
        let tab = |id: &NoteId| Tab {
            id: *id,
            title: library.title(*id),
        };
        let (tabs, active) = (library.tabs().iter().map(tab).collect(), library.active());
        self.bar
            .update(cx, |bar, cx| bar.set_tabs(tabs, active, cx));
        div().size_full().track_focus(&self.focus).child(
            div()
                .absolute()
                .left(px(MARGIN.0))
                .top(px(32.))
                .w(px(WIDTH))
                .child(self.bar.clone()),
        )
    }
}

struct Test<'a> {
    host: Entity<Host>,
    bar: Entity<TabBar>,
    ids: Vec<NoteId>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Test<'a> {
    /// 每个标题一篇笔记，空标题是空笔记。最后一篇是当前的。
    fn new(name: &str, titles: &[&str], cx: &'a mut TestAppContext) -> Self {
        cx.update(text_input::bind_keys);
        let root =
            std::env::temp_dir().join(format!("xhot-notes-tabs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut library = Library::open(&root.join("notes"), &root);
        let spare = library.active();
        let ids: Vec<NoteId> = titles.iter().map(|title| library.create(title)).collect();
        library.close(spare);
        let (host, cx) = cx.add_window_view(|window, cx| {
            let host = cx.weak_entity();
            let file_of = move |id, cx: &mut App| {
                let file = host.update(cx, |host: &mut Host, _| host.library.file(id));
                file.ok()?.ok()
            };
            let theme = Theme::new(Appearance::Light, Accent::Teal);
            let bar = cx.new(|_| TabBar::new(ids[0], theme, Lang::Zh, Box::new(file_of)));
            cx.subscribe(&bar, |host: &mut Host, _, event, cx| {
                host.on_event(event, cx)
            })
            .detach();
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Host {
                root,
                library,
                bar,
                log: Vec::new(),
                focus,
            }
        });
        cx.simulate_resize(size(px(WIDTH + MARGIN.0 * 2.), px(400.)));
        let bar = host.read_with(cx, |host, _| host.bar.clone());
        let mut test = Self { host, bar, ids, cx };
        test.settle();
        test
    }

    /// 跳过动画。
    fn settle(&mut self) {
        for _ in 0..2 {
            self.bar.update(self.cx, |bar, cx| {
                bar.snap = true;
                cx.notify();
            });
            self.cx.run_until_parked();
        }
    }

    fn at(&mut self, tab: usize) -> Bounds<Pixels> {
        let id = self.ids[tab];
        let found = self.bar.read_with(self.cx, |bar, _| bar.tab_bounds(id));
        found.expect("标签还在")
    }

    fn middle(&mut self, tab: usize) -> Point<Pixels> {
        self.at(tab).center()
    }

    fn cross(&mut self, tab: usize) -> Point<Pixels> {
        let area = self.at(tab);
        point(area.right() - px(16.), area.center().y)
    }

    fn click(&mut self, at: Point<Pixels>) {
        self.cx.simulate_click(at, Modifiers::none());
    }

    fn hold(&mut self, at: Point<Pixels>) {
        let none = Modifiers::none();
        self.cx.simulate_mouse_down(at, MouseButton::Left, none);
    }

    fn pull(&mut self, at: Point<Pixels>) {
        let none = Modifiers::none();
        self.cx.simulate_mouse_move(at, MouseButton::Left, none);
    }

    fn release(&mut self, at: Point<Pixels>) {
        let none = Modifiers::none();
        self.cx.simulate_mouse_up(at, MouseButton::Left, none);
    }

    fn double_click(&mut self, at: Point<Pixels>) {
        for click_count in [1, 2] {
            self.cx.simulate_event(MouseDownEvent {
                position: at,
                button: MouseButton::Left,
                modifiers: Modifiers::none(),
                click_count,
                first_mouse: false,
            });
            self.cx.simulate_event(MouseUpEvent {
                position: at,
                button: MouseButton::Left,
                modifiers: Modifiers::none(),
                click_count,
            });
        }
    }

    fn log(&mut self) -> Vec<TabEvent> {
        let log = |host: &mut Host, _: &mut Context<Host>| std::mem::take(&mut host.log);
        self.host.update(self.cx, log)
    }

    fn see<R>(&mut self, look: impl FnOnce(&TabBar) -> R) -> R {
        self.bar.read_with(self.cx, |bar, _| look(bar))
    }

    fn busy(&mut self) -> bool {
        self.see(TabBar::is_busy)
    }

    fn choose(&mut self, tab: usize, item: usize) {
        let at = self.middle(tab);
        let none = Modifiers::none();
        self.cx.simulate_mouse_down(at, MouseButton::Right, none);
        self.cx.simulate_mouse_up(at, MouseButton::Right, none);
        assert!(self.busy());
        let bar = self.bar.clone();
        let item = self.cx.read(|cx| bar.read(cx).menu_item_bounds(item, cx));
        let item = item.expect("菜单开着").center();
        self.cx.simulate_mouse_move(item, None, none);
        self.click(item);
        self.cx
            .executor()
            .advance_clock(std::time::Duration::from_millis(150));
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn switches_on_release(cx: &mut TestAppContext) {
    let mut test = Test::new("switch", &["甲", "乙", "丙"], cx);
    let at = test.middle(0);
    test.hold(at);
    assert!(test.log().is_empty(), "按下不切");
    test.release(at);
    assert_eq!(test.log(), [TabEvent::Activate(test.ids[0])]);
    test.click(at);
    assert!(test.log().is_empty(), "已经是当前的");
}

#[gpui::test]
fn a_shaky_click_still_switches(cx: &mut TestAppContext) {
    let mut test = Test::new("shaky", &["甲", "乙"], cx);
    let at = test.middle(0);
    test.hold(at);
    test.pull(at + point(px(3.), px(1.)));
    assert!(test.busy());
    test.release(at + point(px(3.), px(1.)));
    assert_eq!(test.log(), [TabEvent::Activate(test.ids[0])]);
    assert!(!test.busy());
}

#[gpui::test]
fn dragging_along_the_bar_reorders(cx: &mut TestAppContext) {
    let mut test = Test::new("reorder", &["甲", "乙", "丙"], cx);
    let (from, to) = (test.middle(0), test.middle(2));
    test.hold(from);
    test.pull(from + point(px(20.), px(0.)));
    test.pull(to);
    test.settle();
    let left = test.at(1).left();
    assert_eq!(f32::from(left), MARGIN.0 + LEAD, "其他标签让位");
    test.release(to);
    assert_eq!(test.log(), [TabEvent::Reorder(test.ids[0], 2)]);
    test.settle();
    assert!(test.at(0).left() > test.at(2).left());
}

#[gpui::test]
fn dragged_tab_stays_under_the_mouse_within_the_bar(cx: &mut TestAppContext) {
    let mut test = Test::new("follow", &["甲", "乙", "丙"], cx);
    let (home, from) = (test.at(0), test.middle(0));
    test.hold(from);
    test.pull(from + point(px(30.), px(3.)));
    assert_eq!(test.at(0).left(), home.left() + px(30.));
    test.pull(from - point(px(40.), px(0.)));
    assert_eq!(test.at(0).left(), home.left(), "不超出两端");
}

#[gpui::test]
fn pulling_down_makes_a_card_and_letting_go_changes_nothing(cx: &mut TestAppContext) {
    let mut test = Test::new("card", &["甲", "乙"], cx);
    let from = test.middle(0);
    let below = from + point(px(10.), px(100.));
    test.hold(from);
    test.pull(below);
    let card = |bar: &TabBar| Some(bar.drag.as_ref()?.torn.as_ref()?.card.clone());
    let shown = test.see(card).expect("变成卡片");
    assert_eq!((shown.name.as_ref(), shown.empty), ("甲.md", false));
    test.release(below);
    assert!(!test.busy() && test.log().is_empty());
    assert!(!test.cx.update(|_, cx| cx.has_active_drag()));

    // 拖回栏里就还是换位。
    test.hold(from);
    test.pull(below);
    test.pull(from);
    assert!(test.see(card).is_none() && test.busy());
    test.release(from);
}

#[gpui::test]
fn escape_cancels_the_drag(cx: &mut TestAppContext) {
    let mut test = Test::new("escape", &["甲", "乙", "丙"], cx);
    let (from, to) = (test.middle(0), test.middle(2));
    test.hold(from);
    test.pull(to);
    test.pull(to);
    test.cx.simulate_keystrokes("escape");
    assert!(!test.busy());
    assert!(!test.cx.update(|_, cx| cx.has_active_drag()));
    test.release(to);
    assert!(test.log().is_empty());
}

#[gpui::test]
fn leaving_the_window_hands_over_a_saved_file(cx: &mut TestAppContext) {
    let mut test = Test::new("leave", &["甲\n内容", "乙"], cx);
    let from = test.middle(0);
    test.hold(from);
    // 甩得很快，一下就到了窗口外面。
    test.pull(point(px(-20.), from.y));
    if cfg!(not(windows)) {
        assert!(test.see(|bar| bar.drag.as_ref().unwrap().system));
    }
    let file = test
        .host
        .read_with(test.cx, |host, _| host.root.join("notes/甲.md"));
    assert_eq!(fs::read_to_string(file).unwrap(), "甲\n内容");
    assert!(test.busy(), "系统拖着的时候面板也不能收");
    test.cx.simulate_event(FileDropEvent::Ended);
    assert!(!test.busy());
    assert_eq!(test.log(), [TabEvent::DraggedOut], "标签本身什么也没变");
}

#[gpui::test]
fn an_empty_note_has_nothing_to_drag_out(cx: &mut TestAppContext) {
    let mut test = Test::new("empty", &["", "乙"], cx);
    let from = test.middle(0);
    test.hold(from);
    test.pull(from + point(px(0.), px(100.)));
    test.pull(point(px(-20.), from.y));
    let (empty, system) = test.see(|bar| {
        let drag = bar.drag.as_ref().unwrap();
        (drag.torn.as_ref().unwrap().card.empty, drag.system)
    });
    assert!(empty && !system);
    test.release(point(px(-20.), from.y));
    assert!(!test.busy());
}

#[gpui::test]
fn widths_wait_while_closing_in_a_row(cx: &mut TestAppContext) {
    let titles = ["一二三四五六"; 6];
    let mut test = Test::new("freeze", &titles, cx);
    let width = test.at(0).size.width;
    assert!(width < px(80.), "六个放不下，已经压过：{width:?}");
    let at = test.cross(5);
    test.cx.simulate_mouse_move(at, None, Modifiers::none());
    test.click(at);
    test.settle();
    assert_eq!(test.log(), [TabEvent::Close(test.ids[5])]);
    assert_eq!(test.at(0).size.width, width, "鼠标还在，宽度不变");
    test.cx
        .simulate_mouse_move(at + point(px(0.), px(200.)), None, Modifiers::none());
    test.settle();
    assert!(test.at(0).size.width > width);
}

#[gpui::test]
fn middle_click_closes(cx: &mut TestAppContext) {
    let mut test = Test::new("middle", &["甲", "乙"], cx);
    let (at, none) = (test.middle(0), Modifiers::none());
    test.cx.simulate_mouse_down(at, MouseButton::Middle, none);
    test.cx.simulate_mouse_up(at, MouseButton::Middle, none);
    assert_eq!(test.log(), [TabEvent::Close(test.ids[0])]);
}

#[gpui::test]
fn the_active_tab_scrolls_into_view(cx: &mut TestAppContext) {
    let titles = ["标签"; 14];
    let mut test = Test::new("scroll", &titles, cx);
    let (left, right) = test.see(|bar| {
        assert!(bar.view.overflow);
        let left = bar.bar.left();
        (left + px(bar.view.left), left + px(bar.view.right))
    });
    assert!(test.at(13).right() <= right);
    let first = test.ids[0];
    test.host.update(test.cx, |host, cx| {
        host.library.activate(first);
        cx.notify();
    });
    test.settle();
    assert!(test.at(0).left() >= left);
}

#[gpui::test]
fn menu_duplicates_and_deletes(cx: &mut TestAppContext) {
    let mut test = Test::new("menu", &["甲", "乙"], cx);
    test.choose(0, 1);
    assert_eq!(test.log(), [TabEvent::Duplicate(test.ids[0])]);
    test.choose(0, 2);
    assert_eq!(test.log(), [TabEvent::Delete(test.ids[0])]);
    assert!(!test.busy());
}

#[gpui::test]
fn renaming_in_place(cx: &mut TestAppContext) {
    let mut test = Test::new("rename", &["甲", "乙"], cx);
    let id = test.ids[0];
    test.choose(0, 0);
    assert!(test.busy());
    test.cx.simulate_input("周报");
    test.cx.simulate_keystrokes("enter");
    assert_eq!(test.log(), [TabEvent::Rename(id, "周报".into())]);
    assert!(!test.busy());
    let host = test.host.clone();
    let returned = |window: &mut Window, cx: &mut App| host.read(cx).focus.is_focused(window);
    assert!(test.cx.update(returned), "键盘还回去");

    test.choose(0, 0);
    test.cx.simulate_input("不要");
    test.cx.simulate_keystrokes("escape");
    assert!(test.log().is_empty() && !test.busy());

    test.choose(0, 0);
    test.cx.simulate_keystrokes("enter");
    assert!(test.log().is_empty(), "没改就不固定名字");

    test.choose(0, 0);
    test.cx.simulate_keystrokes("backspace enter");
    assert_eq!(test.log(), [TabEvent::Rename(id, String::new())]);
}

#[gpui::test]
fn double_click_renames_and_clicking_away_confirms(cx: &mut TestAppContext) {
    let mut test = Test::new("double", &["甲", "乙"], cx);
    let at = test.middle(0);
    test.double_click(at);
    assert_eq!(test.log(), [TabEvent::Activate(test.ids[0])]);
    assert!(test.busy());
    test.cx.simulate_input("新名");
    test.click(point(px(200.), px(300.)));
    assert_eq!(test.log(), [TabEvent::Rename(test.ids[0], "新名".into())]);
    assert!(!test.busy());
}

#[gpui::test]
fn enter_while_composing_does_not_confirm(cx: &mut TestAppContext) {
    let mut test = Test::new("compose", &["甲", "乙"], cx);
    test.choose(0, 0);
    let input = test.see(|bar| bar.rename.as_ref().unwrap().input.clone());
    input.update_in(test.cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "zhou", None, window, cx);
    });
    test.cx.simulate_keystrokes("enter");
    assert!(test.busy() && test.log().is_empty());
}
