# blind2-visual (branch claude/blind2-visual off 75454f15)
IDs: H3 H4 H5 H7 H12 H13 M7 M14 M20 L1 L2 L3 L4 L5 L6 L10
## Done (code + test; verify runs pending)
H3 H4 H5 H12 H13 L3 L4 M20 L6 (board name only)
## Next
run app tests (search_mark, fill_window, panel_window, frame, settings_binding, main_controller, item_menu_parity); UI tests; codemap/.pot in clean worktree; gate --changed; PR; hub message
## Blocked / skipped
H7 L5: hover full text reverses the recorded "no per-row tooltip" decision; quick-box title is a feature: design call
M7 L1 L2: carets/DeckEdge are DESIGN.md elements; need a design call (reserve caret width / remove cue)
M14: tester-only, toast placement + Undo on move: separate feature
L6 New tag error / Settings search after Tab: not reproduced this round
L10: Windows-only, unverified
