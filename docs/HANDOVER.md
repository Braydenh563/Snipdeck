## Morning summary

2026-12-22, for the owner. Usage 81 % of the week; the work stops at 82 %, as asked.

- **In the release branch:** groups 1, 2 and 4. All required checks and GitHub's Windows tests are green.
- **Not in it:** group 3, #277 and the picture formats. They wait for one answer: may tests with made-up keys be saved although the secret scanner refuses them?
- **Waiting in "KD Keys, typing and dock":** may it upload its work, may it install PowerShell? Its first-day backup fix and 30-step Windows check exist only there.
- **Not done:** the retest of R1 to R9 by a new tester; anything on a real Windows PC.
- **Next:** the two answers, then the Windows check, then PR #5, tag, release.

## Start here (written 2026-12-22, 23:50 UTC)

**The finish run is nearly over.** The release branch `claude/compassionate-pascal-pod8ux` (PR #5) holds everything up
to #279 and #287: all required checks and the tests on GitHub's Windows machine are green. Two things are not in it:

1. **Group 3** (#286): #263, #282, #284, #288, #289, #290, `claude/p12-focus-rest`, `claude/roam-c-unlock` and
   `claude/roam-a-drag`, joined with the release branch. The join is finished and **cannot be committed yet**:
   the secret scanner refuses commits that touch two older tests with made-up keys. The owner decides that; do not
   reword the keys or go round the scanner. The join exists only as an
   uncommitted worktree of the hub session, and as the patch file the owner was given (against 04ca1b60 of `claude/hub3-train-3`,
   which is committed there and not pushed). Tested on Linux in parts, not in one run: clippy, every test file, 0 failures at the end.
2. **#277** (R6, R9: Undo of an add; the paste stack after an Undo): green, waits for the same answer. After it the picture
   formats (`claude/p3-picture-formats`, 3c761395, no PR; its last data-loss fix has had no second review) and their six Windows steps.

Order after the owner's yes: group 3 into #286, 8/8 green, merge; then #277; then the picture formats.

- **Waiting on the owner:** the made-up keys; two questions in the session "KD Keys, typing and dock" (upload its
  30-step Windows check and first-day backup, install PowerShell); the Windows check itself; then PR #5, tag, release.
- **CodeQL on PR #5** shows 16 alerts, all in test code (made-up passwords, test text in messages): the owner dismisses them.
- What was left out on purpose: `docs/plans/after-1.0.md`. The retest list R1 to R9: `docs/reviews/blind-round-7/a-retest.md`.
- Hub rules: merge a worker PR only at 8/8 required checks green on its current head, clean, with its `## Review` read. Never merge PR #5, tag, release, force-push or delete branches. Goldens: auto bless, but the worker views every diff.
- Every PR conflicts on CHANGELOG, `docs/CODEMAP.md` and `.pot`: keep both sides, regenerate, and merge PRs one after the other.
- Cloud containers: `CARGO_BUILD_JOBS=1` and a 16 GB swapfile, or snipdeck-ui is OOM-killed. All tests take over two hours there: split them over two runs.
- Everything Windows-only since #208 is unverified until the owner runs `docs/windows-playtest.md`. Its opening says how
  many steps, how long, and which to do first.

**Since the last handover:** the owner's playtest fixes (rows in `docs/reviews/owner-playtest-2026-12-20.md`), the
2026-12-20 audits (`docs/reviews/`), the finish plan and the round 6 review (`docs/reviews/audit-round-6-compared.md`). Floating lists are not built and not in 1.0.

**Small items kept from the old work notes** (deleted 2026-12-22; recorded nowhere else):

- The portable zip's `README.md` links to `docs/...` files and pictures that the zip does not hold.
- The release workflows install `stable`, not a pinned Rust version (audit EXTRAS-14; owner call).
- No test drives the Panel's native key hook in `main.rs` or its activate retry timer.
- Windows checks from those notes are the appendix "More checks" in `docs/windows-playtest.md`.

## Earlier notes

**State: 1.0 feature-complete.** Every audit, blind-test and owner-queue item is merged into `claude/compassionate-pascal-pod8ux` (PR #5), or recorded below as a decision. What remains is owner-only: see "Owner-only release steps".

- **Hub run 2026-12-12/13:** merged #184-#208 into PR #5's branch, each at 8/8 CI green (checked by the hub on the PR's head) with a filled `## Review`. Owner requests: paste stack (Paste next, Back, Restart, real chord; #184 #185), security clarity (#186), live shortcuts taught (#187), Main scrollbar/splitter fixes (#188), Explorer right-click "Save contents to Snipdeck" / "Save path to Snipdeck" (#189, hardened #195), Styles fold and Format rows (#190), date format setting (#191), Trash boards/lists (#193), learnability hints (#194). Fable deep audit 5 (`.claude/audit/final5.md`, #196) and blind usability round 5 (`.claude/audit/blind5.md`, #198) were run and their findings fixed in #199-#208 (installer/packaging, data/backup, i18n, perf M25/M26, paste/clipboard, M24 kaomoji and icon names in six languages, keyboard focus and Tab stops).
- **Fable round 6** was asked for after 2026-12-13 (`docs/plans/fable-audit-round-6.md`). No further round unless the owner asks. For a rerun, model the prompts on the structure of `.claude/audit/final5.md` and `blind5.md`.
- **CI stable is Rust 1.100.0** (new lint `assert_is_empty`: no `assert!(x.is_empty())`). Settings builds its 9 sections on a 1 ms timer (#206): Settings tests must advance it (`mock_elapsed_time`), never force-build.
- **Left for a native speaker:** M24 kaomoji tags, icon names and categories in de/es/fr/ja/pt; 3,305 character names have no CLDR entry and stay English.
- **PR #5 is the 1.0.0 release.** The owner merges it into `main` after the Windows checks. Never merge, tag or release it unasked.
- **Last hub run (2026-12-07):** merged #134-#160 into PR #5's branch, each at 8/8 CI green with an independent review in the PR body. Goldens were blessed under the owner's standing "auto bless all goldens", and each diff was viewed.
- **Decisions this run** (also in `.claude/now.md` Decisions):
  - Symbols: the fancy-text converter (Styles tab) and the Characters groups ship in 1.0 (owner).
  - M19: a backup restore and the import preview name how many restored items also have a twin in the Trash ("…; 2 of them are also in the Trash"), plural-aware, in all locales (#160).
  - Tags "+": one New tag form with colour and parent, made as one undo step (#159).
  - Quick box: the template-hint row is not reserved. Reserving it costs a permanent ~27 px blank row (Kind row 426 to 399 px, measured), and the small shift when a hint appears was judged the lesser cost (#159 Review).
  - Picker colour chooser: no change, by design. The Picker is its own window, the chooser caps at 8 rows, and the colour menu has 7 formats, so it fits inside the window, which is one fixed height since 2026-12-20 (owner: the height changing with the results "is really trippy"; #158 Review).
  - Board name floor at 225 % text on the narrowest window: kept. A seven-letter name measures 155.25 of 157 px, and the L1 test allows 3 px and says why (#157 Review).
- **Hub run 2026-12-08:** merged #162-#176 and the colour-palette PRs: Panel above Main, hotkey-spam coalescing, Styles fallback font, separate fields and spacing, icons rendered straight to RGBA, Ctrl+Shift+R Recent, opaque popups, backup deletion wording, Help tooltips, View-all scroll, promo posters and video (`docs/promo/`); same rules (8/8 green, filled `## Review`).
- **Owner fixes 2026-12-08 (afternoon):** #181 paste into Chromium/Electron (VS Code, Chrome, Edge): every clipboard format is rendered at write time (delayed rendering bumped the clipboard sequence number, which Blink treats as a changed clipboard and drops the paste); old clipboard restored 500 ms after the key. #182 removed the StillPasting turn-away (a second use waits out the restore). #180 Panel blank until clicked / Trash rows half-drawn: a show repaints the whole window and the next frames (`repaint.rs`). #183 palettes: own colour strip and icon, hint, actions button, Help entry (a trashed palette still shows "List": `TrashEntry` has no palette flag). All Windows-unverified: `docs/windows-playtest.md` items 29+.
- **Owner's Windows check:** `docs/windows-playtest.md` (numbered steps, the ones that protect data first; some use a test library made with `--data-dir`). The owner prefers it to the scripted harness; send fixes per item number they report.
- **Known limitation:** copying text with images (for example from a web page or Word) saves the text plus its HTML/RTF only; the pictures are dropped.
- **Unverified until the owner runs it on Windows:** the wizard and checklist below, the X11/Windows window stacking, the 225 % window, Narrator on the Symbols kind row and the new Tags dialog, and the focus ring on a real display.
- **Not testable:** the "tour after Main" order lives in the binary's start-up path, which has no test.
- **Working style:** the owner tests on Windows and sends screenshots, wants short plain answers, and watches weekly usage. Record each new request verbatim in the `.claude/now.md` Inbox, then plan or fix it. Commits end with the session's Co-Authored-By and Claude-Session lines; never a model name in commits or code.
- **Build env:** `CARGO_BUILD_JOBS=1` (snipdeck-ui is OOM-killed at 2 jobs). A 16 GB swapfile helps cold builds (`fallocate -l 16G /swapfile; chmod 600 /swapfile; mkswap /swapfile; swapon /swapfile`). Prune `target/debug/deps` when the disk fills. CI runs on the newest stable Rust; recent new clippy lints were `needless_pass_by_value` and `assigning_clones`.
- **Goldens:** a text change in `.slint` moves goldens; bless them and list them in the PR's Review. When two PRs move the same goldens, the second to merge merges the base and re-blesses. The `Scripts` CI job fails on a stale `docs/CODEMAP.md` (`python3 scripts/codemap.py`) and on untranslated msgids (`scripts/i18n.py todo LOCALE`, then `apply`).
- **Hub pattern that worked:** one coordinator, up to 4 workers (one Opus at most), each with its own branch and PR into PR #5's branch. The hub merges at 8/8 green with a filled `## Review` and no open "needs a check before merge" item, then sends every worker the new base sha.
- **"Fable deep audit"**: reports are in `.claude/audit/` (`final5.md` is the latest audit; blind tests 1-5 are in `blind*.md`). Rerun it only when the owner names Fable for it.

# Snipdeck handover

Current state as of 2026-12-22, branch `claude/compassionate-pascal-pod8ux` (PR #5, still open). Older, long
session notes are in the git history of this file (`git log -p docs/HANDOVER.md`). Read this, then `docs/PLAN.md`,
`docs/SPEC.md` and `DESIGN.md`.

## What the app is

Snipdeck is a Windows-first sticky-note snippet deck written in Rust with Slint. A small Panel sits at the edge of
the screen and never takes focus from the app you are typing in; one click pastes an item there. The Picker
(`Ctrl+Shift+Space`) is a search box at the caret. The Main window holds boards, lists, tags, Pinned, Recent and
Trash. It is local-only: no account, server, telemetry or network port.

Everything is free. There is no paid tier, licence key or board limit (the Supporter tier and all licence code were
removed 2026-11-15). The optional "Support Snipdeck" link (Settings, Help > About, command palette) opens
`https://buymeacoffee.com/braydenh563` (`help_binding::SUPPORT_URL`) and unlocks nothing. Old settings and a stale
`licence.key` still load and are ignored. `docs/licensing.md` has the short current text.

Features that exist now (user-facing list in `README.md` and `docs/user-guide.md`):

- Panel with edge docking (drag to an edge, "Release to dock", tucks into a tab; open by hover or click), list
  tabs, pinned strip, quick add (`Ctrl+N`), drag to reorder, groups, bulk bar, and a pin button for keep-on-top
  (it has no keyboard chord).
- Colours tab: picker, saved and recent colours, eyedropper (Windows), formats, contrast, schemes.
- Six item kinds, templates with fields and date maths, paste as plain text, rich paste (HTML and RTF).
- Item editor with Preview (`Alt+P`), draft recovery, triggers and typing expansion (Windows).
- Command palette (`Ctrl+K` or `Ctrl+Shift+P`), sidebar collapse button in the sidebar header (`Ctrl+B`),
  tinted list icons, Settings > Privacy "Clear recent emoji and colours".
- Library views (`snipdeck_core::{Sort, ViewFilter}`): one Sort for every section (a list's in the library, `All items`,
  Pinned and each tag's in `Settings::section_sorts`), a toolbar Filter (several tags any/all, untagged, kind, has trigger,
  sensitive; chips under the toolbar) that the Picker's Pinned scope also uses, group headers kept under any sort,
  group delete (at once, with Undo) and "Move group to list", tag colours with Merge on a rename clash, board accent and icon,
  and Trash search. Store schema V12 to V15 and archive format 1.3 carry them (`docs/format.md`). Group colour is built (Main window dot,
  menu row, dialog and the palette's "Group colour…"). Nested tags are built (`Tag.parent`, `TagTree` in core, V14, portable `parent`,
  sidebar tree, Tag manager "Nest under" dialog, undoable nest/merge/delete). Nested GROUPS are built (V15 `item_groups.parent`, `MAX_GROUP_DEPTH` 3, `GroupTree` in core, store `reparent_group`/`restore_group`, portable `parent`, shared `GroupWalk` in `snipdeck-app/src/group_walk.rs`, Main window indent, "Nest under…" in the header menu and the palette, subtree-aware ungroup/delete/move, one undo step each; see SPEC Groups). The Panel lists nested groups flat (headers and fold work, no indent yet); Ctrl+G on rows from several groups still makes a top-level group.
- Recent copies, with a first-run question; nothing is kept until the owner of the PC says yes.
- Master password with optional Windows Hello unlock; Sensitive items encrypted on disk.
- Import from `.snipdeck`, Ditto, CopyQ, Espanso, Beeftext, TextExpander, PhraseExpress, Windows clipboard
  history and folders of text files; export and daily backups.
- Seven languages (en, es, de, fr, pt-BR, ja, zh-Hans); catalogues are checked by `scripts/i18n.py`.

Image editing (crop, rotate, resize, redact) was cut for good (owner, 2026-11-12). Not built yet (SPEC 5.4,
library audit 29 and 30): decoding JPEG/WebP/GIF/BMP to a stored PNG, and Replace on an existing Image or File
item. Reason: each needs an image pipeline with new crates, or its own flow, and was outside the time boxes of the
audit fixes. Built since: find/replace, whole-text changes, the monospace switch and line numbers for text of 16 KB
or less (the editor's Text tools row; `snipdeck_core::text_tools` holds the logic).

## Crate map

| Crate | Role |
|---|---|
| `snipdeck-core` | Domain types and pure logic (boards, items, template engine, fuzzy search). No I/O. |
| `snipdeck-store` | SQLite, migrations, FTS5, content-addressed blobs, trash, encryption of sensitive items. |
| `snipdeck-portable` | `.snipdeck` export and import, importers, daily backups. |
| `snipdeck-colour` | Colour maths: formats, OKLCH, schemes, WCAG contrast. No UI. |
| `snipdeck-symbols` | Emoji, kaomoji and icon catalogue, search, recents. No UI. |
| `snipdeck-platform` | OS layer: clipboard, hotkeys, Target tracking, paste injection, tray, DPAPI, Hello. Windows backend behind `cfg(windows)`; fakes for tests. |
| `snipdeck-ui` | Slint design tokens, components, windows (`ui/*.slint`), headless screenshot tests and goldens. |
| `snipdeck-app` | Use cases, view-models, controller and bindings, settings, the binary. |

Other folders: `tools/launcher` (`Snipdeck.bat` and the PowerShell launcher), `tools/windows-test` (Windows test
wizard), `scripts/` (gate, codemap, i18n, readme shots, version bump), `docs/` (guides, ADRs, reviews).
Find code by grepping `docs/CODEMAP.md` (regenerate with `python3 scripts/codemap.py`), then read line ranges.

## Build, test, gate

Run on Linux; the Windows backend only compiles there as stubs. Use a separate target dir when disk is tight:

```
export CARGO_TARGET_DIR=/tmp/target-panel CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0
scripts/orient.sh                # start of a session
scripts/gate.sh --staged         # before every commit (fmt, clippy -D warnings, rustdoc -D warnings, third-party notices)
scripts/gate.sh --changed        # routine run: plus the tests of changed crates
scripts/gate.sh --full           # once at the end: cargo test --workspace --locked
```

CI (`.github/workflows/ci.yml`) runs the same on the newest stable Rust, plus `cargo deny check` and a Windows
`cargo check`. Run only one cargo process at a time on the shared machine.

Screenshots (README, user guide, Store) come from the UI golden tests:

```
SNIPDECK_SHOT_SCALE=2 SNIPDECK_SHOTS_DIR=/tmp/shots cargo test -p snipdeck-ui --no-fail-fast -- --test-threads=4
python3 scripts/readme_shots.py /tmp/shots     # needs pillow and pyoxipng; writes docs/images/ and docs/images/store/
```

Goldens (`crates/snipdeck-ui/tests/`) are compared by `testing.rs`; tests use an injected clock, never the real one.

## Verified on Linux only versus needs Windows

Verified here: core, store, portable, colour and symbols logic; the controller with fakes; every Slint window
rendered headless (software renderer, golden PNGs, accessibility tree); importers; i18n completeness; clippy and
docs.

Not verified until the owner runs it on Windows (`Test Snipdeck on Windows.bat`, `tools/windows-test/run-tests.ps1`,
quick check in `tools/windows-test/tests/quick-check.json`):

- Focus-safe paste into real apps, clipboard restore, delayed rendering, `Alt`+click menu-bar side effect.
- Panel docking at real screen edges and the taskbar, DPI changes, multi-monitor, render flicker.
- Eyedropper (screen freeze, HDR), typing triggers and suggest, Recent clipboard listener, tray menu.
- DPAPI key provider, Windows Hello (wizard steps 71-77, not playtest step numbers), autostart, file dialogs, accent colour read.
- Narrator on groups, IME and CJK input (S2 spike was inconclusive: no IME installed).
- Launcher `selftest`, `Snipdeck.bat` on a clean PC, the installer and the Store MSIX.
- Native-speaker review of the six non-English locales (`docs/reviews/translation-review.md`).

A claim about how a UI looks needs a measurement from a running app; say what was not verified.

### Dropdown windows (Windows only, unverified on Windows)

Every `SelectField` list (21 fields in 6 windows) opens in its own borderless top-level window (`dropdown_window.rs`, `ui/dropdown_window.slint`, the `DropdownBridge` global), because Slint 1.18.1 draws a `PopupWindow` inside its window. `cfg!(windows)` only: Linux and the goldens keep the in-window list. Checks: `tools/windows-test/README.md` ("Drop-down lists"). Spike write-up: `.claude/remaining/spike-dropdown.md`.

### Known limits (upstream, Slint 1.18.1 / AccessKit 0.24)

- Menus (the Panel's More, New and list switcher; the Main window's Sort, Filter and Tag) are overlays inside their window: they flip, shift and scroll to fit, and cannot leave it. Only the `SelectField` lists are in their own window. Menus that may leave the window (owner request) are a larger second step (submenus, icons, shortcuts, keyboard), after the owner has checked the `SelectField` windows on Windows.
- H5 (blind test 3): a screen reader lands on a list but not on its current row. `accessible-delegate-focus` indexes the instantiated accessible rows of a virtualised `ListView`, and the first instantiated row's model index cannot be read in `.slint`. A conditional-row workaround (only the current row is accessible) is plausible and unproven (`.claude/remaining/spike-dropdown.md`, Goal 2). The drop-down list's rows are not virtualised, so it delegates focus to the highlighted row, but Narrator on Windows is unverified.
- A drop-down list's combobox and its list are two windows: Slint 1.18.1 has no `controls` relation, so a reader may not tie them together.

- No dialog role: Slint's `AccessibleRole` has no dialog or alert-dialog value, and every window maps to AccessKit
  `Role::Window` (an AT-SPI `frame`, a UIA `Window`). The editors, managers and the Welcome tour are announced as
  windows, not dialogs, and nothing sets AccessKit's modal state (blind test 1, L9).
- A closed window keeps its accessibility tree: `hide()` keeps the winit window and its AccessKit adapter (the call
  that drops them, `WinitWindowAdapter::suspend`, is crate-private). Snipdeck drops its short-lived dialogs on close
  instead (`closed_window.rs`, M16). Blind test 2 added the template fill form (made again on the next open) and a Main
  window made only to host the Panel's list editor (released when the editor closes, if the user never opened it); the
  Panel, a Main the user opened, the Quick box, the picker and toasts stay hidden.
- `AccessibleRole` has no tooltip value either: a tooltip is a `Text` node, announced through a live region only when
  the help popup was opened by click or key (blind test 2, M11). Sections below the fold of Settings are in Slint's
  accessibility tree (tests find their controls); Narrator not listing them is unverified and likely a UIA/AccessKit
  matter that cannot be checked on Linux.
- A `TextInput`'s single or multi line is read from the cached `single-line` value (`get_internal()`, no binding
  run); `TextField` keeps it evaluated with a `changed single-line` tracker (L9).
- An instance of a component whose root sets `accessible-role: none` still becomes an accessible node (the compiler
  only skips an element whose own binding is `none`), with role None, which AT-SPI shows as an unnamed `unknown`.
  Put `none` on the inner element or on the instance, never on a component root (`Icon` wraps its `Image`, L9).

## Owner-only release steps

Agents cannot do these (accounts, secrets, signing, Windows, merging). Do not merge PR #5, tag, or run
`release.yml` without the owner.

1. Windows checks: `docs/windows-playtest.md`, then the wizard above and a re-test of the 2026-10-21 findings T1-T13
   (`docs/reviews/owner-test-2026-10-21.md`, `.claude/inbox-archive.md`).
2. Review and merge PR #5 into `main`; wait for CI green on `main`.
3. Release workflow: Actions > Release > Run workflow on `main`, version without the `v` (for example `1.0.0`).
   It runs `scripts/bump_version.py` (renames `## [Unreleased]` in `CHANGELOG.md` to the version and date), commits,
   tags and publishes the Release with the installer, the portable zip, `.sha256` files and attestations
   (`docs/packaging.md`). Put the first release's SHA-256 in `tools/launcher/release-sha256.txt`.
4. Delete the repository secret `SNIPDECK_LICENCE_PUBLIC_KEY` (no longer used). Agents may not edit workflows
   (a hook blocks it), so copy `THIRD_PARTY_NOTICES` and clean any remaining licence mentions in
   `release.yml` and `release-build.yml` by hand.
5. Microsoft Store: Partner Center account, name, listing, IARC rating, privacy URL (`docs/store-submission.md`);
   upload the MSIX workflow artifact.
6. Signing and certification: `docs/packaging.md` checks (MakeAppx, test-signed install, WACK `appcert.exe`),
   apply to SignPath, then check SmartScreen behaviour.
7. Repository hygiene before going public: `docs/going-public.md` (CodeQL test-password alerts, secret-scanning
   alert "Used in tests", commit author emails).
8. Fix the `CHANGELOG.md` date at the real release. The installer is not code-signed until step 6 is done, so the
   README note about SmartScreen stays until then.

## Working rules

See `CLAUDE.md` (lean workflow): batch tool calls, tests first, never weaken a test, independent review of risky
or UI changes, no model ids in docs, commit trailers as in recent commits, never commit `spikes-results/`.
`.claude/now.md` holds the Inbox and Decisions; per-agent progress is in `.claude/remaining/`.
