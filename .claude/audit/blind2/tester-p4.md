# P4 (keyboard power user) - blind test report

Slot 4. About 330 driver calls (over the budget; many were a11y reads chained in one shell command).
All coordinates are screen pixels; a11y lines are quoted as the tree printed them (`[x,y WxH]`).
Evidence crops are in `/opt/blind/reports/p4/`.

## 1. Tasks

| # | Task | Result | Calls (approx.) | Notes |
|---|------|--------|-----------------|-------|
| 1 | Boards | Success, with rough edges | 75 | Create / rename / switch / reorder / delete all found without help from the "Board: Work" button. Moving a LIST to another board took a guess: it is not in the list's right-click menu ("Edit list…", "Export as text", "Delete list"), only inside "Edit list…" as a "Board" combo. Counts per board were correct (Work 10 / Personal 1 / All boards 11; after moving a 6-item list: Personal 7, Pinned 1). |
| 2 | Bulk actions | Partial | 60 | Shift+Down, Ctrl+A, Ctrl+D, Ctrl+P, Delete, "Move to list…" (including lists on other boards) all work and each is one undo step. Bulk bar labels are cut off (issue 1) and the bulk Tag popup becomes a keyboard dead end (issue 2). No "Duplicate" on the bulk bar, only in the Menu-key menu / Ctrl+D. |
| 3 | Symbols, Colours, palette | Success | 45 | Ctrl+K palette found at once ("New item, 1 of 43"). Symbols search and Enter-to-paste work ("Pasted into Mail"). Colour field validates ("Not a colour. Try #2870d4"). Ctrl+Shift+Y did nothing from the Main window (issue 12, may be a limit of the test build). |
| 4 | Settings | Partial | 50 | Theme Dark and density Compact persisted over `start fresh` (panel pixel srgb(32,30,27); radios "Dark" and "Compact" `checked`). Number fields could not be edited by clicking and typing (issue 4). Per-section "Reset" buttons exist; not exercised. |
| 5 | Backup / restore | Partial | 25 | "Back up now" -> "Backed up". Restore is additive with a preview ("5 items will be added in 0 lists"), skips duplicates on a second run ("5 already in your library, skipped") and can be undone ("Undo restore"). Backup rows overlap (issue 3). Export / Import / Erase not tested (file dialogs; ran out of budget). |
| 6 | Undo / redo | Mostly success | spread over the above | Ctrl+Z / Ctrl+Y were reliable through 9 mixed board steps and through 4 rapid duplicates x 4 undos x 4 redos (7 -> 19 -> 7 -> 19 items). Problems: undone additions pile up in Trash (issue 5); Ctrl+Z is dead while Manage boards or the Tag popup is open (issues 2, 8); focus is lost after dialogs (issue 8). |

Learnability: boards, palette, bulk selection and undo were all discoverable from visible controls and tooltips/a11y descriptions. I would NOT have found "move a list to another board" or "what happens to a deleted list's items" without trial and error.

## 2. Issues

### 1. Bulk action bar labels are truncated although the bar has room - major
Steps: `start sample`; "Open Main window"; switch to any view with items; click an item; Shift+Down twice.
Saw: "3 sele…", "Move to l…", a tag icon with "…", a pin icon with "…", "Move to T…".
Evidence: `07-bulk-bar-labels-truncated.png`. a11y: `panel "3 selected" [233,668 508x40]`; `push button "Move to list…" [315,674 115x28]` whose `label "Move to list…"` is only `[351,674 67x28]`; `label "Tag" [475,674 11x28]`; `label "Pin" [540,674 11x28]`; `label "Move to Trash" [605,674 71x28]`. The bar is 508 px wide and the buttons end at x=725, but two buttons show no word at all.

### 2. Bulk "Tag" popup becomes a keyboard dead end after creating a tag - major
Steps: `start sample`; Main window; select items (Ctrl+A); click "Tag" on the bulk bar; Enter on "New tag…"; type `urgent`; Enter.
Saw: the tag is created and applied (sidebar `list item "urgent" … value=7.0`), but the popup stays open with no focus: `a11y-focus` prints "no focused element exposed". Escape, Ctrl+P, Delete and Ctrl+Z (sent in that order) changed nothing (counts and the Undo description "Undo tag change (Ctrl+Z)" stayed the same). Tab moved focus to `push button "Board: Personal"`, Escape still did not close the popup (`list box "Tags"` still in the tree). Only a mouse click outside closed it; a click inside silently un-tagged all 7.
Evidence: `10-tag-popup-stuck-no-focus.png`.

