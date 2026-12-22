# claude/p2-paste-target: package P10, clipboard edges

## Done
- A capture replaces only the probe or the Target's own copy (`selection.rs`, `Over`); the number is checked with the clipboard open
- A partly accepted paste or first key counts as sent once its last plain key went down (`Error::keys_acted`)
- An unconfirmed write puts the earlier clipboard back

## Next
- Targeted tests, clippy on 1.100.0, one independent review, PR

## Blocked
- Windows behaviour needs the owner's playtest
