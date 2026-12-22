# claude/p2-paste-target: package P10, clipboard edges

## Done
- A capture replaces only the probe or the Target's own copy (`selection.rs`, `Over`); the number is checked with the clipboard open
- A partly accepted paste or first key counts as sent once its last plain key went down (`Error::keys_acted`)
- An unconfirmed write puts the earlier clipboard back
- Audit round 7: F3 (key at the end), P1 (own delete time per sensitive file use), P2 (folders of the put-back clipboard stay)
- Blind round 7: M2 (closing one window), M9 (Undo and sensitive edits), M12 (Ctrl+Z in Recent), M17 (an unlock finishes its copy or paste)
- Audit round 6: 48 (captures seal a secret); 60 was already fixed
- Review of train 4: seven findings (`b472ae74`)
- Blind round 7 re-test: R6 (every add is one Undo step), R9 (Undo of a delete restores the paste stack)

## Next
- Drive the PR; the hub merges
- R9, order only: a form closed by a click elsewhere, the picker or the lock still counts as offered, so a card restored before it comes after it (Esc is fixed)
- Undo of an add uses up a shortcut tip that waits behind its toast (older)
- `is_hollow_add` also drops an import or save whose items are all gone but which left an empty list
- After 1.0: the check inside the clipboard write

## Blocked
- Windows behaviour needs the owner's playtest
