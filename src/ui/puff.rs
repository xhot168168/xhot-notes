//! 存好之后，XHot 头顶冒出的「已保存」：直接出现，边往上移边淡出，和 animate.css 的 fadeOutUp 一样。
//! 隔几秒才冒一次，不然写写停停就一直在点头。

use std::time::Duration;

use gpui::{App, Context, div, prelude::*, px};

use super::shell::{Page, Shell};

/// 两次之间至少隔这么久，从上一次冒字开始算。
pub(super) const APART: Duration = Duration::from_millis(3500);
/// 从出现到消失，秒。
const LIFE: f32 = 1.;
const TEXT: f32 = 12.;
/// 行高，也是往上移多高：正好一个自己的高度。
const LINE: f32 = 16.;
/// 出现时离头顶多高，正好让开分隔线。
const ABOVE: f32 = 9.;

#[derive(Debug, Default)]
pub struct Puff {
    age: f32,
}

impl Puff {
    pub fn tick(&mut self, elapsed: f32) {
        self.age += elapsed;
    }

    pub fn is_gone(&self) -> bool {
        self.age >= LIFE
    }

    /// 走了多少，从 0 到 1。起步快、收尾慢，就是 CSS 的 `ease`。
    fn progress(&self) -> f32 {
        let curve = |a: f32, b: f32, t: f32| {
            let left = 1. - t;
            3. * left * left * t * a + 3. * left * t * t * b + t * t * t
        };
        let time = (self.age / LIFE).min(1.);
        let (mut low, mut high) = (0., 1.);
        for _ in 0..16 {
            let middle = (low + high) / 2.;
            if curve(0.25, 0.25, middle) < time {
                low = middle;
            } else {
                high = middle;
            }
        }
        curve(0.1, 1., high)
    }

    fn height(&self) -> f32 {
        LINE * self.progress()
    }

    fn opacity(&self) -> f32 {
        1. - self.progress()
    }
}

impl Shell {
    /// 刚写下了新内容：点头、眨眼、冒字。看不见的时候不做，也不占用间隔。
    pub(super) fn show_saved(&mut self, cx: &App) {
        if !self.is_open() || self.page() != Page::Notes {
            return;
        }
        let now = cx.background_executor().now();
        if self.puffed.is_some_and(|last| now - last < APART) {
            return;
        }
        self.puffed = Some(now);
        self.puff = Some(Puff::default());
        self.nod();
    }

    /// 放在底栏 XHot 的方框里，自己不占地方，也不接鼠标。`side` 是 XHot 多高。
    ///
    /// 平时在头顶，有暂存架时也是。头顶是提示条时，改在底栏里、从它左边升起，不盖住「撤销」。
    /// 有暂存架时提示条在架子上面，碰不到。
    pub(super) fn render_puff(&self, side: f32, _: &Context<Self>) -> Option<impl IntoElement> {
        let puff = self.puff.as_ref()?;
        let theme = &self.theme;
        let crowded = self.toast.is_some() && self.shelf.height() <= 0.;
        let word = div()
            .debug_selector(|| "puff".into())
            .flex_none()
            .px(px(4.))
            .rounded(px(5.))
            .bg(theme.background.opacity(0.85))
            .text_size(px(TEXT))
            .line_height(px(LINE))
            .whitespace_nowrap()
            .text_color(theme.text)
            .child(self.texts().saved);
        let place = div().absolute().w(px(80.)).flex().opacity(puff.opacity());
        Some(if crowded {
            place
                .right(px(side + 1.))
                .bottom(px(puff.height() - 3.))
                .justify_end()
                .child(word)
        } else {
            place
                .left(px(side / 2. - 40.))
                .bottom(px(side + ABOVE + puff.height()))
                .justify_center()
                .child(word)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_upwards_while_fading_fast_then_slow() {
        let mut puff = Puff::default();
        assert!(puff.opacity() > 0.999, "一出现就看得清");
        let mut heights = vec![puff.height()];
        while !puff.is_gone() {
            puff.tick(1. / 120.);
            heights.push(puff.height());
        }
        assert!(heights.is_sorted(), "只升不降");
        assert!((120..=122).contains(&heights.len()), "{}", heights.len());
        // CSS `ease` 走到一半时间时是 0.802。
        assert!((heights[60] / LINE - 0.802).abs() < 0.01, "{}", heights[60]);
        assert!(puff.opacity() < 0.001 && (puff.height() - LINE).abs() < 0.01);
    }
}
