# Audit: app flows and state (round 6). Snapshot e370ee2. Read-only; nothing was built or run.
Paths are relative to crates/snipdeck-app/src unless noted.

## 1. Coverage
| File / flow | Read | Not read, why |
|---|---|---|
| controller/use_ctl.rs, paste_next.rs | 1-135, 325-525, 560-1500; 1-140 | rest: covered by planned fixes |
| controller/editor_ctl{.rs,/open.rs,/save.rs} | all | - |
| controller/lock_ctl.rs | 250-300, 587-725, 805-891 | key derivation (other auditor) |
| controller/archive_ctl.rs, settings_ctl.rs | 40-506; 425-1100 | - |
| settings_store.rs, main.rs, paths.rs | 1-330; 1430-1580; 160-200 | - |
| index_cache.rs, panel.rs | 1-200; 342-415, 505-520, 815-840, 1025-1075 | rest of index/search: time |
| controller/panel_ctl.rs, panel_select.rs, trigger_ctl.rs | 60-200, 635-735; 40-412, 525-635; all | - |
| main_window.rs, controller/main_ctl{,/items}.rs | 740-862, 1095-1140, 1480-1815; 440-600, items 1-140 | tree/tag building: time |
| main_binding.rs, binding.rs (targeted), main_window.slint (menus, keys, Recent) | ranges around the findings | RefCell re-entrancy NOT audited systematically |
| binding.rs, main_binding.rs, settings_binding.rs | RefCell ranges (binding 525-735, 887-945, 1895-2000; main_binding 243-290); settings handlers 1800-2160, 2300-2600; scripted borrow scans over all *.rs | rest of the three files: not read line by line |
| controller/create_ctl, grab_ctl, screen_clip_ctl, eyedrop_ctl, drop_read.rs, editor_binding browse | all / deferred paths | - |
| usecase.rs, commands_ctl.rs, symbol_ctl.rs, recent.rs, recent_ctl.rs, use_ctl fill + stack | non-test code (recent_ctl 25-145, 280-528; symbol_ctl 30-200, 355-619) | commands.rs table (1,576 lines): call sites only |
| controller/group_ctl.rs, main_ctl/items.rs (bulk) | group_ctl 1-200, 284-485 and targeted ranges; items 29-1062 | group_ctl nest/move/delete bodies partial |
| item_editor.rs, fill.rs, settings.rs | read_source; fill via controller entry points; serde/salvage greps | pure model/validation bodies NOT read |
| panel.rs row building, dock_ctl.rs, views.rs, command_binding.rs | greps (sensitive/title paths, item/index use in dock_ctl) | NOT read line by line; palette_ctl, colour_ctl/colour_main, main_ctl boards/lists not read |

Ten flows traced: Panel use; Picker take; template fill; paste next; quick add / capture; typed trigger; item editor; lock/unlock; import/restore/rebuild; Main and Panel item actions (incl. bulk).

## 2. Findings (worst first)

### F1. HIGH (security): a finishing "Rebuild from backup" re-opens a library that was locked while it ran
- Where: controller/settings_ctl.rs:435-482 (`begin_rebuild_from_backup` duplicates the data key into `Carry.for_fresh` / `for_original` before the worker starts); `finish_rebuild` (:500ff) has no lock check; `swap_in_fresh` (~:725-815) does `adopt_key_record` + `open_with_key`; `reopen_original` (~:1090) opens with `original_key`. `lock_now` (controller/lock_ctl.rs:851-890) does not touch a running archive job.
- Steps: master password set; Settings > Rebuild from backup on a large library; while the worker reads, press Win+L (binding.rs session_locked), use tray Lock, or let the idle time pass; walk away.
- Happens: the rebuild finishes and the store is unlocked again with the pre-made key copy. Sensitive items can be revealed, copied and pasted with no password.
- Should: stay locked. `finish_import` already does this (settings_ctl.rs ~:914, `copy_blocked_by_lock`).
- Why no test: tests/master_password.rs `rebuilding_from_a_backup_refuses_while_the_library_is_locked` covers only a lock present at the start. The `unchanged` check compares the key record, which a lock does not change.
- Fix: in `finish_rebuild`, if `library_locked()`, abort (remove salvage, toast) before any swap; make `reopen_original` not use the key when locked meanwhile (also covers the Apply-phase rollback, where a lock can arrive too).
- Failing test: begin a rebuild that returns `Begun::Job`, `lock_now()`, run and finish the job, assert `!store.is_unlocked()`.
- Effort S. Read only; Win+L path needs Windows.
- Disproof tried: the job is off-thread whenever the store has a folder lock (archive_ctl.rs:224-236); no archive guard in `lock_now`'s callers.

