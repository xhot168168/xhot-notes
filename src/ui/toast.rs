//! 底部的提示条：删除后可以撤销，没做成的事说明原因。同时只有一条，新的顶掉旧的。

use std::time::{Duration, Instant};

use gpui::{Context, MouseButton, SharedString, Task, div, prelude::*, px, relative};
use xhot_ui::widgets::pressable_on;

use super::shell::Shell;
use crate::notch::motion::{Feel, Spring};

const STAY: Duration = Duration::from_secs(5);
/// 没有倒计时的提示，鼠标移开后至少再留一会儿。
const LINGER: Duration = Duration::from_secs(2);
/// 倒计时条多粗。
const BAR: f32 = 2.;
const FADE: Feel = Feel {
    response: 0.24,
    damping: 1.,
};

pub struct Toast {
    pub text: SharedString,
    pub undo: bool,
    shown: Spring,
    /// 上次开始或停住时还剩多久。
    left: Duration,
    /// 从什么时候接着走的；鼠标停在上面时是 `None`。
    running: Option<Instant>,
    timer: Option<Task<()>>,
}

impl Toast {
    pub fn is_moving(&self) -> bool {
        self.shown.is_moving()
    }

    pub fn tick(&mut self, elapsed: f32) {
        self.shown.advance(elapsed, FADE, 1.);
    }

    /// 还剩多久消失。
    fn left(&self, now: Instant) -> Duration {
        let gone = self.running.map_or(Duration::ZERO, |since| now - since);
        self.left.saturating_sub(gone)
    }

    /// 倒计时条正在缩短。
    pub fn is_counting(&self) -> bool {
        self.undo && self.running.is_some()
    }

    /// 停在此刻。
    fn pause(&mut self, now: Instant) {
        self.left = self.left(now);
        self.running = None;
        self.timer = None;
    }

    #[cfg(test)]
    pub fn is_leaving(&self) -> bool {
        self.shown.target() == 0.
    }

    pub fn is_gone(&self) -> bool {
        self.shown.target() == 0. && !self.is_moving()
    }
}

impl Shell {
    pub(super) fn say(&mut self, text: String, undo: bool, cx: &mut Context<Self>) {
        eprintln!("{text}");
        let mut shown = Spring::new(0.);
        shown.aim(1.);
        self.toast = Some(Toast {
            text: text.into(),
            undo,
            shown,
            left: STAY,
            running: None,
            timer: None,
        });
        // 面板收着时没人看见，等展开了再开始计时。
        if self.is_open() {
            self.expire_toast(STAY, cx);
        }
        cx.notify();
    }

    pub(super) fn toast_seen(&mut self, cx: &mut Context<Self>) {
        self.expire_toast(STAY, cx);
    }

    fn expire_toast(&mut self, after: Duration, cx: &mut Context<Self>) {
        if let Some(toast) = &mut self.toast {
            toast.left = after;
            toast.running = Some(cx.background_executor().now());
            toast.timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(after).await;
                let _ = this.update(cx, |this, cx| this.hide_toast(cx));
            }));
        }
    }

    pub(super) fn hide_toast(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if let Some(toast) = &mut self.toast {
            toast.pause(now);
            toast.shown.aim(0.);
            cx.notify();
        }
    }

    pub(super) fn hover_toast(&mut self, over: bool, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(toast) = &mut self.toast else { return };
        // 已经在消失的不拉回来。
        if toast.shown.target() == 0. {
            return;
        }
        if over {
            toast.pause(now);
        } else {
            // 有倒计时条的从停住的地方接着走，不让它忽然变长。
            let least = if toast.undo { Duration::ZERO } else { LINGER };
            let left = toast.left(now).max(least);
            self.expire_toast(left, cx);
        }
        cx.notify();
    }

    /// `bottom` 是离面板底边多远。
    pub(super) fn render_toast(
        &self,
        bottom: f32,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let toast = self.toast.as_ref()?;
        let theme = &self.theme;
        let shown = toast.shown.value.clamp(0., 1.);
        let bar = div()
            .id("toast")
            .relative()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(14.))
            .pr(px(if toast.undo { 6. } else { 14. }))
            .pt(px(6.))
            .pb(px(if toast.undo { 6. + BAR } else { 6. }))
            .rounded(px(10.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .shadow_md()
            .text_size(px(13.))
            .line_height(px(19.))
            .occlude()
            // 点它不该让编辑器失去焦点。
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_hover(cx.listener(|this, over: &bool, _, cx| this.hover_toast(*over, cx)))
            .child(
                div()
                    .min_w_0()
                    .py(px(2.))
                    .truncate()
                    .child(toast.text.clone()),
            )
            .when(toast.undo, |bar| {
                let left = toast.left(cx.background_executor().now());
                let left = left.as_secs_f32() / STAY.as_secs_f32();
                // 左右让开胶囊的圆角。右端往左缩。
                let countdown = div()
                    .absolute()
                    .left(px(10.))
                    .right(px(10.))
                    .bottom_0()
                    .h(px(BAR))
                    .child(
                        div()
                            .debug_selector(|| "countdown".into())
                            .w(relative(left.min(1.)))
                            .h_full()
                            .rounded_full()
                            .bg(theme.accent),
                    );
                bar.child(countdown).child(
                    pressable_on("undo", 6., theme.accent.opacity(0.12), theme.accent)
                        .flex_none()
                        .px(px(9.))
                        .py(px(2.))
                        .text_color(theme.accent)
                        .child(self.texts().undo)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.undo_delete(window, cx);
                        })),
                )
            });
        Some(
            div()
                .absolute()
                .left(px(24.))
                .right(px(24.))
                .bottom(px(bottom - 10. * (1. - shown)))
                .flex()
                .justify_center()
                .opacity(shown)
                .child(bar),
        )
    }
}
