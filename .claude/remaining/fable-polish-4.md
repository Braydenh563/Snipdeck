# fable-polish-4 (handover; branch `claude/fable-polish-sweep-4`, on base af7cab7)

Copy-only PR, committed and pushed but NOT yet built, tested, reviewed or opened as a PR.

## Done (in the branch)
- "1 day": three Recent strings take a plural on the day count (copies is always 10 or more, days is 1..30):
  `ui/settings.slint` (row "Keep what you copy in Recent"), `ui/onboarding.slint`, `ui/panel.slint` (Recent consent body).
  All six `.po` files carry both forms (es día, de Tag, fr "{} jour", pt-BR dia; ja, zh-Hans one form).
- Typographic quotes in the 28 msgids that still had straight ones (104 already curly): "Couldn’t …", "can’t be undone",
  “{}”, “Quotes”, etc. Touched `ui/{picker,panel,settings,toast_texts,board_manager,template_texts,import_texts,main_window,shortcut_texts}.slint`,
  msgids in all `.po`/`.pot` (translations untouched), `snipdeck-platform/src/startup_task.rs` (string + its test),
  doc comments in `snipdeck-app/src/toast.rs`, `controller/symbol_ctl.rs`, expected strings in
  `snipdeck-app/tests/settings_window.rs`, `snipdeck-ui/tests/{editors_logic,main_window_logic}.rs`, `docs/user-guide.md`.
- Item editor Text tools say "UPPERCASE" / "lowercase" like the Paste as menu (`ui/editors.slint:933`, SPEC, user guide).
- New test `the_recent_row_words_one_day_as_one` (`tests/editors_logic.rs`). Its first compile failed on a `///` inside
  `ui_tests!`; changed to `//`, not rerun.
- `scripts/i18n.py check --strict` passes; code map regenerated before the base merge.

## Next
1. `CARGO_BUILD_JOBS=1 cargo test -p snipdeck-ui --locked --test editors_logic --test main_window_logic --test i18n --test locale_fit --test wording_lint --test editors`
   then the full `-p snipdeck-ui` once (goldens: expect ’ glyph changes in toasts/dialogs, “ ” in the search help and
   backup toasts, UPPERCASE in the Text tools menu if captured; look at each diff, revert zero-diff rewrites by full path).
2. `cargo test -p snipdeck-platform --locked startup_task`; `-p snipdeck-app --locked --test settings_window`; grep app/ui tests
   for any remaining straight-quote expectation (`Couldn't`, `can't be undone`, `isn't a Ditto`).
3. `python3 scripts/codemap.py`, fmt, clippy (app, ui, platform), Sonnet reviewer, ready PR into
   `claude/compassionate-pascal-pod8ux` with "## Review".

## Still open (see fable-sweep.md "Findings not fixed")
Raw Windows error code in "Windows refused {} (Windows error {})" (kept: useful for support); Sensitive/sensitive
capitalisation; release-workflow items for the owner; report.rs "item(s)" (log only).

## Owner checks on Windows
- None: text only.
