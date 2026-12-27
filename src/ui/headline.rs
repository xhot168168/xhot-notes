//! 刘海右侧的当前笔记标题。放不下就滚一遍，展开时落到标签栏里打开的那个标签上。
//!
//! 真刘海中间是硬件，标题只能放在它右边那一截；画的刘海整条都能用。

use gpui::{
    AnyElement, Bounds, Context, FontWeight, Hsla, SharedString, Window, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, size,
};
use xhot_ui::theme::blend;

use super::mascot::PEEK_SIZE;
use super::shell::{Page, Shell};
use super::tabs::{self, TitleSpot};
use crate::notch::MARGIN;

const TEXT: f32 = 12.;
const LINE: f32 = 16.;
/// 离刘海右边、离 XHot 或硬件多远。
const RIGHT: f32 = 12.;
const GAP: f32 = 6.;
/// 看清开头之后再滚，秒。
const WAIT: f32 = 0.7;
/// 每秒滚多远。
const SPEED: f32 = 45.;
/// 两端渐隐多宽。
const FADE: f32 = 16.;
const WHITE: f32 = 0.85;
/// 展开到这时标题已经到位，之后别的标签才浮现，不会叠在一起。
const ARRIVE: f32 = 0.8;

/// 探头时的标题。
#[derive(Debug)]
pub struct Headline {
    title: SharedString,
    /// 排出来多宽，量过才有。
    width: Option<f32>,
    /// 放不下的有多长。
    over: f32,
    age: f32,
}

impl Headline {
    fn new(title: String) -> Self {
        Self {
            title: title.into(),
            width: None,
            over: 0.,
            age: 0.,
        }
    }

    fn time(&self) -> f32 {
        self.over / SPEED + 0.4
    }

    /// 已经滚过去多远：从头到尾只滚一次，停在末尾。
    fn shift(&self) -> f32 {
        let t = ((self.age - WAIT) / self.time()).clamp(0., 1.);
        self.over * t * t * (3. - 2. * t)
    }

    fn is_moving(&self) -> bool {
        self.over > 0. && self.age < WAIT + self.time()
    }
}

/// 展开途中，从刘海飞向标签的标题。
#[derive(Debug)]
pub struct Flight {
    title: SharedString,
    from: TitleSpot,
    shift: f32,
    opacity: f32,
}

/// 面板展开到 `reveal` 时，标题飞了多少。
fn progress(reveal: f32) -> f32 {
    (reveal / ARRIVE).min(1.)
}

/// 飞到 `t` 时在哪。先往下再往左，绕开真刘海那块硬件。
fn on_the_way(from: TitleSpot, to: TitleSpot, t: f32) -> TitleSpot {
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    TitleSpot {
        left: mix(from.left, to.left, t * t),
        top: mix(from.top, to.top, 1. - (1. - t).powi(3)),
        room: mix(from.room, to.room, t),
    }
}

impl Shell {
    pub(super) fn start_headline(&mut self) {
        self.announced = false;
        self.headline = Some(Headline::new(self.title(self.library.active())));
    }

    /// 展开了：看得见的标题从现在的位置起飞。
    pub(super) fn launch_headline(&mut self, cx: &mut Context<Self>) {
        let Some(headline) = self.headline.take() else {
            return;
        };
        let opacity = self.headline_opacity();
        if opacity == 0. || self.page() != Page::Notes {
            return;
        }
        let from = self.headline_spot(&headline);
        self.flight = Some(Flight {
            shift: headline.shift(),
            title: headline.title,
            from,
            opacity,
        });
        self.lend_title(cx);
    }

    /// 标签栏先空出这个标题，别的标签等它到位再浮现。
    fn lend_title(&self, cx: &mut Context<Self>) {
        let others = ((self.notch.reveal() - ARRIVE) / (1. - ARRIVE)).clamp(0., 1.);
        self.tabs
            .update(cx, |tabs, cx| tabs.lend_title(Some(others), cx));
    }

    pub(super) fn land_headline(&mut self, cx: &mut Context<Self>) {
        if self.flight.take().is_some() {
            self.tabs.update(cx, |tabs, cx| tabs.lend_title(None, cx));
        }
    }

    /// 走一步。返回还在不在动，刘海自己的动画不算。
    pub(super) fn tick_headline(
        &mut self,
        elapsed: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.flight.is_some() && (!self.notch.is_moving() || !self.is_open()) {
            self.land_headline(cx);
        } else if self.flight.is_some() {
            self.lend_title(cx);
        }
        if !self.notch.is_peeking() && self.notch.side() == 0. {
            self.headline = None;
        }
        let room = self.headline_room();
        let Some(headline) = &mut self.headline else {
            return false;
        };
        let title = &headline.title;
        let width = *headline
            .width
            .get_or_insert_with(|| tabs::text_width(title.clone(), TEXT, window));
        headline.over = (width - room).max(0.);
        headline.age += elapsed;
        headline.is_moving()
    }

    /// 探头停稳时标题有多宽的地方。
    fn headline_room(&self) -> f32 {
        let side = self.notch.peek_side();
        if self.notch.is_real() {
            side - GAP - RIGHT
        } else {
            self.notch.resting_width() + side * 2. - PEEK_SIZE.0 - GAP - RIGHT
        }
    }

    fn headline_opacity(&self) -> f32 {
        if !self.is_peeking() {
            return 0.;
        }
        (self.notch.side() / self.notch.peek_side()).min(1.) * self.peek_fade()
    }

