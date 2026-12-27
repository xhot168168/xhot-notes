//! 全局快捷键。写法如 `ctrl+alt+KeyN`：修饰键 ctrl / alt / shift / cmd 在前，最后一个是键名。

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{Error, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

/// N 是 Note。Windows 不用 Ctrl+Alt：它等于 AltGr，波兰语等键盘要靠它打字。
pub const DEFAULT: &str = if cfg!(windows) {
    "alt+shift+KeyN"
} else {
    "ctrl+alt+KeyN"
};

/// 给设置界面看的状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// 没设快捷键。
    #[default]
    Off,
    Ready,
    /// 看不懂，或者没带修饰键。
    Invalid,
    /// 被别的程序占用了。
    Taken,
    /// 系统不让注册。
    Failed,
}

pub struct Hotkey {
    /// 第一次设快捷键时才向系统要；系统不给用时是空的，其他唤起方式照常。
    manager: Option<GlobalHotKeyManager>,
    current: Option<HotKey>,
    status: Status,
}

impl Hotkey {
    /// 要在主线程调用。整个程序只能有一个，`pressed` 只有第一次设的有效。
    pub fn new(pressed: impl Fn() + Send + Sync + 'static) -> Self {
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                pressed();
            }
        }));
        Self {
            manager: None,
            current: None,
            status: Status::Off,
        }
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// 换一个快捷键，`None` 是不用。
    pub fn set(&mut self, keys: Option<&str>) {
        if let (Some(manager), Some(old)) = (&self.manager, self.current.take()) {
            let _ = manager.unregister(old);
        }
        self.status = self.register(keys);
    }

    fn register(&mut self, keys: Option<&str>) -> Status {
        let Some(keys) = keys else {
            return Status::Off;
        };
        let Some(hotkey) = parse(keys) else {
            return Status::Invalid;
        };
        if self.manager.is_none() {
            self.manager = GlobalHotKeyManager::new()
                .inspect_err(|error| eprintln!("用不了全局快捷键：{error}"))
                .ok();
        }
        let Some(manager) = &self.manager else {
            return Status::Failed;
        };
        match manager.register(hotkey) {
            Ok(()) => {
                self.current = Some(hotkey);
                Status::Ready
            }
            Err(Error::AlreadyRegistered(_)) => Status::Taken,
            Err(error) => {
                eprintln!("快捷键 {keys} 注册失败：{error}");
                Status::Failed
            }
        }
    }
}

fn parse(keys: &str) -> Option<HotKey> {
    let hotkey: HotKey = keys.parse().ok()?;
    // 不带修饰键会让这个键在所有程序里都打不出来。
    let strong = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
    // 媒体键在 macOS 上要「辅助功能」权限，不支持。
    let media = matches!(
        hotkey.key,
        Code::MediaPlayPause
            | Code::MediaTrackNext
            | Code::MediaTrackPrevious
            | Code::MediaFastForward
            | Code::MediaRewind
            | Code::MediaStop
    );
    (hotkey.mods.intersects(strong) && !media).then_some(hotkey)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_combination_is_valid() {
        let hotkey = parse(DEFAULT).unwrap();
        assert_eq!(hotkey.key, Code::KeyN);
    }

    /// 几个线程同时初始化系统的快捷键模块会崩，测试里的面板都不设快捷键，靠这条避开。
    #[test]
    fn the_system_is_left_alone_until_a_hotkey_is_set() {
        let mut hotkey = Hotkey::new(|| {});
        hotkey.set(None);
        assert_eq!(hotkey.status(), Status::Off);
        hotkey.set(Some("KeyN"));
        assert_eq!(hotkey.status(), Status::Invalid);
        assert!(hotkey.manager.is_none());
    }

    #[test]
    fn combinations_that_would_break_typing_are_refused() {
        for keys in ["", "KeyN", "shift+KeyN", "ctrl+", "ctrl+alt", "随便"] {
            assert!(parse(keys).is_none(), "{keys}");
        }
        assert!(parse("ctrl+MediaPlayPause").is_none());
        assert!(parse("cmd+shift+Space").is_some());
    }
}
