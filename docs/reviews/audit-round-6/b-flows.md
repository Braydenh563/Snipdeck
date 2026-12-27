# App flows and state (suite B), snapshot e370ee29

Everything here is READ from source. Nothing was built or run (the brief forbids cargo), so no finding has been reproduced and no proposed test has been run. Paths are under `crates/snipdeck-app/src/` unless another crate is named. "Needs Windows" is said where it applies.

Counts: critical 0, high 0, medium 4, low 8. F10 to F12 come from the second pass, which also settled the four open questions in section 3a.

## 1. Coverage

| File or flow | Read | Not read, and why |
|---|---|---|
| controller.rs; controller/{use,lock,archive,settings,editor,main,recent,grab,toast,panel,palette,group,colour,dock,trigger}_ctl.rs; settings_store.rs, library.rs, views.rs, panel.rs, panel_select.rs; editor_ctl/{open,save}.rs; main_ctl/{items,editors,boards,lists,list_manager,detail}.rs | non-test code | - |
| controller/{symbol,create}_ctl.rs, item_editor.rs | non-test code, in two passes | - |
| controller/history_ctl.rs | nearly all | small gaps: undo recording belongs to another auditor |
| commands.rs, settings.rs, query_wait.rs, panel.rs, picker.rs, main_window.rs (the models) | non-test code | - |
| usecase.rs, capture.rs, recent.rs, fill.rs, index_cache.rs, paste_next.rs, ownership.rs, explorer_save.rs, archive_job.rs, hello_job.rs | non-test code | - |
| typing_worker.rs | from 60 | the first 60 lines: imports and types |
| binding.rs, binding/colours.rs, binding/lazy_rows.rs, main_binding.rs, main_binding/list_manager.rs, editor_binding.rs, settings_binding.rs, picker_binding.rs, fill_binding.rs, unlock_binding.rs, toast_binding.rs, symbols_binding.rs, dropdown_window.rs | non-test code | - |
| main.rs, platform.rs | only the parts a flow led to (saver, pause, toast window, autostart) | start-up and Win32 code: other auditor |
| snipdeck-ui/ui/main_window.slint | 740-770, 1138-1240, 1300-1325, 1395-1520, 1565-1600, 2745-2875, 2935-3050, 3150-3210, 3940-4010, 4235-4300 | layout: not this area |
| snipdeck-ui/ui/editors.slint, panel.slint | 870-925 and 1490-1545; greps | layout: not this area |
| snipdeck-platform pipeline.rs 225-340, windows/clipboard.rs 1300-1440; snipdeck-store trash.rs (greps) | as far as the flows needed | other auditors |

Flows followed: click to paste with restore; Picker to use; template with form; copy of a Sensitive item to timed clear; quick capture; edit, park and reopen; delete, Undo and Trash; bulk delete, move, tag and colour; lock, idle lock and unlock; backup rebuild, import and erase.

## 2. Findings, worst first

### F1. MEDIUM. "Delete for good?" confirms a row number, so another entry can be destroyed. No Undo

