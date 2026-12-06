# blind4 coordinator (blind user test 4)
Branch `claude/blind4` off `claude/compassionate-pascal-pod8ux` (078657a). Report only, no code.
## Done
- Harness in /opt/blind (driver, a11y dumper, brief from `blind1/harness-*`); build worktree /opt/blind/src with the uncommitted FakeSystemLook env patch (SNIPDECK_TEST_HC, SNIPDECK_TEST_TEXT).
- Persona sheets: `.claude/audit/blind4/harness-personas.md` (P1 first-time, P2 keyboard-only, P3 screen reader, P4 low vision HC/225 %).
## Next
- Build, smoke-test driver, run P1-P3 then P4, verify every finding, re-check deferred items (M6, M11, M14; Lows 1,5,6,8,13,20,21,22; recent 4/5/10, bindings 7, main-19), write blind4.md, PR, hub message.
## Blocked
- nothing

## Update 1 (coordinator re-checks, slot 9, sample library, 100 %, light)
- Testers P1-P3 running on Fable (owner asked for Fable); P4 after one finishes.
- M6 REPRODUCED twice: Panel, 14 items, scrolled to end; hover-Edit on "Design spec" (y=648) / "Meeting follow-up" (y=586), Ctrl+Enter: list back at top ("Thanks" y=496), selection on row 1 (the row that was selected before; the edited row was never selected). coord-m6-after-save-top.png.
- M11: roles still `list box "Panel menu"` / `list item`; on key-open focus is the list box, first Down lands on "Commands…" (first enabled); Help/Window are now in-place expanders (Return opens, focus stays on Help, no expanded state exposed; Right/Left do nothing); Escape sends focus to `list box "Item list"`, not the "More" button.
- M14 light: selected fill (235,233,231) on page (251,250,247) = 1.16:1, hover fill identical; selected has a 2 px bar (4,132,132) = 4.34:1 on the page.
- Low 5 open ("+1 more" hides the 3rd pin at 320 px). Low 13 fixed here (Fill dialog [0,844 440x356], Panel [44,360 320x480]). Low 20 not cut at 100 % ("This text is already saved as … in Email replies." wraps whole). Low 21 open: Panel menu has Rename, Colour, Sensitive, Add to paste stack; Main has Move up/down; Panel right-click does not select the row, Main does. Low 22 not reproduced (3 tries, 0 ms gap, Main).
- Template paste toast names the right item on the first paste (blind-3 H1 looks fixed).
- To do: Low 1, 6, 8; recent 4/5/10; bindings 7; main-19; HC part of M14.