### 3. Backup rows overlap: "Delete" of one backup sits on "Restore" of the next - major
Steps: `start fresh --wipe`; `start fresh`; Skip the tour; Main window; Ctrl+,; Jump to a section > "Backups and your data"; "Back up now" (so there are two backups).
Saw: two rows both labelled "2026-11-30" ("Manual 3 KB", "Daily 3 KB"); the buttons of the rows are drawn over each other.
Evidence: `15-backup-list.png`. a11y: row 1 `"Restore the backup of 2026-11-30" [1626,416 95x28]`, `"Delete the backup of 2026-11-30" [1626,444 95x28]`; row 2 `"Restore the backup of 2026-11-30" [1626,452 95x28]`, `"Delete …" [1626,480 95x28]`. Row 1 Delete (y 444-472) and row 2 Restore (y 452-480) overlap by 20 px. Both rows also have the same accessible name and show no time, so two backups of one day cannot be told apart.

### 4. Settings number fields: clicking the number and typing does nothing; Tab then throws you to the top - major
Steps: as issue 3 up to the Backups section; click the middle of "Days in the Trash" (`spin button "Days in the Trash" [1621,311 100x28] value=30.0 {editable,focusable,…}`), Ctrl+A, type `99999`, Tab.
Saw: after the click `a11y-focus` says "no focused element exposed"; after typing the value is still `value=30.0`; after Tab the focus is `entry "Search settings" [1125,16 596x28]` and the page has scrolled back to the top. Same result earlier with "Panel width" and with `-5`, `abc`, `0`.
Could not verify: whether the field accepts typing when reached by Tab, and how out-of-range values are handled (I never got a caret in it). The +/- buttons were not tried.

### 5. Undoing "duplicate" or "restore" leaves the copies in Trash - minor/major for a heavy user
Steps: `start sample`; Main; move the list to Personal or stay on Work; select 3 items; Ctrl+D four times; Ctrl+Z four times (redo/undo again changes nothing).
Saw: All items back to 7, but `list item "Trash" … value=12.0`; Trash lists "Thanks, received copy", "Invoice reminder copy", "Out of office copy" four times each.
Same pattern with backups: delete 5 items, restore the backup, Ctrl+Z ("Undo restore") -> `"Trash" … value=10.0` (5 deleted + 5 restored copies).
Evidence: `08-undo-duplicate-leaves-copies-in-trash.png`.

### 6. Restoring a deleted list from Trash brings back an empty list - major
Steps: `start sample`; Main; right-click list "Email replies" (6 items) > "Delete list" > "Delete list" (default: "Its items move to another list on this board. You can undo it."); open Trash; Menu key on "Addresses, List" (I had renamed it) > "Restore".
Saw: toast "Restored 1 item"; the list returns with `value=0.0`; its 6 items stay in the first list ("Errands" `value=7.0`). The dialog also never says WHICH list receives the items (the board-delete dialog does have a "Move its lists to" combo).
Evidence: `11-delete-list-unnamed-destination.png`.

### 7. Duplicate list names are allowed on one board (boards reject them) - minor
Steps: `start sample`; Main; board Personal; "Add list", type `errands`, Enter; "Add list", type `Errands`, Enter.
Saw: three lists "Errands", "errands", "Errands" side by side; in "Move to list…" the two "Errands" rows differ only by their count. For boards the same input gives "Another board already has this name." (also for ` work `).
Evidence: `06-duplicate-list-names.png`; a11y `list item "Errands" [9,218 …] value=1.0`, `list item "errands" [9,278 …]`, `list item "Errands" [9,308 …] value=0.0`.

### 8. Manage boards: focus is lost after every action, Ctrl+Z is inert, first Escape did not close - minor
Steps: `start sample`; Main; "Board: Work" > "Manage boards…"; click "Move board Personal up".
Saw: `a11y-focus` -> "no focused element exposed" (same after saving "Edit board" and after "Delete board"). The intro text says "…you can undo it", but 8 x Ctrl+Z inside the dialog changed nothing (Undo stayed "Undo reorder (Ctrl+Z)"); the same keys worked once the dialog was closed and the Main window focused. The first Escape left the window listed; the second closed it, after which no window was ACTIVE and Ctrl+Z went nowhere until I focused Main (may be the test window manager).

### 9. Manage boards window is 1175 px tall for four rows - minor
Steps: as issue 8 with 4 boards.
Evidence: `03-manage-boards-1175px-tall.png`; `windows`: `w=420 h=1175 title="Manage boards"` on a 1200 px screen; `list box "Boards" [1125,95 388x1044]` holds 4 rows of 52 px; "Close" is at y=1151.

