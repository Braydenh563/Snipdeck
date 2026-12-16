# leftovers-g (styled text invisible: font fallback)
Branch claude/styles-font-fallback, base claude/compassionate-pascal-pod8ux (merged 746f579, #166).
## Done
- scripts/symbols_font.py --styles builds fonts/noto/SnipdeckStyles-Regular.ttf (837 code points, 109,704 bytes; Noto Sans Math first)
- tests/styles_glyphs.rs coverage tests; fallback registered (fonts::register_styles_fallback); Styles goldens re-blessed; licence/notices/DESIGN done
- Opus reviewer findings addressed
## Next
- gate.sh --changed green after base merge, push, PR into base (not main), subscribe, message hub
## Blocked
- Windows rendering unverified (owner must run)
- swap resets on container restart: swapon /swapfile
