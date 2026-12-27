//! XHot：悬停时在刘海左侧探头，存好后点一下头，收起时眯眼笑一下，存不上时发愁。
//!
//! 静止时不需要重画。外面每次画之前调 [`Mascot::tick`]，之后若 [`Mascot::is_moving`]
//! 就接着画下一帧，否则等 [`Mascot::next_wake`] 那么久再画；看不见时不用等。

mod face;

use std::time::Duration;

use gpui::{
    App, Hsla, Pixels, Point, TransformationMatrix, Window, black, canvas, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, radians, size, white,
};
use xhot_ui::sprite::{Sprite, offset};

use self::face::{Eye, Look};

/// [`Mascot::render_peek`] 有多宽、多高。右边要贴着没变宽时的刘海左边，上下居中。
pub const PEEK_SIZE: (f32, f32) = (32., 28.);
/// 刘海里的火苗多高。
const PEEK_FLAME: f32 = 18.;
/// 刚探头时歪多少，弧度。
const PEEK_TILT: f32 = 0.45;
/// 右边缘的暗影多宽。画的刘海中间没有实物可挡，直接切断会像缺了一块。
const PEEK_SHADE: f32 = 8.;

/// 笑多久，秒。
const SMILE: f32 = 1.4;
/// 探头后往下看多久，秒。
const GLANCE: f32 = 0.45;
const BLINK: f32 = 0.24;
/// 点一下头多久，秒。
const NOD: f32 = 0.42;
/// 点头时身子压低多少，单位是身高；眼睛往下移多少，相当于往下看的几成。
const NOD_DIP: f32 = 0.1;
const NOD_GAZE: f32 = 0.9;
/// 隔多久眨一次眼，长短不一才不像机器。
const BLINK_GAPS: [f32; 4] = [10., 8.5, 12., 9.5];
/// 笑的时候往上弹的初速度，每秒几个身高。
const HOP: f32 = 4.;
/// 往下看时眼睛移多远，原图里的单位。
const GAZE: f32 = 70.;
const STEP: f32 = 1. / 240.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Calm,
    /// 刚存好，笑一下就恢复 [`Mood::Calm`]。
    Happy,
    /// 没存上，一直保持到存上为止。
    Worried,
}

/// 追着目标走的数，中途换目标时从当前位置和速度接着走。
#[derive(Clone, Copy, Debug, Default)]
struct Joint {
    value: f32,
    speed: f32,
}

impl Joint {
    /// `pace` 越大越快；`damping` 小于 1 会来回弹几下。
    fn follow(&mut self, goal: f32, pace: f32, damping: f32, dt: f32) {
        let pull = pace * pace;
        self.speed += ((goal - self.value) * pull - 2. * damping * pace * self.speed) * dt;
        self.value += self.speed * dt;
        // 足够近就停在目标上，好让画面停止重画。
        if (goal - self.value).abs() < 2e-3 && self.speed.abs() < 0.06 {
            *self = Self {
                value: goal,
                speed: 0.,
            };
        }
    }

    fn is_still(self, goal: f32) -> bool {
        self.value == goal && self.speed == 0.
    }
}

#[derive(Debug)]
pub struct Mascot {
    mood: Mood,
    smile: Joint,
    worry: Joint,
    /// 往下看的程度。
    gaze: Joint,
    /// 离地多高，单位是身高；负数是压扁。
    hop: Joint,
    /// 还要笑多久、往下看多久、点多久头、眨多久，秒。
    smile_left: f32,
    nod_left: f32,
    glance_left: f32,
    blink_left: f32,
    /// 多久后眨眼。
    blink_in: f32,
    gap: usize,
    /// 刚有变化，还没走过一帧。
    fresh: bool,
}

impl Default for Mascot {
    fn default() -> Self {
        Self {
            mood: Mood::default(),
            smile: Joint::default(),
            worry: Joint::default(),
            gaze: Joint::default(),
            hop: Joint::default(),
            smile_left: 0.,
            nod_left: 0.,
            glance_left: 0.,
            blink_left: 0.,
            blink_in: BLINK_GAPS[0],
            gap: 0,
            fresh: false,
        }
    }
}

