# Audit 4: data
Snapshot c7e8365d. Method: read the diff 9168f077..c7e8365d for the store, portable and the app's archive/erase/paths/drafts code, then the code paths end to end in the snapshot (migrations, open and set-aside, backup owner ids, restore matching, erase). No cargo, nothing run; every claim is read from source. Windows file behaviour is unverified on Windows.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| H1 / data 1 | Restore and Rebuild never use the restore strategy | fixed | `crates/snipdeck-app/src/archive_job.rs:182-186`: `KeepBoards` (restore `settings_ctl.rs:423`, rebuild `:797`) now takes `MergeStrategy::Restore` |
| M4 / data 2 | Two libraries sharing a backup folder block and prune each other | fixed (side effect: new finding 1) | `crates/snipdeck-store/src/store.rs:449-466` library id; `crates/snipdeck-portable/src/backup.rs` names carry `_<id>`, retention and shrink check skip foreign files (`is_foreign_to`) |
| M5 / data 3 | Locked master-password library gets no backup; unlock does not retry | fixed | `controller/archive_ctl.rs:254-261` sets `backup_deferred`; `controller/lock_ctl.rs:540`; `main.rs:883-896` polls `take_backup_retry` every 5 s |
| M6 / data 4 | Data folder in a synced or network folder not detected | partly | Help's data-folder check warns (`doctor.rs:398-410`, `snipdeck-portable/src/folder.rs:32`); by path name only, and nothing warns at start-up |
| data 5 | Set-aside toast names a nonexistent command; rebuild picks newest by name | partly | Rebuild now uses `backup::newest_readable` (`help_binding.rs:709-712`). Toast now says "Help > Rebuild from backup" (`ui/toast_texts.slint:252`), but that fix button is only attached to a failed integrity check (`doctor.rs:461`), which the fresh library passes (`:469` gives no fix). The working path is Settings > Backups > Restore |
| data 6 | Erase leaves backups in a chosen folder | fixed | `controller/settings_ctl.rs:945-949`, `erase_backup_files` `:302` |
| data 7 | Restore matches by name, renamed things come back twice | fixed | `plan.rs:453-458, 478-483` (board, list by id first), `decoded.rs:207` (item by id); test `restore_identity.rs` |
| data 8 | Over a whole-library limit the backup fails as a whole | partly | Help warns at 80 000 items (`doctor.rs:451-459`); no warning for the attachment-bytes or `items.json` limits |
| data 9 | Missing `snipdeck.db` beside blobs opens an empty library | partly | missing file beside attachments or a WAL is refused (`store.rs:150-171`); the check still looks only at `<data>/backups`, not a chosen backup folder |
| data 10 | Draft recovery stops at 256 KiB | fixed | `drafts.rs:38`: `2 * MAX_TEXT_BYTES + 256 KiB` |
| data 11 | Erase releases the folder lock while it wipes | fixed | `settings_ctl.rs:943-953`: lock taken from the closed store and handed to `open_locked` |
| DATA-18..34 (nine) | deferred by decision | not re-checked | `docs/SPEC.md:278-290` |

## New findings

### data 1. [high] Backups cannot be restored into a new install: the Backups list hides every file of "another library"
- Where: `crates/snipdeck-app/src/settings_binding.rs:1001-1002` (list), `crates/snipdeck-app/src/help_binding.rs:709-712` (rebuild), `crates/snipdeck-portable/src/backup.rs:126-128` (`is_foreign`), `crates/snipdeck-store/src/store.rs:449-466` (`library_id`)
- Scenario: the PC dies, Windows is reinstalled, or the user moves to a new PC. They install Snipdeck and copy the `backups` folder over (the path `docs/SPEC.md:287` names for a new PC), or point "Backup folder" at the USB/OneDrive folder the old PC wrote to. Settings > Backups shows no backups, so there is no Restore row. The same happens on the same PC if `library.id` is lost while the backups survive (a chosen backup folder plus a deleted or recreated data folder). The only way in is Import… or a double click on the file, which puts everything under one new board ("Board / List" names) with `SkipDuplicates`: the losses of audit-3 H1 (same-text items dropped, unused tags and empty lists gone).
- Evidence: every backup written by this build carries the library id in its name (`backup.rs:264-266`, `owned`). A fresh data folder gets a fresh random id the first time `library_id()` runs (`store.rs:457-465`), which the Backups page does before it lists (`settings_binding.rs:1518`). `scan_backups` then drops every file whose owner differs (`all.retain(|f| !f.is_foreign_to(library))`). Restore exists only as a row action (`settings_binding.rs:2091`, `settings_ctl.rs:421`); "Restore from file" is deferred (DATA-20). Import always uses `BoardLayout::SingleBoard` (`settings_ctl.rs:787, 811`).
- Why tests miss it: `tests/backup_owner.rs` covers two live libraries sharing a folder and a pre-id backup; none restores a stamped backup into a library with another id. Pre-id backups (owner `None`) still list, so older fixtures pass.
- Fix direction: list foreign backups too (marked "from another library", never pruned or counted by retention) and let Restore act on them; or adopt the id of the backup on a restore into an empty library. Keep the filter only for retention, the shrink check and "last backup".
- Second look: re-read `is_foreign` (`Some(o), Some(m)` and `o != m` is foreign; a new install has `Some(new)`), `as_backup`/`parse_owned` (owner read from the name), `scan_backups`, the Help rebuild path and the Settings slint for another Restore entry: none found. Not refuted. It needs no unlikely step: it is the main reason to keep backups. Limits: the files are intact and Import still brings the items in (flattened); copying the whole data folder (with `library.id`) or deleting `_<id>` from the file name works but nothing tells the user. Kept at high as a broken core flow, not data destruction. Not run; Windows unverified.

