# Audit B second pass: naming the unreadable items (claude/p1-backup-keys 570bea6d, base 7266df6f3)

No critical or high finding. Two medium (one run, one read), three low.

## N1 (medium, read; test written, NOT run): for an item in the Trash, "open it before you delete it" cannot be followed

- Where: `crates/snipdeck-app/src/wording.rs:262-266` (restore-first is added only for `TrashedWith`), `crates/snipdeck-ui/ui/master_password.slint:117-124`.
- Steps: trash two untitled sensitive items (or two with the same title), one of them damaged. Change the master password.
- What happens: the form says "“Sensitive item”, in the Trash", "delete it, then delete it for good in the Trash" and "Unlock and open an item before you delete it: one that opens is fine." A trashed item is not revealed (`controller/main_ctl.rs:641-642`). Both Trash rows are titled "Sensitive item" with no preview and no list (`main_window.rs`, `Entry::Trashed`). Following the advice can delete the good one for good, and a backup does not hold the Trash.
- Should: say to restore a trashed item first, then open it.
- Why no test: the store test covers `UnreadablePlace::Trash`, but no test reads the advice for it.
- Smallest fix: add restore-first wording for `Trash` as well as `TrashedWith` (one string, six catalogs). Effort S.
- Test: `patches/b2-N1.patch` (`zz_bn_a_damaged_item_in_the_trash_is_to_be_restored_and_opened_first`). It never got the cargo lock, so it has not been run.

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

- Neither the branch's app and UI tests nor N1's test were run (another full gate held the cargo lock).
- No rendering measurement: five long names, 200% text size, toast height.
- Older behaviour, not filed: a change that succeeds still deletes a Recent entry whose picture blob is missing (`recent.rs` `row_is_lost`), even if the folder has only not finished syncing.

| Area | Coverage |
| --- | --- |
| store `keys.rs`, `error.rs` | read |
| app `lock_ctl`, `wording`, `settings_binding`, `toast`, `unlock_binding` (diff) | read |
| ui `master_password`, `help`, `panel`, `settings`, `toast_texts`, `left_out_texts`, `template_texts`, shortcuts sheet (diff) | read |
| translations (new entries) | skimmed |
| `snipdeck-ui.pot`, branch tests | skimmed or not read |
