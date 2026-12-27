//! XHot 的样子：火苗轮廓固定不变，眼睛可以在几种表情之间连续变形。
//!
//! 坐标沿用 `assets/brand/logo-small.svg`：左眼是个圆圈，右眼是一长一短两条横线，像一行笔记。
//! 界面里都画得很小，所以用笔画粗的这一版。每只眼睛由几条粗线组成；各表情里同一条线的点数相同，
//! 所以可以逐点混合。变形分成有限几档，每档的图只栅格化一次，不会越积越多。

use std::fmt::Write as _;

/// 火苗在原图里从多高到多高，以及左右的正中。
pub const TOP: f32 = 92.5;
pub const BOTTOM: f32 = 940.;
pub const MIDDLE: f32 = 512.;

/// 火苗图的边长、中心，内容离中心最远多少。留白的理由见 `xhot_ui::sprite`。
pub const BODY_SIDE: f32 = 1600.;
pub const BODY_CENTER: (f32, f32) = (512., 510.);
pub const BODY_RADIUS: f32 = 450.;
/// 轮廓与原 IP 完全一致，不能改；`tools/build_icons.py` 里有同一份。
pub const BODY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="1600" viewBox="-288 -290 1600 1600"><path d="M512 940C322 940 180 812 180 636 180 500 268 440 262 306 260 272 290 260 314 284 346 318 380 350 410 372 462 322 494 240 480 138 476 98 508 78 538 104 640 200 668 298 732 378 792 452 844 522 844 636 844 812 702 940 512 940Z"/></svg>"#;

pub const EYE_SIDE: f32 = 680.;
pub const EYE_RADIUS: f32 = 145.;

/// 变形分几档。最大的眼睛也只移动几个像素，再细看不出区别。
const STEPS: f32 = 16.;
/// 半条弧线分几段。
const SEGMENTS: usize = 12;

type Spot = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eye {
    /// 圆圈。
    Ring,
    /// 两条横线。
    Lines,
}

impl Eye {
    /// 眼睛中心在原图里的位置。
    pub fn center(self) -> Spot {
        match self {
            Eye::Ring => (366., 612.),
            Eye::Lines => (642., 612.),
        }
    }
}

/// 眼睛此刻的样子，全为 0 是睁着的。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    smile: u8,
    worry: u8,
    shut: u8,
}

impl Look {
    /// 各自从 0 到 1：笑、发愁、闭眼。
    pub fn new(smile: f32, worry: f32, shut: f32) -> Self {
        let step = |value: f32| (value.clamp(0., 1.) * STEPS).round() as u8;
        Self {
            smile: step(smile),
            worry: step(worry),
            shut: step(shut),
        }
    }

    /// 同名的图只画一次，所以名字里要有全部参数。
    pub fn name(self, eye: Eye) -> String {
        format!("xhot/{eye:?}-{}-{}-{}", self.smile, self.worry, self.shut)
    }

    pub fn svg(self, eye: Eye) -> String {
        let [smile, worry, shut] =
            [self.smile, self.worry, self.shut].map(|step| f32::from(step) / STEPS);
        // 从笑直接变成发愁时，两个加起来不超过 1。
        let total = (smile + worry).max(1.);
        let (smile, worry) = (smile / total, worry / total);
        let blend = |calm, happy, sad| calm * (1. - smile - worry) + happy * smile + sad * worry;

        let mut path = String::new();
        for line in lines(eye) {
            for (i, point) in line.into_iter().enumerate() {
                let calm = point.calm.0 + (point.shut - point.calm.0) * shut;
                let x = blend(calm, point.happy.0, point.sad.0);
                let y = blend(point.calm.1, point.happy.1, point.sad.1);
                let y = y + (12. - y) * 0.94 * shut;
                let command = if i == 0 { 'M' } else { 'L' };
                let _ = write!(path, "{command}{x:.1} {y:.1}");
            }
        }
        let width = blend(65., 68., 74.);
        let half = EYE_SIDE / 2.;
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{EYE_SIDE}" height="{EYE_SIDE}" viewBox="-{half} -{half} {EYE_SIDE} {EYE_SIDE}"><path d="{path}" fill="none" stroke="#000" stroke-width="{width:.1}" stroke-linecap="round" stroke-linejoin="round"/></svg>"##
        )
    }
}

/// 线上的一点，在三种表情里各在哪。
struct Morph {
    calm: Spot,
    happy: Spot,
    sad: Spot,
    /// 睁眼的样子闭上之后，横着在哪。
    shut: f32,
}

