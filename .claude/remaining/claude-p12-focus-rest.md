# claude/p12-focus-rest

Audit 7, I7-2: the places `claude-p9b-focus.md` lists as not fixed. Base: claude/p9b-focus 35959654.

## Done (code and tests written)
- Settings: program lists (next row, else previous, else the field), other paste key, backup folder default, Cancel of a
  backup row, Lock now / Unlock…, offered shortcut, message Undo and Dismiss. Welcome window: offered shortcut.
- Help: fix button (to "Check again"), message Undo and Dismiss. Manage boards: message Dismiss.
- Item editor: Remove formatting, find bar close, tag chips (next, previous, "Choose tags").
- Panel: Styles find bar, Clear list, row Undo, "Clear search" of the empty list, contrast fix.
- Main: "Clear filter" and "Show all" of the empty list.
- The app updates program rows, tag chips and Help checks in place (`refreshed_model`).

## Left to the window's safety net (`layout::keep_keyboard`), on purpose
- Main and Panel empty-list actions that may change nothing: Save from clipboard, Create "…", Unlock.
- Settings and Help use the same net as the other windows (`keep_keyboard_soon`): it leaves a control that is only
  scrolled out of view alone.

## After the review
- A held key presses a button, chip or message button once (`event.repeat`), so the control it hands the keyboard to is
  not pressed too.
- Help keeps the old findings on screen while the checks run again, so the Fix button holds the keyboard until then.
- Main: a click on empty space no longer leaves the arrows and Delete dead. A message takes the keyboard only on F6.

- Panel: the same click there, but only while the Panel has the keyboard: it never takes it from another app.
- Merged: claude/p9b-focus 99a776f6.

## Open
- From the merged branch: a group rename scrolled out of view takes the keyboard back when its header is scrolled in
  again, also from the "+ New item" box (group-header.slint `init`, `resume`).
- From the merged branch: the keyboard is lost when a message ends under "Delete for good?" (its test is ignored).
- Not run: the new tests against the old code, the full gate, Windows, Narrator, a real keyboard's repeat.
