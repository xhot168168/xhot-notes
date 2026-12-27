//! 用脚本代替真鼠标，把刘海完整演一遍，不影响正在用电脑的人。
//!
//!     cargo run --release --example demo -- <屏幕名片段>
//!
//! 到了值得看的时刻打印「看 名字」，配合截图脚本用。数据放在临时目录。

use std::time::Instant;

use xhot_notes::notch::{Cursor, platform};
use xhot_notes::ui;

/// 时刻、离屏幕顶边中点的位置、是否按下、名字。
type Beat = (f32, (f32, f32), bool, &'static str);
const SCRIPT: &[Beat] = &[
    (0.0, (0., 500.), false, "收着"),
    (1.0, (0., 10.), false, ""),
    (1.09, (0., 10.), false, "探头"),
    (1.2, (0., 10.), false, ""),
    (1.9, (0., 200.), false, "展开"),
    (2.6, (0., 700.), false, ""),
    (3.4, (0., 700.), false, "移开后收回"),
    (3.6, (0., 10.), false, ""),
    (4.2, (0., 200.), true, ""),
    (4.3, (0., 700.), false, ""),
    (5.6, (0., 700.), false, "点过以后移开"),
    (5.8, (0., 700.), true, ""),
    (5.9, (0., 700.), false, ""),
    (6.6, (0., 700.), false, "点外面后"),
    (11.0, (0., 700.), false, "结束"),
];

fn main() {
    let wanted = std::env::args().nth(1).unwrap_or_default();
    let state = std::env::temp_dir().join(format!("xhot-notes-demo-{}", std::process::id()));
    let folders = ui::Folders {
        notes: state.join("notes"),
        state,
    };
    gpui_platform::application().run(move |cx| {
        let screen = platform::screens()
            .into_iter()
            .find(|screen| screen.name.contains(&wanted))
            .expect("没有这块屏幕");
        println!("{screen:?}");
        let start = Instant::now();
        let last = std::cell::Cell::new(usize::MAX);
        let eyes = move || {
            let now = start.elapsed().as_secs_f32();
            let at = SCRIPT.iter().rposition(|beat| beat.0 <= now).unwrap_or(0);
            let (_, (x, y), pressed, name) = SCRIPT[at];
            if last.replace(at) != at && !name.is_empty() {
                println!("看 {name}");
                if name == "结束" {
                    std::process::exit(0);
                }
            }
            let cursor = Cursor {
                screen: screen.id.clone(),
                at: (screen.size.0 / 2. + x, y),
            };
            (Some(cursor), pressed)
        };
        ui::open(folders, Box::new(eyes), cx);
    });
}
