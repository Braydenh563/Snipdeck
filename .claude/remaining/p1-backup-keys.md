# p1-backup-keys (package 1: Backups, keys and unlock)

Branch `claude/p1-backup-keys`, PR base `claude/compassionate-pascal-pod8ux`. Package 1 is merged (#262); this is its follow-up.

## Done
- A refused password change names every item that cannot be opened, with its place, and tells damage from a missing
  file; the rollback is kept, nothing is skipped or deleted.
- Joined sentences take their spacing from the language (`SentenceTexts`); the Portuguese gender.
- Independent review and one re-check, findings fixed or listed in the PR.
- claude/hub3-train-2 merged in.
- A plain-text sensitive item with a lost file no longer stops the key from being made, opened or changed; it is named.
- One Windows Hello key per library, with an independent security read and one re-check.

## Next
- Owner: the Windows Hello playtest in the PR.
- CI on the PR. The full gate runs on the hub's combined branch.

## Blocked
- nothing
