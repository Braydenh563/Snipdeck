# blind2-a11y (coordinator)
Branch claude/blind2-a11y from 75454f15. One PR into claude/compassionate-pascal-pod8ux at the end.
Agent A: H8, M1, L12, M10, M17 (focus/roles/states in the Panel and Main, segments).
Agent B: H9, M2, M4, M11, M16 (bulk bar, Welcome, Settings fields and keys, hidden windows).
## Done
- Test pass (all app+ui binaries, --no-fail-fast): app logic fixed (Colours text-focused at open; H8 tests: walk starts in the value field, surface value is the number and the words the description). Every failing golden (130) differs from the base 75454f15 render only by M17 fills, the M2/M11 rings or the Colours initial focus: before/after in .claude/audit/blind2-a11y/. Not blessed.
- editors.rs settings_page_recording_a_shortcut: Tabs to the first recorder by its name and asserts it says "Press the new shortcut" before the golden; before/after in .claude/audit/blind2-a11y/settings-recording-light-before-after.png (golden differs by design, not blessed).
- M10 remainder: Welcome step 3 (Panel position) is one radio group (PanelChoices): one Tab stop, arrows move and choose, checked state per card; tests in blind2_welcome.rs. The onboarding panel-step golden differs by design (not blessed).
- L12: the "Commands (Ctrl+K)" focus tip no longer covers the neighbouring Filter / Sort buttons: TipLayer gets the clear-* rectangle of the controls and slides sideways; geometry test in tooltips.rs. Main-window goldens that show the heading controls may differ (not blessed).
- L12: a Panel or Main row's accessible description starts with its kind and ends with its tags ("Template, Work, tags: billing, sql"); the name is unchanged. The Picker and gallery rows are unchanged (says-kind is off there). Tag names come through Snapshot::tag_names into the app Row structs. Tests: blind2_a11y.rs, panel.rs and binding.rs unit tests; exact-description assertions in main_window_logic.rs updated.
- Not blessed (owner): all differing goldens incl. settings-recording, colours, onboarding panel step, main-window heading row. Windows-only behaviour unverified.

## Next
- None: the owner approved the 130 crops (via the hub); they are blessed after the base merge (#78, #81).
## Blocked
