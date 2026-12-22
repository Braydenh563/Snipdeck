# Area: data and secrets (suite B)

Snapshot e370ee2. Two passes. Everything here is from reading; no Snipdeck code was run (cargo was not allowed). The one thing executed is a small Python script against plain SQLite for F6. So every "test that fails today" is unproven until someone runs it. Nothing below needs Windows to confirm unless a finding says so.
Counts: 0 critical, 0 high, 3 medium, 4 low. F6 and F7 are from the second pass.

## 1. Coverage

| File or flow | Read | Not read, why |
|---|---|---|
| app controller/history_ctl.rs, controller/editor_ctl.rs, editor_ctl/save.rs, main_ctl/items.rs, lock_ctl.rs, lock_ctl/hello_ctl.rs | whole (non-test) | - |
| app history.rs, hello_job.rs | code; doc comments partly | tests |
| app unlock_binding.rs | about line 40 to near the end | last part of `UnlockUi` |
| app drafts.rs | save, load, clear, zeroing | header, tests |
| app maintenance.rs | `tick` to `spawn_backup`, constants | most tests: grep only |
| app controller/archive_ctl.rs 185-420, archive_job.rs 295-600, headless.rs 60-125, settings_ctl.rs 435-465 | ranges named | the rest: import and restore flow, not needed for the export and backup question |
| app main_ctl/boards.rs 100-364, main_ctl/lists.rs 80-400, main_ctl/editors.rs 230-520, create_ctl.rs 60-500, panel_select.rs 100-635, settings_ctl.rs 930-1100, colour_ctl.rs 480-620 | ranges named | the rest: not on the write or undo path |
| store trash.rs, items.rs, keys.rs, groups.rs, triggers.rs, tags.rs, fts.rs, aside.rs | whole (non-test) | - |
| store crypto/envelope, aead, key, history, keyring | whole (non-test) | - |
| store batch.rs 1-460, boards.rs first half, repo.rs traits | ranges named | the rest of each: time |
| store recent.rs | 40-215, 560-640, 690-1046 | 215-560 and 640-690 only partly |
| store blobs.rs | `mark`, `rewind`, `put`, `read`, `remove`, `list`, `write_atomically` | tests |
| store store.rs | open, reader, writer, snapshot, close, GC, release, hold, checkpoint, configure | the rest: skimmed |
| store crypto/hello.rs, provider.rs, error.rs; codec.rs, rank.rs; migrations.rs | whole (non-test) | - |
| store schema.rs | whole, V1 to V19 DDL | - |
| app index_cache.rs, group_ctl.rs, grab_ctl.rs, recent_ctl.rs, use_ctl.rs | **grep only** (`ensure_key` callers, `forget_recent`) | time |
| portable export.rs 20-130, 145-600; backup.rs 1-470 | ranges named | the rest: not on the path of a sensitive payload |
| portable plan.rs 60-110; plan.rs and import.rs elsewhere | the range; **grep only** for `sensitive`/`encrypted` elsewhere | the import side was asked about only as far as sealed writes |

Known-list check: candidates were grepped in docs/plans, docs/reviews, .claude/audit and .claude/now.md. The plan file was read with long lines cut at 500 characters.

## 2. Findings

### F1. MEDIUM (data loss). Undo of an Add erases an item that is sitting in the Trash, for good
Where: `snipdeck-app/src/controller/history_ctl.rs` `undo_step` (line 624), `keep_made` (215), `undo_changes_for` (837), `erase` (107), `prune_history` (713); `main_ctl/items.rs` `purge_entries` (396).

Steps:
1. Add item X (history: "Add X"). Have any other item Y.
2. Select X and Y, press Delete. This is one step, `Trash[X, Y]`.
3. Open the Trash, pick Y only, "Delete for good".
4. Press Ctrl+Z.

