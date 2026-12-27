//! 滚动位置，到头时像橡皮筋一样拉一下再弹回来。

use gpui::TouchPhase;

/// 最多能拉出多远。
const REACH: f32 = 90.;
/// 惯性撞到头时最多冲出多远。
const BUMP: f32 = 18.;
/// 每秒回弹的快慢。
const RETURN: f32 = 13.;

#[derive(Default)]
pub struct Scroll {
    offset: f32,
    /// 超出头尾的距离，正数是超出末尾。
    over: f32,
    /// 手指还在触控板上。
    touching: bool,
    /// 这次惯性已经撞过了。
    bumped: bool,
}

impl Scroll {
    /// 画的时候内容往上移多少。
    pub fn position(&self) -> f32 {
        self.offset + self.over
    }

    /// `delta` 是内容往下移多少，`max` 是最多能滚多远，`precise` 表示来自触控板。
    pub fn wheel(&mut self, delta: f32, max: f32, precise: bool, phase: TouchPhase) {
        match phase {
            TouchPhase::Started => (self.touching, self.bumped) = (precise, false),
            TouchPhase::Ended => self.touching = false,
            _ => {}
        }
        let mut change = -delta;
        if self.over * change < 0. {
            // 往回拉时先把拉出去的收回来。
            let back = change.abs().min(self.over.abs()).copysign(change);
            self.over += back;
            change -= back;
        }
        let wanted = self.offset + change;
        self.offset = wanted.clamp(0., max);
        let rest = wanted - self.offset;
        if rest == 0. {
            if change != 0. {
                self.bumped = false;
            }
        } else if !precise || max == 0. {
            self.over = 0.;
        } else if self.touching {
            self.over += rest * 0.5 * (1. - self.over.abs() / REACH).max(0.);
        } else if !self.bumped {
            self.bumped = true;
            self.over = (rest * 0.6).clamp(-BUMP, BUMP);
        }
    }

    /// 直接滚到某处，用于跟随光标。
    pub fn jump(&mut self, offset: f32) {
        self.offset = offset;
        self.over = 0.;
    }

    pub fn offset(&self) -> f32 {
        self.offset
    }

    pub fn limit(&mut self, max: f32) {
        self.offset = self.offset.clamp(0., max);
    }

    /// 过了 `seconds` 秒。返回是否还在动。
    pub fn advance(&mut self, seconds: f32) -> bool {
        if self.touching || self.over == 0. {
            return false;
        }
        self.over *= (-RETURN * seconds).exp();
        if self.over.abs() < 0.3 {
            self.over = 0.;
        }
        self.over != 0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulling_past_the_end_springs_back() {
        let mut scroll = Scroll::default();
        scroll.wheel(0., 100., true, TouchPhase::Started);
        scroll.wheel(-90., 100., true, TouchPhase::Moved);
        assert_eq!(scroll.position(), 90.);
        for _ in 0..200 {
            scroll.wheel(-20., 100., true, TouchPhase::Moved);
        }
        assert!(scroll.position() > 120. && scroll.position() <= 100. + REACH);
        assert!(!scroll.advance(0.1), "手没松开不回弹");
        scroll.wheel(0., 100., true, TouchPhase::Ended);
        while scroll.advance(1. / 120.) {
            assert!(scroll.position() > 100.);
        }
        assert_eq!(scroll.position(), 100.);
    }

    #[test]
    fn momentum_bumps_once() {
        let mut scroll = Scroll::default();
        scroll.wheel(40., 100., true, TouchPhase::Moved);
        assert_eq!(scroll.position(), -BUMP);
        while scroll.advance(1. / 60.) {}
        scroll.wheel(30., 100., true, TouchPhase::Moved);
        assert_eq!(scroll.position(), 0.);
    }

    #[test]
    fn mouse_wheels_and_short_notes_do_not_bounce() {
        let mut scroll = Scroll::default();
        scroll.wheel(60., 100., false, TouchPhase::Moved);
        assert_eq!(scroll.position(), 0.);
        scroll.wheel(0., 0., true, TouchPhase::Started);
        scroll.wheel(-60., 0., true, TouchPhase::Moved);
        assert_eq!(scroll.position(), 0.);
    }
}
