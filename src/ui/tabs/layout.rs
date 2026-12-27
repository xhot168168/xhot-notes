//! 标签栏的算法：宽度怎么分、拖到第几个、什么时候重排。不碰界面，都能单独测试。

use gpui::{Bounds, Pixels, Point};

/// 标签最窄多少，还能认出两个字。
pub const MIN: f32 = 60.;
/// 标题再短也有这么宽。
pub const BASE: f32 = 107.;
/// 标题再长也不超过这么宽，不然一个标签就占满整条。
pub const MAX: f32 = 200.;

/// 一个标签想要多宽。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    pub natural: f32,
    /// 至少要多宽。改名时比平时宽。
    pub floor: f32,
}

/// 把 `room` 分给各个标签：放得下就按想要的给，放不下从最宽的压起。
/// 结果都是整像素；压到最窄仍放不下时总宽会超过 `room`，由外面滚动。
pub fn fit(wants: &[Want], room: f32) -> Vec<f32> {
    let room = room.floor();
    let widths = |cap: f32| {
        wants
            .iter()
            .map(move |want| cap.min(want.natural).max(want.floor))
    };
    let sum = |cap: f32| widths(cap).sum::<f32>();
    let widest = wants.iter().map(|want| want.natural).fold(0., f32::max);
    let mut cap = widest;
    while cap > 0. && sum(cap) > room {
        cap -= 1.;
    }
    // 压的时候每次每个标签减一像素，剩下的零头从左到右各补一个。
    let mut spare = (room - sum(cap)).max(0.);
    widths(cap)
        .zip(wants)
        .map(|(width, want)| {
            if width == cap && width < want.natural && spare >= 1. {
                spare -= 1.;
                width + 1.
            } else {
                width
            }
        })
        .collect()
}

/// 左边在 `left` 的标签该排第几个。`others` 是其他标签的宽度。
///
/// 看插在哪个空位时离鼠标最近，拖过邻居一半就换，来回拖不会抖。
pub fn slot_for(left: f32, others: &[f32]) -> usize {
    let mut edge = 0.;
    let mut best = (f32::INFINITY, 0);
    for (index, width) in others.iter().chain([&0.]).enumerate() {
        let distance = (left - edge).abs();
        if distance < best.0 {
            best = (distance, index);
        }
        edge += width;
    }
    best.1
}

/// 连着点 × 时其余标签不动。鼠标还在标签栏附近就继续这样，下方和右侧放宽一些。
pub fn keeps_frozen(bar: Bounds<Pixels>, mouse: Point<Pixels>) -> bool {
    mouse.x >= bar.left()
        && mouse.x <= bar.right() + gpui::px(60.)
        && mouse.y >= bar.top()
        && mouse.y <= bar.bottom() + gpui::px(40.)
}

/// 至少滚到哪里，才能让从 `left` 起宽 `width` 的标签完整露在宽 `view` 的窗口里。
pub fn scroll_to_show(scroll: f32, left: f32, width: f32, view: f32) -> f32 {
    scroll.max(left + width - view).min(left)
}

/// 拖到两端时往哪边滚、多快：-1 是最快向左，1 是最快向右。
pub fn edge_pull(x: f32, left: f32, right: f32) -> f32 {
    const NEAR: f32 = 28.;
    let into = |distance: f32| (1. - distance / NEAR).clamp(0., 1.);
    into(right - x) - into(x - left)
}

/// 拖着的标签算不算离开了标签栏。`was` 是刚才算不算，回来时要多走一点，免得在边上闪。
///
/// 上面就是屏幕顶边，往上不算离开。
pub fn is_torn(bar: Bounds<Pixels>, mouse: Point<Pixels>, was: bool) -> bool {
    let slack = gpui::px(if was { 4. } else { 14. });
    mouse.y > bar.bottom() + slack || mouse.x < bar.left() - slack || mouse.x > bar.right() + slack
}

#[cfg(test)]
mod tests {
    use gpui::{point, px, size};

