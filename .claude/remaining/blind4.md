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

## Update 2 (coordinator re-checks)
- recent 4 REPRODUCED: Styles "Text to restyle" holds two lines; click "Email replies" tab, back to Symbols: field empty (coord-styles-text-lost.png).
- recent 5 measured (unoptimized build): 36,040 chars selected, 10 x Shift+Left = 441 CPU ticks (4.4 s) vs 118 ticks for a 10-char text; idle 12 ticks / 6 s. Paste itself 3.3 s CPU.
- recent 10: could not test (Recent stays 0; no clipboard capture in the harness).
- bindings 7: German applied at once in Main, Panel, footer. Left in English: Undo/Redo descriptions "Nothing to undo" / "Nothing to redo" (buttons named "Rückgängig"/"Wiederholen"); style names "Bold", "Italic", "Script", "Fraktur".
- main-19 open: "Ctrl+K", "Ctrl+B", "Ctrl+F", "Ctrl+Tab" in German names (Space is "Leertaste", Esc "Esc").
- M14 HC: three selected rows all (26,235,255); cursor row and plain row have the same 1 px white border; a11y focus = list box. coord-hc-focus-vs-selected.png.
- NEW: first run at 225 % scale: Welcome [1,20 1260x1175] opens behind Main [1,20 1918x1175]; Main is ACTIVE, focus in "Item list" (2 of 2 runs; at 100 % Welcome is active, focus on Next). coord-225-welcome-behind-main.png. May be X11 stacking.
- Low 6 open: at 225 % "Also keep what I copy?" panel [55,940 1125x184] runs under the button bar (Next at y=1078); focus starts on Next. coord-225-welcome-question-cut.png.
- Low 1 open: Panel header shows "Def…" (label 40 px in a 76 px button) coord-panel-header-default.png.
- Low 8 fixed: Code kind is monospace in the quick box; buttons move 1 px; kind labels whole (coord-quickbox-text-vs-code.png).
- Seen, to confirm with testers: quick-box Kind radios and Sensitive toggle are not `focusable`; combo boxes expose no value; Panel right-click does not move the selection mark; Settings "Language" row sits half under the window bottom on open.

## Update 3 (coordinator verification of tester findings)
- Verified (P1): All lists pick does not reveal the picked tab (crop coord-tabstrip-pick-not-revealed); pinned Panel: click card 4 then Delete trashed card 1.
- Verified (P3): Return on focused "Make it a template" saves as Code; "Paste as…" submenu opens on row 3 "lowercase", Escape closes whole menu; sidebar cursor ring on Trash while tree says focus Navigation / selected All items; Code "Tab indents…" hint not in tree.
- Verified (P2): wizard Help buttons dead; Escape steps back; Trash opens with no row, first Down marks row 2; Code items read "Text" in Trash; Colours typed value prepended "#ff8800#2870d4"; Settings search "language" finds nothing after switching language.
- Not reproduced: duplicate toast cut in Panel ("Duplicated" whole); sidebar click focusing splitter (only once, after a Tab walk).
- Next: P2 #3,#5,#6,#10,#15,#16; P1 rest; P3 rest; P4 and P2 session 2 reports; write blind4.md.

## Update 4
- done: all four testers in; report `.claude/audit/blind4.md` (0 critical, 4 high, 12 medium, 16 low); gate ok.
- next: PR, hub message. blocked: none.
