# After 1.0

Known and left out of 1.0 on purpose. None of them loses saved data in ordinary use. File and line numbers are those of 2026-12-22.

## Bigger

- Floating lists (a list tab in a window of its own): in SPEC, never built.
- Copying text out of pictures (OCR), with nothing for the user to download.
- Sensitive text being typed at a lock is held in memory only; quitting asks first. Keeping it encrypted on disk is the next step.
- A list restored from the Trash comes back without its groups.
- Two lists (or boards) of one name in one place become one list on a restore into an empty library; every item is kept (audit 7, D7-2).
- Undo of moving and nesting groups: the rework is on `claude/group-undo-rework-after-1.0` (failed its fourth review).
- Replace a word or set a colour across many items at once.

## Owner's call

- A picture marked Sensitive is shown in its own editor while the library is unlocked.
- The name "Recent" (kept for 1.0, with a line that explains it).

## Small

- Item marked Sensitive, then deleted for good: an older backup brings it back plain.
- A plain draft of an item that was just made Sensitive stays plain until it is saved.
- The Undo of an add keeps that item's draft until the next clean-up (`editor_ctl.rs`).
- A missing-file time written while the PC clock was wrong is believed later (`editor_ctl.rs:862`).
- Drags: the line of a dragged group header is not always where the group lands (`group_ctl.rs`); a drop in the gap between two groups in the Panel shows no line; the line can be cut off at the very edge until the list scrolls on.
- Escape is used up once when a dragged row scrolled out of the list and was let go where nothing takes it.
- Renaming a group in the Panel, scrolling it away and back takes the keyboard again.
- The Main window's message going away under "Delete for good?" leaves nothing focused.
- The lists menu does not scroll the current list into view again when the window is resized while it is open.
- In Main, nothing but the closed lock says that the library is locked.
- A template with a title does not start with the keyboard in its first question.
- Three review lows of #270 and #279: `editor_ctl.rs:731`, `editor_ctl.rs:878`, `settings_ctl.rs:634`.
- A tag name typed but not entered while a slow picture is being saved is dropped when the save finishes.
