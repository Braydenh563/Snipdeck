# leftovers-f (palette worker)
Branch claude/palette-copy-export (PR 1: copy/export), then PR 2 (shades + contrast grid).
## Done
- core: crates/snipdeck-colour/src/palette.rs (formats, gpl, txt, png, words, swatch_tip) + tests
- UI wiring: strip click/shift+click/hover tip/right-click, palette menu, row subtitle, translations (i18n check --strict ok)
- controller tests (controller/tests/palette.rs) pass; full `cargo test --workspace` passed except wording_lint + item_menu_parity, both fixed
- goldens: panel-palette-strip/menu light+dark (looked at)
- fast checks (fmt/clippy/doc) pass in gate.sh; branch pushed, base 45c7cad merged (hub: do NOT merge newer bases / restart gate unless GitHub shows a conflict)
## Next
- PR 1 open into claude/compassionate-pascal-pod8ux (reviewer fixes done, gate green); watch CI, message hub when green
- PR 2: shades of a colour + contrast grid (core fns+tests, UI, translations, goldens, reviewer)
- at end run `retro`
## Blocked
- none
