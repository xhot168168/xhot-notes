//! 光标怎么闪：亮一会儿，淡出，暗一会儿，淡入；静止久了就一直亮着，不再重画。

use std::time::Duration;

const HOLD: f32 = 0.5;
const FADE: f32 = 0.14;
const DARK: f32 = 0.32;
const CYCLE: f32 = HOLD + FADE + DARK + FADE;
/// 闪几轮以后停下。
const CYCLES: f32 = 9.;
/// 淡入淡出时多久画一次。
const FRAME: Duration = Duration::from_millis(20);

/// 静止了 `rested` 以后光标的不透明度，以及多久以后要再画；`None` 表示不用再画。
pub fn caret(rested: Duration) -> (f32, Option<Duration>) {
    let elapsed = rested.as_secs_f32();
    if elapsed >= CYCLE * CYCLES {
        return (1., None);
    }
    let at = elapsed % CYCLE;
    // 多等一毫秒，免得醒来时差一点还没到。
    let until = |time: f32| Some(Duration::from_secs_f32(time - at) + Duration::from_millis(1));
    let smooth = |t: f32| t * t * (3. - 2. * t);
    if at < HOLD {
        (1., until(HOLD))
    } else if at < HOLD + FADE {
        (1. - smooth((at - HOLD) / FADE), Some(FRAME))
    } else if at < HOLD + FADE + DARK {
        (0., until(HOLD + FADE + DARK))
    } else {
        (smooth((at - HOLD - FADE - DARK) / FADE), Some(FRAME))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blinks_for_a_while_then_rests() {
        assert_eq!(caret(Duration::ZERO).0, 1.);
        assert_eq!(caret(Duration::from_secs_f32(HOLD + FADE + 0.1)).0, 0.);
        let (mut time, mut frames) = (Duration::ZERO, 0);
        while let Some(wait) = caret(time).1 {
            time += wait;
            frames += 1;
        }
        assert_eq!(caret(time), (1., None));
        assert!(time < Duration::from_secs(12), "{time:?}");
        // 平均每秒不到 20 次，之后一次都没有。
        assert!(frames < 200, "{frames}");
    }
}
