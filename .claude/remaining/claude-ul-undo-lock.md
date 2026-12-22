# claude/ul-undo-lock remaining

## Done
- Every UL row re-checked in code; design settled.
- PR 1 code and tests written (rows 29, 24, 6, 8, 12, 16, 17), CHANGELOG written. 21 tests in
  `controller/tests/undo_lock.rs` pass; 18 of them fail on the old code (eac96d9), 3 are pins.

## Next
- PR 1: full snipdeck-app suite, merge package 4's history-limit fix (hub sends the sha; count `Snap.blobs` in it),
  two reviews (normal, data-loss attacker), clippy/doc/deny, gate.
- PR 2: rows 18, 25, 58, 59, 60, 79, 48, 44, 47, 52, 74, 75, 76, 77.

## Blocked
- No PR before #256 (`claude/p4-store-undo`) merges; merge that branch in when it moves.
