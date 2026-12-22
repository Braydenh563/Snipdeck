# p1-backup-keys (package 1: Backups, keys and unlock)

Branch `claude/p1-backup-keys`, PR base `claude/compassionate-pascal-pod8ux`. Package 1 is merged (#262); this is its follow-up.

## Done
- A refused password change names every item that cannot be opened, with its place, and tells damage from a missing
  file; the rollback is kept, nothing is skipped or deleted.
- Joined sentences take their spacing from the language (`SentenceTexts`); the Portuguese gender.
- Independent review and one re-check, findings fixed or listed in the PR.

## Next
- CI on the PR. The full gate runs on the hub's combined branch.
- Not in this PR: a sensitive item still stored as plain text whose attachment file is lost stops the first password,
  and in a library with a key ring possibly the unlock, without naming it (`encrypt_plain_sensitive`).

## Blocked
- nothing
