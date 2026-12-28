//! 刘海和面板的轮廓：顶边贴着屏幕，两侧用反向圆角接到边框上，底部两个圆角。
//! 展开和收起的途中是一个漏斗：上面是刘海那么宽的细颈，往下张开。

use gpui::{Path, PathBuilder, Pixels, Point, point, px};

use super::motion::{mix, smooth};

/// 漏斗两侧的曲线分成多少段来画。
const SEGMENTS: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    /// 底边的宽度，也是最宽的地方。
    pub width: f32,
    pub height: f32,
    /// 顶部两侧反向圆角的半径，画在形状之外。
    pub ear: f32,
    /// 底部圆角。
    pub corner: f32,
    /// 不在展开、收起的途中时没有。
    pub funnel: Option<Funnel>,
}

/// 面板被吸进刘海时两侧的样子。它不跟着底边动，面板是从里面滑过去的。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Funnel {
    /// 细颈的宽高。
    pub neck: (f32, f32),
    /// 完全张开时的宽高。
    pub mouth: (f32, f32),
    /// 收得多紧：0 时两侧是直的。
    pub pinch: f32,
}

impl Funnel {
    /// `y` 这一行有多宽。
    pub fn width(&self, y: f32) -> f32 {
        let (neck, mouth) = (self.neck, self.mouth);
        let along = (y - neck.1) / (mouth.1 - neck.1).max(1.);
        let curved = mix(neck.0, mouth.0, smooth(along));
        mix(mouth.0, curved, self.pinch)
    }
}

impl Outline {
    /// 不算底部圆角，`y` 这一行有多宽。
    pub fn body(&self, y: f32) -> f32 {
        self.funnel.map_or(self.width, |funnel| funnel.width(y))
    }

    fn corner(&self) -> f32 {
        let ear = self.ear.min(self.height / 2.);
        self.corner.min(self.width / 2.).min(self.height - ear)
    }

    /// `y` 这一行实际看得见多宽，算上底部圆角。
    pub fn visible(&self, y: f32) -> f32 {
        let corner = self.corner();
        // 和 `path` 里的二次曲线一致：离底边 `(1 - t)²` 处，往里缩 `t²`。
        let up = ((self.height - y) / corner.max(0.01)).clamp(0., 1.);
        self.body(y) - 2. * corner * (1. - up.sqrt()).powi(2)
    }

    /// `top` 是顶边中点。
    pub fn path(&self, top: Point<Pixels>) -> Option<Path> {
        let at = |x: f32, y: f32| top + point(px(x), px(y));
        let height = self.height;
        let ear = self.ear.min(height / 2.);
        let corner = self.corner();
        let half = |y: f32| self.body(y) / 2.;
        let (shoulder, foot) = (half(ear), half(height));
        let side = height - corner - ear;
        let steps = if self.funnel.is_some() { SEGMENTS } else { 0 };
        let row = |step: usize| ear + side * step as f32 / SEGMENTS as f32;
        let hip = half(height - corner);

        let mut path = PathBuilder::fill();
        path.move_to(at(-shoulder - ear, 0.));
        path.line_to(at(shoulder + ear, 0.));
        path.curve_to(at(shoulder, ear), at(shoulder, 0.));
        for y in (1..steps).map(row) {
            path.line_to(at(half(y), y));
        }
        path.line_to(at(hip, height - corner));
        path.curve_to(at(foot - corner, height), at(foot, height));
        path.line_to(at(corner - foot, height));
        path.curve_to(at(-hip, height - corner), at(-foot, height));
        for y in (1..steps).rev().map(row) {
            path.line_to(at(-half(y), y));
        }
        path.line_to(at(-shoulder, ear));
        path.curve_to(at(-shoulder - ear, 0.), at(-shoulder, 0.));
        path.close();
        path.build().ok()
    }

    /// 离顶边中点 `(x, y)` 的地方算不算在形状上，四周放宽 `slack`。
    pub fn contains(&self, (x, y): (f32, f32), slack: f32) -> bool {
        x.abs() <= self.width / 2. + slack && (-1. ..=self.height + slack).contains(&y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_on_the_way_can_be_drawn() {
        for step in 0..=20 {
            let t = step as f32 / 20.;
            for pinch in [None, Some(0.), Some(0.5), Some(1.)] {
                let height = 4. + 400. * t;
                let funnel = pinch.map(|pinch| Funnel {
                    neck: (170., 4.),
                    mouth: (480., 404.),
                    pinch,
                });
                let outline = Outline {
                    width: funnel.map_or(170. + 310. * t, |funnel| funnel.width(height)),
                    height,
                    ear: 6. + 6. * t,
                    corner: 10. + 14. * t,
                    funnel,
                };
                let path = outline.path(point(px(280.), px(0.)));
                assert!(path.is_some(), "{t} {pinch:?}");
            }
        }
    }

    #[test]
    fn a_funnel_is_as_narrow_as_the_notch_at_the_top_and_only_widens() {
        let funnel = Funnel {
            neck: (185., 32.),
            mouth: (480., 408.),
            pinch: 1.,
        };
        assert_eq!((funnel.width(0.), funnel.width(32.)), (185., 185.));
        assert_eq!(funnel.width(408.), 480.);
        for y in 0..408 {
            assert!(funnel.width(y as f32) <= funnel.width(y as f32 + 1.));
        }
        let straight = Funnel {
            pinch: 0.,
            ..funnel
        };
        assert_eq!(straight.width(0.), 480.);
    }

    #[test]
    fn hit_area_follows_the_shape() {
        let outline = Outline {
            width: 180.,
            height: 30.,
            ear: 6.,
            corner: 10.,
            funnel: None,
        };
        assert!(outline.contains((0., 0.), 0.) && outline.contains((90., 30.), 0.));
        assert!(!outline.contains((95., 10.), 0.) && outline.contains((95., 10.), 10.));
        assert!(!outline.contains((0., 41.), 10.));
        assert_eq!((outline.visible(10.), outline.visible(30.)), (180., 160.));
    }
}
