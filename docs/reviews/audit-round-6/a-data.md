# Round 6 audit: DATA AND SECRETS (snapshot e370ee29)

Read-only; nothing was run (no cargo). Everything below is from reading the code. Nothing here
was confirmed on Windows.

## 1. Coverage

| File / flow | Lines read | Not read, and why |
|---|---|---|
| store `keys.rs` | all (518) | tests skimmed |
| store `crypto/aead.rs`, `envelope.rs`, `history.rs`, `key.rs` | all | |
| store `crypto/keyring.rs` | 1-441 (all non-test) | tests |
| store `crypto/hello.rs` | 1-281 (all non-test) | tests |
| store `crypto/provider.rs` | 1-99 (all non-test) | only the trait and the test provider live here; the DPAPI provider is in snipdeck-platform, not read, needs Windows |
| store `items.rs` | all (774) | |
| store `batch.rs` | 1-720 | rest (repo impl forwarding) skimmed by outline |
| store `trash.rs` | all (372) | |
| store `store.rs` | outline, 596-728 (gc, hold, release), pragmas | open/migrate/backup paths: time |
| store `blobs.rs` | 140-292, 400-432, 536-612 | list/read/has, tests |
| store `recent.rs` | header, 499-610, 806-930 | prune, promote, image entries: time |
| store `fts.rs` | 150-259 | query building 1-150 |
| store `triggers.rs` | outline only | still unread |
| store `codec.rs` | all (270) | |
| store `schema.rs` | 1-354 (V1 to V19 DDL) | tests |
| store `rank.rs` | all non-test (about 215) | tests |
| store `boards.rs` | 1-260 of 289 | tail of `move_list` |
| store `aside.rs` | 1-327 (all non-test) | tests |
| store `groups.rs` | outline, 68-115 (`prune`, layout load), 203-220 (`inherited`) | `heal_restored`, `place_run`, `reparent`, `join`: still unread, the gap of this round |
| store `migrations.rs` | grep only (foreign_keys off around table rebuilds, 214-218, 257) | body |
| app `history.rs` | 1-900 non-test (about 60 lines near 330-390 skimmed) | tests |
| app `controller/history_ctl.rs` | 1-893 (all non-test) | |
| app `editor_ctl/save.rs` | 60-130, 150-606 | 1-60, 130-150 |
| app `editor_ctl.rs` | 819-847 (`build_formats`) only | park/draft code (A2-3 area) |
| app `lock_ctl.rs` | 150-891 | 1-150 |
| app `maintenance.rs` | 405-500, 596-636, outline | backup worker 500-700, tests |
| app `main_ctl/items.rs` | 270-340, 455-486, 985-1035 | bulk tag steps |
| app `settings_ctl.rs` | 955-1000 (import undo step) | restore/erase flow |
| app `hello_job.rs` | all non-test | tests |
| app `unlock_binding.rs` | 1-260 non-test | the rest of `UnlockCore` (hello_requested tail, cancelled) |
| app `main_ctl/lists.rs` | 262-375 | rest |
| app `panel_ctl.rs` | 296-320, 385-402, 420-500 | rest |
| app `group_ctl.rs` | 872-917, 1030-1056 | rest |
| app `main_window.rs` | 1139-1154, 1843-1877 | rest |
| export/backup of Sensitive items (snipdeck-portable) | not read | other area's files; only the store side was followed |

Everything above is read only. No cargo, no test was run. DPAPI, Hello, file scrubbing on NTFS and WAL/free-page remanence need Windows.

## 2. Findings (worst first)  [written as found; coverage table and summary at the end]

### D6-1 (medium, S-M) Undo history keeps the plain text of an item that was later marked Sensitive, through a lock

- Where: `crates/snipdeck-app/src/controller/history_ctl.rs:29-36` (`snap` clones the whole `Item`, `preview` included),
  `controller/editor_ctl/save.rs:437-481` (`edit_step`: a text edit of a not-yet-sensitive item stores `Snap.text` old and new;
  marking Sensitive without a text change records a normal `Change::Update` whose `before` snapshot has `sensitive = false` and the
  200-character `preview`), `controller/lock_ctl.rs:851-890` (`lock_now` never touches `self.history`), `history.rs:16-17`
  ("A lock keeps it: the steps hold no sensitive text").
