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

- Session 2, after CI: the stepper's value Text is `accessible-role: none`, so the a11y lookup failed in shard 3.
  The unit is now `out property recent-days-unit` on `SettingsPage`, bound to the stepper; the test asserts
  "day" / "days" (87e40c4). PR #151 is open into `claude/compassionate-pascal-pod8ux`; the hub owns it from here.

## Next
1. Read CI on 87e40c4 (or the head after this note). Run on a5c8465: shard 1 green, shard 3 1699/1700 (only the
   stepper lookup, goldens passed with no drift), Windows check, scripts, gitleaks green, fmt/clippy/doc green.
   Shard 2 has not finished on any head yet (the push cancelled it).
2. If a test or golden fails: fix from the CI log; bless only intended copy changes. Update the PR body's
   "Checks" / "Not verified" once CI is green (they still say tests were not run).

## Blocked
- Local UI/app tests: the snipdeck-ui lib rustc is OOM-killed here at 1 job (13.8 GB, also with incremental off and
  debug 0); `swapon` is refused by the permission classifier. CI stands in.
- `cargo deny` is red repo-wide (RUSTSEC-2026-0649/0650, serde_json); another worker's PR bumps it. Not #151's.

## Still open (see fable-sweep.md "Findings not fixed")
Raw Windows error code in "Windows refused {} (Windows error {})" (kept: useful for support); Sensitive/sensitive
capitalisation; release-workflow items for the owner; report.rs "item(s)" (log only).

## Owner checks on Windows
- None: text only.
