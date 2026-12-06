# blind4-fixes handover (Sonnet worker; PR #134 = claude/blind4-fixes-1 carries the first fixes)
Scope after the hub split: H3, H4 (Undo toast + focus), M1, M2, M4, M6, M7, M9, M12. ALL lows belong to claude/blind4-lows: do not touch.

## Done in #134 (hub merges when green)
H1, H2, H4 Tab order (Delete after Cancel/Save), M3 (+ template-focused cleared in clicked/reset), M5, M8, M10 (English "Language" search term), L4 tips (undo/redo refresh each render), L7, L9, L13.
M11: SelectField already sets accessible-value/expanded; no change.

## Next / blocked
- H3 (All lists tab not revealed; strip should end at the first scroll button): test `a_list_picked_from_all_lists_has_its_tab_fully_inside_the_strip` (panel_logic.rs) passes WITHOUT a fix, even measured against the scroll buttons, so it does not reproduce. Needs the report's exact repro (blind4.md H3), probably real window width / text scale, or the a11y bounds of the tab (unclipped), in the running app.
- H4 rest: board delete from Manage boards has no Undo toast and no focus afterwards. `main_editor_delete` -> `trash_board` already raises `BoardTrashed` with Undo (controller/main_ctl/editors.rs ~457-488), but the Manage boards window (board_manager.slint) shows no toast. Show the toast there and put focus on the board list.
- M1 (menu focus, submenu start row, Left/Right/Escape), M2 (selection contrast), M4 (Welcome "?" buttons do nothing), M6 (Tab/arrow reach of the Panel tab strip and Symbols kind row), M7 (sidebar cursor and count in the a11y name), M9 (Welcome at 225 %: scroll, open Main after the wizard), M12 (Edit window shrinks on "More options" at 225 %): not started.
- Open parts of done items: M10 keep the Language row visible after the switch; L4 German style names / "near royalblue" are lows (blind4-lows owns them).

## Notes
- Local build: rustc OOMs at ~14 GB for snipdeck-ui; `fallocate -l 24G /tmp/swapf && chmod 600 /tmp/swapf && mkswap /tmp/swapf && swapon /tmp/swapf`, then CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR=/tmp/target-main. A rebuild of snipdeck-ui takes ~8 min; run in background.
- Before a push: cargo fmt --all, python3 scripts/codemap.py, python3 scripts/i18n.py check. Base merges conflict only in docs/CODEMAP.md: `git checkout --theirs` it and regenerate.
- Each PR needs a `## Review` filled by an Opus reviewer; message the hub when 5/5 green.

## PR blind4-fixes-2 (branch claude/blind4-fixes-2, base claude/compassionate-pascal-pod8ux)
Written, untested until the build finishes: H4 rest (toast mirrored into Manage boards, focus to list after editor delete), M4 (TipLayer in onboarding.slint), M7 (sidebar count as words in accessible-value; cursor part left, needs H5), M9 (welcome opened after Main so it is raised last; scroll of the 225 % page not verified), M12 (frame::refit_size ignores a window that reports no size; cause is a guess, unverified).
Next: M1, M2, M6 (menu.slint, theme.slint, panel.slint tab order), then H3 repro.