- Steps: paste or type a password as an ordinary item (Create step). Fix a typo in it (Edit step: `Snap.text` = full old and new
  text). Pin it or colour it (snapshot with `preview`). Open the editor, tick Sensitive, save (Update step, before-snapshot with the
  preview). Let the idle lock fire or press Lock.
- What happens: the secret is sealed on disk, but the process still holds its full text (`Snap.text`, up to 100 steps) and its first
  200 characters (`Snap.item.preview`, in every earlier pin/colour/tag/move snapshot of that item) for the rest of the session.
  A dump of the locked process, or a crash dump, shows it. The module doc and `audit-2026-12-20-security.md:115`
  ("sensitive text is not kept in undo history") say otherwise. The Barrier only stops text being *added* for an item that is
  sensitive at the time of the edit; it does nothing for text recorded before the flag was set.
- What should happen: when an item becomes sensitive (any `Update` whose `after.item.sensitive` is true and `before` is not, and
  a Barrier), every older step naming that item loses its text and preview, or is forgotten; at the latest `lock_now` should
  drop them.
- Why no test catches it: `history.rs` tests cover the Barrier only; `tests/master_password.rs` checks the store's transient
  blobs and the viewers, not `self.history`.
- Smallest fix: in `record_step`, when a step contains `Update { before.sensitive == false, after.sensitive == true }` or a
  `Barrier(id)`, call a new `History::scrub_item(id)` that, for older steps naming the item, sets `Snap.text = None`,
  `Snap.formats = None`, clears `Snap.item.preview`, and turns the step into one that cannot write content back (simplest: drop the
  older steps of that item, as `forget_barrier` already does at undo time). Keep the mark-sensitive step itself, but clear the
  preview in its `before` snapshot and rebuild the preview from the stored text when it is undone. Fix the doc line.
- Failing test today: record Edit(A->B) on item X, then save X with Sensitive ticked, `lock_now()`; assert no step in
  `history` holds "B" in `Snap.text` or a non-empty `preview` for X.
- Disproof tried: undo cannot be used to *read* the secret while locked (`items.rs:193` refuses `encrypted && !sensitive` without a
  key), so this is memory remanence only, hence medium and not high.

### D6-2 (medium, M) Undo of a text edit or of "Remove formatting" loses blob-sized HTML/RTF at once, not after the 1 h sweep; plan row `audits-a1-9` rests on the wrong premise

- Where: `crates/snipdeck-store/src/items.rs:635-638, 672-674` (`update_item`: `old = blob_hashes(..)`, then `cx.post.written(written, old, ..)`),
  `batch.rs:261-268` (`finish` calls `release_blobs`), `store.rs:688-717` (`release_blobs` deletes every candidate no row names, immediately;
  only an archive hold defers it), `history_ctl.rs:41-47, 343-353` (`readable` fails, Undo writes `after.text` as the only format and shows
  the normal "Undone" toast), `editor_ctl/save.rs:274-283, 464-470` (the step keeps `old_formats` as `Content::Blob` references only, no bytes).
- Steps: copy a paragraph from Word or a web page (CF_HTML above 64 KiB is normal for Word), paste it into Snipdeck (text + HTML + RTF,
  HTML and RTF stored as blobs). Open the editor, fix one word, save (the notice says formatting is dropped). Press Ctrl+Z one second later.
- What happens: the save's own post-commit step deleted the HTML and RTF blob files. Undo finds them missing, restores the text only and
  says "Undid edit". The formatting is gone for good; Redo and a second Undo cannot bring it back. Same for "Remove formatting" then Undo.
  (Formats small enough to be inline come back, which is all the tests use.)
- What should happen: Undo restores what the step says it restores.
- Why the plan is too narrow: `finish-2026-12-22.md` `audits-a1-9` says the fallback happens "after the blob GC grace (1 h)" and plans
  only a different toast. The grace applies to `gc_blobs` (crash leftovers); the edit path releases the blobs in the same call. So the
  "restored as plain text" toast would be the normal outcome for any large rich item, and the data loss stays.
