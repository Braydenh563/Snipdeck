# fancy-text-ui (converter UI) - handover

Branch claude/fancy-text-ui, off claude/symbols-extras (#90). The mapping is done: `snipdeck_symbols::{FancyStyle, fancy}` (13 styles, 9 tests).

## Done (uncommitted-to-green; not yet built/gated)
- Tab 5 Styles: symbols_panel::build_styles, binding style rows (cell kind 4), styled_at + use_styled_text, slint tab/placeholder/row, 19 strings x 6 locales, UI tests+goldens added (goldens not yet generated/viewed).
- Blocked/next: build result, golden crops to .claude/audit/fancy-text-ui/, gate --changed, push, message hub.

## Findings (design)
- Grid cells are catalog indices (`symbols_panel.rs` `Cell.index`, `Grid.items`), so a synthetic "Styles" kind cannot reuse the grid without a catalog change. `kind_of` (symbols_panel.rs:21) and the kind tabs (`symbols.slint` l.~236, count: 5) number tabs 0..4.
- Option A (small): a new tab 5 "Styles" with its own list view in `symbols.slint`: the search field takes the text to restyle, 13 rows show `fancy(text, style)` with the style name; click pastes, Shift+click copies (same route as `cell-used` / `cell-copied`). Needs: tab count 6, host wiring in symbols_panel.rs / the Panel and Main window bindings, keyboard walk (symbol_nav) and `ux_fit` tests, a11y labels "Style, text".
- Option B: a strip above the grid in Characters. Rejected: the strip is already scrolling at 17 groups.
- Strings (6 locales, glossary): "Styles" (tab), "Type text to restyle" (placeholder), 13 style names (bold, italic, bold italic, script, bold script, fraktur, bold fraktur, double-struck, sans, monospace, circled, fullwidth, small caps).
- Tests first; goldens to .claude/audit/symbols-extras/, not blessed.

## Next
1. Tests: host logic (rows for text "Hello" = 13 rows, empty text = hint) in snipdeck-app; keyboard walk; ux_fit at 320 px.
2. Slint view + host wiring. 3. Locales. 4. PR with base claude/symbols-extras.