- Where: `crates/snipdeck-ui/ui/main_window.slint:1145` (`ask(kind, target)` stores a row index in `confirm-target`) and `:1168-1177` (`confirmed()` sends `item-action(ItemAction.delete-forever, target)`); `main_window.rs:1780` (`targets(index)`: `keys.get(index)` unless more than one row is selected); `controller/main_ctl/items.rs:389` (`delete_forever`). The Trash is newest first: `crates/snipdeck-store/src/trash.rs:116`.
- Steps: 1. Main window on Trash, rows B, A. 2. "Delete for good..." on row 0 (B). The dialog opens. 3. In the Panel, which stays usable, delete item C. It becomes row 0 in the Trash. 4. Press "Delete for good" in the dialog.
- Happens: C is purged. B stays. An Undo in the Panel that restores an entry shifts the rows the other way. If a selection of two rows drops to one, the code also falls back to the index.
- Should happen: only the entry the dialog was opened for is purged; if it has left the Trash, nothing is.
- Why the person does not notice: for a single item the text is "The selected item is deleted for good", with no name.
- Why no test catches it: `tests/main_controller.rs:783`, `undo_steps.rs:437` and `main_window.rs:637` purge at once; nothing changes between the question and the answer.
- Tried to disprove: the controller first reads fresh rows (`main_fresh`), which makes the index point at the NEW rows. `changed rows` in the window closes only a card tip. `dismiss-overlays` runs only when the window closes. Settings' backups page already clears its own pending "Delete for good" when its rows change, so the hazard is known there.
- Same pattern, but undoable: list delete (kind 1) and tag delete (kind 2) in the same dialog, the item menu's stored index, and the Tag manager's delete, merge and nest (`main_binding.rs:631-668`). Manage boards resolves by id and is right.
- Smallest fix: the controller keeps the target Keys when the question opens and purges those Keys on confirm. (Closing the dialog when rows change is the cheaper second choice.)
- Test that fails today: two trashed items; open the question on row 0; trash a third through the Panel; confirm; assert the first chosen id is gone and the third is still in the Trash.
- Effort S.

### F2. MEDIUM. A Sensitive copy can come back to the clipboard and stay there

- Where: `controller/use_ctl.rs:1627` (`clear_clipboard_if_due`) and `:1666-1697` (`clear_clipboard`); the timer is `binding.rs:1121` (`arm_clipboard_clear`); restore window 500 ms (`snipdeck-platform/src/pipeline.rs:32`).
- Steps: 1. Copy a Sensitive item (clear after 30 s). 2. About 29.6 s later, click an ordinary item so it pastes. 3. The clear falls due while the ordinary item is on the clipboard and the secret is held aside for the restore.
- Happens: `clear_clipboard` takes the pending clear; the text does not match, so `ours` is false and nothing is re-armed. The paste then restores the secret, and `follow_restored_clipboard` (`:1595`) finds no pending clear. The secret stays until something else is copied. A selection grab that borrows the clipboard has the same window.
- Should happen: the clear waits for the paste, then clears the restored secret.
- Why no test catches it: `tests/use_paste.rs:403` and `:1930` fire the clear after the paste is over.
- Tried to disprove: `clear_pending_clipboard_now` does drain the paste first, but only quit and lock call it. Recent, colour and symbol pastes are synchronous, so the timer cannot run inside them. The already-fixed A6 retry covers a busy clipboard only, where `ours` is true.
- Smallest fix: in `clear_clipboard_if_due`, when a paste or grab is running, move `due` on by `CLIPBOARD_CLEAR_RETRY` and return.
- Test that fails today: copy a Sensitive text; advance to just before due; begin an ordinary paste; advance past due; call `clear_clipboard_if_due`; finish the paste; advance; call it again; assert the clipboard no longer holds the secret.
- Effort S. The window is half a second per copy, so it is rare. The real restore needs Windows to confirm.

### F3. MEDIUM. Undo while the item editor is open: the row shows one text and pastes another, or the undone text is overwritten

- Where: `controller/editor_ctl/save.rs:119` (the text is written only when it differs from `slot.original_text`) and `:262-267` (the preview is always built from the text on screen). `controller/history_ctl.rs` has no guard for an open item editor. Undo is reachable from Main, the Panel, the palette and the Boards manager.
- Steps: 1. Edit A from "one" to "two", save. 2. Open the editor on A again. 3. Ctrl+Z in Main: the stored text is "one". 4. In the editor change only the title and save.
- Happens: the text is not written, but the preview is set to "two". The row says "two" and a paste gives "one". If the text was changed as well, the undone text is overwritten without a word. A non-empty trigger is written back in the same way.
- Should happen: the preview follows the stored text, and a text that changed under the editor is said before it is overwritten.
- Why no test catches it: no test changes the item's text elsewhere while the editor is open. The merge tests cover colour, tags and list, which `merge_onto` handles on purpose.
- Tried to disprove: the comment at `:262` says the preview follows the screen "when the text itself is unchanged"; that holds only if the stored text has not moved.
- Smallest fix: when `text` is None and Sensitive did not change, keep `before.preview`. When `text` is Some and the stored text is not `original_text`, stop once with a banner.
- Test that fails today: the steps above, then assert that the preview matches `item_text`.
- Effort S.

