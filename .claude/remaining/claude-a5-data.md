# claude/a5-data remaining

## Done (committed)
- M2 purge order, M3 restore names the board + one Restore step, M4 clamp (order kept among restored boards) + permanent(), M5 wording with counts
- data 2 (rebuild dialog says another library), 3, 8, 9; perf 8; main 5 (disabled-reason); recent 5/6
- blind5 M9: empty board asks, focus back to the list, F6/Esc reaches the toast Undo, "Restored board" toast, window sized before show
- library 5 user guide; bindings 8 decision; i18n six locales; app, ui, portable, store tests green
- reviewer pass triaged (see PR)

## Next
- open PR into claude/compassionate-pascal-pod8ux, get CI 8/8, message the hub

## Notes for PR
- data 5 accepted (harmless since H1); items.json covered by item-count warning
- library 2 (M6), M1, library 4 left to other workers
- reviewer 1 (backup delete vs a concurrent rescan) and 2 (undo of a Restore nests all three at one time) accepted as cosmetic
