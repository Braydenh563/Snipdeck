# blind3 coordinator (blind user test 3)

Branch `claude/blind3` off `claude/compassionate-pascal-pod8ux` (731a60f). No code changes.

## Done
- Harness installed in the container (/opt/blind: driver, a11y dumper, brief from `blind1/harness-*`).

## Next
- Build the app with the uncommitted FakeSystemLook env patch (worktree outside the repo).
- Run P1-P7, collect reports into `.claude/audit/blind3/`.
- Coordinator pass: every blind-2 finding fixed / not fixed / regressed; confirm new findings.
- Write `.claude/audit/blind3.md`, PR into the base, report to the hub.

## Blocked
- nothing

## Coordinator notes so far (blind-2 fix check, verified in the running app)
- Fixed: H1 (toast names the item after a template paste), H2 (pending tag saved, Add tag button, tags in a11y desc), H4 fill half (356 px, both "This field is required" visible), H5 (default theme), H6 (hint "Enter adds a line. Ctrl+Enter saves." once two lines), H9 (icon buttons; Tag popup keeps focus, Escape closes, Ctrl+Z works), H13 (Move to Trash in view; Help submenu scrolls with a chevron), M3 (Escape x1; no count for empty query; Enter-creates now announced in the footer), M5 (Tips in Help), M9 (Code kind), M11 (Escape closes Settings, focus in search), H3 first half (text size reaches the Panel live).
- Not fixed: H8 (focus still on `list box "Item list"`), M8 ("sum": ∑ is result 20 of 26; "less": no ≤), H3 second half (Panel stays 320 px; at 150 % "Keep Panel open" and the "New" label are dropped), L10 (Fill dialog at 180,2).
- New: quick-add box kind labels cut to "T…", "…", "Templ…", "C…", "Sensit" (coord-quickbox.png).
- To check after tester reports: H4 editor at 225 %, H7, H10, H11, H12, M1, M2, M4, M6, M7, M10, M12-M20, L1-L15.
- Testers P1-P3 running (sonnet); then P4, P5, P7; then P6 on a copy of P5's library.