### F4. MEDIUM. A kept draft is lost without a word

Closing the window that opened the editor (Main closed, or the Panel hiding, also after a use) closes the editor and keeps a draft. Two ordinary actions then destroy it.

- (a) Sensitive: `controller/editor_ctl/open.rs:183-196`. `toggle_item_sensitive` copies `slot.fields` before `install_item_editor` restores the draft, then saves that copy. Steps: edit A, type, close Main; item menu, Sensitive. Happens: the old text is saved, tag ticks from the draft are applied unseen, the draft is deleted, and the toast says it was saved.
- (b) Pin, tag, colour: `open.rs:517-526`. A draft counts as fresh only when `draft.base == slot.stamp`, and the stamp is `updated_at`. Pin (`main_ctl/items.rs:150`, `controller/panel.rs:725`), tag (`items.rs:592`, `:860`) and colour (`panel_select.rs:394`) all move `updated_at`. Steps: edit A, type, close Main; pin A; open A. Happens: the typed text is deleted as "stale".
- Should happen: the typed text is offered again, unless the stored text itself changed.
- Why no test catches it: `tests/editor_controller.rs:1453`, `:1528` and `:1552` reopen with nothing in between, or change the content.
- Tried to disprove: an editor that is still open is raised instead (`raise_item_editor`), so this needs the parked state; the park is the documented behaviour on closing the opener.
- Smallest fix: base the stamp on the text's digest, not `updated_at`; and in `toggle_item_sensitive`, open the editor instead of saving when a draft was restored.
- Tests that fail today: park a typed draft, pin the item, reopen, expect the typed text; park a typed draft, toggle Sensitive, expect the draft not to be deleted.
- Effort S.
- Side note, low: text over 128 kB (`DRAFT_TEXT_MAX_BYTES`) or a failed draft write is also dropped silently at the park.

### F5. LOW. A shorter "Lock after" does not apply until the old wait ends

- Where: `binding.rs:1152` (`arm_idle_lock` returns while a timer runs, and the timer is a `single_shot`); `settings_binding.rs:2873` only stores the setting.
- Steps: master password on, "Lock after" 240 minutes, library open; set it to 1 minute; walk away.
- Happens: the library stays open for up to the old wait, at most 4 hours, once. `arm_clipboard_clear` (`:1121`) has the same shape.
- Should happen: it locks after 1 minute idle.
- Why no test catches it: `tests/master_password.rs:933` and later call `lock_if_idle` on the controller; none goes through the binding's timer.
- Tried to disprove: no other caller of `lock_if_idle` was found. Win+L and sleep still lock at once.
- Smallest fix: a restartable `slint::Timer`, re-armed when the new wait is shorter. Test: binding level, arm at 240, set 1, advance mock time 61 s, expect locked. Effort S.

### F6. LOW. The Undo on "Settings reset" is dead when the toast waited behind an error

- Where: `controller/panel_ctl.rs:38-48` uses `show_toast`; `controller/toast_ctl.rs:52-56` parks a non-error toast during an error's 4 s guard; `show_toast_from` (`:75-85`) later sets `settings_reset_undo` to None.
- Steps: get an error toast (a shortcut already in use); within about 4 s press Reset on a section.
- Happens: "Settings reset" with Undo appears late, and Undo does nothing. The section's values are gone.
- Why no test catches it: `tests/look_settings.rs:172` resets with no error on screen.
- Confirmed by contrast: `clear_stack` (`use_ctl.rs`) and `clear_recent_colours` (`colour_ctl.rs`) use `show_toast_now`, with a comment naming this exact problem. Reset was missed.
- Smallest fix: `show_toast_now` in `reset_settings_section`. Test: danger toast, reset, tick past the guard, `undo_settings_reset` returns Some. Effort S.

