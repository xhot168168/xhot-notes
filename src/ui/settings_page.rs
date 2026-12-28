//! 设置页。改什么都立即生效并存盘。

use std::path::Path;

use gpui::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, Hsla, KeystrokeEvent, ScrollHandle,
    SharedString, Stateful, Subscription, Svg, Window, div, prelude::*, px, svg,
};
use xhot_ui::widgets::{
    blank_segment, hint, hover_fill, icon_button, pressable, pressable_on, segment, segments,
    switch,
};
use xhot_ui::{Accent, Appearance, Lang, icons};

use super::keys::{self, Recorded};
use super::shell::Shell;
use crate::autostart;
use crate::notch::hotkey;
use crate::settings::{PanelSize, Settings, Summon};

const DROP: &str = "M11.6 2.2C16.2 1.6 20.6 4.3 21.5 8.8 22.4 13.3 21 18 17.2 20.4 13.6 22.6 8.4 22.3 5.2 19.4 2.2 16.7 1.4 12 3 8.2 4.6 4.6 7.8 2.7 11.6 2.2Z";

/// 教 AI 助手怎么读写笔记。随应用打包，复制时不用联网，也不依赖安装位置。
const SKILL: &str = include_str!("../../skills/xhot-notes/SKILL.md");

/// 正在录快捷键。录的时候按键都归这里，原来的快捷键先停用，否则按它会收起面板。
struct Recording {
    /// 按了不带修饰键的组合，提醒一下。
    weak: bool,
    _keys: Subscription,
}

pub struct SettingsPage {
    pub scroll: ScrollHandle,
    recording: Option<Recording>,
    autostart: autostart::Status,
}

impl Default for SettingsPage {
    fn default() -> Self {
        Self {
            scroll: ScrollHandle::new(),
            recording: None,
            autostart: autostart::Status::Unavailable,
        }
    }
}

impl SettingsPage {
    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// 打开这一页时调用。开机启动可能在系统设置里改过，重新问一次。
    pub fn refresh(&mut self) {
        self.autostart = autostart::status();
    }
}

