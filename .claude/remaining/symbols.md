# symbols (blank cells in the Panel symbol grids)

Branch: symbols-glyphs (from claude/ecstatic-clarke-bvn5hs 24a5a9f).

## Done
- Root cause traced in the Slint 1.18.1 / parley 0.11 / fontique 0.11 source.
- Nine Unicode 17 characters dropped (CHAR_NO_FONT in scripts/symbols.py).
- Snipdeck Symbols font (scripts/symbols_font.py, Noto, OFL) + notices.
- blank_label() stand-ins; tests/glyphs.rs coverage test.
- Cells and preview use Fonts.symbols; stand-in box drawn for spaces.

## Next
- Run snipdeck-ui symbols tests, bless the new characters golden and any intended diffs.
- clippy on touched crates, final commit.

## Blocked
- Nothing. Windows rendering stays unverified until the owner runs it.
