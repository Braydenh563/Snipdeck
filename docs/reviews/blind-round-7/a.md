# Blind user test, round 7, report A

2026-12-22. Every tester and every repeat used the Linux test build of a966f04e (`claude/p6-interface`, contains 2375fcc1), under Xvfb.
The build carries an uncommitted test-only patch: high contrast and text size from the environment, a clipboard bridge, file dialogs through zenity.
Raw reports: `a-p1.md` to `a-p5.md`. "Repeated" means the coordinator did the steps again in a fresh instance and measured the result; library state was read from `snipdeck.db`.

Counts: 7 high, 23 medium, 13 low. No crash. Data loss: H3 (groups) and H6 (no backup of the first day). Tasks not done, all because the function does not exist: change a colour in many items (P4), replace a word in many items and import with choices (P5), one list out of a backup (P3).
Known or new, against the rows of the audit comparison, the finish plan and `now.md` at a966f04e:
- Known: H3 (audit row 12), M20 (row 40), M21 (row 65), M14 and M23 (named in `docs/SPEC.md` as not built), M1 (adding only is by design; the wording is open).
- Related: H2 and H5 (row 13, the cursor stays at a row number), H7 (`critic-manager-row-invisible-high-contrast`, fixed for Manage lists and boards only), M12 (row 25).
- No match found for the rest, so they are taken as new. P1's "Delete for good?" report may touch row 5, but it did not repeat.

## Tasks

| Persona | Done | Done with trouble | Not done |
|---|---|---|---|
| P1 keyboard only | 1, 3, 4, 9, library in use | 2, 5, 6, 7, 8, 10, 11, damaged library, failed update (own items not recovered) | none |
| P2 screen reader | 1-5, 9, 11, 12, failed start | 6 sections, 7 delete and restore, 8 Recent, 10 password | none |
| P3 low vision | 1, 2, 4, 6, 9, 11, 12 | 3, 5, 7, 10 | 8 in part: one list out of a backup |
| P4 first-time mouse user | 1, 3, 4, 5, 6, 8, 11, 12, library in use, failed start | 2, 7, 9, damaged library | 10 change a colour in many items |
| P5 daily power user | 1, 2, 4, 5, 6, 8, 12, 13, 14, 15 | 3 search and filter, 9 delete and backup, 11 password | 7 replace a word in many items, 10 export one list and import with choices |

## High

### H1. Dragging a card in the Main window moves another card
- Steps: fresh library, list with AAA to FFF, no groups. Drag CCC below EEE (right). Drag a few more cards.
- Measured (order in the database): 2 of 6 drags moved the wrong card. `D B E C F A`, drag DDD below EEE, gave `D B A E C F` (AAA moved). `D B E C F A`, drag EEE below FFF, gave `D B E F C A` (CCC moved).
- With a group folded first: wrong in 3 of 3. AAA BBB in "One", CCC DDD in "Two", "One" folded, drag DDD below GGG: CCC leaves "Two", DDD stays. No drag, sort or filter came before, but the groups were made in the same session. After a restart with "One" already folded the drag was right (1 of 1); with the fold as the first action one drag did nothing and one was right.
- The Panel has it too: AAA BBB in "One", folded, 6 drags: 3 right, 2 did nothing, 1 wrong (`D C E`, drag DDD below EEE, gave `D E C`: CCC moved).
- Right in every try: two cards selected and dragged (2 of 2, Main window), Alt+Up and Alt+Down below a folded group (3 of 3).
- The toast does not name the card. Undo puts it back. Tiles were not tested.
- Likely: `crates/snipdeck-ui/ui/main_window.slint:3016`, `data: root.row-payload(i)` depends only on `i`, so it is not read again when the rows change. Same form at `main_window.slint:3214` and in `panel.slint`. A guess from reading, not proved. Effort S to M.

### H2. After a drag, the highlight and the target of the keys are two different cards
- Steps: click AAA, drag CCC below EEE, press Delete.
- Measured: AAA is highlighted and `selected`; the detail pane shows CCC; Delete puts CCC in the Trash. 5 of 5 (in three of them H1 had moved another card, and that card was the one deleted). Crop: `img/drag-highlight.png` (highlight BBB, pane CCC).
- Undo brings it back. Likely: the drop handling in `crates/snipdeck-app/src/controller/main_ctl/` sets the current row, not the marked rows. Effort S.

