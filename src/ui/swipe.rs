//! 触控板横着滑：切到旁边那一篇。只有规则，不认识笔记。

use gpui::TouchPhase;

use crate::notch::motion::{Feel, Spring};

/// 滑多远才看得出是横是竖。
const DECIDE: f32 = 8.;
/// 横向要比纵向明显多少才算横滑，斜着滚动时不误触。
const SLANT: f32 = 1.6;
/// 滑多远切换。
const REACH: f32 = 80.;
/// 内容最多跟着手指移多远。
const FOLLOW: f32 = 34.;
/// 换过之后，新的一篇从多远处滑进来。
const ENTER: f32 = 46.;
const RETURN: Feel = Feel {
    response: 0.3,
    damping: 0.82,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Axis {
    /// 手指不在触控板上，这时来的都是惯性。
    #[default]
    None,
    Undecided,
    Horizontal,
    Vertical,
    /// 这次已经切过了，或者放弃了，等下一次重新开始。
    Spent,
}

/// 手指往左滑，内容往左走，露出右边的一篇。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Previous,
    Next,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moved {
    /// 横滑归这里管，编辑器不该再跟着滚。
    pub taken: bool,
    pub turn: Option<Turn>,
}

pub struct Swipe {
    axis: Axis,
    travel: (f32, f32),
    offset: Spring,
}

impl Default for Swipe {
    fn default() -> Self {
        Self {
            axis: Axis::None,
            travel: (0., 0.),
            offset: Spring::new(0.),
        }
    }
}

impl Swipe {
    /// 触控板的一次移动。`open` 是左右两边各有没有可切的。
    pub fn scroll(&mut self, delta: (f32, f32), phase: TouchPhase, open: (bool, bool)) -> Moved {
        match phase {
            TouchPhase::Started => {
                self.axis = Axis::Undecided;
                self.travel = (0., 0.);
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let taken = matches!(self.axis, Axis::Horizontal);
                self.release();
                return Moved { taken, turn: None };
            }
            TouchPhase::Moved => {}
        }
        if matches!(self.axis, Axis::None | Axis::Vertical) {
            return Moved::default();
        }
        if self.axis == Axis::Spent {
            return Moved {
                taken: true,
                turn: None,
            };
        }
        self.travel.0 += delta.0;
        self.travel.1 += delta.1;
        let (x, y) = (self.travel.0, self.travel.1.abs());
        if self.axis == Axis::Undecided {
            if x.abs().max(y) < DECIDE {
                return Moved::default();
            }
            if x.abs() < y * SLANT {
                self.axis = Axis::Vertical;
                return Moved::default();
            }
            self.axis = Axis::Horizontal;
        }
        let (possible, turn, way) = if x > 0. {
            (open.0, Turn::Previous, 1.)
        } else {
            (open.1, Turn::Next, -1.)
        };
        let mut moved = Moved {
            taken: true,
            turn: None,
        };
        if possible && x.abs() >= REACH {
            self.axis = Axis::Spent;
            // 新的一篇从对面进来。
            self.offset = Spring::new(-way * ENTER);
            self.offset.aim(0.);
            moved.turn = Some(turn);
        } else {
            // 越拉越紧；没有可切的更紧。
            let limit = if possible { FOLLOW } else { FOLLOW / 2. };
            self.offset = Spring::new(way * limit * (x.abs() / REACH).tanh());
        }
        moved
    }

    /// 手指离开了，内容弹回原处。系统偶尔不说手指离开，外面隔一会儿没动静也要调用。
    pub fn release(&mut self) {
        self.axis = Axis::None;
        self.offset.aim(0.);
    }

    /// 手指还拉着内容。
    pub fn is_held(&self) -> bool {
        self.axis == Axis::Horizontal
    }

    /// 内容往右移多少。
    pub fn offset(&self) -> f32 {
        self.offset.value
    }

    pub fn is_moving(&self) -> bool {
        self.offset.is_moving()
    }

    pub fn tick(&mut self, elapsed: f32) {
        self.offset.advance(elapsed, RETURN, FOLLOW);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: (bool, bool) = (true, true);

    fn swipe(swipe: &mut Swipe, step: (f32, f32), times: usize, open: (bool, bool)) -> Vec<Turn> {
        swipe.scroll((0., 0.), TouchPhase::Started, open);
        (0..times)
            .filter_map(|_| swipe.scroll(step, TouchPhase::Moved, open).turn)
            .collect()
    }

    #[test]
    fn one_swipe_turns_one_page_even_with_momentum() {
        let mut it = Swipe::default();
        assert_eq!(swipe(&mut it, (-12., 1.), 60, BOTH), [Turn::Next]);
        it.scroll((0., 0.), TouchPhase::Ended, BOTH);
        for _ in 0..60 {
            let moved = it.scroll((-30., 0.), TouchPhase::Moved, BOTH);
            assert_eq!(moved, Moved::default(), "惯性不算");
        }
        assert_eq!(swipe(&mut it, (12., 0.), 60, BOTH), [Turn::Previous]);
    }

    #[test]
    fn short_swipes_spring_back() {
        let mut it = Swipe::default();
        assert!(swipe(&mut it, (-10., 0.), 5, BOTH).is_empty());
        assert!(it.offset() < -10., "内容跟着手走");
        assert!(!it.is_moving(), "手没松开不回弹");
        it.scroll((0., 0.), TouchPhase::Ended, BOTH);
        assert!(it.is_moving());
        for _ in 0..200 {
            it.tick(1. / 120.);
        }
        assert_eq!(it.offset(), 0.);
    }

    #[test]
    fn vertical_and_slanted_scrolling_never_turns() {
        for step in [(0., -10.), (3., -10.), (9., -8.)] {
            let mut it = Swipe::default();
            assert!(swipe(&mut it, step, 80, BOTH).is_empty(), "{step:?}");
            // 开始是竖着的，中途横过来也不算。
            assert!(!it.scroll((-200., 0.), TouchPhase::Moved, BOTH).taken);
        }
    }

    #[test]
    fn the_last_tab_only_resists() {
        let mut it = Swipe::default();
        assert!(swipe(&mut it, (-20., 0.), 60, (true, false)).is_empty());
        assert!(it.offset() < 0. && it.offset() > -FOLLOW);
    }
}
