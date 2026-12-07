# carry-lows (handover from the polish-4 worker; take this on a new branch `claude/carry-lows`)

PR #146 (`claude/polish-2` into `claude/compassionate-pascal-pod8ux`) is open. Build notes: `polish-2.md` and
`polish-4.md` (swap 24G first; `CARGO_BUILD_JOBS=1`; run ONE cargo invocation per package, not one per test
file: each `--test` run recompiles snipdeck-ui, about 6 min; a whole-package run reuses the lib).

## Status of the nine items (from `.claude/now.md` Decisions, which the base branch now carries)
- blind-3 #9 (new items land in different places): decided, no code change (rule written in now.md, 2026-12-06).
- blind-3 #11 (symbol toast names the symbol): OPEN. `symbol_ctl.rs` `use_text`, `ToastMessage::Pasted { item, app }`
  takes a name; a "Copied" with a name needs 6 translations. now.md says it was left to the toast work (H4); decide
  whether that landed (grep `symbol` in toast code) before starting.
- blind-3 #12 (month grid height kept after it closes): fixed in PR #146 (`fill_binding.rs` `floor`/`height()`/`refit()`,
  test `fill_window::the_form_gives_the_height_back_when_the_month_grid_closes`).
- blind-3 #17 (search marks stray single letters): decided, stays (now.md).
- blind-4 L1 (header floor): decided in now.md (the "New" label goes when the board name would not fit; icon and
  tooltip stay). Check it is implemented (grep `header-need` in panel.slint) and has a test; add one if not.
- blind-4 L3 (item menus differ): confirmed by design; the Panel right click moves the cursor (PR #146).
- blind-4 L5 (keycaps in English): confirmed, English chords everywhere (now.md); nothing to do.
- blind-4 L14 (way back to the Panel from Main): no change, read from code (now.md); optional: measure at narrow width.
- blind-4 L16 (Colours hint at 225 %): no change, measured at 284x468 (now.md).

## Left from PR #146 (not blocking)
- A section whose first row has no focusable control would land the section jump in the next section
  (`layout::land_on_first_control`); none does today. A test that walks every section would pin it.
- Not run locally: clippy 1.99.1 (installed via rustup) and 1.100; the merged tree is checked by CI only.
- Windows only: the section jump with the dropdown in its own window; the fill form following a frame late.