What happens: the purge of Y runs `prune_history`. The bulk delete step needs Y, which is no longer stored, so the whole step goes, X's half included. "Add X" stays, because `is_stored(X)` is true for a trashed item. Undo then takes "Add X": `keep_made` gives `None` because `store.item(X)` fails for a trashed item; `live` is empty, so `to_trash` is false; the change becomes `Erase([X])`, and `erase` tries `purge_entry` first, which succeeds. X and its blobs are gone, there is no Redo copy (`made` is `None`), and the toast reports a plain undo.
Should happen: Undo never removes something from the Trash for good. X stays there, or comes back.

Same class, read only: an import undo. `all_imported` (in `undo_targets`, 741) and `store.items(list)` look at live items only. An item of the user's own that was trashed on its own inside an imported list is not seen, so the list is erased with it. This needs the newer steps for that item to have been pruned first.

Why no test catches it: `tests/undo_steps.rs:428` (LIBRARY-38) checks that a purge keeps unrelated steps, with single deletes only. No test undoes an older creation after half of a bulk delete was purged.
Disproof tried: with a single delete, the newer Trash step is on top and is undone first, so X is live again; only the pruned bulk step opens the path. The `to_trash` guard (audit 4 M5) needs a live target. The comment "with none left, Erase handles what is gone" shows the trashed-but-stored case was not considered.
Smallest fix (S): in `undo_step`, a creation target that is stored but not live is left out of the erase; with nothing left, drop the step and say so. Better as well: `prune_history` trims the purged target out of a bulk `Trash`/`Restore` change instead of dropping the step, so Ctrl+Z restores X.
Test: add X and Y, bulk delete, purge Y, `undo()`; assert `is_stored(Trashable::Item(X))`. Effort S (M with the trim).

### F2. MEDIUM (typed text lost). A sensitive editor parked by the lock is thrown away if another item editor is open at unlock
Where: `controller/editor_ctl.rs:583-590` `restore_parked_editor`; callers `controller/lock_ctl.rs:678`, `:693`, `:710`.

Steps:
1. Set a master password. Open a sensitive item and type; do not save.
2. The library locks (idle or Lock now). The app says the text is kept and comes back at unlock.
3. While locked, open New item or a plain item's editor. This is allowed.
4. Unlock. Turning on Sensitive in the second editor and saving asks for the unlock itself, so the app can lead the user here.

What happens: `self.parked_editor.take()` runs before the `item_editor.is_some()` check, so the early `return false` drops the sealed text. On a normal unlock the toast says the item was closed without saving, against the earlier promise. When the password is changed or removed from the locked library, the return value is ignored and nothing is said.
Should happen: the text stays parked and comes back when the open editor closes.

Why no test catches it: `tests/master_password.rs:1149-1210` restores with no other editor open.
Disproof tried: the doc comment names "another editor is open now" as a `false` case, so the drop is known to the code, but no Decision or plan row accepts the loss. Audit A2-3 covered only the missing restore in Change/Remove. Sensitive text never goes to a draft file, so there is no second copy.
Smallest fix (S/M): check `item_editor` before `take()`; try the restore again when an item editor closes while unlocked; use the return value in Change and Remove.
Test: type in a sensitive editor, lock, open New item, unlock, cancel it; assert the editor is back with the typed text. Effort S/M.

### F6. MEDIUM (UI freeze of 5 s; plain text left in the WAL). Clearing old content while a backup or export reads the library
Where: `snipdeck-store/src/store.rs:989` `checkpoint` (result thrown away) with the 5 s `busy_timeout` of the main connection; `snipdeck-app/src/maintenance.rs:409` `tick`, which starts the backup (429) and then purges the Trash (456); `controller/archive_ctl.rs:361` `finish_archive`.

Steps, no timing needed: have an entry in the Trash that is older than the "Days in the Trash" setting; start Snipdeck at least 6 hours after its last run. Two seconds after the start the maintenance tick runs.
Steps by hand: start "Back up now" or an export of a library with large files; while it runs, mark an item Sensitive, edit a sensitive item, or use "Delete for good".

