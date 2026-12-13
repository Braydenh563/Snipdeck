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

## Update 2 (P2 done 22:14; coordinator verification of P2, slot 9)
- More blind4 re-checks: M2 light OPEN (selected (235,233,231) = hover, page (251,250,247), bar (4,132,132)); L3 OPEN (Panel: Rename, Colour, Sensitive, Pin, Add to paste stack; Main: Move up/down); L7, L8, L11 fixed; L9 OPEN ("#ff8800#2870d4").
- P2 verified: first run Main active over Welcome (100 %); Code kind one-line Enter saves (`"Add item" desc="Add (Enter)"`, row "aa" desc Code); "New palette…" makes "New palette 1" with no name asked; palette strip `unknown "" [44,492 320x32]`, no count; export toast "Copied"; stack Clear: bar gone, no toast; backup delete: two-step, then "no focused element exposed", no toast, next Tab = Search settings; spin 99 -> value 9.0 desc "Highest: 60"; custom date pattern shows "%Y-%m-%d" with no example (coord-custom-date-no-preview.png); 35 KB note label [1125,456 516x48] under the button bar (Cancel y=477) (coord-longtext-note-hidden.png).
- P2 NOT reproduced: Colours tab leaving the tree after a paste (still `page tab "Colours" {selected}`); focus loss after Ctrl+S in Colour entry.
- P1, P3 running; P4 to start when one ends.

## Update 3 (22:30) - P1 findings verified by coordinator (slot 9)
- Quick box (sample, Panel Ctrl+N, 2 lines, Tab x5 to Cancel, Enter): draft gone, no toast; reopen = empty. VERIFIED. Placeholder cut (crop /opt/blind/run/9/shots/qb-crop.png, not yet looked at).
- Ctrl+K "stack" -> only "Paste next item, 1 of 1"; "clear" -> "No commands match"; "palette" -> Colours/Open Picker (fuzzy), no palette command. VERIFIED.
- Styles "Format: italic/bold italic/underline/strike" rows show plain "Thank you all"; tooltip explains "Formatted (keeps the app's font): real formatting for Word, OneNote and Outlook". crop coord-format-rows-plain.png. VERIFIED (low).
- Main sidebar list menu opened with Menu key: first row "Edit list…" [646,464 172x32] fill (235,233,231) on (251,250,247), NO ring; after Down a 2 px (40,112,212) ring appears. VERIFIED (low, partial).
- Fill in template window at [0,844 440x356] (screen bottom-left) when Panel at [44,360]. VERIFIED.
- Wizard (fresh --wipe): Tab order Next, Skip, radio, Next (Back absent on step 1). Radio "No" [958,813 244x24] focus ring: (40,112,212) at y=807-808 only, none at sides/bottom. crop coord-wizard-radio-ring.png. VERIFIED.
- First-run stacking: this run Welcome was ACTIVE (Main at 2,40, Panel at 1420,360). So Main-over-Welcome is a race: 1 of 2 coordinator runs, 2 of 2 P2.
- Settings Escape with search typed: first Escape clears search, second closes. P1 item 15 NOT reproduced (leave out). 
- "Back up now": toast "Backed up" in Main [420,660 133x40] and Panel [1432,732 296x40], none in Settings [1110,40 640x760]. VERIFIED.
- Restore… then Cancel: "no focused element exposed"; Escape does not close Settings; Tab -> "Search settings". VERIFIED.
- Stack Clear by keyboard: bar gone, no toast, no focused element; Down nothing; Tab -> "Board: Work". VERIFIED.
- Manage boards [1500,40 420x1175] (bottom at 1215 > 1200 screen): opens with no focus; Tab skips disabled "Delete board Work" (desc "Snipdeck always keeps the default board"); Delete empty board "Clients": no question, focus lost, toast Undo [1739,1145 48x28] not reached in 16 Tabs; Ctrl+Z -> "Restored 1 item". VERIFIED.
- Main toast Undo IS reached by 1 Tab after Delete in Main list. L1: fresh Panel shows "Board: Default" [1428,388 83x32] whole. FIXED.

## Update 4 (22:55) - done
- P3, P4 reports copied; their findings verified (see blind5.md). Wrong-card delete (blind-4 H2) is timing dependent: only when the card click follows another click within ~0.3 s; now M14.
- Report written: .claude/audit/blind5.md (2 high, 14 medium, 17 low). Gate --changed: checks ok.
- Next: PR into claude/compassionate-pascal-pod8ux, message hub. Blocked: nothing.
