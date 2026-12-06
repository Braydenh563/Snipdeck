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

## Handover (2026-12-06, context ceiling)
- polish-1: PR open against claude/compassionate-pascal-pod8ux once pushed. Evidence: full snipdeck-ui suite ran (77 of 78 binaries green, then 45 Panel goldens blessed for the third chip and `panel` + `polish_1` green); app test `a_caret_move_in_styles_builds_no_new_rows` green; targeted clippy clean. Not measured: the HC ring on a Main tile (restored to the highlight colour by reading the code); RTL chip order; anything on Windows.
- polish-2: branch `claude/polish-2` is pushed as a backup only (no PR). It has NEVER been built. Steps: check it out, `git merge claude/polish-1`, build with `CARGO_TARGET_DIR=/tmp/target-main CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0`, then run `cargo test -p snipdeck-ui --test panel_logic`, `-p snipdeck-app --test panel_window`, and the controller `recent` tests. Contents: M6 (`row-pointed` -> `PanelCtl::point_row`), recent 10 (`recent-clicked(id, kind)` -> `recent_click`), bindings 7 (`language::changes()` clears `shown`), right-click moves the Panel cursor, M11 Left/Right on menu groups (`menu.slint` `open-head`; test `left_and_right_fold_and_open_a_menu_group`).
- Not started: low #12 (fill dialog), an L14 measurement, focus back to the opener when a Panel menu closes by Escape (the Panel calls `focus-typing()` on every close), an HC tile ring test in Main, the wide sweep (each window, empty and error states, dark, HC, 225 %).
- Harness notes: `render_settled()` panics if nothing redrew (request a redraw first); a second Harness in one test must not advance less mock time than the first; a full snipdeck-ui run needs a 2 h timeout; bless with `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test panel`.
