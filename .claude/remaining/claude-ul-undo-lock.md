# claude/ul-undo-lock remaining

## Done
- PR 1 (rows 29, 24, 6, 8, 12, 16, 17): code, tests, CHANGELOG. Both reviews' findings fixed.
- Random undo and redo test (60 seeds, compared with snapshots, trashed rows included) passes; it found
  moved groups coming back on the wrong side of a trashed row. Two seat reviews found more, fixed
  by putting a whole run back by the rows around it (`put_run`, `renest`, `rejoin`).
- PR 2 (rows 18, 25, 58, 59, 60, 79, 48, 44, 47, 52, 74, 75, 76, 77): written on a local branch, not
  compiled yet.

## Next
- PR 1 (#270) is on its last design round (the hub's option A). In: the store checks a list before an
  Undo commits (`require_sound`), hidden parts go back with the group (`HiddenParts`), a sensitive
  edit drops the older steps that lay out its row. If the fresh review finds a high, or a medium
  worse than the base: option B (the base's behaviour for moved groups; the rework on its own branch).
- Then: clippy, doc, deny, integration tests, 1000 seeds, `gate.sh --full`, PR body.
- After #262, #261 and #266 merge and the hub says so: merge the base, run the seeds again, tell the
  hub "clear to merge" with the sha.
- PR 2: merge PR 1 in, compile, run, check each test fails on the old code.

## Batch 2 addition (from the hub, 2026-12-22 08:28 UTC)

- Undo of "delete list, keep items" loses the group headers: `delete_list_steps` records no
  Regroup, `move_item` prunes emptied groups, `seat_item` only rejoins groups that exist. Expected:
  one Undo brings back the list, its groups (name, order, nesting, colour, collapsed) and every
  item in its seat; Redo repeats it; cover a group partly in the Trash. Found by reading: failing
  test first. Second PR.