    use super::*;

    fn wants(naturals: &[f32]) -> Vec<Want> {
        let want = |natural| Want {
            natural,
            floor: MIN,
        };
        naturals.iter().copied().map(want).collect()
    }

    #[test]
    fn everyone_gets_what_they_want_when_there_is_room() {
        assert_eq!(fit(&wants(&[107., 150.]), 400.), [107., 150.]);
        assert!(fit(&[], 400.).is_empty());
    }

    #[test]
    fn the_widest_give_way_first() {
        assert_eq!(fit(&wants(&[107., 200., 150.]), 400.), [107., 147., 146.]);
        assert_eq!(fit(&wants(&[107., 200., 110.]), 400.), [107., 183., 110.]);
    }

    #[test]
    fn whole_pixels_add_up_exactly() {
        for room in [300., 317.6, 401., 419.] {
            let widths = fit(&wants(&[107., 131., 107., 200., 107.]), room);
            assert_eq!(widths.iter().sum::<f32>(), room.floor(), "{widths:?}");
            assert!(widths.iter().all(|width| width.fract() == 0.));
        }
    }

    #[test]
    fn never_narrower_than_the_floor() {
        assert_eq!(fit(&wants(&[107.; 12]), 400.), [MIN; 12]);
        let mut wants = wants(&[107.; 4]);
        wants[1] = Want {
            natural: 160.,
            floor: 160.,
        };
        assert_eq!(fit(&wants, 400.), [80., 160., 80., 80.], "改名的不压");
    }

    #[test]
    fn dragging_past_half_of_a_neighbour_swaps() {
        let others = [100., 60., 100.];
        assert_eq!(slot_for(-20., &others), 0);
        assert_eq!(slot_for(49., &others), 0);
        assert_eq!(slot_for(51., &others), 1);
        assert_eq!(slot_for(129., &others), 1);
        assert_eq!(slot_for(131., &others), 2);
        assert_eq!(slot_for(900., &others), 3);
        assert_eq!(slot_for(10., &[]), 0);
    }

    #[test]
    fn frozen_until_the_mouse_is_well_away() {
        let bar = Bounds::new(point(px(36.), px(32.)), size(px(480.), px(36.)));
        let keeps = |x: f32, y: f32| keeps_frozen(bar, point(px(x), px(y)));
        assert!(keeps(100., 50.));
        assert!(keeps(100., 108.) && !keeps(100., 109.));
        assert!(keeps(576., 50.) && !keeps(577., 50.));
        assert!(!keeps(35., 50.) && !keeps(100., 31.));
    }

    #[test]
    fn tearing_off_needs_a_clear_pull() {
        let bar = Bounds::new(point(px(36.), px(32.)), size(px(480.), px(36.)));
        let torn = |x: f32, y: f32, was| is_torn(bar, point(px(x), px(y)), was);
        assert!(!torn(100., 80., false) && torn(100., 83., false));
        assert!(torn(100., 80., true) && !torn(100., 70., true));
        assert!(!torn(100., 0., false), "往上顶到屏幕边不算");
        assert!(torn(531., 50., false), "从侧面出去也算");
    }

    #[test]
    fn scrolls_only_as_far_as_needed() {
        assert_eq!(scroll_to_show(0., 100., 60., 300.), 0.);
        assert_eq!(scroll_to_show(0., 300., 60., 300.), 60.);
        assert_eq!(scroll_to_show(200., 100., 60., 300.), 100.);
        assert_eq!(scroll_to_show(0., 10., 400., 300.), 10., "太宽时先露开头");
    }

    #[test]
    fn edges_pull_harder_the_closer_you_get() {
        assert_eq!(edge_pull(200., 0., 400.), 0.);
        assert_eq!(edge_pull(400., 0., 400.), 1.);
        assert_eq!(edge_pull(-50., 0., 400.), -1.);
        assert!(edge_pull(390., 0., 400.) > edge_pull(380., 0., 400.));
    }
}
