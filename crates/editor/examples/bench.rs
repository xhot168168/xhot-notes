//! 量一次按键要多久：改字、重新排版、画出整个编辑器。
//!
//!     cargo run --release -p xhot-editor --example bench
//!
//! 用真的字体和窗口，窗口不抢焦点，量完自动退出。

use std::time::Instant;

use gpui::{
    App, AppContext as _, Bounds, EntityInputHandler as _, Focusable as _, Keystroke, WindowBounds,
    WindowOptions, point, px, size,
};
use xhot_editor::Editor;
use xhot_ui::{Accent, Appearance, Theme};

const ROUNDS: usize = 300;

/// 像真笔记的一份文字，约一万字。
fn notes() -> String {
    let page = "# 今日计划\n\n\
        - [x] 发布 **XHot Todo**，写更新说明\n\
        - [ ] 看 `GPUI` 弹窗的[文档](https://example.com/docs)\n\
        1. 先把编辑器的排版写好，光标所在的地方露出 Markdown 符号，别的地方都收起来\n\
        2. 再接上输入法\n\n\
        > 灵感来了先记下，晚点再整理\n\n\
        机票 1280 + 酒店 460 × 2 =\n\n\
        这是一段比较长的正文，中文和 English 混在一起，要自动换行，标点不能落到行首。\
        写着写着想到别的事情，就先放在这里，等有空的时候再回来整理成单独的一篇。🎉\n\n\
        ```rust\nfn main() {\n    println!(\"你好\");\n}\n```\n\n";
    let mut text = String::new();
    while text.chars().count() < 10_000 {
        text.push_str(page);
    }
    text
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        xhot_editor::bind_keys(cx);
        let options = WindowOptions {
            focus: false,
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(80.), px(120.)),
                size(px(480.), px(408.)),
            ))),
            ..Default::default()
        };
        let paragraph = "一段写到底、从来不换行的文字，".repeat(667);
        let cases = [
            ("1 万字笔记，在中间打字", notes(), 0.5, "字"),
            ("1 万字笔记，在末尾打字", notes(), 1., "字"),
            ("1 万字笔记，反复回车", notes(), 0.5, "\n"),
            ("1 万字笔记，在开头输入 ```", notes(), 0., "`"),
            ("1 万字挤在一段里", paragraph, 0.5, "字"),
        ];
        let theme = Theme::new(Appearance::Light, Accent::Teal);
        let opened = cx.open_window(options, move |window, cx| {
            cx.new(|cx| Editor::new("", theme, window, cx))
        });
        cx.spawn(async move |cx| {
            let window = opened.await.expect("打不开窗口");
            let editor = window.update(cx, |_, _, cx| cx.entity()).expect("窗口关了");
            for (name, text, place, typed) in cases {
                let mut times = cx
                    .update_window(window.into(), |_, window, cx| {
                        measure(&editor, &text, place, typed, window, cx)
                    })
                    .expect("窗口关了");
                let first = times.remove(0);
                times.sort_by(f64::total_cmp);
                let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
                println!(
                    "{name}：中位 {:.2} ms，95% {:.2} ms，最长 {:.2} ms（首次打开 {first:.2} ms）",
                    at(0.5),
                    at(0.95),
                    at(1.),
                );
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

/// 第一个是打开这篇的时间，后面是每次按键的时间，毫秒。
fn measure(
    editor: &gpui::Entity<Editor>,
    text: &str,
    place: f64,
    typed: &str,
    window: &mut gpui::Window,
    cx: &mut App,
) -> Vec<f64> {
    let mut times = Vec::with_capacity(ROUNDS + 1);
    let mut time = |f: &mut dyn FnMut()| {
        let start = Instant::now();
        f();
        times.push(start.elapsed().as_secs_f64() * 1000.);
    };
    window.focus(&editor.focus_handle(cx), cx);
    // 先清空，否则和上一轮相同的行会直接沿用。
    editor.update(cx, |editor, cx| editor.set_text("", cx));
    window.draw(cx).clear(cx);
    time(&mut || {
        editor.update(cx, |editor, cx| editor.set_text(text, cx));
        window.draw(cx).clear(cx);
    });
    // 光标放到 `place` 处：整行的开头。
    let units = text.encode_utf16().count();
    let target = (units as f64 * place) as usize;
    let before: String =
        String::from_utf16_lossy(&text.encode_utf16().take(target).collect::<Vec<_>>());
    let at = before
        .rfind('\n')
        .map_or(0, |at| before[..at].encode_utf16().count());
    let at = if place == 1. || !text.contains('\n') {
        target
    } else {
        at
    };
    editor.update(cx, |editor, cx| {
        editor.replace_text_in_range(Some(at..at), " ", window, cx);
    });
    window.draw(cx).clear(cx);
    for round in 0..ROUNDS {
        // 偶尔删掉一些，免得文字越来越长。
        if round % 3 == 2 {
            let keystroke = Keystroke::parse("backspace").expect("按键写错了");
            time(&mut || {
                window.dispatch_keystroke(keystroke.clone(), cx);
                window.draw(cx).clear(cx);
            });
        } else {
            time(&mut || {
                editor.update(cx, |editor, cx| {
                    editor.replace_text_in_range(None, typed, window, cx);
                });
                window.draw(cx).clear(cx);
            });
        }
    }
    times
}
