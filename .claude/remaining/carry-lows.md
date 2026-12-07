# carry-lows (Task B, NOT started; a fresh worker takes it on branch `claude/carry-lows` from origin/claude/compassionate-pascal-pod8ux)

Source note: `git show origin/claude/polish-2:.claude/remaining/carry-lows.md` (status of the nine items) and the
Decisions in `.claude/now.md`. Branch, PR, test-first, independent review (general-purpose agent, model sonnet,
read-only brief), PR body with filled `## Review`; owner decisions go in the PR body, not guessed.

## Verified so far (read-only, nothing changed)
- blind-3 #9, #17, blind-4 L3, L5, L14, L16: decided in now.md, no code. Nothing to do.
- blind-3 #12: fixed in PR #146 (`fill_binding.rs`, test `fill_window::the_form_gives_the_height_back_when_the_month_grid_closes`); #146 still open, so it is not on the base yet.
- blind-4 L1: IMPLEMENTED on the base: `panel.slint` `name-need`, `name-squeezed`, `new-icon-only` (about lines 735-745). NO test pins it
  (`git grep name-squeezed` finds only panel.slint and polish.md). Add one: at 320 px (and 225 % text) a seven-letter board name shows whole
  and the "New" label is gone (icon and accessible name stay); a short name keeps the label.
- blind-3 #11 (symbol toast names the symbol): OPEN. Path: `symbol_ctl.rs` `use_symbol_toned` -> `use_text` (line ~157) -> `toast::after_use`
  (toast.rs ~653) builds `ToastMessage::Pasted { item: String::new(), app }`; a copy gives `ToastMessage::Copied`
  (also `copy_symbol_data` ~467). Items get their name in `use_ctl.rs` ~950 via `toast::item_name`. The wording lives in
  `ui/toast_texts.slint` (`pasted(item, app)` already handles a non-empty `item`: `Pasted “x” into App`; `copied()` has no item variant
  = a new `@tr` plus 6 locales via `scripts/i18n.py extract`/`apply`, glossary in `scripts/glossary.json`).
  Plan: in `use_text` callers for symbols, fill `item` with `Catalog::get_symbol(id).name` (English CLDR name; decide whether to show the
  glyph itself, e.g. `Pasted “😀”`, which needs no translation: recommended for emoji/kaomoji, name for icons) and add a `copied-named` toast text.
  Test first in `controller/tests/symbols.rs` (existing `ToastMessage::Copied` assertion at ~603).
- blind-4 L5: English keycaps confirmed; nothing to do.

## Left from PR #146 (optional)
- A test that walks every Settings section and checks `layout::land_on_first_control` lands inside it.

## Build notes
`CARGO_BUILD_JOBS=1`; enable swap first (`fallocate -l 8G /swapfile; chmod 600; mkswap; swapon`); snipdeck-ui compile is about 8-10 min
and a foreground cargo call dies at 600 s, so run the whole-package test or clippy with `run_in_background` and read the log.
UPDATE_GOLDEN=1 rewrites goldens (see `crates/snipdeck-ui/src/testing.rs`).

## Also open (from the polish-4 handover; merged in from the base branch's copy)
- blind-4 L14 (way back to the Panel from Main): no change; optional: measure at narrow width.
- A section whose first row has no focusable control would land the section jump in the next section
  (`layout::land_on_first_control`); none does today. The walk-every-section test above pins it.
- Not run locally: clippy 1.99.1 and 1.100; the merged tree is checked by CI only.
- Windows only (unverified until the owner runs it): the section jump with the dropdown in its own window; the fill form following a frame late.
- Build: `polish-2.md` / `polish-4.md` notes: swap 24G first; run ONE cargo invocation per package, not one per test file (each `--test` run recompiles snipdeck-ui, about 6 min).
- #146 is open into the base; blind-3 #12 is not on the base until it merges.

## Status (claude/carry-lows PR)
- DONE: blind-3 #11 (symbol paste toast quotes the glyph; copy stays plain "Copied", like an item's), blind-4 L1 test
  (`panel_logic::the_new_label_goes_before_the_board_name_is_cut`), "sensitive" lowercase as an adjective in running prose
  (kind names stay "Sensitive"), `report.rs` plural-aware counts.
- FINDING (not changed): at 225 % text on the narrowest window a seven-letter board name is 155.25 px of its 157 px natural width
  (the floor is sized for the 69 px picker). Owner call whether the floor should follow the name.
- NOT DONE (optional): the walk-every-Settings-section test for `layout::land_on_first_control`.

## Hand-over state (worker at 150k context)
- Branch `claude/carry-lows` (pushed, base 4731d70 merged). Commits: symbol toast + test, sensitive casing, report.rs plurals + test, L1 test, reviewer fixes (settings.slint casing, title-cut plural tail).
- Reviewer (Sonnet, read-only): done; its two real findings are fixed. Left on purpose: log-only `trigger(s)` in `index_cache.rs:53`.
- NEXT: `CARGO_BUILD_JOBS=1 GATE_BASE=origin/claude/compassionate-pascal-pod8ux bash scripts/gate.sh --changed` was re-running after a disk-full failure
  (the first gate run died on "No space left on device", not on a check). Confirm it ends green, then open the PR into
  `claude/compassionate-pascal-pod8ux` with a filled `## Review` (say: test written with the code, never seen failing first for the symbol toast;
  225 % finding above; goldens not touched). Local runs that passed: `snipdeck-app --lib symbols` (50), `snipdeck-portable`+`snipdeck-core` suites,
  `panel_logic the_new_label_goes`, `scripts/i18n.py check`, fmt. Clippy workspace and doc NOT yet confirmed on this tree.
- BLOCKED: nothing. Disk: prune `target/debug/deps` test binaries when full; a 16 GB `/swapfile` exists (removal was blocked by the safety check; owner can `swapoff /swapfile; rm /swapfile`).
