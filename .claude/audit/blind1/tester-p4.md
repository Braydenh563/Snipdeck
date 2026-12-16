# P4 - power user - blind test of Snipdeck

Slot 4. Sessions: `drive 4 start sample` (tasks 1-3, 6) and `drive 4 start fresh --wipe` then `start fresh` (tasks 4-6, edge cases).
Evidence crops are in `/opt/blind/reports/p4/`. Bounds are a11y-tree values `[x,y WxH]` in screen pixels.
Budget note: I went well over the 150-call budget (roughly 450 driver calls, about 40 minutes); the per-task counts below are approximate.

Could not test in this build: Ctrl+click toggle (driver has no modifier-click), Escape in the middle of a drag (driver drag is atomic),
real file dialogs, system clipboard content after "Copy" (`clipget` = "target STRING not available" although the app said "Copied"),
anything Windows-only (tray, global hotkeys, typing triggers, always-on-top Panel).

## 1. Tasks

### Task 1 - Boards: PARTIAL (about 60 actions)
- Found at once: the "Board: Work" button top-left opens a menu with boards plus New / Rename / Move up / Move down / Delete.
- Create, rename, switch, reorder, delete all work; each is undoable (reorder, delete, "board change", "list change").
- Move a list to another board: only through right-click list > "Edit list…" > "Board" combo. I looked for "Move to board" in the list menu and in Ctrl+K first; not there. Learnable but slow.
- Move items to another board: bulk bar / context menu "Move to list…" lists "Personal · Errands" as a cross-board target. Worked (Email replies 6 -> 3, undo -> 6, original order back).
- Problems: duplicate and empty board names accepted (issues 1, 2), no current-board mark (3), "All items" is not per board (4), keyboard dies after Escape (5), board delete has no confirmation (works, undoable, goes to Trash as "Work, Board").

### Task 2 - Bulk actions: PARTIAL (about 80 actions)
- Range select with Shift+Down and Ctrl+A work; a bulk bar appears ("3 selected": Move to list…, Tag, Pin, Move to Trash, Clear selection). Context menu adds Duplicate (Ctrl+D), Group… (Ctrl+G), Tags….
- Pin (3 -> 5 -> undo 3), Tag (urgent 0 -> 3 -> undo 0 -> redo 3), Move, Duplicate (11 -> 14), Group (Ctrl+G in a list), Delete (Ctrl+A, Del: 11 -> 0, Trash +11) all worked and undo restored counts, order, pins and tags.
- Failed: Ctrl+Space ("Select or unselect the row" per Help > Shortcuts) did nothing; Space instead opened the viewer. Could not verify whether this is the driver.
- Hesitations: bulk "Tag" with no tags is a dead end (issue 8); "Group…" was disabled in the "All items" context menu with no reason given, it only works inside a list; the bulk bar has no Duplicate or Group.

### Task 3 - Symbols / Colours: PARTIAL (about 40 actions)
- Both exist as tabs in the small Panel, not in the Main window. From the Main window, Ctrl+K > "Symbols" switched the Panel tab but the Panel stayed behind the Main window, so nothing visible happened (issue 12).
- Search by name works ("arrow" -> heart with arrow, envelope with arrow, up arrow…). Down then Right/Right moves in the grid, Enter pastes ("Pasted into Mail"), "RECENTLY USED" then shows the symbol. Right-click: Paste (Enter), Copy (Shift+Enter), Add to "Addresses" (Ctrl+S).
- No favourites that I could find. "Add to “Addresses”" names a list I had not chosen (the Panel showed Email replies).
- Colours: entry accepts "tomato"; "notacolour" gives "Not a colour. Try #ff6347" (good). Square/Wheel picker, Hue, Alpha, "Values as" combo.

### Task 4 - Settings: PARTIAL (about 70 actions)
- One long scrolling page with search and "Jump to a section": Shortcuts, Appearance, Panel layout, Opening the Panel, Privacy, Programs, Typing, Backups and your data, Support. Header says "Changes apply at once."
- Changed Theme = Dark, Main list density = Compact, Days in the Trash 30 -> 28, Panel width 320 -> 350, Quick-use numbers off. After `start fresh` all five persisted (pixel at 400,300 = srgb(23,22,19); Panel window w=350).
- Problems: no reset to defaults anywhere (issue 14), number fields cannot be typed into (15), Panel width did not apply until restart (16), Ctrl+, dead on a freshly opened window (5).
- No visible effect here (expected, Windows only): tray, start with Windows, typing triggers, taskbar options. "Master password: Snipdeck can’t protect a key on this PC, so a master password is not available." still shows a "Set password…" button.

