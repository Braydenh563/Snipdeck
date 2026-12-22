# Audit round 7, suite B: second pass (code no audit had seen)

Critical 0, high 0. Medium: U1, U2, N1, N2 (all seen failing by test). Low: U3, U5, C1, N3, N4, N5.
Branches read: undo `claude/ul-undo-lock` 3ecde2dc, clipboard `claude/p2-paste-target` fe571faa,
item naming `claude/p1-backup-keys` 570bea6d. Nothing run on Windows.

---

# Audit B second pass: Undo and history.rs (key ul)

Reviewed `2375fcc...3ecde2dc -- crates`. **No test was compiled or run**: the shared cargo lock was held by other jobs for most of the pass, and the pass was closed while snipdeck-ui was still building. Every finding is proof = read, so none is proven; the severities are what each would be if its test fails.

Tests for U1 to U5 are in `patches/b2-U1.patch` (one file for all, `controller/tests/zz_bul.rs`). Syntax checked with rustfmt only. U5 only prints; it asserts nothing. U4 does not assert its setup after the second drag.


## Result of the test run (coordinator; this replaces every "read" and "unproven" below)

- U1 medium, **run**: both tests fail, the group is split (purged anchor, and sensitive edit).
- U2 medium, **run**: fails, Undo of a pin moves the item back to its old list.
- U3 low, **run**: fails, the deleted tag does not come back for the other items.
- U4 **not reproduced**: its test passes. Not a finding.
- U5 low, **run**: Undo of the mark while locked fails and the older pin Undo fails too; may be intended.

## U1: Undo can split a group after a later group move is forgotten (medium, unproven)
- Where: `history.rs:898` (`forget_gone`), `history.rs:1235` (`forget_barrier`), `controller/history_ctl.rs:566` (`regroup`).
- Steps: group [Two, Three]; drag Two below Greeting (leaves the group); drag the group below Five; delete Five and purge it (or: Five is sensitive, edit it, Undo to the barrier). Undo.
- Happens (by reading): the group move named Five, so it is forgotten whole. The older drag-out step does not name Five and stays. Its undo puts Two back into the group by `set_item_group`, which does not check that the run is contiguous, while the group now sits elsewhere.
- Should: that step is forgotten too, or Two is not regrouped when the run would split.
- Why no test catches it: `undo_lock.rs` covers the case where the older step also names the purged row.
- Fix: when a placing step is dropped, drop older placing steps in the same list; or have `regroup` check contiguity. Tests: `u1_*`. Effort M.

## U2: Undo of a field change can move an item to another list (medium, unproven)
- Where: `controller/history_ctl.rs:440` (`put_back`), `history.rs:898`.
- Steps: pin One and Two together; move both to Links; delete Two and purge it; Undo.
- Happens (by reading): the move step is dropped whole, the pin step is filtered down to One and kept. `put_back` writes the whole old snapshot, `list_id` included, so "Undid pin" also sends One back to its old list.
- Should: only the pin is taken back.
- Why no test catches it: the filtered-step tests check the field, not the list.
- Fix: `put_back` writes only the fields that differ between `before` and `after`. Test: `u2_*`. Effort M.

## U3: A tag delete can be lost for every item because of one barrier (low, unproven)
- Where: `history.rs:1235`, `history.rs:898`.
- Steps: tag a sensitive item and a plain one; delete the tag; edit the sensitive item; Undo to the barrier; Undo.
- Happens (by reading): `needs()` leaves out the items that only carry the tag, so `forget_gone` changes nothing, the step still overlaps the barrier and is dropped. The tag cannot be restored for the plain item.
- Should: as the doc comment says, what the step did to other items stays.
- Fix: take the barrier item out of the DropTag carriers. Test: `u3_*`. Effort S.

## U4: The move toast's Undo after a later reorder can split a group (medium, unproven)
- Where: `history_ctl.rs:722` (`undo_step`), `history.rs` `Step::depends`.
- Steps: group [Two, Three]; drag Two to another list; drag One (the row above the group) below Greeting; press Undo on the move toast, if still shown.
- Happens (by reading): the two steps share no name, so the older one is offered. Two is seated after One, then regrouped into its group, which is elsewhere.
- Should: no split; refuse, or seat by the group's current place.
- Note: the branch's remaining-work file already lists an out-of-order toast Undo as a way to split a group. I found no user-facing known limit for it in the diff.
- Test: `u4_*`. Effort S to M.

## U5: Undo of a Sensitive mark while locked blocks older steps (low, unproven)
- Where: `history_ctl.rs:546` (`permanent`), `snipdeck-store/src/items.rs:652`.
- Steps: pin Two; mark One sensitive; set a password; lock; Ctrl+Z twice.
- Happens (by reading): clearing the mark returns `EncryptionLocked`, which keeps the step, so the older pin cannot be undone until unlock.
- Should: probably a message that says to unlock. Waiting for unlock may be intended.
- Test: `u5_*` (prints the messages). Effort S.

