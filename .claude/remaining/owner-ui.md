# owner-ui (branch claude/symbols-scrollbar)

## Done (uncommitted until first test run passes)
1. symbols gutter 14px (hover well width) + test `the_show_all_link_and_the_last_cell_stay_left_of_the_scrollbar_well`; column expectations changed: 260 -> 5, 420 -> 9 (gutter genuinely takes a column there)
2. StripArrow (Scroll left/right) in symbols.slint + test `the_group_strip_has_arrows_that_scroll_it`
3. Picker chevron centred (colours.slint) + test in tests/colours_alignment.rs
4. other-colour swap/eyedropper on one row centred on the field + test in tests/colours_alignment.rs
5. search button toggle (panel.slint) + test `the_search_button_toggles_the_search_and_says_so` in panel_logic.rs

## Next
- run each test file (cargo test -p snipdeck-ui --test <f> --locked -j 1), fix
- UPDATE_GOLDEN=1 symbols goldens (+colours goldens if they change); show crops before/after to owner, wait for OK
- gate.sh --changed, push, PR into claude/compassionate-pascal-pod8ux

## Blocked
- golden push needs owner OK in this session
