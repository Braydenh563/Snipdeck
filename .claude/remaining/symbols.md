# symbols (blank cells in the Panel symbol grids)

Branch: symbols-glyphs (from claude/ecstatic-clarke-bvn5hs 24a5a9f).

## Done
- Root cause traced in the Slint 1.18.1 / parley 0.11 / fontique 0.11 source.

## Next
- Bundle "Snipdeck Symbols" (Noto subset, OFL) and use it in the symbol cells.
- Placeholder labels for blank-by-nature characters (spaces).
- Coverage test over the catalogue; drop what no font draws.
- Notices, fmt, clippy, goldens.

## Blocked
- Nothing. Windows rendering stays unverified until the owner runs it.