### H3. "Delete list" with the default choice loses its groups for good
- Steps: list Snippets, BBB and CCC in group "Sec"; list menu, Delete list, leave "Also delete its items" off, Delete list; Ctrl+Z.
- Measured: list and items are back, all four `group_id` are empty and `item_groups` has 0 rows. The dialog says "You can undo it."
- P5 saw the same in a list of 30 items, twice, there with a changed manual order as well; Trash and backup did not bring the groups back. My order of 4 ungrouped items was kept. With "Also delete its items" on, P5 found the groups kept.
- Likely: `delete_list_steps`, `crates/snipdeck-app/src/controller/main_ctl/boards.rs:325`: the undo step does not record the groups. Effort M.

### H4. The keyboard goes dead in the Main window
- Steps A: open a list, Ctrl+N, add an item, Ctrl+F, type `zzz`, Escape. Steps B: sidebar on Recent, arrow down to a list, Enter.
- Measured: "no focused element" in the accessibility tree; Down, Ctrl+F and Ctrl+N do nothing until Tab. A: 2 of 2, B: 1 of 1. P2: 3 fresh starts for A, 4 times B; only after the inline form was used once.
- Steps C, by keyboard only: Recent, Tab to "Open Settings", Enter, turn the switch on, Escape. Measured: no focused element; Down and Ctrl+F do nothing. 1 of 1, P1 as well. With a mouse click on "Open Settings" the focus came back.
- Likely: focus is given to a list or form element that is made again when the list comes back; `main_window.slint`. Effort M.

### H5. Delete, Ctrl+Z, Delete trashes a different item
- Steps: click BBB, Delete, Ctrl+Z, Delete.
- Measured: after the undo no row is `selected`, the pane shows CCC, the second Delete trashes CCC. 1 of 1; P2 twice. The toasts ("Moved 1 item to the Trash", "Restored 1 item") name nothing.
- Undo should select what it brought back. Likely `crates/snipdeck-app/src/controller/history_ctl.rs`. Effort S.

### H6. What is made on the first day is in no backup
- Steps: first start, add MINE1 to MINE3, restart normally, then start on a damaged database.
- Measured: the app opens with the 5 sample items. The only backup file was written at the first start; none of the three is in it. A restart on the same day writes no new one. Restore: "Nothing to restore: your library already has everything in that backup". P1 lost 13 to 14 items this way, and after the failed update too.
- Import refuses the set-aside `snipdeck.db`. After "Back up now" P1's restore worked.
- Likely: `crates/snipdeck-portable/src/backup.rs:275` skips when today's file exists, so on any day the backup is as old as that day's first run. Effort S.

### H7. High contrast: lists that open from a field do not show which row is chosen
- Steps: high contrast, Settings, open "Jump to a section", press Down twice.
- Measured: the focus moves from "Appearance" to "Panel layout"; the two screenshots differ by 0 pixels (14,807 without high contrast). P3 saw the same for "List" and "Change the text". Crop: `img/hc-dropdown.png`.
- Likely: `bg-overlay-hover` in `crates/snipdeck-ui/ui/theme.slint:142` is the window colour in high contrast, and `dropdown_window.slint` gives its `MenuItem` no ring. Effort S.

## Medium

