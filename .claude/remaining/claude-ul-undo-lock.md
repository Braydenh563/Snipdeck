# claude/ul-undo-lock remaining

## Done
- PR 1 (rows 29, 24, 6, 8, 12, 16, 17): code, tests, CHANGELOG. Both reviews' findings fixed.
- Random undo and redo test (60 seeds, compared with snapshots, trashed rows included) passes; it found
  moved groups coming back on the wrong side of a trashed row. Two seat reviews found more, fixed
  by putting a whole run back by the rows around it (`put_run`, `renest`, `rejoin`).
- PR 2 (rows 18, 25, 58, 59, 60, 79, 48, 44, 47, 52, 74, 75, 76, 77): written on a local branch, not
  compiled yet.

## Next
- When `claude/p4-followup` reaches the base: check `depends` against MoveRun and Reparent, which name
  no items now, and that `Rejoin` never makes a group.
- PR 1: full suite, clippy, doc, deny, gate; open it once #256 has merged.
- PR 2: merge PR 1, compile, run, check each test fails on the old code.

## Blocked
- No PR before #256 (`claude/p4-store-undo`) merges; merge that branch in when it moves.

## Batch 2 addition (from the hub, 2026-12-22 08:28 UTC)

- Undo of "delete list, keep items" loses the group headers: `delete_list_steps` records no
  Regroup, `move_item` prunes emptied groups, `seat_item` only rejoins groups that exist. Expected:
  one Undo brings back the list, its groups (name, order, nesting, colour, collapsed) and every
  item in its seat; Redo repeats it; cover a group partly in the Trash. Found by reading: failing
  test first. Second PR.
