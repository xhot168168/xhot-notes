//! 用脚本代替真鼠标，把刘海完整演一遍，不影响正在用电脑的人。
//!
//!     cargo run --release --example demo -- <屏幕名片段> [keyboard]
//!
//! 到了值得看的时刻打印「看 名字」，配合截图脚本用。数据放在临时目录。
//! 默认不真的拿走键盘；加上 `keyboard` 才拿，自动构建的机器上总是拿。

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AsyncApp, WindowHandle};
use xhot_notes::notch::cover::Cover;
use xhot_notes::notch::{Cursor, Eyes, Mouse, Screen, platform};
use xhot_notes::settings::{PanelSize, Settings, Summon};
use xhot_notes::ui::{self, Shell};

/// 坐标从屏幕顶边中点算起。
enum Do {
    Move(f32, f32),
    /// 按下又马上松开，快到看鼠标时已经松了。
    Click(f32, f32),
    DragFiles(f32, f32),
    Drop,
    Cover(Cover),
    /// 相当于按快捷键。
    Toggle,
    Set(fn(&mut Settings)),
    /// 拔掉演示用的屏幕；只有一块屏时没有效果。
    Unplug,
    Plug,
    /// 只为了在这一刻看一眼。
    Look,
}
use Do::*;

const SHOT: Duration = Duration::from_millis(350);
/// 做什么、等几秒、那一刻叫什么。
const SCRIPT: &[(Do, f32, &str)] = &[
    (Move(0., 500.), 0.9, "收着"),
    (Move(0., 10.), 0.7, "悬停展开"),
    (Move(0., 700.), 0.8, "移开后收回"),
    (DragFiles(0., 60.), 0.7, "拖着文件靠近"),
    (Drop, 0., ""),
    (Move(0., 700.), 0.7, ""),
    (Set(|s| s.summon = Summon::Click), 0., ""),
    (Move(0., 10.), 0.6, "点击模式只探头"),
    (Click(0., 10.), 0.6, "点击后展开"),
    (Click(0., 700.), 0.6, ""),
    (Set(|s| s.summon = Summon::Hover), 0., ""),
    (Cover(Cover::Maximized), 1.5, "最大化时的细边"),
    (Cover(Cover::Fullscreen), 1.5, "全屏时"),
    (Move(0., 1.), 0.7, "全屏时悬停"),
    (Toggle, 0.7, "全屏时按快捷键"),
    (Set(|s| s.panel = PanelSize::Large), 0.7, "换成大号"),
    (Set(|s| s.panel = PanelSize::Medium), 0.5, ""),
    (Cover(Cover::Clear), 0., ""),
    (Move(0., 700.), 0.1, ""),
    (Unplug, 1.6, "拔掉屏幕后"),
    (Plug, 1.6, "插回来"),
    (Set(|s| s.drawn_notch = false), 0.6, "关掉画的刘海"),
    (Set(|s| s.drawn_notch = true), 0.6, ""),
    (Move(0., 10.), 0.5, ""),
    (Click(0., 200.), 0.1, ""),
    (Move(0., 700.), 0.8, "点过以后移开"),
    (Click(0., 700.), 1., "点外面后"),
    (Look, 4., "结束"),
];

struct World {
    screen: Screen,
    screens: Vec<Screen>,
    unplugged: bool,
    mouse: Mouse,
    cover: Cover,
    keyboard: bool,
}

struct Scripted(Rc<RefCell<World>>);

impl Eyes for Scripted {
    fn mouse(&mut self) -> Mouse {
        self.0.borrow().mouse.clone()
    }

    fn screens(&mut self) -> Vec<Screen> {
        let world = self.0.borrow();
        let mut screens = world.screens.clone();
        screens.retain(|screen| !world.unplugged || *screen != world.screen);
        screens
    }

    fn cover(&mut self, _: &Screen) -> Cover {
        self.0.borrow().cover
    }

    fn may_take_keyboard(&self) -> bool {
        self.0.borrow().keyboard
    }
}

fn shell(cx: &mut AsyncApp) -> WindowHandle<Shell> {
    let windows = cx.update(|cx| cx.windows());
    windows[0].downcast::<Shell>().expect("只有刘海窗口")
}

fn act(world: &RefCell<World>, step: &Do, cx: &mut AsyncApp) {
    let mut world = world.borrow_mut();
    match *step {
        Move(x, y) | Click(x, y) | DragFiles(x, y) => {
            world.mouse.at = Some(Cursor {
                screen: world.screen.id.clone(),
                at: (world.screen.size.0 / 2. + x, y),
            });
            world.mouse.clicks += u32::from(matches!(step, Click(..)));
            world.mouse.files = matches!(step, DragFiles(..));
            world.mouse.pressed = world.mouse.files;
        }
        Drop => {
            world.mouse.files = false;
            world.mouse.pressed = false;
        }
        Cover(cover) => world.cover = cover,
        Unplug => world.unplugged = true,
        Plug => world.unplugged = false,
        Look => {}
        Toggle => {
            drop(world);
            let _ = shell(cx).update(cx, |shell, window, cx| shell.toggle(window, cx));
        }
        Set(change) => {
            drop(world);
            let _ = shell(cx).update(cx, |shell, window, cx| {
                shell.change_settings(change, window, cx)
            });
        }
    }
}

const SAMPLE: &str = "# 今日计划
- [x] 发布 XHot Todo
- [ ] 写 **XHot Notes** 方案
- [ ] 看 `GPUI` 弹窗
> 灵感来了先记下，晚点再整理

机票 1280 + 酒店 460 × 2 =
";

fn main() {
    let mut args = std::env::args().skip(1);
    let wanted = args.next().unwrap_or_default();
    let keyboard = args.any(|arg| arg == "keyboard") || std::env::var_os("CI").is_some();
    let state = std::env::temp_dir().join(format!("xhot-notes-demo-{}", std::process::id()));
    let folders = ui::Folders {
        notes: state.join("notes"),
        state: state.clone(),
    };
    std::fs::create_dir_all(&folders.notes).expect("建不了临时目录");
    std::fs::write(folders.notes.join("今日计划.md"), SAMPLE).expect("写不了示例笔记");
    gpui_platform::application().run(move |cx| {
        let screens = platform::screens();
        let screen = screens
            .iter()
            .find(|screen| screen.name.contains(&wanted))
            .expect("没有这块屏幕")
            .clone();
        println!("{screen:?}");
        let started = Instant::now();
        let real = platform::Eyes::default().cover(&screen);
        println!("真实的顶部窗口：{real:?}，判断用了 {:?}", started.elapsed());

        let world = Rc::new(RefCell::new(World {
            screen,
            screens,
            unplugged: false,
            mouse: Mouse::default(),
            cover: Cover::Clear,
            keyboard,
        }));
        ui::open(folders, Box::new(Scripted(world.clone())), cx);
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let status = shell(cx).update(cx, |shell, _, _| shell.hotkey_status());
            println!("快捷键：{status:?}");
            for (step, seconds, name) in SCRIPT {
                act(&world, step, cx);
                let pause = Duration::from_secs_f32(*seconds);
                cx.background_executor().timer(pause).await;
                if !name.is_empty() {
                    println!("看 {name}");
                    // 等截图脚本拍完再往下演。
                    cx.background_executor().timer(SHOT).await;
                }
            }
            let _ = std::fs::remove_dir_all(state);
            std::process::exit(0);
        })
        .detach();
    });
}
