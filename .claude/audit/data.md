# Data audit 3 (snapshot 9168f077)

## Scope and method (files read, what was not verified)

Read from the snapshot only (`git archive` of `origin/claude/compassionate-pascal-pod8ux` @ 9168f077). Nothing was built or run: every finding is by reading code and tests. No Windows behaviour was observed (lock file, DPAPI, rename durability, OneDrive).

Read in full or in the relevant ranges:

- `crates/snipdeck-portable/src`: `backup.rs`, `export.rs`, `check.rs`, `limits.rs`, `dto.rs` (manifest), `decoded.rs` (keep flags, apply), `plan.rs:259-640`, `import.rs:47-62, 540-582, 640-1010`; tests `restore_identity.rs`, `archive_roundtrip.rs`, `foreign_files.rs` by grep.
- `crates/snipdeck-store/src`: `store.rs` (open, empty-database refusal, set-aside, reader, blob GC, lock), `migrations.rs:155-372`, `blobs.rs:604-611`, `error.rs:169-184`, `keys.rs:125-150`.
- `crates/snipdeck-app/src`: `archive_job.rs`, `controller/archive_ctl.rs`, `controller/settings_ctl.rs` (restore, rebuild, import finish, erase), `controller/lock_ctl.rs` (unlock path), `maintenance.rs`, `main.rs:819-860`, `paths.rs:212-238`, `help_binding.rs:644-700`, `doctor.rs:397-450`, `drafts.rs:37`; `tests/import_preview.rs` by grep.
- `crates/snipdeck-ui/ui`: `toast_texts.slint:229`, `settings.slint:1551, 1641, 1794, 2062, 2080`, `help.slint:86-126`.
- `docs/SPEC.md:145, 278-296`.

Not read or only spot-checked by grep: `archive.rs` (zip reader guards), `aside.rs`, `folder.rs`, the importers other than a grep of `ditto.rs`, `beeftext.rs`, `copyq.rs`. DATA-31 and DATA-35 below are marked accordingly.

