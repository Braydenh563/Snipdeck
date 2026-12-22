# claude/p2-paste-target: plan package 2

## Done
- One check for the Target (`Controller::aim`, `in_front`) under every paste path; queued use, stack advance, form raise, capture restore retries, paused edits; SPEC, CHANGELOG, six locales
- Tests: `controller/tests/aimed.rs`, `selection.rs`, `fill_window.rs`

## Next
- Targeted tests green, review, `scripts/gate.sh --full`, PR, CI

## Blocked
- Windows behaviour needs the owner's playtest
