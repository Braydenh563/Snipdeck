# P4 (power user) blind test of Snipdeck - slot 4
(work in progress; saved early)

## Task 1 Boards - success (about 22 driver calls)
- Create via board button > "New board…"; rename/delete via "Manage boards…". Found immediately.
- Long name: 157 chars typed -> "Names can have at most 100 characters." (field does not stop typing, no counter). 100 chars accepted, truncated with ellipsis in sidebar button (176 px wide).
- Duplicate "personal" vs "Personal": "Another board already has this name." Good.
- Delete Personal (1 list, 1 item): confirm panel "Delete board Personal?" "Its lists and items move to the board below. You can undo it." + combo "Move its lists to" + "Also delete its lists and items". Lists moved to Work (4 lists, 11 items). Trash count 1: row "Personal, Board". Ctrl+Z restored it ("Restored 1 item").
- Move list to another board: right-click list > "Move to board…" > pick; app follows to the target board. Ctrl+Z: "Undid list change" but you stay on the now empty target board.

## Task 2 Lists - success (about 16 calls)
- Duplicate list name on one board refused: "Another list on this board already has this name." (" code  " also refused: trims + case-insensitive).
- Reorder: drag in sidebar works; Manage lists up/down works, 7 rapid clicks fine.
- Delete "Email replies" (6 items): confirm "Delete list Email replies?" "Its items move to the list below. You can undo it." default target "Zeta" + "Also delete its items". Toast "Deleted list “Email replies”". Trash row "Email replies, List". Restore -> "Restored list “Email replies” with its 6 items", back at old position, Zeta back to 0. Excellent.
## Task 3 Bulk - success (about 14 calls)
- shift+Down selects; bar "4 selected" with 4 icon-only buttons (Move to list…, Tag, Pin, Move to Trash) + Clear. Duplicate only via Ctrl+D / context menu.
- Duplicate 10->14, undo 10, Trash 0 after undo. Pin 3->6 (toast "Item pinned" singular). Tag: Tab,Tab,Return,Down,Return,type,Return made tag "urgent follow-up" on 4 items; two undo steps both called "tag change". Move to "Mid list" and undo fine. Ctrl+A Delete: "Moved 10 items to the Trash" + Undo; undo "Restored 10 items".
## Task 4 Palette - success (5 calls)
- Ctrl+K, footer says "51 of 51". "board": New board, Manage boards…, Go to board x3, then 5 unrelated fuzzy hits (Keyboard shortcuts, Quick capture, Welcome tour, Copy selected item, Go to Recent). "trash": Go to Trash, Move selected item to Trash (no Empty Trash). "tag": Tag selected item…, Manage tags…, Go to tag “urgent follow-up” (no New tag).
## Task 5 Settings - partial (about 20 calls)
- Ctrl+, opens Settings with search box. Dark + Compact apply at once.
- Number fields (typed, Enter): Hover delay (0-2000): 99999->99, 0->0, -1->1, 2000->2000, 2001->1. Leave delay: 99999->99, 0->0, -1->1. Most copies kept in Recent: 99999->99, 0->10, -1->10. Days a copy stays in Recent: 99999->9, 0->1, -1->1. Daily backups to keep: 99999->9, 0->1, -1->1. Never an error message.
## Task 6 Backup - success with surprises (about 12 calls)
- Sample build: "This demo keeps nothing on disk, so there are no backups." so tested on `start fresh --wipe`.
- Rows: "Daily backup of 2026-12-01, 3 KB", "Manual backup of 2026-12-01 23:51, 3 KB" (36 px rows at y=480/516/552, no overlap). Two manual backups in one minute are identical rows.
- Restore is a merge: preview "5 already in your library, skipped" / "Nothing new to import"; with items in Trash: "5 items will be added. 0 lists are affected." -> "Restored 5 items from the backup"; Ctrl+Z "Undid restore"; redo ok.
- Choose folder…: could not test here (file dialog).
## Task 7 Undo stress - success (3 calls)
- 11 keys in one burst (Ctrl+D, Ctrl+P, Delete, Down, Alt+Up, Ctrl+P, Ctrl+D, Alt+Down, Delete, Down, Ctrl+P) -> 12x Ctrl+Z: a11y list of sidebar counts + item order identical to baseline (diff empty except Redo label) -> 12x Ctrl+Y: identical to post-action state.
## Task 8 Long text - success with issues (about 25 calls)
- 300 lines / 22,991 chars pasted; paste+tree read 1.4 s, save 1.6 s, reopen 1.4 s (each includes about 1 s of driver overhead). Banner: "This text is 22 KB. It opens a part at a time, so typing stays fast; all the parts are saved together." "Part 1 of 2".
- Tools: Monospace font, Line numbers, Change the text (UPPER CASE, lower case, Title Case, Trim spaces and blank lines, Remove repeated lines, Sort lines A to Z), Find / Replace with / Match case / Previous match / Next match / Replace all / Undo last change.
- Correct: line numbers 1-300 across parts; sort covers both parts; find "banana" "300 matches"; "Line 1" "111 matches" (1+10+100); Match case works; Replace all then Undo last change restored 300.
- Ctrl+Z in the text box undoes typing (one press removed "ZZZ "). After "lower case", Ctrl+Z left case-sensitive "line" at "300 matches"; the "Undo last change" button reverted it ("No matches"). The button is single level: after sort then replace, only the replace came back, and the sort was saved.
## Task 9 Templates - success with issues (about 22 calls)
- Errors (shown in Preview and on Save, which is blocked): "This template can’t be read: “{” is never closed; write “{{” for a literal “{”." / "unknown placeholder “{unknown}”, did you mean “{field:unknown}”? Placeholders are …" / "the prompt needs a name, e.g. “{field:Name}”." / "an offset in “d” can be at most 36500." / "a choice needs options, e.g. “{choice:Name|a|b}”." / "unknown offset unit “m”; use “mo” for months or “min” for minutes."
- Saved `ZT {date+1d} / {date} / {pickdate:Due} / {choice:Size|Small|*Large|} / {field:Name|Sam} / {{x}} / {date+36500d} / {date-1mo}`. Enter opens "Fill in template": Due + "Pick a date", radios Small / Large (checked) / (none), Name. Live preview on 2026-12-01: "ZT 2026-12-02 / 2026-12-01 / 2026-12-01 / Large / Sam / {x} / 2126-11-07 / 2026-11-01". Calendar "December 2026", click "December 25, 2026" -> preview "… / 2026-12-25 / …". After midnight the preview read "ZT 2026-12-03 / 2026-12-02 / …".
- Typed "2026-02-31": preview shows an empty date; Ctrl+Enter blocked with "Enter a real date as YYYY-MM-DD, or leave it empty for today."
- Could not verify the pasted/copied text itself: app said "Pasted “ZT {date+1d} / {date} / {pickda…” into Mail" and "Copied" but the driver clipboard kept my earlier text (build limit).

