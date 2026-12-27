//! 收着的刘海里露出来的东西：XHot 探头，和「已记下」。
//!
//! 真刘海中间是一块黑的硬件，什么也显示不出来，只能画在比它宽出去的左右两截里。

use std::time::{Duration, Instant};

use gpui::{Context, div, prelude::*, px};
use xhot_ui::icons;
use xhot_ui::widgets::icon;

use super::shell::Shell;
use crate::notch::motion::{CLOSE, OPEN, Spring};
use crate::notch::shape::Outline;
use crate::notch::{DRAWN, MARGIN};

/// 探头时两侧一共宽出多少。
const WIDEN: f32 = 64.;
/// 因为收起面板而保存时，探头笑多久。
const NOD: Duration = Duration::from_millis(1200);
/// 保存之后多久以内算「刚记下」。
const FRESH: Duration = Duration::from_secs(2);
/// 刘海比这还矮时是一条细边，放不下东西。
const LOW: f32 = 20.;

/// 收起时顺便探个头。形状只画在这里，不影响刘海的唤起规则。
pub struct Nod(Spring);

impl Default for Nod {
    fn default() -> Self {
        Self(Spring::new(0.))
    }
}

impl Nod {
    pub fn is_moving(&self) -> bool {
        self.0.is_moving()
    }

    pub fn tick(&mut self, elapsed: f32) {
        let feel = if self.0.target() == 0. { CLOSE } else { OPEN };
        self.0.advance(elapsed, feel, 1.);
    }
}

impl Shell {
    /// 静止时的刘海多宽，和是不是真刘海。
    fn resting_notch(&self) -> (f32, bool) {
        let inset = self.notch.top_inset();
        let real = self.notch.screens().iter().filter_map(|it| it.notch);
        { real }
            .find(|notch| notch.1 == inset)
            .map_or((DRAWN.0, false), |notch| (notch.0, true))
    }

    pub(super) fn nod(&mut self, cx: &mut Context<Self>) {
        // 面板正从宽往窄收，直接停在探头的宽度上，不必再长一次。
        self.nod.0 = Spring::new(1.);
        self.nod_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOD).await;
            let _ = this.update(cx, |this, cx| {
                this.nod.0.aim(0.);
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn outline(&self) -> Outline {
        let mut outline = self.notch.outline();
        let nod = self.nod.0.value;
        if nod > 0. && outline.height >= LOW {
            let wanted = self.resting_notch().0 + WIDEN * nod;
            outline.width = outline.width.max(wanted);
        }
        outline
    }

    pub(super) fn render_peek(&self, outline: Outline) -> Option<impl IntoElement + use<>> {
        let (rest, real) = self.resting_notch();
        // 展开成面板的途中宽度也在变，这时该让位给面板里的内容。
        let fade = (1. - self.notch.reveal() * 5.).max(0.);
        let amount = ((outline.width - rest) / WIDEN).clamp(0., 1.) * fade;
        if amount <= 0.01 || outline.height < LOW {
            return None;
        }
        let side = ((outline.width - rest) / 2.).max(0.);
        let fresh = self.jotted.is_some_and(|at: Instant| at.elapsed() < FRESH);
        let quiet = gpui::white().opacity(0.72 * ((amount - 0.4) / 0.6).max(0.));
        let panel = self.settings().panel.size().0;
        Some(
            div()
                .absolute()
                .top_0()
                .left(px(MARGIN.0 + (panel - outline.width) / 2.))
                .w(px(outline.width))
                .h(px(outline.height))
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .w(px(side))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.mascot.render_peek(amount)),
                )
                .when(fresh, |bar| {
                    bar.child(if real {
                        // 真刘海旁边只有三十来像素，放不下字，用一个勾。
                        div().w(px(side)).flex().justify_center().child(icon(
                            icons::CHECK,
                            14.,
                            quiet,
                        ))
                    } else {
                        div()
                            .pr(px(12.))
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(quiet)
                            .child(self.texts().jotted)
                    })
                }),
        )
    }
}
