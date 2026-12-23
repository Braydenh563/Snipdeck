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
- Part 4: an unreadable item keeps its editor (join review findings of trains 1 and 2).

- Part 4 review findings fixed: Undo after a save over an unreadable text, the warning that stays, the wording.
- Part 5: rows 58 (a shorter "Lock after" counts at once) and 77 (no second Recent entry after a key change).

## Next
- Owner: the Windows Hello playtest in the PR.
- CI on the PR. The full gate runs on the hub's combined branch.

## Blocked
- nothing
- Part 6 (audit round 6, low data rows): 44, 74, 75, 76 fixed; 47 and 52 were already fixed (47 gets a test).
- claude/hub3-train-4 merged in; the two versions of `Unparked` joined by hand.
