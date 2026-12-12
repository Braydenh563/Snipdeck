# Audit 5: data
Snapshot dfa50fd7. Method: `git diff c7e8365d dfa50fd7` for `snipdeck-store`, `snipdeck-portable`, and the app's doctor, help, settings (backups), history, lock, recent and paths code; then the changed paths end to end in the snapshot (board trash and the home rule, restore planning, backup list / restore / delete rows, rebuild). No cargo, nothing run; every claim is read from source. Windows file behaviour is unverified on Windows.

What did not change since audit 4 (empty diff): `schema.rs`, `migrations.rs`, `store.rs`, `aside.rs`, `blobs.rs`, `fts.rs`, `recent.rs`, `keys.rs`, `crypto.rs`, `export.rs`, `import.rs`, `archive.rs`, `limits.rs`, every importer, `docs/format.md`. So: **no migration was added** (trashing boards, #193, uses the `boards.deleted_at` column that was already there; no schema step, nothing for a down-level open or the archive format to disagree on), and the zip-slip / size-cap code and the Sensitive encryption, FTS and Recent code are as audit 4 left them (not re-read in depth).

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| H1 / data 1 | Backups cannot be restored into a new install | fixed | `crates/snipdeck-app/src/settings_binding.rs:1060-1066` partitions own and foreign instead of dropping; foreign rows are appended (`:1655-1657`), drawn as kind "other library" (`:1447-1448`) with the same Restore button (`ui/settings.slint:1975-1980`). Retention, kinds and "last backup" see own files only (`:1072-1092`, `:1459`). Rebuild falls back to another library's newest (`help_binding.rs:751`, `snipdeck-portable/src/backup.rs:388-393`). Side effects: new data 1 and data 2 |
| M3 / data 2 | Restore skips an id-matched item whose text changed | fixed | `crates/snipdeck-portable/src/decoded.rs:238-243`: an id match counts only when the content hash is equal (an item that cannot be hashed, locked, still matches by id) |
| M16 (M6) | Synced or network data folder warned about only in Help | fixed (by path name, as decided) | `crates/snipdeck-app/src/paths.rs` `data_folder_risk_toast`, called at start `crates/snipdeck-app/src/main.rs:1424` |
| data 3 | Set-aside notice names a button that is not there | fixed | `crates/snipdeck-ui/ui/toast_texts.slint:283` now says "Settings > Backups and your data > Restore" |
| data 4 | A list moved to another board comes back as an empty duplicate | fixed | `crates/snipdeck-portable/src/plan.rs:479-489` looks the list id up across every live board |
| data 5 | Unreadable `library.id` is replaced by a new id | open, harmless now | `crates/snipdeck-store/src/store.rs:449-466` unchanged; the earlier backups are now listed as another library's and can be restored (H1 fix). They are never pruned |
| data 8 | Over the attachment-bytes or `items.json` limit the backup fails as a whole, no warning | open (re-verified) | `crates/snipdeck-app/src/doctor.rs:462-471` warns on item count only |
| data 9 | Missing-database check looks only at `<data>/backups` | open (re-verified) | `crates/snipdeck-store/src/store.rs:150-171` unchanged |

## New findings

### data 1. [medium] Restoring a backup into a newer library moves the "default board" to a restored board, and the Undo of that restore then fails for good
- Scenario: the H1 flow that now works. New PC or reinstall (or after Erase library, or a Rebuild): the fresh library has its home board, created today. The user restores a backup from the old library that holds two or more boards. "My Snippets" is matched by name and reused; every other board ("Work", created last year) is created with the date the archive gives it. "Work" is now the oldest live board, so it is the home board: Manage boards labels it the default and refuses to delete it, and the real home board becomes deletable (against the 2026-12-12 decision "My Snippets should not be deletable"). Pressing Undo on the restore toast, or Ctrl+Z, fails with the generic failure toast: the step stays on top of the history, so every later Ctrl+Z ends at it and fails again until the app restarts.
- Evidence: a restored board is inserted with the archive's `created_at` (`crates/snipdeck-portable/src/plan.rs:465`, value from `import.rs:512,536`; `distrust_claims` `import.rs:560-565` only caps it at now). Home is the oldest live board in the app (`crates/snipdeck-app/src/controller/main_ctl/boards.rs:121-127`) and, since #193, in the store (`crates/snipdeck-store/src/trash.rs:56-65`, `Error::HomeBoard`). The restore records `Change::Create([Board..])` (`controller/settings_ctl.rs`, `made_since` `:1080-1086`); its undo is `Change::Erase` (`controller/history_ctl.rs:823-825`), and `erase` trashes a live target before purging it (`history_ctl.rs:108-124`), so the store refuses with `HomeBoard`, the `atomically` batch rolls back, and `permanent()` (`history_ctl.rs:466-479`) does not list `HomeBoard` or `LastBoard`, so the step is kept and retried.
- Why tests miss it: `snipdeck-store/tests/trash.rs:637` checks the refusal alone; `restore_identity.rs` restores into the library the backup came from (same dates); the undo tests in `history_ctl.rs:925-980` build boards with one `now`.
- Second look: searched for a guard that keeps the home board fixed (a stored home id, a rank rule, a clamp in `write` or `insert_board`): none; `git grep HomeBoard` in the app finds only the delete hint. SingleBoard imports use `now` (`import.rs:502`), so only Restore and Rebuild (KeepBoards) are hit. Needs a backup with at least two boards and a library younger than the backup's boards, which is exactly the new-install restore. Nothing is lost (the restore itself is complete), so medium, not high.
- Fix for the class (the home board must not change because a board is added):
  1. `plan.rs` `write`, where a new board is made (`:465`): read the oldest live board once before the loop (`lib.boards()`, min by `(created_at, id)`); if there is one, set the new board's `created_at` to `max(plan_board.created_at, home.created_at + 1 ns)` (and `updated_at` not below it). An empty library keeps the archive's dates.
  2. `history_ctl.rs` `permanent()`: add `E::HomeBoard | E::LastBoard`, so a step that can never be undone is dropped with "HistoryStepLost" instead of jamming Ctrl+Z.
  3. Tests: in `snipdeck-portable/tests/restore_identity.rs`, restore an archive with an older second board into a fresh store and assert the oldest live board is unchanged; in the app, restore such a backup, call `undo()`, assert the restored board is gone and the home board is the same.
- Effort: S.

### data 2. [low] Rebuild from backup can take another library's backup in a shared folder without saying so
- Scenario: two PCs (or two data folders) keep backups in one chosen folder. On the PC whose library is damaged and has no readable backup of its own yet, Help > Rebuild from backup offers the other library's newest file; the confirmation names only date, items and boards.
- Evidence: `crates/snipdeck-app/src/help_binding.rs:751` uses `backup::newest_readable_or_other`, which falls back to `newest_readable(folder, None)` over every owner (`crates/snipdeck-portable/src/backup.rs:388-393`, `:374-382`). The Backups page marks such rows (`settings_binding.rs:1447`); the rebuild confirmation does not.
- Why tests miss it: `backup_owner.rs` (+23 lines) checks that the fallback finds a file, not what the user is told.
- Fix: have `newest_readable_or_other` return whether the file is foreign; `ask_rebuild` passes it to the window and the confirmation adds "This backup is from another library." (one new string, six locales). Test: a folder with only a foreign backup yields the flag.
- Effort: S.

### data 3. [low] "N of them are also in the Trash" does not count items inside a trashed list or board
- Scenario: the user deletes a board (since #193 the board, its lists and items go to the Trash as one entry), then restores a backup. The preview and the toast name no twins in the Trash although every restored item has one; restoring the board from the Trash afterwards gives two of everything.
- Evidence: `crates/snipdeck-portable/src/decoded.rs:91-105` builds the hashes from `lib.trashed()`, which lists top-level entries only (`crates/snipdeck-store/src/trash.rs:29-41`: an item is listed only when its list and board are live or were trashed later), and `trashed_formats` is asked for `Trashable::Item` entries only.
- Why tests miss it: the M19 test trashes single items.
- Fix: add a store read `trashed_item_ids()` = every non-sensitive item with `deleted_at` set or under a trashed list or board (one SQL query in `trash.rs`), let `trashed_formats` accept those ids (`:84-94` checks `deleted_at IS NOT NULL` on the item alone), and use it in `trashed_hashes`. Test: trash a board, preview a restore of its items, expect `in_trash` equal to the item count.
- Effort: S.

## Checked, no finding
- Migrations since audit 4: none (see top). Idempotence, ordering and down-level open are as audit 4 found them.
- A trashed board in exports and backups: export reads live records only (`export.rs:86`, unchanged; `docs/format.md:88` says the same). A board in the Trash is therefore absent from every backup taken while it is there; pre-existing design, the Trash keeps it for its retention time.
- Restore of an archive whose boards, lists or items sit in the Trash: new records get new ids (`plan.rs:465, 503, 591`), so no primary-key clash with trashed rows; `Known` reads live records only.
- Restoring a board from the Trash (`trash.rs:279-330`): clears the board's `deleted_at`; lists and items trashed earlier on their own stay in the Trash. As designed.
- Sensitive items in the new Trash reads: `trashed_formats` refuses a sensitive item (`trash.rs:85-92`), `trashed_hashes` skips them (`decoded.rs:97`), the Trash row label is title or the (empty for sensitive) preview (`trash.rs:36`). Redo keeps no sensitive item (`history_ctl.rs:keep_items` returns `None`).
- Backup delete by index: the row index is looked up in the list the page was drawn from (`settings_binding.rs:2197-2203`, state and redraw change in one UI callback `:1652-1662`); a pending "Delete for good" is cleared whenever the rows change (`ui/settings.slint:569`); `backup::delete_backup` refuses a path outside the current folder, a non-backup name and a non-regular file (`backup.rs:427-455`), so a row left from a folder just changed cannot delete there. A foreign row can be deleted (explicit, pressed twice), and is not called "newest" (`settings.slint:1987`).
- M3 fix side effect: every item edited since the backup comes back as a copy; this is the recorded decision, and the preview counts them.
- data 4 fix: if the old board was deleted since, the restore re-creates it empty while its lists are reused where they are now. Cosmetic.

## Dropped candidates
- Store and app pick the home board differently on equal `created_at` (SQL blob order vs `BoardId` order): both order by the same 16 id bytes as far as read; not traced into `snipdeck-core`'s `Ord`. Not reported.
- `trashed_hashes` runs one query per trashed item on every preview and apply: cost only, and blob contents are hashed by their stored hash (`plan.rs:278-285`), not read.
- A clock set back makes a new board older than the home board (same class as data 1); covered by the data 1 fix if `insert_board` callers in the app are given the same clamp. Too rare to list alone.

## Not verified / what a Windows run must check
- Nothing was built or run.
- On Windows: restore a backup from another install into a fresh one, then Undo (data 1); "Delete for good" on a backup held open by a sync client; the start-up data-folder warning for a real OneDrive path (Known Folder redirection gives paths without "OneDrive" in them: unverified on Windows).
- Not re-read in depth because unchanged since audit 4: encryption and master password, FTS, Recent, blobs, drafts, the importers and archive reader (zip-slip, caps), maintenance timing.
- Whether a sensitive item's content hash from an archive equals the store's for the same item (the M3 comparison relies on it); `plan.rs` tests at `:968, :1055` suggest it does, not traced.

## Files read
`snipdeck-store/src/trash.rs`, `store.rs` (140-200, 446-490), `repo.rs`, `error.rs`, `boards.rs` (grep), `schema.rs` (grep); `snipdeck-portable/src/decoded.rs`, `plan.rs` (278-330, 440-510), `import.rs` (490-572, 860-930, 1120-1185), `backup.rs` (118-132, 355-455), `limits.rs` (1-80), `export.rs` (grep); `snipdeck-app/src/settings_binding.rs` (1050-1100, 1436-1470, 1625-1665, 2170-2345), `help_binding.rs` (735-775 and the diff), `doctor.rs` (455-500 and the diff), `paths.rs` (diff), `controller/history_ctl.rs` (95-150, 466-479, 536-590, 760-830, 925-980), `controller/settings_ctl.rs` (1060-1100 and the diff), `controller/main_ctl/boards.rs` (121-147), `controller/recent_ctl.rs` and `lock_ctl.rs` (diff); `snipdeck-ui/ui/settings.slint` (566-569, 1975-2003), `toast_texts.slint:283`; `docs/format.md` (grep); `.claude/now.md` line 8.
