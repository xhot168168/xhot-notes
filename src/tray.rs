//! 托盘图标：点一下展开或收起，右键是菜单。
//!
//! 事件由系统在主线程送来，这里只转发，由刘海的主循环去处理。
//! 两个平台都靠主线程的消息循环驱动，GPUI 的循环会替它转发，不用另起线程。

use std::sync::Arc;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use xhot_ui::Lang;

use crate::i18n::texts;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// 在图标上按下，还没松开。这一下也算「点了面板外面」，面板可能随即收起，
    /// 所以要在这时记住它原来开没开。
    Press,
    Click,
    Open,
    New,
    Settings,
    Quit,
}

const MENU: [(&str, Event); 4] = [
    ("open", Event::Open),
    ("new", Event::New),
    ("settings", Event::Settings),
    ("quit", Event::Quit),
];

pub struct Tray {
    _icon: TrayIcon,
    items: Vec<MenuItem>,
}

impl Tray {
    /// 要在主线程、程序启动完成之后调用；整个程序只能有一个。
    pub fn new(
        lang: Lang,
        send: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let labels = labels(lang).into_iter().zip(MENU);
        let items: Vec<MenuItem> = labels
            .map(|(label, (id, _))| MenuItem::with_id(id, label, true, None))
            .collect();
        let line = PredefinedMenuItem::separator();
        let menu = Menu::with_items(&[&items[0], &items[1], &items[2], &line, &items[3]])?;
        let builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("XHot Notes");
        // 模板图由 macOS 按菜单栏的深浅上色。
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(picture()?);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(picture()?);
        let icon = builder.build()?;

        let send = Arc::new(send);
        TrayIconEvent::set_event_handler(Some({
            let send = send.clone();
            move |event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state,
                    ..
                } = event
                {
                    send(match button_state {
                        MouseButtonState::Down => Event::Press,
                        MouseButtonState::Up => Event::Click,
                    });
                }
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if let Some((_, event)) = MENU.iter().find(|(id, _)| event.id == *id) {
                send(*event);
            }
        })));
        Ok(Self { _icon: icon, items })
    }

    pub fn set_lang(&self, lang: Lang) {
        for (item, label) in self.items.iter().zip(labels(lang)) {
            item.set_text(label);
        }
    }
}

fn labels(lang: Lang) -> [&'static str; 4] {
    let texts = texts(lang);
    [texts.tray_open, texts.new_note, texts.settings, texts.quit]
}

fn picture() -> Result<Icon, Box<dyn std::error::Error>> {
    // macOS 的是两倍图。
    let (data, scale): (&[u8], _) = if cfg!(target_os = "macos") {
        (include_bytes!("../assets/brand/tray-mac.png"), 2.)
    } else {
        (include_bytes!("../assets/brand/tray-win.png"), 1.)
    };
    let (pixels, width, height) = decode(data)?;
    Ok(Icon::from_rgba_with_scale(pixels, width, height, scale)?)
}

/// 返回每像素四字节的颜色，和宽高。
fn decode(data: &[u8]) -> Result<(Vec<u8>, u32, u32), png::DecodingError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().unwrap_or_default()];
    let info = reader.next_frame(&mut pixels)?;
    pixels.truncate(info.buffer_size());
    if info.color_type == png::ColorType::GrayscaleAlpha {
        pixels = pixels
            .as_chunks()
            .0
            .iter()
            .flat_map(|&[gray, alpha]| [gray, gray, gray, alpha])
            .collect();
    }
    Ok((pixels, info.width, info.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_pictures_are_the_right_size() {
        for (data, side) in [
            (&include_bytes!("../assets/brand/tray-mac.png")[..], 36),
            (&include_bytes!("../assets/brand/tray-win.png")[..], 32),
        ] {
            let (pixels, width, height) = decode(data).unwrap();
            assert_eq!((width, height), (side, side));
            assert_eq!(pixels.len() as u32, side * side * 4);
        }
    }
}
