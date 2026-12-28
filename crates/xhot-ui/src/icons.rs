//! 界面图标，24×24 线条，颜色由使用处决定。

macro_rules! icon {
    ($body:literal) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"##,
            $body,
            "</svg>"
        )
    };
}

pub const PIN: &str =
    icon!(r#"<path d="M9 3.5h6M10 3.5v5.2L7 13v1.8h10V13l-3-4.3V3.5M12 14.8v6"/>"#);
pub const PLUS: &str = icon!(r#"<path d="M12 5.5v13M5.5 12h13"/>"#);
pub const PREVIOUS: &str = icon!(r#"<path d="M14.5 6 8.5 12l6 6"/>"#);
pub const NEXT: &str = icon!(r#"<path d="m9.5 6 6 6-6 6"/>"#);
pub const CLOSE: &str = icon!(r#"<path d="m6.5 6.5 11 11M17.5 6.5l-11 11"/>"#);
pub const CHECK: &str = icon!(r#"<path stroke-width="3.4" d="m5.5 12.6 4.4 4.4 8.6-9.6"/>"#);
pub const PENCIL: &str = icon!(
    r#"<path d="M4.5 19.5l1-4.2L16 4.8a1.8 1.8 0 0 1 2.5 0l.7.7a1.8 1.8 0 0 1 0 2.5L8.7 18.5zM14 6.8l3.2 3.2"/>"#
);
pub const UNDO: &str =
    icon!(r#"<path d="M8.5 4.5 4.5 8.5l4 4M4.5 8.5H14a5.5 5.5 0 0 1 0 11H8.5"/>"#);
pub const BOLD: &str = icon!(
    r#"<path stroke-width="2.4" d="M7.5 5h5.2a3.4 3.4 0 0 1 0 6.8H7.5zM7.5 11.8h6.1a3.6 3.6 0 0 1 0 7.2H7.5z"/>"#
);
pub const ITALIC: &str = icon!(r#"<path d="M10.5 5h6.5M7 19h6.5M14 5l-4 14"/>"#);
pub const STRIKETHROUGH: &str = icon!(
    r#"<path d="M4.5 12h15M16.6 7.6C16 5.8 14.3 4.8 12 4.8c-2.7 0-4.6 1.3-4.6 3.4 0 1.5.9 2.5 2.4 3.1M7.2 16.2c.6 1.9 2.4 3 4.9 3 2.8 0 4.8-1.3 4.8-3.6 0-.5-.1-1-.3-1.4"/>"#
);
pub const CODE: &str =
    icon!(r#"<path d="m7.5 7.5-5 4.5 5 4.5M16.5 7.5l5 4.5-5 4.5M13.7 5l-3.4 14"/>"#);
pub const LINK: &str = icon!(
    r#"<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>"#
);
pub const QUOTE: &str = icon!(
    r#"<path d="M10 7.2C7 7.6 5 9.6 5 13v3.2h4.8v-4.6H5M19 7.2c-3 .4-5 2.4-5 5.8v3.2h4.8v-4.6H14"/>"#
);
pub const TASK: &str = icon!(
    r#"<rect x="4.5" y="4.5" width="15" height="15" rx="4"/><path d="m8.6 12.3 2.4 2.4 4.6-5"/>"#
);
pub const BULLETS: &str = icon!(
    r##"<path d="M11 7.2h9M11 16.8h9"/><g fill="#000" stroke="none"><circle cx="5.6" cy="7.2" r="2.3"/><circle cx="5.6" cy="16.8" r="2.3"/></g>"##
);
pub const NUMBERS: &str = icon!(
    r#"<path d="M11 7.2h9M11 16.8h9"/><path stroke-width="1.7" d="M4.4 5.1 6 4.1v5.8M3.9 15.3c.2-2.1 3.5-2 3.4.1-.1 1.5-2.1 2.6-3.4 4.3h3.6"/>"#
);
pub const NOTES: &str =
    icon!(r#"<path d="M9 6.5h10.5M9 12h10.5M9 17.5h10.5M4.6 6.5h.1M4.6 12h.1M4.6 17.5h.1"/>"#);
pub const TRAY: &str =
    icon!(r#"<path d="M12 4v9.5M8 9.8l4 4 4-4M4.5 14.5v3a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-3"/>"#);
pub const SEARCH: &str =
    icon!(r#"<circle cx="10.8" cy="10.8" r="5.8"/><path d="m15.2 15.2 4.3 4.3"/>"#);
pub const GEAR: &str = icon!(
    r#"<circle cx="12" cy="12" r="2.4"/><circle cx="12" cy="12" r="6.2"/><path d="M12 3.4v2.2M12 18.4v2.2M3.4 12h2.2M18.4 12h2.2M5.9 5.9l1.6 1.6M16.5 16.5l1.6 1.6M18.1 5.9l-1.6 1.6M7.5 16.5l-1.6 1.6"/>"#
);
