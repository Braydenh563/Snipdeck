# claude/p5-startup-hardening (package 5, PR 1 of 3)
Rows: audits-a3-8, pr-leftovers-startup-failure-window-polish, audits-a1-10,
pr-leftovers-settings-nested-unknown-fields, code-doctor-untranslated-sentences,
tray-screenshot-shows-capture-shortcut.
Then: claude/p5-windows-hardening, claude/p5-docs-state.
## Done
All six rows with tests, reviewer's findings fixed, clippy and app tests pass, base merged, PR open.
## Next
Xvfb look at the Updating window + rebuild time in docs/PERF.md; ux-auditor; gate.sh --full;
cargo +1.100.0; CI green on head; then PR 2 and PR 3.
## Blocked
## For PR 3 (docs): playtest steps the hub asked for, each marked with its package
Typing hook back after Windows drops it; held Ctrl/Shift/Alt during a typed trigger; Caps Lock on the
lock screen then a typed trigger; paste with Word/Excel content on the clipboard; resolution change with
a docked Panel; Win+L during "Rebuild from backup"; Picker with Narrator; recording a shortcut Snipdeck
already uses. Most of those fixes are not merged yet.
