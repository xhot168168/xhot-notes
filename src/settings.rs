//! 用户设置，存在数据目录的 `settings.json`。

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use xhot_ui::{Accent, Appearance, Lang};

/// 怎么唤起面板。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Summon {
    #[default]
    Hover,
    Click,
    /// 仅托盘图标和快捷键。
    Manual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl PanelSize {
    /// 面板宽高，含顶部刘海那一条。
    pub fn size(self) -> (f32, f32) {
        match self {
            Self::Small => (420., 340.),
            Self::Medium => (480., 408.),
            Self::Large => (620., 540.),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 没选过就跟随系统。
    pub lang: Option<Lang>,
    pub appearance: Option<Appearance>,
    pub accent: Accent,
    pub summon: Summon,
    pub panel: PanelSize,
    /// 屏幕没有真刘海时，要不要画一个。
    pub drawn_notch: bool,
    /// 固定在哪块显示器；`None` 是跟随鼠标。
    pub display: Option<String>,
    /// 唤起用的全局快捷键，写法见 [`crate::notch::hotkey`]；`None` 是不用。
    pub hotkey: Option<String>,
    /// 笔记放在哪；`None` 是默认位置。
    pub notes_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: None,
            appearance: None,
            accent: Accent::default(),
            summon: Summon::default(),
            panel: PanelSize::default(),
            drawn_notch: true,
            display: None,
            hotkey: Some(crate::notch::hotkey::DEFAULT.into()),
            notes_dir: None,
        }
    }
}

impl Settings {
    /// 文件不存在或读不懂时用默认值；读不懂的文件改名留底。
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("settings.json");
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|error| {
            eprintln!("设置读不懂，改用默认值：{error}");
            let _ = fs::rename(&path, dir.join("settings.broken.json"));
            Self::default()
        })
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        write_safely(dir, "settings.json", &serde_json::to_vec_pretty(self)?)
    }
}

/// 先写到旁边再换上去，中途断电也不会留下半个文件。
pub(crate) fn write_safely(dir: &Path, name: &str, content: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temporary = dir.join(format!("{name}.tmp"));
    let mut file = fs::File::create(&temporary)?;
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(temporary, dir.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xhot-notes-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn settings_survive_a_restart() {
        let dir = folder("settings");
        let settings = Settings {
            lang: Some(Lang::En),
            accent: Accent::Teal,
            summon: Summon::Click,
            panel: PanelSize::Large,
            drawn_notch: false,
            display: Some("屏幕 2".into()),
            hotkey: None,
            ..Settings::default()
        };
        settings.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), settings);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_or_partial_files_fall_back() {
        let dir = folder("broken");
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"accent":"teal"}"#).unwrap();
        let settings = Settings::load(&dir);
        assert_eq!(settings.accent, Accent::Teal);
        assert!(settings.drawn_notch, "缺的字段用默认值");
        assert!(settings.hotkey.is_some(), "没写和写了 null 不是一回事");
        fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
        assert!(dir.join("settings.broken.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
