# leftovers-d (branch claude/leftovers-d -> PR into claude/compassionate-pascal-pod8ux)
## Done
- Item 1: symbols.slint kind row is one Tab stop (kinds-scope: Left/Right wrap, Home/End, selection follows focus, ring on the chosen tab). panel.slint `cycle-tab` (Ctrl+Tab and the tab strip's arrows) now walks the tabs in drawn order, Recent included (it was left out); the Recent/Symbols/Colours ClockTabs draw the focus ring while the strip holds the keyboard. Tests: panel_window.rs `tab_reaches_the_tab_strip_...`, `tab_reaches_the_symbols_kind_row_...` (pass). Recent itself is not in that test (the rig has history off).
- Item 2: test `the_recent_section_keeps_its_scroll_position_when_a_copy_arrives` (main_window.rs) PASSES on the unchanged code -> no fix, test kept as a guard.
- Item 3: assessed, no change. Picker is its own top-level window (not a Slint popup); Chooser caps at 8 rows and scrolls, the colour menu has 7 formats (snipdeck-colour Format::ALL), so `menu-h` is exact and the window grows by (menu-top + menu-h - main height) and the host re-places it (picker_binding.rs ~121). Capping to fewer rows would hide formats to save a few dozen px; the only real alternative is a separate popup window. Not measured on a running app (heights from layout code).
## Next
- fmt, codemap, gate, reviewer subagent, PR.
## Blocked
- none
