# claude/roam-c-editor-tab

## Done
- A: item editor form stops short at large text (wrapped Texts counted as one line). Fixed with `min-height`; test `item_editor_scrolls_to_its_real_end_at_225` (seen failing without the fix).
- B: palette highlight jumps to the row under a resting pointer. Fixed; test in main_window_logic.

- C (`{choose:Name|a|b}`, no remembered answer, tick in the Ask bar, preview marks every blank), audit-7-a I7-4, blind-7-a M5 (bound to the named words) and L8 (tip above the button).
- Tests green: app lib 2107, editor_window 64, fill_window 28, audit_final1_keys 10, editors 41, editors_logic 148, wording_lint 4; checks.sh, fmt.

## Next
- `cargo +1.100.0 clippy --workspace --all-targets --locked -- -D warnings` has not run to the end: one lint in audit_final1_keys.rs fixed, app and most test targets unchecked.
- Run tooltips.rs (TipHost got an `above` flag after the last run of it). Independent review of the UI changes.
- M22 not done: an emptied suggested answer pastes on the first Ctrl+Enter.
- Not done: scroll the Ask bar's "Not saved" line into view. The test for Save after another selection was not seen failing.

## Blocked
- Nothing. snipdeck-ui builds only with the swapfile from docs/HANDOVER.md switched on.