### F2. MEDIUM (wrong target, data loss): Main window keeps the keyboard cursor at an index when rows move, so Delete / Enter act on a different row than the selected one
- Where: main_window.rs ~:849 (`reload`: `self.cursor = self.cursor.min(len-1)`, while `selected` is kept by key); `targets()` :1780 returns the cursor row when at most one row is selected; controller/main_ctl/items.rs:29-47; snipdeck-ui/ui/main_window.slint:1201 (arrow keys select the cursor row), :2871 (Delete -> `act(delete, root.cur)`).
- Steps A: open a list sorted by Recently used (or Most used; or Name, then rename through the editor). Arrow down to item X, press Enter. X moves up; it stays selected, but the cursor stays at the old index, now item Y. Press Delete (or Enter).
- Happens: Y is trashed (or pasted/copied) while X is the selected card. Same after another path adds or removes a row above (global capture, Panel delete/pin).
- Should: the cursor follows its item, as the Panel's selection does and as `move` does here ("the cursor follows the item").
- Recent section, same cause, worse: main_binding.rs:2144 replaces `recent_rows` without moving `recent-cursor`. Arrow to an entry, copy something in another app, come back, press Delete: the neighbour is deleted permanently (`delete_recent`, no Undo), or Enter copies the wrong text. The Panel fixed exactly this (binding.rs:2179-2218, `cursor_after`); Main did not get it.
- Why no test: cursor-follow tests cover moves, copies and groups, not a re-sort from a use or a rows-added reload; `recent_cursor_tests` covers only the Panel helper.
- Fix: in `MainModel::reload` remember `keys()[cursor]` and re-find it (fallback: clamp); in main_binding call `binding::cursor_after` for `recent-cursor` (needs the property exposed `in-out`).
- Failing test: RecentlyUsed-sorted list, `main_select(2, Replace)`, use that item, assert `main_screen().rows[cursor]` is still it; then `main_action(Delete, cursor)` trashes it.
- Effort S. Mitigation that keeps it MEDIUM: the cursor ring (when keyboard focus shows) moves to the other card, and item Delete has Undo. Screen-reader users get no announcement of the change. Needs the running app to confirm the focus ring/selection look.

### F3. MEDIUM (data loss): the parked sensitive editor's typed text is thrown away if another item editor is open at unlock
- Where: controller/editor_ctl.rs:583-589: `self.parked_editor.take()` first, then `if self.item_editor.is_some() { return false; }`; the sealed text is dropped. controller/lock_ctl.rs ~:678, ~:693 ignore the result (password change/remove: no message at all).
- Steps: edit a sensitive item and type; the library locks (toast says the edit is kept); while locked open a new item or a non-sensitive item's editor; unlock.
- Happens: the typed secret is gone for good (~:703-720 toasts "editor closed" on the plain unlock path only).
- Should: keep it parked until the other editor closes, or raise it first.
- Why no test: tests/master_password.rs parked-editor tests cover erase, item gone and password change, never a second editor.
- Fix: check `item_editor.is_some()` before `take()`, and call restore again when that editor saves/cancels.
- Failing test: park; open a plain editor; unlock; close it; assert the parked text returns.
- Effort S. Read only.

