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
- Settings and Help have no net: it takes a control scrolled out of view for a lost one and would steal the keyboard from
  the field being typed in.

## Next
- Build, run, show red on the old code, clippy, one reviewer.
