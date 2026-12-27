//! 看 XHot 的各种样子：上面是定住的表情和探头过程，下面按时间表演一遍，最后真实地跑一会儿。
//!
//!     cargo run --release --example mascot -- <屏幕名片段>
//!     cargo run --release --example mascot -- save <目录>
//!
//! 时间由程序推进，每次到同一刻都是同一个样子。值得截图时打印「看 名字」，演完自动退出。
//! `save` 不开窗口，直接按 1 倍和 2 倍屏各画一套存进目录，锁着屏也能用；只支持 macOS。

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    ActivationPolicy, Bounds, Context, Div, HeadlessAppContext, Hsla, Task, Window, WindowBounds,
    WindowKind, WindowOptions, black, div, point, prelude::*, px, rgb, size, white,
};
use xhot_notes::notch::motion::{OPEN, Spring};
use xhot_notes::notch::platform;
use xhot_notes::ui::mascot::{Mascot, Mood, PEEK_SIZE};
use xhot_ui::{Accent, Appearance, FONT, Theme};

const SHOT: Duration = Duration::from_millis(350);
const FRAME: f32 = 1. / 120.;
const SIZE: (f32, f32) = (620., 308.);
/// 最后真实地跑多久：先笑一次，再等它眨一次眼。
const LIVE: Duration = Duration::from_secs(14);

enum Do {
    Feel(Mood),
    Nod,
    /// 刘海探头或缩回。
    Peek(bool),
    Wait,
}
use Do::*;

/// 做什么、过几秒、那一刻叫什么。
const SCRIPT: &[(Do, f32, &str)] = &[
    (Wait, 0.1, "睁眼"),
    (Feel(Mood::Happy), 0.05, "开始笑"),
    (Wait, 0.05, "弹起"),
    (Wait, 0.4, "笑着"),
    (Feel(Mood::Happy), 1.2, "再存一次还在笑"),
    (Wait, 0.27, "笑完恢复中"),
    (Wait, 0.5, "恢复"),
    (Feel(Mood::Worried), 0.07, "开始发愁"),
    (Wait, 0.5, "发愁"),
    (Feel(Mood::Happy), 0.06, "从愁到笑"),
    (Feel(Mood::Calm), 1., ""),
    (Wait, 9.08, "眨眼"),
    (Wait, 0.3, ""),
    (Nod, 0.06, "开始点头"),
    (Wait, 0.12, "头最低"),
    (Wait, 0.12, "抬头"),
    (Wait, 0.4, "点完头"),
    (Peek(true), 0.06, "探头一点"),
    (Wait, 0.05, "探头一半"),
    (Wait, 0.2, "探出来往下看"),
    (Wait, 0.8, "看完抬眼"),
    (Feel(Mood::Happy), 0.5, "探头时笑"),
    (Peek(false), 0.08, "缩回一半"),
    (Wait, 0.6, "缩回"),
];

struct Stage {
    /// 定住的三种表情。
    still: [Mascot; 3],
    actor: Mascot,
    peek: Spring,
    /// 真实运行时，上次画是什么时候。
    drawn: Option<Instant>,
    frames: u32,
    wake: Option<Task<()>>,
}

impl Stage {
    fn new() -> Self {
        let still = [Mood::Calm, Mood::Happy, Mood::Worried].map(|mood| {
            let mut mascot = Mascot::default();
            mascot.set_mood(mood);
            // 第一次只是开始，笑的时候 1.4 秒后会恢复，停在中间。
            mascot.tick(0.);
            mascot.tick(1.);
            mascot
        });
        Self {
            still,
            actor: Mascot::default(),
            peek: Spring::new(0.),
            drawn: None,
            frames: 0,
            wake: None,
        }
    }

    fn act(&mut self, step: &Do, seconds: f32) {
        match step {
            Feel(mood) => self.actor.set_mood(*mood),
            Nod => self.actor.nod(),
            Peek(out) => {
                self.peek.aim(if *out { 1. } else { 0. });
                if *out {
                    self.actor.glance();
                }
            }
            Wait => {}
        }
        for _ in 0..(seconds / FRAME).round() as usize {
            self.actor.tick(FRAME);
            self.peek.advance(FRAME, OPEN, 1.);
        }
    }

    /// 和刘海里一样：动的时候接着画，静止时定好时间再醒。
    fn run_live(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drawn) = self.drawn else { return };
        self.drawn = Some(Instant::now());
        self.frames += 1;
        self.actor.tick(drawn.elapsed().as_secs_f32());
        if self.actor.is_moving() {
            window.request_animation_frame();
            return;
        }
        let rest = self.actor.next_wake();
        self.wake = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(rest).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
    }
}

