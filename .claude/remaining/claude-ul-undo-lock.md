# claude/ul-undo-lock remaining

## Done
- Every UL row re-checked in code; design settled.
- PR 1 code and tests written (rows 29, 24, 6, 8, 12, 16, 17), CHANGELOG written. Not compiled yet.

## Next
- PR 1: compile; run `cargo test -p snipdeck-app --lib undo_lock` with the fixes and with the source files reverted (red first); two reviews; gate.
- PR 2: rows 18, 25, 58, 59, 60, 79, 48, 44, 47, 52, 74, 75, 76, 77.

## Blocked
- No PR before #256 (`claude/p4-store-undo`) merges; merge that branch in when it moves.
