# leftovers-ui (branch claude/leftovers-ui -> PR into claude/compassionate-pascal-pod8ux)
## State
- Item 1: ALREADY-DONE by #144 (release-fixtures, merged into the base while this ran): Symbols fixture sets board "Work" (symbols.rs), CROP_TOP gone from scripts/promo_video.py, one sample library (Everyday/Auto-replies/Screenshots, counts, picker labels), Fill form matches the Invoice reminder template. My own parallel fixture edits were dropped (branch rebuilt on the new base).
- Done on this branch: Menu Left goes back from a second level (menu.slint + test left_goes_back_from_a_second_level_menu); board_manager comment; Settings walk test (blind4_lows every_settings_section_jump_lands_on_a_control); Left-arrow wrap test (panel_window). Quick box 24px shift: tried moving the template hint under the Kind row; reverted: the box is bottom-anchored when tall (panel.slint:2798 y = min(parent.height - box-h - s1, ...)), so a row added under the Kind row moves it up by the same amount; no placement keeps it still without a reserved slot (a design call). Left open, needs the finding's exact repro.
- Next: run the tests (build /tmp/logs/build3.log), bless only quick-box goldens that moved, fmt, codemap, PR, reviewer subagent.
## Triage
Step 1 verdicts (scout, read from code; evidence file:line):
1. release-shots fixtures: ALREADY-DONE in #144 (see State).
2. blind4-h3 Left-wrap test: DONE here (#152 merged): Left-from-first-tab test in snipdeck-app/tests/panel_window.rs.
3. blind4-fixes-5 nits: Right/Left on expandable rows ALREADY-DONE (panel_logic.rs:4208 `left_and_right_fold_and_open_a_menu_group`; nested submenus not covered -> see M1). Tour-after-Main test: OWNER/impossible (main.rs is a binary, no harness; code at main.rs:706-741). board_manager.slint:71 comment misleading ("while this window has the keyboard"): REAL, reword.
4. M1: PARTLY DONE; REAL bug: Left in a nested menu does nothing (menu.slint ~436-448 handler accepts every Left, `root.nested -> back()` ~480 unreachable). Fix + test. M2 DONE (4px bar, item-card.slint:673; HC cursor border unchanged = design). M6 (Tab/arrow reach of Panel tab strip + Symbols kind row; ClockTab has no FocusScope): OWNER-ONLY (tab-order design); M9 DONE (main.rs:706; fit tests at 2.25; X11 stacking unverified). M12 DONE at the guard (frame.rs:669; cause a guess, unverified on a real 225% window).
5. M10 Language row: ALREADY-DONE (settings.slint:894 search-also; test editors_logic.rs:2595).
6. blind3-panel: Quick box 24px shift: AMBIGUOUS, left open (see State). Handover M6 vs the Panel list: ALREADY-DONE. M6 list jumps to top: ALREADY-DONE (panel.slint:1005, test panel_window.rs:3103).
7. dropdown.md picker colour chooser grows content: REAL but UPSTREAM-ish (picker.slint:190 content-height; Slint 1.18.1 popups stay in the parent window); a fix means a separate window = larger change. Not done here.
8. L12 Commands tip placement: ALREADY-DONE (tip-host.slint:127-170; test tooltips.rs:147).
9. Lists gear -> Manage lists: EXISTS. Tags "+" opens the Tag manager with the new-tag field focused (main_window.slint:2017); a combined name/colour/nest dialog = OWNER-ONLY design.
10. L11 jump scroll-back: ALREADY-DONE (settings.slint:725-753; test blind4_lows.rs:93). Main Recent keeps scroll: UNVERIFIED (Panel has a guard panel.slint:2839; Main rlist has none; needs the running app).
11. Settings sections walk test: REAL, add.