### F7. LOW. A lock during "Rebuild from backup" is undone when the rebuild ends

- Where: `controller/settings_ctl.rs:435-497` (key copied at the start), `:500-575` (`finish_rebuild`, no lock check), `:725-785` and `:796-825` (both ways of reopening); `lock_ctl.rs:851` (`lock_now`, no check for a running job). `finish_import` does check (`:914`).
- Steps: start a rebuild, press Lock now or Win+L while the worker runs.
- Happens: the library reopens unlocked. Should happen: it stays locked.
- Why no test catches it: `tests/master_password.rs:1922-1970` begins a rebuild and refuses password steps meanwhile, but locks only after the rebuild is over. Tried to disprove: `lock_now` does lock the old store, but `swap_in_fresh` opens the new one with the copied key.
- Smallest fix: note at `finish_rebuild` that the store is locked (or was locked at any later step) and call `lock_now` in `rebuild_end`. Not straight after the swap: the write that follows needs the key. Test: begin, lock, finish both steps, expect locked. Effort S.

### F8. LOW. A clear that fails at a lock is never tried again

- Where: `controller/use_ctl.rs:1686-1696`: the retry needs `!force`, and the lock calls `clear_clipboard(true)`.
- Steps: copy a Sensitive item, press Lock now while another program holds the clipboard open past the write budget (`windows/clipboard.rs:1357-1410`).
- Happens: the pending clear is dropped although the app keeps running, so the secret stays. For quit the rule is right; for a lock it is not.
- Why no test catches it: the busy-clipboard tests use the timed path. Smallest fix: allow the retry when the caller is the lock. Test: fake clipboard refuses one clear, lock, expect `clipboard_clear_wait()` to be Some. Effort S. Needs Windows to confirm how often a clear fails.

### F9. LOW. The list and board editor can put back or move what the person did not touch

- Where: `controller/main_ctl/editors.rs` (`main_editor_park`, `open_editor`, `write_editor`).
- (a) A parked list editor keeps `board_index`, not the board's id. Type in it, close Main, reorder or delete a board, reopen, Save: the list moves to another board. The combo does show it.
- (b) Save writes every field, so a sort or name changed elsewhere while the editor is open is put back. The item editor merges only what changed.
- (c) Opening the editor on list B while list A's is open drops A's typed fields without a word.
- Why no test catches it: the park tests reopen with the boards unchanged. Undo covers (a) and (b).
- Smallest fix: park the BoardId, and merge changed fields as `Fields::merge_onto` does. Test: park, move a board, reopen, expect the same board selected. Effort S.

### F10. LOW. Ctrl+E or F2 with several rows selected opens the first selected row, not the cursor row

- Where: `controller/main_ctl/items.rs:57` (`MainAction::Edit` takes `items.first()`); keys at `crates/snipdeck-ui/ui/main_window.slint:2814` and `:2868`, both with `root.cur` and no check for several rows. The item menu disables Edit in that state (`:1434`, `disabled: root.multi`), and the row buttons are hidden, so only the keyboard reaches it.
- Steps: 1. Main window, click row 2. 2. Ctrl+click row 8 (the cursor is now row 8). 3. Press F2 or Ctrl+E.
- Happens: the editor opens on row 2. With similar titles the person edits and saves the wrong item. That save has an Undo.
- Should happen: the cursor row opens, or nothing, as in the menu.
- Why no test catches it: `tests/main_controller.rs` has `enter_with_several_rows_selected_uses_the_cursor_row_not_the_first`, for `Use` only. The fix for that earlier finding computes `one` a few lines above and Edit does not use it. The one `MainAction::Edit` test (`tests/editor_controller.rs:232`) has one row.
- Tried to disprove: arrows and plain clicks replace the selection, so it takes Ctrl or Shift. No guard lies between the key and `main_action`.
- Smallest fix: `MainAction::Edit` uses `one`.
- Test that fails today: the `Use` test above with `MainAction::Edit`, asserting which item the editor holds.
- Effort S.

