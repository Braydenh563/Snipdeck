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
