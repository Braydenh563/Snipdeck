# claude/p2-paste-target: plan package 2

## Done
- One check for the Target (`Controller::aim`, `in_front`) under every paste path; queued use, stack advance, form raise, capture restore retries, paused edits; SPEC, CHANGELOG, six locales
- Tests: `controller/tests/aimed.rs`, `selection.rs`, `fill_window.rs`
- Independent review, findings fixed: stopped templates, toasts over the other app, restore bounded by time, colours in a stack, the swallowed `Tab`

## Next
- `scripts/gate.sh --full`, clippy on 1.100.0, PR, CI

## Blocked
- Windows behaviour needs the owner's playtest
