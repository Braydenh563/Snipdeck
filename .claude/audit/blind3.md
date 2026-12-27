# Blind user test 3 (2026-12-01)

Base: `claude/compassionate-pascal-pod8ux` at 731a60f (blind-2 fixes #78 to #87, leftovers #89,
symbol extras #90, long-text tools #88). Not in this build and not reported: PR #91 (fancy-text
converter on the Symbols "Styles" tab). Seven blind testers (no source, docs or earlier audits; only
a driver and the running app) each took one persona, the same P1 to P7 as blind test 2. The
coordinator then checked every blind-2 finding and the top new findings in the running app. No code
was changed.

## How it was run

- Same method as blind tests 1 and 2: the dev build on Linux under Xvfb + openbox, driven with
  xdotool, screenshots with ImageMagick, the accessibility tree read over AT-SPI. Driver, tree
  dumper and brief are the unchanged `blind1/harness-*` files. The per-persona task sheets are in
  `blind3/harness-personas.md`.
- Libraries: `--demo` (sample, in memory) and a fresh `--data-dir`. P6 ("back after a week") started
  on a copy of the library P5 left behind.
- High contrast and Windows "Text size": the same uncommitted local `FakeSystemLook` patch as before
  (two environment variables); not committed. 225 % scale was `SLINT_SCALE_FACTOR=2.25`.
- Build note: `snipdeck-ui` was OOM-killed even at one job; it built with a 16 GB swap file,
  `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`.
- Raw tester reports: `blind3/tester-p1.md` (first-time), `-p2` (keyboard + screen reader), `-p3`
  (low vision), `-p4` (power user), `-p5` (office worker), `-p6` (casual user returning), `-p7`
  (university student). Evidence crops: `blind3/pN-<name>.png` (a report names them without the
  `pN-` prefix; only cited crops were copied); `blind3/coord-*.png` are the coordinator's own.
- A first tester round ran on the wrong model tier and was stopped; none of its output is used here.

### Out of scope / not verifiable here (Windows only)

