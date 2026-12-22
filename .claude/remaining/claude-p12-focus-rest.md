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
- Settings and Help use the exact net `keep_keyboard_if_gone`: it acts only when the control no longer exists, never for
  one scrolled out of view.

## After the review
- A held key presses a button, chip or message button once (`event.repeat`), so the control it hands the keyboard to is
  not pressed too.
- Help keeps the old findings on screen while the checks run again, so the Fix button holds the keyboard until then.
- Main: a click on empty space no longer leaves the arrows and Delete dead. A message takes the keyboard only on F6.

## Next
- Build and run; show the new tests red without the fixes.
