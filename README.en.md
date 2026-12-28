<p align="center"><a href="./README.md">简体中文</a> | English</p>

<p align="center">
  <img src="./assets/readme/hero-en.svg" width="100%" alt="XHot Notes: notes that live in your screen’s notch. In the animation, an AI assistant is told “Note this down: Friday trip” and replies that it is saved to XHot Notes. The pointer moves to the top of the screen and the notch opens into a notes panel with the new note in the first tab. A sum is typed, a task is ticked off, and the tab is dragged into a chat with a friend, which sends the note as a file. A click elsewhere closes the panel.">
</p>

<p align="center">
  <a href="#let-your-ai-assistant-take-notes">AI assistants</a> ·
  <a href="#download">Download</a> ·
  <a href="#how-to-use">How to use</a> ·
  <a href="./CHANGELOG.en.md">Changelog</a>
</p>

Move the pointer to the top of your screen and the notch opens into a notes panel. Click anywhere else when you’re done and it closes. Works on macOS and Windows, with or without a notch.

## Let your AI assistant take notes

Tell Claude Code, Codex or another AI assistant to “note this down”. It saves the note to XHot Notes and opens it as the first tab.

| You say | Your assistant |
| --- | --- |
| “Note this down: review at 3 pm tomorrow” | Creates a note |
| “Save what we just decided to my notes” | Saves the decision from your conversation |
| “Save the plan and this image to my notes” | Saves the plan as a note and puts the image on the shelf in the notch |
| “Add bread to my shopping list note” | Adds it to that note |
| “What’s the budget in my notes?” | Finds the note and tells you |

To set it up, open settings in XHot Notes, click “Copy prompt” next to “AI assistants”, and send it to your assistant. It installs the rest itself. Anything it reads in your notes goes to the AI service behind it.

<p align="center">
  <img src="./assets/readme/features-en.svg" width="100%" alt="Screenshots of three features: drop files on the notch and drag them out later; search titles and text together; choose from 8 theme colors in light and dark.">
</p>

<h2 id="download">Download v0.1.5</h2>

<p align="center">
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.5/xhot-notes-0.1.5-macos-apple-silicon.dmg"><img src="./assets/readme/download-macos-apple-silicon-en.svg" width="32%" alt="Download for macOS, Apple silicon"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.5/xhot-notes-0.1.5-macos-intel.dmg"><img src="./assets/readme/download-macos-intel-en.svg" width="32%" alt="Download for macOS, Intel"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.5/xhot-notes-0.1.5-windows-x64-setup.exe"><img src="./assets/readme/download-windows-en.svg" width="32%" alt="Download for Windows, 64-bit"></a>
</p>

Requires macOS 12 or Windows 10 and later. To check which chip your Mac has, open the Apple menu and choose “About This Mac”.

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

## Run from source

Install [Rust](https://rustup.rs) first. You’ll also need Xcode on macOS, or the Visual Studio Build Tools and Windows SDK on Windows.

```bash
cargo run --release
```

## License

The code is licensed under [MIT](./LICENSE). The XHot character and icons are [not covered](./assets/brand/LICENSE.md), so please replace them in your own version.
