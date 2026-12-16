# blind4-fixes-5 handover

## Done
- PR #142 (claude/blind4-fixes-2 -> claude/compassionate-pascal-pod8ux): 7/7 CI green, Review filled (Opus), review fixes in (menu Esc-back restores parent row via `changed nested`; label bar x 4px when selected).
- claude/blind4-fixes-3 (stacked on fixes-2): M10 already had `search-also: "Language"`; added test the_language_row_is_found_by_its_english_name_in_another_language (red without the search-also). 

## Not done
- H3: no repro (blind4.md has no exact steps; panel_logic test passes without a fix). Needs width / text scale repro from the running app.
- Nits left: no UI test for Right/Left on expandable rows; no test for the tour after Main (M9); board_manager.slint:71 comment wording.

## Notes
- Swap: fallocate 24G /tmp/swapf after each reboot; CARGO_BUILD_JOBS=1; run cargo in the foreground (loops under 600 s).
