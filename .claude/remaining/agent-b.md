# agent-b: blind test 2, dialogs and keyboard (H9, M2, M4, M11, M16)

Branch `claude/blind2-a11y`. Plan and finding text: `.claude/audit/blind2.md` (H9 166-173, M table, mapping).

## Done
- Tests first: `crates/snipdeck-ui/tests/blind2_{bulk_bar,welcome,stepper,settings}.rs`, app tests in
  `crates/snipdeck-app/tests/{main_window,fill_window}.rs` (M16).
- H9: Button `icon-only`; bulk bar measures its labels and shows icons alone (tooltip) when they do not fit; Chooser keeps
  the focus after a tag is made; Esc returns the focus to the Tag / Move button (`menu-origin` 4, 5).
- M2: initial focus Next, Skip last in Tab order; non-Windows `activate_regular` waits for the native window.
- M4: NumberStepper click focuses (TouchArea behind the layout), `accessible-action-set-value`; typing keeps its live
  apply (existing test `a_number_setting_takes_typed_digits...`).
- M11: Settings opens in the search field; Tooltip is a Text node, live region only when the help popup was opened by click or key.
- M16: fill form let go on close (`Shell::release`); a never-shown Main made for the list editor released after it.

## Next
- Gate `--changed` by the coordinator; goldens not blessed (crops in `.claude/audit/blind2-a11y/`).

## Blocked
- Windows behaviour (Narrator, real activation, HWND re-registration of a re-made fill form) is unverifiable on Linux.
