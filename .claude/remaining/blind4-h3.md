# blind4-h3 handover (H3: list picked from "All lists" not revealed)

## Repro (.claude/audit/blind4.md lines 75-90)
Panel, three lists ("Getting started", "Snippets", "Customer replies"); press the "All lists" arrow; pick "Customer replies".
Measured: cards change, but the strip still shows "started" and "Snippets"; two `page tab` entries, none selected, none for "Customer replies".
After one "Scroll right": `page tab "Customer replies" [153,424 117x32] {selected}`, right end x=270 sits under "Scroll left" [248,428 24x24].
Related: arrow Left from the first tab wraps to tab "Code" [295,424 46x32], also under the scroll buttons (248-300).
Fix asked: reveal the current tab after EVERY change of list, and end the visible strip at the first scroll button (x=248), not at the strip's own right edge.

## Found so far (read only, nothing edited)
- Tab strip = `ListTabBar` in `crates/snipdeck-ui/ui/components/tab.slint` (line ~217). Used in `panel.slint:2334` (`tab-bar`, `current <=> root.current-tab`).
- `flick` Flickable (tab.slint ~366): width = root.width - Space.hit - Space.s1 - (overflowing ? 3*(Space.hit-min+Space.s1) : 0). So the strip already ends before the buttons by construction; buttons are placed at x = parent.width - Space.hit - 3*(Space.hit-min+Space.s1) (~lines 436-470).
- `reveal(x, w)` (tab.slint:310) is only called from a Tab's `changed selected / x / width` (lines ~422-428) while `self.selected`, and from `flick changed width`. When `current` is set by the host (`pick-tab` from the All-lists menu) while the tab at that index is not instantiated/laid out, or `current` changes without `selected` changing on a laid-out tab, nothing reveals. Suspect: reveal runs with a stale x (tab not placed yet) or `current` set via `<=>` from the host never triggers reveal. Add a `changed current => reveal(...)` that uses the tab's real x/width (compute from tabs: sum of widths is not known in Slint, so reveal from the Tab's own `changed x`, and also on `changed current` via a `selected`-tab lookup, or a timer-free two-step: set a `reveal-pending` flag on `changed current` and honour it in the next Tab `changed x/width`).
- `can-right` / `can-left` (tab.slint:277-278) and the scroll buttons step flick.width*0.75.
- Existing test `a_list_picked_from_all_lists_has_its_tab_fully_inside_the_strip` (panel_logic.rs:3273) PASSES WITHOUT A FIX: it uses LONG_LISTS (144px tabs, window 320x560) and `ui.get_tabs_right()`. It does not reproduce because the audit's lists are short names (153..270 = 117px tab) with real accessible-bounds. Next step: build the audit's exact fixture (three lists "Getting started", "Snippets", "Customer replies", window as in the audit, probably the default panel width) in panel_logic.rs, measure `find(..."Customer replies", Tab)` bounding box vs the "Scroll left" button box, expect RED (no tab for it / under the buttons), then fix.
- Also test the Left-wrap case: focus first tab, press Left (step-past -> cycle-tab wraps to the last tab) and assert that tab's right end <= first scroll button x. Check `root.cycle-tab` in panel.slint and `controller/panel_ctl.rs` (the audit names it) for where wrap sets the current tab.

## Plan
1. Test first (red, measured boxes): pick-from-All-lists with the audit's three lists; Left-wrap from the first tab.
2. Fix in tab.slint (reveal on `changed current`, strip end = first scroll button), then check panel.slint `pick-tab`.
3. Targeted tests: `cargo test --locked -p snipdeck-ui --test panel_logic`, golden diffs if the tab strip changes. CARGO_BUILD_JOBS=1, cargo in the foreground (loops < 600 s), swap: fallocate 24G /tmp/swapf.
4. Independent Opus reviewer, PR into claude/compassionate-pascal-pod8ux with a filled `## Review`; tell the hub.
