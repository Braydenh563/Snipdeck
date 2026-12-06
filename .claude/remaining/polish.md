# Polish worker (claude/polish-N, base claude/compassionate-pascal-pod8ux)

Owner, 2026-12-06: "Be insanely thorough, the ultimate polish".

## Done (polish-1, not pushed yet)
- M14 (HC): focus ring on a selected row is the highlight text colour (item-card.slint).
- L2 / spec 2.4: three pins show as three chips when they fit (pinned-strip.slint).
- L1: the New label yields to the board name (panel.slint `name-squeezed`).

- recent 5: a caret move in Symbols > Styles builds no new rows (symbols_binding.rs).
- Wording: "Clear text" in Styles; "Clear search" in Settings.
- Decisions recorded in now.md: L1, L2, M14, low #9, L5/main-19, M11 roles, L16 (no change), L3.
- recent 4 is PR #134's M5: not done here.

## Next
- polish-1: full UI suite green, goldens blessed, Opus review done (tile ring fixed). Left: clippy + gate, push once, PR, CI.
- polish-2 (worktree scratchpad/p2, branch claude/polish-2, stacked on an early polish-1 commit; NOT built yet): recent 10, bindings 7, right-click moves the Panel cursor, M6 (row-pointed), M11 Left/Right with a test. To do: merge polish-1 in, build, run panel_logic, panel_window, controller recent tests; then low #12, an L14 measurement, an HC tile ring test in Main.
- Then a sweep of every window: empty/error states, wording, dark/HC, 225 %.

## Blocked
- none
