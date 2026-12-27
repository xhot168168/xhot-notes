//! 刘海和面板的轮廓：顶边贴着屏幕，两侧用反向圆角接到边框上，底部两个圆角。

use gpui::{Path, PathBuilder, Pixels, Point, point, px};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub width: f32,
    pub height: f32,
    /// 顶部两侧反向圆角的半径，画在 `width` 之外。
    pub ear: f32,
    /// 底部圆角。
    pub corner: f32,
}

impl Outline {
    /// `top` 是顶边中点。
    pub fn path(&self, top: Point<Pixels>) -> Option<Path> {
        let at = |x: f32, y: f32| top + point(px(x), px(y));
        let half = self.width / 2.;
        let height = self.height;
        let ear = self.ear.min(height / 2.);
        let corner = self.corner.min(half).min(height - ear);
        let mut path = PathBuilder::fill();
        path.move_to(at(-half - ear, 0.));
        path.line_to(at(half + ear, 0.));
        path.curve_to(at(half, ear), at(half, 0.));
        path.line_to(at(half, height - corner));
        path.curve_to(at(half - corner, height), at(half, height));
        path.line_to(at(corner - half, height));
        path.curve_to(at(-half, height - corner), at(-half, height));
        path.line_to(at(-half, ear));
        path.curve_to(at(-half - ear, 0.), at(-half, 0.));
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
            let outline = Outline {
                width: 170. + 310. * t,
                height: 4. + 400. * t,
                ear: 6. + 6. * t,
                corner: 10. + 14. * t,
            };
            assert!(outline.path(point(px(280.), px(0.))).is_some(), "{t}");
        }
    }

    #[test]
    fn hit_area_follows_the_shape() {
        let outline = Outline {
            width: 180.,
            height: 30.,
            ear: 6.,
            corner: 10.,
        };
        assert!(outline.contains((0., 0.), 0.) && outline.contains((90., 30.), 0.));
        assert!(!outline.contains((95., 10.), 0.) && outline.contains((95., 10.), 10.));
        assert!(!outline.contains((0., 41.), 10.));
    }
}
