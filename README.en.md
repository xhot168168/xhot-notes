<p align="center"><a href="./README.md">简体中文</a> | English</p>

<p align="center">
  <img src="./assets/readme/hero-en.svg" width="100%" alt="XHot Notes: notes that live in your screen’s notch. In the animation, the pointer moves to the top of a laptop screen and the notch opens into a dark notes panel, then folds back when the pointer leaves.">
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#how-to-use">How to use</a> ·
  <a href="#changelog">Changelog</a> ·
  <a href="#sponsor">Sponsor</a>
</p>

XHot Notes is a note-taking app that lives in your screen’s notch, for macOS and Windows. When you want to jot something down, move the pointer to the top of the screen and the notch opens into a notes panel. Click anywhere else when you’re done and it folds away, so you can carry on without switching windows.

It works on screens without a notch too: XHot Notes draws one at the top center. If you’d rather not see it, turn it off in settings. The middle of the top edge will still open the panel.

<p align="center">
  <img src="./assets/readme/features-en.svg" width="100%" alt="Screenshots of three features: drop files on the notch and drag them out later; search titles and text together; choose from 8 theme colors in light and dark.">
</p>

## Download

The current version is 0.1.3. Click a button to download:

<p align="center">
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.3/xhot-notes-0.1.3-macos-apple-silicon.dmg"><img src="./assets/readme/download-macos-apple-silicon-en.svg" width="32%" alt="Download for macOS, Apple silicon"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.3/xhot-notes-0.1.3-macos-intel.dmg"><img src="./assets/readme/download-macos-intel-en.svg" width="32%" alt="Download for macOS, Intel"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.3/xhot-notes-0.1.3-windows-x64-setup.exe"><img src="./assets/readme/download-windows-en.svg" width="32%" alt="Download for Windows, 64-bit"></a>
</p>

Requires macOS 12 or Windows 10, or later. Not sure which chip your Mac has? Open the Apple menu in the top-left corner and choose “About This Mac”.

If it won’t open the first time, click “Open Anyway” in “System Settings → Privacy & Security” on macOS, or “More info → Run anyway” on Windows.

XHot Notes has no regular window and doesn’t appear in the Dock or taskbar. To open the panel, move the pointer to the notch, or click the little flame in the menu bar or system tray.

## How to use

**Open and close.** Rest the pointer on the notch and the panel opens. If you only wanted a look, move away and it closes. Once you click into it and start writing, it stays open until you click somewhere else or press <kbd>Esc</kbd>. There is also a shortcut: <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>N</kbd> on macOS, <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>N</kbd> on Windows.

**Write.** The editor supports common Markdown and shows headings, to-dos and bold text as you type. End a sum with `=` and the result appears after it. Notes save themselves half a second after you stop typing.

**Switch and organize.** Each open note is a tab at the top. Click a tab to switch, or swipe left and right on a trackpad. Closing a tab doesn’t delete the note; you can still find it in “All notes”. Right-click a tab to rename, copy or delete it, and undo right away if you deleted the wrong one.

**Share.** Drag a tab into a chat window or a folder to get the note as an `.md` file. Your original note stays as it is.

**Keep files handy.** Drop files on the notch and they stay in the panel until you drag them out. XHot Notes only remembers where they are, and never copies or moves the originals.

## Where notes are stored

Every note is a plain `.md` file, kept in an `XHot Notes` folder inside Documents by default. You can choose another folder in settings.

If you edit these files in another app, XHot Notes picks up the changes. If the same note changes in both places at once, both versions are kept.

XHot Notes never goes online and collects no data.

## Changelog

**0.1.3** (2026-12-28)

Fixed switching to a Chinese input method and the candidate bar being covered on macOS. New opening and closing animation, and a link button in the bottom bar.

**0.1.2** (2026-12-28)

Fixed typing not reaching the note on macOS.

**0.1.1** (2026-12-28)

On hover, the panel now grows straight out of the notch. The message after deleting a note has a countdown bar showing how long you can still undo.

**0.1.0** (2026-12-27)

The first release, with the notch panel, Markdown editing, tabs, a file shelf and full-text search, in Chinese and English.

See the [changelog](./CHANGELOG.en.md) for all versions.

## Sponsor

XHot Notes is free and open source, with no ads.

If it has helped you hold on to a thought you might have lost, you’re welcome to add some fuel to XHot’s fire. Every bit goes toward making it better. Starring the repo or telling a friend helps too.

<p align="center">
  <img src="./assets/readme/sponsor-wechat.png" width="300" alt="WeChat sponsor code, payable to OK XHot. Scan it with WeChat.">
</p>

<p align="center">Scan with WeChat. Thank you, the flame will burn a little brighter 🔥.</p>

## Run from source

Install [Rust](https://rustup.rs) first. You’ll also need Xcode on macOS, or the Visual Studio Build Tools and Windows SDK on Windows.

```bash
cargo run --release
```

## License

The code is licensed under [MIT](./LICENSE). The XHot character and icons are [not covered by that license](./assets/brand/LICENSE.md), so please replace them with your own if you publish your own version.
