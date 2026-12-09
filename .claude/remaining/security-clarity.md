# security-clarity (branch claude/security-clarity) — paused by hub (owner out of credits)

## Done
- Hello prompts: enable = 1 create + 1 sign (2, minimum: RequestCreateAsync returns no signature), unlock 1, re-seal 1, off 0; lazy repeat check. FakeHello counts creates; tests in master_password.rs / settings_window.rs. docs/crypto.md updated.
- Settings > Privacy: plain unlocked/locked sentence + "Lock now" button (test in settings_window.rs).
- Lock now: Panel kebab (AppMenuEntry::LockNow), Panel footer lock mark (open/closed, click locks), tray entry (TrayEntry::LockNow, id 11), Settings.
- Masking audit: Trash leaked sensitive previews -> fixed (no reveal, mask, not searched), test in main_window.rs.
- Help > Tips "Keep secrets secret" explains the model; user-guide, SPEC 5.7, windows-playtest 31-34, now.md Decision.
- .pot regenerated, 6 locales translated (i18n check --strict passed).
- Targeted tests passed: master_password, settings_window, main_window, panel_window (incl. new the_lock_mark_and_lock_now_show_the_lock_state_and_lock after a render-diff fix in binding.rs), platform tray tests.

## Next
- Run clippy (`-p snipdeck-app -p snipdeck-platform --all-targets -D warnings`) — last run interrupted; panel.slint got a `changed words` tooltip refresh not yet compiled.
- `cargo test -p snipdeck-ui --test tray_texts` (extended for "Lock now").
- `python3 scripts/codemap.py`.
- One reviewer (Sonnet, low) on crypto/lock changes; before/after screenshots (Privacy row, Panel footer).
- PR against claude/compassionate-pascal-pod8ux with ## Review; at 8/8 green message hub (session_01NKjURvsEA3dFnaaLRKtoag) with PR number + head sha.
- Picker F3 `hidden` path still has no test (use_ctl.rs:279).

## Blocked
- Windows-only: tray Lock now, Hello prompt counts, Win+L — unverified until run on Windows.
