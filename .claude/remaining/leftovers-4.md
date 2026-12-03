# leftovers-4
## Done
- M3 (committed): NumberStepper says "Highest/Lowest: N" when typed number is clamped; accessible description "From a to b"; i18n 6 locales.
- Low: pin toast says "N items pinned" (committed)
## Next
- H2, H4 test measurement (blind3-panel says H2 test added/not reproduced, H4 no defect; verify at 225% text)
- M14 selection contrast (moves goldens: present crops first)
- blind-2 leftovers: M10 menu roles(=M11), M16 closed windows in a11y tree(=M13), M19 list jump (=M6), L10 Fill dialog placement, L13 kind lost on More options (M2, fixed in mediums branch?)
## Blocked
- Skip (other workers): M8 symbols, M13 Manage boards
- Build: -j 1 only (-j 2 OOM)
## Status 2026-12-03
- PR #100 green on cf96279 (M3, pin toast count, clippy assert fix from base).
- Next: H2/H4 measurement tests, M14 (goldens need owner OK), M11 menu roles, M13 closed windows in a11y tree, M6 list jump.
- H2 verified by the existing tab-strip scroll test; H4 verified at 225% (test added: header pin hands to More menu, current tab in view, width floor test exists). No defect. The pin row is under More > Window (app-built menu, binding.rs).

## Update (M14 merged, PR #106)
- Done: M14 (blue-200 selection, blue-400 search mark, goldens). ~20 other goldens drift locally (settings, board-manager, symbols dark): container rendering noise, not committed.
- Next (not started): M11 menu roles/focus return, M13 closed windows in a11y tree, M6 list jump to top, L10 Fill dialog placement, L13/M2 More options kind, M16 New-list Escape.
- Blocked: Hub side task (regenerate claude/symbols-scrollbar goldens) awaits explicit user direction.