## Checked and dropped
- Erase library reopening a parked sensitive editor: the fresh store holds no data key, so `parked_editor_next` restores nothing.
- Trigger taken by another item before Undo: `put_back` ignores `TriggerTaken` and `SensitiveTrigger`.

## Coverage
| Area | How |
| --- | --- |
| `history.rs` (non-test) | read, mostly |
| `controller/history_ctl.rs` | read |
| store batch, groups, items, repo, trash diffs | read |
| editor_binding, toasts, wording, editor, lock, panel, settings diffs | read diffs |
| `history.rs` tests, `undo_lock.rs`, `undo_attacks.rs` | skimmed |
| Redo after a purge; byte-budget trimming with dependants | skimmed |
| Restore from backup | rebuild clears the history (`settings_ctl.rs:737`, `:767`), read; an import restore records one Create step, read |
| Running any test or the app; Windows behaviour | not done |

---

# Audit round 7 B, second pass: clipboard and paste-target edges

Diff `86e6b6560..fe571faa` (worktree `wt-clip`). Nothing was run: no medium or higher finding, so no proving test and no patch. Windows code is proof by reading only.

## Findings

### C1 (low): a clipboard write that answers late leaves its content on the clipboard, with nothing left to undo it
- Where: `crates/snipdeck-platform/src/windows/clipboard.rs` `call` (a job already running after `REPLY_TIMEOUT` still finishes) and `write` (`written_sequence` is set only on an answer in time); `crates/snipdeck-platform/src/pipeline.rs` `paste_over` (`write_transient(payload)?`); `crates/snipdeck-app/src/selection.rs` `PendingCapture::begin` (`write_transient(&probe).ok()?`); `controller/use_ctl.rs` `left_behind`. Older code, met by the new restore on an unconfirmed write, which does not reach this path.
- Steps: the write job is held for more than 5 s after it started (likeliest in `EmptyClipboard`, while the previous owner does not respond: not verified on Windows). Paste a sensitive item, or press the capture hotkey.
- Happens: the caller gets an error and drops the snapshot. The job then writes. A paste leaves the item on the clipboard and arms no clear (`written_sequence` is unchanged, so `left_behind` says no). A capture leaves the probe string there, although `begin` says "then nothing is touched". The user's own clipboard is gone in both.
- Should: a write that may still land is undone or cleared (queue the restore behind it, or record the sequence number inside the job so the clear can find it).
- Why no test: `FakeClipboard` writes either succeed or fail; none fails and then lands.
- Smallest fix: on a write timeout in `paste_over` and `begin`, call `restore` when the write's handle is known (`call` would have to hand it out before the job ends).
- Test that would fail today: a fake whose `write_transient` returns an error and then puts the payload on the clipboard; assert the clipboard holds the user's text, or that a clear is armed.
- Effort M. Proof: read (needs Windows to show the stall).

