# w3-symbols-colours: handover (2026-12-20)

Four branches off `claude/compassionate-pascal-pod8ux`; base merged at 3f1a10b (#219) in all four.

## Done
- (a) `claude/w3-styles-reset-format` (#14/#15): Reset button, Format rows draw and paste their look. Gate fast checks + symbols tests green; reviewed (sonnet): approve, fixes applied; goldens `symbols-styles-320-light/dark` blessed (only the Reset button moved pixels). PR open.
- (b) `claude/w3-icons-paste-tips` (#16): icon click pastes its PNG, grid tooltips passive and closed on scroll. Reviewed read-only (sonnet): approve; test tightened.
- (c) `claude/w3-colours-clear` (#17): Clear recents (toast Undo), Remove all saved (one Trash step). Reviewed read-only (sonnet): approve, nits only.
- (d) `claude/w3-colours-naming` (stacked on c): home list made as "Saved colours", legacy "Colours" found; `docs/design/colours-vs-lists.md`. Reviewed read-only: approve.

## Next (b, c, d were NEVER compiled: code written in worktrees while (a) held the one cargo slot)
For each of b, c, d in that order, in the main tree with `CARGO_BUILD_JOBS=1`:
1. `cargo test -p snipdeck-app --locked --lib -- symbols` (b) / `-- colours toast` and `--test toast_texts` (c, d); `cargo test -p snipdeck-ui --locked --test symbols` (b) / `--test colours_clear` (c, d).
2. `cargo test -p snipdeck-ui --locked` once for goldens: (c) adds Clear / Remove all to the Colours tab, (d) changes no pixels unless a tooltip is drawn. View each diff in `target/screenshot-diff/`, then `UPDATE_GOLDEN=1`.
3. `GATE_BASE=origin/claude/compassionate-pascal-pod8ux scripts/gate.sh` (plain mode: `--changed` against the base runs nearly every test and filled the disk; prune `target/debug/deps` executables first).
4. Open the PR into the base with Review / Checks / Not verified; (d) says it depends on (c).
Reviewer nits not done: (c) a long German or French section title could meet the Clear button at 260 px (measure in the UI test with `LANG` de); (b) x=74 for "the next cell" is unmeasured.

## Blocked
- Windows only, for the owner: #14/#15 paste a Format row into Notepad and Word; #16 click an icon with Paint or Word as target; #17 Clear and Remove all, then Undo.
- `.claude/work-order.md` in this checkout is the hub's old order (merge #39/#40); a worker must not act on it.
