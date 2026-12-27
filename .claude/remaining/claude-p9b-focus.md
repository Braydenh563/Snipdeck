# claude/p9b-focus

## Done (tests first)
- Audit 6 rows 80, 81, 11, 21, 22, 82, 40, 73, 61-65, row 67 leftover.
- Audit 7 I1, I2; audit-A proofs: hidden ask bar Esc, Ctrl+Z with Caps Lock.
- Blind 7B M1 (Manage boards/lists), M2 (empty Tab stops); blind 7A H4 (folded New item box took the keyboard), M16, L2.
- Window-level net: Main, Panel, Picker give the keyboard back (`layout::keep_keyboard`).
- tests/focus_walk.rs.
- Re-review: a rename wheeled out of view keeps field and text (`reveal_focus`, `resume-rename`, Main and Panel); held Enter.

## Next
- Toast under "Delete for good?" (blind 7 P1): REPRODUCED, not fixed (time). F6 to the toast, then the palette's Delete for
  good, wait until the toast ends: no element has focus. With the keyboard on the list first it does not happen. Test:
  `focus_walk_a_message_that_ends_under_delete_for_good_leaves_the_keyboard_there` (ignored; remove the ignore to see it red).
- A second wheel tick or mouse move over a rename field that is out of view but not yet dropped still commits the name
  (Slint drops the focus on pointer input); not tried.
- Audit 7 I7-2 places not fixed: Settings (paste-rule remove, other paste key, Recent remove program, backup folder Use default,
  backup row Cancel, Lock now, offered shortcut, message Dismiss), Help (fix button, Dismiss), item editor (Remove formatting,
  tag chip Delete, find bar Esc), Panel Symbols Styles find bar Esc, Main action of the empty list, Panel (row Undo, frame Done,
  Clear list, action of the empty list), Colours (last saved colour, contrast fix), Boards/Lists toast Dismiss.
- Audit-A: Ctrl+Z after Tab indent does nothing; colours-large-text, picker, settings-large-text patches belong to
  claude/p12-focus-rest.
- Picker is not in the focus walk (out of scope).

## Unverified
- The real app (winit key net, hub routes (a)/(b)), Windows key repeat, Narrator, goldens.