Global hotkeys, tray, real clipboard capture ("Save from clipboard" answers "Nothing to save. Copy
some text first."), the paste landing in the target app, file dialogs ("Choose folder…"), Explorer,
opening links ("User guide" and F1 do nothing useful), window placement next to the target, UIA /
Narrator (only AT-SPI was read; whether toasts and wizard steps are spoken is unknown), Windows' own
high-contrast palette, typed triggers, regional date formats.

Check on Windows before acting:

- **The Panel disappears after an unpinned paste and nothing says how to get it back** (P1, P2, P5
  had to restart). No tray or hotkey here; see H3 for the part that is not Windows-only.
- **First click on a Panel card does not paste when another Snipdeck window was active** (M5): may
  be X11 click-to-activate.
- Window sizes: the editor shrinking on "More options" at 225 % scale (M17), "Manage boards" and
  "Manage lists" 420x1175 px (M12), the Panel 639 px wide instead of 720 at 225 % scale (P3).
- "Fill in template" opens about 620 px from the Panel (L).

"Verified" means the coordinator reproduced it in the running app (or read it in the accessibility
tree). "Two testers" means two testers measured it independently and it was not re-run. "Tester
only" means one tester measured it. "Not reproduced" is said where the coordinator tried and saw
something else.

## Task results

| Persona | Success | Partial | Failure | Notes |
|---|---|---|---|---|
| P1 first-time | 3 | 5 | 0 | Partial: save from clipboard (build limit), paste confirmation, typo search, tag not visible, Help link |
| P2 keyboard + screen reader | 5 | 3 | 0 | No mouse used. Partial: multi-line quick add, paste feedback, focus reporting in lists |
| P3 low vision | 5 | 6 | 1 | Failure: reading the message after a paste. Partials are all at 225 % text or 225 % scale |
| P4 power user | 8 (3 "with issues") | 1 | 0 | Boards, lists, bulk, palette, undo stress, backup all pass. Partial: Settings number fields |
| P5 office worker | 3 | 3 | 0 | Partial: 15 pastes (Panel vanished), find (untitled cards), move/reorder (accidental Undo) |
| P6 casual returning | 4 | 3 | 0 | Partial: tabs with five lists, the Panel at 150 % text, new pin hidden behind "+2 more" |
| P7 student | 5 | 3 | 0 | Partial: paste by search (code search), symbol search under "All", 150-line text layout |

Per-task tables with action counts are at the top of each `tester-pN.md`.

## Findings

Count: 9 High, 20 Medium, 22 Low. Old numbers (blind 2) are in the status table below.

### High

**H1. The paste toast names the previous paste; the first paste gets none.** P2, P3, P5, P6. Verified.
Pinned Panel, sample library: click "Meeting follow-up": no toast for 7.7 s (toast area
`[812,796 296x40]` stays page colour, mean 0.90). Click "Out of office": toast "Pasted “Meeting
follow-up” into Mail". Alt+2 next: again the previous name. Same in high contrast
(`coord-toast-one-behind.png`, `p5-20-toast-sequence.png`, `p2-15-toast-lag.png`). Moving the mouse
does not bring the missing toast up. The only immediate sign is a 9x7 px tick over the row number
for under a second (P3), and the row's accessible label stays "Alt+7" (P2). Blind-2 H1 is therefore
only half fixed: the toast exists and names an item, but the wrong one.
Fix direction: show the toast for the paste that just happened (the request seems to be queued and
shown on the next one); add a regression test that reads the toast text after one paste.

**H2. With three or more lists the Panel's tab strip no longer shows where you are.** P1, P2, P3, P5,
P6, P7. Verified. About 128 px of the 320 px Panel is left for list tabs. With three lists one tab fits;
names are cut with no ellipsis ("Addresses" reads "Add", P7: "started", "lvanced Thermod…"); the
selected tab is not scrolled into view (P5: strip shows "es | Contact details"); after "All lists" >
"Email replies" the cards are Email replies while the strip still reads "Customer replies" and no
tab is selected in the tree (`coord-tabs-3lists.png`, `coord-tabs-wrong-list.png`, `p5-30-tabs.png`,
`p7-27.png`, `p7-29.png`, `p2-09-tabstrip-work-hidden.png`). The tree also reports "Code" at
`[835,424]` on top of the Colours tab `[842,424]`. Blind-2 M7, worse now.
Fix direction: scroll the selected tab into view on every list change and bind the strip to the
current list; elide with "…"; move Symbols/Colours out of the strip or collapse lists into the
existing "All lists" menu when they do not fit.

**H3. An unpinned paste hides the Panel and shows nothing at all.** P1, P2, P3, P5. Verified: default
settings, click or Enter on a card: the Panel hides, the screen is empty, no toast window; a symbol
paste does show a floating toast, so the two paths differ. How to get the Panel back is Windows-only
(tray, hotkey), but the missing confirmation is not.
Fix direction: use the floating toast of the symbol path for every paste, and say in it how to
reopen ("Ctrl+Shift+Y opens Snipdeck again") the first few times.

**H4. The Panel does not grow with text size, and "Keep Panel open" disappears.** P3, P6. Verified at
150 %: text follows live (title label 34 to 61 px wide) but the Panel stays about 320 px; the pin
button and the "New" label are dropped (`coord-panel-text150.png`). At 225 % text (P3): Panel
337x500, pin absent from the toolbar and from the More menu, two emoji rows fit, the colour picker
square shows 5 px, menus show 8 of 13 rows cut in half. P6 at 150 %: the pin is only under More > Window, the tab
reads "ontact details", the toast (296x63) covers "Open Main window", and a scrolled menu led to
an accidental "Quit". Blind-2 H3, second half, not fixed.
Fix direction: scale the Panel's size with the text scale (as Settings and Main do); never drop a
toolbar action without putting it in the More menu.

**H5. Accessibility focus stays on the container, and Symbols/Colours focus an invisible list.** P2.
Verified. Arrow keys in the item list, the Navigation sidebar and the symbol grid never move the
reported focus (`list box "Item list" {focused}`, the row only `selected`; in the sidebar a ring is
on "Snippets" while the tree says "Work" is selected, `p2-11-nav-cursor.png`). On the Symbols tab,
Tab from "Add list" lands on `list box "Item list" [960,632 0x0]`; Down, Return there pasted a
hidden item ("Pasted into Mail") and closed the Panel. Colours has one silent Tab stop with no ring
(`p2-07-colours-unknown-focus.png`). The Symbols/Colours tabs and "Kinds of symbols" are not Tab
stops. Blind-2 H8 and M1, not fixed; the hidden-list paste is new.
Fix direction: report focus on the current row; take the item list out of the focus order while
another tab is shown; make the tab strip and the kind tabs reachable.

**H6. Line numbers are painted outside the text box.** P4, P7. Two testers. With "Line numbers" on in
the long-text editor, after a scroll or "Sort lines A to Z" the gutter numbers (18 to 28, then 37 to
53; P4: 21 to 23) are drawn over "Text tools", Find, "Previous part" and Title
(`p7-33-gutter.png`, `p7-34-find.png`, `p4-16-gutter-bleed-sort.png`). New with #88.
Fix direction: clip the gutter to the text box.

**H7. Cards cannot be told apart; the title is still two steps away.** P1, P5, P7. Tester only
(same as blind-2 H7). Three replies all show "Hi," and the toast says "Pasted “Hi,” into Mail" for
each (`p5-14-list-a.png`, `p5-24-search-hi.png`); "address", "phone", "holiday" find nothing until
titles are added; Title is at the bottom of the editor under "More options"; the quick box has no
title. The hover tooltip is the only way to read a card, and it covers the next card (P1, P3).
Fix direction: as blind 2: skip greeting lines in the card title, an optional title in the quick
box, "Rename" in the card menu.

**H8. The inline "New item" box in the Panel is cut off.** P1, P5. Verified. Kind labels read "T…",
"…", "Templ…", "C…"; "Sensitive" ends 16 px past the Panel edge (`coord-quickbox.png`; a11y: Text 42,
Link 40, Template 71, Code 47 px). Regression from adding the Code kind (blind-2 M9 fix).
Fix direction: icons with tooltips, or wrap the kind row to two lines; keep "Sensitive" inside.

**H9. The toast's Undo sits on "Open Main window".** P5. Tester only; the geometry matches the
coordinator's crops (toast `[812,796 296x40]` over the footer row). Undo `[1020,802 48x28]` lies on
"Open Main window" `[975,810 141x28]`; P5's click on the footer silently reversed a move
(`p5-22-toast-on-move.png`). Blind-2 M14 (toast covers controls), now with a destructive button.
Fix direction: place the toast above the footer, or keep the footer clear while a toast is shown.

### Medium

| # | Finding | Who | Evidence | Status | Fix direction |
|---|---|---|---|---|---|
| M1 | A tag is saved but never shown on the card (only in the a11y description "Template, tags: signoff") | P1 | `tester-p1.md` #4 | Verified | A small tag chip or count on the card |
| M2 | Kind chosen in the quick box is lost on "More options": quick box `Template {checked}`, editor `Text {checked}` | P7 | `tester-p7.md` #5 | Verified. Regression of the blind-1 H12 fix (held in blind 2) | Carry the kind over |
| M3 | Settings number fields change an out-of-range number without a word: Hover delay (0 to 2000) 99999 to 99, 2001 to 1, -1 to 1; "999" to 9; five fields | P2, P4 | `p4-09-hover-delay-values.png`, `p2-12-spin.png` | Two testers | Clamp to the limit and say so |
| M4 | Symbol search under "All" puts emoji first for maths words: "sum": mage first, ∑ is result 20 of 26; "less" has no ≤; "alpha": lion | P7 | `tester-p7.md` #4 | Verified ("sum", "less"). Blind-2 M8, not fixed | Rank exact name and Characters first |
| M5 | First click on a card in a pinned Panel does not paste when another Snipdeck window was active; the second does | P1 | `coord-first-click-no-paste.png` | Verified here; may be X11 | Check on Windows |
| M6 | After saving an edit the Panel list jumps to the top; renaming low cards hits the wrong ones | P5 (P6 and P7 saw it hold: last card y=710 before and after) | `tester-p5.md` #4 | Tester only; blind-2 M19 | Keep scroll and selection |
| M7 | Template editor: after each placeholder insert the pane jumps (text box y 31 to 287), so every placeholder needs a new scroll | P7 | `p7-07-editor-template.png` | Tester only | Keep the scroll position |
| M8 | Long-text tools: "Next match" scrolls its own buttons away; no "replaced N"; Ctrl+Z does not undo a tool change; "Undo last change" is one level; Ctrl+F does nothing in the editor | P4, P7 | `p7-34-find.png` | Two testers | Pin the tool row; put tool changes on the undo stack |
| M9 | Search for a code fragment (`sum +=`, `x > limit`) says "No matches" on a multi-line code item; quoted form finds it | P7 | `tester-p7.md` #1, #2 | Not reproduced on a one-line item (all five queries: "1 match in all boards"); multi-line not re-run | Treat punctuation as literal |
| M10 | Typo search: dropped letters are tolerated ("meetng"), a swap is not ("regrads"); the main action offered is then to create a junk item | P1 | `tester-p1.md` #6 | Dropped letters verified; swap tester only | Allow one transposition |
| M11 | Menus are `list box` / `list item`; a submenu opens focused on its third item; Left/Right do nothing; Escape in a Panel popup sends focus to the list, not the opener | P2 | `p2-10-panel-menu-expanded.png` | Roles verified. Blind-2 M10 | Menu roles; first item; return focus |
| M12 | "Manage boards" and "Manage lists" are 420x1175 px for 3 to 6 rows | P4 | `p4-01-manage-boards-tall.png` | Tester only; may be X11. Blind-2 M13 | Size to content |
| M13 | Hidden and closed windows stay in the accessibility tree (closed Manage lists "active, focused" with stale counts); the tree keeps the previous toast's label | P2, P4 | tree dumps | Verified. Blind-2 M16 | Remove closed windows from the tree |
| M14 | Light theme: selection is 1.16:1 against the page and equals hover in the Panel; high contrast: the focused row cannot be told from selected rows | P3 | `tester-p3.md` #9, #10 | Tester only | A filled selection (as the sidebar has); a second ring for focus |
| M15 | At 225 % text: menus cut rows in half, the editor's last help line is cut, icons stay small, Settings jumps to the top and loses focus after a text-size change | P3 | `tester-p3.md` #7, #8, #13, #14 | Tester only | With H4 |
| M16 | "New list" with a name error: three Escapes do nothing and no element has focus | P4 | `p4-04-newlist-escape-stuck.png` | Tester only. (The editor case is a "Discard your changes?" prompt, verified, and is fine) | Keep focus in the field; Escape closes |
| M17 | Editor shrinks on "More options" at 225 % scale: 1260x1103 to 945x855 | P3 | `tester-p3.md` #5 | Verified here; may be X11. Blind-2 H4, editor half | Check on Windows |
| M18 | Quick box, multi-line: the Shift+Enter hint is in a truncated, unexposed placeholder; after a line break Enter adds a line while the button still says "Add (Enter)" | P2 | `p2-03-composer.png` | Hint text verified | Change the button label with the mode; expose the hint |
| M19 | Backup restore only adds missing items and does not count the Trash, so it can create copies; two manual backups in one minute are identical rows with the same button names | P4 | `p4-12-backup-rows.png`, `p4-13-restore-preview.png` | Tester only | Say "N are in the Trash"; seconds in the label |
| M20 | New item and Edit windows start with the cursor in the optional Title, below Content: typed text became the title and Enter answered "Add some text, or cancel." | P6, P7 | `tester-p6.md` | Tester only; blind-2 M18 | Start in Content for a new item |

### Low

Tester only unless marked.

- "Def…": the board name is cut in the Panel header (P1, P5, P6; verified).
- Help > Tips picture shows Ctrl+Alt+V while set-up chose Ctrl+Shift+Y (P1).
- The paste toast shows raw template text for an untitled template (P1).
- Trash: details say "Select an item" while the footer says "1 selected"; Restore is an unlabelled
  icon (P1).
- The third pinned item hides behind "+1 more" (P5, `p5-39-more-pins.png`).
- Welcome: focus starts on "Next" so the step text is not read by focus (P2); at 225 % the one
  question is below the fold (P3).
- Settings "Jump to a section" > "Support" focuses a control in Typing (P2).
- Quick box: code in a proportional font; buttons shift 24 px when the kind changes (P7).
- New items land in different places: after the selection from the editor, at the end from the
  quick box (P5, P7).
- The row tooltip drops the first indent of code (P7).
- The symbol toast covers the selected symbol's name and does not say which symbol (P7).
- "Fill in template" keeps its tall size after the calendar closes; dates are ISO only (P7); an
  invalid typed date is blank in the preview until Paste (P4).
- "Fill in template" opens far from the Panel (P1, P5; verified at (180,2); blind-2 L10).
- Toast wording: "Item pinned" for three items, "Restored 1 item" for a board (P4).
- Palette has no "Empty Trash" or "New tag" (P4).
- Search highlight marks stray single letters (the "i" in "int") (P7).
- Template help example "{date+1d} → 2026-10-18" is stale; a nested placeholder error gives no
  position (P4).
- "Already saved" text is cut mid-word; Panel and Main context menus differ (P5).
- Delete pressed 0.3 s after clicking a card removed the previously selected card (P6, once in two
  tries).
- A resized Panel (480x642) is not remembered after a restart (P6; may be the driver's stop).
- Naming: "Use" and "paste", "Add list" and "New list", two "More" buttons, "Recent" is clipboard
  history and stays 0 after nine pastes (P6).
- First click on "New" right after the Welcome window closed did nothing (coordinator, seen once;
  blind-2 L15).

## Blind-2 findings: status

| Blind 2 | Status now | Evidence |
|---|---|---|
| H1 no toast after a template paste | Half fixed | Toast exists and names an item, but the previous one (H1) |
| H2 pending tag lost on Save | Fixed | Tag committed on Save, "Add tag" button; not shown on the card (M1) |
| H3 text size not reaching the Panel | Half fixed | Text follows live; Panel size does not, pin dropped (H4) |
| H4 dialogs shrink at 225 % | Fill dialog fixed (440x356, both errors visible); editor not (M17) | Coordinator; P3 |
| H5 search highlight misplaced | Fixed | In place in default and HC (`coord-search-highlight.png`, `coord-hc-search.png`); P3, P7 agree |
| H6 Enter in a multi-line quick box | Fixed | "Enter adds a line. Ctrl+Enter saves." (`coord-quickbox-2lines.png`); label lags (M18) |
| H7 cards cannot be told apart | Not fixed | H7 |
| H8 focus on the container | Not fixed | H5 |
| H9 bulk bar labels, Tag popup dead end | Fixed | Icon buttons 48x28 with names; popup keeps focus, Escape closes, Ctrl+Z "Undid tag change" (`coord-bulkbar.png`) |
| H10 restored list empty; undo leaves copies in Trash | Fixed | P4: "Restored list “Email replies” with its 6 items"; Trash 0 after undoing duplicates |
| H11 `{pickdate:Name\|FORMAT}` | Fixed | Button inserts `{pickdate:Date}`; whole month shown (P4, P7) |
| H12 backup rows overlap | Fixed | P4: 36 px rows, no overlap, manual rows carry the time; same-minute rows identical (M19) |
| H13 "Move to Trash" below the fold | Fixed | Row at y 752 to 780 in a box ending 784; Help submenu scrolls (`coord-help-submenu-cut.png`: Tips half hidden until scrolled) |
| M1 Symbols/Colours tabs not Tab stops | Not fixed | H5 |
| M2 Welcome not active | Fixed | Active, focus on "Next" |
| M3 search Escape, count, Enter creates | Fixed | One Escape; no count on empty; "Enter creates “zzqq” in Email replies" is announced |
| M4 number settings not typable | Half fixed | Typable; out-of-range mangled (M3) |
| M5 no Tips in Help | Fixed | Help > Tips |
| M6 template syntax hint | Hint fixed ("Use {field:Name} for a blank to fill in each time.", P1, P2); error position not re-checked | |
| M7 tab strip overlap | Not fixed, worse | H2 |
| M8 symbol search ranking | Not fixed | M4 |
| M9 no Code kind in the quick box | Fixed, caused H8 | |
| M10 menu roles | Not fixed | M11 |
| M11 Escape in Settings | Fixed | Closes; focus starts in "Search settings" |
| M12 duplicate list names | Fixed | P4: refused |
| M13 Manage boards size | Not fixed | M12 |
| M14 toasts cover controls, do not name the item | Half fixed | Names an item (H1); still covers the footer (H9) |
| M15 "4" versus Alt+4 | Half fixed | Accessible label "Alt+7" (P2); the card still shows the digit |
| M16 closed windows in the tree | Not fixed | M13 |
| M17 selected segment not visible | Fixed | Filled; in HC the Theme row shows none checked (`coord-hc-theme-segment.png`) |
| M18 editor opens with the cursor in Title | Unchanged | P5, P7: cursor in Title (P5 found it useful for renaming) |
| M19 list jumps to the top after an edit | Not fixed for P5; held for P6 and P7 | M6 |
| M20 dark theme disabled and selected states | Fixed | Disabled Undo 3.98:1; selected row filled (`coord-dark-main.png`) |
| L1 bars over the last row | Not seen | Scrolled sample list, coordinator |
| L2 Symbols/Colours clipped at 225 % scale | Fixed | P3: fine at 225 % scale (not at 225 % text, H4) |
| L3 Yes/No sizes | Fixed | 248 / 244 px |
| L4 "Create" button wider than the Panel | Fixed | 272 px, elided |
| L5 tips cut with no tooltip | Half fixed | Tooltip exists; it hides the next card (P1, P3) |
| L6 long names, tag error clipped | Not re-checked | |
| L7 palette ranking | Fixed | P4 |
| L8 "New" opens a menu; Main on top of the Panel | Not re-checked | |
| L9 Welcome wording | Not re-checked | |
| L10 Fill dialog far from the Panel | Not fixed | (180,2) |
| L11 two "pins" | Not re-checked | |
| L12 small accessibility roles | Part | Item description now has kind and tags; rest not re-checked |
| L13 "More options" forgets the kind | Regressed | M2 |
| L14 move a list to another board | Fixed | P4 |
| L15 first click shows only a tooltip | Seen once again | Low list |

Of 48: fixed 21, half fixed 9, not fixed or unchanged 11, regressed 1 (L13), not re-checked or not
seen again 6. The M9 fix caused H8.

## What worked well

- First run: five readable steps, a good shortcut recorder, the first line explains the app (P1,
  P2, P3, P7).
- Templates: the hint line, the `{pickdate:Date}` button, the fill dialog with a clear "This field
  is required", live preview, specific error messages (P1, P2, P4, P7). P2: "the best flow in the
  app".
- Undo: 11 mixed actions undone and redone with an identical library each way; bulk move, tag, pin,
  duplicate and delete all undo (P4). "Undo edit" rescued an overwritten card (P5).
- Boards and lists: create, rename, move, delete with clear messages; restoring a list brings its
  items back (P4).
- Long text: 300 lines paste, sort, replace-all, save and reopen fast and correct (P4, P7).
- Search highlight sits on the matched letters in default, high contrast and 225 % (P3, P6, P7).
- Delete and recover three ways: toast Undo, "Undo delete (Ctrl+Z)", Trash > Restore, item back in
  place and still pinned (P6). Dark theme contrast: titles 13.7:1, secondary text 6.2:1 (P6).
- Quick add is three actions per item; links and code are typed automatically (P7).
- Settings fits at every size and persists; theme and density apply at once (P3, P4).
- Pins, lists and "Keep Panel open" survive a restart (P5).
