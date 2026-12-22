# claude/p9b-focus

## Done (tests first)
- Audit 6 rows 80, 81, 11, 21, 22, 82, 40, 73, 61-65, row 67 leftover.
- Audit 7 I1, I2; audit-A proofs: hidden ask bar Esc, Ctrl+Z with Caps Lock.
- Blind 7B M1 (Manage boards/lists), M2 (empty Tab stops); blind 7A H4 (folded New item box took the keyboard), M16, L2.
- Window-level net: Main, Panel, Picker give the keyboard back (`layout::keep_keyboard`).
- tests/focus_walk.rs.

## Next
- Toast expiring under "Delete for good?" drops focus (coordinator, low, unconfirmed): not tried, time box.
- Audit 7 I7-2 places not fixed: Settings (paste-rule remove, other paste key, Recent remove program, backup folder Use default,
  backup row Cancel, Lock now, offered shortcut, message Dismiss), Help (fix button, Dismiss), item editor (Remove formatting,
  tag chip Delete, find bar Esc), Panel Symbols Styles find bar Esc, Main action of the empty list, Panel (row Undo, frame Done,
  Clear list, action of the empty list), Colours (last saved colour, contrast fix), Boards/Lists toast Dismiss.
- Audit-A: change form hides a KeyRejected problem; Ctrl+Z after Tab indent does nothing; colours-large-text, picker,
  settings-large-text patches not run.
- Picker is not in the focus walk (out of scope).

## Unverified
- The real app (winit key net, hub routes (a)/(b)), Windows key repeat, Narrator, goldens.
