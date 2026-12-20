# w3b: handover (2026-12-20, stopped at the 150k context ceiling; no PR opened)

Base moved: the hub says merge `f0f1591` (after #225), not b4b95c2. All three branches below hold b4b95c2 only.

## Done
- (b) `claude/w3-icons-paste-tips`: base b4b95c2 merged clean. PASSED here: `cargo test -p snipdeck-app --locked --lib -- symbols` (57) and `cargo test -p snipdeck-ui --locked --test symbols` (39, 1 ignored), both new tests included. `scripts/codemap.py`: no change. Review (sonnet, read-only): approve, no high/medium; lows: the toast names the icon by its catalogue name; the UI test does not assert "takes no pointer" (that is `TipHost.show-passive`); x=74 as the next cell is guarded by `second != first`.
- (c) `claude/w3-colours-clear`: base merged (CODEMAP conflict, regenerated). Review (sonnet): approve; two lows FIXED, NOT COMPILED: after Remove all the keyboard goes to the format rows (`colours.slint` Saved `SectionTitle.acted`), tests `remove_all_leaves_a_snippet_that_is_not_a_colour_in_the_list` (app) and `after_remove_all_the_keyboard_is_on_the_format_rows` (ui `colours_clear.rs`). Open: no test that Undo does nothing after the toast expires; Tab reachability not asserted.
- (d) `claude/w3-colours-naming`: (c) merged in (conflicts in now.md and the Remove all block of colours.slint: new tip text + (c)'s focus hand-off). Review (sonnet): approve, one medium FIXED, NOT COMPILED: test `with_both_names_and_no_setting_the_list_named_saved_colours_is_the_home`.

## Next (each branch, in order b, c, d)
1. Build env: `swapon /swapfile` (make it first: `fallocate -l 24G /swapfile; chmod 600; mkswap; swapon`), `CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0`. Without swap rustc is OOM-killed on snipdeck-ui (13.8 GB). Cold build ~35 min.
2. `git merge origin/claude/compassionate-pascal-pod8ux` (f0f1591); regenerate CODEMAP on conflict.
3. (b): `cargo test -p snipdeck-ui --locked` for goldens (none expected), `scripts/gate.sh`, PR.
4. (c): `cargo test -p snipdeck-app --locked --lib -- colours toast`, `--test toast_texts`, `cargo test -p snipdeck-ui --locked --test colours_clear`, then the whole UI suite: goldens of the Colours tab gain Clear / Remove all; view each diff, then `UPDATE_GOLDEN=1`. Gate, PR.
5. (d): same tests plus `--test colours_window`; PR based on (c)'s branch (or the base once (c) is merged), saying so.
6. PR body: Review (above) / Checks (gate's three lines) / Not verified (Windows: #16 icon click into Paint or Word, #17 Clear, Remove all, Undo).

## Blocked
- none; time and context only.