    /// 标题在窗口里的位置。跟着刘海的右边走；放得下时，真刘海那一截里居中，画的刘海里靠右。
    fn headline_spot(&self, headline: &Headline) -> TitleSpot {
        let outline = self.notch.outline();
        let room = self.headline_room();
        let width = headline.width.unwrap_or(room).min(room);
        let spare = room - width;
        let spare = if self.notch.is_real() { spare / 2. } else { 0. };
        let right = MARGIN.0 + (self.settings.panel.size().0 + outline.width) / 2.;
        TitleSpot {
            left: right - RIGHT - spare - width,
            top: (outline.height - LINE) / 2.,
            room: width,
        }
    }

    /// `fill` 是刘海现在的底色，`band` 是标签栏那一条的。标题两端朝经过的颜色渐隐。
    pub(super) fn render_headline(
        &self,
        fill: Hsla,
        band: Hsla,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let white = gpui::white().opacity(WHITE);
        if let Some(flight) = &self.flight {
            let t = progress(self.notch.reveal());
            let bar = Bounds::new(
                point(px(MARGIN.0), px(self.notch.top_inset())),
                size(px(self.settings.panel.size().0), px(tabs::HEIGHT)),
            );
            let to = self
                .tabs
                .update(cx, |tabs, _| tabs.title_spot(bar, window))?;
            let line = Line {
                spot: on_the_way(flight.from, to, t),
                text: TEXT + (tabs::TEXT - TEXT) * t,
                height: LINE + (tabs::LINE - LINE) * t,
                shift: flight.shift * (1. - t),
                over: f32::INFINITY,
                color: blend(white, self.theme.accent, t),
                opacity: flight.opacity + (1. - flight.opacity) * (t * 4.).min(1.),
            };
            // 标签里放得下的标题，到了那里右端不该还是淡的。
            let width = tabs::text_width(flight.title.clone(), line.text, window);
            let over = (width - line.spot.room).max(0.);
            let line = Line { over, ..line };
            // 越靠近标签，底下越是标签自己的颜色。
            let backdrop = blend(band, fill, t * t);
            return Some(line.render(flight.title.clone(), backdrop));
        }
        let headline = self.headline.as_ref()?;
        let opacity = self.headline_opacity();
        (opacity > 0.).then(|| {
            Line {
                spot: self.headline_spot(headline),
                text: TEXT,
                height: LINE,
                shift: headline.shift(),
                over: headline.over,
                color: white,
                opacity,
            }
            .render(headline.title.clone(), fill)
        })
    }
}

/// 一行裁在框里的字，被裁掉的那一端渐隐。
struct Line {
    spot: TitleSpot,
    text: f32,
    height: f32,
    shift: f32,
    over: f32,
    color: Hsla,
    opacity: f32,
}

impl Line {
    fn render(self, title: SharedString, backdrop: Hsla) -> AnyElement {
        let edge = |angle: f32, hidden: f32| {
            let alpha = (hidden / FADE).clamp(0., 1.);
            (alpha > 0.).then(|| {
                div()
                    .absolute()
                    .top_0()
                    .w(px(FADE.min(self.spot.room * 0.45)))
                    .h_full()
                    .bg(linear_gradient(
                        angle,
                        linear_color_stop(backdrop.opacity(0.), 0.),
                        linear_color_stop(backdrop.opacity(alpha), 1.),
                    ))
            })
        };
        div()
            .debug_selector(|| "headline".into())
            .absolute()
            .left(px(self.spot.left))
            .top(px(self.spot.top))
            .w(px(self.spot.room))
            .h(px(self.height))
            .overflow_hidden()
            .whitespace_nowrap()
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(self.text))
            .line_height(px(self.height))
            .text_color(self.color)
            .opacity(self.opacity)
            .child(div().absolute().left(px(-self.shift)).child(title))
            .children(edge(270., self.shift).map(|it| it.left_0()))
            .children(edge(90., self.over - self.shift).map(|it| it.right_0()))
            .into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_title_rolls_once_and_stays_at_the_end() {
        let mut headline = Headline::new("很长的标题".into());
        assert!(!headline.is_moving(), "放得下就不动");
        headline.over = 90.;
        let mut last = 0.;
        let mut time = 0.;
        while headline.is_moving() {
            headline.age += 0.01;
            time += 0.01;
            assert!(headline.shift() >= last, "只往前滚");
            last = headline.shift();
            assert!(time > WAIT || last == 0., "先让人看清开头");
        }
        assert_eq!(headline.shift(), 90.);
        assert!((3. ..3.3).contains(&time), "{time}");
        headline.age += 10.;
        assert_eq!(headline.shift(), 90.);
        assert!(!headline.is_moving());
    }

    #[test]
    fn flies_below_the_real_notch_before_going_left() {
        let spot = |left, top, room| TitleSpot { left, top, room };
        // 中号面板、185 × 32 的真刘海：标题从右边那截飞到第一个标签。
        let (from, to) = (spot(370., 9., 66.), spot(62., 44., 90.));
        assert_eq!(on_the_way(from, to, 0.), from);
        assert_eq!(on_the_way(from, to, 1.), to);
        let half = on_the_way(from, to, 0.5);
        assert!(half.top > 32. && half.left > 276., "{half:?}");
    }
}
