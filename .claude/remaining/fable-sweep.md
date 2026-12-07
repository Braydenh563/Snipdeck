# fable-sweep (branch claude/fable-polish-sweep, PRs into claude/compassionate-pascal-pod8ux)

Whole-app polish, second Fable session (2026-12-07). Small PRs, each independently reviewed; the hub merges.

Setup: swap `fallocate -l 12G /tmp/swapf; chmod 600 /tmp/swapf; mkswap /tmp/swapf; swapon /tmp/swapf`. `CARGO_BUILD_JOBS=1`.
Cold build of the targeted UI tests took about 35 min here; run only the test files a change touches (`--test fill --test editors ...`), CI runs the suite.
1x goldens are in `crates/snipdeck-ui/tests/golden`; a contact sheet of three or four of them (PIL) is a cheap way to look at windows without a build.

## Done
- PR 1 (Fill preview edge, detail pane gap, "Tags…", Help notices row): goldens blessed (13, each diff checked: the nine Fill shots differ only in x 406-424, the preview's right edge), catalogue and code map regenerated, targeted tests green (18 test files), reviewed by a Sonnet reviewer (approve).

## In work
- PR #147 (sweep 2, open): Troubleshoot plurals, dock delay enabled rules with reasons, backups row spacing, `settings-lower-light`. Sonnet review: approve.
- PR 3 (branch `claude/fable-polish-sweep-3`, on top of sweep 2), from a Sonnet copy audit and a Sonnet release audit:
  - Seven count strings are plural ("1 day", "1 item"): Trash and Recent empty states (`main_window.slint`, `panel.slint`), Trash header, `backup-shrunk`, `database-rebuilt` (two). Six locales (pt-BR "Biblioteca reconstruída" gender fixed on the way).
  - "panel"/"picker" in 17 strings are now "Panel"/"Picker" (onboarding, Settings shortcut names, Panel header tips, doctor); "Show or hide the Panel", "Open the Picker", "Open the item’s menu" each merged with their existing twin msgid.
  - Tray "Pause hotkeys" is "Pause shortcuts" like the Panel menu (also `snipdeck-platform/src/tray.rs` defaults, user guide, troubleshooting, SPEC, windows-test texts); "Clear a recorded shortcut"; tip says "in the Main window".
  - README, CHANGELOG, user guide: "about 650 kaomoji" (manifest has 653, they said 1,000). `snipdeck-ui/Cargo.toml` repository; `build.rs` comment no longer claims a UTF-8 code page.
  - To do: full `cargo test -p snipdeck-ui` (running), check and bless goldens (p -> P only), `cargo test -p snipdeck-platform tray`, `-p snipdeck-app` doctor + `--test panel_window`, clippy, reviewer, PR.

## Findings not fixed (candidates)
- Copy (audit, not done): "for the last {} copies or {} days" (settings.slint:1304, onboarding.slint:417, panel.slint:3631) has two counts in one string, so one plural form cannot fix "1 days"; needs a reword. "Windows refused {} (Windows error {})" shows a raw code (kept: it is what a user searches for). Straight apostrophes and quotes in about 25 strings (toast_texts, main_window 1126-1128, board_manager 356/358) where the rest use curly ones. "Sensitive"/"sensitive" mid-sentence is mixed. "UPPER CASE" (editors.slint:933) vs "UPPERCASE" (menu_texts:76). "Start-up" vs "Startup". `cli.rs:67` "(0 healthy, 1 problems, 2 not run)".
- Release (audit; workflow changes need the owner, none made):
  - `release.yml` "Pack the zip" copies all of `tools/launcher`: the zip ships `tests/*.log`, `selftest.ps1`, `build.ps1` and the two developer `.bat` commands.
  - The launcher pin (`tools/launcher/release-sha256.txt`) is a manual post-release step (`docs/packaging.md:18-30`); until it is committed `Snipdeck.bat update` asks or refuses.
  - `CHANGELOG.md:9` is `## [Unreleased] (1.0.0)`; only the dispatch route (`scripts/bump_version.py`) rolls it, so a plain tag push gives empty release notes.
  - `release.yml` does not require green CI on the sha.
  - The shipped README links `docs/…` and images that are not in the zip or the installer.
  - `snipdeck.manifest` assemblyIdentity version is hard-coded 1.0.0.0 (`bump_version.py` does not touch it); the Inno Setup exe has no CompanyName/Description/Copyright.
- Caret: the 2 px text caret covers the first pixel column of the first glyph; left (as in most editors; changing it rewrites most goldens).
- `snipdeck-portable/src/report.rs:311-369`: "item(s)" in log-only English.

## Judged fine (looked at, no change)
- Previous session's list (Panel, Picker, Main, Settings top, Fill, dialogs, List editor, Board manager, Tag manager, Onboarding).
- This session at 1x: Panel Cards/Compact/dock preview, Symbols (emoji, styles, kaomoji, characters; the empty group strip is the fixture), palette, month grid, Troubleshoot, image/template/file editors, Settings "Opening the Panel" section.

- Earlier decisions, not remade: Panel Cards narrow the preview while the hover actions show (PR #95); the item editor's slim header holds only Preview (owner, 2026-11-12).

## Owner checks on Windows
- None new from PR 1: layout and wording only, measured in the headless renderer.

## Blocked
- none