### data 2. [medium] Restore no longer brings back the earlier text of an item that was edited since the backup
- Where: `crates/snipdeck-portable/src/decoded.rs:199-208`
- Scenario: the user overwrites or mangles an item's text, then restores yesterday's backup to get the old text. The preview says the item is one "you already have"; nothing comes back.
- Evidence: under `MergeStrategy::Restore` an item is kept only if `!(at_place || by_id)`; `by_id` is `known.item_ids.contains(&origin)` and does not compare content. Before the id match (and under the old `SkipDuplicates` path the app used until this cycle) a changed text had another hash and was added as a second copy. Item history is deferred (DATA-34), so this was the only way back.
- Why tests miss it: `restore_identity.rs` renames and moves an item but never changes its content.
- Fix direction: treat an id match as "already have" only when the content hash is equal (`existing_hashes` already maps item id to hash); otherwise add the backup's copy.

### data 3. [low] The set-aside notice sends the user to a button that is not there
- Where: `crates/snipdeck-ui/ui/toast_texts.slint:252`, `crates/snipdeck-app/src/doctor.rs:461-470`
- Scenario: a damaged library is moved aside; the Danger notice says "Help > Rebuild from backup restores your newest backup." Help shows the Library check as OK (the fresh library passes) with no fix button.
- Evidence: the rebuild fix is attached only to `Err` from `host.integrity()`; the OK branch passes `None`. Settings > Backups > Restore works (the id file is not moved aside, `aside.rs:24`).
- Why tests miss it: texts are not checked against what the UI offers.
- Fix direction: say "Settings > Backups > Restore", or give the notice a Restore action. (Rest of earlier data 5.)

### data 4. [low] A list moved to another board comes back as an empty duplicate on restore; the preview does not count it
- Where: `crates/snipdeck-portable/src/plan.rs:476-483`, `crates/snipdeck-portable/src/decoded.rs:263-275`
- Scenario: move list L from board A to board B, later restore an older backup. Board A gets a new empty "L" (its items are skipped by id). The preview counted no new list.
- Evidence: `write` looks for the list id only in `lib.lists(board.id)`; the preview tests `known_set.list_ids`, which is library-wide.
- Why tests miss it: the id test moves an item, not a list.
- Fix direction: look the list up by id across boards and reuse it where it is.

### data 5. [low] A `library.id` that cannot be read is replaced by a new id, which orphans every earlier backup
- Where: `crates/snipdeck-store/src/store.rs:449-466`
- Scenario: the file is emptied or removed (a cleaner, a partial sync, a restore of the folder without it). The next call writes a new id; from then on the old backups are hidden, never pruned and not offered for rebuild (finding 1).
- Evidence: any read failure or bad content falls through to `getrandom` and `fs::write`; the write is not atomic and nothing recovers the id from the newest backup's name or manifest.
- Why tests miss it: `library_id.rs` covers create and re-read only.
- Fix direction: solved by the fix for finding 1; else recover the id from the backups folder when the file is missing.

## Dropped candidates
- V18 rebuilds `lists` (schema.rs:321-345): checked for cascade deletes and lost columns. Foreign keys are off around the steps (`migrations.rs:210-212`), `pragma_foreign_key_check` runs before commit (`:249-262`), the column list equals V13's plus `palette`, the one index is recreated, and no trigger or view names `lists`. A `pre-v<N>.bak` is written first. No finding.
- A failed migration setting the library aside: `is_damaged` (`store.rs:181-192`) excludes `Error::Migration`; nothing moves. No finding.
- Missing database beside attachments after a partly failed Erase: the next start sets the leftover `blobs` aside with a Danger notice. Needs a file delete to fail during Erase; the erase already reported failure.
- Erase with a chosen backup folder also deletes pre-id backups that another (old) library wrote there: needs two libraries, one of them never upgraded.
- Restore decides by id for items in the Trash: `Known` reads live lists and items only, so a trashed item comes back as a new one. Intended.
- Rebuild's salvage pass under `Restore`: ids differ in the fresh library, so matching falls back to place and content; edited items are added, nothing dropped.
- Open failure with no window: `main.rs:129` style `report_startup_failure` covers it (not traced past the call).
- In-flight PRs #119 and #121 touch no data code.

## Not verified
- Nothing was built or run; all behaviour is read from source.
- Windows: file locks during Erase and set-aside, `library.id` under antivirus or OneDrive, rename durability.
- The nine deferred DATA items (`docs/SPEC.md:278-290`) and the encryption/master-password code (unchanged since audit 3 apart from window handling in `unlock_binding.rs`) were not re-read in depth.
- Whether the Store build's Documents copy of a backup keeps or needs the id in its name.