impl Mascot {
    pub fn set_mood(&mut self, mood: Mood) {
        if mood == Mood::Happy {
            self.smile_left = SMILE;
            self.fresh = true;
        }
        if mood == self.mood {
            return;
        }
        self.mood = mood;
        self.fresh = true;
        self.blink_in = BLINK_GAPS[self.gap];
        if mood == Mood::Happy {
            self.hop.speed = HOP;
        }
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// 往下看一眼。刘海开始探头时叫一次，眼睛一露出来就望着鼠标。
    pub fn glance(&mut self) {
        self.glance_left = GLANCE;
        self.fresh = true;
    }

    /// 点一下头，顺带眨一下眼。
    pub fn nod(&mut self) {
        self.nod_left = NOD;
        self.blink_left = BLINK;
        self.fresh = true;
    }

    /// 过了 `elapsed` 秒。
    pub fn tick(&mut self, elapsed: f32) {
        // 变化之前可能已经睡了很久，那段时间不能算进新的动作里。
        if std::mem::take(&mut self.fresh) {
            return;
        }
        let mut left = elapsed;
        while left > 0. {
            // 静止的那一段一步跨过去。
            let step = left.min(if self.is_moving() {
                STEP
            } else {
                self.rest_left()
            });
            self.advance(step);
            left -= step;
        }
    }

    fn advance(&mut self, dt: f32) {
        if self.mood == Mood::Happy {
            self.smile_left -= dt;
            if self.smile_left <= 0. {
                self.mood = Mood::Calm;
            }
        } else if self.blink_left <= 0. {
            self.blink_in -= dt;
            if self.blink_in <= 0. {
                self.blink_left = BLINK;
                self.gap = (self.gap + 1) % BLINK_GAPS.len();
                self.blink_in = BLINK_GAPS[self.gap];
                return;
            }
        }
        self.blink_left = (self.blink_left - dt).max(0.);
        self.glance_left = (self.glance_left - dt).max(0.);
        self.nod_left = (self.nod_left - dt).max(0.);

        let [smile, worry, gaze] = self.goals();
        self.smile.follow(smile, 24., 1., dt);
        self.worry.follow(worry, 20., 1., dt);
        self.gaze.follow(gaze, 26., 1., dt);
        self.hop.follow(0., 21., 0.32, dt);
    }

    /// 笑、发愁、往下看，各自该到什么程度。
    fn goals(&self) -> [f32; 3] {
        [
            self.mood == Mood::Happy,
            self.mood == Mood::Worried,
            self.glance_left > 0.,
        ]
        .map(|yes| if yes { 1. } else { 0. })
    }

    /// 还要不要继续重画。静止时必须是假，不能一直占着 CPU。
    pub fn is_moving(&self) -> bool {
        let [smile, worry, gaze] = self.goals();
        self.fresh
            || self.blink_left > 0.
            || self.glance_left > 0.
            || self.nod_left > 0.
            || !self.smile.is_still(smile)
            || !self.worry.is_still(worry)
            || !self.gaze.is_still(gaze)
            || !self.hop.is_still(0.)
    }

    /// 静止之后，多久又该动：笑完要恢复，闲着要眨眼。
    pub fn next_wake(&self) -> Duration {
        // 多等一点点，醒来时一定已经到点。
        Duration::from_secs_f32(self.rest_left()) + Duration::from_millis(1)
    }

    fn rest_left(&self) -> f32 {
        if self.mood == Mood::Happy {
            self.smile_left
        } else {
            self.blink_in
        }
    }

    fn pose(&self) -> Pose {
        // 先合上再睁开。
        let shut = if self.blink_left > 0. {
            1. - (self.blink_left / BLINK * 2. - 1.).powi(2)
        } else {
            0.
        };
        // 低头快、抬头慢，两头都是缓着来的。
        let through = 1. - self.nod_left / NOD;
        let dip = (std::f32::consts::PI * through.powf(0.8)).sin().powi(2);
        Pose {
            look: Look::new(self.smile.value, self.worry.value, shut),
            gaze: self.gaze.value + NOD_GAZE * dip,
            hop: self.hop.value - NOD_DIP * dip,
        }
    }

    /// 高 `side` 像素的 XHot。`color` 是火苗的颜色，`face` 是眼睛的颜色。
    /// 刘海和底栏各画一个，表情相同。弹起时会略微超出自己的方框。
    pub fn render(&self, side: f32, color: Hsla, face: Hsla) -> impl IntoElement + use<> {
        let pose = self.pose();
        canvas(
            |_, _, _| {},
            move |area, (), window, cx| {
                let foot = snap(point(area.center().x, area.bottom()), window);
                pose.paint(foot, side, 0., [color, face], window, cx);
            },
        )
        .flex_none()
        .size(px(side))
    }

    /// 刘海里的探头，大小是 [`PEEK_SIZE`]。`amount` 从 0 到 1 是探出多少，由刘海变宽的程度决定。
    /// 从右边缘后面歪着头出来，到左侧正中站直。
    pub fn render_peek(&self, amount: f32) -> impl IntoElement + use<> {
        let pose = self.pose();
        let amount = amount.clamp(0., 1.);
        let (width, height) = PEEK_SIZE;
        div()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .relative()
            .overflow_hidden()
            .child(
                canvas(
                    |_, _, _| {},
                    move |area, (), window, cx| {
                        let bottom = area.top() + px((height + PEEK_FLAME) / 2.);
                        let foot = snap(point(area.center().x, bottom), window);
                        let hidden = px((width / 2. + PEEK_FLAME) * (1. - amount));
                        let tilt = -PEEK_TILT * (1. - amount);
                        let foot = foot + point(hidden, px(0.));
                        pose.paint(foot, PEEK_FLAME, tilt, [white(), black()], window, cx);
                    },
                )
                .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(px(PEEK_SHADE))
                    .h_full()
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(black().opacity(0.), 0.),
                        linear_color_stop(black(), 1.),
                    )),
            )
    }
}

