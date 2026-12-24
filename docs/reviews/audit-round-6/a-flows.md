# Audit round 6: app flows and state (snapshot e370ee29)

Everything below is read from source. No cargo, no app run, nothing confirmed on Windows.

## 1. Coverage

| File or flow | Lines read | Not read, and why |
|---|---|---|
| docs/architecture.md | all | |
| docs/plans/finish-2026-12-22.md, .claude/audit/*.md, .claude/now.md, docs/reviews/audit-2026-12-20-* | row titles and greps per candidate | bodies not read end to end: used only to de-duplicate |
| controller.rs | 1-520 | rest (view building): time |
| controller/editor_ctl.rs, editor_ctl/open.rs, editor_ctl/save.rs | 199-216, 540-626, 760-800; open 28-56, 196-250; save 1-470 | draft recovery, validation helpers |
| controller/use_ctl.rs | 80-200, 324-1500 | 1-80, 200-324, tail |
| controller/archive_ctl.rs | all (506) | |
| index_cache.rs | 1-330 | tests |
| controller/main_ctl.rs, main_ctl/items.rs, main_ctl/lists.rs, main_window.rs | 329-341, 446-453, 523-571; items 1-330, 930-1062; lists 340-375; main_window 735-800 | bulk tag/move bodies, sort, most of main_window.rs |
| controller/commands_ctl.rs | 1-200 | rest |
| controller/panel.rs, panel_ctl.rs, panel_select.rs, panel.rs | 700-735; 636-716; 1-420; grep of marks and list_item_ids | most of panel.rs (row building) |
| settings_store.rs | 1-330 | |
| controller/recent_ctl.rs, grab_ctl.rs | all | |
| controller/trigger_ctl.rs | 60-492 | |
| controller/colour_ctl.rs | 380-545 | picker and palette parts |
| controller/toast_ctl.rs, history_ctl.rs, lock_ctl.rs | 195-420; 533-565, 600-720; 660-735, 840-891 | rest; history recording belongs to another auditor |
| master_job.rs | 1-120 | |
| controller/create_ctl.rs | 236-262 | rest: time |
| paste_next.rs | 1-150 | tests |
| Flows traced end to end | edit and save; use/paste from Panel; quick add; capture hotkey; add from clipboard; Recent promote; delete and toast Undo; lock and unlock with editor open; export/import/restore; paste stack | |
| binding.rs (second pass) | 40-215, 505-760, 880-1280; every `borrow`/`borrow_mut`/`try_borrow` site listed by grep and each long-lived borrow read (567-602, 992, 1087, 1399); `render` (2278-2700) scanned for calls that can run a Rust callback | callbacks 1280-2000 read only where grep pointed (one-line `wire!` calls); 2000-2278 and 2700-3570 (row conversion, tests) not read |
| main_binding.rs (second pass) | 236-300, 575-668, 1250-1345; all long-lived borrows | rest of the callback list and `render` (2001-): not read, time |
| settings_binding.rs (second pass) | 1668-1690, 1885-1905, 2255-2470; long-lived borrows | hotkey capture, page render, tests: not read |
| editor_binding.rs, picker_binding.rs | borrow sites only (editor 594-612) | not in the task list |
| controller/settings_ctl.rs (second pass) | 1-120, 421-830, 1018-1110, outline of the rest | 120-420, 830-1017 (import finish, read in pass one through archive_ctl) |
| settings.rs | 1404-1415, 1627-1629 and the version/unknown-field tests by grep | the 3400 lines of field definitions and migrations: not read; the newer-version and wrong-type cases have tests (2099-2150) |
| controller/create_ctl.rs (second pass) | 30-470 | 470-532 |
| controller/main_ctl/items.rs (second pass) | 29-60, 330-930 (restore, purge, move, tag, tag manager) | 60-330 partly in pass one |
| controller/main_ctl/lists.rs | 33-60 | rest |
| main_window.rs (second pass) | 740-850 (reload), 1005-1050, 1180-1200, 1318-1345, 1780-1800, 2519-2534 | row building proper (1200-1320, 1420-1660): not read |
| panel.rs (second pass) | 470-495, 925-950 | row building: not read |
| controller/group_ctl.rs | 30-110, 267-275, 594-624, 821-841, outline of all functions | drag/drop and nesting bodies (842-1173): not read |
| usecase.rs | 1-30, 140-380 | payload building and templates (380-856): not read; the pipeline was covered by earlier audits |
| crates/snipdeck-ui/ui/main_window.slint | 1138-1182, 1210-1225, greps of `confirm-` | rest |
| commands.rs, item_editor.rs, recent.rs, fill.rs, picker.rs | outlines and greps only (picker.rs pinned scope, paste_next) | not read at body level: time ran to the confirm and cursor findings |
| controller/dock_ctl.rs, symbol_ctl.rs | not read | time; dock geometry overlaps the Windows auditor |
| controller/tests/** | greps and capture_stack.rs 255-345 | |

## 2. Findings, worst first

### F1. [medium, S] A sensitive editor parked by the lock is thrown away if any other editor is open at unlock

- Where: `crates/snipdeck-app/src/controller/editor_ctl.rs:583-589` (`restore_parked_editor` takes the parked slot,
  then returns `false` when `self.item_editor.is_some()`), `controller/lock_ctl.rs:709-714` (`complete_unlock` then
  shows `LockedEditorClosed`), `lock_ctl.rs:678` and `:693` (Change / Remove from a locked library ignore the result:
  no toast at all). Nothing in `editor_ctl/open.rs:35-56, 200-208` (`open_new_item`, `open_item_editor`,
  `open_new_item_with`) looks at `parked_editor`.
- Steps: master password set. Open a Sensitive item in the editor (or a new item with Sensitive on), type. Leave it
  until the idle lock (or press Lock). Toast: "Your library locked. What you were typing in the sensitive item is kept,
  and comes back when you unlock." While still locked, press Ctrl+N, or double-click any plain item, or use the quick
  box's "More options": a second editor opens (plain items are editable while locked;
  `a_plain_editor_stays_open_through_the_lock` shows editors live through a lock). Leave it open and unlock.
- What happens: `restore_parked_editor` has already `take()`n the parked slot when it sees the open editor, so the
  sealed title and text are dropped. Toast: "... The sensitive item you were editing was closed without saving." After
  a password Change or Remove from the locked library there is no message. The text the first toast promised is gone,
  with no draft (drafts are never kept for sensitive text, `editor_ctl.rs:570`).
- Should happen: the parked editor waits until the other editor closes (or the unlock asks first).
- Why no test catches it: `tests/master_password.rs:1157` and `:1713` unlock with no editor open; `:1187` covers only
  "library erased or item gone".
- Smallest fix: in `restore_parked_editor` check `self.item_editor.is_some()` before the `take()` and leave
  `parked_editor` in place; call `restore_parked_editor()` again (when unlocked) from the two places an editor leaves
  (`editor_ctl.rs:774`, `:784` and after a successful `item_editor_save`). Toast `LockedEditorKept`-style wording
  "comes back when you close this editor" is optional.
- Failing test: park a sensitive editor with typed text, `open_new_item(Origin::Panel)`, unlock, cancel the new editor;
  assert an editor with the typed text is open (today: `item_editor` is `None` and the last toast is
  `LockedEditorClosed`).
- Tried to disprove: `raise_item_editor` does not consult `parked_editor`; `lock_now` does not block new editors; the
  lock check in `existing_slot` only refuses sensitive items. Path stands. Windows not needed.



### F2. Ctrl+Z right after a quick add, capture, colour save or Recent promote takes back an older, unrelated change [medium, M]

May overlap the undo-recording auditor; reported here because the cause is in the app flows.

- Where: `controller/use_ctl.rs:527-590` (`quick_capture_main`), `:617-712` (`quick_add`), `:725-790` (`save_shaped`: capture hotkey, text dropped on the Panel, add from clipboard); `controller/colour_ctl.rs:440-540` (`save_colour`); `controller/recent_ctl.rs` (`promote_entry`). None calls `record_step`; they show a Saved toast through `show_saved_toast*`. `controller/create_ctl.rs:438` shows the recorded form (`Action::Add` + `Change::Create`). Ctrl+Z is wired at `binding.rs:1737` and `main_binding.rs:1371` to `ctl.undo()`, which at `controller/history_ctl.rs:552` runs `undo_step(None)`: the newest step in history.
- Steps: 1. Delete item A (toast goes away, or do anything else in between). 2. Type a line in the Panel's quick add and press Enter: item B is saved. 3. Press Ctrl+Z, meaning "take that back".
- What happens: A comes back from the Trash (or an older edit is reverted). B stays. A second Ctrl+Z goes further back. B can only be removed by its toast's Undo while the toast shows; after that Ctrl+Z never reaches it. A Recent promote has no Undo at all.
- What should happen: `docs/SPEC.md:167`: "Every item ... change is a step". Ctrl+Z removes B.
- Why no test catches it: the tests of these paths press the toast's Undo (`main_ctl/items.rs:952-995`, which erases the added item outright); none calls `undo()` after a step-less add with an older step in history.
- Smallest fix: record `Action::Add` with `Change::Create` in the five paths, as `create_ctl.rs:438` does, and let the toast carry the step. The "erase outright" branch of the toast Undo then goes away for them.
- Test that fails today: delete A; `quick_add("B")`; `undo()`; assert B is gone and A is still in the Trash. Today A is restored and B is live. Same for `capture`, `panel_drop_text`, `save_colour`, `promote_entry`.
- Tried to disprove: looked for a history write inside `capture_with` (`capture.rs:267`) and in `library_changed`; found none. `final5.md`/library4/library5 name "toast-only Undo" paths as background, not this effect. Only read, not run.

### F4. "Delete for good?" in the Main window's Trash deletes a different entry when the Trash changed while the question was open [medium, S]

- Where: `crates/snipdeck-ui/ui/main_window.slint:1144-1149` (`ask(kind, target)` keeps a row index in `confirm-target`), `:1171-1181` (`confirmed()` sends `item-action(delete-forever, target)`), `:1217-1218` (`act` asks with the row index); `main_binding.rs:1253` -> `controller/main_ctl/items.rs:29-34` (`main_action`: `main_fresh()`, then `self.main.targets(index)`), `main_window.rs:1780-1795` (`targets`: with one or no row selected it is `keys.get(index)`), `main_window.rs:1185-1193` (Trash rows are `self.trash` in order), `snipdeck-store/src/trash.rs:116` (`ORDER BY deleted_at DESC`: the newest entry is row 0). `items.rs:388-415` (`purge_entries`) then removes it with no Undo.
- Steps: 1. Main window > Trash. Click "Delete for good" on one row, say the third. The question opens; for one item it reads "The selected item is deleted for good. This can't be undone." and names nothing. 2. Before answering, trash any item elsewhere (the Panel is open beside it: select a row, press Delete), or a restore/Undo in the Panel takes a row out. 3. Back in Main, click "Delete for good".
- What happens: the Trash was read again, the new entry is row 0, every row moved down one, and index 2 is now the neighbour of the row that was asked about. That neighbour is purged for good; the intended one stays. If the row at that index is now a trashed board or list, it goes with everything in it (the question's text changes to the board wording under the pointer, the button stays where it was).
- What should happen: the question acts on the entry it was opened for, or closes when that entry is no longer at hand. `.claude/now.md:117` decided exactly this for Recent ("actions carry the entry id, not the row index ... a new copy or search edit shifts rows under an open menu").
- The same index is carried by the list question (`confirm-kind` 1 -> `main_delete_list_at(index)`, `main_ctl/lists.rs:33-44`) and the tag question (kind 2 -> `main_delete_tag(index)`, `items.rs:905`; also the Tag manager's `on_delete_confirmed`, `main_binding.rs:662-665`). Those name the list or tag in the title and can be undone, so they are the lesser half; an import or restore that finishes while they are open is enough to shift them (`archive_ctl` finish -> `library_changed` -> redraw).
- Why no test catches it: `tests/main_controller.rs:767` and `tests/main_window.rs:625` call `main_action(DeleteForever, row)` straight after reading the rows; no test changes the Trash between the ask and the answer, and the ask lives in Slint only.
- Smallest fix: when the question opens, have the controller remember the targets (as `set_chooser` does for Move and Tags, `main_window.rs:1799`), and act on those keys at confirm; drop the question if a key is gone. Same for the list and tag questions (keep the id).
- Test that fails today: open Trash with entries [B, C]; note row 1 = C as the asked row; trash item A through `delete_items` (the Panel path); call `main_action(DeleteForever, 1)`; assert C is purged and B is still in the Trash. Today B is purged. With the fix the test asks through the new "remember targets" call.
- Tried to disprove: looked for a redraw that closes the question (`confirm-shown` is only set false at `main_window.slint:755, 1173, 4260, 4273`: Esc, answer, dismiss, Cancel) and for a binding that sets it from Rust (none). With two or more rows selected the selection keys are used, which are ids, so only the single-row case is wrong. Not known: no row in the plan, final5 or the December audits (greps for index, confirm, delete for good). Only read; whether a click on the Panel dismisses the in-window question on Windows was not run (if it does, the Panel route is closed and the worker-finish and Undo routes remain).

### F5. The Main window's keyboard cursor is a row number that is kept across a reload, so a change made elsewhere moves it to another item [low, S]

- Where: `main_window.rs:843` (`reload`: `self.cursor = self.cursor.min(keys.len() - 1)`; the selection and the anchor are keys and are kept by key at 830-842, the cursor is not). `main_window.rs:1780-1795` (`targets`): with one row selected or none, the action goes to `keys.get(index)`, the cursor row, not to the selected key. The Panel's `selected` is a row number too (`panel.rs:933`).
- Steps: Main window on All items or a list in newest-first order, cursor on item X (row 3). In another app copy something and press the capture hotkey, or add an item from the Panel: the new item lands at row 0. Back in Main press Delete (or Enter).
- What happens: after the redraw the cursor is on row 3, which is now the item that was above X; the Detail pane shows that item; Delete trashes it (with Undo), Enter pastes it. X is still the one selected key.
- What should happen: the cursor stays on the item it was on while that item is shown, as the selection does.
- Why no test catches it: `main_window.rs:2519` (`a_reload_drops_selected_rows_that_are_gone_and_clamps_the_cursor`) removes row 0 with the cursor on the last row, where clamping happens to land on the same item. No test adds or removes a row above the cursor.
- Smallest fix: in `reload`, remember `keys[cursor]` before the rows are rebuilt and put the cursor on its new position when it is still shown; clamp otherwise. Same in the Panel's refresh.
- Test that fails today: cursor on row 3 (key X); insert an item that sorts first; `reload`; assert `keys()[cursor()] == X`.
- Tried to disprove: the redraw does show the new cursor row, so the user can see it; that is why this is low and not medium. Not in the plan, final5 or the Decisions (greps for cursor). Only read; which of cursor and selection the row highlight follows was not measured in the running app.

### F3. Text that looks like a secret is saved in the clear by two capture paths [low, S]

- Where: `controller/use_ctl.rs:527-590` (`quick_capture_main`, the Main window's empty-state "Save from clipboard", `main_window.slint:3398-3400`, `main_binding.rs:1560`) and `use_ctl.rs:592` (`panel_drop_text`, `binding.rs:1698`). Neither calls `paste_create::looks_secret`. The sibling paths do: `controller/grab_ctl.rs:176` (capture hotkey, Panel add from clipboard), `controller/create_ctl.rs:249` (Ctrl+V), explorer save. Recent promote of plain text is a third such path.
- Steps: copy an API key or a password-manager line; open Main on an empty All items; click "Save from clipboard". Or drag the same text onto the Panel.
- What happens: a plain item, text shown in rows, search and exports. Through the hotkey the same text opens the Sensitive editor or is sealed.
- What should happen: the same check on every capture path.
- Why no test catches it: the `looks_secret` tests drive `save_clip` and paste-create only.
- Smallest fix: call the `grab_ctl` secret branch from `quick_capture_main` and `panel_drop_text` (one shared helper).
- Test that fails today: clipboard = a `looks_secret` sample; `quick_capture_main()`; assert no plain item was added.
- Tried to disprove: plan row audits-a2-16 is about the Windows clipboard-history import only. Only read.

Note, not a finding of its own: `quick_capture_main` returns with no toast when `library_changed()` fails after the save went through (`use_ctl.rs:571-573`).

## 3. Dropped candidates

- Editor save on an item trashed from another window: store returns NotFound, ItemGone toast. Handled.
- `pin()` from the palette using a stale `self.main.item`: `main_screen` calls `main_fresh`, MainModel holds all items.
- Panel marks acting on hidden rows: `marked_ids` are shown rows only, a query clears marks.
- Recent actions on a shifted row: they use stable ids, not indexes.
- File dialog re-entrancy: dialogs are async with a Done callback back on the UI thread.
- Settings written by two paths: one in-memory owner, one debounced saver, atomic write; only the start-up read also writes.
- Archive outcome arriving after a second request: op number check, stale result ignored.
- Master-password job finishing after lock: generation stamp, `invalidate_master`.
- Index cache stale after a change in another window: validated by change and usage counters.
- Queued use of a deleted item: `start_queued_use` checks `item_is_gone`.
- Typed trigger firing into the wrong state: `typed_allowed` re-checks holder and sensitivity, skips while Picker or fill form is open.
- Colour-save or quick-capture Undo erasing a made list that got later items: needs a toast-less change inside the toast's life; too contrived.
- Paste next over a list keeps the order it copied at the first press (`paste_next.rs` `peek`), so an item added mid-walk is not pasted: could not name the reset path with certainty in the time left; unproven.
- Queued Paste next skipped: known (critic-queued-use-wrong-window-or-skipped).
- Dead stack item blocks the stack: known (final5 M6); `prune_stack` exists now.
- Lock leaves the viewer picture: known (audits-a2-4).
- Paused-write edit message names the wrong cause: known (pr-leftovers-paused-edit-wrong-cause).
- (second pass) RefCell re-entrancy at body level: every controller borrow in binding.rs, main_binding.rs, settings_binding.rs and editor_binding.rs is either one statement or held only over property sets and pure text functions; `render` calls no Slint function that runs a Rust callback; dialogs are asked between two borrows (`binding.rs:626-690`, `symbol_ctl.rs:423`, `editor_ctl.rs:54`); the tray menu drops its borrow first (`tray.rs:541`). The timers that use plain `borrow_mut()` (`binding.rs:127, 1136, 1144, 1166, 1192`) would panic only if a nested message loop ran inside a controller call; found none. No path named, dropped. Needs Windows to rule out a system call that pumps messages inside a borrow.
- (second pass) `sync` holding `self.shown.borrow()` across `render` while a nested `sync` writes it: needs a synchronous callback out of `render`; none found.
- (second pass) Two writers of settings: `save_settings_if_due` is the only writer after start-up and goes through one saver; a newer build's version and unknown fields survive a round trip and a wrong-typed field falls back per field (tests at `settings.rs:2099-2150`).
- (second pass) Rebuild from backup leaves an open editor, the parked editor and the paste stack in place while erase clears them (`settings_ctl.rs:659-690` against `1066-1075`): ids survive a restore, a missing item ends in the ItemGone toast; no loss path named.
- (second pass) File drop finishing after its list was trashed (`create_ctl.rs` `drop_read_done` uses the list taken at the start): window of one file read; not pursued.
- (second pass) Bulk copy skips Sensitive rows without saying how many (`panel_select.rs:301-311`): by design, toast wording only.
- (second pass) Bulk tag or move when one target was purged elsewhere: the whole step fails with a toast (`items.rs:575`, atomically); nothing partial.
- (second pass) Tag chooser's New tag using `side_tags` position as an index into `tags`: same vector, same order (`main_window.rs:1005-1030`).
- (second pass) Group rename by row index while rows shift: focus leaving commits the rename before another window can change the list.
- (second pass) Stale `group_move` carried into a later Move: cleared when Move opens (`items.rs:71`).
- (second pass) Backup restore/delete by row index against an async rescan: listed as checked in final5.md:185.
- (second pass) Import preview answered after the file changed: Apply decodes the source again.

## 4. Weakest part

The weakest part is anything that names its target by position or holds it across a wait: the confirm questions and the cursor carry row numbers through a reload (F4, F5), the parked editor is dropped by an unrelated editor (F1), and the capture paths grew beside the recorded add path (F2, F3); each is tested one window and one step at a time. Carry ids from the moment the user points, route every add through one function that records the step and runs the secret check, and add scenario tests that change the library between "ask" and "answer" and across lock/unlock. Still unread at body level after two passes: commands.rs, item_editor.rs, recent.rs, fill.rs, picker.rs, dock_ctl.rs, symbol_ctl.rs and the row building of panel.rs and main_window.rs; RefCell re-entrancy is settled by reading only and needs a Windows run with the dialogs and tray menu open.
