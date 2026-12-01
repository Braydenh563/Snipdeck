# blind3 coordinator (blind user test 3)

Branch `claude/blind3` off `claude/compassionate-pascal-pod8ux` (731a60f). No code changes.

## Done
- Harness installed in the container (/opt/blind: driver, a11y dumper, brief from `blind1/harness-*`).

## Next
- Build the app with the uncommitted FakeSystemLook env patch (worktree outside the repo).
- Run P1-P7, collect reports into `.claude/audit/blind3/`.
- Coordinator pass: every blind-2 finding fixed / not fixed / regressed; confirm new findings.
- Write `.claude/audit/blind3.md`, PR into the base, report to the hub.

## Blocked
- nothing