### F4. LOW: saving the editor after an Undo elsewhere writes a card preview from the stale on-screen text
- Where: controller/editor_ctl/save.rs: `let shown = text.as_deref().unwrap_or(&input.content); item.preview = preview_of(..)`.
- Steps: change an item's text (A -> B), open its editor (shows B), Ctrl+Z in Panel/Main (stored text back to A), change only the title in the editor and save.
- Happens: content stays A (text is `None`, unchanged), preview is computed from B. Undo of an edit is not blocked by an open editor (no `item_editor` check in history_ctl.rs).
- Should: preview derived from the stored text when the text was not changed. No test combines undo with an open editor.
- Fix: keep `before.preview` when `text` is `None` and sensitivity is unchanged. Test: the steps above, assert preview matches content. Effort S. Read only.

## 3. Dropped candidates
- Queued use pasting into the wrong window / paste-next skip: already planned.
- Stack fill form rebuilt by paste next: planned.
- Fill form submitted after its template changed or was deleted: answers go by name, reopens or errors; safe.
- Paste-next walking items moved/unpinned after the run started: by design (order is copied).
- Editor save overwriting colour/tag/list changed elsewhere: `Fields::merge_onto` guards it.
- Editor on an item trashed meanwhile: ItemGone keeps the editor open.
- Import/Restore finishing after a lock: `copy_blocked_by_lock` guards `finish_import`.
- Panel bulk actions on filtered/hidden marked rows: only visible rows; multi-copy skips Sensitive.
- Panel selection jumping on refresh: follows item id. Panel Recent cursor: follows id (binding.rs:2179).
- Recent row menu acting on another entry after a new copy: the menu holds the entry id (main_window.slint:1370, :3914).
- Typed trigger for a reassigned/Sensitive item or with Picker/fill open: `typed_allowed` guards it.
- Settings corrupted / concurrent writes: atomic write, corrupt file set aside; nested-unknown-field and .bad overwrite already planned.
- Stale state after Erase library: cleared; an open fill form only errors on submit.
- Writes paused during restore: planned.
- Main item menu holding a row index while rows move: window too narrow to give reliable steps (same root as F2; F2's fix should carry an id here too).

## 4. Weakest part
State held by position or by a pre-made capability that outlives the moment it was taken: Main's cursors (F2) and the archive job's carried keys and held editor (F1, F3). The Panel already solved the first by re-anchoring on ids, so Main should reuse that, and every deferred completion should re-check the lock as `finish_import` does, ideally through one shared "may this finish?" gate with a lock epoch.

## Follow-up pass findings (read-only; nothing built or run)

### F5 MEDIUM: Main Trash "Delete for good" confirmation holds a row index, so another window can swap the target
- Where: snipdeck-ui/ui/main_window.slint `ask(kind,target)` ~1143 stores the row index; `confirmed()` ~1170-1185 sends `ItemAction.delete-forever, target`; main_window.rs `targets()` ~1780 returns `keys[index]` when at most one row is selected (the selected key is ignored); Trash is newest first (store trash.rs:116 `ORDER BY deleted_at DESC`); items.rs purge is permanent.
- Steps: Main > Trash, select a row, press Delete (confirm opens, body does not name the item). In the Panel delete any item (or undo a delete). Back in Main click the confirm button.
- Happens: the entry now at that index (for row 0, the item just deleted in the Panel) is purged, no Undo. Should: purge the entry asked about, or close the dialog.
- Why no test: tests call main_action right after selecting; nothing mutates the trash between ask and confirm.
- Fix (S): remember the row key when asking and resolve it on confirm (close the dialog if gone). Test: trash B, select it in Trash, trash C, confirm index 0, assert B is purged and C remains.
- Disproof tried: multi-selection (>1) is by key and safe; confirm is reset only by Cancel/confirm/dismiss. Needs a running Windows build to confirm both windows can be used with the dialog open.

### F6 MEDIUM: Undo of "Settings reset" from the Panel or Main restores shortcuts in the file but does not re-register them
- Where: controller/toast_ctl.rs ~340 toast_action -> panel_ctl.rs:38-70 undo_settings_reset; only settings_binding.rs:1915-1945 (Settings window toast_undo) calls apply_section_to_host/apply_hotkeys. wording.rs ~751 offers "Undo" for SettingsReset in every window.
- Steps: Settings > Shortcuts > Reset this section; click Undo on the toast shown in the Panel or Main.
- Happens: stored settings and shown chords are the custom ones again, the OS registrations stay the defaults until restart (custom shortcuts dead, defaults fire). Text size / taskbar / tray double-click sections are also not re-applied to the host. Should: the host matches the restored settings.
- Why no test: tests undo through SettingsBinding only.
- Fix (S/M): have the undo emit a host effect (as the tray_chords sink does) so every window applies it. Test: reset section 0, call Controller::toast_action, assert the fake hotkey backend holds the custom chords.
- Disproof tried: update_settings documents that hotkeys are not re-registered there; apply_hotkeys has no other caller besides startup.

### F7 MEDIUM: "Sensitive" in an item's row menu discards that item's unsaved editor draft and applies the draft's tags
- Where: controller/editor_ctl/open.rs:183-196 toggle_item_sensitive: `input = slot.fields.clone()` is taken BEFORE install_item_editor(slot), which runs restore_draft (open.rs:509-571) and rewrites slot.fields and slot.tags; item_editor_save(&input) then writes the stored values with the draft's ticked tags (save.rs resolve_tags(slot), including new draft tags) and on success clear_draft removes the draft (save.rs:46, editor_ctl.rs:758).
- Steps: edit a text item, type changes and tick a tag, close the Main window (the editor is parked into a draft, "opening the item again restores it") or lose the app to a crash after the 2 s tick. Later right-click the item > Sensitive.
- Happens: the typed title/text is deleted for good; the draft's tag ticks are saved to the item although the user never pressed Save. Should: the toggle changes only Sensitive and leaves (or, for privacy, removes only after telling) the draft.
- Why no test: no test toggles Sensitive with a draft on disk.
- Fix (S): build the toggle slot with no_draft = true (restore_draft and clear_draft skipped), then clear the draft only when turning Sensitive on, ideally after a confirm. Test: park an editor with changed text and a ticked tag, call toggle_item_sensitive, assert tags unchanged and draft still loads (toggle off->on case: decide and assert).
- Disproof tried: restore_draft keeps the draft when its base equals updated_at, which is exactly the parked case; no_draft is false for existing_slot.

### F8 LOW: copying several items silently leaves out Sensitive, image and file entries and says just "Copied"
- Where: controller/panel_select.rs:283-333 `copy_items`: Sensitive ids are skipped, ids with no text add nothing, toast is `ToastMessage::Copied` with no count. Its doc comment says the omission is "said so by the count"; there is no count.
- Steps: mark three items, one Sensitive (or a picture); Copy; paste.
- Happens: the pasted block has fewer entries than were marked, with no sign. Should: say how many were left out.
- Why no test: tests assert clipboard content, not that the omission is reported.
- Fix (S): count the skipped ids and use a toast that names the number. Test: copy [plain, sensitive], assert the toast differs from plain "Copied".

## Follow-up: what was settled
- RefCell borrow panics: none found (nested callbacks use try_borrow_mut; file dialogs run with no borrow held; session_locked is posted through the event loop). Scan was pattern-based plus targeted reading, not a proof.
- Deferred completions: only F1 lacks a needed lock re-check; create/drop/grab/clip answers are refused by the store or need ensure_key.
- Two settings writers: one in-memory copy, all writes through update_settings; no lost-update path (F6 is a host-sync gap, not a lost write).
- Bulk actions: act on visible selected keys only; a locked Sensitive row rolls the whole duplicate back; see F8 and F5.

## Follow-up dropped candidates
- "Save as Sensitive" on a Recent image/file ignoring the flag: the menu hides that entry for non-text.
- Editor Browse answer applying to a replaced editor: dialog is owned by the editor window.
- Drop-read result into a list trashed meanwhile: store require_list refuses; blobs protected.
- Group inline rename and tag/list/board delete confirms hold a row index: undoable, and no reliable way to move rows without a running app.
- Moving a group chooser leaking into ordinary Move: cleared on chooser open (main_ctl/items.rs:71).
- Main row context menu acting by index while rows move: not verified on a running build.
- Fill form open while its item is trashed or the library erased: submit fails with a toast.