- Why no test catches it: `controller/tests/panel_select.rs:637` (`undoing_a_text_edit_brings_the_formatting_back`) and
  `tests/editor_controller.rs:700-720, 755` use formats of a few bytes, which are inline.
- Smallest fix: keep the bytes, as `MadeItem.blobs` already does for creations: in `save.rs` read the blob contents of `old_formats`
  into the step (inside the planned 64 MiB history budget; over budget, record a Barrier), and in `apply` `put` them back before
  `update_item`. Alternative: let the history pin blob refs (a counted "held" set that `release_blobs` and `gc_blobs` skip, released
  when the step leaves both stacks).
- Failing test today: the test at `panel_select.rs:637` with `held_html` of 70 000 bytes: after `undo()` the kinds are `[Text]`.
- Effort M, severity medium (silent loss of content with a success toast, common input). Read only, not run.

### D6-5 (medium, S) Moving the last member out of a group by drag (or Alt+Up/Down in the Panel), then Undo, loses the group

- Where: `crates/snipdeck-store/src/items.rs:678-703` (`move_item`: the item takes the anchor's group or none, then `groups::prune`
  deletes a group no item row names, `groups.rs:74-84`); `items.rs:727-750` (`seat_item`: "the group only while it is still a group of
  that list; otherwise the item is in none"). The step that can make a pruned group again is `Change::Regroup` with a `Membership`
  (`history.rs:107-115`), and only some callers record it: `main_ctl/items.rs:459-481` (Move to list) and `group_ctl.rs:1045`
  (`place_item_in`, Main Alt+Up/Down). These record a bare `Place` through `move_recorded` and nothing else:
  `main_ctl/lists.rs:324-330` (Main drag of rows onto a row), `main_ctl/lists.rs:362-368` (Main drag onto a sidebar list),
  `panel_ctl.rs:308-320` (Panel drag onto a tab), `panel_ctl.rs:393-402` (Panel drag onto a row), `panel_ctl.rs:478-484`
  (`panel_move_item`, Panel Alt+Up/Down and its drag).
- Steps: a list in manual order with a group "Replies" (name, colour) that has one member, or select all its members. Drag the
  member(s) onto an ungrouped row, or onto another list in the sidebar, or in the Panel press Alt+Down until the row leaves the group.
  Press Ctrl+Z.
- What happens: the move empties the group and `prune` deletes its row. Undo runs `seat_item` with the old group id, the group is not
  there, so the item goes back to its place with no group. The toast says the move was undone. The group's name, colour, fold state and
  nesting are gone; Redo and further Undo do not bring them back.
- What should happen: what the same move does from the Main window keys (`main_groups.rs:301`
  `alt_down_on_the_only_member_of_a_group_...`: "one Undo puts the group back").
- Why no test catches it: that test covers only the Main keyboard path. The drag tests in `tests/main_groups.rs:165-200` drag headers
  or drop onto headers (the `group_drop_on` path). No Panel test moves an only member and undoes.
- Smallest fix: record the membership in one place. In `move_recorded` (`history_ctl.rs:72-84`), before the move, read the item's group
  run and push `Change::Regroup { item, group: Membership::of(..) }` ahead of the `Place` when the item is in a group, as
  `main_ctl/items.rs:462-474` does by hand; then remove the hand-written copies.
- Failing test today: the test at `main_groups.rs:301` with `w.ctl.main_drop_row(3, 4)` (and a Panel twin with
  `panel_move_selected(1)`) instead of `main_reorder_items(1)`: after `undo()` the titles lack "Group".
- Disproof tried: a trashed member keeps the group row alive (`prune` counts trashed items), and a group with other live members is
  untouched, so this needs the move to take every member. Not in the plan, final5, the 12-20 audits or now.md (grepped `prune`,
  `drop_on_list`, `drop_on_tab`). Read only, not run.
- Effort S, severity medium (user-made structure lost with a success toast; items are safe).

### D6-4 (low, S) Plan row `pr-leftovers-undo-seat-rank-stale` understates its trigger: one drag of 17 rows renumbers the list inside the step

- Where: `rank.rs:13, 131-151` (STEP is 2^16 and each placement after the previous row halves the gap, so the 17th placement into one
  gap renumbers), `main_window.rs:1875-` (`reorder_many` places a dragged block as a chain of `After(previous)`),
  `history_ctl.rs:72-84` (each `from` and `to` seat is read around its own move, so seats read before the renumber hold old ranks),
  `main_ctl/lists.rs:324-330` (the loop; each move is also its own transaction, not `atomically`).
- Steps: a 40-row list in manual order. Select rows 20 to 39, drag them onto row 1, press Ctrl+Z.
- What happens (by reading): the renumber happens at the 17th row. Undo seats the first 16 rows at ranks from the old numbering, which
  now belong to other rows, so each lands "just after" an unrelated row: the block comes back interleaved with rows 4, 5, 6 ...
  Redo has the same fault through the `to` seats. The plan says this needs "about 16 inserts into one gap between the move and its
  undo" and calls it low in practice; here the move itself is the 17 inserts.
- The planned fix (previous row's id in `Seat`) does repair this case, because Undo runs the changes backwards and every moved row's
  previous row at read time is an unmoved one. Two gaps to close when it is built: a row that was first in its list has no previous row
  and still falls back to the stale rank, and the planned test (one seat, 16 inserts) does not exercise a multi-row step or Redo.
- Add to the plan's test: the drag above, then `undo()` gives the original order, then `redo()` gives the moved order.
- Also: wrap the loops at `main_ctl/lists.rs:324, 362` and `panel_ctl.rs:308, 393` in `atomically`; today a failure at row k leaves
  k-1 rows moved (recorded, so Undo still works; no loss).
- Effort S, severity low (order only, large selection). Read only.

### D6-3 (low, S) One Sensitive item that no longer opens blocks every master-password set, change and remove

- Where: `crates/snipdeck-store/src/keys.rs:116-128` (`reseal_in_transaction`: `load_formats` and `decrypt_formats` with `?` for every
  `encrypted = 1` item, trashed ones included); `controller/lock_ctl.rs:658, 671, 686` (every store error becomes `MasterProblem::Failed`).
  Contrast `recent.rs:604-` (`reseal`): a Recent row that fails is handled per row and never fails the rotation.
- Steps: a library where one Sensitive item's envelope blob is missing or damaged (antivirus quarantine, a disk error, a blob lost before
  the `key_ring.history` fix). Settings > set, change or remove the master password, with the right current password.
- What happens: the transaction rolls back (safe, nothing is lost), the user sees the generic "could not be changed" and every later
  attempt fails the same way. Nothing names the item; the weekly integrity check may list the blob, but nothing links it to this.
  The only way out is to find and purge that item by trial.
- What should happen: the rotation completes for everything that opens. The item that does not open keeps its old envelope, which stays
  openable as far as it ever was because the old key goes into `key_ring.history`; or the failure names the item.
- Why no test: `keys.rs` rotation tests use intact items only (grep `reseal`, `rotate_key_ring` tests: no damaged-item case).
- Smallest fix: in the loop, on `Error::Crypto` or a missing blob, skip the item and count it; return the count so the toast can say
  "1 item could not be re-sealed". Reading such an item later needs `decrypt_formats` to try `history` keys (it does for restores; check
  the item read path before choosing this). Otherwise: fail with a typed error carrying the item id and show its title.
- Failing test today: seal two items, delete one envelope blob file, `rotate_key_ring` returns `Err` and the record is unchanged.
- Related to the plan's A2-6 note ("one damaged payload would lock the user out") but a different path; not in any known list (grepped
  `reseal`, `re-seal`, `damaged payload`). Read only.

