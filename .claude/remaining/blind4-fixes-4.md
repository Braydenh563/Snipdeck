# blind4-fixes-4 handover (continues blind4-fixes-3)

## State
- Branch claude/blind4-fixes-2, pushed at d1abb12 (base claude/compassionate-pascal-pod8ux merged; no PR yet).
- Done this session: base merge (.pot/CODEMAP regenerated); tests updated for M1 (menu opens on its first row, nested Esc/Left go back): blind1_a11y, panel_logic, colours_window, panel_window; deck_logic for M7 ("12 items"); 4 goldens blessed (panel-app-menu-light/dark: first row highlighted; panel-select-mode-light/dark: 4 px bar, x 8-11).
- M4 red check DONE: test a_welcome_help_button_shows_its_tip now counts "Tooltip" elements (the old pixel-diff version passed without the fix); fails with TipLayer commented out, passes with it.
- Ran green: snipdeck-app frame (102), main_controller (147), whole snipdeck-app suite (after the fixes), snipdeck-ui: panel, panel_logic, deck_logic, onboarding_fit, rest of UI suite.
- gate.sh --changed was running (log scratchpad gate.log): fmt/clippy/doc ok earlier; rerun to confirm the tests step after d1abb12.

## Next
1. Finish gate --changed (paste its three lines in the PR body).
2. Open ready PR claude/blind4-fixes-2 -> claude/compassionate-pascal-pod8ux (never main). Body: goldens blessed (names above), M4 red check, M6 dropped (polish-2).
3. Opus-medium reviewer subagent fills "## Review"; fix what it marks needed; message hub at CI green.
4. Then claude/blind4-fixes-3: M10 Language row stays visible in settings search; H3 only with a real repro.

## Blocked / notes
- Disk allowance runs out (target/debug/deps 35 GB of stale test binaries): `rm -rf target/doc target/debug/incremental; find target/debug/deps -maxdepth 1 -type f -perm -u+x ! -name '*.so' -size +3M -delete`. A full disk shows as an ld "Bus error".
- Swap: fallocate 24G /tmp/swapf after each reboot; CARGO_BUILD_JOBS=1.
