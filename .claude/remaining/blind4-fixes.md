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

## blind4-fixes-2 (WIP branch, NO PR yet; base claude/compassionate-pascal-pod8ux)
Done and committed (tests that ran green: audit4_m11_manage_cursor, onboarding_fit, main_window_logic, deck, colours a_printable_key):
- H4 rest: BoardManager mirrors the host toast (board_manager.slint props, main_binding sync_board_manager_toast + callbacks); focus to the list after an editor delete.
- M4: TipLayer in onboarding.slint (test a_welcome_help_button_shows_its_tip; not checked that it fails without the fix).
- M7 (part): sidebar count as words in accessible-value. The cursor row is still invisible to a reader (needs the H5 work).
- M9 (part): welcome opens after Main in main.rs. 225 % scroll of the page not verified.
- M12: frame::refit_size ignores a window that reports no size; cause is a guess.
- M1: Menu focuses row 1 on open, `nested` + back() (Left/Esc), Right opens expandable rows; controller back_item_menu + menu_parent; test back_from_a_second_level_returns_to_the_item_menu.
- M2: selected row bar 4 px (item-card.slint); HC cursor border not changed.
NOT yet run after the last edits: cargo clippy -p snipdeck-app -p snipdeck-ui --all-targets, `cargo test -p snipdeck-app --lib frame` and `--test main_controller back_from`, the whole snipdeck-ui suite (goldens for M2/Menu focus may change), `cargo test -p snipdeck-app` generally. Then: merge base, fmt, codemap, i18n check, open PR, Opus Review section, message hub.
Next: M6 (Symbols/Colours in the tab strip arrow order, never focus the strip container, kind row one Tab stop), H3 (needs a repro: real width / text scale), M10 "Language" row stays visible.
