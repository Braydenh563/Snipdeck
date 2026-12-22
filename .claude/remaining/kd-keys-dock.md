# KD: keys, typing, dock

Done: rows 10, 32, 9, 15, 31, 78, 26, 43, 53, 54, 55, 56, 57.
Closed as wrong: 49 (the tray's window is made before its icon and stays when the icon is refused, so it hears the session end; both hidden windows come from the same `HiddenWindow::spawn`).
Reviewed twice (two ranges); findings fixed in the merge commit. Every fix was switched off once and a test failed for it.
Next: full gate, then the PR.
Left out, for the hub to place: a selection grab can overwrite what the user copied while it waited for Alt or Win (`selection.rs`, restore_forced before Ctrl+C went out); the timed clear gives up after 6 busy tries; a floating Panel does not notice a resolution change until it is moved.
Blocked: the PR waits for the hub's word that #260 is merged and which branch to merge.

Decided with the hub: ONE pull request from this branch, one commit per row where possible, rows 10, 32, 9, 15 first; the body has two sections with their commit ranges and the reviewers read the two ranges separately. A late row that is risky or large is left out and named in the body. Package 2 will send the sha of one more small commit on `claude/p2-paste-target` (selection.rs).
Windows playtest steps, Learn pages and changed pinned tests go in the PR body, not in `docs/windows-playtest.md`.
