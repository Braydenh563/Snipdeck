# blind1-a11y (branch claude/blind1-a11y)

Tests: `crates/snipdeck-ui/tests/blind1_a11y.rs`; app unit tests in binding.rs / settings_binding.rs.

## Done (edits in tree, tests written)
- H2 list focus holder named + value + ring (passes)
- H10 delegate-focus on radio groups and Menu; item submenu name (ui passes; app test pending)
- L10 Home/End in Panel list (passes)
- L11 hotkey rows updated in place (settings + onboarding) (app test pending)
- H13 recorder description has chord + Delete hint; Backspace clears; 6 translations
- H3 Main: initial focus in item list; board menu close returns focus to switcher
- M9 Escape: text, then search, then Panel
- M1 quick box Enter on More options / Cancel presses the button
- M2 rest moved into deck (Tab: tabs, list, footer); window scope not a Tab stop; tab-row arrows step to Symbols/Colours

- L9 Undo/Redo keep names (tip is description); disclosure rows expose expanded state
- L10 hints: button tooltip as description (Save Ctrl+Enter), Ctrl+, in Panel menu, Ctrl+Tab on tab row
- L13 header with no link has no button; preview named "Selected symbol"

## Next
- run blind1_a11y + symbols + full snipdeck-ui; fix fallout
- commit one per finding; push; PR

## Blocked
- M16 hidden cached windows in AT-SPI tree: windows are hidden not dropped (~30 hide() sites); needs Narrator check on Windows
- L9 dialogs as frame (Slint has no window role); multi-line until focused (AccessKit); unnamed icon nodes not found without a live tree
