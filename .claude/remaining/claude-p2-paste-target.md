# claude/p2-paste-target: package P10, clipboard edges

## Done
- A capture replaces only the probe or the Target's own copy (`selection.rs`, `Over`); the number is checked with the clipboard open
- A partly accepted paste or first key counts as sent once its last plain key went down (`Error::keys_acted`)
- An unconfirmed write puts the earlier clipboard back
- Audit round 7: F3 (key at the end), P1 (own delete time per sensitive file use), P2 (folders of the put-back clipboard stay)

## Next
- Drive the PR; the hub merges

## Blocked
- Windows behaviour needs the owner's playtest