What happens: `begin_daily_backup` opens the worker's connection and its read snapshot on the UI thread (`Source::open`). The worker is only started after `tick` returns. In the same tick `purge_trash` deletes the expired entries and asks for `PRAGMA wal_checkpoint(TRUNCATE)`. That waits for the reader, which cannot finish because the worker has not started. So the UI thread stands still for the full 5 s, hotkeys and paste included, then the checkpoint gives up in silence. It happens on each such start with something expired: for someone who deletes things most days, most days. In the by-hand case the freeze lasts until the job ends, at most 5 s per change.
Afterwards the old page images stay on disk: in `snipdeck.db-wal`, or in `snipdeck.db` itself if the log was empty when the snapshot was taken. `finish_archive` ends the hold on blob files but does not repeat the checkpoint. The text goes at the next checkpoint that succeeds, or at a clean close.
Should happen: no wait on the UI thread, and the checkpoint is made up when the reader closes. `docs/crypto.md:175` says there is no other connection; that stopped being true when backups moved to a worker.

Evidence: a Python script on plain SQLite 3.55.0 (WAL, `secure_delete=ON`, 5 s timeout, one reader in a snapshot, the writer deletes a marked row). The checkpoint returned busy after 5.01 s in both cases. The marker was still in the log in one case and in the database file in the other, and three more small commits did not remove it. That is the same pragma, but not Snipdeck and not its bundled SQLite.
Why no test catches it: `tests/remanence.rs` has no second reader; the maintenance unit tests use `FakeJobs`, and none I saw in `tests/archive_jobs.rs` purges in the tick that starts a backup.
Disproof tried: `hold_blob_release` covers blob files only; writes are paused for an import, not for a backup or export; with nothing expired, no checkpoint is asked for. SPEC DATA-24 (:299) defers the purge's own cost, not this wait. A2-12 is about Recent never asking for a checkpoint; its planned fix adds more callers of this one, so do F6 first.
Smallest fix (S): in `tick`, purge and sweep before the backup starts. In the store, while the hold is on, do not checkpoint but note that one is owed, and run it in `hold_blob_release(false)`. Correct crypto.md. The Help window's reader needs the same care: use no busy wait for this pragma.
Test: open a disk library with an expired Trash entry, run `maintenance::run`, and assert that the call is not blocked by the job's own snapshot (no checkpoint attempted while held). Then finish the job and assert that `-wal` and the database hold no marker text. Effort S.

### F3. LOW. Undo of a restored list, then a second restore, brings the list back empty
Where: `main_ctl/items.rs:291` (`b.keep_list_items(*list, *list, &[])`), written in `main_ctl/boards.rs:360`.
Steps: delete a list and keep its items (they move to another list); restore it from the Trash (items come back); Ctrl+Z; restore it from the Trash again.
What happens: the first restore spends the record of which items belonged to the list. Undo trashes the list and moves the items away, but does not write the record again. The second restore gives an empty list. Those two calls are the only app writers of the record.
Should happen: the second restore works like the first. No item is lost; they stay in the other list, and Redo in place of step 4 works.
Why no test catches it: the store test (`tests/trash.rs:579`) covers the record, and the app tests that keep items delete once; a grep of the `ListContents::Keep` tests showed none that restores twice around an Undo, but I did not read them all.
Fix (S): put the spent record in the Restore step and write it back on undo. Test: the steps above; assert the list has its items.

### F4. LOW (memory only). Undo history keeps an item's plain text after it becomes Sensitive, and through a lock
Where: `controller/editor_ctl/save.rs:424-475` `edit_step`; `history.rs:18` ("A lock keeps it: the steps hold no sensitive text").
Steps: save a plain item, edit its text (the step holds old and new text), mark it Sensitive without touching the text, lock.
What happens: the text-edit step still holds both full texts. The "mark Sensitive" step takes the `new_text == None` branch, so it is an ordinary `Update` whose `before.item` carries the plain preview. `lock_now` does not touch the history; `clear_history` is called only by erase library.
Should happen: what the module says. `docs/reviews/audit-2026-12-20-security.md:115` repeats the claim, so it has been relied on. The text was plain when typed, and reading it needs access to the process memory; the store itself does scrub its copies at this moment.
Why no test catches it: tests cover text edits of an already sensitive item (the Barrier), not older steps of an item that becomes one.
Fix (S): when an item becomes Sensitive, turn its older text-holding steps into Barriers and blank the preview in the new step. The cost is that those steps can no longer be undone. Test: assert that no step holds the marker text after the change.