### F11. LOW. Undo of a Shortcuts reset from any window but Settings leaves the reset shortcuts live

- Where: `controller/toast_ctl.rs:344` (`toast_action` calls `undo_settings_reset` and drops the section it returns); `controller/panel_ctl.rs:54-68`; only `settings_binding.rs:1916-1921` (`toast_undo`) also calls `apply_section_to_host`. The same toast is drawn by Main (`main_binding.rs:1348`), the Panel (`binding.rs:1714`) and, once Settings is closed, the toast window (`toast_binding.rs:111-116`).
- Steps: 1. Give the Panel a shortcut of your own. 2. Settings > Shortcuts > Reset. 3. Close Settings; the toast "Settings reset" moves to the toast window. 4. Click Undo there.
- Happens: the stored shortcuts are the old ones and Settings shows them, but Windows still holds the defaults that Reset registered. The person's own shortcut does nothing. A restart, or pausing and resuming shortcuts, repairs it. For section 1 the text size, and for section 3 the taskbar button and the tray double click, stay reset in the same way.
- Should happen: Undo restores what is in force, wherever it is clicked.
- Why no test catches it: `tests/settings_window.rs:1391` clicks Undo in Settings only, and checks theme and program names, not shortcuts.
- Tried to disprove: the comment in `toast_action` says the other windows restore only the stored settings, "which Settings reads when it opens". Opening Settings does not register shortcuts again: the callers of `apply_hotkeys` are the row edit, Reset and Settings' own Undo. `final5.md:135` is about what Reset itself applies, not its Undo. F6 is a different fault on the same button.
- Smallest fix: `toast_action` hands back an effect with the section and old values, and the host applies it; `toast_undo` then uses the same path.
- Test that fails today: the test above for section 0, but calling `toast_action` through the toast window, then asserting the fake host's registered chords.
- Effort S to M. The registration itself needs Windows to confirm.

### F12. LOW. In a Panel search, any refresh unmarks the rows that are not in the open list

- Where: `panel.rs:400-407` (`reload` keeps a mark only if its id is in `next.items`, the items of the open list). A search shows rows of every list, and `mark` (`panel.rs:956`) accepts them.
- Steps: 1. Panel on list "Replies", search a word found in "Replies" and "Links". 2. Ctrl+click three rows, two of them from "Links". 3. Bulk bar > Colour > Red. 4. Bulk bar > Move to.
- Happens: all three turn red, but the refresh drops the two marks from "Links". Move takes one item. Any change in another window does the same between marking and acting.
- Should happen: marks last while their rows are shown. `the_bulk_bar_colours_the_marked_rows_and_no_label_clears_it` says so: "the selection stays for the next action".
- Why no test catches it: that test and `a_refresh_keeps_the_marks_of_items_still_shown` have no search.
- Tried to disprove: only typing a query or changing the list is meant to clear marks. The bulk bar shows the smaller count, so an attentive person can see it; the action then covers too little, never a wrong row.
- Smallest fix: while searching, keep a mark if the item is still in the snapshot; `marked_ids` already reads only shown rows.
- Test that fails today: search across two lists, mark one row of each, `refresh`, assert that both are marked.
- Effort S.

## 3a. Questions settled in the second pass

