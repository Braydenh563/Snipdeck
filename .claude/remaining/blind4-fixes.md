# blind4-fixes (Sonnet worker; branches claude/blind4-fixes-N off claude/compassionate-pascal-pod8ux)
## Done (PR 1, branch claude/blind4-fixes-1)
- H1/H2 (controller selects acted-on row; click_modes tests pass)
- H4 Tab order (Delete last in EditorFooter)
- M3 (test passes), M5, M8, M10, L4 (tips refresh every render), L7, L9, L13
- panel_logic (100) pass incl. H3 test; panel_window M5 and main_window_logic L7 ran in the same run: green
## Next
- H3: test passes without a fix, so it does not reproduce; needs the report's repro (strip end at first scroll button)
- H4: Undo toast + focus in the Manage boards window
- M1, M2, M4, M6, M7, M9, M12 (mine)
- ALL lows (L1-3, L5, L6, L8, L10-12, L14-16) moved to the claude/blind4-lows worker by the hub: do not touch
## Not doable / notes
- M11: SelectField already sets accessible-value/expanded; no change
- L16: needs running app at 225 %; not verified
- Local build needs swap (rustc OOM at 14 GB): fallocate 24G /tmp/swapf + swapon

- PR 1 = #134. Opus review: M3 regression fixed; H4/M10/L4 partial (L4 German style names and 'near royalblue' open, M10 keep-row-visible open); H3 test passes without a fix.
