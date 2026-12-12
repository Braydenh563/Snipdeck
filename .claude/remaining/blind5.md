# blind5 coordinator (blind user test 5)
Branch `claude/blind5` off `claude/compassionate-pascal-pod8ux` (dfa50fd). Report only, no code.
## Done
- Harness rebuilt in /opt/blind (driver, a11y dumper, brief from `blind1/harness-*`); build worktree /opt/blind/src with the uncommitted FakeSystemLook env patch (SNIPDECK_TEST_HC, SNIPDECK_TEST_TEXT); target /opt/blind/target.
- Persona sheets: `.claude/audit/blind5/harness-personas.md` (P1 keyboard-only, P2 screen reader, P3 HC/225 %, P4 first-time).
## Next
- Build, smoke-test, run P1+P2 then P3+P4 (Fable, 2 at once), verify every finding in slot 9, re-check blind4 H1-H4, M1-M12, L1-L16, write blind5.md, PR, hub message.
## Blocked
- nothing

## Update 1 (coordinator re-checks of blind4, slot 9)
- Build needed a 16 GB swapfile (snipdeck-ui OOM at 1 job without) and libxkbcommon-x11-0.
- P1 (keyboard) + P2 (screen reader) running on Fable; P3, P4 next.
- H1 FIXED: hover-Edit on "Design spec" [52,648], save: rows unchanged, edited row `selected`, focus Item list.
- H2 OPEN: Keep Panel open, click row 4 (200,750), Delete: row 1 "Thanks, received" gone; coord-h2-delete-wrong-card.png.
- H3 FIXED: All lists > Code: `page tab "Code" [198,424 46x32] {selected}`, ends before Scroll left (248).
- H4 mostly fixed: Tab order name, colour, icon, Cancel, Save, Delete board; toast "Deleted board “Personal”" + Undo in Manage boards [1586,1139]; no question (goes to Trash with Undo); focus after = "no focused element exposed".
- M1 item menu FIXED (row 1 focused, Right opens at row 1, Escape one level). More menu: Help/Window expand in place, no expanded state; Escape -> Item list not More.
- M2 HC Panel fixed (selected 2 px (26,235,255) border vs 1 px white). Light: selected fill now (208,227,254) on (251,250,247) = 1.24:1 + bar; hover not yet measured.
- M3 FIXED (Enter on Cancel cancels). M4 FIXED ("?" buttons gone from the wizard). M5 FIXED (text kept). M8 FIXED (desc on entry). M10 FIXED (Idioma row stays). L4 fixed, L5 open (Ctrl+B next to Leertaste). L6 fixed. L15 fixed (desc "High contrast (from Windows)", read only).
- M6 partly: Symbols kind row is a Tab stop now; Left from first list tab / Right from last still focus `page tab list "Lists"`; Symbols/Colours not in Tab or arrow order; a zero-size `list box "Symbols" [204,652 0x0]` takes focus before Search symbols.
- M7 OPEN: ring on Recent, tree focus = Navigation, selected = All items (coord-m7-nav-cursor.png).
- M9: wizard scrolls at 225 % now (radio scrolls into view on Tab). First run at 100 %: Main ACTIVE and drawn over Welcome (coord-firstrun-welcome-behind-main.png); at 225 % Welcome was active. X11 race?
- M11 OPEN: `combo box "Language" [1691,380 200x28] {focusable}` no value.
- M12 OPEN: Edit item 1260x1121 -> 945x855 after More options at 225 %.
- L12 at 225 %: `page tab "Characters" [472,429 180x72]` in a 639 px Panel.
- To do: L2, L3, L7-L11, L13, L14, L16, L1 on fresh.