fn lines(eye: Eye) -> Vec<Vec<Morph>> {
    // `t` 是变成笑眼、愁眼之后落在那条线的几成处。
    let morph = |calm: Spot, t: f32| Morph {
        calm,
        shut: calm.0,
        happy: smile_at(t),
        sad: worry_at(eye, t),
    };
    let steps = |count: usize| (0..=count).map(move |i| i as f32 / count as f32);
    match eye {
        // 圆圈的上半圈和下半圈都压到同一条线上。
        Eye::Ring => {
            let ring = steps(SEGMENTS * 2).map(|t| {
                let (sin, cos) = (t * std::f32::consts::TAU).sin_cos();
                morph((-74. * cos, -74. * sin), 1. - (1. - 2. * t).abs())
            });
            vec![ring.collect()]
        }
        // 两条横线合成一条，闭眼时短的那条要变得一样长，不然边上有个台阶。
        Eye::Lines => [(172., -59.), (108., 60.)]
            .map(|(length, y)| {
                let line = steps(SEGMENTS).map(|t| Morph {
                    shut: -86. + 172. * t,
                    ..morph((-86. + length * t, y), t)
                });
                line.collect()
            })
            .into(),
    }
}

/// 向上拱的弧线。
fn smile_at(t: f32) -> Spot {
    let (a, b, c) = ((1. - t) * (1. - t), 2. * t * (1. - t), t * t);
    (72. * (c - a), 50. * (a + c) - 84. * b)
}

/// 里高外低的八字眼。
fn worry_at(eye: Eye, t: f32) -> Spot {
    let x = 136. * t - 68.;
    let inward = if eye == Eye::Ring { x } else { -x };
    (x, 6. - 0.62 * inward)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_looks() -> impl Iterator<Item = Look> {
        (0..=8).flat_map(|a| {
            (0..=8).flat_map(move |b| {
                (0..=2).map(move |c| Look::new(a as f32 / 8., b as f32 / 8., c as f32 / 2.))
            })
        })
    }

    #[test]
    fn eyes_never_leave_their_picture() {
        for look in all_looks() {
            for eye in [Eye::Ring, Eye::Lines] {
                let svg = look.svg(eye);
                let path = svg.split("d=\"").nth(1).unwrap().split('"').next().unwrap();
                for number in path.split(['M', 'L', ' ']).filter(|part| !part.is_empty()) {
                    let far = number.parse::<f32>().unwrap().abs() + 37.;
                    assert!(far <= EYE_RADIUS, "{look:?} {eye:?} 到了 {far}");
                }
            }
        }
    }

    /// 每个点的位置，按眼睛中心算。
    fn spots(look: Look, eye: Eye) -> Vec<(f32, f32)> {
        let svg = look.svg(eye);
        let path = svg.split("d=\"").nth(1).unwrap().split('"').next().unwrap();
        let spots = path.split(['M', 'L']).filter(|part| !part.is_empty());
        let spots = spots.map(|part| part.split_once(' ').unwrap());
        spots
            .map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap()))
            .collect()
    }

    #[test]
    fn calm_eyes_are_the_ones_in_the_logo() {
        let logo = include_str!("../../../assets/brand/logo-small.svg");
        assert!(logo.contains(r#"<circle cx="366" cy="612" r="74""#));
        assert!(logo.contains("M556 553H728M556 672H664"));
        let calm = Look::default();
        for (x, y) in spots(calm, Eye::Ring) {
            assert!((x.hypot(y) - 74.).abs() < 0.2, "{x} {y}");
        }
        let (cx, cy) = Eye::Lines.center();
        let lines = spots(calm, Eye::Lines);
        let ends = [0, SEGMENTS, SEGMENTS + 1, SEGMENTS * 2 + 1].map(|at| lines[at]);
        let ends = ends.map(|(x, y)| (x + cx, y + cy));
        assert_eq!(
            ends,
            [(556., 553.), (728., 553.), (556., 672.), (664., 672.)]
        );
    }

    #[test]
    fn closed_eyes_are_flat() {
        for eye in [Eye::Ring, Eye::Lines] {
            let spots = spots(Look::new(0., 0., 1.), eye);
            assert!(spots.iter().all(|(_, y)| (y - 12.).abs() < 6.), "{eye:?}");
        }
        let lines = spots(Look::new(0., 0., 1.), Eye::Lines);
        assert_eq!(lines[SEGMENTS].0, lines[SEGMENTS * 2 + 1].0, "两条要一样长");
    }

    #[test]
    fn worried_eyes_mirror_each_other() {
        for t in [0., 0.3, 1.] {
            let (left, right) = (worry_at(Eye::Ring, t), worry_at(Eye::Lines, 1. - t));
            assert!((left.0 + right.0).abs() < 1e-3 && (left.1 - right.1).abs() < 1e-3);
        }
        assert!(
            worry_at(Eye::Ring, 1.).1 < worry_at(Eye::Ring, 0.).1,
            "里面应该更高"
        );
    }

    #[test]
    fn different_looks_have_different_names() {
        let smile = Look::new(1., 0., 0.);
        assert_ne!(smile.name(Eye::Ring), smile.name(Eye::Lines));
        assert_ne!(smile.name(Eye::Ring), Look::default().name(Eye::Ring));
        // 差别小到看不出来的，共用同一张图。
        assert_eq!(Look::new(0.99, 0., 0.), smile);
    }
}
