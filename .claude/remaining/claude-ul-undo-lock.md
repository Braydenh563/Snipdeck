# claude/ul-undo-lock remaining

## Done
- PR 1 (#270; rows 29, 24, 6, 8, 12, 16, 17): code, tests, CHANGELOG, PR body. Moved and nested groups are
  recorded and undone as on the release branch; the rework is kept at 50641d99 for after 1.0.
- `claude/hub3-train-all` (e48eb780) merged in. The look at the removal and the merge found that a
  step which loses an item could split a group: a step that places rows is now dropped whole again.
- PR 2 (rows 18, 25, 58, 59, 60, 79, 48, 44, 47, 52, 74, 75, 76, 77): written on a local branch, not
  compiled yet.

## Next
- #270 was reported ready at 3ecde2dc (12:27 UTC); commits after it are batch 2.
- Drag bug: cause found (the window kept a row number's drag payload after the rows changed), fixed for
  Main and Panel. Still to cover: several and nested folded groups, a multi-selection, drops above and
  inside a folded group, a tab, a filtered list, Alt+Up/Down and Ctrl+G with a folded group above.
- The parked-editor low and Undo of Ungroup or restore with trashed members (44 of 1000 seeds).
- PR 2, after #270 merges: adapt to the Change variants here, compile, run, check each test fails on
  the old code.

## Added to PR 2 by the hub
- Undo of "delete list, keep items" with groups: one Undo brings back the list, its groups (name,
  order, nesting, colour, collapsed) and every item in its seat; Redo repeats it; cover a group partly
  in the Trash. `move_recorded` records Regroup now, so first find out what is still missing.
- Two ways a group can be split, the same on the release branch by reading: Undo after a Sensitive
  edit; Undo from an older toast, out of order, then Ctrl+Z. A test for each on the release branch's
  code. A small fix goes in PR 2; otherwise a known limit, with the steps, in the PR body and
  `docs/plans/finish-2026-12-22.md`. No failing or ignored test stays.
- After an unlock, one waiting editor that cannot be read leaves the others waiting until an editor
  closes or the next unlock (low).

## Batch 2, first item (hub, 12:12 UTC, HIGH; word for word)

First item of your batch 2, HIGH, from round 7 blind A (3 of 3 on a966f04e): Main window, a list with two groups, the first folded: dragging a card moves a different one. List: AAA BBB (group One) CCC DDD (group Two) EEE FFF GGG. Fold One, drag DDD below GGG. Stored: CCC moved out of its group, DDD stayed. Undo restores it. Likely a visible-row index used as a full-list index. Tests first, through the real drop path, then fix where the drop turns rows into items (carry ids, not indexes), for: Main and Panel; one and several folded groups; nested groups; a multi-selection drag; a drop inside, above and below a folded group; a drop on a tab; a filtered or sorted list; keyboard moves (Alt+Up/Down, Ctrl+G) with a folded group above. Also from audit 7 A, with proof patches on claude/audit-7-a under docs/reviews/audit-round-7/a-proofs: flows-group-three-levels-move and flows-panel-palette-group (read a-flows.md for them). If #270 is otherwise ready, send its sha first and put this in a new commit after it. #263 works on Main's highlight and the Details/Delete row drifting apart after a save or re-sort: do not touch the cursor code, tell the hub if needed.

## More from the hub (12:15 to 13:12 UTC), in this order
1. Drag, wanted early: also plain lists (A to F: drag C below E, D below E, E below F), Main cards, rows
   and tiles, tabs, the Panel; a drag that does nothing is a failure too. Pushed in 4db62078 together
   with the group-split fix.
2. HIGH, own sha: "Delete list" with the default choice, then Undo, the toast's Undo or Restore from the
   Trash: groups (names, nesting, colour, folded), membership and manual order must come back, also after
   a restart if the Trash promises that.
3. Audit 7 B F1 (docs/reviews/audit-round-7/patches on claude/audit-7-b): several marked items dragged or
   Alt-moved onto a group header, only one moves (group_ctl.rs:873, :1089). F2 is done in 4db62078.
4. Blind 7 A M8 (docs/reviews/blind-round-7/a.md on claude/blind-7-a): a card dropped on the FIRST card of
   a group goes to the end of the group above. Expected: lower half = into this group after that card,
   upper half = into this group before it. Folded and unfolded.
5. Lows, only if small. L9: Ctrl+G on an item in a group nests at once; Escape in the name field should
   take it back. L12: Alt+Down on the last item of a group jumps over the next item, and the toast says
   "position 4 of 5" with 4 items.
The P2 session takes M9 and M12, with small changes in history_ctl.rs.

## State at 14:40 UTC
- Items 1 and 2 are done; Restore from the Trash without the groups is a known limit by the hub's decision.
  After 1.0: migration 20, `list_kept_items.group_id`, and `prune` keeps the groups named there.
- Items 3 and 4 are done, with the fixes from their review. Item 5 and the coverage left in item 1 are next.
- Low, old (review of 4db62078): a failed read taken for "gone" at history_ctl.rs `undo_targets` filter,
  `group_exists` and the `lists()` read in the Undo of an import; a group header dragged onto a sidebar
  list, tag or the Trash does nothing and says nothing.

## Rows shared out by the hub (14:27 UTC), in this order, on top of `claude/hub3-train-2`
- 25 and 18 with 59 (one sha), then 74, 75, 76, 44, then 47 and 52. Not mine any more: 79, 48, 60, 58, 77.
- The first draft of all rows is the local branch `ul-batch-2` (never compiled, not pushed).
- Audit 7 B second pass: U1 to U4 covered in `undo_forgotten.rs`. U5 is a known limit.
- `permanent()` keeps today's behaviour (hub): a step whose content file is missing is dropped.

## Lock findings from blind round 7 (hub, HIGH, own sha, before the rows)
- Written, being compiled and tested: a lock empties a Sensitive quick-add box (Main, Panel) and holds its text
  for the unlock (R4); the toast's words and Quit's question (R2); a second lock keeps what is held (R3).
- Test for R1 (card dragged up onto a group) written for Main and Panel, not run yet.
- Next: run the tests, see them fail without the fix, a security review, PR body, all-clear to the hub.
