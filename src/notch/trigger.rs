//! 什么时候展开、什么时候收回。只有规则，时间由外面传入，方便测试。

use crate::settings::Summon;

/// 悬停多久才展开，秒；鼠标只是路过时不弹。
pub const DWELL: f32 = 0.12;
/// 离开多久才收回，秒。
pub const LINGER: f32 = 0.22;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// 和刘海重合。
    #[default]
    Resting,
    /// 鼠标刚碰到，略微变宽。
    Peeking,
    Open,
}

/// 这一刻看到的情况。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// 鼠标在当前形状上（含一点放宽）。
    pub over: bool,
    /// 组字、菜单、拖动等，这时不能收回。
    pub busy: bool,
}

#[derive(Debug, Default)]
pub struct Trigger {
    phase: Phase,
    /// 点进去编辑了，移开也不收。
    engaged: bool,
    /// 鼠标进来或离开了多久。
    waited: f32,
}

impl Trigger {
    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn is_engaged(&self) -> bool {
        self.engaged
    }

    /// 过了 `elapsed` 秒。
    pub fn advance(&mut self, elapsed: f32, seen: Seen, summon: Summon) {
        match self.phase {
            Phase::Resting => {
                if seen.over && summon != Summon::Manual {
                    self.enter(Phase::Peeking);
                }
            }
            Phase::Peeking if !seen.over => self.enter(Phase::Resting),
            Phase::Peeking => {
                self.waited += elapsed;
                if summon == Summon::Hover && self.waited >= DWELL {
                    self.enter(Phase::Open);
                }
            }
            Phase::Open if seen.over || seen.busy || self.engaged => self.waited = 0.,
            Phase::Open => {
                self.waited += elapsed;
                if self.waited >= LINGER {
                    self.close();
                }
            }
        }
    }

    /// 在形状上按下了鼠标：收着就展开，展开着就算开始编辑。
    pub fn press(&mut self) {
        self.open(true);
    }

    /// 点了别处。
    pub fn press_outside(&mut self, busy: bool) {
        if !busy {
            self.close();
        }
    }

    /// 快捷键或托盘。
    pub fn toggle(&mut self) {
        if self.phase == Phase::Open {
            self.close();
        } else {
            self.open(true);
        }
    }

    pub fn open(&mut self, engaged: bool) {
        self.enter(Phase::Open);
        self.engaged = engaged;
    }

    pub fn close(&mut self) {
        self.enter(Phase::Resting);
        self.engaged = false;
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.waited = 0.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OVER: Seen = Seen {
        over: true,
        busy: false,
    };
    const AWAY: Seen = Seen {
        over: false,
        busy: false,
    };

    fn run(trigger: &mut Trigger, seconds: f32, seen: Seen, summon: Summon) -> Phase {
        for _ in 0..(seconds * 100.).round() as usize {
            trigger.advance(0.01, seen, summon);
        }
        trigger.phase()
    }

    #[test]
    fn passing_by_only_peeks() {
        let mut trigger = Trigger::default();
        assert_eq!(run(&mut trigger, 0.08, OVER, Summon::Hover), Phase::Peeking);
        assert_eq!(run(&mut trigger, 0.02, AWAY, Summon::Hover), Phase::Resting);
    }

    #[test]
    fn hovering_opens_and_leaving_closes() {
        let mut trigger = Trigger::default();
        assert_eq!(run(&mut trigger, 0.2, OVER, Summon::Hover), Phase::Open);
        assert_eq!(run(&mut trigger, 0.15, AWAY, Summon::Hover), Phase::Open);
        // 又移回来，重新计时。
        run(&mut trigger, 0.02, OVER, Summon::Hover);
        assert_eq!(run(&mut trigger, 0.15, AWAY, Summon::Hover), Phase::Open);
        assert_eq!(run(&mut trigger, 0.1, AWAY, Summon::Hover), Phase::Resting);
    }

    #[test]
    fn editing_keeps_it_open_until_dismissed() {
        let mut trigger = Trigger::default();
        run(&mut trigger, 0.2, OVER, Summon::Hover);
        trigger.press();
        assert_eq!(run(&mut trigger, 5., AWAY, Summon::Hover), Phase::Open);
        trigger.press_outside(true);
        assert_eq!(trigger.phase(), Phase::Open, "组字时点外面不收");
        trigger.press_outside(false);
        assert_eq!(trigger.phase(), Phase::Resting);
        assert!(!trigger.is_engaged());
    }

    #[test]
    fn busy_panel_waits() {
        let mut trigger = Trigger::default();
        run(&mut trigger, 0.2, OVER, Summon::Hover);
        let busy = Seen {
            over: false,
            busy: true,
        };
        assert_eq!(run(&mut trigger, 2., busy, Summon::Hover), Phase::Open);
        assert_eq!(run(&mut trigger, 0.3, AWAY, Summon::Hover), Phase::Resting);
    }

    #[test]
    fn click_and_manual_modes_ignore_hovering() {
        let mut trigger = Trigger::default();
        assert_eq!(run(&mut trigger, 2., OVER, Summon::Click), Phase::Peeking);
        trigger.press();
        assert_eq!(trigger.phase(), Phase::Open);
        trigger.toggle();
        assert_eq!(run(&mut trigger, 2., OVER, Summon::Manual), Phase::Resting);
        trigger.toggle();
        assert_eq!(trigger.phase(), Phase::Open);
    }
}
