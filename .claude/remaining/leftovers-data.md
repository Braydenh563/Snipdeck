# leftovers-data (branch claude/leftovers-data, off claude/compassionate-pascal-pod8ux 9fe5d7b)

Triage of the scout's six possibly-open items, each checked against the current code. Result: all six are already done or gone; no code change was needed.

## Done
1. Blob GC during export/backup: ALREADY DONE. `Store::gc_blobs` returns an empty report while `hold.on` (store.rs:498-503); `archive_ctl.rs:209/321` holds the release for the job and releases at its end; test `a_hold_keeps_orphaned_blobs_until_it_ends` (store.rs:1034). `sweep_blobs` (main_ctl.rs:668) therefore needs no extra guard.
2. Panic payload in archive_job.rs: ALREADY DONE. `guard` (archive_job.rs:406-414) downcasts `&str`/`String` and logs it; test `a_panicking_worker_becomes_a_failed_outcome_of_its_step` covers both payload types.
3. Two-phase portable API: ALREADY DONE (fable2-last.md "Part B": `Decoded`/`Known`, `Work::Decode`, `Work::Rebuild`, async Settings/Help bindings, tests `two_phase.rs`, `archive_jobs.rs`). Nothing open.
4. PRIVACY-9, 10, 14, 15: DONE (fix-audit-privacy.md Done lines 22-26 name the code and tests; "Findings still open" section there is a stale copy of the audit list). PRIVACY-21: DONE in docs/crypto.md (rotation described at lines 29-35 and 173; no "old record overwritten" claim; paste-files folder correct for both unpackaged and Store builds, line 145). The line "PRIVACY-21 not done" in fix-audit-privacy.md predates that edit.
5. audit3-data Next: M4 merged (PR #58); M5 fixed (`archive_ctl.rs:254-261` `backup_deferred`, `lock_ctl.rs:540`, `main.rs` retry poll; audit data4.md row M5); M6 done (Help check warns for a network/synced data folder; English only); M7 done (`panel_select.rs move_to_list` records `Action::Move` with changes and shows an Undo toast).
6. fix-audit-platform: `used_underscore_binding` on `_bitmap` is gone: `eyedrop.rs` now has `_bitmap` only as the field declaration (276) and its initialiser (338); nothing reads it, so the lint cannot fire. `python3 -m unittest scripts/test_installer_check.py`: 32 tests OK on this branch.

## Next
- Nothing.

## Blocked / owner-only
- Windows clippy for eyedrop.rs is confirmed only by CI's Windows check.
