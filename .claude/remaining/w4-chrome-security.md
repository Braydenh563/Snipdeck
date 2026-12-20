# w4-chrome-security: remaining work

## Done
- (a) Rounded collapsed strip, window cut to the drawn corners: branch claude/w4-rounded-strip, reviewed, gate run, PR opened.

## Next (each is its own branch off claude/compassionate-pascal-pod8ux; code written, see the branch)
- (b) claude/w4-picker-fixed-height: build, bless Picker goldens (view each), gate, PR.
- (c) claude/w4-hello-up-front: store tests pass (17); app tests (master_password) unbuilt; reviewer findings applied; gate, PR.
- (d) claude/w4-settings-help-225: measurement test written (tests/settings_help_fit.rs), unrun; fix what it reports.
- (e) claude/w4-hotkey-hints: platform tray tests pass (38); app unbuilt; gate, PR.
- One `scripts/gate.sh --full` before the last push; final message to the hub.

## Blocked
- Nothing. Windows-only behaviour is unverified until the owner runs docs/windows-playtest.md.
