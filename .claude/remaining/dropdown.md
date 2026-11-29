# dropdown agent: remaining work

## Done
- components/dropdown.slint: `Dropdown` global (gap 4px, flip up, clamp, max-h); fed the window size by `TipLayer`.
- SelectField is a PopupWindow floating list (no layout space), flips up.
- Main window: Filter, Sort, bulk-bar Move/Tag (chooser) placed with Dropdown from the trigger rect.
- Panel: board menu, new menu, kebab menu anchored to their trigger.
- Item editor tag list is a popup over the form.

## Next
- Run full `cargo test -p snipdeck-ui --no-fail-fast`, view diffs in target/screenshot-diff, bless intended ones.
- Golden of an open dropdown overlapping content.
- fmt, clippy, doc.

## Blocked / not done
- Cargo paused by hub (shared-memory OOM); retry with CARGO_BUILD_JOBS=1 after the pause. Last full compile that finished (SelectField change only) had 9 editors_logic failures that tests the popup rows/keys; newer main_window/panel/editors edits have never compiled.
- Picker colour chooser still grows the window content (menu-top + menu-h); pointer-anchored context menus keep their own placement.
- Step 2 (windows leaving the app bounds): Slint 1.18.1 draws popups inside the parent window.
