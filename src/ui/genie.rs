//! 神奇效果：面板展开、收起的途中，里面的东西跟着漏斗一起变窄、滑进刘海。
//!
//! GPUI 不能让一整块界面变形，所以收起那一刻拍下面板，之后一行一行地画这张画面，每行缩到漏斗那么宽。
//! 展开时用上次收起时拍的，快到位时换成真的。拍不到就只有形状在动，内容照常淡入淡出。

use std::sync::Arc;

use gpui::{
    Bounds, Context, Corners, Path, Pixels, Point, RenderImage, Window, black, linear_color_stop,
    linear_gradient, point, px, size,
};
use image::{Frame, RgbaImage};
use xhot_ui::{Lang, Theme};

use super::shell::{Page, Shell};
use crate::notch::motion::{mix, smooth};
use crate::notch::shape::Outline;
use crate::notch::{MARGIN, Picture};
use crate::notes::NoteId;

/// 展开到这时，画面开始换成真的内容。
const SWAP: f32 = 0.97;
/// 没有画面时，内容早一点开始淡入。
const FADE: f32 = 0.7;
/// 面板从黑色变成主题底色用多久。
const TINTED: f32 = 0.35;
/// 刘海往下多少倍刘海高的一段染黑，像是被吸进暗处。
const SHADE: f32 = 2.2;

/// 拍下来的面板，和拍的时候是什么情形。情形变了就不能再用来展开。
pub struct Snapshot {
    image: Arc<RenderImage>,
    scene: Scene,
}

#[derive(PartialEq)]
struct Scene {
    page: Page,
    note: NoteId,
    theme: Theme,
    lang: Lang,
    panel: (f32, f32),
    inset: f32,
}

/// 画面里属于面板的那一块，去掉窗口四周的留白。
fn crop(picture: &Picture, panel: (f32, f32)) -> Option<RgbaImage> {
    let scale = picture.width as f32 / (panel.0 + MARGIN.0 * 2.);
    let pixels = |length: f32| (length * scale).round() as usize;
    let (left, width, height) = (pixels(MARGIN.0), pixels(panel.0), pixels(panel.1));
    let row = picture.width * 4;
    if width == 0 || left + width > picture.width || height * row > picture.pixels.len() {
        return None;
    }
    let mut bytes = Vec::with_capacity(width * height * 4);
    for line in picture.pixels.chunks_exact(row).take(height) {
        bytes.extend_from_slice(&line[left * 4..(left + width) * 4]);
    }
    RgbaImage::from_raw(width as u32, height as u32, bytes)
}

/// 每一行缩到漏斗那么宽。`top` 是顶边中点，`skip` 以上不画。
pub fn paint(
    image: &Arc<RenderImage>,
    outline: &Outline,
    panel_height: f32,
    skip: f32,
    top: Point<Pixels>,
    window: &mut Window,
) {
    // 往里滑，同时略微压扁；压得再多也不能让顶上露出空档。
    let shrink = (outline.height / panel_height).max(0.);
    let squash = mix(shrink, 1., 0.5).max(shrink);
    let (start, tall) = (
        outline.height - panel_height * squash,
        panel_height * squash,
    );
    let mut y = (start + skip * squash).max(0.).floor();
    while y < outline.height {
        let step = (outline.height - y).min(1.);
        let middle = y + step / 2.;
        let body = outline.body(middle);
        // 让出半个点，边缘由底下抗锯齿的形状来画。
        let seen = (outline.visible(middle) - 1.).max(0.);
        let strip = Bounds::new(top + point(px(-seen / 2.), px(y)), size(px(seen), px(step)));
        let whole = Bounds::new(
            top + point(px(-body / 2.), px(start)),
            size(px(body), px(tall)),
        );
        let _ = window.paint_image(strip, whole, Corners::default(), image.clone(), 0, false);
        y += 1.;
    }
}

/// 细颈那一段染黑，和刘海连成一体。
pub fn paint_shade(outline: &Outline, path: Path, window: &mut Window) {
    let Some(funnel) = outline.funnel else {
        return;
    };
    let reach = (funnel.neck.1 * SHADE / outline.height.max(1.)).min(1.);
    window.paint_path(
        path,
        linear_gradient(
            180.,
            linear_color_stop(black().opacity(funnel.pinch), 0.),
            linear_color_stop(black().opacity(0.), reach),
        ),
    );
}

impl Shell {
    fn scene(&self) -> Scene {
        Scene {
            page: self.page(),
            note: self.library.active(),
            theme: self.target,
            lang: self.lang(),
            panel: self.settings.panel.size(),
            inset: self.notch.top_inset(),
        }
    }

    /// 刚要收起、屏幕上还是完整的面板时拍一张。
    pub(super) fn take_snapshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 没展开完时拍到的是变形的，上次拍的还能接着用。
        if self.notch.reveal() < 0.99 {
            return;
        }
        self.drop_snapshot(window, cx);
        let picture = self.eyes.picture(window);
        let image = picture.and_then(|picture| crop(&picture, self.settings.panel.size()));
        self.snapshot = image.map(|image| Snapshot {
            image: Arc::new(RenderImage::new(vec![Frame::new(image)])),
            scene: self.scene(),
        });
    }

    /// 要展开了：上次拍的和现在对不上就不用。
    pub(super) fn check_snapshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let scene = self.scene();
        if self.snapshot.as_ref().is_some_and(|it| it.scene != scene) {
            self.drop_snapshot(window, cx);
        }
    }

    fn drop_snapshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(old) = self.snapshot.take() {
            cx.drop_image(old.image, Some(window));
        }
    }

    /// 途中要画的画面，和它有多清楚。
    pub(super) fn moving_picture(&self) -> Option<(Arc<RenderImage>, f32)> {
        let snapshot = self.snapshot.as_ref()?;
        let reveal = self.notch.reveal();
        // 收起的第一帧还没动，也要由画面顶上，不然会空一下。
        let moving = reveal > 0. && (reveal < 1. || !self.is_open());
        moving.then(|| (snapshot.image.clone(), self.tint()))
    }

    /// 真的内容有多清楚。
    pub(super) fn content_opacity(&self) -> f32 {
        let reveal = self.notch.reveal();
        let from = match (&self.snapshot, self.is_open()) {
            // 画面和它一模一样，叠在一起反而会重影。
            (Some(_), false) => return 0.,
            (Some(_), true) => SWAP,
            (None, _) => FADE,
        };
        ((reveal - from) / (1. - from)).clamp(0., 1.)
    }

    /// 面板的底色从黑变到主题色走了多少。
    pub(super) fn tint(&self) -> f32 {
        smooth(self.notch.reveal() / TINTED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_panel() {
        // 两倍屏，面板 4 × 3，每个像素记下自己在哪。
        let (width, height) = ((4 + 72) * 2, (3 + 44) * 2);
        let pixels = (0..height)
            .flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, 0, 255]))
            .collect();
        let picture = Picture { width, pixels };
        let image = crop(&picture, (4., 3.)).unwrap();
        assert_eq!(image.dimensions(), (8, 6));
        assert_eq!(image.get_pixel(0, 0).0, [72, 0, 0, 255]);
        assert_eq!(image.get_pixel(7, 5).0, [79, 5, 0, 255]);
        assert!(crop(&picture, (4., 300.)).is_none(), "对不上就不用");
    }
}
