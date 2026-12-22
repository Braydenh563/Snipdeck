# Audit round 7, suite A: data

Snapshot 2375fcc. Pass A is the diff `e370ee295664..HEAD`; pass B is the gaps of round 6.
"read" means by reading only. Two tests were run; each result is given where it is used.

## 1. Coverage

### Pass A (changed code)

| File | Read | Not read, and why |
|---|---|---|
| snipdeck-store/src: every changed file | whole diff | - |
| snipdeck-portable/src: archive, backup, check, decoded, export, import, limits, plan, all importers | whole diff; backup.rs, export.rs, check.rs whole; import.rs 423-1420 | import.rs 1-422 outside the diff |
| snipdeck-portable/src/report.rs | 1-60 and 60-620, not only the diff | the rest: helpers and tests |
| snipdeck-core/src: card_title, name, text_tools, template, calc, locale | whole diff | - |
| snipdeck-core/src/template/ask.rs, learn.rs | non-test code whole | learn_tests.rs: names only |
| snipdeck-app/src: history_ctl.rs | diff, and 1-880 | the rest outside the diff |
| snipdeck-app/src: history.rs | diff, and 60-560 | the rest is mostly tests |
| lock_ctl.rs, maintenance.rs, updating.rs, open_failure.rs, archive_job.rs | diff | unchanged parts |
| lock_ctl/backup_key.rs, held.rs, archive_ctl.rs | whole | - |
| settings_ctl.rs (restore, rebuild, erase) | 436-1215 and the diff | unrelated settings |
| last_answers.rs, recent_ctl.rs, trigger_ctl.rs, editor_ctl (3 files), group_ctl.rs, main_ctl/items.rs | diff | not this area's list; read for the joins |
| Changed tests | names, and single tests near a candidate | not read as code |

### Pass B (gaps of round 6)

| File | Read | Not read, and why |
|---|---|---|
| store/groups.rs, triggers.rs | whole, without tests | - |
| store/rank.rs | 1-230 | the rest |
| store/migrations.rs | 1-490 | the rest is tests: names only |
| store/recent.rs | 215-500, 571-700, 830-1060 | the rest |
| store/keys.rs | 80-560 | 1-80 only in the diff |
| store/blobs.rs | 1-625 | tests |
| store/schema.rs | whole | - |
| portable importers | diff only | unchanged bodies |
| Windows: DPAPI, Hello, file locks, sign-out | nothing | needs Windows |

## 2. Findings

### D7-1 (low, S) One damaged Sensitive item still blocks every password change, and the new message says to clear Recent

- Round 6 finding 42. It is not fixed, and the message added since then gives advice that does not help.
- Proof: run. The patch zeroes the stored envelope of one item, then changes the password with the right one:

  ```
  assert!(changed.is_ok(), "the change was refused: {changed:?}");
  crypto.rs:1511: the change was refused: Err(Crypto(NotEncrypted))
  ```

  The missing-file case, set and remove, and the message shown are by reading (they share the same loop and `re_seal_problem`).
- Where: `crates/snipdeck-store/src/keys.rs`, `reseal_in_transaction` (`load_formats(..)?`, `decrypt_formats(..)?` for every
  encrypted item); `crates/snipdeck-app/src/controller/lock_ctl.rs:89` (`re_seal_problem`);
  `crates/snipdeck-ui/ui/toast_texts.slint`, `master-re-seal-failed`.
- Steps: a library with a master password where the stored bytes of one Sensitive item are missing or damaged (disk error, antivirus).
  Settings, change or remove the master password, with the right current password.
- What happens: the whole change rolls back. The user reads "Your library couldn't be encrypted again, so nothing was changed. If this
  keeps failing, clear Recent and try again." Clearing Recent cannot help: a Recent row that does not open is already deleted by the
  re-seal itself (`recent.rs:665-672`, `row_is_lost`). The user loses Recent, which has no Undo, and the change fails again.
- What should happen: the change completes for all that opens, or the message names the item.
- Why no test catches it: the password-change tests use whole items. `a_damaged_payload_does_not_lock_the_right_key_out` covers
  unlocking only.
- Tried to disprove: a skip or a count in the loop (none); a decision to refuse on purpose (none in `.claude/now.md`, the plan or
  `docs/crypto.md`); a fix on `claude/ul-undo-lock` (it does not change `keys.rs`).
- Smallest fix: sort the errors as `row_is_lost` does; for a lost item leave its envelope as it is, count it and say so. The old key
  goes into the history, so nothing more is lost. If the refusal is kept, return the item's title and drop the advice about Recent.
- Failing test: `a-proofs/data-damaged-item-blocks-password.patch`.

## 3. Checked and dropped

- Two items with the same file over 64 MiB make the archive unreadable (`export.rs:455` notes the hash before the write succeeds):
  the code is wrong, but no path stores such a file. Editor, drop, Explorer and Recent all cap at or below `max_attachment_bytes`,
  and an archive entry is at most 64 MiB. Run with the test limits lowered, the fault
  is real: one item left out, one written, and the read back gives `Malformed { entry: "manifest.json", detail: "assets: 0 found, 1 in
  the manifest" }`. Worth a one-line fix (note the hash after the write) if export limits ever change; not a finding today.
- A stored text, HTML or RTF over 5 MiB makes every backup unrestorable: capture and the editor cap text at 5 MiB, HTML with RTF at
  1 MiB (`clipboard_watch.rs:64`), and the importers check `TEXT_LIMIT`.
- An item with over 10,000 files makes a restore refuse: each file becomes an item of its own (`capture_files`).
- A group written before its parent makes a restore refuse: `groups_of` sorts by first row, then depth.
- A name only of invisible characters refuses the archive: `parse_name` reads it as "Unnamed".
- Sensitive content over the reader's budget: export holds to the same budget and names what it leaves out.
- A key held from before a password change is refused by the rebuilt library: `rotate_key_ring` takes the key marked for the new record.
- A rebuild gives the library a new id, so old backups turn foreign: the id is a file of its own and stays.
- Rebuild picks a nearly empty new backup: the confirmation shows its date, items and boards before anything is done.
- A backup's key kept when the restore then fails: it only adds a key to the history, or a key ring where there was none.
- Recent order after a second copy: the row is made new with a higher id, so order and pruning are right.
- Backup retention: files dated ahead, of another library, or after a shrink are not pruned.
- Undo can put one group's items in two lists: `restore_group` checks only that they exist; `claude/ul-undo-lock` refuses it.

## 4. Do the round 6 fixes hold

By reading, unless said. UL is `origin/claude/ul-undo-lock`, which is not merged here.

| # | Result |
|---|---|
| 1 | holds: the key is read again at the end of a rebuild; a locked library comes back locked |
| 2 | holds: large, very compressible files are written so that the reader's ratio check passes |
| 3 | holds |
| 14 | holds: only what the library already has is skipped |
| 23, 27, 34, 35, 39, 45, 67, 69 | hold |
| 30 | holds |
| 36 | holds: joined by id, or by name when only one fits on each side |
| 42 | does not hold: see D7-1 |
| 46 | holds for the paths read |
| 68 | holds: a list whose items are all duplicates is not made |
| 83 | holds: only one-character codes that fire inside words are dropped, as in the editor |
| 6, 8, 12, 16, 17, 18, 24, 25, 29, 44, 47, 48, 52, 58, 59, 60, 74, 75, 76, 77 | not in snapshot (UL) |
| 66 | holds: docs/format.md and `Limits` both say 256 MiB |
