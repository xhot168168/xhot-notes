<p align="center"><a href="./README.md">简体中文</a> | English</p>

<p align="center">
  <img src="./assets/readme/hero-en.svg" width="100%" alt="XHot Notes: notes that live in your screen’s notch. Jot it down, get back to it. In the animation, the pointer moves to the top of the screen and the notch opens into a notes panel. A sum is typed, a task is ticked off, and a click elsewhere sends the panel back into the notch.">
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#how-to-use">How to use</a> ·
  <a href="./CHANGELOG.en.md">Changelog</a> ·
  <a href="#sponsor">Sponsor</a>
</p>

Move the pointer to the top of your screen and the notch opens into a notes panel. Click anywhere else when you’re done and it closes. Works on macOS and Windows, with or without a notch.

<p align="center">
  <img src="./assets/readme/features-en.svg" width="100%" alt="Screenshots of three features: drop files on the notch and drag them out later; search titles and text together; choose from 8 theme colors in light and dark.">
</p>

## Download

<p align="center">
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.3/xhot-notes-0.1.3-macos-apple-silicon.dmg"><img src="./assets/readme/download-macos-apple-silicon-en.svg" width="32%" alt="Download for macOS, Apple silicon"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.3/xhot-notes-0.1.3-macos-intel.dmg"><img src="./assets/readme/download-macos-intel-en.svg" width="32%" alt="Download for macOS, Intel"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.3/xhot-notes-0.1.3-windows-x64-setup.exe"><img src="./assets/readme/download-windows-en.svg" width="32%" alt="Download for Windows, 64-bit"></a>
</p>

Version 0.1.3, for macOS 12 or Windows 10 and later. To check which chip your Mac has, open the Apple menu and choose “About This Mac”.

If it won’t open the first time, click “Open Anyway” in “System Settings → Privacy & Security” on macOS, or “More info → Run anyway” on Windows.

## How to use

| | |
| --- | --- |
| **Open** | Rest the pointer on the notch, or click the little flame in the menu bar or system tray. The shortcut is <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>N</kbd>, or <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>N</kbd> on Windows |
| **Close** | Move the pointer away. Once you’ve clicked into the panel, click elsewhere or press <kbd>Esc</kbd> |
| **Write** | Common Markdown works, and notes save themselves. End a sum with `=` to see the result |
| **Switch** | Click a tab, or swipe left and right on a trackpad. Closed notes are still in “All notes” |
| **Share** | Drag a tab into a chat window or folder to get an `.md` file |
| **Hold files** | Drop files on the notch and drag them out when you need them. The originals stay where they are |

Notes are plain `.md` files in an `XHot Notes` folder inside Documents. You can choose another folder in settings. XHot Notes never goes online and collects no data.

## Sponsor

XHot Notes is free and open source, with no ads. If you like it, you’re welcome to add some fuel to XHot’s fire, or star the repo.

<p align="center">
  <img src="./assets/readme/sponsor-wechat.png" width="300" alt="WeChat sponsor code, payable to OK XHot. Scan it with WeChat.">
</p>

## Run from source

Install [Rust](https://rustup.rs) first. You’ll also need Xcode on macOS, or the Visual Studio Build Tools and Windows SDK on Windows.

```bash
cargo run --release
```

## License

The code is licensed under [MIT](./LICENSE). The XHot character and icons are [not covered](./assets/brand/LICENSE.md), so please replace them in your own version.
