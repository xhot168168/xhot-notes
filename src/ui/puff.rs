//! 存好之后，XHot 头顶冒出的「已保存」：边上升边变淡，走完就没了。
//! 隔几秒才冒一次，不然写写停停就一直在点头。

use std::time::Duration;

use gpui::{App, Context, div, prelude::*, px};

use super::shell::{Page, Shell};

/// 两次之间至少隔这么久，从上一次冒字开始算。
pub(super) const APART: Duration = Duration::from_millis(3500);
/// 从冒出到消失，秒。
const LIFE: f32 = 1.4;
/// 上升多高。
const RISE: f32 = 18.;
/// 冒出来时淡入多久，秒。
const APPEAR: f32 = 0.12;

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

    /// 已经升了多高：先快后慢。
    fn height(&self) -> f32 {
        let left = 1. - (self.age / LIFE).min(1.);
        RISE * (1. - left * left)
    }

    /// 前半段看得清，后半段变淡。
    fn opacity(&self) -> f32 {
        let fade = ((self.age / LIFE - 0.5) * 2.).clamp(0., 1.);
        (self.age / APPEAR).min(1.) * (1. - fade * fade)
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
    /// 平时从头顶升到正文上。那里有暂存架或提示条时，改在底栏里、从它左边升起，不盖住别的字。
    pub(super) fn render_puff(&self, side: f32, _: &Context<Self>) -> Option<impl IntoElement> {
        let puff = self.puff.as_ref()?;
        let theme = &self.theme;
        let crowded = self.shelf.height() > 0. || self.toast.is_some();
        let word = div()
            .debug_selector(|| "puff".into())
            .flex_none()
            .px(px(4.))
            .rounded(px(5.))
            .bg(theme.background.opacity(0.85))
            .text_size(px(11.))
            .line_height(px(15.))
            .whitespace_nowrap()
            .text_color(theme.text)
            .child(self.texts().saved);
        let place = div().absolute().w(px(80.)).flex().opacity(puff.opacity());
        Some(if crowded {
            place
                .right(px(side + 1.))
                .bottom(px(puff.height() - 7.))
                .justify_end()
                .child(word)
        } else {
            place
                .left(px(side / 2. - 40.))
                .bottom(px(side + puff.height() - 1.))
                .justify_center()
                .child(word)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rises_then_fades_and_goes_away() {
        let mut puff = Puff::default();
        let (mut height, mut frames) = (0., 0);
        while !puff.is_gone() {
            puff.tick(1. / 120.);
            assert!(puff.height() >= height, "只升不降");
            height = puff.height();
            frames += 1;
            if (0.15..0.65).contains(&puff.age) {
                assert_eq!(puff.opacity(), 1., "前半段看得清");
            }
        }
        assert!((165..=170).contains(&frames), "{frames}");
        assert_eq!((puff.height(), puff.opacity()), (RISE, 0.));
    }
}