| Id | Finding and steps | Measured | Likely place | Effort |
|---|---|---|---|---|
| M1 | Restore from a backup is an import: edit AAA after a backup, press Restore | Library holds "AAA changed" and a second item "AAA". The preview says "1 item will be added", "8 already in your library, skipped". Nothing offers a return to the saved state; P5's moved items stayed moved. Rated high by P5; the hub says adding only is by design, so this is graded as unclear wording | `settings_ctl.rs`; first of all the wording "Restore" | S wording, L function |
| M2 | Esc (or the X) in the Panel quits the whole app when there is no tray icon or "Keep running in the tray" is off, although the Main window is open | Process ends with exit code 0, 3 of 3, Main window visible. The Main window's X does look whether the Panel is up; `Controller::close` does not look for the Main window. On Windows with the default setting and a tray icon it only hides. An open draft was not tested | `crates/snipdeck-app/src/controller.rs:1477` | S |
| M3 | New item, type, press New item again, type: the first text is replaced | Seven texts typed, only "GGG" in the box, nothing stored, no message. Crop: `img/draft.png` | `main_window.slint` inline form | S |
| M4 | Enter on the "Sensitive" switch in the inline form saves the item unprotected | Ctrl+N, "PIN 4711", Tab 3 times, Enter: stored as `text` with readable preview. P2 twice | `main_window.slint` inline form | S |
| M5 | "Ask each time…" open with a question typed, then Save: the question is dropped | Toast "Saved to Snippets", stored kind still `text` | editor | S |
| M6 | A damaged library is explained only by a toast, without a button | Text there at 8.3 s, gone at 10.4 s; then 5 sample items as if new. Settings search "restore": "No settings match", crop `img/settings-restore.png` | `toast.rs`, settings search words | S to M |
| M7 | "Open Settings" on the Recent page misses the switch it names | Focus on "Reset Programs"; the window starts at y 424, the Privacy section at y 297, so the switch is scrolled away | `settings_binding.rs` | S |
| M8 | Dropping a card on the first card of a group puts it in the group above | GGG on CCC (first in "Two") goes to the end of "One", for upper and lower half | `main_window.slint` drop, `main_ctl` | S |
| M9 | Undo offers an edit it cannot undo | Edit a sensitive item, Undo is on ("Undo edit"), then "That edit of a sensitive item cannot be undone: its text is not kept". Saving does not warn. The limit itself is in Help; the offer is new | `history_ctl.rs` | S |
| M10 | Search says nothing about secret text | Item Door with "s3cret-yakdoor", unlocked, search `yakdoor`: "No matches", "No matches in all boards" | search empty state | S |
| M11 | Edit on a second item brings up the first item's open edit without a word | "AAA half" open, BBB selected, Ctrl+E: the window shows "AAA half". Crop: `img/second-edit.png` | `editor_binding.rs` | S |
| M12 | Ctrl+Z after deleting a row in Recent undoes something else | "copied two" removed, Ctrl+Z: it stays gone, BBB comes back from the Trash | `recent` and history | S to M |
| M13 | Imported links are plain text, so the Kind filter finds none | P5's library: 60 of 60 items starting `https://` have kind `text`. The same text typed in New item gets kind `link` | import | S |
| M14 | No replace across items, no change of colour for several | P4 and P5 both could not do the task; only "Find and replace" inside one item exists (`docs/SPEC.md:110`) | feature | L |
| M15 | Folded or unfolded is not told to a screen reader | Both read `push button "group One, 2 items"` with the same states | `GroupHeader` | S |
| M16 | After "Master password set" the focus is on a switched-off field | Focus on "Repeat the new password", read only; Escape does not close Settings. Tab helps | `master_password.slint` | S |
| M18 | Panel at Windows text size 225%: a card does not fit, and the add form hides its text field | Panel 369x500: the item list has 17 px for a card of 93 px, the hint takes about 180 px; after Ctrl+N no text field is visible and the Add button reads "…". Crop: `img/panel-large-text.png`. Rated high by P3; the Panel can be made larger | `panel.slint`, `text_scale.rs` | M |
| M19 | After the first question is made, Tab indents, so the next step overwrites text | After "Ask each time…" three Tabs stay in the field; the stored text ends in 12 spaces. The hint "Tab indents. Press Esc, then Tab" is in the accessibility tree; P1 did not see it on screen | `editors.slint` | S |
| M20 | Help > Shortcuts cannot be scrolled from the keyboard | Page Down three times: 0 pixels change; Tab only goes between the search box, the tabs and a stop without a name | Help window | S |
| M21 | "Keep editing" in the unsaved-changes question loses the focus | Edit CCC, type, Escape, "Keep editing": no focused element | editor | S |
| M22 | An empty answer is pasted without a word when the question has a suggestion | `Ship to {field:City|Leeds}`, clear the field, Ctrl+Enter: "Ship to " was pasted. A field without a suggestion is "Required". "Ask each time…" always makes the kind with a suggestion | `fill.rs:376` `missing` | S |
| M23 | One list cannot be brought back from a backup, and Import offers no choice | P3 and P5; not measured again. Known: DATA-34 in `docs/SPEC.md:307` | feature | L |
| M17 | A copy or paste of a locked item is forgotten after unlocking | Ctrl+C on Door, unlock: "Library unlocked", nothing copied | `lock_ctl.rs`, `use_ctl.rs` | M |

## Low

