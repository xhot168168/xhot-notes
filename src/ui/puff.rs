//! 存好之后，XHot 头顶冒出的「已保存」：从小到大弹出来，停一下，再原地淡出。
//! 隔几秒才冒一次，不然写写停停就一直在点头。

use std::time::Duration;

use gpui::{App, Context, div, prelude::*, px};

use super::shell::{Page, Shell};

/// 两次之间至少隔这么久，从上一次冒字开始算。
pub(super) const APART: Duration = Duration::from_millis(3500);
/// 放大用多久、停到什么时候、什么时候消失，秒。
const GROW: f32 = 0.34;
const HOLD: f32 = 0.95;
const LIFE: f32 = 1.35;
/// 从多小开始。
const FROM: f32 = 0.3;
/// 冒出来时淡入多久，秒。
const APPEAR: f32 = 0.1;
/// 停稳时的字号和行高。
const TEXT: f32 = 14.;
const LINE: f32 = 19.;
/// 底边离头顶多高，正好让开分隔线。
const ABOVE: f32 = 11.;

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

    /// 放大到几倍：先快后慢，稍微冲过头再落回 1。
    fn scale(&self) -> f32 {
        let left = 1. - (self.age / GROW).min(1.);
        let over = 1.9;
        let eased = 1. - (over + 1.) * left.powi(3) + over * left * left;
        FROM + (1. - FROM) * eased
    }

    /// 放大时马上看得清，停一会儿再淡出。
    fn opacity(&self) -> f32 {
        let fade = ((self.age - HOLD) / (LIFE - HOLD)).clamp(0., 1.);
        (self.age / APPEAR).min(1.) * (1. - fade * fade * (3. - 2. * fade))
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
    /// 平时在头顶放大。那里有暂存架或提示条时，改在底栏里、贴着它左边，不盖住别的字。
    pub(super) fn render_puff(&self, side: f32, _: &Context<Self>) -> Option<impl IntoElement> {
        let puff = self.puff.as_ref()?;
        let theme = &self.theme;
        let scale = puff.scale();
        let crowded = self.shelf.height() > 0. || self.toast.is_some();
        let word = div()
            .debug_selector(|| "puff".into())
            .flex_none()
            .px(px(4. * scale))
            .rounded(px(5. * scale))
            .bg(theme.background.opacity(0.85))
            .text_size(px(TEXT * scale))
            .line_height(px(LINE * scale))
            .whitespace_nowrap()
            .text_color(theme.text)
            .child(self.texts().saved);
        let place = div().absolute().w(px(80.)).flex().opacity(puff.opacity());
        Some(if crowded {
            place
                .right(px(side + 1.))
                .top_0()
                .h(px(side))
                .items_center()
                .justify_end()
                .child(word)
        } else {
            place
                .left(px(side / 2. - 40.))
                .bottom(px(side + ABOVE))
                .items_end()
                .justify_center()
                .child(word)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_with_a_little_bounce_then_fades_in_place() {
        let mut puff = Puff::default();
        assert!((puff.scale() - FROM).abs() < 1e-4 && puff.opacity() == 0.);
        let (mut biggest, mut frames, mut steps) = (0_f32, 0, Vec::new());
        while !puff.is_gone() {
            let before = puff.scale();
            puff.tick(1. / 120.);
            frames += 1;
            biggest = biggest.max(puff.scale());
            steps.push(puff.scale() - before);
            if (APPEAR..HOLD).contains(&puff.age) {
                assert_eq!(puff.opacity(), 1., "停住之前一直看得清");
            }
            if puff.age > GROW {
                assert!((puff.scale() - 1.).abs() < 1e-4, "淡出时大小不变");
            }
        }
        assert!(steps[0] > steps[15] * 3., "不是匀速");
        assert!((1.03..1.15).contains(&biggest), "{biggest}");
        assert!((160..=164).contains(&frames), "{frames}");
        assert_eq!(puff.opacity(), 0.);
    }
}
