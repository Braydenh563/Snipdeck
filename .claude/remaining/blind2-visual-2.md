# blind2-visual-2 remaining
## Done (committed, never built)
- Tests written: binding.rs row_tip tests, main_binding.rs tip asserts, panel_logic.rs (row tip, tab strip, All lists menu, no DeckEdge).
- Implementation: PanelRow/MainRow `tip`, row_tip(), ItemCard `tips`, tab strip reserve + All lists (ListsMenu), tabs-right, DeckEdge removed (panel, main, gallery, deck.rs test), DESIGN.md, now.md, i18n "All lists" (6 locales, check --strict passes).
## Next (needs cargo, paused by coordinator)
- cargo test -j1 -p snipdeck-ui --test panel_logic -- a_row_shows tab_strip list_menu_button deck_edge
- cargo test -j1 -p snipdeck-app --lib row_tip main_row_carries
- fix compile errors/clippy, run snipdeck-ui --no-fail-fast, list goldens, fmt, commit.
## Blocked
- Red runs not observed: first build was OOM-killed by a sibling's concurrent snipdeck-ui compile; then paused.

## Round 2 (edits made while cargo is held)
- Done, untested: ItemCard off-report names the tip it put up (`tip-up`) so an empty row-tip closes the previous row's tip; ListTabBar has explicit min/preferred width to break the overflowing binding loop.
- Next (needs cargo, waiting for the coordinator's "go"): run the three panel_logic tests alone, app lib tests, clippy, fmt, full snipdeck-ui tests, list differing goldens.

## Round 3
- Done: the 4 targeted panel_logic tests pass (a_row_shows, tab_strip, list_menu_button, deck_edge); no binding-loop warning; clippy -D warnings clean; fmt applied.
- Tab bar is now placed by hand (no layout), so the overflow buttons cannot feed the window layout.
- Test fixes: leave the first row before the sensitive row (its tip hangs over it and the pointer may rest on it); wait(100) after set_tabs; instantiate rows before reading scroll.
- Next (needs cargo, held by the coordinator): `cargo test -p snipdeck-app --lib -- row_tip main_row_carries`, then `cargo test -p snipdeck-ui --no-fail-fast` and list differing goldens.
