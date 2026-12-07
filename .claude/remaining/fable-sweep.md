# fable-sweep (branch claude/fable-polish-sweep, PRs into claude/compassionate-pascal-pod8ux)

Polish by eye, window by window. HANDED OVER at the context limit; nothing is in a PR yet.

Setup: swap `fallocate -l 12G /tmp/swapf; chmod 600 /tmp/swapf; mkswap /tmp/swapf; swapon /tmp/swapf`.
2x shots: `SNIPDECK_SHOT_SCALE=2 SNIPDECK_SHOTS_DIR=<dir> CARGO_BUILD_JOBS=1 cargo test -p snipdeck-ui --locked --no-fail-fast -- --test-threads=4` (cold build ~35 min, run ~35 min; pixel tests fail at 2x, expected).
Do NOT `git stash` to try a test against the old code: any `.slint` change rebuilds snipdeck-ui (~8 min) and relinks ~85 test binaries.

## Done (committed on the branch, not gated, goldens NOT blessed)
- Fill form: the preview box ended 12 px right of the fields (outside the scroll gutter). `ui/template_fill.slint` (preview layout `padding-right: Space.s4 + fields-scroll.gutter`). Test `the_preview_ends_where_the_fields_end` (tests/fill.rs), passes.
- Main, detail pane: 44 px hole between the title and the preview card (designed 12; the Flickable's spare 32 px stretched the title). `ui/components/detail-pane.slint` (`alignment: start` on `content`). Test `the_detail_preview_sits_12_px_under_its_title` (tests/main_window.rs), passes. Viewed at 2x: correct.
- Main, bulk bar: button "Tag" -> "Tags…" (DESIGN Names table). `ui/main_window.slint` (two places: `tag-measure` and the Button); tests renamed in blind2_bulk_bar.rs, main_window.rs, main_window_logic.rs.
- Help > About: the "Symbols data" row had a title and nothing beside it; its credits are now part of the "Third-party notices" row help (two existing `@tr` strings joined). `ui/help.slint`.

## Next (in order)
1. Finish `cargo test -p snipdeck-ui --locked --no-fail-fast` (stopped at tests/panel_logic.rs; everything before it passed except the expected goldens below). Check that nothing fails on the now-unused msgid "Symbols data" (i18n.rs, locale_fit.rs) or on a "Symbols data" title list in settings/help tests.
2. View each diff in target/screenshot-diff, then bless (`UPDATE_GOLDEN=1`; owner auto-blesses, note it in the PR): fill-light, fill-dark, fill-errors-light, fill-long-light, fill-scale-light, fill-single-light, fill-calendar-light, fill-calendar-dark, fill-calendar-scale-light, help-about-light (and -dark), main-bulk-light, main-detail-light (check main-detail-empty-dark, main-scale-light).
3. `scripts/gate.sh --changed`, push, PR 1 "Fill + Main + Help" into claude/compassionate-pascal-pod8ux with a `## Review` from an independent ux-auditor (name its model). When CI is green, send the hub the PR number.
4. Continue the sweep (PR 2+), candidates below.

## Findings not fixed (candidates, by window)
- Settings: `tests/editors.rs:598` `settings_page_support_backups_data_and_privacy` says "Tall enough for every section" but 2400 px now ends in Privacy: no golden shows Backups and your data, Export, Import, Erase or the erase dialog (`ui/settings.slint:1671-2112`). Raise the height (try 4200) and view import/backup at 2x; this is the only part of the brief not yet looked at.
- Help > Troubleshoot copy: "found 1 problem(s)" (`ui/doctor_texts.slint:24`, `snipdeck-app/src/doctor.rs:326`, `headless.rs:62`) and "{} days ago" for 1 day (`doctor_texts.slint:27`). Needs `@tr` plural forms and six .po files.
- Item editor: the header bar holds only the Preview button (`ui/editors.slint`, ItemEditor ~line 696 on); consider moving Preview onto the Content label row.
- Search fields (Settings, Picker): the caret is drawn over the first letter of the placeholder / text at 2x (settings-search-support-light). Not measured.
- Settings: disabled selected segment is white on pale blue in light (`components/form.slint:380`, opacity 0.45). Judged acceptable: every disabled form control uses the same opacity.

## Judged fine (looked at, no change)
- Panel (light, dark, row hover, empty, app menu at 2x), Picker (light, dark), Main (list, tiles, search, empty Trash, sidebar, toolbar toggles: accent fill = toggle on per DESIGN), Settings top sections light/dark, Fill (errors, calendar), dialogs, List editor, Board manager, Tag manager, Onboarding (golden clips step 1 only because the test window is 560x540; the host sizes to `wanted-height`).
- Item editor footer order Cancel, Save, Move to Trash: decided (blind 4 H4), not remade.
- "Supporter dialog": none exists; support is the "Support Snipdeck" row (Settings > Support, Help > About), viewed, fine.
- Not yet viewed at 2x: dock handle and dock preview, Panel Cards/Compact, symbols, palette, month grid, image/file/template editors.

## Owner Windows checks
- None new: all four fixes are layout or wording, measured in the headless renderer. Drop-down and dock behaviour untouched.

## Blocked
- none
