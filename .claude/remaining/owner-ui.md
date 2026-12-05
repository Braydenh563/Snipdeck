# owner-ui (branch claude/symbols-scrollbar)

## Done (uncommitted until first test run passes)
1. symbols gutter 14px (hover well width) + test `the_show_all_link_and_the_last_cell_stay_left_of_the_scrollbar_well`; column expectations changed: 260 -> 5, 420 -> 9 (gutter genuinely takes a column there)
2. StripArrow (Scroll left/right) in symbols.slint + test `the_group_strip_has_arrows_that_scroll_it`
3. Picker chevron centred (colours.slint) + test in tests/colours_alignment.rs
4. other-colour swap/eyedropper on one row centred on the field + test in tests/colours_alignment.rs
5. search button toggle (panel.slint) + test `the_search_button_toggles_the_search_and_says_so` in panel_logic.rs

## Status
- all new tests pass (symbols 32, colours_alignment 2, panel_logic 194); symbols goldens regenerated in the working tree, NOT committed; crops shown to owner, waiting for OK

## Next
- run each test file (cargo test -p snipdeck-ui --test <f> --locked -j 1), fix
- UPDATE_GOLDEN=1 symbols goldens (+colours goldens if they change); show crops before/after to owner, wait for OK
- gate.sh --changed, push, PR into claude/compassionate-pascal-pod8ux

## Blocked
- golden push needs owner OK in this session

## Update
- done+committed locally: item 6 (detail splitter/toggle/Ctrl+Shift+B/main_detail_width; main_window_logic 148 pass; snipdeck-app settings test NOT run), item 7 (Text tools gap, test fails -3px before / passes after)
- uncommitted goldens waiting for owner OK: 11 symbols + 11 item-editor (crops sent); main-window goldens not yet checked
- queued from hub, not started: 9 (boards: only-board delete, Clear board), 12 (home icon for start board; bundle with 9), 8 (find bar: show 2 layout crops first), 11 (board icon+colour in switcher)
- items 0 and 10 moved to claude/startup-import-fix

## Update 2
- done+committed: items 9 + 12 (store refuses the only board; start-board home toggle; Clear board… in Main board menu and Manage boards; SPEC.md; tests in store, app, ui; fmt+clippy clean)
- not done in 9: Panel header board menu has no Clear (Main menu and Manage boards only)
- uncommitted goldens waiting for owner OK: 11 symbols, 11 item-editor, 3 board-manager (crop sent), plus settings-* and other golden files that changed from an editors-suite regen (not yet reviewed)
- next: item 11 (board icon+colour in switcher), item 8 (find bar; show 2 layout crops first)
- blocked: owner's OK on goldens before push/PR

## Update 3 (item 13)
- done: Space.scroll-gutter (18px = hovered well + a step); FormScroll (settings, editors, help, tips, fill form...) and Symbols use it; tests/scroll_gutter.rs (Help > Shortcuts, fails 580>578 before, passes after)
- next: audit the other OverlayScrollbar users with right-aligned content (picker, dialog, text_field, item-viewer, chooser, command-palette, list_manager, board_manager, panel, main_window, editors tag list) and add each to scroll_gutter.rs; regenerate and crop the goldens the FormScroll change moved (settings-*, editors, help, onboarding...) — none reviewed yet

## Update 4 (PR #103 open, head 5a055be+)
- Blocked: goldens moved by the 18px FormScroll gutter (colours-light-x100 failed on CI; settings-*, probably editors/help/others). Regenerate with `UPDATE_GOLDEN=1 cargo test -p snipdeck-app -p snipdeck-ui --no-fail-fast`, one test file at a time; show crops to the owner before committing.
- snipdeck-ui lib build is OOM-killed here (~13.9 GB cgroup), also with CARGO_INCREMENTAL=0, codegen-units=256, test debug 0. Needs a fresh session.
- Owner OK so far: symbols, item-editor, board-manager crops only.
- Queue after: 13 audit, 7 follow-up, 6 follow-ups, 8. Items 9/11/12 moved to the startup session.

## Update 5 — item 8 (find bar), branch claude/find-bar
- Done: core FindOpts/regex find+replace, app plumbing, Slint compact bar, tests in editors_logic.rs, i18n (9 strings x 6).
- Next: CI run on the PR, bless goldens from the screenshot-diff artifact; then items 6/7 follow-ups (sidebar collapse, Text tools gap) and item 13 scrollbar-gutter audit as separate commits.
- Blocked: snipdeck-ui can't build/test locally (OOM); UI tests are unverified until CI.
