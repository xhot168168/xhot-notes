# Changelog

[简体中文](./CHANGELOG.md) | English

## 0.1.5 · 2026-12-28

- AI assistants can save files too. Ask one to save a plan or an image to your notes: Markdown files become notes and open, and images, PDFs and other files go on the shelf in the notch. If you already installed the skill, copy the prompt from settings and send it again.

## 0.1.4 · 2026-12-28

- AI assistants can take notes for you. Copy the prompt from settings and send it to Claude Code, Codex or another assistant. After that, say “note this down” and it is saved to XHot Notes. They can also find and edit existing notes.
- Notes saved by an assistant open as the first tab. If you are typing in the panel, the tab moves to the front without switching to it.
- Fixed “Saved” appearing to the left of XHot when files are on the shelf. It now rises above XHot unless a message is there.

## 0.1.3 · 2026-12-28

- Opening and closing now look like minimizing to the Dock on a Mac: the panel pours out of the notch and is drawn back in, and the notch gives a small bounce.
- macOS: fixed not being able to switch to a Chinese input method, so only letters could be typed.
- macOS: fixed the panel covering the input method’s candidate bar.
- Fixed the panel shrinking for a moment before opening when you click the notch.
- The caret keeps blinking while you edit.
- In Settings, the highlight slides to the option you pick, and switches have a slight bounce.
- Added a link button to the bottom bar, and the inline code icon is now `</>`.

## 0.1.2 · 2026-12-28

- macOS: fixed typing not reaching the note after you click into it, most noticeably with a Chinese input method.

## 0.1.1 · 2026-12-28

- When set to open on hover, the panel now grows straight out of the notch, without widening first or showing XHot and the title.
- macOS: fixed the notch sometimes shrinking for a moment when clicked before opening.
- “Saved” has a lighter animation: it appears at once, then drifts up and fades out.
- The message after deleting a note now has a countdown bar showing how long you can still undo. It pauses while the pointer is on the message.

## 0.1.0 · 2026-12-27

First release.

- Open the panel by hovering over the notch, clicking it or pressing a shortcut, and move away to close it. On screens without a notch the app draws one, which you can turn off.
- The notch shows the current note’s title when the pointer reaches it, and the title drops onto its tab as the panel opens.
- Every note is an `.md` file and saves itself. Changes made in other apps are picked up, and if both sides change at once, both versions are kept.
- Markdown is styled as you type, and ending a sum with `=` shows the result.
- Drag tabs to reorder them or drag one out to get an `.md` file. Rename, copy or delete notes, and undo a deletion.
- Drop files on the notch and drag them out when you need them.
- Search all notes, Chinese and English, light and dark, 8 theme colors, three panel sizes, and start at login.
