# Audit round 7 B: data

Snapshot 2375fcc. Pass A: diff e370ee295664..HEAD. Pass B: what round 6 left unread.

## Findings

### D1 (low): a trashed "ignore case" trigger is not freed when another item takes the same code in other letters

- `crates/snipdeck-store/src/triggers.rs` `TriggerBook::read` (the `trashed` loop: `Trigger::new(&text)`, so the stored `fires` and `case_mode` are dropped and every trashed code is treated as case-exact).
- Steps: give item A the trigger `;sig` with case "ignore" (or "follow"). Move A to the Trash. Give item C the trigger `;SIG` with case "exact" (refused while A is live, accepted now). Restore A.
- Happens: both rows are live and are the same code under the rules `set_trigger` enforces. Saving C again (the editor re-sets the trigger of any item that has one, `editor_ctl/save.rs:310`) fails with `TriggerTaken(";sig")`, also for a title-only edit.
- Should: claiming a code frees every trashed code that is the same code under the two case rules, as the exact-text case already does.
- Why no test: `tests/triggers.rs` `a_code_taken_while_the_item_was_in_the_trash_is_not_given_back` uses the same letters and default options.
- Smallest fix: select `trigger, fires, case_mode` for the trashed rows and build them with `stored(..)`.
- Failing test: `patches/b-data-D1.patch` (`cargo test -p snipdeck-store --test zz_bdata_trigger`), fails today with `TriggerTaken(";sig")`.
- Effort S. Proof: run.

### D2 (low): a master password change blocked by one unreadable sensitive item tells the user to clear Recent, which cannot help

- `crates/snipdeck-ui/ui/master_password.slint:124` (the `re-seal-failed` text); `crates/snipdeck-store/src/keys.rs:135-140` (`reseal_in_transaction`).
- Known item 42 (round 6) is that one unreadable sensitive item blocks every change. What is new is the advice added since: "If this keeps failing, clear Recent and try again."
- Steps: a large sensitive item whose blob file is lost or damaged (or any payload that no longer opens). Settings, change or remove the master password; follow the message and clear Recent; try again.
- Happens: the loop over `items WHERE encrypted = 1` still fails on that item (`decrypt_formats(..)?`), and the Recent history is gone for nothing. Recent rows that are lost cannot be the blocker: `recent::reseal` deletes them (`row_is_lost`); only a passing read or database error on a Recent row stops the change.
- Should: the message does not send the user to destroy data that is not in the way; for an item that does not open it names the item (or says an item, and that it must be deleted and also removed from the Trash).
- Why no test: the tests check that the change fails and which message kind is chosen, not whether the advice clears the cause.
- Smallest fix: drop the "clear Recent" sentence, or have `rotate_key_ring` report which table failed and word the two cases.
- Failing test: store test with a sensitive blob item, delete its blob file, `clear_recent`, then rotate: still an error (expected: the error names the item).
- Effort S (text) / M (name the item). Proof: read.

## Checked and not reported

Rebuild after a lock, weekly check against restore, rebuild and erase, blob release while two workers read, one export of a very compressible item, duplicates within one import, Undo seats after several moves, group pairing and `import_groups` with trashed members, backup password adoption in a library with no key ring (matches SPEC 5.7).

## Coverage

| Area | State |
|---|---|
| Pass A: store (crypto, keys, store, batch, fts, groups, items, rank, recent) | read; tests and migrations tests skimmed |
| Pass A: portable archive, import, decoded, check, plan, report; csvtable, espanso | read |
| Pass A: beeftext | skimmed |
| Pass A: ditto, folder, expander, copyq, importers/history, importers.rs | not read |
| Pass A: app settings_ctl, lock_ctl and backup_key, archive_ctl, archive_job, maintenance, history_ctl | read |
| Pass A: app history.rs, editor_ctl open and save | skimmed (history.rs is being changed by ul-undo-lock) |
| Pass B: store triggers.rs | read (D1) |
| Pass B: groups.rs heal_restored, restore_group, place_run, reparent_group, join_group | read |
| Pass B: migrations body, drafts and editor lifecycle, hello_ctl | not read |
| Windows: DPAPI key store, Hello, file replacement during rebuild | not run |
