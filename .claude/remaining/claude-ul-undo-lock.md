# claude/ul-undo-lock remaining

## Done
- PR 1 (rows 29, 24, 6, 8, 12, 16, 17): code, tests, CHANGELOG. Both reviews' findings fixed.
- Random undo and redo test (60 seeds, compared with snapshots, trashed rows included) passes; it found
  moved groups coming back on the wrong side of a trashed row, fixed with exact seats.
- PR 2 (rows 18, 25, 58, 59, 60, 79, 48, 44, 47, 52, 74, 75, 76, 77): written on a local branch, not
  compiled yet.

## Next
- PR 1: full suite, clippy, doc, deny, gate; open it once #256 has merged.
- PR 2: merge PR 1, compile, run, check each test fails on the old code.

## Blocked
- No PR before #256 (`claude/p4-store-undo`) merges; merge that branch in when it moves.
