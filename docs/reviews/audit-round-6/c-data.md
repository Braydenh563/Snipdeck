# Data and secrets audit (commit e370ee29). Everything here is from reading code; nothing was run.

## 1. Coverage
| File / flow | Read | Not read, and why |
|---|---|---|
| app history.rs | 1-400, 400-800, 800-~900 (comments stripped) | rest is accessors/tests |
| app controller/history_ctl.rs | all | - |
| app editor_ctl/save.rs | all | - |
| app editor_ctl.rs, editor_ctl/open.rs | outline, 350-375, 595-625, open_new_item | rest: time |
| app main_ctl/items.rs (pin, duplicate, trash, restore, purge, move, tag, undo, empty) | 135-615, 952-1045 | tag create/merge/nest bodies |
| app main_ctl/boards.rs delete-list, lists.rs, editors.rs, panel.rs list menu, panel_ctl.rs moves, panel_select.rs, group_ctl.rs (create, ungroup, nest, drop, move) | ranged | group_ctl rename/move-to-list bodies |
| app lock_ctl.rs (lock/unlock end), settings_ctl.rs (import end, erase), maintenance.rs tick | ranged | rest (earlier audits read lock_ctl whole) |
| store items.rs (write paths), trash.rs, batch.rs (Post, transaction), fts.rs, groups.rs (prune, heal, restore, delete), crypto/history.rs, crypto/aead.rs | ranged | - |
| Second pass, store: keys.rs, crypto/keyring.rs, envelope.rs, hello.rs, provider.rs, key.rs, crypto.rs, codec.rs, boards.rs, triggers.rs, rank.rs, blobs.rs (all non-test code, comments stripped); recent.rs (from line 60 of the stripped file: types, sealing, reseal, add, payload, prune); schema.rs V1-V19; aside.rs; migrations.rs (migrate, backups); store.rs (opens, gc_blobs, release, checkpoint, pragmas) | yes | first 60 stripped lines of recent.rs (imports, V3/V5/V7 SQL) |
| Second pass, app: unlock_binding.rs, hello_job.rs, drafts.rs (code), editor autosave/park/cancel, settings_ctl.rs wipe + erase | yes | - |
| portable export.rs (item_dto, item_formats, payload, build_doc), backup.rs export options | ranged | import.rs (not asked) |
| Still partial | | editor_ctl.rs, group_ctl rename bodies, lock_ctl/settings_ctl/maintenance rest, tag bodies |

## 2. Findings

### D1 (medium, S): Undo of a list delete (keep items / move to) and of some moves loses the group headers for good
Where: `crates/snipdeck-app/src/controller/main_ctl/boards.rs:349-355` (`delete_list_steps`), `controller/panel_ctl.rs:312` (`panel_drop_on_tab`), `:396` (`panel_drop_row`), `:478` (`panel_move_item`); cause `crates/snipdeck-store/src/groups.rs:74-84` (`prune`) + `items.rs` `seat_item` (drops a group id that no longer exists).
Steps A: a list has a named, coloured group (nested ones too). Boards manager (or sidebar) > delete the list > "keep the items" or "move to …" > press Undo.
Steps B (Panel): mark all rows of a group, drag them onto another list tab, press Undo. Also Alt+Up/Down or a drag that takes the only item of a one-item group out of it, then Ctrl+Z.
What happens: the moves use `move_recorded` only (`Change::Place`, whose seat holds just the group id). `move_item` prunes the group as soon as its last member leaves. On Undo `seat_item` finds no such group and puts the rows back ungrouped. Toast says it was undone. Name, colour, fold and nesting are gone; Redo/Undo cannot bring them back.
Should: Undo restores the groups (SPEC 5.7: "every ... group and order change is a step").
Evidence it is an omission: the three other move paths record `Change::Regroup` for exactly this (`main_move_to` items.rs:459-470, `move_to_list` panel_select.rs:347-360, editor `with_place`).
No test: list-delete and tab-drop tests use ungrouped items (grep of tests found no group + delete-list/drop-on-tab case).
Fix: one helper "Regroup entries for these ids" (the block already in `move_to_list`), pushed first into `changes` in `delete_list_steps`, `panel_drop_on_tab`, `panel_drop_row`, `panel_move_item`.
Failing test: list with a 2-item group; `main_delete_list(list, ListContents::MoveTo(other))`; `undo()`; `assert_eq!(store.groups_of(list).len(), 1)` (today 0).
Related, not fixed by the above: restoring such a list from the Trash (not Undo) also brings the items back without groups.