/// 对齐到整像素，静止时边缘才清楚。
fn snap(at: Point<Pixels>, window: &Window) -> Point<Pixels> {
    let dpr = window.scale_factor();
    at.map(|value| px((f32::from(value) * dpr).round() / dpr))
}

/// 画一帧需要的全部信息。
#[derive(Clone, Copy)]
struct Pose {
    look: Look,
    gaze: f32,
    hop: f32,
}

impl Pose {
    /// `foot` 是火苗底部正中，歪头和压扁都以它为轴。
    fn paint(
        self,
        foot: Point<Pixels>,
        side: f32,
        tilt: f32,
        [color, face]: [Hsla; 2],
        window: &mut Window,
        cx: &App,
    ) {
        let unit = side / (face::BOTTOM - face::TOP);
        let squash = self.hop.min(0.);
        let whole = TransformationMatrix::unit()
            .translate(offset(
                f32::from(foot.x),
                f32::from(foot.y) - self.hop.max(0.) * side,
            ))
            .rotate(radians(tilt))
            .scale(size(1. - squash * 0.6, 1. + squash));
        // 原图里的点相对脚底在哪。
        let at = |(x, y): (f32, f32)| {
            whole.translate(offset((x - face::MIDDLE) * unit, (y - face::BOTTOM) * unit))
        };
        let body = Sprite {
            name: "xhot/body".into(),
            svg: face::BODY,
            side: face::BODY_SIDE * unit,
            radius: face::BODY_RADIUS * unit,
        };
        body.paint(at(face::BODY_CENTER), color, window, cx);
        for eye in [Eye::Ring, Eye::Lines] {
            let (x, y) = eye.center();
            let svg = self.look.svg(eye);
            let sprite = Sprite {
                name: self.look.name(eye).into(),
                svg: &svg,
                side: face::EYE_SIDE * unit,
                radius: face::EYE_RADIUS * unit,
            };
            sprite.paint(at((x, y + GAZE * self.gaze)), face, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1. / 120.;

    /// 像真的界面那样逐帧走，返回眼睛和身体一帧里最多变了多少。
    fn play(mascot: &mut Mascot, seconds: f32) -> (f32, f32) {
        let (mut eyes, mut body) = (0f32, 0f32);
        for _ in 0..(seconds / FRAME).round() as usize {
            let before = (mascot.smile.value, mascot.worry.value, mascot.hop.value);
            mascot.tick(FRAME);
            eyes = eyes
                .max((mascot.smile.value - before.0).abs())
                .max((mascot.worry.value - before.1).abs());
            body = body.max((mascot.hop.value - before.2).abs());
        }
        (eyes, body)
    }

    #[test]
    fn rests_until_the_next_blink() {
        let mut mascot = Mascot::default();
        let mut gaps = vec![];
        for _ in 0..8 {
            assert!(!mascot.is_moving());
            let rest = mascot.next_wake().as_secs_f32();
            gaps.push(rest);
            // 提前醒来不会眨，到点才眨。
            mascot.tick(rest - 0.5);
            assert!(!mascot.is_moving());
            mascot.tick(mascot.next_wake().as_secs_f32());
            assert!(mascot.is_moving(), "到点该眨眼");
            play(&mut mascot, BLINK / 2.);
            assert_eq!(mascot.pose().look, Look::new(0., 0., 1.));
            play(&mut mascot, BLINK);
            assert_eq!(mascot.pose().look, Look::default());
        }
        let average = gaps.iter().sum::<f32>() / gaps.len() as f32;
        assert!((9. ..11.).contains(&average), "{average}");
    }

    /// 按外面该有的用法跑一分钟，只在动的时候画。
    #[test]
    fn idling_costs_almost_no_frames() {
        let mut mascot = Mascot::default();
        let (mut time, mut frames) = (0., 0);
        while time < 60. {
            let wait = if mascot.is_moving() {
                FRAME
            } else {
                mascot.next_wake().as_secs_f32()
            };
            mascot.tick(wait);
            time += wait;
            frames += 1;
        }
        // 五六次眨眼，每次约 30 帧。
        assert!((100..220).contains(&frames), "{frames}");
    }

    #[test]
    fn smiles_for_a_moment_then_calms_down() {
        let mut mascot = Mascot::default();
        mascot.set_mood(Mood::Happy);
        let (eyes, _) = play(&mut mascot, 0.4);
        assert!(eyes < 0.15, "眼睛跳了 {eyes}");
        assert_eq!(mascot.smile.value, 1.);
        play(&mut mascot, 0.9);
        assert_eq!(mascot.mood(), Mood::Happy);
        assert!(!mascot.is_moving(), "笑着不动时不用重画");
        assert!(mascot.next_wake() < Duration::from_millis(200));
        play(&mut mascot, 0.2);
        assert_eq!(mascot.mood(), Mood::Calm);
        play(&mut mascot, 0.5);
        assert!(!mascot.is_moving());
        assert_eq!(mascot.pose().look, Look::default());
    }

    #[test]
    fn nods_once_with_a_blink_and_stops() {
        let mut mascot = Mascot::default();
        let rest = mascot.pose();
        mascot.nod();
        let (mut lowest, mut shut, mut frames, mut turns) = (0f32, false, 0, 0);
        let (mut before, mut falling) = (0., true);
        while mascot.is_moving() {
            mascot.tick(FRAME);
            let pose = mascot.pose();
            assert!(
                (pose.hop - before).abs() < 0.02,
                "一帧里跳了 {}",
                pose.hop - before
            );
            if falling != (pose.hop < before) && pose.hop != before {
                falling = !falling;
                turns += 1;
            }
            before = pose.hop;
            lowest = lowest.min(pose.hop);
            shut |= pose.look == Look::new(0., 0., 1.);
            frames += 1;
            assert!(frames < 100, "停不下来");
        }
        assert!((-0.11..-0.09).contains(&lowest), "{lowest}");
        assert!(shut, "要眨一下眼");
        assert_eq!(turns, 1, "只低一次头");
        assert!((45..60).contains(&frames), "约 0.4 秒：{frames} 帧");
        let end = mascot.pose();
        assert_eq!(end.look, rest.look);
        assert!((end.hop - rest.hop).abs() < 1e-6 && (end.gaze - rest.gaze).abs() < 1e-6);
    }

    #[test]
    fn happy_again_only_lasts_longer() {
        let mut mascot = Mascot::default();
        mascot.set_mood(Mood::Happy);
        play(&mut mascot, 1.2);
        mascot.set_mood(Mood::Happy);
        let (eyes, body) = play(&mut mascot, 1.2);
        assert_eq!((eyes, body), (0., 0.), "不该重新抖一次");
        assert_eq!(mascot.mood(), Mood::Happy);
        play(&mut mascot, 0.3);
        assert_eq!(mascot.mood(), Mood::Calm);
    }

    #[test]
    fn changing_midway_continues_from_the_current_look() {
        let mut mascot = Mascot::default();
        for mood in [Mood::Happy, Mood::Worried, Mood::Happy, Mood::Calm] {
            mascot.set_mood(mood);
            let (eyes, body) = play(&mut mascot, 0.07);
            assert!(mascot.is_moving());
            assert!(eyes < 0.15 && body < 0.05, "{mood:?} 跳了 {eyes} {body}");
        }
    }

    #[test]
    fn worry_stays_until_the_mood_changes() {
        let mut mascot = Mascot::default();
        mascot.set_mood(Mood::Worried);
        play(&mut mascot, 5.);
        mascot.set_mood(Mood::Worried);
        assert!(!mascot.is_moving(), "重复发愁不用重画");
        assert_eq!(mascot.pose().look, Look::new(0., 1., 0.));
        mascot.set_mood(Mood::Happy);
        play(&mut mascot, 1.);
        assert_eq!(mascot.pose().look, Look::new(1., 0., 0.));
    }

    #[test]
    fn time_asleep_does_not_eat_the_next_smile() {
        let mut mascot = Mascot::default();
        mascot.tick(3.);
        mascot.set_mood(Mood::Happy);
        assert!(mascot.is_moving());
        // 静止了很久之后的第一帧，带来的是睡着的那段时间。
        mascot.tick(5.);
        assert_eq!(mascot.mood(), Mood::Happy);
        assert!(play(&mut mascot, 0.2).0 > 0.);
    }

    #[test]
    fn long_absence_ends_up_calm() {
        let mut mascot = Mascot::default();
        mascot.set_mood(Mood::Happy);
        play(&mut mascot, 0.1);
        mascot.tick(5.);
        assert_eq!(mascot.mood(), Mood::Calm);
        assert!(!mascot.is_moving());
    }

    #[test]
    fn glances_down_then_looks_ahead() {
        let mut mascot = Mascot::default();
        mascot.glance();
        play(&mut mascot, 0.3);
        assert!(mascot.gaze.value > 0.95);
        play(&mut mascot, 0.8);
        assert_eq!(mascot.gaze.value, 0.);
        assert!(!mascot.is_moving());
    }

    #[test]
    fn hops_a_little_and_lands() {
        let mut mascot = Mascot::default();
        mascot.set_mood(Mood::Happy);
        let (mut highest, mut lowest) = (0f32, 0f32);
        for _ in 0..120 {
            mascot.tick(FRAME);
            highest = highest.max(mascot.hop.value);
            lowest = lowest.min(mascot.hop.value);
        }
        assert!((0.08..0.16).contains(&highest), "{highest}");
        assert!((-0.08..-0.02).contains(&lowest), "{lowest}");
        assert!(mascot.hop.is_still(0.), "1 秒内要落定");
    }
}
