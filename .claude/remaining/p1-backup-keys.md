# p1-backup-keys (package 1: Backups, keys and unlock)

Branch `claude/p1-backup-keys`, PR base `claude/compassionate-pascal-pod8ux`. Package 1 is merged (#262).

## Done (follow-up)
- A refused password change names every item that cannot be opened (store `Error::Unreadable`, app
  `MasterProblem::Unreadable`); the rollback is kept, nothing is skipped or deleted.
- No space after "。" where sentences are joined (`SentenceTexts.join`); the Portuguese gender.

## Next
- Targeted tests, one independent review, PR, report to the hub (no full gate: the combined branch gets it).

## Blocked
- nothing
