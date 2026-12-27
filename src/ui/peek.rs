//! 收着的刘海里露出来的东西：XHot 探头，和刚收起时的「已记下」。
//! 右侧的笔记标题在 [`super::headline`]。
//!
//! 真刘海中间是一块黑的硬件，什么也显示不出来，只能画在比它宽出去的左右两截里。

use gpui::{div, prelude::*, px};

use super::mascot::PEEK_SIZE;
use super::shell::Shell;
use crate::notch::MARGIN;

/// 刘海比这还矮时是一条细边，放不下东西。
const LOW: f32 = 20.;
/// 两侧比悬停探头时再宽出这么多，字才完全显现。
const ROOM: f32 = 16.;

impl Shell {
    /// 刘海里现在看不看得见 XHot。
    pub(super) fn is_peeking(&self) -> bool {
        self.notch.side() > 0.5 && self.notch.outline().height >= LOW && self.peek_fade() > 0.
    }

    /// 展开成面板的途中宽度也在变，这时该让位给面板里的内容。
    pub(super) fn peek_fade(&self) -> f32 {
        (1. - self.notch.reveal() * 5.).max(0.)
    }

    pub(super) fn render_peek(&self) -> Option<impl IntoElement + use<>> {
        if !self.is_peeking() {
            return None;
        }
        let outline = self.notch.outline();
        let side = self.notch.side();
        let (width, height) = PEEK_SIZE;
        let amount = (side / width).min(1.);
        // 宽得多时往左挪到这一截的中间。
        let left = side - width - (side - width).max(0.) / 2. * amount;
        let panel = self.settings.panel.size().0;
        let word = self.announced.then(|| {
            let opacity = ((side - width) / ROOM).clamp(0., 1.) * 0.72;
            div()
                .absolute()
                .right(px(12.))
                .h_full()
                .flex()
                .items_center()
                .text_size(px(11.))
                .line_height(px(15.))
                .text_color(gpui::white().opacity(opacity))
                .child(self.texts().jotted)
        });
        Some(
            div()
                .absolute()
                .top_0()
                .left(px(MARGIN.0 + (panel - outline.width) / 2.))
                .w(px(outline.width))
                .h(px(outline.height))
                .overflow_hidden()
                .opacity(self.peek_fade())
                .child(
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px((outline.height - height) / 2.))
                        .child(self.mascot.render_peek(amount)),
                )
                .children(word),
        )
    }
}