## 2b. Questions settled in the second pass (no finding unless named)

- **Rank and order under moves and undo.** Renumbering is safe in itself: two phases through a parked range, trashed rows included, so
  the unique index never trips and a restore keeps its place (`rank.rs:217-236`). There is no concurrency at the store: one connection,
  writes refused while an archive worker runs. The faults are in what Undo remembers: D6-4 (stale ranks, planned) and D6-5 (group lost).
- **Crash or full disk during a key rotation.** One transaction replaces every envelope, the Recent rows, the record and the history
  (`keys.rs:108-139`). New envelope blobs are written before the commit under a blob mark and removed on failure; a crash before the
  commit leaves orphan files for the sweep and the old record intact; a crash after it leaves the old envelope blobs as orphans. With
  `synchronous = FULL` the commit is durable before any old blob is unlinked. The stored Hello copy names the old record and is refused
  (`hello.rs` `is_for`). No way found to end with a record that does not open the rows. The one blocked flow is D6-3.
- **WAL and free pages after an item becomes Sensitive.** `secure_delete = ON` zeroes freed pages, `temp_store` is memory, FTS5 has
  `secure-delete` set again after the v11 rebuild (`fts.rs:24-29`), and every write that clears plaintext asks for
  `wal_checkpoint(TRUNCATE)` after the commit (`batch.rs:77, 265`; first sealing: `keys.rs:511-515`). What stays is stated in
  `docs/crypto.md:175-194`: the checkpoint is best effort (a reader or a pause can defer it to the next one), truncating frees blocks
  without overwriting, and blob scrubbing is in place only as far as NTFS allows. Nothing new; needs Windows to measure.
