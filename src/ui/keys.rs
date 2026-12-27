//! 组合键：录下来的按键转成 [`crate::notch::hotkey`] 的写法，再写成给人看的样子。

use gpui::Keystroke;

/// 带 Shift 时系统报的是上面的符号，按美式键盘找回原来的键。
const SHIFTED: &str = "!@#$%^&*()_+{}|:\"<>?~";
const PLAIN: &str = "1234567890-=[]\\;',./`";

/// 录到的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recorded {
    /// 如 `ctrl+alt+KeyN`。
    Keys(String),
    /// 没带 Ctrl、Alt 或 Cmd：注册了会让这个键在所有程序里都打不出来。
    Weak,
    /// 只按着修饰键，或者是不支持的键。
    Nothing,
}

pub fn record(stroke: &Keystroke) -> Recorded {
    let mut shift = stroke.modifiers.shift;
    let Some(code) = code(&stroke.key, &mut shift) else {
        return Recorded::Nothing;
    };
    let held = &stroke.modifiers;
    if !(held.control || held.alt || held.platform) {
        return Recorded::Weak;
    }
    let mut keys = String::new();
    for (on, name) in [
        (held.control, "ctrl+"),
        (held.alt, "alt+"),
        (shift, "shift+"),
        (held.platform, "cmd+"),
    ] {
        if on {
            keys += name;
        }
    }
    Recorded::Keys(keys + &code)
}

/// GPUI 的键名对应的物理键名。
fn code(key: &str, shift: &mut bool) -> Option<String> {
    let mut chars = key.chars();
    if let (Some(mut c), None) = (chars.next(), chars.next()) {
        if let Some(at) = SHIFTED.chars().position(|shifted| shifted == c) {
            *shift = true;
            c = PLAIN.chars().nth(at)?;
        }
        let name = match c {
            'a'..='z' | 'A'..='Z' => return Some(format!("Key{}", c.to_ascii_uppercase())),
            '0'..='9' => return Some(format!("Digit{c}")),
            '-' => "Minus",
            '=' => "Equal",
            '[' => "BracketLeft",
            ']' => "BracketRight",
            '\\' => "Backslash",
            ';' => "Semicolon",
            '\'' => "Quote",
            ',' => "Comma",
            '.' => "Period",
            '/' => "Slash",
            '`' => "Backquote",
            _ => return None,
        };
        return Some(name.into());
    }
    let name = match key {
        "space" => "Space",
        "enter" => "Enter",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "delete" => "Delete",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        _ => {
            let number: u8 = key.strip_prefix('f')?.parse().ok()?;
            return (1..=20).contains(&number).then(|| format!("F{number}"));
        }
    };
    Some(name.into())
}

/// 给人看的写法：macOS 用符号，其他系统用文字。
pub fn label(keys: &str) -> String {
    let mut parts: Vec<&str> = keys.split('+').collect();
    let code = parts.pop().unwrap_or_default();
    let mac = cfg!(target_os = "macos");
    let mut text = String::new();
    for part in parts {
        text += match (part, mac) {
            ("ctrl", true) => "⌃",
            ("alt", true) => "⌥",
            ("shift", true) => "⇧",
            ("cmd", true) => "⌘",
            ("ctrl", false) => "Ctrl+",
            ("alt", false) => "Alt+",
            ("shift", false) => "Shift+",
            ("cmd", false) => "Win+",
            _ => "",
        };
    }
    let name = match code {
        "Minus" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backslash" => "\\",
        "Semicolon" => ";",
        "Quote" => "'",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Backquote" => "`",
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        _ => code
            .strip_prefix("Key")
            .or_else(|| code.strip_prefix("Digit"))
            .unwrap_or(code),
    };
    text + name
}

/// 界面里固定的快捷键，写在悬停说明里。`shift` 之外总带着主修饰键。
pub fn hint(name: &str, shift: bool, key: &str) -> String {
    let held = match (cfg!(target_os = "macos"), shift) {
        (true, true) => "⇧⌘",
        (true, false) => "⌘",
        (false, true) => "Ctrl+Shift+",
        (false, false) => "Ctrl+",
    };
    format!("{name}  {held}{key}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorded(stroke: &'static str) -> Recorded {
        record(&Keystroke::parse(stroke).unwrap())
    }

    fn keys(keys: &str) -> Recorded {
        Recorded::Keys(keys.into())
    }

    #[test]
    fn strokes_become_hotkeys_the_system_understands() {
        assert_eq!(recorded("ctrl-alt-n"), keys("ctrl+alt+KeyN"));
        assert_eq!(recorded("cmd-shift-space"), keys("shift+cmd+Space"));
        assert_eq!(recorded("ctrl-!"), keys("ctrl+shift+Digit1"));
        assert_eq!(recorded("alt-f5"), keys("alt+F5"));
        for stroke in ["ctrl-alt-n", "ctrl-!", "alt-f5", "ctrl-pageup", "alt-["] {
            let Recorded::Keys(keys) = recorded(stroke) else {
                panic!("{stroke}");
            };
            let parsed: Result<global_hotkey::hotkey::HotKey, _> = keys.parse();
            assert!(parsed.is_ok(), "{keys}");
        }
    }

    #[test]
    fn plain_keys_and_lone_modifiers_are_not_enough() {
        assert_eq!(recorded("n"), Recorded::Weak);
        assert_eq!(recorded("shift-n"), Recorded::Weak);
        assert_eq!(recorded("cmd"), Recorded::Nothing);
    }

    #[test]
    fn labels_look_native() {
        let label = label("ctrl+alt+KeyN");
        if cfg!(target_os = "macos") {
            assert_eq!(label, "⌃⌥N");
        } else {
            assert_eq!(label, "Ctrl+Alt+N");
        }
    }
}
