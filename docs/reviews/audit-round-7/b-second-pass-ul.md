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
