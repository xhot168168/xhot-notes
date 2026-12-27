//! 画出来的刘海底下是什么窗口：最大化的没有菜单栏隔着时要让出标签栏，全屏的要完全躲开。

use super::DRAWN;

/// 屏幕顶部中央被什么占着。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cover {
    /// 桌面或普通窗口。
    #[default]
    Clear,
    Maximized,
    Fullscreen,
}

/// 单位随平台，只要同一次判断里一致。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    fn overlaps(&self, other: &Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    /// 盖住了 `other`，每边最多差 `slack`。
    fn covers(&self, other: &Self, slack: f32) -> bool {
        self.left <= other.left + slack
            && self.top <= other.top + slack
            && self.right >= other.right - slack
            && self.bottom >= other.bottom - slack
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    pub area: Rect,
    /// 系统说它是最大化的。macOS 没有这个说法，只看大小。
    pub zoomed: bool,
}

/// 系统「填充」窗口时可能留的边。
const GAP: f32 = 12.;

/// `work` 是除去菜单栏、程序坞或任务栏的部分，`windows` 从最前面的排起，
/// `scale` 是一个逻辑像素有几个单位。
///
/// 只看刘海正下方最靠前的那个窗口：浏览器前面开着的小对话框不影响结论，
/// 刘海也就不会忽大忽小。
pub fn judge(
    screen: Rect,
    work: Rect,
    scale: f32,
    windows: impl IntoIterator<Item = Front>,
) -> Cover {
    let middle = (screen.left + screen.right) / 2.;
    let half = DRAWN.0 / 2. * scale;
    let strip = Rect {
        left: middle - half,
        top: screen.top,
        right: middle + half,
        bottom: work.top + GAP * scale,
    };
    let below = windows
        .into_iter()
        .find(|window| window.area.overlaps(&strip));
    let Some(Front { area, zoomed }) = below else {
        return Cover::Clear;
    };
    // 普通窗口盖不住菜单栏。盖住了就是全屏，哪怕是只占一半的分屏。
    let has_menu_bar = work.top > screen.top;
    let full_height = area.top <= screen.top + 1. && area.bottom >= screen.bottom - 1.;
    if !zoomed && full_height && (has_menu_bar || area.covers(&screen, 1.)) {
        Cover::Fullscreen
    } else if zoomed || area.covers(&work, GAP * scale) {
        Cover::Maximized
    } else {
        Cover::Clear
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: f32, top: f32, width: f32, height: f32) -> Rect {
        Rect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    fn plain(area: Rect) -> Front {
        Front {
            area,
            zoomed: false,
        }
    }

    // 实际量到的一块外接屏：菜单栏 31，程序坞 76。
    const SCREEN: (f32, f32) = (1920., 1080.);
    fn mac(windows: &[Rect]) -> Cover {
        judge(
            rect(0., 0., SCREEN.0, SCREEN.1),
            rect(0., 31., SCREEN.0, 973.),
            1.,
            windows.iter().copied().map(plain),
        )
    }

    #[test]
    fn mac_windows_are_told_apart_by_size() {
        assert_eq!(mac(&[]), Cover::Clear);
        assert_eq!(mac(&[rect(300., 31., 1200., 800.)]), Cover::Clear);
        assert_eq!(mac(&[rect(0., 31., 1920., 964.)]), Cover::Maximized);
        assert_eq!(mac(&[rect(0., 0., 1920., 1080.)]), Cover::Fullscreen);
        assert_eq!(
            mac(&[rect(0., 0., 1200., 1080.)]),
            Cover::Fullscreen,
            "全屏分屏"
        );
    }

    #[test]
    fn only_the_window_right_below_the_notch_counts() {
        let browser = rect(0., 31., 1920., 964.);
        let dialog = rect(600., 300., 500., 300.);
        assert_eq!(mac(&[dialog, browser]), Cover::Maximized);
        let beside = rect(0., 31., 700., 900.);
        assert_eq!(mac(&[beside, browser]), Cover::Maximized);
        let above = rect(500., 40., 900., 600.);
        assert_eq!(mac(&[above, browser]), Cover::Clear);
    }

    #[test]
    fn other_displays_are_ignored() {
        assert_eq!(mac(&[rect(-1512., -46., 1512., 982.)]), Cover::Clear);
    }

    #[test]
    fn windows_flag_tells_maximized_from_fullscreen() {
        // 150% 缩放，任务栏自动隐藏：最大化和全屏一样大，只能靠系统的标记。
        let screen = rect(0., 0., 2880., 1620.);
        let see = |area, zoomed| judge(screen, screen, 1.5, [Front { area, zoomed }]);
        assert_eq!(
            see(rect(-12., -12., 2904., 1644.), true),
            Cover::Maximized,
            "边框伸到屏幕外"
        );
        assert_eq!(see(screen, false), Cover::Fullscreen);
        assert_eq!(
            see(rect(0., 0., 1440., 1620.), false),
            Cover::Clear,
            "贴边占半屏"
        );
    }
}