- Borrow panics at body level: no path found. The timers and host callbacks that use a plain `borrow_mut` (`binding.rs:127, 1136, 1144, 1166, 1192, 1742`; `settings_binding.rs:726`; the editor's `edited` and trigger callbacks; the toast window) start from the event loop with nothing borrowed. Effects run after the controller is released. Window events, drags, drops, paste ticks and dock ticks use `try_borrow_mut`; the file-read one puts its result back and tries again. The Symbols, Colours, dropdown and editor bindings release their own cell before each callback out. What reading cannot rule out: a Windows call that pumps messages while the controller is borrowed. That needs Windows.
- Deferred completions: Hello, master password, backup, import and scan results carry a ticket or stamp and are refused when it is old. Paste and typing results check the item, window and generation. The browse dialog's answer in the item editor carries no item id. It is opened with the editor as its owner window, which should stop input there; while an editor is open, opening another item only raises it (`editor_ctl/open.rs:242`), so the editor would have to close first. I found no path, and Windows must confirm that the owner window is blocked.
- Bulk actions: Main's selection holds only visible rows and leaves group headers out. Move, Tags and Paste as hold ids. Copy reads the Sensitive flag from the store and leaves Sensitive rows out. The two faults are F10 and F12.
- Two writers of settings: one writer (`SettingsSaver`). Two timers can start it, but both call the same `save_settings_if_due`. The salvage write in `paths.rs:180` happens before the saver exists. Unknown keys and a newer version survive a load and save.

## 3. Dropped candidates

- Reset of Appearance leaves the old language on screen: by design, "Follow Windows" waits for the next start (comment at `settings_binding.rs:2780`).
- Reset of section 3 leaves the old autostart argument: `platform.rs:690` corrects it at the next start, so at most one login opens the old way. Read only; needs Windows.
- Typed triggers work while the library is locked: Sensitive items are left out of them, and the lock covers only those.
- Panel bulk copy leaves out Sensitive, image and file rows and copies a template's source: `docs/reviews/v101-spec.md:48` specifies the Sensitive part. The code comment says the count tells the person, but the toast is only "Copied".
- Row buttons or Delete reaching a selection the row is not in: the buttons are hidden while several rows are selected, and a right-click selects the row first.
- Click within 120 ms of typing a short CJK query: the held query runs first by design; no realistic steps.
- The editor's "Undo last change" bringing back another item's text: `reset-tools` disables it each time an item is loaded.
- Late or stale dropdown answers: matched by token.
- Manage lists acting on a moved row: rows resolve to ids and an open delete question closes when the rows change.
- Backup deleted by row index: Settings disarms the question when its rows change.
- Group nesting and moves, dock, colour, icon and create flows: all hold ids or resolve fresh rows.

- Undo dead on "Paste stack cleared" and "Recent colours cleared": both already use `show_toast_now`.
- Picker pin or trash moving the selection: rows and selection are resolved together.
- RefCell re-entrancy (`apply(HidePanel)`, closers, `take_blur_hide`, timers with a plain `borrow_mut`): no nested loop under a borrow could be named.
- Old row index after the 120 ms query wait: `MainCore::act` runs the waiting query first.
- Blur closing the editor: `take_blur_hide` keeps it; an explicit hide closes it by design.
- IndexCache hints giving stale rows: the counters must match exactly, or everything is read again.
- Paste stack run after items were trashed, `next_use` across a lock, run resumed after Undo: pruned or refused.
- Typing worker result arriving late: `still_current` and the window check refuse it.
- Template pieces sent to another window: `in_front` is asked before each send.
- Item deleted while its editor is open: "item gone", text kept. A tag deleted while newly ticked is refused with the same wording (`SaveFailure::of` maps every NotFound but a list to ItemGone): wrong words, nothing lost.
- Trashed item used from a stale Picker: refused with a toast.
- Drop or paste of files into a list deleted meanwhile: failure toast, nothing saved.
- Bulk copy reading a Sensitive item: read from the store with the key, as designed.
- Password change racing a rebuild; restore with a master step: refused while a job runs.
- Settings written by two paths: one saver, one struct; no second writer found.
- Quick capture pressed twice, or while a paste drains: the paste ends first.
- Erase with the Picker or a fill form open: neither is reset in `erase_library`, but a use then finds no item. The text already on screen was not traced further: unproven.
- Contrast grid open while the list changes: it redraws from the shown list.

## 4. The weakest part

The weakest part is state that one window holds as a row number or a copy while another window can change the library under it: F1, F3, F4 and F9 are all that one fault. I would make every question, menu and editor hold ids, and compare the stored content at the moment of the act, starting with "Delete for good" because it is the only one with no Undo. I would then add one test helper that runs a Panel or Undo change between "open" and "confirm", and use it on every dialog and editor.
