//! 暂存架：把文件拖到刘海上放着，要用时再拖出去。只记位置，不动原文件。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use gpui::{
    AnyElement, Context, DispatchPhase, DragMoveEvent, ExternalDragPayload, ExternalPaths,
    FileDragPaths, FileDropEvent, FontWeight, MouseButton, MouseUpEvent, Pixels, Point, Window,
    canvas, div, prelude::*, px,
};
use xhot_ui::widgets::{hint, hover_fill, icon, icon_button, pressable};
use xhot_ui::{Lang, Theme, icons};

use super::shell::{Page, Shell};
use super::tabs::card::{Card, GRIP, badge_of, since};
use crate::notch::motion::{Feel, Spring};
use crate::shelf::{self, Shelf};

pub const HEIGHT: f32 = 44.;
const SLIDE: Feel = Feel {
    response: 0.26,
    damping: 1.,
};
/// 卡片出现要多久，秒。
const APPEAR: f32 = 0.14;

pub struct ShelfRow {
    pub shelf: Shelf,
    /// 0 是收着，1 是完全露出。
    shown: Spring,
    /// 原文件找不到了的。
    missing: HashSet<PathBuf>,
    /// 正拖出去，由系统管着。
    leaving: bool,
    /// 正从别处拖到面板上的。
    incoming: Option<ExternalPaths>,
}

impl ShelfRow {
    pub fn new(shelf: Shelf) -> Self {
        let shown = if shelf.files().is_empty() { 0. } else { 1. };
        Self {
            shelf,
            shown: Spring::new(shown),
            missing: HashSet::new(),
            leaving: false,
            incoming: None,
        }
    }

    #[cfg(test)]
    pub fn set_leaving(&mut self, leaving: bool) {
        self.leaving = leaving;
    }

    /// 现在占多高。
    pub fn height(&self) -> f32 {
        HEIGHT * self.shown.value.clamp(0., 1.)
    }

    pub fn is_moving(&self) -> bool {
        self.shown.is_moving()
    }

    pub fn is_busy(&self) -> bool {
        self.leaving
    }

    pub fn tick(&mut self, elapsed: f32) {
        let some = !self.shelf.files().is_empty();
        self.shown.aim(if some { 1. } else { 0. });
        self.shown.advance(elapsed, SLIDE, 1.);
    }
}

/// 正拖着架上的哪个文件。
struct Held(PathBuf);

/// 拖着时跟着鼠标的卡片。
struct HeldCard {
    card: Card,
    theme: Theme,
    lang: Lang,
    offset: Point<Pixels>,
    at: Instant,
}

impl Render for HeldCard {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = (since(self.at) / APPEAR).min(1.);
        if t < 1. {
            window.request_animation_frame();
        }
        div().child(
            self.card
                .render(&self.theme, self.lang)
                .absolute()
                .left(self.offset.x - GRIP.x)
                .top(self.offset.y - GRIP.y)
                .opacity(t),
        )
    }
}

fn name_of(file: &Path) -> String {
    let name = file.file_name().unwrap_or(file.as_os_str());
    name.to_string_lossy().into_owned()
}

impl Shell {
    /// 用户把文件拖上来，回到看得见它们的那一页。
    pub fn shelve(&mut self, files: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        self.hold(files, cx);
        if self.page() != Page::Notes {
            self.go(Page::Notes, window, cx);
        }
    }

    pub(super) fn hold(&mut self, files: &[PathBuf], cx: &mut Context<Self>) {
        let added = self.shelf.shelf.add(files);
        if added.refused > 0 {
            let text = (self.texts().shelf_full)(shelf::LIMIT, added.refused);
            self.say(text, false, cx);
        }
        self.save_shelf(cx);
        self.check_shelf(cx);
    }

    pub(super) fn unshelve(&mut self, file: &Path, cx: &mut Context<Self>) {
        self.shelf.shelf.remove(file);
        self.save_shelf(cx);
    }

    pub(super) fn clear_shelf(&mut self, cx: &mut Context<Self>) {
        self.shelf.shelf.clear();
        self.save_shelf(cx);
    }