### Task 5 - Backup / restore, export / import: PARTIAL, with a wrong-state result (about 50 actions)
- "Back up now" works: toast "Backed up", row "Manual backup of 2026-11-29, 4 KB", "Last backup: 2026-11-29, 4 KB, 6 items", file `backups/snipdeck-backup-20261129-155923.snipdeck`.
- Restore shows an inline preview first ("6 items will be added in 2 lists / 1 new board will be made"), Cancel focused by default. Good.
- Restore after delete gave a duplicate board (issue 17). Restore does not bring back an edited item (issue 18). Restore is not undoable ("Nothing to undo").
- Export library: no folder chooser; it wrote `~/Documents/Snipdeck-library-20261129.snipdeck` and the only feedback was the warning toast "Couldn't open the folder" (issue 19).
- Import > ".snipdeck file": the chooser list closed and nothing else happened, no message. Could not test here.
- "Open data folder": toast "Couldn't open the folder" (expected here). "Choose folder…" not tried.
- Erase library: needs "DELETE" typed; lower-case "delete" does nothing (good). Not executed. Layout bug: issue 20.

### Task 6 - Undo / redo: PARTIAL (spread over the above)
- Undoable and exact (order, pins, tags, list membership checked in the a11y tree): board reorder/rename/delete, list move to other board, bulk pin, bulk tag, bulk move, group, group delete (3 items + group name back), Ctrl+A delete of 11, item reorder (Alt+Down), drag to another list, item edit. 10 rapid Ctrl+Z then 8 rapid Ctrl+Y replayed cleanly.
- Not exact: undo of Duplicate leaves the copies in the Trash (issue 21).
- Not undoable: new item (toolbar says "Nothing to undo", only the toast has Undo, issue 22), tag creation, Empty Trash (warns: "Everything in the Trash is deleted for good. This can't be undone.", Cancel focused), Restore backup (no warning that it cannot be undone), Erase library (warns, typed confirmation).
- No warning before: delete board, delete list, delete group with its items (Del on a group header), Ctrl+A + Del of everything. All recoverable with undo/Trash, so acceptable, but Ctrl+A + Del also takes items of other boards (issue 4).

## 2. Issues

1. **Duplicate board names accepted silently** - major.
   Steps: `start sample`; Open Main window; Board: Work > New board… > Enter (empty name) > board menu > Rename board… > type "Work" > Enter.
   Saw: toast "Board saved"; board menu lists "Work", "Work", "Personal" (after Move board up). Tags reject the same case: "A tag with that name already exists."
   Evidence: `01-boards-two-work.png`; a11y `list item "Work" [13,64 172x32]` and `list item "Work" [13,96 172x32]`.

2. **Empty board name is accepted and becomes "New board 1"** - polish. Same steps as 1; window title became "All items - New board 1 - Snipdeck". No hint that a default name is used.

3. **Board menu does not mark the current board** - minor.
   Evidence: `01-boards-two-work.png`; no check mark, and no `selected`/`checked` state on any board `list item` in the a11y tree. With two boards named "Work" I could not tell which one I was in.

4. **"All items", "Pinned" and their counts are global, not per board, although they sit under the board name** - major.
   Steps: `start sample`; create a new empty board. Saw: window title "All items - New board 1 - Snipdeck", `list item "All items" value=11.0`, `list item "Pinned" value=3.0`, and all 11 items listed, in a board with no lists.
   Consequence: in board Work, click an item, Ctrl+A, Del. Before: All items 11, Email replies 6, Addresses 2, Code 2, Trash 4 (the Personal board's Errands item is the 11th). After: All items 0, Pinned 0, Trash 15. The Personal board's item was trashed too, no confirmation. Undo restored everything (All items 11, Pinned 3, Trash 4).

5. **Keyboard shortcuts stop working when nothing has focus** - major for keyboard users.
   a) `start sample`; Main window; open the board menu; Escape; Ctrl+Z or Ctrl+Y: nothing happens (the toolbar button still says "Redo delete (Ctrl+Y)"). `a11y-focus`: "no focused element exposed". After one Tab, Ctrl+Y works.
   b) `start fresh --wipe`; Skip; Yes; Open Main window; Ctrl+, twice: no Settings window. After clicking an item, Ctrl+, opens it.

6. **Bulk bar labels are wider than their buttons** - minor.
   Steps: `start sample`; Main; click first item; Shift+Down twice.
   Evidence: `04-bulkbar.png` ("Pin" reads clipped). a11y: `push button "Tag" [447,674 54x28]` contains `label "Tag" [483,674 21x28]` (label ends at x=504, button at 501); "Move to list…" button ends 439, label 442; "Pin" button ends 563, label 566; "Move to Trash" button ends 688, label 691. Every label overflows by 3 px.

