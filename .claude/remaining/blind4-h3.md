# blind4-h3 handover (H3: list picked from "All lists" not revealed)

## Done
- Root cause found and reproduced in the REAL controller rig (`crates/snipdeck-app/tests/panel_window.rs`, `audit_rig()`: demo store with the three lists renamed "Getting started", "Snippets", "Customer replies", window 320x480). The Panel-only harness (`panel_logic.rs`) never reproduces it (its existing H3 test passes without a fix; my additions there were reverted).
- Cause: the host replaces the `tabs` model on every list switch, so each Tab is recreated already selected and already placed; `changed selected/x/width` never fire, so `reveal` never runs.
- Fix (crates/snipdeck-ui/ui/components/tab.slint): `init => { if (self.selected) root.reveal(self.x, self.width); }` on the Tab; and `reveal` no longer clamps against `flick.content-width` (stale when a tab was just added).
- New tests in panel_window.rs (helpers `AUDIT_LISTS`, `audit_rig`, `assert_tab_revealed` = selected + x >= tab-list x + right end <= first scroll button x):
  - `a_list_picked_from_all_lists_has_its_tab_selected_and_clear_of_the_scroll_buttons`: RED without the fix ("no tab ... scrolled out"), GREEN with it.
  - `cycling_the_tabs_with_ctrl_tab_and_back_keeps_each_current_list_in_view_also_across_the_wrap`: RED without ("Snippets [183,251] runs under the first scroll button at 204"), GREEN with it. (Left-wrap uses the same `cycle-tab`; symbols/colours are available in the rig so the wrap crosses those pages.)

## Open
- `a_new_list_and_the_list_left_after_a_delete_are_in_view_in_the_strip` (marked `#[ignore]`): adding lists via `ctl.add_list()` reveals the new tab for the first two, but the third ("New list 3") is not in the tree (scrolled out). Dropping the content-width clamp did not fix it; suspect Flickable clamping content-x against stale content-width, or init running before the layout has the new x/width. Next idea: reveal from a one-shot Timer (1ms) set by `init`/`changed current`, or `changed tabs`. Then un-ignore, and also check rename and delete (delete half of the test is not reached yet).
- Left-arrow-from-first-tab exact path (step-past focus) not tested separately; uses cycle-tab.
- Pre-push (now.md 2026-12-05): cargo fmt (done), regenerate CODEMAP (`python3 scripts/codemap.py`) and .pot, targeted tests (`-p snipdeck-app --test panel_window`, `-p snipdeck-ui --test panel_logic`), goldens only if a diff is intended.
- Independent reviewer (Opus medium), fix needs-fix items; PR into claude/compassionate-pascal-pod8ux, ready, filled "## Review", message hub; don't merge.
- Notes: build takes ~9 min cold; CARGO_BUILD_JOBS=1; swap /tmp/swapf (24G) is on in this container only.
