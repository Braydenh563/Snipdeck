# fable-sweep (branch claude/fable-polish-sweep, PRs into claude/compassionate-pascal-pod8ux)

Whole-app polish, second Fable session (2026-12-07). Small PRs, each independently reviewed; the hub merges.

Setup: swap `fallocate -l 12G /tmp/swapf; chmod 600 /tmp/swapf; mkswap /tmp/swapf; swapon /tmp/swapf`. `CARGO_BUILD_JOBS=1`.
Cold build of the targeted UI tests took about 35 min here; run only the test files a change touches (`--test fill --test editors ...`), CI runs the suite.
1x goldens are in `crates/snipdeck-ui/tests/golden`; a contact sheet of three or four of them (PIL) is a cheap way to look at windows without a build.

## Done
- PR 1 (Fill preview edge, detail pane gap, "Tags…", Help notices row): goldens blessed (13, each diff checked: the nine Fill shots differ only in x 406-424, the preview's right edge), catalogue and code map regenerated, targeted tests green (18 test files), reviewed by a Sonnet reviewer (approve).

## In work
- PR 2 (branch `claude/fable-polish-sweep-2`, stacked on PR 1): Troubleshoot wording says "1 problem" / "1 sensitive item" (Rust Display, headless, `ui/doctor_texts.slint` plurals, six locales); Hover delay is enabled only for Hover / Hover and click, Leave delay only when the trigger is not Off (test `the_dock_delays_are_enabled_only_when_they_are_read`); 8 px more under the backups button row; new golden `settings-lower-light` (Typing to Support, which no golden showed). Goldens blessed (11 + 1 new), each diff measured: two Troubleshoot shots differ in the one sentence; five Settings shots in the two delay steppers plus the scrollbar thumb; four in the scrollbar thumb only (5 px, the page is 8 px taller).

## Findings not fixed (candidates)
- Caret: the 2 px text caret (`components/text_field.slint:168` `caret-w: Space.s0-5`) covers the left edge of the first letter (measured in symbols-characters-320-light: caret x 22-23, the "S" starts at x 23; in item-editor-text-tools-light "fn" reads as one glyph). 1 px would match Windows; changes every golden with a focused field (check each diff is a 1 px column).
- (fixed in PR 2) Settings: `tests/editors.rs:598` says "Tall enough for every section" but 2400 px ends in Privacy: no golden shows Backups and your data, Export, Import, Erase (`ui/settings.slint:1671-2112`). Not yet looked at.
- Item editor: the header bar holds only the Preview button (`ui/editors.slint`, ItemEditor ~696).
- Panel Cards: on hover the row actions squeeze the card's preview text to a narrow column ("A / gentl…" in panel-cards-light, card 2).
- `snipdeck-portable/src/report.rs:311-369`: "item(s)" in the English Display of import warnings; the UI wording (`import_texts.slint`) is already plural, so this is log text only. Left.

## Judged fine (looked at, no change)
- Previous session's list (Panel, Picker, Main, Settings top, Fill, dialogs, List editor, Board manager, Tag manager, Onboarding).
- This session at 1x: Panel Cards/Compact/dock preview, Symbols (emoji, styles, kaomoji, characters; the empty group strip is the fixture), palette, month grid, Troubleshoot, image/template/file editors, Settings "Opening the Panel" section.

## Owner checks on Windows
- None new from PR 1: layout and wording only, measured in the headless renderer.

## Blocked
- none