- **Table rebuilds in V13 and V18** (`DROP TABLE lists` with cascading children): run with `foreign_keys` off and a
  `foreign_key_check` after (`migrations.rs:214-218, 257`), so no cascade delete of items.
- **Rebuild marker (`aside.rs`).** Every step is renamed under a marker and undone at the next open; an unsealed `fresh` marker makes
  the next start delete the fresh library, which is why `marker_is_settled` exists. The caller's use of it is in another area; not followed.
- **KDF, record, Hello seal, provider contract**: read in full, sound (see dropped list).

## 3. Dropped candidates

- Stale-snapshot Undo opening an item that became Sensitive later: guarded by Barrier, `forget_barrier`, the `overlaps` check and LIFO.
- Toast-Undo of a list creation erasing an item added later: the toast is replaced first; not reachable.
- Rotation with the wrong `old` key while locked: `old` comes from the record; the reseal fails and rolls back.
- Unlock while an archive worker pauses writes: `finish_master` refuses cleanly (`lock_ctl.rs` about 617).
- `erase()` of an item inside a trashed list: harmless.
- Recent image blobs swept by GC or `release_blobs`: both queries count `recent_entries.blob`.
- Nonce reuse, AAD swap between items or slots, key-history tampering: random 24-byte nonces, AAD binds id and slot, history sealed with its own AAD.
- KDF: Argon2id 64 MiB / t=3 / p=1, stored parameters bounded both ways before use, parameters and salt are AAD of the wrapped key; a damaged record is not reported as a wrong password. Sound.
- Hello copy replayed against another library or after a password change: the record mark is in the AAD and checked before Hello is asked.
- Hello copy age edited in settings: the time is AAD.
- Item and list trashed in the same second, then restored: no loss.
- `adopt_key_record` before a restore is confirmed: harmless.
- Undo of a Trash step after "Empty Trash" or the timed purge: `prune_history` runs after both.
- Blob `rewind` deleting a blob another row uses: only blobs whose file did not exist before the batch are logged; a rolled-back repair of an already missing file loses nothing.
- Undo of a list move to a board trashed since: `require_board` fails, the step is dropped, nothing is written.
- Hello job finishing after a lock: results carry a generation and stale ones are dropped (`unlock_binding.rs` `run_step`).
- Full disk during a blob write: temp file removed, error returned before any row is written; the transaction rolls back.
- FTS body of a Sensitive item: empty in `index` and `reindex`; `retitle` does not touch the body.
- Import Undo of more than 16 MiB: trashes instead of erasing, by design (`keep_made`).

## 4. Weakest part

The undo history is the weak joint of this area: it holds references and snapshots (blob hashes, previews, plain text) to state the store is free to delete or seal, and its comments promise more than the code keeps (D6-1, D6-2). I would give history steps real ownership: pin the blobs a step names until the step leaves both stacks, and run one "item became Sensitive / library locked" scrub over the stacks. Then add two tests with 70 KB formats and a lock in the middle, because every existing history test uses inline-sized content and never locks.