### 10. Manage boards: the start board's summary is cut off, hiding its item count - minor
Evidence: `04-manage-boards-rows.png`: "Start board · Open · 3 lists · …" while the a11y description is "3 lists, 10 items". Other rows show "1 list · 1 item".
Also seen, not fully pinned down: before I pressed any star, the "… is the start board" star followed whichever board was first (Work, then "Day job is the start board", then "Personal is the start board" after reordering). After I clicked "Start on New board 1" it stayed with that board when reordered.

### 11. A long board name overlaps the "Collapse sidebar" button - minor
Steps: `start sample`; Main; "New board…"; a 100-character name; Save.
Evidence: `02-long-board-name-overlaps-collapse.png`; `push button "Board: Quarterly…" [9,28 216x28]` versus `push button "Collapse sidebar (Ctrl+B)" [193,26 32x32]`: 32 px overlap, and the drop-down chevron is no longer visible. (The 100-character limit itself is handled well: "Names can have at most 100 characters.")

### 12. Ctrl+Shift+Y does nothing in the Main window although the button advertises it - minor / possibly test build
Steps: `start sample`; Main window focused; press Ctrl+Shift+Y twice, 1 s apart.
Saw: window count and the button name `"Hide Panel (Ctrl+Shift+Y)"` unchanged both times; clicking the button does toggle the Panel. Could be the "no global hotkeys" limit of this build.

### 13. Error text under "New tag…" wraps and is clipped - polish
Steps: bulk Tag popup > "New tag…" > a 115-character name > Enter.
Evidence: `09-new-tag-error-clipped.png`; `entry "Name for the new tag" desc="Names can have at most 100 characters." [447,618 224x64]` inside `list box "Tags" [439,614 240x56]`: the entry is 8 px taller than its popup and the second line "characters." runs into the bulk bar (y=668).

### 14. Settings: search field is clipped at the top after Tab from a lower section - polish
Evidence: `14-settings-search-clipped-top.png`; `frame "Settings" [1109,20 …]` but `entry "Search settings" [1125,16 596x28]` (4 px above the frame; on first open it is at y=60).
Related, not fully verified: right after "Jump to a section > Panel layout" the tree had `panel "Panel width" [27,280 596x48]` and `entry "Search settings" [27,287 596x28]` at the same place, and my click on the spin button's coordinates landed in the search field.

### 15. Command palette: "board" lists non-matching commands above matching ones - polish
Steps: Main; Ctrl+K; type `board`.
Saw (order): "New board", "Manage boards…", "Keyboard shortcuts", "Quick capture", "Welcome tour", "Go to Recent", "Go to board “Work”", "Go to board “Personal”"; the last two contain the word but are not highlighted and rank last. Evidence: `12-palette-board-ranking.png`.

### 16. Smaller observations
- New/Edit board dialog with an error shown: the second icon row ends at y=328 and "Cancel" starts at y=337; in the crop the icons touch the footer line (`01-newboard-error-icons-touch-footer.png`).
- Main-window list items never report `selected` in the a11y tree, even with "3 selected" shown (lines read `{focusable,selectable}` only); Panel items do.
- Kaomoji have accessible names like "smile, 1 of 31" and "smile, 3 of 31": two different faces, same name.
- The emoji "cracking face" drew as a box "01F AE8" (may be a font missing on this test machine).
- After undoing the creation of a tag, the tag stays in the sidebar with count 0 and a second "Undo tag change" is still pending.
- Undo of a bulk delete restores the items but not the multi-selection.
- Toast "Panel stays open" `[812,760 296x40]` covers `combo box "Values as" [808,756 120x28]` in the Colours tab until dismissed.
- Restore preview wording: "5 items will be added in 0 lists".

## 3. What worked well
- Undo/redo is deep, fast and labelled ("Undo duplicate", "Undo move", "Undo pin", "Undo restore", "Redo delete"); rapid repeats never lost a step.
- Name validation for boards and tags: empty ("Give it a name." / default "New board 1"), duplicate (case and spaces ignored), over 100 characters.
- Delete board dialog: "Move its lists to" combo, "Also delete its lists and items", default focus on Cancel, "You can undo it."
- Bulk move offers lists of other boards ("Work · Code") and confirms with "Moved 7 items to Work · Code".
- Command palette shows shortcuts and a result counter ("New board, 1 of 8", "No commands match “zzqq”").
- Restore previews before writing, skips what is already there, and is undoable. Settings persisted across a restart.

## Not tested
Export / Import / Erase library, the per-section Reset buttons, Trash retention, groups, dragging to reorder, the Colours tab's saved swatches and contrast checks.
