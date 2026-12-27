//! 依次摆出几种样子，配合截图用。窗口不抢焦点，演完自动退出。
//!
//!     cargo run --release -p xhot-editor --example demo -- <light|dark> [主题色]

use std::time::Duration;

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, EntityInputHandler as _, Focusable as _,
    IntoElement, Keystroke, ParentElement as _, Render, Styled as _, Window, WindowBounds,
    WindowKind, WindowOptions, div, point, px, size,
};
use xhot_editor::Editor;
use xhot_ui::{Accent, Appearance, FONT, Lang, Theme};

const PLAN: &str = "# 今日计划\n\
    - [x] 发布 XHot Todo\n\
    - [ ] 写 **XHot Notes** 方案\n\
    - [ ] 看 `GPUI` 弹窗\n\
    > 灵感来了先记下，晚点再整理\n\
    机票 1280 + 酒店 460 × 2 =";

const FORMATS: &str = "## 二级标题 Heading\n\
    中英混排 mixed text，**粗体**、*斜体 italic*、~~删除线~~，还有[链接](https://example.com)和 `code`，写长了会自动换行，标点不会落到行首。🎉\n\
    ### 三级标题\n\
    - 无序列表\n  - 缩进一级\n\
    1. 有序列表\n2. 第二项\n   1. 里面一层\n\
    ---\n\
    ```rust\nfn main() {\n    println!(\"你好\");\n}\n```\n\
    > 引用里有 **粗体**\n> - 也能放列表\n";

const WRAP: &str = "# 标题也可能很长很长，长到一行放不下的时候要能换行\n\
    - [x] 做完的事写得很长，删除线要跟着折到第二行，不能只划第一行就停下来了\n\
    100. 三位数的编号后面跟着一段比较长的文字，第二行要和第一行的开头对齐才行\n\
    https://example.com/a/very/long/path/that/does/not/fit/on/one/line/at/all.html\n\
    用 `cargo run --release --example demo` 跑起来看看，***又粗又斜 both***。\n";

type Scene = (&'static str, &'static str, fn(&mut Stage));

/// 演示时能做的几件事。
struct Stage<'a> {
    editor: &'a Entity<Editor>,
    window: &'a mut Window,
    cx: &'a mut App,
}

impl Stage<'_> {
    fn keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            let keystroke = Keystroke::parse(key).expect("按键写错了");
            self.window.dispatch_keystroke(keystroke, self.cx);
            self.window.draw(self.cx).clear(self.cx);
        }
    }

    fn type_text(&mut self, text: &str) {
        self.editor.update(self.cx, |editor, cx| {
            editor.replace_text_in_range(None, text, self.window, cx);
        });
    }

    fn compose(&mut self, text: &str) {
        self.editor.update(self.cx, |editor, cx| {
            editor.replace_and_mark_text_in_range(None, text, None, self.window, cx);
        });
    }

    fn set_lang(&mut self, lang: Lang) {
        self.editor
            .update(self.cx, |editor, cx| editor.set_lang(lang, cx));
    }
}

const BOTTOM: &str = if cfg!(target_os = "macos") {
    "cmd-down"
} else {
    "ctrl-end"
};

const SCENES: &[Scene] = &[
    ("plan", PLAN, |stage| {
        stage.keys(BOTTOM);
        stage.keys("up up end");
    }),
    ("formats", FORMATS, |_| {}),
    ("bottom", FORMATS, |stage| stage.keys(BOTTOM)),
    ("marks", FORMATS, |stage| {
        stage.keys("down home");
        for _ in 0..18 {
            stage.keys("right");
        }
    }),
    ("code", FORMATS, |stage| {
        stage.keys(BOTTOM);
        stage.keys("up up up up up up");
    }),
    ("wrap", WRAP, |stage| stage.keys(BOTTOM)),
    ("menu", "# 今日计划\n", |stage| {
        stage.keys(BOTTOM);
        stage.set_lang(Lang::Zh);
        stage.type_text("/");
    }),
    ("menu-flipped", PLAN, |stage| {
        stage.keys(BOTTOM);
        stage.keys("enter enter");
        stage.set_lang(Lang::En);
        stage.type_text("/");
        stage.type_text("l");
        stage.keys("down");
    }),
    ("composing", PLAN, |stage| {
        stage.keys("down down end");
        stage.compose("ni hao");
    }),
    ("all", PLAN, |stage| {
        stage.keys(if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        });
    }),
];

/// 摆成面板里的大小和底色。
struct Panel {
    editor: Entity<Editor>,
    theme: Theme,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(self.theme.background)
            .text_color(self.theme.text)
            .font_family(FONT)
            .child(self.editor.clone())
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let appearance = match args.next().as_deref() {
        Some("dark") => Appearance::Dark,
        _ => Appearance::Light,
    };
    let accent = args.next().unwrap_or_default();
    let accent = Accent::ALL
        .into_iter()
        .find(|known| format!("{known:?}").eq_ignore_ascii_case(&accent))
        .unwrap_or(match appearance {
            Appearance::Light => Accent::Teal,
            Appearance::Dark => Accent::Orange,
        });
    let theme = Theme::new(appearance, accent);
    gpui_platform::application().run(move |cx: &mut App| {
        xhot_editor::bind_keys(cx);
        let options = WindowOptions {
            focus: false,
            // 浮在上面：被别的窗口盖住时系统不再刷新它，截到的是旧画面。
            kind: WindowKind::PopUp,
            titlebar: None,
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(80.), px(120.)),
                size(px(480.), px(320.)),
            ))),
            ..Default::default()
        };
        let opened = cx.open_window(options, move |window, cx| {
            let editor = cx.new(|cx| Editor::new("", theme, window, cx));
            cx.new(|_| Panel { editor, theme })
        });
        cx.spawn(async move |cx| {
            let window = opened.await.expect("打不开窗口");
            let editor = window
                .update(cx, |panel, _, _| panel.editor.clone())
                .expect("窗口关了");
            for (name, text, act) in SCENES {
                cx.update_window(window.into(), |_, window, cx| {
                    window.focus(&editor.focus_handle(cx), cx);
                    // 清空一次，光标和滚动位置才回到开头。
                    editor.update(cx, |editor, cx| editor.set_text("", cx));
                    window.draw(cx).clear(cx);
                    editor.update(cx, |editor, cx| editor.set_text(text, cx));
                    window.draw(cx).clear(cx);
                    act(&mut Stage {
                        editor: &editor,
                        window,
                        cx,
                    });
                    // 上面自己画的几帧不会上屏。
                    window.refresh();
                })
                .expect("窗口关了");
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                println!("看 {name}");
                cx.background_executor()
                    .timer(Duration::from_millis(900))
                    .await;
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