### F5. LOW. One unreadable sensitive item blocks every change or removal of the master password
Where: `snipdeck-store/src/keys.rs:108-129` `reseal_in_transaction`, the `?` on `items::decrypt_formats`; `controller/lock_ctl.rs:671` and `:686` map the error to `MasterProblem::Failed`.
Steps: hold a sensitive text item over the inline limit, so its envelope is a file in `blobs/`; lose or damage that file (antivirus quarantine, a bad restore of the folder); change the master password.
What happens: the loop covers every `encrypted = 1` row, trashed ones too, and the first failure rolls everything back. The user sees "The library could not be unlocked or changed. Nothing was changed." with no item named, on every try. Someone changing a leaked password is stuck until they find the item and purge it.
Should happen: the message names the item, or the change goes on and leaves that row as it is. Rolling back is safe, and nothing is lost by it. Recent rows already tolerate this: LOW-2 in security-v1.md made unreadable rows skippable.
Why no test catches it: `snipdeck-store/tests/crypto.rs` rotates healthy libraries and tries a wrong key; I saw no damaged payload case.
Fix (S for the message, M for skipping; the old key stays in the key history, so a skipped row could be opened if its file came back, but reads would have to try older keys). Test: delete the blob of a sensitive item, rotate, assert the error names the item.

### F7. LOW. The sweep of orphaned blob files is skipped, and noted as done, when it falls due together with the backup
Where: `maintenance.rs:467-470`; `snipdeck-store/src/store.rs` `gc_blobs` (first lines: returns an empty report while the hold is on or writes are paused); `archive_ctl.rs` `begin_running` turns the hold on.
Steps: use Snipdeck in sessions shorter than 6 hours, each started at least 6 hours after the last backup (a PC used in the evenings). Paste a large image into a new item and close the editor without saving.
What happens: such a session has one maintenance tick, 2 s after the start. The backup is always due then and takes the hold, so the sweep returns "0 deleted", and `last_gc` is set to now. With this use the sweep never runs. In longer sessions it depends on which tick it falls on; each clash costs another 24 hours. The app log says "0 unused blob files deleted".
Should happen: a skipped sweep stays due. The comment in `gc_blobs` ("the next sweep collects them") and SPEC :308 ("freed at the next restart") rely on it, and so does crypto.md:177 for a plain-text file of a now sensitive item that could not be deleted at once. This brings back most of fable-analysis B2 (no production caller).
Why no test catches it: the scheduler tests use `FakeJobs`, whose sweep always runs; the store tests sweep without a hold.
Disproof tried: `finish_archive` releases only files queued during the hold, not older orphans. Nothing else calls `sweep_blobs`. No item is lost: the harm is disk use, and leftover plain text after a crash or a locked file.
Fix (S): let `gc_blobs` say that it was held, and leave `last_gc` alone then; running the sweep before the backup in `tick` (as for F6) removes the usual clash. A late sweep should also zero what it deletes, since it cannot know which orphans were sensitive (it now passes `scrub = false`).
Test: put an orphan blob older than the grace period in a disk library with nothing run yet, call `maintenance::run`, and assert that the file is gone or `last_gc` is still unset. Effort S.

