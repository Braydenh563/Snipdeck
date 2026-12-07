# leftovers-ui (branch claude/leftovers-ui -> PR into claude/compassionate-pascal-pod8ux)
## State (WIP, tests not yet run)
- Item 1 fixture edits made, goldens NOT yet blessed: Symbols fixture sets board "Work"; list "Email replies" -> "Everyday" in Panel/Main/Picker/Editor fixtures and tests; Main counts coherent (All 8, Recent 2, lists 6/1/1, tags 2/1/1); Picker rows use Main's lists; Fill fixture is "Client follow-up" (fields match) and the editor template golden uses the same template; text-tools editor golden uses list "Code".
- Next: cargo test -p snipdeck-ui (build in /tmp/logs/build1.log), fix test asserts, UPDATE_GOLDEN bless only touched goldens, drop CROP_TOP in scripts/promo_video.py and its note in docs/promo/script.md.
- Item 2 waits for PR #152 to merge (Left-arrow wrap test in snipdeck-app/tests/panel_window.rs).
- Items 3-11: triage by a scout agent, results to be recorded here.
## Triage
Step 1 verdicts (scout, read from code; evidence file:line):
1. release-shots fixtures: REAL -> fixed in this PR (see State).
2. blind4-h3 Left-wrap test: REAL (after #152 merges): add Left-from-first-tab test in snipdeck-app/tests/panel_window.rs.
3. blind4-fixes-5 nits: Right/Left on expandable rows ALREADY-DONE (panel_logic.rs:4208 `left_and_right_fold_and_open_a_menu_group`; nested submenus not covered -> see M1). Tour-after-Main test: OWNER/impossible (main.rs is a binary, no harness; code at main.rs:706-741). board_manager.slint:71 comment misleading ("while this window has the keyboard"): REAL, reword.
4. M1: PARTLY DONE; REAL bug: Left in a nested menu does nothing (menu.slint ~436-448 handler accepts every Left, `root.nested -> back()` ~480 unreachable). Fix + test. M2 DONE (4px bar, item-card.slint:673; HC cursor border unchanged = design). M6 (Tab/arrow reach of Panel tab strip + Symbols kind row; ClockTab has no FocusScope): OWNER-ONLY (tab-order design); M9 DONE (main.rs:706; fit tests at 2.25; X11 stacking unverified). M12 DONE at the guard (frame.rs:669; cause a guess, unverified on a real 225% window).
5. M10 Language row: ALREADY-DONE (settings.slint:894 search-also; test editors_logic.rs:2595).
6. blind3-panel: Quick box 24px shift REAL (quick-add.slint:169-250 conditional rows; moves quick-box goldens). M6 list jumps to top: ALREADY-DONE (panel.slint:1005, test panel_window.rs:3103).
7. dropdown.md picker colour chooser grows content: REAL but UPSTREAM-ish (picker.slint:190 content-height; Slint 1.18.1 popups stay in the parent window); a fix means a separate window = larger change. Not done here.
8. L12 Commands tip placement: ALREADY-DONE (tip-host.slint:127-170; test tooltips.rs:147).
9. Lists gear -> Manage lists: EXISTS. Tags "+" opens the Tag manager with the new-tag field focused (main_window.slint:2017); a combined name/colour/nest dialog = OWNER-ONLY design.
10. L11 jump scroll-back: ALREADY-DONE (settings.slint:725-753; test blind4_lows.rs:93). Main Recent keeps scroll: UNVERIFIED (Panel has a guard panel.slint:2839; Main rlist has none; needs the running app).
11. Settings sections walk test: REAL, add.
