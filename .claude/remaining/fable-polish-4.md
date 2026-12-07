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

- Session 2: "Recent: days kept" stepper unit is a plural ("1 day"; `ui/settings.slint`, 6 `.po`, `.pot`), asserted in
  `the_recent_row_words_one_day_as_one`; remaining straight apostrophes in quoted-string doc comments curled.
- Ran here: fmt, `i18n.py check --strict`, `scripts/checks.sh`, code map (fresh), `snipdeck-platform` startup_task tests
  + clippy; the Slint compile (build.rs) accepted the new plurals. Sonnet review: approve, nits only.

## Next
1. The snipdeck-ui lib rustc is OOM-killed here at 1 job (13.8 GB, also with incremental off and debug 0) and
   `swapon` is refused by the permission classifier, so NO UI or app test ran locally. CI stands in (hub agreed).
2. If CI fails or goldens drift: fix from the CI logs/artifacts; bless only intended copy changes
   (’ glyphs in toasts/dialogs, “ ” in search help, UPPERCASE in the Text tools menu). The new test's stepper
   line assumes the value Text is in the accessibility tree as `AccessibleRole::Text` "1 day"; if CI says it is
   not found, assert another way, do not drop it.
3. Not a bug (checked): doctor "… {} days ago" shows only past 3 days (`STALE_BACKUP_DAYS`).

## Still open (see fable-sweep.md "Findings not fixed")
Raw Windows error code in "Windows refused {} (Windows error {})" (kept: useful for support); Sensitive/sensitive
capitalisation; release-workflow items for the owner; report.rs "item(s)" (log only).

## Owner checks on Windows
- None: text only.
