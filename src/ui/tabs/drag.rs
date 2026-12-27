//! 拖标签：栏内换位，离开标签栏变成文件卡片，离开窗口交给系统。
//!
//! 出了窗口之后，macOS 由 GPUI 接手，结束时发 [`gpui::FileDropEvent::Ended`]；
//! Windows 上 GPUI 没有实现，自己调系统接口。

use std::collections::HashMap;
use std::time::Instant;

use gpui::{
    AnyElement, Context, Div, ExternalDragPayload, FileDragPaths, MouseButton, MouseMoveEvent,
    Pixels, Point, Stateful, Subscription, Window, anchored, deferred, point, prelude::*, px,
};

use super::card::{Card, Follower, GRIP, since};
use super::{FOOT, LEAD, TabBar, TabEvent, layout};
use crate::notch::motion::Spring;
use crate::notes::NoteId;

/// 移动不到这么远就松开，当作点击：点的时候手难免会抖。
const CLICK: f64 = 6.;
/// 拖到两端时最快滚多少，像素每秒。
const PULL: f32 = 600.;
/// 卡片飞回标签要多久，秒。
const LAND: f32 = 0.22;

/// 正拖着的是哪个标签，GPUI 用类型来区分拖的是什么。
struct DraggedTab(NoteId);

pub struct Drag {
    pub id: NoteId,
    /// 按在离标签左边多远。
    grab: f32,
    start: Point<Pixels>,
    at: Point<Pixels>,
    moved: bool,
    /// 原来第几个，现在该第几个。
    from: usize,
    pub to: usize,
    /// 标签贴着鼠标。从外面拖回来时要先滑过去。
    caught: bool,
    pub torn: Option<Torn>,
    /// 出了窗口，由系统管着。
    pub system: bool,
    _keys: Subscription,
}

/// 离开了标签栏。
pub struct Torn {
    pub card: Card,
    pub at: Instant,
}

impl Drag {
    /// 这个标签正在栏里跟着鼠标走。
    pub fn holds(&self, id: NoteId) -> bool {
        self.id == id && self.torn.is_none()
    }
}

/// 取消后卡片飞回标签。
pub struct Landing {
    id: NoteId,
    card: Card,
    from: Point<Pixels>,
    at: Instant,
}

impl Landing {
    pub fn is_over(&self) -> bool {
        since(self.at) >= LAND
    }
}

pub fn draggable(tab: Stateful<Div>, id: NoteId, cx: &mut Context<TabBar>) -> Stateful<Div> {
    let bar = cx.entity();
    let source = bar.clone();
    tab.on_drag(DraggedTab(id), move |_, offset, window, cx| {
        bar.update(cx, |bar, cx| bar.start_drag(id, window, cx));
        cx.new(|_| Follower {
            bar: bar.clone(),
            offset,
        })
    })
    .external_drag_payload(move |tab: &DraggedTab, _, cx| {
        let id = tab.0;
        source.update(cx, |bar, cx| {
            let file = (bar.file_of)(id, cx)?;
            // 甩得很快时，没经过标签栏下面就直接出了窗口。
            bar.tear(cx);
            bar.drag.as_mut()?.system = true;
            Some(ExternalDragPayload::Files(FileDragPaths::new([(
                file, false,
            )])))
        })
    })
}

