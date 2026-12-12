# explorer-menu worker

Branch claude/explorer-menu, PR base claude/compassionate-pascal-pod8ux. Do not merge.

## Done
- handover kinds 3/4 + SaveBatch (platform), CLI flags
- portable explorer_menu.rs (verb table) and windows/explorer_menu.rs (registry)
- explorer_save.rs loader, controller explorer_save, Binding closure, apply_request branch
- Settings toggle explorer_menu (settings, binding, slint, help, tray words), startup sync, uninstall keys

- docs (SPEC, user guide, packaging, CHANGELOG, playtest 31-38), i18n 6 locales, shell crate + manifest written (never compiled)

## Next
- run the tests, fmt, clippy (also +1.99.1), doc
- cargo check --target x86_64-pc-windows-msvc for platform + shell; CODEMAP regen
- gate, one Sonnet low-effort review, PR with ## Review, message hub

## Blocked
- nothing
