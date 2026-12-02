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

## Update 2
- P1, P2, P3 reports in (`blind3/tester-p1..3.md`); P4, P5, P7 running; P6 after P5.
- Verified since: H4 editor half NOT fixed (225 % scale: 1260x1103 -> 945x855 on "More options"); M20 fixed (dark disabled Undo 3.98:1, selected sidebar row filled blue); H5 fixed in HC too (coord-hc-search.png); M17 fixed (selected segment filled; Theme desc "High contrast (from Windows)", no segment shown selected); M2 fixed (Welcome active, focus on Next); L3 fixed (248/244 px); M4 fixed per P2 (typed 50 -> value 50.0); M1 not fixed.
- New, verified: on the Symbols tab, Tab from "Add list" lands on a hidden `list box "Item list" [960,632 0x0]`; Down, Return there pastes a hidden item and closes the Panel (P2 #3). Typo search tolerates a dropped letter ("invoce") but P1's "quarterley" found nothing.
- To verify from reports: P1 #3 (toast shows raw template text for untitled template), #8 (Tips art "Ctrl Alt V"), #11 (tab strip after restart); P2 #2 (Return paste: no toast), #6, #8; P3 #1, #2, #6, #8, #13.

## Update 3 (hub: testers must run on Fable)
- Sonnet tester runs stopped (P1-P3 had finished, P4/P5/P7 were cut); their output is scratch only
  (outside the repo) and is not used as tester findings. Coordinator verifications above are the
  coordinator's own and stand.
- Persona briefs now in `blind3/harness-personas.md`. Fable P1-P3 running; then P4, P5, P7; then P6
  on a copy of P5's library.

## Update 4
- Fable P1 report in. Verified from it: tab strip shows the wrong list after "All lists" (coord-tabs-wrong-list.png); first click on a card in a pinned Panel does not paste when another Snipdeck window was active (coord-first-click-no-paste.png; may be X11); default paste hides the Panel with no toast (screen all black); quick-box labels clipped.
- Note: the a11y tree lags one toast behind; judge toasts by screenshot.
- H11 fixed (button inserts {pickdate:Date}; {datetime:FORMAT} pastes "2026-12-01 23:31").
- Fable P2, P3, P4 running; then P5, P7; then P6.

## Update 5
- Fable P3 report copied (tester-p3.md, cited crops p3-*).
- P3 #1 pinned-paste "no toast" in HC: not reproduced (toast area [812,796 296x40] bright 0.3 s after click; coord-hc-pinned-toast.png). Unpinned no-toast confirmed.
- Running: Fable P2, P4, P5. Next: P7 when a slot frees; P6 after P5 on a copy of P5's data. Then blind3.md, PR, hub message.

## Update 6
- Fable P2 report copied. P7 launched (Fable). Running: P4, P5, P7. P6 after P5.
- CONFIRMED High: paste toast is one behind in a pinned Panel. First paste: no toast for 7.7 s (toast area mean 0.90 = page colour). Second paste shows the first item's name; Alt+2 showed "Pasted “Meeting follow-up” into Mail". Default and HC. coord-toast-one-behind.png. So blind-2 H1 is only partly fixed; P3 #1 is right in effect.

## Update 7
- P1-P5, P7 (Fable) reports in and copied. P6 running (slot 6, copy of P5's library).
- blind3.md drafted without P6. Next: add P6 (task row, findings, L8/L9/L11 status, totals), final counts, hub message.
- Verified since update 6: kind lost on More options (regression), code search not reproduced on a one-line item, L4 fixed, menus still list boxes, editor Escape = discard prompt (fine).

## Update 8
- Done: all seven Fable reports in, blind3.md complete (9 High, 20 Medium, 22 Low), PR #92 open.
- Next: hub message, remove build worktree, retro.
- Blocked: nothing.