    fn save_shelf(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.shelf.shelf.save(&self.state_dir) {
            self.say_failed(&error, cx);
        }
        cx.notify();
    }

    /// 看看原文件还在不在。放到后台看：网络盘断开时可能要等很久。
    pub(super) fn check_shelf(&self, cx: &mut Context<Self>) {
        let files = self.shelf.shelf.files().to_vec();
        if files.is_empty() {
            return;
        }
        let missing = cx.background_spawn(async move {
            files
                .into_iter()
                .filter(|file| !file.exists())
                .collect::<HashSet<_>>()
        });
        cx.spawn(async move |this, cx| {
            let missing = missing.await;
            let _ = this.update(cx, |this, cx| {
                if this.shelf.missing != missing {
                    this.shelf.missing = missing;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 接住从别处拖来的文件，拖着时盖一层提示。
    ///
    /// 不用 GPUI 的 `on_drop`：刚打过字时它认为用户在用键盘，不算悬停，松手就没反应。
    pub(super) fn render_catcher(
        &self,
        corner: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = self.theme;
        let shell = cx.weak_entity();
        let listener = canvas(
            |_, _, _| {},
            move |area, (), window, _| {
                window.on_mouse_event({
                    let shell = shell.clone();
                    move |event: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let inside = area.contains(&event.position);
                        let _ = shell.update(cx, |this, cx| {
                            if let Some(files) = this.shelf.incoming.take()
                                && inside
                            {
                                this.shelve(files.paths(), window, cx);
                            }
                        });
                    }
                });
                window.on_mouse_event(move |event: &FileDropEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && matches!(event, FileDropEvent::Exited) {
                        let _ = shell.update(cx, |this, cx| {
                            this.shelf.incoming = None;
                            cx.notify();
                        });
                    }
                });
            },
        );
        div()
            .absolute()
            .top_0()
            .size_full()
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<ExternalPaths>, _, cx| {
                    // 自己拖出去的又拖回来，不算放进来。
                    if this.shelf.incoming.is_none() && !this.is_dragging_out(cx) {
                        this.shelf.incoming = Some(event.drag(cx).clone());
                        cx.notify();
                    }
                }),
            )
            .child(listener.absolute().size_full())
            .when(self.shelf.incoming.is_some(), |catcher| {
                catcher.child(
                    div()
                        .absolute()
                        .size_full()
                        .rounded_b(px(corner))
                        .p(px(12.))
                        .bg(theme.background.opacity(0.95))
                        .child(
                            div()
                                .size_full()
                                .rounded(px((corner - 12.).max(0.)))
                                .border_2()
                                .border_dashed()
                                .border_color(theme.accent)
                                .bg(theme.accent.opacity(0.08))
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(8.))
                                .child(icon(icons::TRAY, 28., theme.accent))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(self.texts().shelf_drop),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(theme.secondary)
                                        .child(self.texts().shelf_drop_more),
                                ),
                        ),
                )
            })
    }

    pub(super) fn render_shelf(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let height = self.shelf.height();
        if height <= 0. {
            return None;
        }
        let theme = self.theme;
        let files = self.shelf.shelf.files();
        let chips: Vec<AnyElement> = files
            .iter()
            .enumerate()
            .map(|(at, file)| self.render_chip(at, file, cx))
            .collect();
        Some(
            div()
                .flex_none()
                .h(px(height))
                .overflow_hidden()
                .child(
                    div()
                        .h(px(HEIGHT))
                        .mx(px(14.))
                        .border_t_1()
                        .border_color(theme.text.opacity(0.1))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        // 点这里不能让编辑器失去焦点。
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .child(
                            div()
                                .id("shelf")
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .overflow_x_scroll()
                                .children(chips),
                        )
                        .when(files.len() > 1, |row| {
                            let label = self.texts().shelf_clear;
                            row.child(
                                icon_button(
                                    "clear-shelf",
                                    icons::CLOSE,
                                    label,
                                    theme.secondary,
                                    &theme,
                                )
                                .tooltip(hint(label, &theme))
                                .on_click(cx.listener(|this, _, _, cx| this.clear_shelf(cx))),
                            )
                        }),
                )
                .child(self.hear_shelf_drag(cx)),
        )
    }

