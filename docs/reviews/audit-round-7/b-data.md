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
- Fixed on this branch in `8e4384a1` (test `a_trashed_code_gives_way_by_its_own_case_rule`, cases ignore and adapt; "follow" above is `CaseMode::Adapt`).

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
- Cured by `claude/p1-backup-keys` (`570bea6d`, read): unreadable items are now named with their place; the "clear Recent" message is left only for other re-seal failures.

### D3 (medium): the item editor's draft leaves out the trigger (and "Always paste as plain text")

- `crates/snipdeck-app/src/drafts.rs` `Draft` (no trigger, trigger options or `always_plain` field); `controller/editor_ctl.rs:238-260` `draft_of`; `controller/editor_ctl/open.rs:560-618` `restore_draft`.
- Steps: New item (or edit one), type a title, text and the trigger `;sig`, and close the window the editor was opened from (or lose the app to a crash after the 2 s tick). Open New item again.
- Happens: title and text come back under the restored-draft notice; the trigger is empty (or the old one) and the plain-paste switch is back to its old value. Save writes the item without them. When only the trigger or the switch was changed, the draft equals the baseline and nothing at all is kept.
- Should: a restored draft holds every field the person changed, as the park path's comment says ("keeps what was typed as its draft").
- Why no test: the draft tests type title, content, label and tags; none sets a trigger or `always_plain` before parking.
- Smallest fix: add `trigger`, its options and `always_plain` to `Draft` (`#[serde(default)]`), fill them from the slot and the input, restore them. `claude/ul-undo-lock` rewrites `Draft` (adds `opened`) and still has none of the three, so build on it.
- Failing test: `patches/b-data-D3-D4.patch` (`a_parked_new_item_keeps_its_trigger_and_plain_paste_choice`).
- Effort S. Proof: run (fails: trigger `""`, expected `";sig"`).

### D4 (medium): a New item editor that was opened with text keeps no draft, so closing its window loses everything typed

- `crates/snipdeck-app/src/controller/editor_ctl/open.rs:170-176` (`open_text_in` sets `no_draft = true` whenever text is supplied, whether or not an older draft exists); `editor_ctl.rs` `item_editor_autosave` returns early on `no_draft`, so `item_editor_park` and the quit flush keep nothing.
- Steps: Main window, type in quick add, More options (or make a template from examples); keep writing in the editor; close the Main window to the tray (the editor closes with it), or choose Quit in the tray, or lose the app to a crash.
- Happens: the editor closes without asking and the text is gone: no draft, and the quick-add field no longer holds it.
- Should: the typed text survives like any other New item. The reason given for `no_draft` is to protect an older half-typed draft, which only needs protecting when one exists.
- Why no test: the tests check that the older draft survives a prefilled editor; none parks a prefilled editor and looks for its own text.
- Smallest fix: set `no_draft` only when `drafts.load(DraftKey::New)` is `Some` (and then ask before closing, or keep a second draft key); keep it for the secret-paste path.
- Failing test: `patches/b-data-D3-D4.patch` (`text_typed_in_a_prefilled_new_item_survives_its_window_closing`).
- Effort S. Proof: run (controller level: content is empty after reopening).

## Checked and not reported

Rebuild after a lock, weekly check against restore, rebuild and erase, blob release while two workers read, one export of a very compressible item, duplicates within one import, Undo seats after several moves, group pairing and `import_groups` with trashed members, backup password adoption in a library with no key ring (matches SPEC 5.7).

## Coverage

| Area | State |
|---|---|
| Pass A: store (crypto, keys, store, batch, fts, groups, items, rank, recent) | read; tests and migrations tests skimmed |
| Pass A: portable archive, import, decoded, check, plan, report; csvtable, espanso | read |
| Pass A: beeftext, ditto, folder (importer and `folder.rs`), expander, textexpander, phraseexpress, copyq, importers/history, importers.rs | read in the second pass, code only, tests skipped; nothing found |
| Pass A: app settings_ctl, lock_ctl and backup_key, archive_ctl, archive_job, maintenance, history_ctl | read |
| Pass A: app editor_ctl open and save, drafts, autosave, park and quit flush | read in the second pass (D3, D4) |
| Pass A: app history.rs | skimmed: `History` record, undo, redo and trim only; `claude/ul-undo-lock` rewrites it |
| Pass B: store triggers.rs | read (D1) |
| Pass B: groups.rs heal_restored, restore_group, place_run, reparent_group, join_group | read |
| Pass B: migrations.rs, the SQL of V9 to V19, tags rekey, fts rebuild | read in the second pass; nothing found |
| Pass B: drafts.rs, hello_ctl | read in the second pass; drafts D3 and D4; hello_ctl nothing |
| Pass B: migration tests, properties.rs, schema V1 to V8 bodies | not read |
| Windows: DPAPI key store, Hello, file replacement during rebuild | not run |
