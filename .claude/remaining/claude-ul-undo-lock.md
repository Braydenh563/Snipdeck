# claude/ul-undo-lock remaining

## Done
- PR 1 (#270; rows 29, 24, 6, 8, 12, 16, 17): code, tests, CHANGELOG, PR body. Moved and nested groups are
  recorded and undone as on the release branch; the rework is kept at 50641d99 for after 1.0.
- `claude/hub3-train-all` (e48eb780) merged in. The look at the removal and the merge found that a
  step which loses an item could split a group: a step that places rows is now dropped whole again.
- PR 2 (rows 18, 25, 58, 59, 60, 79, 48, 44, 47, 52, 74, 75, 76, 77): written on a local branch, not
  compiled yet.

## Next
- #270: targeted tests, 1000 seeds, CI green, then "clear to merge" with the sha to the hub.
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
