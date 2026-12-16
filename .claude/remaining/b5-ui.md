# b5-ui remaining work

## Done (PR 1, #203, CI 8/8 at 0d3b34c)
H1, H2, M1 (Esc returns to opener), M3 (Tab stops), M14 (not reproducible, guard test), M15, M16, M17.

## Next (PR 2, branch after #203 merges)
blind5: M2, M4, M5, M6, M7, M8, M10, M12, M13, M1 rest (More > Help / Window open in place submenu model), lows L1-L17.
panel5.md, ux5.md, main5.md: every low and info item except main 5/7.
final5: UI/keyboard/a11y lows. Ask hub about the stack bar second row at large text (final5 M14) before taking it (paste worker overlap).
M3 rest (optional): put the Recent/Symbols/Colours lead tabs inside the tab-list element so the focus label is the tab, not "Lists".
Excluded: M9, M11, M18, M26, main 5/7, other workers' items.

## Notes
- Build needs swap: `swapon /swapfile` (16 GB) or snipdeck-ui is OOM-killed. Full UI rebuild ~8 min; clippy of the workspace ~30 min.
- A merge can leave conflicts in test files: never `git add -A` before grepping for `<<<<<<<`.
- Run `python3 scripts/codemap.py` last, after every base merge.