impl Shell {
    pub(super) fn start_recording(&mut self, cx: &mut Context<Self>) {
        self.hotkey.set(None);
        let shell = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let _ = shell.update(cx, |this, cx| this.on_recorded(event, window, cx));
            cx.stop_propagation();
        });
        self.settings_page.recording = Some(Recording {
            weak: false,
            _keys: keys,
        });
        cx.notify();
    }

    /// 不录了，原来的快捷键重新生效。
    pub(super) fn stop_recording(&mut self, cx: &mut Context<Self>) {
        if self.settings_page.recording.take().is_some() {
            self.hotkey.set(self.settings.hotkey.as_deref());
            cx.notify();
        }
    }

    fn on_recorded(&mut self, event: &KeystrokeEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if stroke.key == "escape" && !stroke.modifiers.modified() {
            self.stop_recording(cx);
            return;
        }
        match keys::record(stroke) {
            Recorded::Keys(keys) => {
                self.stop_recording(cx);
                self.change_settings(|settings| settings.hotkey = Some(keys), window, cx);
            }
            Recorded::Weak => {
                if let Some(recording) = &mut self.settings_page.recording {
                    recording.weak = true;
                    cx.notify();
                }
            }
            Recorded::Nothing => {}
        }
    }

    /// 点一下改一项设置。
    fn set(
        cx: &mut Context<Self>,
        change: impl Fn(&mut Settings) + 'static,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static {
        cx.listener(move |this, _, window, cx| this.change_settings(&change, window, cx))
    }

    pub(super) fn render_settings(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = &self.theme;
        let texts = self.texts();
        let settings = self.settings();

        let chosen = Lang::ALL.iter().position(|lang| *lang == self.lang());
        let langs = Lang::ALL.into_iter().enumerate();
        let lang =
            segments("langs", chosen.unwrap_or(0), theme).children(langs.map(|(at, lang)| {
                segment(("lang", at), lang.name(), lang == self.lang(), theme)
                    .debug_selector(|| format!("lang-{at}"))
                    .on_click(Self::set(cx, move |it| it.lang = Some(lang)))
            }));
        let summon = [
            (Summon::Hover, texts.on_hover),
            (Summon::Click, texts.on_click),
            (Summon::Manual, texts.on_demand),
        ];
        let chosen = summon.iter().position(|(it, _)| *it == settings.summon);
        let summon = summon.into_iter().enumerate();
        let summon = segments("summons", chosen.unwrap_or(0), theme).children(summon.map(
            |(at, (summon, name))| {
                segment(("summon", at), name, summon == settings.summon, theme)
                    .on_click(Self::set(cx, move |it| it.summon = summon))
            },
        ));
        let sizes = [PanelSize::Small, PanelSize::Medium, PanelSize::Large];
        let chosen = sizes.iter().position(|size| *size == settings.panel);
        let sizes = sizes.into_iter().zip(texts.sizes).enumerate();
        let sizes = segments("panels", chosen.unwrap_or(0), theme).children(sizes.map(
            |(at, (size, name))| {
                segment(("panel", at), name, size == settings.panel, theme)
                    .debug_selector(|| format!("panel-{at}"))
                    .on_click(Self::set(cx, move |it| it.panel = size))
            },
        ));
        let drawn = settings.drawn_notch;
        let drawn = switch("drawn-notch", drawn, true, theme)
            .on_click(Self::set(cx, move |it| it.drawn_notch = !drawn));

        div()
            .id("settings-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.settings_page.scroll)
            .px(px(22.))
            .pt(px(8.))
            .pb(px(18.))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(self.row(texts.language, None, lang))
            .child(self.row(texts.appearance, None, self.render_appearance(cx)))
            .child(self.row(texts.accent, None, self.render_accents(cx)))
            .child(self.line())
            .child(self.row(texts.summon, None, summon))
            .child(self.render_hotkey(cx))
            .child(self.row(texts.panel_size, None, sizes))
            .child(self.row(
                texts.drawn_notch,
                Some((texts.drawn_notch_more, theme.secondary)),
                drawn,
            ))
            // 屏幕名可能很长，放不下就另起一行。
            .child(
                self.row(texts.display, None, self.render_displays(cx))
                    .flex_wrap()
                    .gap_y(px(4.)),
            )
            .child(self.line())
            .child(self.render_folder(cx))
            .child(self.render_agent(cx))
            .child(self.line())
            .child(self.render_autostart(cx))
            .child(
                self.row(
                    texts.version,
                    None,
                    div()
                        .text_color(theme.secondary)
                        .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                ),
            )
    }

    /// 左边是名字和小字说明，右边是控件。
    fn row(
        &self,
        name: &'static str,
        more: Option<(&'static str, Hsla)>,
        control: impl IntoElement,
    ) -> Div {
        div()
            .min_h(px(42.))
            .py(px(4.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(14.))
            .child(
                div()
                    .min_w(px(78.))
                    .flex_1()
                    .child(name)
                    .when_some(more, |it, (more, color)| {
                        it.child(self.small(more).text_color(color))
                    }),
            )
            .child(control)
    }

    fn small(&self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(12.))
            .line_height(px(17.))
            .text_color(self.theme.secondary)
            .child(text.into())
    }

    fn line(&self) -> Div {
        div().my(px(6.)).h(px(1.)).bg(self.theme.text.opacity(0.08))
    }

    fn render_appearance(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = &self.theme;
        let texts = self.texts();
        let next = match self.target.appearance {
            Appearance::Light => Appearance::Dark,
            Appearance::Dark => Appearance::Light,
        };
        let follows = self.settings().appearance.is_none();
        // 中间还隔着一条竖线。
        segments("appearances", if follows { 2 } else { 0 }, theme)
            .items_center()
            .child(
                blank_segment("appearance", !follows, theme)
                    .aria_label(texts.appearance)
                    .child(self.sun_moon.render(theme.text))
                    .on_click(Self::set(cx, move |it| it.appearance = Some(next))),
            )
            .child(
                div()
                    .w(px(1.))
                    .h(px(14.))
                    .mx(px(2.))
                    .bg(theme.text.opacity(0.16)),
            )
            .child(
                segment("follow-system", texts.follow_system, follows, theme)
                    .on_click(Self::set(cx, |it| it.appearance = None)),
            )
    }

    fn render_accents(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = &self.theme;
        let drops = Accent::ALL.into_iter().enumerate().map(|(i, accent)| {
            let color = accent.color(theme.appearance);
            let chosen = accent == self.settings().accent;
            let fill = theme.text.opacity(0.1);
            let hover = if chosen { fill } else { color.opacity(0.12) };
            pressable_on(("drop", i), 7., hover, color)
                .size(px(26.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .when(chosen, |cell| cell.bg(fill))
                .child(drop(15., color, i))
                .on_click(Self::set(cx, move |it| it.accent = accent))
        });
        div().flex().flex_none().gap(px(2.)).children(drops)
    }

    fn render_displays(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = &self.theme;
        let screens = self.screens();
        let fixed = self.settings().display.as_ref();
        let fixed = fixed.filter(|id| screens.iter().any(|screen| screen.id == **id));
        let chosen = screens.iter().position(|screen| Some(&screen.id) == fixed);
        let options = screens.iter().enumerate().map(|(at, screen)| {
            let twins = screens.iter().filter(|it| it.name == screen.name).count();
            let name = if twins > 1 {
                format!("{} {}", screen.name, at + 1)
            } else {
                screen.name.clone()
            };
            (name, Some(screen.id.clone()))
        });
        let everywhere = (self.texts().follow_mouse.to_owned(), None);
        let options = std::iter::once(everywhere).chain(options).enumerate();
        // 选过的那块没接着时，实际就是跟随鼠标。
        let options = options.map(|(at, (name, id))| {
            segment(("display", at), name, id.as_ref() == fixed, theme)
                .on_click(Self::set(cx, move |it| it.display.clone_from(&id)))
        });
        segments("displays", chosen.map_or(0, |at| at + 1), theme)
            .flex_shrink(1.)
            .max_w_full()
            .flex_wrap()
            .children(options)
    }

    fn render_hotkey(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = &self.theme;
        let texts = self.texts();
        let set = self.settings().hotkey.as_deref();
        let recording = self.settings_page.recording.as_ref();
        let (label, color) = match (recording, set) {
            (Some(_), _) => (texts.hotkey_press.to_owned(), theme.accent),
            (None, Some(keys)) => (keys::label(keys), theme.text),
            (None, None) => (texts.hotkey_none.to_owned(), theme.secondary),
        };
        let trouble = match (recording, self.hotkey_status()) {
            (Some(recording), _) => recording.weak.then_some(texts.hotkey_weak),
            (None, hotkey::Status::Taken) => Some(texts.hotkey_taken),
            (None, hotkey::Status::Invalid) => Some(texts.hotkey_weak),
            (None, hotkey::Status::Failed) => Some(texts.hotkey_failed),
            (None, hotkey::Status::Off | hotkey::Status::Ready) => None,
        };
        let key = pressable(("hotkey", usize::from(recording.is_some())), 7., theme)
            .h(px(28.))
            .px(px(12.))
            .flex()
            .items_center()
            .border_1()
            .border_color(if recording.is_some() {
                theme.accent
            } else {
                theme.text.opacity(0.16)
            })
            .text_size(px(13.))
            .text_color(color)
            .child(label)
            .on_click(cx.listener(|this, _, _, cx| this.start_recording(cx)));
        let clear = icon_button(
            "no-hotkey",
            icons::CLOSE,
            texts.hotkey_clear,
            theme.secondary,
            theme,
        )
        .tooltip(hint(texts.hotkey_clear, theme))
        .on_click(Self::set(cx, |it| it.hotkey = None));
        let control = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .when(set.is_some() && recording.is_none(), |it| it.child(clear))
            .child(key);
        self.row(
            texts.hotkey,
            trouble.map(|trouble| (trouble, theme.danger)),
            control,
        )
    }

    fn button(&self, id: &'static str, name: &'static str) -> Stateful<Div> {
        let theme = &self.theme;
        pressable_on(id, 7., theme.text.opacity(0.1), theme.text)
            .h(px(28.))
            .px(px(12.))
            .flex_none()
            .flex()
            .items_center()
            .bg(hover_fill(theme))
            .text_size(px(13.))
            .child(name)
    }

    fn render_agent(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let texts = self.texts();
        let copy = self
            .button("copy-prompt", texts.agent_copy)
            .debug_selector(|| "copy-prompt".into())
            .on_click(cx.listener(|this, _, _, cx| {
                let texts = this.texts();
                // 四个反引号：Skill 里以后有代码块也不会提前结束。
                let prompt = format!("{}\n\n````markdown\n{SKILL}````\n", texts.agent_prompt);
                cx.write_to_clipboard(ClipboardItem::new_string(prompt));
                this.say(texts.agent_copied.into(), false, cx);
            }));
        self.row(
            texts.agent,
            Some((texts.agent_more, self.theme.secondary)),
            copy,
        )
    }

    fn render_folder(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = &self.theme;
        let texts = self.texts();
        let custom = self.settings().notes_dir.is_some();
        let path = home_as_tilde(self.notes_dir());
        div()
            .py(px(6.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.))
                    .child(div().flex_none().child(texts.folder))
                    .child(
                        div()
                            .id("folder-path")
                            .min_w_0()
                            .text_size(px(13.))
                            .text_color(theme.secondary)
                            // 路径的末尾才认得出是哪里。
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis_start()
                            .child(path.clone())
                            .tooltip(hint(path, theme)),
                    ),
            )
            .child(self.small(texts.folder_more))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(8.))
                    .child(self.button("open-folder", texts.folder_open).on_click(
                        cx.listener(|this, _, window, cx| this.show_notes_dir(window, cx)),
                    ))
                    .child(self.button("change-folder", texts.folder_change).on_click(
                        cx.listener(|this, _, window, cx| this.pick_notes_dir(window, cx)),
                    ))
                    .when(custom, |it| {
                        it.child(
                            self.button("default-folder", texts.folder_default)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.change_notes_dir(None, window, cx);
                                })),
                        )
                    }),
            )
    }

    fn render_autostart(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = &self.theme;
        let texts = self.texts();
        let status = self.settings_page.autostart;
        let more = match status {
            autostart::Status::Unavailable => Some(texts.autostart_unavailable),
            autostart::Status::Blocked => Some(texts.autostart_blocked),
            autostart::Status::On | autostart::Status::Off => None,
        };
        let enabled = status != autostart::Status::Unavailable;
        let on = matches!(status, autostart::Status::On | autostart::Status::Blocked);
        let control = switch("autostart", on, enabled, theme).when(enabled, |it| {
            it.on_click(cx.listener(move |this, _, _, cx| {
                if let Err(reason) = autostart::set(!on) {
                    this.say((this.texts().failed)(&reason), false, cx);
                }
                this.settings_page.refresh();
                cx.notify();
            }))
        });
        self.row(
            texts.autostart,
            more.map(|more| (more, theme.secondary)),
            control,
        )
        .into_any_element()
    }

    /// 页面顶上一条：返回和页名。高度和标签栏一样，切换时不跳。
    pub(super) fn render_page_header(
        &self,
        title: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = &self.theme;
        div()
            .h(px(super::tabs::HEIGHT))
            .flex_none()
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                icon_button(
                    "back",
                    icons::PREVIOUS,
                    self.texts().back,
                    theme.text,
                    theme,
                )
                .tooltip(hint(format!("{}  Esc", self.texts().back), theme))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.go(super::shell::Page::Notes, window, cx);
                })),
            )
            .child(title)
    }
}

/// 不太圆的墨滴，和 XHot Todo 的一样；`index` 让每一滴的朝向不同。
fn drop(side: f32, color: Hsla, index: usize) -> Svg {
    // 朝向直接画进图里，画完再转边缘会混进隔壁的图案。
    let angle = index * 52;
    let art = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path transform="rotate({angle} 12 12)" d="{DROP}"/></svg>"#
    );
    svg()
        .data(art.as_bytes())
        .size(px(side))
        .flex_none()
        .text_color(color)
}

fn home_as_tilde(path: &Path) -> String {
    let home = dirs::home_dir().filter(|_| cfg!(target_os = "macos"));
    match home.and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}