| Id | Finding | Measured |
|---|---|---|
| L1 | Recent footer says "0 items" | 3 rows shown, label "0 items" |
| L2 | Password too short: the message is on the other field | "Use at least 8 characters." on "New password", focus on "Repeat the new password" |
| L3 | Search marks only the first hit in an item | "Header #cc0033 and footer #cc0033": first one marked |
| L4 | Help > Shortcuts cuts a long line | One line of 550 px for 216 characters |
| L5 | A new group is missing from the accessibility tree until another list was opened | Seen in 3 of 3 instances; the group is on screen |
| L6 | Toolbar Undo while a draft is open undoes the last library change | Deleted DDD came back, draft untouched; may be meant |
| L7 | Folded group selected, Delete: its items go to the Trash at once, the empty group stays | Toast "Moved 2 items to the Trash" with Undo; may be meant |
| L8 | Find and replace needs two steps to show Replace; the "Ask each time…" tip covers the text; "restore from a backup" on the failed start has no button of that name | Read from the testers' crops, not measured again |
| L9 | "Group…" on an item that is in a group makes a group inside it at once | Ctrl+G on AAA in "One": `item_groups` has "Group" with a parent before a name is typed |
| L10 | High contrast: the copy icons of a colour are in the colour for switched-off things | `colour_block.slint:114` uses `text-tertiary`, which is the grey-text colour |
| L11 | High contrast: example text in an empty field looks typed | "notepad.exe" in an empty field is white like typed text (Settings, Programs) |
| L12 | Alt+Down on the last item of a group also jumps over the next item; the position counts one too many | BBB (last in "One"): order A C B D; toast "Moved to position 4 of 5" with 4 items |
| L13 | At 225% the "Detail pane" button is on but no pane shows | Button `pressed`, no pane in the tree with an item selected |

## What worked well
- All five testers praised "Make a template from these…", the fill-in form with its live preview, required errors and "Use last answers".
- Start-up trouble (library in use, failed update): calm text, safe button first, "Nothing is deleted". P5 got 418 of 418 items back in both cases.
- Import of 400 rows: text, titles, folders and order identical to the file. Ten undo and redo steps without a difference.
- Backup buttons carry their date; the preview says what will be added. The wrong password is told properly.

## What the test build could have caused
- Clipboard: a copy is passed on to X, a clear is not. This caused the retracted "secret stays after a lock".
- Paste: the text is noted in a file, no program receives it, and the timer behind it stands still. This explains "Used" one behind and the late second Enter. M17 was read from the toast and the clipboard, not from a paste.
- Scale: set through the environment, while the stand-in monitor always says 100%, and the cut to the screen's work area exists only on Windows (`native_window.rs`, `monitor_near_cursor`). This caused two of P3's highs, see below.
- High contrast: one fixed set of colours. H7 and L10 follow from the token, not from the set.
- Key store and file dialogs are stand-ins; no finding depends on them. The window manager places the windows, so nothing is claimed about window order or place.
- The driver reads AT-SPI, not UIA. L5, M15 and the focus findings (H4, M16, M20, M21) need one look with a Windows screen reader.
- H1, H2, H3, H5, M1, M3, M4, M5, M8, M11, M12 and M13 were read from the database or the window and touch none of the patched files.

## Not repeated
- P1: a toast that ends while "Delete for good?" is open drops the focus. Three tries with the toast ending under the open dialog: focus stayed on Cancel, Tab stayed inside except for one stop on the dialog itself, Escape closed it.
- P1: "Go to Trash" loses the focus: once, the focus was in the list for 8 s and Ctrl+F worked.
- P3: the fill-in form and the editor shrink at 150% and 225%. They do here (990x803 to 720x479; 1260x1175 to 945x855), but the form is 417 px high at both 100% and 150%, and the new widths are the minimum widths: the size is computed for a 100% monitor. An artefact of the stand-in; one look at 150% on Windows.
- P3: the Main window is larger than the screen (2430x1823 at 225% with text 225%). Measured here too, but Windows cuts the size to the work area in `fit_logical`. One look on Windows.
- P5: "a copied secret stays on the clipboard after a lock". An artefact of the test build: the clear is not passed on to the X clipboard. `lock_now()` calls the clear at once (read in `lock_ctl.rs`). To be looked at on Windows.
- P1, P4: "Used" is one behind, and every second Enter lands late. The stand-in for the paste timer in the Linux build does not advance by itself. To be looked at on Windows.
- P5: "Lock now" dead for five clicks (P5 failed to repeat it twice); trigger `;o12` lost after undoing a restore (seen once, not tried by me); Recent off although Yes was chosen (once).
- P5: a half-filled template spoils the last answers: not settled, I only saw that empty required fields block the paste.
- P2: a silent Tab stop in "New item" and the form; the value of "List" missing in the tree: the driver may be the cause.
- The Welcome window opens behind the Main window: the window manager may be the cause.

## Not tested
Paste into real programs, global shortcuts and their Test buttons, tray, Windows Hello, UIA with a real screen reader, DPI changes on Windows, the user guide in a browser.
