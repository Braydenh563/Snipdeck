# styles-ui (claude/styles-editor)

## Done
- Core plain/fancy_range (4949c54); merged base claude/compassionate-pascal-pod8ux.
- FindBar extracted to components/find-bar.slint (editors.slint uses it).
- snipdeck-app styles_editor.rs (selection styling, Undo, find/replace) + unit tests.
- SymbolsView Styles tab: multi-line field, toolbar (Undo/Find/Copy all/Paste all), FindBar; Panel wiring; Plain row; i18n x6.

## Next
- cargo check -p snipdeck-app --tests; run styles_editor tests; UI test in tests/symbols.rs; gate --changed; push; PR; bless goldens from CI artifact.
- Item 13 on claude/scroll-gutter-audit (separate PR).

## Blocked
- snipdeck-ui tests cannot run locally (OOM): CI only.