## 2b. Questions settled in the second pass (by reading)
- **Can a Sensitive item's plain text reach an export or a backup? No path found.** `export.rs` has three policies. Skip leaves the item out. Encrypt seals every payload under the key, bound to item and slot. Sealed copies the stored envelopes, leaves out rows with `encrypted = 0`, and refuses bytes without the envelope mark. The preview is left out. The unfinished `.part` file holds the same sealed bytes. Backups use Encrypt with a key and Sealed without one (`backup.rs:339`); a locked export and the headless backup use Skip and report the number. Titles, tag names, group name and source app of a sensitive item do go in readable, which is documented. The import side was only grepped.
- **Crash or full disk during a key rotation: safe.** Payloads, Recent rows, key record and key history change in one transaction. An error rolls back, drops the new files and keeps the old key. A crash before the commit leaves the old state, one after it the new state; either way only encrypted orphans remain. New blob files are flushed before the rename, and `synchronous=FULL` means a power cut cannot undo a commit whose old files were already deleted.
- **WAL and free pages after an item becomes Sensitive.** Freed pages and the search index are zeroed (`secure_delete` on every connection, FTS secure-delete, temp store in memory), and the log is cut after the commit. The hole is F6. A crash between commit and cut is documented.
- **Order under moves and undo.** There are no concurrent moves: one writer on the UI thread, and the import's second writer runs only while the first is paused. Ranks stay unique through a renumber. A move of several items is recorded item by item and undone in reverse, so a block comes back in order. The one weak spot is the stale rank after a renumber (plan row `pr-leftovers-undo-seat-rank-stale`); I checked its planned fix against moves of several items and it holds.

## 3. Dropped candidates
- Plain blob written first for a sensitive Image or File (`editor_ctl.rs:835-837` uses `put`): the editor allows Sensitive on text kinds only, and rollback scrubs (`blobs.rs:177`).
- Undo of a new list or board: recorded so that it only goes to the Trash.
- Undo of an edit resetting use counts: `update_item` does not write them.
- Tag index mismatch between `side_tags` and `tags`: same order on both sides.
- Undo of a duplicate with one copy trashed; undo of an Add inside a trashed list: no loss (the second does nothing).
- Undo from the import toast after adding an own item: the toast is replaced first, and `undo_targets` keeps the list.
- Barrier plus import list: `all_imported` is false, so the list stays.
- Envelope, nonce, AAD, KDF bounds, record parsing: random 24-byte nonces, slot-bound AAD and bounded parameters; no fault found by reading.
- Password change from a locked library with a wrong key: `opens_a_payload` refuses it, and a failed decrypt rolls back.
- Group runs, trigger loss on Sensitive, aside/rebuild recovery, clock jump in the Trash purge, erase library: guards found for each.
- Stale plain draft when the text grows over the draft limit and is then marked Sensitive: autosave returns before the clear, but save and cancel clear it; only a crash in between leaves it.
- Recent entries no longer matching re-copied text after a password change (hash is keyed again): a duplicate row at worst.
- Already in the plan or closed: undo-seat rank staleness, tag name keys, format fallback to text, undo byte budget, Recent rotation deletes, Recent WAL checkpoint, `viewer_pics`, KeyUnavailable wording, `open_with_key` check.

Second pass:
- Cascade deletes during the V13 and V18 table rebuilds: foreign keys are off there and checked before the commit.
- Plain text and old key records in `.pre-vN.bak` copies: documented and in the plan.
- Password change while a backup reads: the reader has its own snapshot and key copy, and the old files are held.
- Windows Hello record copied, edited or expired: bound to the key record and unlock time, 7-day limit checked first; damaged text just means no Hello.
- Plain text that looks like an envelope in a Sealed backup: left out by the `encrypted` column.
- Unlocking while an import writes gives the general "could not be unlocked or changed" message (`lock_ctl.rs` `writes_paused` branch): same class as plan row `pr-leftovers-paused-edit-wrong-cause`. That row's fix works on toasts, so it would not reach the password window; widen it by one case.

## 4. Weakest part
The weakest part is the undo history's view of "what still exists": pruning asks whether a thing is stored, undo asks whether it is live, and an item in the Trash falls between the two (F1). I would give the store one three-way answer (live, in the Trash, gone), make `undo_step`, `undo_targets` and `prune_history` all use it, and forbid `Erase` on anything already in the Trash. Then I would add a random-sequence test over add, bulk delete, partial purge, restore, undo and redo that asserts only "Delete for good" and undoing a live creation can ever lower the stored item count.
