# Changelog

[简体中文](./CHANGELOG.md) | English

## 0.1.1 · Unreleased

- When set to open on hover, the panel now grows straight out of the notch, without widening first or showing XHot and the title.
- When set to open on click, hovering shows XHot and the title without widening the notch. A real notch hides its middle, so it grows one row downward instead.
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
