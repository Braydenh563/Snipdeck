# blind4-fixes (Sonnet worker; branches claude/blind4-fixes-N off claude/compassionate-pascal-pod8ux)
## Done (PR 1, branch claude/blind4-fixes-1, uncommitted tests not yet run)
- H1/H2: controller selects the clicked/edited row in the model (select_live_row) + tests in click_modes.rs
- H3: test added (panel_logic); fix pending until test shows failure
- H4: Delete button last in EditorFooter Tab order; toast-in-manager-window still open
- M3 (template button Enter), M5 (Styles text kept), M8 (code field description), M10 (English "Language" search), L9 (colour select-all): coded
## Next
- run targeted tests (click_modes, panel_logic H3, blind1_a11y M3, panel_window M5), H3 fix, H4 toast, rest of mediums/lows
## Not doable / notes
- M11: SelectField already sets accessible-value/expanded in form.slint (AT-SPI on Linux likely hides it); no change
- L16: needs running app at 225 % to measure; not verified