## Checked and dropped
- A grab that got no answer (`Over::Anything`) also retries over a copy made meanwhile, including after `PutBack::Changed` or a busy clipboard. This is a stated decision (a late copy of the Target cannot be told apart) and no worse than before.
- Newer copy before the first restore, between the two reads, during the Alt wait, after a partial put-back: kept (`Over`, `holds_probe`, sequence checked with the clipboard open).
- `sequence` read before a read that renders a delayed format: the stale number gives `Changed`, the next try compares the text and restores.
- Emptied clipboard counted as free to restore: the window in which another program has emptied but not yet written is too narrow to path.
- Partly sent keys: `acted` is computed from the expanded sequence, the mask key comes before the main key, and the keys left down are released.
- Unconfirmed paste write: restore goes through the ledger check, so it never overwrites another owner.
- Failed use now always calls `schedule_clipboard_clear`: `Pasted` arms no clipboard clear and drops no pending one. It can start the sensitive-files timer for a use that wrote no file, which only shortens a later one (P1's mechanism).
- Lock and quit drain a pending grab before clearing.
- Wrong window: the in-front checks before `Ctrl+C`, each piece and each stop key are unchanged.

## Coverage
| File or flow | How |
|---|---|
| `selection.rs`, `pipeline.rs` diffs, `windows/clipboard.rs` write/snapshot/restore/put-back jobs, `call` | read |
| `use_ctl.rs` use, error, clear paths; `grab_ctl.rs`; `usecase.rs` pieces; `host.rs`, `testing.rs`, `clipboard_watch.rs`, `win_logic.rs`, `windows/keyboard.rs` diffs | read |
| Changes to controller tests (`aimed.rs`, `learned_template.rs`) | not read |
| Existing tests | not run |
| Anything on Windows (stall in C1, `holds`, partial put-back, delayed rendering) | not run |

---

# Audit B second pass: naming the unreadable items (claude/p1-backup-keys 570bea6d, base 7266df6f3)

No critical or high finding. Two medium (one run, one read), three low.

## N1 (medium, run): for an item in the Trash, "open it before you delete it" cannot be followed

- Where: `crates/snipdeck-app/src/wording.rs:262-266` (restore-first is added only for `TrashedWith`), `crates/snipdeck-ui/ui/master_password.slint:117-124`.
- Steps: trash two untitled sensitive items (or two with the same title), one of them damaged. Change the master password.
- What happens: the form says "“Sensitive item”, in the Trash", "delete it, then delete it for good in the Trash" and "Unlock and open an item before you delete it: one that opens is fine." A trashed item is not revealed (`controller/main_ctl.rs:641-642`). Both Trash rows are titled "Sensitive item" with no preview and no list (`main_window.rs`, `Entry::Trashed`). Following the advice can delete the good one for good, and a backup does not hold the Trash.
- Should: say to restore a trashed item first, then open it.
- Why no test: the store test covers `UnreadablePlace::Trash`, but no test reads the advice for it.
- Smallest fix: add restore-first wording for `Trash` as well as `TrashedWith` (one string, six catalogs). Effort S.
- Test: `patches/b2-N1.patch` (`zz_bn_a_damaged_item_in_the_trash_is_to_be_restored_and_opened_first`). Run later by the coordinator: fails.

## N2 (medium, run): the backup the message points to will not restore while the damaged item is in the library

- Where: `crates/snipdeck-portable/src/plan.rs:416` (`existing_hashes` returns every error except `EncryptionLocked`), `decoded.rs:61`, `crates/snipdeck-app/src/archive_job.rs:450`. The code is older; the new advice leads into it.
- Steps: unlocked library with one damaged sensitive item (live, not trashed). Password change names it and says "A backup may still have a good copy." Choose Restore on that backup.
- What happens: the preview fails ("data is not an encrypted item" for the damage used in the test). Read only: every import goes through the same `Known::of`, and a lost attachment file fails the same way. The user may conclude the backup is bad.
- Should: the preview skips an item it cannot read (the backup's copy then comes back), or the message says to delete the item before restoring.
- Why no test: no restore or import test has a damaged item in the target library.
- Smallest fix: in `existing_hashes`, leave out item-level failures (`of_unreadable_item`, today `pub(crate)` in the store). Effort S.
- Test: `patches/b2-N2.patch`, seen to fail at the live case. Ignore the `Ok(0)` it prints for the Trash and purged cases: its preview passes `KeySource::Library`, which decodes without a key, so sensitive items are skipped.

## N3 (low, read): the toast is too long for its 20 s hold

- Where: `wording.rs:477`, `controller.rs:138` (`TOAST_READ_MAX`).
- With Settings closed, the whole advice goes into one toast: roughly 400 to 650 characters. The app's own rule (1 s + 60 ms a character) asks for 25 to 40 s; the cap is 20 s. The cautions ("open before you delete", "restore a list first") come last. Fit in the Panel was not measured.
- Fix: a short toast that sends the user to Settings > Change password for the names and the steps. Effort S.

## N4 (low, read): the place does not name the board

- Where: `crates/snipdeck-store/src/keys.rs:175-203`, `UnreadablePlace::List(name)`.
- Two boards with a list of the same name give the same line; "inside “X” in the Trash" does not say whether X is a list or a board.
- Fix: carry the board name when there is more than one board. Effort M (new strings).

## N5 (low, read): a mix of lost-file and damaged items is not told apart

- Where: `wording.rs:241-242`.
- One `File` item makes the message say all `{count}` are blocked by missing or unreadable files, and no line says which item may come back. A user with one of each can delete the recoverable one.
- Fix: mark the lines whose `why` is `File`. Effort S.

## Checked, nothing found

- Rollback: the transaction drops; `Blobs::rewind` removes the envelope files written and the plaintext staged since the mark.
- Logs: `Error::Unreadable` displays a count only; a grep found no debug logging of the problem or toast values.
- Titles while locked: the same titles the cards already show.
- Trashing and purging do not decrypt, so a damaged item can be deleted. The editor refuses to open one, so no empty body is saved over it.
- Trash placement SQL agrees with `trash.rs` `ENTRIES`.
- The new msgids are in all six catalogs; the `SentenceTexts` joins keep the old order.

## Not covered

- The branch's own app and UI tests were not run (another full gate held the cargo lock).
- No rendering measurement: five long names, 200% text size, toast height.
- Older behaviour, not filed: a change that succeeds still deletes a Recent entry whose picture blob is missing (`recent.rs` `row_is_lost`), even if the folder has only not finished syncing.

| Area | Coverage |
| --- | --- |
| store `keys.rs`, `error.rs` | read |
| app `lock_ctl`, `wording`, `settings_binding`, `toast`, `unlock_binding` (diff) | read |
| ui `master_password`, `help`, `panel`, `settings`, `toast_texts`, `left_out_texts`, `template_texts`, shortcuts sheet (diff) | read |
| translations (new entries) | skimmed |
| `snipdeck-ui.pot`, branch tests | skimmed or not read |
