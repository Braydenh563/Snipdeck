# Audit round 7, suite A: data

Snapshot 2375fcc. Pass A is the diff `e370ee295664..HEAD`; pass B is the gaps of round 6.
"read" means by reading only. Round 1 was mostly reading (two tests run). Round 2 was mostly running: section 5 lists
each property that was run and its result.

## 1. Coverage

### Pass A (changed code)

| File | Read | Not read, and why |
|---|---|---|
| snipdeck-store/src: every changed file | whole diff | - |
| snipdeck-portable/src: archive, backup, check, decoded, export, import, limits, plan, all importers | whole diff; backup.rs, export.rs, check.rs whole; import.rs whole, without tests | - |
| snipdeck-portable/src/report.rs | 1-60 and 60-620, not only the diff | the rest: helpers and tests |
| snipdeck-core/src: card_title, name, text_tools, template, calc, locale | whole diff | - |
| snipdeck-core/src/template/ask.rs, learn.rs | non-test code whole | learn_tests.rs: names only |
| snipdeck-app/src: history_ctl.rs | diff, and 1-880 | the rest outside the diff |
| snipdeck-app/src: history.rs | diff, and 60-560 | the rest is mostly tests |
| lock_ctl.rs, maintenance.rs | whole, without tests | - |
| archive_job.rs | 180-250, 350-590 and the diff | 1-180, 250-350: types and helpers |
| updating.rs, open_failure.rs | diff | unchanged parts |
| lock_ctl/backup_key.rs, held.rs, archive_ctl.rs | whole | - |
| settings_ctl.rs (restore, rebuild, erase) | 436-1215 and the diff | unrelated settings |
| last_answers.rs, recent_ctl.rs, trigger_ctl.rs, editor_ctl (3 files), group_ctl.rs, main_ctl/items.rs | diff | not this area's list; read for the joins |
| Changed tests | names, and single tests near a candidate | not read as code |

### Pass B (gaps of round 6)

| File | Read | Not read, and why |
|---|---|---|
| store/groups.rs, triggers.rs | whole, without tests | - |
| store/rank.rs | whole | - |
| store/migrations.rs | 1-490, and run from every version (section 5) | the rest is tests: names only |
| store/recent.rs | 215-1060 | 1-215 |
| store/keys.rs | 80-560 | 1-80 only in the diff |
| store/blobs.rs | 1-625 | tests |
| store/schema.rs | whole | - |
| portable importers: folder.rs (to the link check), csvtable.rs | whole, without tests | - |
| ditto.rs | 60-420 | the text decoding after 420 |
| beeftext, copyq, espanso, expander, history, phraseexpress, textexpander | diff only | unchanged bodies: no time |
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

### D7-2 (low, S) A restore into an empty library puts two lists, or two boards, of one name into one

- Proof: run. Two tests, one for lists and one for boards:

  ```
  left:  [("Work", "Notes", ["old note", "new note"])]
  right: [("Work", "Notes", ["old note"]), ("Work", "Notes", ["new note"])]
  ```

- Where: `crates/snipdeck-portable/src/plan.rs:700` (`have.add_board`) and `:723` (`have.add_list`): a board or list the restore has
  just made is entered among those "the library already has", so the next archived one of that name (any letter case) goes into it.
- Steps: delete the list "Notes", make a new list "Notes", take the old one back from the Trash (nothing there checks the name). Later,
  on a new computer or with "Rebuild from backup", restore the backup.
- What happens: one list with the items of both. For boards, their lists of one name join too. The second one's colour, icon, view and
  sort are lost. No item is lost and no message says it.
- What should happen: two lists, as in the backup.
- Why no test catches it: three tests in `tests/groups.rs` build on it (`a_restore_does_not_join_the_groups_it_has_just_made`,
  comment "the restore makes one list for both (as it always has)"). They are about groups.
- Tried to disprove: the editor refuses a taken name, so the names must come from the Trash (`restore_reporting` has no check) or
  from two imports of one file name. No decision about it in `.claude/now.md`; `docs/format.md` says "boards come back under their own
  names". The joining is therefore known to a test but not decided anywhere. If it is wanted, write it down and drop this finding.
