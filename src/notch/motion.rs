//! 弹簧动画。中途改目标时从当前位置和速度接着动。

/// 一个会弹的数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub value: f32,
    speed: f32,
    target: f32,
}

/// 弹簧的手感：`response` 是大致时长（秒），`damping` 为 1 时不回弹。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    pub response: f32,
    pub damping: f32,
}

/// 刘海自己变宽、变高，略带回弹。
pub const OPEN: Feel = Feel {
    response: 0.28,
    damping: 0.86,
};
/// 刘海变回原样，干脆，不回弹。
pub const CLOSE: Feel = Feel {
    response: 0.2,
    damping: 1.,
};

/// 面板从刘海里流出来，到位时轻轻一弹。
pub const POUR: Feel = Feel {
    response: 0.5,
    damping: 0.8,
};
/// 面板被吸回刘海，吸进去后刘海鼓一下。
pub const SWALLOW: Feel = Feel {
    response: 0.52,
    damping: 0.66,
};

/// 从 `a` 到 `b` 走了 `t`。
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 两头慢、中间快，从 0 到 1。
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

const STEP: f32 = 1. / 480.;

impl Spring {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            speed: 0.,
            target: value,
        }
    }

    pub fn aim(&mut self, target: f32) {
        self.target = target;
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    /// 停稳时正好落在目标上。
    pub fn is_moving(&self) -> bool {
        self.value != self.target
    }

    /// 走 `elapsed` 秒。`scale` 是这个数大概多大，用来判断是否停稳。
    pub fn advance(&mut self, elapsed: f32, feel: Feel, scale: f32) {
        let pull = (std::f32::consts::TAU / feel.response).powi(2);
        let drag = 2. * feel.damping * std::f32::consts::TAU / feel.response;
        // 卡顿时最多补 0.05 秒，免得一步跳到头。
        let mut left = elapsed.clamp(0., 0.05);
        while left > 0. {
            let step = left.min(STEP);
            self.speed += (pull * (self.target - self.value) - drag * self.speed) * step;
            self.value += self.speed * step;
            left -= step;
        }
        if (self.value - self.target).abs() < scale * 1e-3 && self.speed.abs() < scale * 0.02 {
            *self = Self::new(self.target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(spring: &mut Spring, feel: Feel, seconds: f32) -> f32 {
        let mut highest = f32::MIN;
        for _ in 0..(seconds * 120.) as usize {
            spring.advance(1. / 120., feel, 400.);
            highest = highest.max(spring.value);
        }
        highest
    }

    #[test]
    fn opening_overshoots_a_little_and_settles() {
        let mut spring = Spring::new(30.);
        spring.aim(430.);
        let highest = run(&mut spring, OPEN, 0.8);
        assert!((430. ..440.).contains(&highest), "{highest}");
        assert!(!spring.is_moving());
        assert_eq!(spring.value, 430.);
    }

    #[test]
    fn closing_never_goes_past_the_notch() {
        let mut spring = Spring::new(430.);
        spring.aim(30.);
        for _ in 0..60 {
            spring.advance(1. / 120., CLOSE, 400.);
            assert!(spring.value >= 29.5, "{}", spring.value);
        }
        assert_eq!(spring.value, 30.);
    }

    #[test]
    fn frame_rate_does_not_change_the_motion() {
        let at = |frames: usize| {
            let mut spring = Spring::new(0.);
            spring.aim(100.);
            for _ in 0..frames {
                spring.advance(0.1 / frames as f32, OPEN, 100.);
            }
            spring.value
        };
        assert!((at(6) - at(24)).abs() < 1., "{} {}", at(6), at(24));
    }
}