    fn render_chip(&self, at: usize, file: &Path, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let texts = self.texts();
        let missing = self.shelf.missing.contains(file);
        let name = name_of(file);
        let label = if missing {
            texts.shelf_missing.to_owned()
        } else {
            file.display().to_string()
        };
        let close = {
            let file = file.to_owned();
            pressable(("unshelve", at), 5., &theme)
                .flex_none()
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .aria_label(texts.shelf_remove)
                .child(icon(icons::CLOSE, 11., theme.secondary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.unshelve(&file, cx);
                }))
        };
        let chip = div()
            .id(("shelved", at))
            .flex_none()
            .h(px(28.))
            .max_w(px(180.))
            .pl(px(6.))
            .pr(px(4.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(7.))
            .bg(hover_fill(&theme))
            .text_size(px(12.5))
            .line_height(px(18.))
            .tooltip(hint(label, &theme))
            .child(
                div()
                    .flex_none()
                    .px(px(4.))
                    .rounded(px(3.))
                    .bg(theme.accent.opacity(0.18))
                    .text_size(px(9.))
                    .line_height(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .child(badge_of(file)),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(missing, |it| it.line_through())
                    .child(name.clone()),
            )
            .child(close);
        if missing {
            return chip.text_color(theme.secondary).into_any_element();
        }
        let lang = self.lang();
        let shell = cx.entity();
        let shown = file.to_owned();
        chip.cursor_pointer()
            .on_click(cx.listener({
                let file = file.to_owned();
                move |this, _, window, cx| {
                    cx.reveal_path(&file);
                    // 让开，不然会挡住刚打开的窗口。
                    this.dismiss_panel(window, cx);
                }
            }))
            .on_drag(Held(file.to_owned()), move |_, offset, _, cx| {
                let card = Card::new(Some(&shown), name.clone().into());
                cx.new(|_| HeldCard {
                    card,
                    theme,
                    lang,
                    offset,
                    at: Instant::now(),
                })
            })
            .external_drag_payload(move |held: &Held, _, cx| {
                let file = held.0.clone();
                shell.update(cx, |this, _| this.shelf.leaving = true);
                Some(ExternalDragPayload::Files(FileDragPaths::new([(
                    file, false,
                )])))
            })
            .into_any_element()
    }

    /// 标签拖完也会听到，那时没有暂存的文件在外面。
    fn shelf_drag_ended(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.shelf.leaving) {
            self.notch.dragged_out();
            cx.notify();
        }
    }

    /// 拖出窗口之后，什么时候结束要自己听。
    fn hear_shelf_drag(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shell = cx.weak_entity();
        let row = div().absolute().child(canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                window.on_mouse_event(move |event: &FileDropEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && matches!(event, FileDropEvent::Ended) {
                        let _ = shell.update(cx, |this, cx| this.shelf_drag_ended(cx));
                    }
                });
            },
        ));
        #[cfg(windows)]
        let row = row.on_drag_move(
            cx.listener(|this, event: &DragMoveEvent<Held>, window, cx| {
                let file = event.drag(cx).0.clone();
                this.hand_over(file, event.event.position, window, cx);
            }),
        );
        row
    }

    /// 鼠标出了窗口，把文件交给系统接着拖。
    #[cfg(windows)]
    fn hand_over(
        &mut self,
        file: PathBuf,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inside = gpui::Bounds::new(Point::default(), window.viewport_size());
        if self.shelf.leaving || inside.contains(&at) {
            return;
        }
        self.shelf.leaving = true;
        cx.stop_active_drag(window);
        // 和拖标签一样，等 GPUI 这次更新结束再开始。
        cx.spawn(async move |this, cx| {
            if let Err(error) = super::drag_out::drag_file(&file) {
                eprintln!("拖不出去：{error}");
            }
            let _ = this.update(cx, |this, cx| this.shelf_drag_ended(cx));
        })
        .detach();
    }
}