Open branches: `git diff --stat 9168f077 origin/claude/<b>` over `crates/snipdeck-portable`, `crates/snipdeck-store` and the app files named above is empty for dropdowns (#37), template-help (#34), boards-manage (#36), boards-drag and ci-split (#38). edge-polish is not a descendant of the snapshot (older history) and has no `MergeStrategy::Restore` in the app either. So no open branch fixes or changes anything below. perf-lag and symbols-math-runes: not on remote, could not check.

## Earlier findings: status

| Id / title | Status | Evidence |
|---|---|---|
| DATA-1 restore drops items with the same text | **still open in the app** (library side fixed) | `MergeStrategy::Restore` exists (`import.rs:47-62`, `tests/restore_identity.rs`) but the app never passes it: `archive_job.rs:176-184`. Finding 1 |
| DATA-2 restore makes second boards of the same name | **still open in the app** | `plan.rs:432, 454` reuse a board/list only when `reuse_existing`, set only for Restore (`decoded.rs:329`). Finding 1 |
| DATA-3 a backup is not the whole library | partly fixed | Export writes empty boards/lists and every tag (`export.rs` `every_tag`); Settings now says "the Trash is not in it" (`settings.slint:1641`). Restore still drops unused tags and empty boards (Finding 1) |
| DATA-4 one unreadable attachment stops every backup | fixed | `export.rs:169-171` `left_out`; item is skipped and named. Residual: Finding 8 |
| DATA-5 unopenable database ends the app | fixed for a provably damaged library | `store.rs:208` `open_or_set_aside`; toast `toast_texts.slint:229` (wrong wording: Finding 5) |
| DATA-6 zero-length database opens as empty | fixed | `store.rs:147-160` `refuse_empty_database`; `backup.rs:295` `shrunk`. Residual: Finding 9 |
| DATA-7 Erase deletes files that are not ours | fixed | `settings_ctl.rs:244, 271` allow-list; test `erase_deletes_the_library_and_leaves_what_is_not_ours` |
| DATA-8 list text taken from the archive | fixed | `plan.rs` `build_item` recomputes the preview from the text |
| DATA-9 import installs triggers unasked | fixed | `settings_ctl.rs:798-860` `install = restoring \|\| install_triggers`; `vet_triggers` |
| DATA-10 counters and times trusted | fixed for imports | `import.rs:543, 559-582` `distrust_claims`. Side effect on restore: Finding 1 |
| DATA-11 preview is a full import | fixed | `Decoded::preview` writes nothing |
| DATA-12 backup that cannot be restored (256 MiB sensitive) | fixed | export enforces the cap, leaves the item out and names it |
| DATA-13 backups only beside the library | fixed | backup folder setting; `paths.rs:212-232`. New problems: Findings 2, 6, 9 |
| DATA-14 rotation keeps only newest N | fixed | `backup.rs` weekly (4) and monthly (6) tiers |
| DATA-15 "Back up now" overwrites today's file | fixed | `backup.rs:247` `run_manual` writes `-HHMMSS` |
| DATA-16 zero-byte file counts as today's backup | fixed | `backup.rs:218` `path.exists() && check_archive_path(..).is_ok()` |
| DATA-17 "Backups to keep" applied late | fixed | `set_backups_keep` applies retention, count shown (`settings.slint:1736`) |
| DATA-18 pre-upgrade copy never removed, not restorable | still open, deferred by decision | `docs/SPEC.md:282`; `migrations.rs` `write_backup` unchanged |
| DATA-19 `snipdeck.damaged-*` kept for ever | still open, deferred | `docs/SPEC.md:283` |
| DATA-20 import flattens to one board | still open, deferred | `docs/SPEC.md:284` |
| DATA-21 export is all or nothing | still open, deferred | `docs/SPEC.md:285` |
| DATA-22 no guard for a synced or network data folder | still open | Settings warns about a synced *backup* folder only; no detection of the data folder found in `paths.rs` or `doctor.rs` (grep only). Finding 4 |
| DATA-23 permission error reported as "in use" | fixed | `error.rs:169, 184` `NotAllowed` |
| DATA-24 maintenance on the UI thread | still open, deferred | `docs/SPEC.md:286` |
| DATA-25 unsaved `maintenance.json` reruns jobs | still open, deferred | `docs/SPEC.md:287` |
| DATA-26 state-file temps never cleaned | fixed | `maintenance.rs:100` `remove_stale_temps(data_dir, STATE_FILE)` |
| DATA-27 Trash purge trusts the clock | fixed | `maintenance.rs:415-500` one-day hold after a clock jump, `TrashPurgeHeld` |
| DATA-28 draft recovery stops at 256 KiB | still open | `drafts.rs:37` `MAX_FILE_BYTES = 256 * 1024`. Finding 10 |
| DATA-29 blob rename not made durable on Windows | still open, deferred | `docs/SPEC.md:288`; `blobs.rs:604-611` |
| DATA-30 `gc_blobs` ignores pending blobs | fixed | `store.rs:462` skips `is_pending`; test `the_sweep_keeps_a_pending_blob_however_old` |
| DATA-31 importers drop data quietly | partly fixed, not fully rechecked | Ditto reports `Warning::NonTextSkipped` (`importers/ditto.rs:30`); folder depth not rechecked |
| DATA-32 no undo for an import | still open, deferred | `docs/SPEC.md:289` |
| DATA-33 Erase is a plain delete and drops the lock | partly fixed | Dialog now says files may be recoverable (`settings.slint:2080`); lock still released during the wipe. Finding 11 |
| DATA-34 missing against competitors | partly fixed, rest deferred | read-back check, last-backup line and shrink notice done; rest `docs/SPEC.md:290` |
| DATA-35 toast wording | not rechecked beyond the set-aside toast | Finding 5 |
| final.md 2: chosen backup folder ignored in two places | fixed | `paths.rs:212-238`, `help_binding.rs:650` use `backup_folder` |
| final2.md | no data findings | - |

## New and still-open findings, most severe first

### 1. high: Restore and Rebuild never use the restore strategy, so they drop and duplicate data
`crates/snipdeck-app/src/archive_job.rs:176-184`

- **Scenario:** A user keeps the same text twice (one copy with trigger `;ty` in "Mail", one in "Chat"). The database is damaged; they press Rebuild from backup (or Restore on a new PC). One of the two items is gone, with no notice beyond a skipped-duplicates count. Every item's use count and last-used time is reset to zero, so "most used" ordering and trigger-prefix ranking are lost. Tags that no item uses and empty boards and lists are not restored. A Restore into a library that still has its boards adds a second "Home" beside "Home". Settings promises otherwise: "A backup holds every board, list, item and tag ... Restoring adds back what is missing" (`settings.slint:1641`).
- **Evidence:** The only place the app builds import options:
  ```rust
  fn read_options<L: Library>(lib: &L, layout: BoardLayout) -> ImportOptions<'_> {
      ImportOptions {
          merge: MergeStrategy::SkipDuplicates,
  ```
  It serves import, restore and both halves of rebuild. `grep MergeStrategy::` over `crates/snipdeck-app/src` finds this line only. Consequences in the library: `decoded.rs:180` `seen.insert(i.content_hash)` (content only); `decoded.rs:329` `reuse_existing = merge == Restore`; `plan.rs:352` keeps all tags only when `reuse_existing`; `plan.rs:432, 454` reuse an existing board or list only when `reuse_existing`; `import.rs:543` `distrust_claims(&mut plan, now, options.merge == MergeStrategy::Restore)` zeroes `use_count` and `last_used_at` otherwise (`:559-582`).
- **Why tests miss it:** The fix for DATA-1/2 is tested in the portable crate, where tests pass `MergeStrategy::Restore` themselves (`tests/restore_identity.rs`). The app tests (`tests/import_preview.rs:174, 285`) restore distinct items into an empty store, where both strategies give the same result.
- **Fix direction:** Carry the purpose (import, restore, rebuild) into the worker and use `MergeStrategy::Restore` for Restore and for the backup half of Rebuild. Add an app-level test: two items with the same text, a use count, an unused tag and an empty list; back up, rebuild, compare.
- **Open branches:** none touches `archive_job.rs` or the portable crate.
- **Verified by:** second read of the `read_options` call sites (Decode and Rebuild both use it) and the grep above. Not run.

### 2. medium: two libraries that share one backup folder block and prune each other
`crates/snipdeck-portable/src/backup.rs:209-218` (also retention `:382`, shrink check `:295`; manifest `dto.rs:24-39`)

- **Scenario:** A user sets the backup folder to the same OneDrive folder on the desktop and the laptop (the setting exists to get backups off the disk). The PC that starts second each day finds `snipdeck-backup-YYYYMMDD.snipdeck`, valid, and reports "not due": its library is never backed up. Retention on each PC deletes the other's files, the shrink check compares one library's count with the other's, and the Restore list and "Rebuild from backup" offer the other PC's library as the newest backup.
- **Evidence:** `if path.exists() && check_archive_path(&path, Depth::Counts).is_ok() { ... NotDue }`. File names carry only the date; the manifest has no library id, so nothing can tell whose file it is.
- **Why tests miss it:** every backup test uses one library and one folder.
- **Fix direction:** a library id (created once, kept in the database) in the manifest and the file name, or a per-library subfolder; "today's backup exists", retention, shrink and the rebuild pick count only this library's files; Restore shows other libraries' files labelled.
- **Open branches:** none.
- **Verified by:** re-read of `run_if_due` and the manifest fields. Not run.

### 3. medium: a master-password library that is locked at each tick gets no backup, and nothing says so
`crates/snipdeck-app/src/controller/archive_ctl.rs:242-256`, `crates/snipdeck-app/src/main.rs:849-857`

- **Scenario:** A user with a master password starts the PC; Snipdeck starts locked. The first maintenance run is 2 s after start, before a password can be typed; the next is 6 hours later, by which time the idle lock has closed the library again. The daily backup is deferred each time. No toast (`maintenance.rs` `into_toast` is quiet for `Cause::Locked`), and unlocking does not start it. The only sign is a warning in Help's check after 3 days (`doctor.rs:23, 437`), which the user has to open. A user who unlocks, works ten minutes and leaves, every day, can have no backups at all.
- **Evidence:** `deferred_while_locked(self.store.key_ring_exists()..., self.store.is_unlocked())?;` with the comment "the next tick tries again, and the unlock makes it complete". The ticks are only `first.start(SingleShot, FIRST_DELAY, ..)` and `every.start(Repeated, INTERVAL, ..)`. `lock_ctl.rs:534-549` `complete_unlock` prunes recents, restores the editor and shows a toast; it starts no maintenance.
- **Why tests miss it:** `a_locked_library_defers_its_backup_and_the_next_tick_retries` (`maintenance.rs:742`) proves the backup stays due; no test covers when the next tick comes.
- **Fix direction:** run the due backup when the library is unlocked (a flag set by the deferral, consumed after `complete_unlock`), and show "no backup for N days" in Settings > Backups, not only in Help.
- **Open branches:** none touches `lock_ctl.rs`, `archive_ctl.rs` or `maintenance.rs`.
- **Verified by:** grep for callers of `begin_daily_backup` and of the maintenance run (timers only), and reading `complete_unlock`. Whether Windows Hello unlocks without a prompt at start was not checked; if it does, Hello users are less exposed.

### 4. medium: a data folder inside a synced or network folder is not detected (DATA-22, still open)
`crates/snipdeck-app/src/paths.rs:212` (open path; no check exists)

- **Scenario:** `--data-dir` or a redirected profile puts the library in OneDrive or on a share. The lock file is per machine, so two PCs open the same SQLite WAL database; the sync client copies `snipdeck.db` without its WAL. Result: a damaged or rolled-back library.
- **Evidence:** no detection found by grep for sync or network terms in `paths.rs` and `doctor.rs`; the only warning is for the backup folder in Settings. Not in the deferred list at `docs/SPEC.md:278-290`.
- **Why tests miss it:** needs a real sync client or share.
- **Fix direction:** at open, detect a network drive or a known sync root and warn once; add it to Help's checks.
- **Open branches:** none.
- **Verified by:** grep only; a detection that uses other words elsewhere in the app would have been missed.

### 5. low: the set-aside toast names a command that does not exist, and rebuild picks the newest file by name
`crates/snipdeck-ui/ui/toast_texts.slint:229`, `crates/snipdeck-app/src/help_binding.rs:650-652`, `crates/snipdeck-app/src/doctor.rs:397-415`

- **Scenario:** The library is damaged and moved aside; the app opens empty and says "Settings > Rebuild from backup restores your newest backup." Settings has no such command (Backups has a per-row Restore, `settings.slint:1794`). Rebuild is a fix button in Help that is offered only when the integrity check fails, which the fresh library passes. If the user finds Restore a day later, the fresh, nearly empty library has already written a daily backup that sorts first.
- **Evidence:** the toast text; `help.slint:126` is the only "Rebuild from backup…" control; `ask_rebuild` takes `list_backups(..)` then `.into_iter().next()`.
- **Why tests miss it:** texts are not checked against the UI; the set-aside path is tested at the store level.
- **Fix direction:** make the toast say "Settings > Backups > Restore" (or give it a Restore action); after a set-aside, hold the daily backup until the user has restored or dismissed; let rebuild pick the newest readable backup with the most items.
- **Open branches:** none.
- **Verified by:** grep of all `.slint` files for "Rebuild from backup".

### 6. low: Erase says the backups go, but backups in a chosen folder stay
`crates/snipdeck-app/src/controller/settings_ctl.rs:875` (`erase_library`), text `crates/snipdeck-ui/ui/settings.slint:2062, 2080`

- **Scenario:** A user who moved backups to another folder erases the library before handing the PC on. The dialog says "Deletes every board, list, item and backup on this PC". The archives in the chosen folder, with every item, are untouched.
- **Evidence:** `wipe_library(data_dir)` walks only the data folder (`is_library_file` lists `"backups"` there); nothing reads `backup_folder()`.
- **Why tests miss it:** the erase test uses the default folder.
- **Fix direction:** erase the chosen folder's `snipdeck-backup-*.snipdeck` files too, or name the folder in the dialog and say its backups stay.
- **Open branches:** none.
- **Verified by:** re-read of `erase_library` and `wipe_library`.

### 7. low: restore matches by names, so anything renamed or moved since the backup comes back twice
`crates/snipdeck-portable/src/plan.rs:432-460`

- **Scenario:** After Finding 1 is fixed: a user renames the board "Work" to "Job", then restores yesterday's backup to get one deleted item back. Every item of that board is added again under a new "Work". Same for an item whose title was edited.
- **Evidence:** under `reuse_existing`, boards and lists are found by name and items by list, title and content; the ids in the archive are not used.
- **Why tests miss it:** `restore_identity.rs` restores into an unchanged or empty library.
- **Fix direction:** match by stored id first (same library id, see Finding 2), then by name.
- **Open branches:** none.
- **Verified by:** reading the matching code; latent today because the app does not reach it.

### 8. low: over a whole-library limit, the backup still fails as a whole
`crates/snipdeck-portable/src/export.rs:187, 247, 502`

- **Scenario:** A library passes 100,000 items, 8 GiB of attachments or 256 MiB of `items.json`. Every daily backup fails from then on; the last good one ages out of the daily tier.
- **Evidence:** these sites return `Error::LimitExceeded`, which `left_out` (`:169-171`) does not cover.
- **Why tests miss it:** limits are tested as errors, which is the intended result at that level.
- **Fix direction:** warn well before a limit in Help's checks; keep the failure toast specific.
- **Open branches:** none.
- **Verified by:** re-read of `left_out`.

### 9. low: a missing database beside its attachments opens a new empty library; the empty-file check ignores a chosen backup folder
`crates/snipdeck-store/src/store.rs:147-160`

- **Scenario:** A sync client or a cleaner removes `snipdeck.db` (not truncates it), or the file is zero bytes while the backups are in a chosen folder and there are no attachments. The app opens an empty library without a word, and the next daily backup of that empty library enters the rotation.
- **Evidence:** `let empty = fs::metadata(db_path).is_ok_and(|m| m.is_file() && m.len() == 0); if !empty { return Ok(()); }`; the evidence looked for is `folder.join("backups")` only.
- **Why tests miss it:** tests cover the zero-length file with the default folder.
- **Fix direction:** treat "no database but blobs, a WAL or backups exist" the same way; pass the real backup folder in.
- **Open branches:** none.
- **Verified by:** re-read of the function. The shrink guard (`backup.rs:295`) limits the damage when the last backup held four or more items.

### 10. low: draft recovery stops at 256 KiB (DATA-28, still open)
`crates/snipdeck-app/src/drafts.rs:37`

- **Scenario:** A crash while editing a 1 MB text loses the unsaved edit; item text may be 5 MB.
- **Evidence:** `const MAX_FILE_BYTES: u64 = 256 * 1024;` checked at `:166` and `:187`.
- **Why tests miss it:** the cap is tested as intended behaviour.
- **Fix direction:** raise the cap to the item text limit, or save large drafts less often.
- **Open branches:** none.
- **Verified by:** grep of the constant and its uses.

### 11. low: Erase releases the folder lock while it wipes (DATA-33, partly open)
`crates/snipdeck-app/src/controller/settings_ctl.rs:875`

- **Scenario:** A second Snipdeck start during an erase opens the half-deleted folder.
- **Evidence:** the store, and its lock with it, is dropped before `wipe_library` runs. The wording half of DATA-33 is fixed.
- **Why tests miss it:** single process.
- **Fix direction:** keep the lock file handle across the wipe (the file is on the keep list already).
- **Open branches:** none.
- **Verified by:** reading `erase_library`; the window is short.

### Deferred by decision, still open (not counted above)
DATA-18, 19, 20, 21, 24, 25, 29, 32, 34: `docs/SPEC.md:278-290` records each with its reason. Applying an import or restore on the UI thread is a documented limit (`docs/SPEC.md:296`).

## Dropped after second look

- Import/restore apply blocks the UI: documented known limit, SPEC:296.
- Relative backup folder path: the folder chooser gives absolute paths.
- Export sees a half-written library: the worker reads through a snapshot reader with blob release held.
- `left_out` treats any store error as the item's own: the item is named in the result and the shrink guard covers a mass failure.
- Use counts from foreign files: zeroed by `distrust_claims`.
- Trash not in backups: now stated in Settings (`settings.slint:1641`).

## Clean areas (checked, nothing found)

- Backup write: `.part`, `sync_all`, rename, read-back at full depth, stale `.part` removal, exact-name parsing in retention.
- Archive job: read-only reader with `begin_snapshot`, `hold_blob_release`, one archive at a time.
- Migrations: one transaction per step with `user_version`, pre-upgrade copy by `VACUUM INTO` a temp file then rename.
- Store open: WAL, `synchronous=FULL`, folder lock, empty-file refusal, set-aside of a damaged library, rebuild marker.
- Blob GC skips pending blobs; Trash purge holds after a clock jump.
- Erase allow-list leaves foreign files alone.
- Hostile `.snipdeck` validation in the import builder: size and hash checks, encrypted-but-not-sensitive refused, tag and group loops refused, triggers opt-in and vetted, preview recomputed. The zip reader itself (`archive.rs`) was not re-read in this pass.
