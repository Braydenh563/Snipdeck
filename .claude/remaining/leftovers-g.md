# leftovers-g (styled text invisible: font fallback)
Branch claude/styles-font-fallback, base claude/compassionate-pascal-pod8ux.
## Done
- scripts/symbols_font.py --styles builds fonts/noto/SnipdeckStyles-Regular.ttf (742 code points, 107 KB; Noto Sans Math first)
- tests/styles_glyphs.rs coverage test (Plex or Styles font draws every style output; font holds nothing extra)
## Next
- register as fallback in the host (slint fontique_011 append_fallbacks) ; licence/notices/deny ; goldens ; PR
## Blocked
- Windows rendering unverified