# Issues

1. **Settings number fields turn an over-range number into a different small number, silently** - major. `start sample`, "Open Main window", Ctrl+, , scroll to "Hover delay" (desc "from 0 to 2000 milliseconds"), click the value, Ctrl+A, type 99999, Enter: field shows "99 ms" (a11y value=99.0). 2001 -> "1 ms". -1 -> "1 ms". Same in Leave delay (99999->99), "Most copies kept in Recent" (99999->99, 0->10), "Days a copy stays in Recent" (99999->9, 0->1), "Daily backups to keep" (fresh: 99999->9, 0->1). No message at any point. Evidence 09-hover-delay-values.png, 10-number-fields-after.png. Looks like the digit that overflows restarts the number; not verified beyond these inputs.
2. **Line-number gutter draws outside the text box** - major (visual). `start fresh`, Ctrl+N, paste 300 lines (22 KB), scroll dialog, "Text tools", turn on "Line numbers", "Change the text" > "Sort lines A to Z", click text, Ctrl+Home. Numbers "21", "22", "23" are painted below the box, on top of the "Previous part" button and the "Text tools" header, about 60-95 px under the box's bottom edge (box bottom at crop y=328, stray numbers at y=390-425). Evidence 16-gutter-bleed-sort.png.
3. **Escape stops closing dialogs** - major for keyboard use. (a) `start sample`, main window, "Add list", type Code, Enter -> "Another list on this board already has this name."; Escape x3: dialog stays, `a11y-focus` = "no focused element exposed". Evidence 04-newlist-escape-stuck.png. Same seen on "New board" with "Another board already has this name." (b) `start fresh`, edit the long item, use Text tools buttons, Escape x2: nothing; the Cancel button then shows "Discard your changes?" / "Keep editing" / "Discard". (c) Edit a template untouched: first Escape nothing, second closed. Not verified: whether focus loss is the single cause.
4. **Manage boards / Manage lists window is 420 x 1175 px for 3 to 6 rows** - minor. `start sample`, board button > "Manage boards…": frame [1109,20 420x1175] on a 1200 px screen; rows end at y=251, "Close" sits at y=1151. Delete confirmation is centred at y=586. Evidence 01-manage-boards-tall.png.
5. **Closed windows stay in the accessibility tree** - minor (a11y). After closing Manage lists (not in `windows` any more) the tree kept `frame "Manage lists" [1108,0 420x1175] {active,focusable,focused}` with stale rows ("Zeta" desc "6 items" when Zeta had 0) for the rest of the session. Not verified with a real screen reader.
6. **Two backups in one minute cannot be told apart; second rapid click makes none** - minor. `start fresh --wipe`, Settings, search "backup", "Back up now" three times within 10 s: rows "Manual backup of 2026-12-01 23:51, 3 KB" twice, buttons both named "Restore the backup of 2026-12-01 23:51"; files were …-235102 and …-235109 (two clicks at :09 gave one file). "Last backup: 2026-12-01, 3 KB, 5 items" has no time. Rows do not overlap (y=480, 516, 552, 36 px each). Evidence 12-backup-rows.png.
7. **"Restore" a backup only adds what is missing** - minor (expectation). With a newer item in the library the preview said "5 already in your library, skipped" / "Nothing new to import"; the newer item stays. Items sitting in the Trash do not count: "5 items will be added. 0 lists are affected." gave All items 5 + Trash 6 (same items twice). Evidence 13-restore-preview.png. In that confirmation Tab then Enter did not reach "Restore" (focus went to "Search settings"); seen once.
8. **Editor undo is split and shallow** - minor. Ctrl+Z does not undo a Text tools change; "Undo last change" undoes one step only (see task 8). Focus state during the Ctrl+Z test was "no focused element exposed", so partly unverified.
9. **Template error for a nested placeholder is misleading and has no position** - minor. `{field:Outer {field:Inner} }` -> "“{” is never closed; write “{{” for a literal “{”." (every brace is closed). One error at a time; nothing is flagged while typing, only in Preview or on Save. Evidence 20-template-preview-error.png.
10. **Template help shows a stale example date** - polish. In the Template editor the examples list reads "{date+1d}: → 2026-10-18" on 2026-12-01 (real result 2026-12-02). a11y: `label "{date+1d}: → 2026-10-18" [1208,420 80x24]`.
11. **Fill in template: invalid typed date is silently blank in the live preview; window stays tall** - minor. "2026-02-31" or "next friday" -> preview "ZT … /  / Large …", message only after Ctrl+Enter. After picking a date the window stays [180,524 440x676], bottom edge at y=1200 = screen bottom, with a 190 px gap between Name (y=782) and Preview (y=974). Evidence 22-fill-template-calendar.png, 23-fill-invalid-date.png.
12. **Toast and undo wording** - polish. Pinning 3 items: "Item pinned". Undo of a board delete: "Restored 1 item". Bulk duplicate: "Duplicated" (no count). Creating a tag and applying it are two undo steps both named "Undo tag change (Ctrl+Z)". "Undo restore" covers both Trash restore and backup restore. Redo shows no toast.
13. **Sort lines is code-point order only** - polish. Result order "Line 109", "Line 10:", "Line 110" (16-gutter-bleed-sort.png). No Z to A, no numeric sort.
14. **Bulk bar** - polish. Four icon-only buttons 48x28 px (06-bulk-bar.png); no Duplicate (Ctrl+D works); footer shows "10 items" under "4 selected".
15. **Palette gaps** - polish. "board" returns 10 rows, 5 unrelated; no "Empty Trash", no "New tag" command.
16. **Name fields accept more than the limit, then complain** - polish. Board name took 157 chars, error only on Enter: "Names can have at most 100 characters."; no counter.
17. **Trash rows for a board or list** - polish. a11y `list item "Personal, Board" desc="Text"`; with a trashed list selected the Details pane says "Select an item to see its details.".
18. **After undoing a list move you are left on the emptied board** - polish. Toast "Undid list change" does not say where the list went.
19. **Ctrl+F in Settings pushes the search box under the top edge** - polish. Entry bounds went from y=60 to y=16 (content starts at y=20); its top border is cut. Evidence 11-settings-search-scrolled.png.
20. **One-off, not reproduced**: in a new Template, after clicking "Insert" on {date+1d} and typing 170 chars, the box showed only "{date+1d}"; the typed text appeared only after toggling Preview (so I typed it twice). Second attempt painted normally (21-typed-not-shown.png shows the normal case).
21. Line numbers / monospace choice is not remembered when the item is reopened - polish. Dialogs open at x=1110 beside the main window, not over it - polish, not checked on a small screen.

# Worked well
- Undo/redo is exact: 11 mixed actions, undo all, redo all, tree diff empty. Trash count returns to 0 after undoing duplicates.
- Delete list/board confirmations say where things go and offer a target; "Restored list “Email replies” with its 6 items".
- Duplicate-name checks are trimmed and case-insensitive. Long names truncate cleanly.
- Bulk tag creation fully by keyboard. Palette ranking for exact words is right; "51 of 51" counter.
- Settings search, instant theme/density, all persisted over restart (Dark, Compact, Hover delay 777, 6 items).
- 22 KB text: paste, sort, replace-all 300 matches, save and reopen each about 0.5 s beyond driver overhead; line numbers continue across parts.
- Template errors are mostly specific and helpful (offset unit, max offset, choice needs options).

# Could not test here
- "Choose folder…" for backups, import/export (file dialogs). Real paste target and system clipboard output. Windows-only behaviour (tray, global hotkeys).