### D2 (medium, S): Editor Save after an Undo writes a preview of text that is not stored; card shows B, paste gives A
Where: `crates/snipdeck-app/src/controller/editor_ctl/save.rs:264-269` (`shown = text.unwrap_or(&input.content)`), with `:124` (text written only if it differs from `original_text`). Nothing refreshes an open editor on undo (`original_text` is set only in open.rs and `restore_parked_editor`).
Steps: edit item X from text A to B and save. Open X in the editor again (shows B). In the Main window press Ctrl+Z (X is A again). In the still-open editor change only the title (or colour/tag) and Save.
What happens: "Saved". Stored content stays A (text equals what the editor opened with, so it is not written), but `item.preview` is computed from B. The Panel and Main show B; Enter pastes A. The mismatch stays until the text is edited again.
Should: preview describes what is stored (or the editor's B is saved).
No test: editor merge tests cover title/tags/colour changed elsewhere, never text.
Fix: when `text` is None, derive the preview from the stored text (or leave `item.preview` alone when sensitive/kind did not change). Better also: compare with the stored text at Save time and write B, since B is what the user sees.
Failing test: the steps above through the controller; assert `item.preview == preview_of(stored text)`.
Disproof tried: the editor is its own window and no code in history_ctl/items.rs touches `item_editor`. Unverified in the running app: that Main takes Ctrl+Z while the editor is up.

### D3 (low, S): Panel "Delete list" skips what the Main delete does
`controller/panel.rs:707-712` -> `main_ctl/lists.rs:115-127` (`trash_list`): only `trash(List)`.
(a) It can delete a board's only list, although boards.rs:339-346 says "A board is never left with no list" (New item then only says to add a list).
(b) It does not replace the `list_kept_items` record. After "delete keeping items" + Undo (record stays), moving some of those items into the old keeper by hand, Panel delete, then Restore from Trash pulls them back out of the keeper.
Fix: route through `main_delete_list(id, ListContents::Delete)`. Test: delete the only list from the Panel, assert the board still has one.

### D4 (low, S): Undo of a Trash restore does not give the list its kept-items record back
`main_ctl/items.rs:291` clears the record (`keep_list_items(list, list, &[])`), not part of the step. Steps: delete list keeping items; Restore from Trash (items return); Ctrl+Z; Restore again: the list comes back empty. No item is lost, they stay in the other list. Fix: record the old entries in the step (or do not clear the record; restore only moves items still in `kept_in` anyway). Test: the steps above, assert the second restore returns the items.

### D5 (low, S): A parked editor draft (plain text) outlives Trash purge
Where: `drafts/<item-id>.json` is written by `controller/editor_ctl.rs` `item_editor_park`/`item_editor_autosave` and removed only by the editor (`clear_draft`, lines 758-766); no other code uses `editor_env.drafts`. `trash.rs` purge / Empty Trash know nothing of it.
Steps: edit a (non-Sensitive) item, type something, close the window that owns the editor (it parks the draft). Delete the item, Empty Trash. The draft file with title and text stays in the data folder until Erase library.
Should: deleting for good removes the item's draft. No test: draft tests never purge. Fix: clear `DraftKey::Item(id)` in `purge_entries`/empty Trash, plus a sweep for drafts of unknown ids at start. Test: park, trash, empty; assert the file is gone.
Sensitive items are not affected (autosave clears and never writes their drafts).

### D6 (low, M): Undo of giving a code to another item does not return it to the trashed item it was taken from
Where: `crates/snipdeck-store/src/triggers.rs:195-201` deletes the trashed item's trigger row; `history_ctl.rs` (~295, ~355) restores only the triggers of the items in the step.
Steps: item A has code `;sig`; delete A; make B with `;sig`; Ctrl+Z (B gone); Ctrl+Z (A back). A has no code. Same with an edit of an existing B.
The takeover itself is intended (code comment); losing it through Undo is not. No test combines a trashed holder with Undo.
Fix: `set_trigger` returns the displaced (item, trigger), the step keeps and rewrites it. Test: the steps, assert `trigger_of(A) == ";sig"`.

### D7 (low, S): After a password set-change-remove, copying something already in Recent makes a second entry
Where: `crates/snipdeck-store/src/recent.rs` `reseal`: `new_hash = keyed_hash(new, old_hash)`, while `add_recent_inner` dedupes with `hash(identity, new)` (`DELETE ... WHERE hash = ?`). The two never match.
Steps: copy "abc"; change the master password; copy "abc" again. Recent lists it twice.
Should: it moves to the top, one entry. No test: no rotation test adds to Recent afterwards.
Fix: in reseal compute `hash(plain_identity)` for text and files (both recoverable; an image needs its digest stored), and keep the text path of `encrypt_plain` as it is. Test: add, rotate, add, `recent().len() == 1`.

### D8 (low, M): One unreadable encrypted item blocks every master password change
Where: `crates/snipdeck-store/src/keys.rs` `reseal_in_transaction`: each `encrypted = 1` item (Trash included) goes through `decrypt_formats`; any error aborts the rotation (Recent instead drops bad rows).
Steps: one Sensitive item's blob file is missing or damaged (disk fault, antivirus quarantine); Settings > change or remove the password. It fails every time and rolls back; nothing is lost. The user must find the item and delete it, also from Trash. That the message does not name it is inferred from the error type, not checked in the UI.
Should: name the item, or leave its stored bytes under the old key (kept in history) and go on. Test: delete one blob, `change_master_password`, expect an error that carries the item id.

## 3. Dropped candidates
- Plain text of an item later marked Sensitive (text unchanged) stays in undo memory across a lock: older steps sit behind the Sensitive step, whose undo is refused while locked; SPEC keeps history across a lock. Memory hygiene only.
- Restore() not clearing `changes` in its closure: `atomically` takes FnOnce, no retry.
- Edit undo restoring stale pre-edit text after a concurrent change: the kept formats win over the text.
- Deleted terms left in FTS segments / free pages after marking Sensitive: FTS5 secure-delete and PRAGMA secure_delete are on, WAL checkpointed.
- Import undo erasing the user's own trashed items in an imported list: history is LIFO, their steps are undone first.
- `panel_drop_on_tab` / `panel_drop_row` not atomic: partial moves are still recorded, nothing lost.
- Nonce/AAD in aead.rs and crypto/history.rs: fresh random 24-byte nonce, magic as AAD, fails closed.

- Rank under moves and undo: single UI writer, every place() reads and writes inside one Immediate transaction, renumber covers trashed rows. The one defect found (stale Seat rank after renumber) is already planned (pr-leftovers-undo-seat-rank-stale).
- Archive-job second writer racing the UI: transactions are Immediate with busy_timeout; no interleaving of rank reads and writes possible. Pause gating of the UI store during restore not re-traced.
- Crash or full disk inside a key rotation: items, Recent, record and history commit in one transaction; new blobs are written and synced before the commit (folder sync is a no-op on Windows, needs Windows to judge power loss); failure rewinds new blobs; a crash after commit leaves old ciphertext files for gc. A full disk that fails only the Recent blob write deletes that Recent row: already audits-a2-10, whose planned fix (return I/O errors) covers it.
- SQLITE_FULL auto-rolling back mid-rotation so later statements autocommit: not shown reachable (the autocommit statements would need the same disk space).
- WAL / free pages after marking Sensitive: secure_delete and FTS5 secure-delete on, checkpoint TRUNCATE after the commit, blobs zeroed. Checkpoint is best effort and its busy result is ignored; docs/crypto.md says there is no second reader, but the backup worker is one, so during a backup the WAL can keep the old pages until the next checkpoint (and that call can wait up to the 5 s busy_timeout on the UI thread; not measured).
- Export/backup of a Sensitive item: Skip omits, Encrypt seals each payload, Sealed copies envelopes only and omits plain-stored ones; preview is None. Titles, file names and source app are plain by design. Older backups and pre-vN.bak keep the plaintext from before it was marked: stated in docs/crypto.md, which also says the app "should" tell the user; I found no such notice in the UI (documented limit, not counted).
- Unfinished rebuild recovery deleting a good library: needs both the seal write and the marker removal to fail.
- Unlock/Hello flows: stale jobs are dropped by generation, password field cleared, Hello copy bound to the key record and expiry in the AAD.
- KDF, envelope AAD, key history framing, V1-V19 constraints: nothing found.

## 4. Weakest part
Undo is assembled by hand at every call site, so each move path has to remember the group, list record and preview side effects itself, and several do not. I would make the store's move operations return the full inverse (seat plus the groups pruned) and have one `move_items` controller helper that all paths use. A property test (random group/move/delete/undo, compare the whole library before and after) would catch this class.