- Smallest fix: remove those two lines. Tried: both proving tests pass, `archive_roundtrip` passes, and only the three group tests
  above fail, as they expect one list. Their setup must then say where the items go.
- Failing test: `a-proofs/data-restore-joins-same-named-lists.patch`.

### D7-3 (low, S) A restore does not bring back the first of two equal items

- Proof: run. `the_first_of_two_equal_items_comes_back` fails; the same test with the second one lost passes:

  ```
  left:  [";two"]
  right: [";one", ";two"]
  ```

- Where: `crates/snipdeck-portable/src/decoded.rs:262-276` (`keep_flags`, Restore).
- Steps: one list holds two items with the same title and the same content, each with its own trigger (or tags, label, pin). Delete the
  upper one for good, then restore a backup that has both.
- What happens: nothing comes back. The lost item is read first and takes the one "place" slot, which belongs to the item still there;
  that one is then known by its id. The trigger, tags and label of the lost one stay lost, though they are in the backup.
- What should happen: the lost one comes back, as it does when it is the lower one.
- Why no test catches it: no test removes one of two equal items before a restore.
- Tried to disprove: "Duplicate" gives the copy another title, so equal items come from an import, or from the same text saved
  twice. The content itself is still there once, so this is low.
- Smallest fix: first let every archived item that is found by id take its slot, then match the rest by place. Not tried.
- Failing test: `a-proofs/data-restore-skips-first-twin.patch`.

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
| 2 | holds: run (section 5) |
| 3 | holds: run (section 5) |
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

## 5. Properties run in round 2

Random steps come from a small seeded generator. "Passed" means every seed.

| Property | Size | Result |
|---|---|---|
| Export then import into an empty library, field by field: boards, lists, groups to depth 3, colours, folded, tags with parents, triggers with options, pins, use counts, order, templates, HTML, RTF, pictures, files, Sensitive with and without a password, long and emoji names. As new and as a restore; keeping boards and into one board | 25 libraries of 1 to 31 items | passed, but for D7-2 (names were then made unique) |
| The same as "skip duplicates": all content is there | same | passed |
| Items, a list or a board deleted for good, then a restore gives all back; a second restore adds nothing | 40 | passed, but for D7-3 (one seed) |
| A restore into a library that went on changing: no live item, group or order changes, all that is missing comes back, a second one adds nothing | 60 | passed |
| Rebuild (backup, then what the library still holds): every live item is in its list | 60 | passed |
| A restore stopped at the first and later rows of each of 9 tables: nothing changes, no blob file is left, a second try works | 1 library | passed |
| Backups made through set, change and removal of the password, some while locked: each opens with the living library's keys, the newest backup's or its own | 12 libraries, 8 backups each | passed |
| A password change stopped at each row it writes: content whole, old password opens, new one does not | 1 library, each item | passed |
| Retention with gaps, manual copies and changes of the number kept | 15 | passed |
| Very compressible files of many shapes read back | 1 set | passed |
| Disk full at any point of an export is an error | many cut points | passed |
| One blob file gone at a backup: the backup is made without the items that use it and reads back; an asset gone or emptied in the archive: the restore is refused with nothing written, or goes on with a warning (the test accepts both) | 8 libraries | passed |
| Group steps (make, nest, move, ungroup, join, trash, restore, whole lists): runs whole, no orphan parent, at most 3 levels, no lost item, a refused step changes nothing, delete then restore gives the same tree | 60 seeds, 90 steps | passed |
| A library written at each schema version, with rows added at each step, opened by this build: rows kept, foreign keys, search rows, unique ranks | every version | passed |
| A migration that fails at any step stays at the version before; the next open finishes | from 1, 7, 8, 10 and 16, every later step | passed |

Not run: a read-only folder (the container runs as root), a full disk during the blob sweep and the checkpoint, a process killed between
two steps (rows were refused instead), a lost Windows key file (needs Windows), a newer schema than the build (existing tests cover it).
"Last answers" are held in memory only, so no archive has them.