7. **Bulk popups open far from their button** - polish.
   Tag button is at y=674; `list box "Tags" [447,440 240x64]` ends at y=504, a 170 px gap (234 px when empty). "Move to list" popup: `[327,440 240x120]`, button at y=674. Evidence: `05-tags-popup.png`.

8. **Bulk "Tag" with no tags is a dead end** - minor.
   Steps: `start sample`; select 3 items; Tag. Saw only `label "No tags yet"` in a 240x36 box: no field to create a tag and no pointer to "Manage tags". Evidence: `05-tags-popup.png`.

9. **Tags dialog and Welcome window are 1175 px tall** - minor.
   `drive windows`: `w=360 h=1175 title="Tags"` and `w=560 h=1175 title="Welcome to Snipdeck"` on a 1200 px screen, at y=40 (so the reported bottom edge is at 1215). In Welcome the last control ends at y=562 and Skip/Next sit at y=1143: 581 px of empty space. In Tags, "No tags yet…" at y=628, Close at y=1151. Evidence: `06-tags-dialog-tall.png`, `11-welcome-tall.png`.

10. **Over-long or empty names are dropped silently in two places** - minor.
    a) Group name: `start sample`; Email replies; select 3; Ctrl+G; type 315 characters; Enter. Name stays "Group", no message (`07-group-longname.png`). Same for 101 characters and for an empty name. "Standard replies" works.
    b) Edit item > More options > "New tag": 210 characters + Enter: field is cleared, "No tags" remains, no message (`15-edit-item-longtag-silent.png`). The Tags dialog does it right: "Names can have at most 100 characters."
    Title is handled well: counter "250 of 200 characters", and on Save "A title can have at most 200 characters."

11. **Deleting a list hides its already-trashed items** - minor.
    `start fresh --wipe`; Getting started list; Ctrl+A; Del (Trash = 6); right-click the list > Delete list. Trash count goes 6 -> 1 and shows only "Getting started, List". Restoring that entry brings the 6 trashed items back into the Trash (Trash = 6). Nothing explains where the six went.

12. **Ctrl+K > "Symbols" / "Colours" from the Main window shows nothing** - major here, unverified on Windows.
    Steps: `start sample`; Main window; Ctrl+K; "symbols"; Enter. The Panel tab changes (`page tab "Symbols" … selected`) but the Main window stays active and covers the Panel. Evidence: `08-symbols-cmd-no-effect.png`. If the Panel is always on top on Windows this may not occur.

13. **Symbols and Colours panel details** - minor / polish.
    - Unnamed 3 px button: `push button "" [1109,532 3x15] {focusable}` next to "RECENTLY USED" and next to "EMOJI" while searching.
    - Kaomoji names repeat: `"smile, 1 of 31"` and `"smile, 3 of 31"`.
    - Colours tab: `combo box "Values as" [808,756 120x28]` (ends y=784) overlaps `label "Click makes a swatch current · Shift+click copies it" [808,776 304x32]` by 8 px; the combo is cut off at the bottom in `10-colours.png`.
    - The command palette has no commands for tag, move to list/board, rename/delete board, restore backup, although Help calls it "Commands (every action)". Query "board" also returns "Keyboard shortcuts", "Quick capture", "Welcome tour".

14. **No way back to default settings** - minor. Settings search for "reset" and for "default": "No settings match". No per-setting or global reset.

15. **Number settings cannot be typed** - minor.
    `start fresh`; Settings; search "trash"; `spin button "Days in the Trash" [1621,230 100x28] value=30.0 {editable,…}`. Click or double-click the number and type 0, 99999, abc, -5, 10, 12 with Enter or Tab: value stays (`13-spin-typing.png` shows 28 after typing 12). Up/Down keys do nothing. Only the - / + buttons work, one step per click.

16. **Panel width does not "apply at once"** - minor. Panel width 320 -> 350 with the + button; hide and show the Panel: `drive windows` still `w=320`. After restarting the app: `w=350`.

17. **Restore creates a second board with the same name instead of filling the existing one** - major, wrong state.
    Steps: `start fresh --wipe`; add one item to Getting started; Settings > Back up now; in Main: Ctrl+A, Del, delete list "Getting started", Empty Trash; Settings > Restore (Manual) > Restore.
    Before deletion: 1 board "My snippets" with lists Getting started (6) and Snippets (0), Pinned 1, tag alpha 1.
    After restore: toast "Restored 6 items from the backup"; board menu lists "My snippets" and "My snippets". The board I was in still shows only Snippets (0); the second "My snippets" has Getting started (6) and another empty Snippets. Item order, pin and tag were restored. Preview did say "1 new board will be made". Undo: "Nothing to undo".
    Evidence: `18-restore-preview.png`; a11y `list item "My snippets" [13,64 172x32]`, `list item "My snippets" [13,96 172x32]`.

