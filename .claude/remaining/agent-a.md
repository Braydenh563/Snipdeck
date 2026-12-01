# agent-a remaining (blind test 2, accessibility: H8, M1, L12, M10, M17)

## Done (committed; NOT compiled or run, see Blocked)
- H8: Panel item list, Main list and Symbols grid hand the reader to a stand-in current row (`accessible-delegate-focus`); pinned strip delegates to the chip; Colours tab opens with focus in the hex field; sliders carry numeric values.
- M1: the tab row's value names the open page (Recent, Symbols, Colours).
- L12: placeholder help lines are text, the editor tag chip is no toggle.
- M10: combo box and Colours picker are expandable (state exposed); the popup list delegates to the highlighted option.
- M17: toggled icon button and selected segment are filled (accent), ring is for focus only; Theme row says "High contrast (from Windows)" and selects nothing.

## Next
- Compile (alone: stop other cargo first), run blind2_a11y and the affected suites (blind1_a11y, panel_logic, main_window_logic, symbol_nav, colours, settings goldens), fix failures.
- Golden crops for changed visuals go in `.claude/audit/blind2-a11y/` (do not bless).

## Blocked
- The snipdeck-ui lib compile is OOM-killed (rustc 13.8 GB, cgroup limit) with the current tree, even alone and with debug 0; baseline fitted. Run on a bigger machine or after B's bulk-bar loop warnings are fixed.
- B's tooltip.slint used `accessible-role: text` inside a Rectangle with a `text` property (fixed to AccessibleRole.text in the tree).
- M10 menus / has-popup: Slint 1.18.1 `AccessibleRole` has no menu, menu-item or has-popup.
- L12 "Commands (Ctrl+K)" tip over "Filter": needs a placement preference in `TipHost.show`; not done.
- L12 kind and tags in an item's name: tags need app-side data (`PanelRow` has none); kind would change exact-match tests.
- Welcome-step radio groups: B's onboarding.slint (M2).
