# teach-shortcuts (paused: owner out of credits)
Branch: claude/teach-shortcuts (base claude/compassionate-pascal-pod8ux). No PR opened yet.
## Done
- Live-chord tips (one-time ShortcutTip toast), Help states (not set / taken / not working), Main tooltip unset text, docs wording, i18n (all locales)
- Capture default Ctrl+Alt+C for new installs and Reset; Troubleshoot warns only on failure/conflict; "Default: <chord>" in Settings rows
- Panel quick shortcut sheet: `?` and Ctrl+/ open it (Rust fills it via Effect::ShowShortcutSheet), Esc closes; kebab menu "Keyboard shortcuts" now right after Commands…; F1 stays User guide (panel_logic pins it)
- Quick capture hotkey: grabs selection (selection::capture) then clipboard, toast "Saved to <list>" with Undo or "Nothing to capture: select or copy text first"; Panel button/command stay clipboard-only
- FakeClipboard.restore_forced now puts the clipboard back (snapshot_len)
- Tests green: snipdeck-app lib (1747), panel_window (114), help_window, toast_texts, shortcut_defaults
## Next
1. `cargo test -p snipdeck-ui --locked` (CARGO_BUILD_JOBS=1): panel_logic, goldens; bless moved goldens and list them in the PR
2. fmt, clippy -D warnings, doc, `python3 scripts/codemap.py`, `python3 scripts/i18n.py check --strict`, `scripts/gate.sh --changed`
3. One Sonnet-low reviewer (code + wording); fix findings
4. Open PR against claude/compassionate-pascal-pod8ux with "## Review" (what changed, tests, gate lines, goldens blessed, Windows-unverified: Ctrl+C selection grab in real apps, hotkey Ctrl+Alt+C on AltGr layouts); note F1 unchanged and no header icon
5. Message hub once; merge base after paste-stack-hint lands; do NOT touch panel.slint stack bar (~3140-3180); run retro
## Blocked
- none (paused by hub)