18. **Restore cannot bring back an edited item** - major for the word "Restore".
    Steps (continuing): edit item 1 so its content is "CHANGED BODY"; Save; Settings > Restore. Preview: "6 already in your library, skipped" / "Nothing new to import". Pressing Restore changes nothing and shows no message; item 1 is still "CHANGED BODY". The page does say "Restoring adds back what is missing and never removes anything", but an overwritten snippet is not recoverable from a backup in the app. The Restore button stays enabled when there is nothing to import.

19. **Export library gives only a warning and no location** - major wording.
    Settings > Export library. Text says "Saves every board, list and item as one .snipdeck file in a folder you choose." No chooser appeared; toast: "Couldn't open the folder" (Warning). The file was in fact written: `home/Documents/Snipdeck-library-20261129.snipdeck`, 3804 bytes. I read the toast as "export failed". (The missing file manager is a test-build limit; the missing "Exported to …" message is not.)

20. **"Help" button is drawn on top of "Erase everything"** - major (visual, on a destructive control).
    Settings > search "library" > Erase library…. a11y: `push button "Open the user guide (F1)" [1669,563 52x28]` and `push button "Erase everything" [1573,569 148x28]` overlap (x 1669-1721, y 569-591). Evidence: `19-erase-confirm-help-overlap.png` (the word "Help" covers the end of "Erase everything"). The confirm panel `[1125,458 596x139]` runs to y=597 while the Help button was placed at y=563.

21. **Undo of Duplicate leaves the copies in the Trash** - minor, state not exactly back.
    `start fresh`; Getting started; select an item; Ctrl+D five times (All items 6 -> 11); Ctrl+Z five times. After: All items 6, Getting started 6, Trash 0 -> 5. Same in the sample library (3 copies appeared in Trash after one undo). Rapid Ctrl+D also duplicates the newest copy each time: "Try a template copy copy copy".

22. **A new item cannot be undone with Ctrl+Z** - minor.
    `start fresh`; open a list; Ctrl+N; type; Ctrl+Enter. Toast "Saved to Getting started" with Undo / Edit, but the toolbar button reads "Nothing to undo" and Ctrl+Z does nothing (All items stays 6). Once the toast goes, the only way back is Delete.

23. **After undoing a reorder the selection stays on the row position, not the item** - polish. Select "Click me to paste" (row 1); Alt+Down twice; Ctrl+Z twice; Ctrl+D duplicates "Try a template" (row 3).

24. **Details preview buttons fall outside the preview card** - polish. Long item selected: `push button "Show all" [770,492 63x24]` and `"Open in viewer" [841,492 98x24]` sit below the card border (card ends about y=488) and touch `label "Formats: Text" [758,516 327x16]` with 0 px gap. Evidence: `17-preview-buttons-overflow.png`.

25. **First-run question asked twice; board name truncated in the Panel** - polish. Welcome step 1 has "Also keep what I copy?" (No preselected); after Skip the Panel asks "Keep what you copy in Recent?" again. In the Panel the board button shows "My sni…" (`label "My snippets" [1097,388 60x32]`) with free space beside it. Evidence: `12-panel-ask-again-truncated-board.png`.

26. **Accessibility tree keeps closed dialogs and reports focus in them** - minor, could not verify with a real screen reader. After closing "Edit board", "Edit list", "Tags", "Welcome", their frames stay in the tree, and `a11y-focus` answered e.g. `entry "New tag" … {focused}` or `combo box "Board" … {focused}` while the Main window was active. A single selected item has no `selected` state in the Main list (only multi-selection sets it). The two backup rows have the same button name, "Restore the backup of 2026-11-29" (Manual and Daily), and show no time.

27. **Wording** - polish. Undoing a board delete says "Restored 1 item". Group header is announced as `"group Group, 3 items"`. Help > Shortcuts lists "Commands (every action)", "Select every item" and "Undo" twice each.

## 3. Worked well
- Undo/redo is deep and precise for nearly every bulk action; toolbar buttons name the step ("Undo tag change (Ctrl+Z)").
- Empty Trash and Erase library confirm properly with Cancel as default; Escape on an edited item asks "Discard your changes?".
- Restore and Import show a preview before writing; a second restore of the same backup adds nothing.
- Tag validation (duplicate, empty, 100-character limit) and colour validation give clear inline messages.
- Multi-line paste (tabs, blank line) and a 60,000-character body were kept intact; long titles wrap in Details and truncate in rows.
- Settings search, live theme switch, and persistence across restart.
- Contrast in dark theme measured fine: secondary text (157,155,151) on (17,15,13) = 6.89:1; primary 15.79:1.
