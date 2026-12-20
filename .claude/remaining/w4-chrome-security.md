# w4-chrome-security: remaining work

## Done (PRs open into claude/compassionate-pascal-pod8ux; base f53a5ee merged into each 2026-12-20 late)
- (a) #222 claude/w4-rounded-strip: rounded strip, window cut to the drawn corners.
- (b) #238 claude/w4-picker-fixed-height: Picker body fixed height (440 px at 100%).
- (c) #226 claude/w4-hello-up-front: Hello offered from the first unlock (owner: merge when green).
- (e) #229 claude/w4-hotkey-hints: chords in tray menu + tray tooltip.
- (d-old) claude/w4-settings-help-225 (b3c605e, pushed? no): tests/settings_help_fit.rs measures Settings "?" buttons and help popups at 100% and 225% (640/765 px wide): 2 passed, nothing to fix there. Superseded by the hub's #27 addendum below; fold this test into that PR.

## Next (hub addenda, each its own PR; owner verbatim in the hub messages of 2026-12-20 09:13-09:18)
- #27 225% layout: Settings row labels wrap word by word (label column too narrow, controls ~70%); "?" clipped behind segmented controls (Theme, Main list density); "Clicking an item…" label runs past bottom, dropdown centred on a 5-line label. Panel narrow: header icon buttons (Search, +, ˅, ⋯, X) stay small/top-aligned while the title grows; tab strip icons small; footer Main-window toggle cut off at the right edge; check item row 3 vs "+ New item" bar. Add 225% measure/golden tests for Settings rows and Panel header+footer at narrow width.
- Main toolbar "+" (main_window.slint ~468-502) is wider than tall and shorter than the square view-mode buttons: make it the same square size and alignment; measured test at 100% and 225%.
- Main window height at 225%: min-height may exceed the work area, so it cannot be resized; cap to work area, open inside it; test at 225% on 1366x768 and 1920x1080@150%; decide whether the sidebar drawn over the list is the narrow drawer or a bug.
- One `scripts/gate.sh --full`; `cargo +1.100.0 clippy`; add gate lines to PR bodies.

## Blocked
- Nothing. Windows-only behaviour is unverified until the owner runs docs/windows-playtest.md.