/// 刘海探头时的样子：中间是原来的刘海，两边各多出 `side` 宽。
fn notch(mascot: &Mascot, amount: f32, rest: (f32, f32), side: f32, saved: &'static str) -> Div {
    let height = rest.1 + 2. * amount;
    let grown = side * amount;
    div().w(px(rest.0 + side * 2.)).h(px(34.)).child(
        div()
            .relative()
            .mx_auto()
            .w(px(rest.0 + grown * 2.))
            .h(px(height))
            .rounded_b(px(10.))
            .bg(black())
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left(px(grown - PEEK_SIZE.0 - (side - PEEK_SIZE.0) / 2. * amount))
                    .top(px((height - PEEK_SIZE.1) / 2.))
                    .child(mascot.render_peek(amount)),
            )
            .child(
                div()
                    .absolute()
                    .right(px(12.))
                    .h_full()
                    .flex()
                    .items_center()
                    .text_size(px(11.))
                    .text_color(white().opacity(0.72 * ((amount - 0.5) * 2.).max(0.)))
                    .child(saved),
            ),
    )
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.run_live(window, cx);
        let panel = |look: Appearance| {
            let theme = Theme::new(look, Accent::Teal);
            let (color, face): (Hsla, Hsla) = (theme.text, theme.background);
            let row = |mascot: &Mascot| {
                div()
                    .flex()
                    .items_end()
                    .gap_3()
                    .child(mascot.render(18., color, face))
                    .child(mascot.render(22., color, face))
                    .child(mascot.render(64., color, face))
            };
            div()
                .flex()
                .justify_between()
                .p_4()
                .bg(theme.background)
                .children(self.still.iter().map(row))
                .child(row(&self.actor))
        };
        let still = &self.still[0];
        div()
            .size_full()
            .flex()
            .flex_col()
            .font_family(FONT)
            .bg(rgb(0x5B7F95))
            .child(panel(Appearance::Light))
            .child(panel(Appearance::Dark))
            .child(div().flex().justify_between().px_4().pt_4().children(
                [0., 0.25, 0.5, 0.75, 1.].map(|amount| notch(still, amount, (40., 32.), 32., "")),
            ))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .p_4()
                    .child(notch(
                        &self.actor,
                        self.peek.value,
                        (185., 32.),
                        48.,
                        "已记下",
                    ))
                    .child(notch(
                        &self.actor,
                        self.peek.value,
                        (170., 26.),
                        48.,
                        "Saved",
                    )),
            )
    }
}

/// 不开窗口，用真的显卡画出来存成图片。
fn save(dir: &Path) {
    std::fs::create_dir_all(dir).expect("建不了目录");
    let fonts = gpui_platform::current_platform(true).text_system();
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(fonts, Arc::new(()), renderer);
    for scale in [1., 2.] {
        let window = cx
            .open_window(size(px(SIZE.0), px(SIZE.1)), |_, cx| {
                cx.new(|_| Stage::new())
            })
            .expect("打不开窗口");
        cx.simulate_window_scale_factor_change(window.into(), scale);
        for (i, (step, seconds, name)) in SCRIPT.iter().enumerate() {
            let drawn = cx.update(|cx| {
                window.update(cx, |stage, _, cx| {
                    stage.act(step, *seconds);
                    cx.notify();
                })
            });
            drawn.expect("窗口没了");
            cx.run_until_parked();
            if !name.is_empty() {
                let image = cx.capture_screenshot(window.into()).expect("画不出来");
                let file = dir.join(format!("{scale}x-{i:02}-{name}.png"));
                image.save(&file).expect("存不了图片");
                println!("看 {name}");
            }
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let wanted = args.next().unwrap_or_default();
    if wanted == "save" {
        save(Path::new(&args.next().expect("要存到哪个目录")));
        return;
    }
    gpui_platform::application().run(move |cx| {
        cx.set_activation_policy(ActivationPolicy::Accessory);
        let screens = platform::screens();
        let screen = screens.iter().find(|screen| screen.name.contains(&wanted));
        println!("{:?}", screen.expect("没有这块屏幕"));
        let display = cx
            .displays()
            .into_iter()
            .find(|display| {
                let width = f32::from(display.bounds().size.width);
                screen.is_some_and(|screen| (screen.size.0 - width).abs() < 1.)
            })
            .expect("GPUI 没找到这块屏幕");
        let area = Bounds {
            origin: display.bounds().origin + point(px(60.), px(120.)),
            size: size(px(SIZE.0), px(SIZE.1)),
        };
        let options = WindowOptions {
            kind: WindowKind::PopUp,
            titlebar: None,
            focus: false,
            display_id: Some(display.id()),
            window_bounds: Some(WindowBounds::Windowed(area)),
            inactive_frame_interval: None,
            ..Default::default()
        };
        let opened = cx.open_window(options, |_, cx| cx.new(|_| Stage::new()));
        cx.spawn(async move |cx| {
            let window = opened.await.expect("打不开窗口");
            let clock = cx.background_executor().clone();
            let sleep = |time| clock.timer(time);
            sleep(Duration::from_millis(500)).await;
            for (step, seconds, name) in SCRIPT {
                let _ = window.update(cx, |stage, _, cx| {
                    stage.act(step, *seconds);
                    cx.notify();
                });
                if !name.is_empty() {
                    sleep(Duration::from_millis(60)).await;
                    println!("看 {name}");
                    // 等截图脚本拍完再往下演。
                    sleep(SHOT).await;
                }
            }
            let _ = window.update(cx, |stage, _, cx| {
                stage.actor = Mascot::default();
                stage.actor.set_mood(Mood::Happy);
                stage.drawn = Some(Instant::now());
                cx.notify();
            });
            sleep(LIVE).await;
            let _ = window.update(cx, |stage, _, _| {
                println!(
                    "真实运行 {LIVE:?}，笑一次、眨一次，画了 {} 帧",
                    stage.frames
                );
            });
            std::process::exit(0);
        })
        .detach();
    });
}
