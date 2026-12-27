//! 什么时候展开、什么时候收回。只有规则，时间由外面传入，方便测试。

use crate::settings::Summon;

/// 悬停多久才展开，秒；鼠标只是路过时不弹。
pub const DWELL: f32 = 0.12;
/// 缩成细边时要停得更久：下面是浏览器标签，鼠标常常冲到顶边去点它。
pub const EDGE_DWELL: f32 = 0.4;
/// 离开多久才收回，秒。
pub const LINGER: f32 = 0.22;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// 和刘海重合。
    #[default]
    Resting,
    /// 鼠标刚碰到，还没展开。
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
    /// 按着鼠标从别处过来：在选文字或拖窗口，不是冲着刘海来的。
    pub passing: bool,
    /// 拖着文件过来。
    pub files: bool,
}

#[derive(Debug, Default)]
pub struct Trigger {
    phase: Phase,
    /// 点进去编辑了，移开也不收。
    engaged: bool,
    /// 刚因为按下鼠标才算编辑，还没松手：也可能是要把东西拖出去。
    tentative: bool,
    /// 鼠标进来或离开了多久。
    waited: f32,
    /// 刚被主动收起，鼠标得先离开一次；不然停在刘海上按 Esc，马上又会弹出来。
    wary: bool,
}

impl Trigger {
    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }

    pub fn is_engaged(&self) -> bool {
        self.engaged
    }

    /// 过了 `elapsed` 秒。`dwell` 是悬停多久才展开。
    pub fn advance(&mut self, elapsed: f32, seen: Seen, summon: Summon, dwell: f32) {
        let wanted = seen.over && summon != Summon::Manual && (seen.files || !seen.passing);
        self.wary &= seen.over;
        match self.phase {
            Phase::Resting => {
                if wanted && !self.wary {
                    self.enter(Phase::Peeking);
                }
            }
            Phase::Peeking if !wanted => self.enter(Phase::Resting),
            Phase::Peeking => {
                self.waited += elapsed;
                // 拖着文件时没法点击，点击模式下也靠停留展开。
                if (summon == Summon::Hover || seen.files) && self.waited >= dwell {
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
    pub fn press(&mut self, summon: Summon) {
        if self.is_open() || summon != Summon::Manual {
            self.tentative |= self.is_open() && !self.engaged;
            self.engage();
        }
    }

    /// 在面板里松开了鼠标，确实是点进来的。
    pub fn settle_press(&mut self) {
        self.tentative = false;
    }

    /// 按住的东西拖到外面去了。只是为了拖才按下的，不算编辑，移开就能收。
    pub fn dragged_out(&mut self) {
        if std::mem::take(&mut self.tentative) {
            self.engaged = false;
        }
    }

    /// 主动收起：点了别处、按 Esc 等。忙的时候不收。
    pub fn dismiss(&mut self, busy: bool) {
        if self.is_open() && !busy {
            self.close();
        }
    }

    /// 快捷键或托盘。只是悬停展开、键盘还在别处时，先把键盘拿过来而不是收起。
    pub fn toggle(&mut self, busy: bool, has_keyboard: bool) {
        if self.is_open() && has_keyboard {
            self.dismiss(busy);
        } else {
            self.engage();
        }
    }

    /// 不管忙不忙都收起，回到初始状态。
    pub fn close(&mut self) {
        self.enter(Phase::Resting);
        self.engaged = false;
        self.tentative = false;
        self.wary = true;
    }

    fn engage(&mut self) {
        self.enter(Phase::Open);
        self.engaged = true;
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.waited = 0.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AWAY: Seen = Seen {
        over: false,
        busy: false,
        passing: false,
        files: false,
    };
    const OVER: Seen = Seen { over: true, ..AWAY };

    fn run(trigger: &mut Trigger, seconds: f32, seen: Seen, summon: Summon) -> Phase {
        for _ in 0..(seconds * 100.).round() as usize {
            trigger.advance(0.01, seen, summon, DWELL);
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
        assert!(!trigger.is_engaged(), "悬停只展开，不拿键盘");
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
        trigger.press(Summon::Hover);
        assert_eq!(run(&mut trigger, 5., AWAY, Summon::Hover), Phase::Open);
        trigger.dismiss(true);
        assert_eq!(trigger.phase(), Phase::Open, "组字时点外面不收");
        trigger.dismiss(false);
        assert_eq!(trigger.phase(), Phase::Resting);
        assert!(!trigger.is_engaged());
    }

    #[test]
    fn busy_panel_waits() {
        let mut trigger = Trigger::default();
        run(&mut trigger, 0.2, OVER, Summon::Hover);
        let busy = Seen { busy: true, ..AWAY };
        assert_eq!(run(&mut trigger, 2., busy, Summon::Hover), Phase::Open);
        assert_eq!(run(&mut trigger, 0.3, AWAY, Summon::Hover), Phase::Resting);
    }

    #[test]
    fn click_mode_needs_a_click_and_manual_mode_ignores_the_mouse() {
        let mut trigger = Trigger::default();
        assert_eq!(run(&mut trigger, 2., OVER, Summon::Click), Phase::Peeking);
        trigger.press(Summon::Click);
        assert_eq!(trigger.phase(), Phase::Open);

        let mut trigger = Trigger::default();
        assert_eq!(run(&mut trigger, 2., OVER, Summon::Manual), Phase::Resting);
        trigger.press(Summon::Manual);
        assert_eq!(trigger.phase(), Phase::Resting);
        trigger.toggle(false, false);
        assert_eq!(trigger.phase(), Phase::Open);
    }

    #[test]
    fn hotkey_takes_the_keyboard_before_it_closes() {
        let mut trigger = Trigger::default();
        run(&mut trigger, 0.2, OVER, Summon::Hover);
        trigger.toggle(false, false);
        assert!(trigger.is_open() && trigger.is_engaged());
        trigger.toggle(true, true);
        assert!(trigger.is_open(), "组字时不收");
        trigger.toggle(false, true);
        assert!(!trigger.is_open());
    }

    #[test]
    fn dismissing_with_the_mouse_on_the_notch_does_not_bounce() {
        let mut trigger = Trigger::default();
        run(&mut trigger, 0.2, OVER, Summon::Hover);
        trigger.dismiss(false);
        assert_eq!(run(&mut trigger, 3., OVER, Summon::Hover), Phase::Resting);
        run(&mut trigger, 0.02, AWAY, Summon::Hover);
        assert_eq!(run(&mut trigger, 0.2, OVER, Summon::Hover), Phase::Open);
    }

    #[test]
    fn dragging_opens_only_with_files() {
        let passing = Seen {
            passing: true,
            ..OVER
        };
        let files = Seen {
            files: true,
            ..passing
        };
        for summon in [Summon::Hover, Summon::Click] {
            let mut trigger = Trigger::default();
            assert_eq!(run(&mut trigger, 1., passing, summon), Phase::Resting);
            assert_eq!(run(&mut trigger, 0.2, files, summon), Phase::Open);
        }
        let mut trigger = Trigger::default();
        assert_eq!(run(&mut trigger, 1., files, Summon::Manual), Phase::Resting);
    }
}