impl TabBar {
    fn start_drag(&mut self, id: NoteId, window: &Window, cx: &mut Context<Self>) {
        let from = self.tabs.iter().position(|tab| tab.id == id);
        let (Some(from), Some(area)) = (from, self.tab_bounds(id)) else {
            return;
        };
        let bar = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                cx.stop_active_drag(window);
                let _ = bar.update(cx, |bar, cx| bar.cancel_drag(cx));
            }
        });
        let at = window.mouse_position();
        self.mouse = None;
        self.frozen = None;
        self.landing = None;
        self.drag = Some(Drag {
            id,
            grab: (self.pressed.x - area.left()).into(),
            start: self.pressed,
            at,
            moved: false,
            from,
            to: from,
            caught: true,
            torn: None,
            system: false,
            _keys: keys,
        });
        self.follow(at, cx);
    }

    pub(super) fn drag_to(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.pressed_button != Some(MouseButton::Left) {
            // 没收到松开，多半是在别的窗口上松的。
            cx.stop_active_drag(window);
            self.cancel_drag(cx);
            return;
        }
        self.follow(event.position, cx);
        #[cfg(windows)]
        self.leave_window(window, cx);
    }

    fn follow(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let bar = self.bar;
        let Some(drag) = &mut self.drag else { return };
        drag.at = at;
        drag.moved |= (at - drag.start).magnitude() > CLICK;
        if layout::is_torn(bar, at, drag.torn.is_some()) {
            self.tear(cx);
        } else if !drag.system {
            // 回到栏里，标签重新跟着鼠标。
            if drag.torn.take().is_some() {
                drag.caught = false;
            }
        }
        cx.notify();
    }

    /// 变成卡片。这时就存好文件，卡片上写的才是真正的文件名。
    fn tear(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.drag else { return };
        if drag.torn.is_some() {
            return;
        }
        let id = drag.id;
        drag.to = drag.from;
        let file = (self.file_of)(id, cx);
        let label = self.slot(id).map(|slot| self.label(slot));
        let card = Card::new(file.as_deref(), label.unwrap_or_default());
        if let Some(drag) = &mut self.drag {
            let at = Instant::now();
            drag.torn = Some(Torn { card, at });
        }
        cx.notify();
    }

    /// 在窗口里松开了左键。
    pub(super) fn drop_dragged(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        let (id, from, to) = (drag.id, drag.from, drag.to);
        if drag.torn.is_some() {
            self.cancel_drag(cx);
            return;
        }
        if to != from {
            cx.emit(TabEvent::Reorder(id, to));
        } else if !drag.moved && id != self.active {
            cx.emit(TabEvent::Activate(id));
        }
        self.end_drag(cx);
    }

    /// 不拖了，什么也不改。标签滑回原位，卡片飞回标签。
    fn cancel_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.drag.take()
            && let Some(torn) = drag.torn
        {
            self.landing = Some(Landing {
                id: drag.id,
                card: torn.card,
                from: drag.at - GRIP,
                at: Instant::now(),
            });
        }
        cx.notify();
    }

    pub(super) fn end_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.drag.take() {
            if drag.system {
                cx.emit(TabEvent::DraggedOut);
            }
            cx.notify();
        }
    }

    /// 让拖着的标签跟上鼠标，并把它插到该去的位置。返回它是 `slots` 里的第几个。
    pub(super) fn place_dragged(
        &mut self,
        order: &mut Vec<usize>,
        widths: &HashMap<usize, f32>,
        total: f32,
    ) -> Option<usize> {
        let drag = self.drag.as_mut().filter(|drag| drag.torn.is_none())?;
        let held = self.slots.iter().position(|slot| slot.id == drag.id)?;
        let width = *widths.get(&held)?;
        let (low, high) = if self.view.overflow {
            (self.view.left, self.view.right - width)
        } else {
            (LEAD, LEAD + total - width)
        };
        let mouse = f32::from(drag.at.x - self.bar.left());
        let left = (mouse - drag.grab).min(high).max(low);
        let left = left - self.origin.value + self.scroll.value;
        let x = &mut self.slots[held].x;
        drag.caught |= (x.value - left).abs() < 1.;
        if drag.caught {
            *x = Spring::new(left);
        } else {
            x.aim(left);
        }

        order.retain(|at| *at != held);
        let live: Vec<usize> = (0..order.len())
            .filter(|at| widths.contains_key(&order[*at]))
            .collect();
        let others: Vec<f32> = live.iter().map(|at| widths[&order[*at]]).collect();
        drag.to = layout::slot_for(left, &others);
        order.insert(live.get(drag.to).copied().unwrap_or(order.len()), held);
        Some(held)
    }

    /// 拖到两端时自动滚动。返回滚了没有。
    pub(super) fn pull_scroll(&mut self, elapsed: f32) -> bool {
        let held = |drag: &&Drag| drag.torn.is_none() && drag.moved;
        let Some(drag) = self.drag.as_ref().filter(held) else {
            return false;
        };
        let (view, now) = (self.view, self.scroll.value);
        if !view.overflow {
            return false;
        }
        let mouse = f32::from(drag.at.x - self.bar.left());
        let pull = layout::edge_pull(mouse, view.left, view.right);
        let to = (now + pull * PULL * elapsed.min(0.05)).clamp(0., view.max_scroll);
        if to != now {
            self.scroll = Spring::new(to);
        }
        to != now
    }

    pub(super) fn render_landing(&self) -> Option<AnyElement> {
        let landing = self.landing.as_ref()?;
        let t = (since(landing.at) / LAND).min(1.);
        let eased = 1. - (1. - t).powi(3);
        let home = self.tab_bounds(landing.id)?.origin - point(px(FOOT), px(6.));
        let at = landing.from + (home - landing.from) * eased;
        let card = landing.card.render(&self.theme, self.lang);
        let layer = anchored().position(at).child(card.opacity(1. - t * t));
        Some(deferred(layer).into_any())
    }

    /// 鼠标出了窗口，把文件交给系统接着拖。
    #[cfg(windows)]
    fn leave_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui::{Bounds, Point};

        let inside = Bounds::new(Point::default(), window.viewport_size());
        let Some(drag) = self.drag.as_mut().filter(|drag| !drag.system) else {
            return;
        };
        let has_file = drag.torn.as_ref().is_some_and(|torn| !torn.card.empty);
        if !has_file || inside.contains(&drag.at) {
            return;
        }
        let Some(file) = (self.file_of)(drag.id, cx) else {
            return;
        };
        if let Some(drag) = &mut self.drag {
            drag.system = true;
        }
        cx.stop_active_drag(window);
        // 系统的拖放会一直占着，直到松开，其间还会回头调用 GPUI。
        // 所以等这次更新结束、谁也没借着 GPUI 的时候再开始。
        cx.spawn(async move |bar, cx| {
            let waiting = |bar: &mut Self, _: &mut Context<Self>| {
                bar.drag.as_ref().is_some_and(|drag| drag.system)
            };
            // 还没轮到这里就已经松开了。
            if !bar.update(cx, waiting).unwrap_or(false) {
                return;
            }
            if let Err(error) = crate::ui::drag_out::drag_file(&file) {
                eprintln!("拖不出去：{error}");
            }
            let _ = bar.update(cx, |bar, cx| bar.end_drag(cx));
        })
        .detach();
    }
}
