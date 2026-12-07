# blind4-h3 handover (H3: list picked from "All lists" not revealed)

## Done
- Fix (`crates/snipdeck-ui/ui/components/tab.slint`): Tab `init` reveals itself if selected (the host rebuilds `tabs` on every list switch); `reveal` is not clamped to a stale `content-width`; a tab wider than the strip starts at its left edge.
- Tests (`crates/snipdeck-app/tests/panel_window.rs`, real controller, `audit_rig`, `settle`): all-lists pick, Ctrl+Tab cycle both ways + wrap, rename to longer / oversize name (all red without the fix, green with it); new list x3 + delete (regression test, passes without the fix too: the old "third list not revealed" was a test artifact, no `binding.redraw()` and no time passing). No `#[ignore]` left.
- Base b4fa2f8 merged; CODEMAP regenerated; panel_logic, panel, inputs_logic, panel_tab_arrows_measure green.
- Opus review: no needs-fix; nits 2, 3, 5 fixed.

## State (PR #152)
- Merged base 2bbfc34f (conflicts in panel_window.rs: kept both sides; CODEMAP regenerated twice, tree clean). Four H3 tests green after the merge. CI on the new head is untested; fix any red per the hub.

## Open
- Clippy ui+app could not finish locally (`Compiling snipdeck-ui` passes the 10-minute foreground limit); CI runs it.
- No test for the Left-arrow wrap from the first tab (uses the same cycle path as Ctrl+Tab).
- Possible one-frame flicker if Tab `init` reads x = 0 before layout (unmeasured).
