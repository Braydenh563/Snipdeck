# fable-sweep (branch claude/fable-polish-sweep, PRs into claude/compassionate-pascal-pod8ux)

Polish by eye, window by window. Swap: 12G at /tmp/swapf. 2x shots: `SNIPDECK_SHOT_SCALE=2 SNIPDECK_SHOTS_DIR=<dir> CARGO_BUILD_JOBS=1 cargo test -p snipdeck-ui --locked --no-fail-fast -- --test-threads=4`.

## Per window
### Fill form (looked: fill-light, fill-errors-light, fill-calendar-dark)
- Fixed: preview box ended 12 px right of the fields (424 vs 412 of 440; it sat outside the scroll gutter). Test `the_preview_ends_where_the_fields_end` (fill.rs).
- Fine: required/error states, calendar grid, footer hint, dark contrast.
### Main window (looked: main-light, main-detail-light, main-bulk-light, main-empty-trash-light, main-tile-light, main-search-light)
- Fixed: detail pane had a 44 px hole between title and preview card (designed 12; the Flickable's spare 32 px stretched the title). Test `the_detail_preview_sits_12_px_under_its_title` (main_window.rs).
- Fixed: bulk bar button "Tag" -> "Tags…" (DESIGN Names: Tags…, not Tag); tests renamed.
- Fine: sidebar, toolbar toggles (accent fill = toggle on, per DESIGN), tiles, search marks, empty Trash.
### Item editor (looked: text-light, new-errors-light)
- Fine/decided: footer order Cancel, Save, Move to Trash (blind 4 H4, decided; not remade).
- Candidate, not done: header bar holds only Preview.
### Panel, Picker (looked: panel-light/dark/row-hover/empty, picker-light/dark)
- Fine so far. Not yet viewed at 2x.
### Settings, Tag manager, Board manager, dialogs, Onboarding (looked at 1x goldens)
- Fine so far. Onboarding golden clips step 1 only because the test window is 560x540; the host sizes to content (`wanted-height`).
### Help
- Candidate: About > "Symbols data" row is empty (credit only in the tooltip).
- Candidate: Troubleshoot copy "problem(s)", "1 days ago" (needs plural forms in six .po files).

## Next
- Run targeted tests (fill, main_window, main_window_logic, blind2_bulk_bar), bless goldens, gate, PR 1 (Fill + Main).
- View 2x shots of Panel, Picker, Settings, Supporter, import/backup, dock; then PR 2+.
## Blocked
- none
