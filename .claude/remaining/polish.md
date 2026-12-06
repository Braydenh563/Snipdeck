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
- polish-1: bless goldens, gate, Opus review, push, PR.
- polish-2 (worktree /tmp/.../scratchpad/p2, branch claude/polish-2, stacked on polish-1; not built yet): recent 10 and bindings 7 written with tests. Still: right-click selects the row in the Panel; M6; M11 keys; L14; lows #11, #12, #17.
- Then a sweep of every window: empty/error states, wording, dark/HC, 225 %.

## Blocked
- none
