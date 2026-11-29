# Extras audit 3 (snapshot 9168f077)

## Scope and method (files read, what was not verified)

Read-only audit of the snapshot of `origin/claude/compassionate-pascal-pod8ux` at 9168f077. Nothing was built, no cargo was run, nothing was run on Windows and no UI was rendered. Open branches were compared with `git show` / `git diff` only.

Read in full or in the relevant ranges: `.github/workflows/{ci,release,release-build,audit,secrets}.yml`, `.github/dependabot.yml`, `scripts/{checks.sh,gate.sh,i18n.py,codemap.py,halfbuilt.py}`, `Cargo.toml`, `deny.toml`, `rust-toolchain.toml`, `THIRD_PARTY_NOTICES.md`, `README.md`, `CHANGELOG.md`, `docs/user-guide.md` (portable, hotkeys), `site/index.html`, `site/README.txt`, `Snipdeck.bat`, `tools/launcher/{core.ps1,release.ps1}`, `crates/snipdeck-app/src/{headless.rs,paths.rs,language.rs,crash.rs,log.rs,notices.rs,help_binding.rs}` and the start-up and tray parts of `main.rs`, `crates/snipdeck-platform/src/windows/exception.rs`, `crates/snipdeck-store/src/store.rs` (open paths), `crates/snipdeck-ui/ui/{toast_texts,help,settings}.slint` (the strings named below), all six `.po` files and the `.pot` (by script: completeness, placeholders, edge spaces; by eye: only the strings named below).

Ran in the snapshot (Python only): `scripts/i18n.py check --strict` (rc 0), the other steps of `scripts/checks.sh` (all pass except codemap), `codemap.build()` and a diff against `docs/CODEMAP.md`.

Not verified or not read in depth: anything Windows-only (launcher behaviour, console flash, SEH filter, installer); `tools/windows-test/*`, `spikes/*`, `tools/launcher/{build,data,selftest}.ps1`, the `[Code]` section of `packaging/inno`, `design/`, `scripts/{installer_check,symbols*,readme_shots,make_logo}.py`; onboarding (`onboarding_binding.rs`, `tour.rs`, `tips.rs`, `onboarding.slint`) was skimmed only; translation meaning was not judged beyond the strings listed.

Open branches checked for every finding: dropdowns (#37), template-help (#34), boards-manage (#36), boards-drag, ci-split (#38), edge-polish. `edge-polish` (96711a67) has no merge base with the snapshot and holds an older tree without these fixes, so it changes nothing below. `perf-lag` and `symbols-math-runes` are not on the remote and could not be checked.

## Earlier findings: status

| Earlier finding | Status | Evidence |
|---|---|---|
| EXTRAS-1 language applied too late at start-up | fixed | `crates/snipdeck-app/src/language.rs`, `main.rs:327`, `crates/snipdeck-app/tests/language.rs` |
| EXTRAS-2 script checks and Windows tests not in CI | partly open | `scripts/checks.sh` exists and `gate.sh` calls it; no CI job runs it and the Windows job still omits `-p snipdeck-platform`. See finding 3 |
| EXTRAS-3 licence notices missing from shipped builds | (a)(b) fixed, (c) open | `notices.rs` embeds LICENSE and THIRD_PARTY_NOTICES (OFL text present); `release.yml:278` and `release-build.yml:52` still copy with `-ErrorAction SilentlyContinue`. See finding 13 |
| EXTRAS-4 untranslated Rust-side strings | fixed | DoctorTexts, NameTexts, StarterTexts globals; only the start-up failure reason stays English, by design |
| EXTRAS-5 / EXTRAS-10 glossary and placeholder checks | fixed, residue | `scripts/glossary.json`, `scripts/i18n.py` placeholder rule. Residue: findings 5 and 6 |
| EXTRAS-6 warnings lost on a GUI build | fixed, residue | `log.rs`; four `eprintln!` sites remain. See finding 10 |
| EXTRAS-7 crash reports without symbols | partly open | line tables kept, SEH filter added; the PDB is not kept by any workflow. See findings 8 and 12 |
| EXTRAS-8 `--check-db` created or altered a library | fixed, caused a regression | `Store::open_read_only`, `peek_settings`; the release smoke test now fails. See finding 1 |
| EXTRAS-9 half-built features, build date | mostly fixed | `scripts/halfbuilt.py` in `checks.sh`; `SOURCE_DATE_EPOCH` is never set (finding 13); test-only callers are recent3 #17 |
| EXTRAS-11 CLI gaps | fixed | `--version`, `--backup`, message box for bad arguments, usage text says `snipdeck` |
| EXTRAS-12 portable mode, trash days, live language | fixed, caused a regression | `paths.rs:38-48`, `settings.rs:867`, `settings_binding.rs:2311-2321`; the launcher does not know the portable marker. See findings 2 and 7 |
| EXTRAS-13 notices as .txt, site Pages claim | partly open | notices .txt fixed; `site/README.txt` still describes a Pages workflow that does not exist. See finding 9 |
| EXTRAS-14 version resource, toolchain pin | partly open | `build.rs:71-73` CompanyName and LegalCopyright fixed; floating `stable` toolchain is platform #4 |
| EXTRAS-15 long translations overflow | fixed | `crates/snipdeck-app/tests/locale_fit.rs` |
| final #3 / final2 #8 docs drift | still open | `docs/SPEC.md:63`, `docs/HANDOVER.md:45`; reported as recent3 #18, not repeated here |

## New and still-open findings, most severe first

### 1. high: every release run fails its smoke test, after the release is already public

`.github/workflows/release.yml:217-223`, `.github/workflows/release.yml:255-261`, `crates/snipdeck-app/src/headless.rs:41-55`, `crates/snipdeck-store/src/store.rs:266-274`

- **Scenario:** The owner runs the Release workflow. `windows-build` builds the exe and runs `snipdeck.exe --check-db --data-dir <new empty folder under RUNNER_TEMP>`, and throws when the exit code is not 0. Since the EXTRAS-8 fix, `--check-db` opens the store read-only and a folder with no library is an error. The step fails, so no portable zip, installer or MSIX is attached. The same check is repeated for the installed exe at `:255-261`.
- **Evidence:** `headless.rs:41-45` calls `Store::open_read_only`; `store.rs:266-274` returns `Error::Invalid("no library in ...")` when the database file is missing; the headless test `a_folder_with_no_library_is_not_a_healthy_library_and_is_not_created` (`headless.rs:250-258`) asserts exactly this and exit code 2. The workflow creates the folder fresh and never creates a library in it.
- **Why tests miss it:** The workflow only runs on a manual release; no test executes the YAML, and the Rust test pins the new behaviour that the workflow contradicts.
- **Fix direction:** Make the smoke test create a library first (for example a headless `--backup` or a first run that initialises the folder, then `--check-db`), or check `--version` plus `--check-db` and accept the "no library" exit code as the pass condition for an empty folder.
- **Open branches:** No open branch touches `release.yml` or `headless.rs`. Still open on all.
- **Verified by:** Reading both sides. Not run (Windows runner).

### 2. high: in portable mode the launcher's update, reinstall and uninstall delete the library

`tools/launcher/release.ps1:334-371`, `tools/launcher/core.ps1:20-29`, `tools/launcher/core.ps1:201-245`, `crates/snipdeck-app/src/paths.rs:38-48`, `docs/user-guide.md:584-587`

- **Scenario:** The user follows the user guide and puts an empty file named `portable` beside `snipdeck.exe` in the launcher-managed `app` folder. The library now lives in `app\data`. Later they run `Snipdeck.bat update` (or reinstall, or uninstall). `Install-PortableApp` renames `app` to `app.old`, moves the new build in and removes `app.old` with `rmdir /s /q`. The library, settings and the marker are gone. The launcher told them "Your library and settings (...) are kept", naming `%LOCALAPPDATA%\Snipdeck`.
- **Evidence:** `paths.rs:38-48`: `PORTABLE_MARKER = "portable"`, data folder is `exe_dir/data`; `main.rs:1225-1236` uses it. `core.ps1:20-29`: `Get-DataDir` is always `%LOCALAPPDATA%\Snipdeck`; there is no mention of the marker anywhere under `tools/launcher`. `release.ps1:334-371` swaps and deletes the old app folder; `release.ps1:454-500` prints the "are kept" lines. The launcher's backup, restore and doctor commands use the same wrong folder, so a backup taken before the update does not contain the portable library either.
- **Why tests miss it:** `selftest.ps1` and the Rust tests each cover one side; nothing exercises the launcher against an app folder with the marker. Portable mode was added after the launcher.
- **Fix direction:** Teach `Get-DataDir` the marker (if `app\portable` exists, the data folder is `app\data`), and make the swap carry `portable` and `data` over to the new app folder before removing the old one. Refuse to delete an app folder that still holds a `data` folder.
- **Open branches:** None touches `tools/launcher` or `paths.rs`. Still open on all.
- **Verified by:** Reading. Not run on Windows.

### 3. medium: no CI job runs `scripts/checks.sh`, and the Windows platform tests run nowhere

`.github/workflows/ci.yml`, `scripts/checks.sh:3`, `scripts/gate.sh:94-95`, `docs/CODEMAP.md`

- **Scenario:** A push changes a `.po` file, a script or adds a source file. The i18n, notices, half-built, palette, codemap and script tests only run if the author runs `scripts/gate.sh` locally. CI stays green either way. This has already happened: `docs/CODEMAP.md` is stale at the snapshot head.
- **Evidence:** `checks.sh:3` and `gate.sh:94-95` both say CI has a "scripts" job that runs this file; `ci.yml` has only `linux` and `windows-check`, and no workflow mentions `checks.sh`. In the snapshot `checks.sh` ends with "checks failed: codemap"; a fresh `codemap.build()` differs from the committed map in 795 lines (the snapshot holds exactly the 1302 tracked files, so this is not an artefact of the archive). The Windows job runs `cargo test -p snipdeck-core -p snipdeck-store -p snipdeck-portable`, so the 40 `#[test]` functions under `crates/snipdeck-platform/src/windows/` are compiled by clippy but never executed.
- **Why tests miss it:** These are the tests; they are not wired in.
- **Fix direction:** Add a short Linux job that runs `bash scripts/checks.sh`, and add `-p snipdeck-platform` to the Windows test step (or remove the false comments if the choice is local-only).
- **Open branches:** ci-split (#38) regenerates `docs/CODEMAP.md` (its `codemap --check` passes) and splits lint from test, but adds no scripts job and keeps the same Windows test list. Its new rule that CI is the check for script, YAML and docs diffs makes the gap wider. Still open on all other branches.
- **Verified by:** Ran `checks.sh` and the codemap diff in the snapshot and in an archive of ci-split; read both `ci.yml` versions.

### 4. medium: the GitHub release and tag are published before anything is built

`.github/workflows/release.yml` (`github-release` job, before `windows-build`), `tools/launcher/release.ps1:21-47`, `tools/launcher/release.ps1:256-260`

- **Scenario:** The release job creates a public, non-draft release and tag, then the Windows build starts. For the length of the build, and for good when the build fails (which finding 1 makes certain today), "latest" is a release with no assets. A user running `Snipdeck.bat install` or `update` in that window gets "the latest release has no portable zip", and the version number is spent.
- **Evidence:** Job order in `release.yml`: resolve-version, bump, github-release, msix-assets, windows-build, windows-publish. The release action is not called with `draft: true`. The launcher reads `releases/latest` and fails when no zip asset is found.
- **Why tests miss it:** Workflow ordering is not tested.
- **Fix direction:** Create the release as a draft, upload assets, then publish as the last step; or build first and create the release only on success.
- **Open branches:** None touches `release.yml`. Still open on all.
- **Verified by:** Reading.

### 5. low: the Japanese "Saved ... N of M" toast has the two counts reversed, and the tooling cannot allow a reorder

`crates/snipdeck-ui/lang/ja/LC_MESSAGES/snipdeck-ui.po:3233-3234`, `crates/snipdeck-ui/ui/toast_texts.slint:445-446`, `scripts/i18n.py:212`, `scripts/i18n.py:293`

- **Scenario:** A Japanese user exports 40 of 50 items. The toast reads as "50 out of 40".
- **Evidence:** Source: `"Saved {}: {} of {} items. ..."` with arguments file, written, total. The ja msgstr is `"{} を保存しました： {} 件中 {} 件。"`; in Japanese "A 件中 B 件" means B out of A, so written and total are swapped. The placeholders are unnumbered, so the translator cannot reorder them, and `i18n.py` compares the sorted placeholder lists, so `{1}`/`{2}` would be rejected. 109 catalog strings carry two or more `{}`.
- **Why tests miss it:** The catalog check counts placeholders; it cannot judge order or meaning.
- **Fix direction:** Reword the ja string so the order holds (for example "全 {total} 件" cannot be done unnumbered, so restructure: "{} を保存しました： {} 件（全 {} 件中）"). Longer term, number the placeholders in multi-argument strings and let the check accept a permutation.
- **Open branches:** None touches this string. Still open on all.
- **Verified by:** Reading the catalog; other five locales read correctly.

### 6. low: sentences built from two plural fragments have broken word order in Japanese and Chinese

`crates/snipdeck-ui/ui/help.slint:542`, `crates/snipdeck-ui/ui/settings.slint:1947`

- **Scenario:** Help shows "It holds {n} items" + " " + "on {n} boards."; the import preview shows "{n} items will be added" + " " + "in {n} lists". Each half is translated on its own and joined with a space. In ja the result is "{n} 件のスニペットがあります {n} 件のボードに。", a verb-final clause followed by a dangling location.
- **Evidence:** The two `@tr` plural calls are concatenated in the `.slint` source; the ja and zh entries translate each fragment faithfully, which is the best a translator can do. `settings.slint:1947` was the intended fix for MAIN-37.
- **Why tests miss it:** Each fragment is a valid catalog entry.
- **Fix direction:** Use two full sentences ("It holds {n} items." "They are on {n} boards."), each with its own plural, so no locale has to join clauses.
- **Open branches:** None changes these lines. Still open on all.
- **Verified by:** Reading source and catalogs.

### 7. low: the tray menu keeps the old language after a live language change

`crates/snipdeck-app/src/main.rs:451`, `crates/snipdeck-app/src/main.rs:861-872`, `crates/snipdeck-app/src/settings_binding.rs:2311-2321`, `crates/snipdeck-ui/ui/settings.slint:836`

- **Scenario:** The user switches from English to German in Settings. The windows change at once, as the caption promises ("Applies at once"). The tray menu stays English until the next start.
- **Evidence:** `tray.set_labels(wording::tray_labels(window))` is called once at start-up; the language-change path calls `language::apply` and nothing re-sends the tray labels.
- **Why tests miss it:** The tray is Windows-only and has no test for relabelling.
- **Fix direction:** Call `set_labels` again after `language::apply`.
- **Open branches:** None touches this path. Still open on all.
- **Verified by:** Reading. Not run on Windows.

### 8. low: the release keeps no PDB, though `Cargo.toml` says it does

`Cargo.toml:124-134`, `.github/workflows/release.yml`

- **Scenario:** A user sends a crash report from a release build. The line tables in the exe give file and line for Rust frames, but there is no PDB to open a dump or resolve frames the in-process backtrace missed.
- **Evidence:** The profile comment says the release job keeps the PDB as an artifact; no workflow references `.pdb`.
- **Why tests miss it:** Comment against workflow; nothing checks it.
- **Fix direction:** Upload `target\release\snipdeck_app.pdb` as a workflow artifact with a long retention, or correct the comment.
- **Open branches:** None. Still open on all.
- **Verified by:** `grep -ri pdb` over `.github/` and `packaging/`.

### 9. low: the 1.0.0 changelog section and the site disagree with the code

`CHANGELOG.md:30-31`, `CHANGELOG.md:99`, `site/index.html:153-156`, `site/index.html:166`, `site/README.txt`

- **Scenario:** The Unreleased 1.0.0 section becomes the release notes. It and the site tell users shortcuts that do nothing.
- **Evidence:** `CHANGELOG.md:31` gives quick capture as `Ctrl+Shift+2`; `settings.rs:334-341` has no default for capture and the README says "none until you set one". `CHANGELOG.md:99` says "ten cards"; `tips.rs:68` is `TIPS: [Tip; 11]` and the user guide says eleven. The changelog says Trash keeps items "for 30 days"; it is now the `trash_days` setting. `site/index.html:153-156` lists Ctrl+Alt+Space, Ctrl+Shift+2 and Ctrl+Alt+V and "1 to 9"; the code defaults are Ctrl+Shift+Y, none, Ctrl+Shift+U and Alt+1..9. `site/README.txt` still describes a Pages workflow that is not in `.github/workflows/`.
- **Why tests miss it:** `checks.sh` does not compare prose with defaults.
- **Fix direction:** Correct the four places; consider a small check that greps the default chords from `settings.rs` into README, changelog and site.
- **Open branches:** None changes these lines. Still open on all.
- **Verified by:** Reading.

### 10. low: four warnings still go only to stderr, which a GUI build does not have

`crates/snipdeck-app/src/main.rs:666`, `crates/snipdeck-app/src/main.rs:736`, `crates/snipdeck-app/src/main.rs:1044`, `crates/snipdeck-store/src/triggers.rs:65`

- **Scenario:** Settings fail to save, the final save is skipped at exit, the main window cannot be brought back, or a stored trigger is skipped as invalid. Nothing reaches `snipdeck.log`, so the Troubleshoot report shows no trace of it.
- **Evidence:** These four sites use `eprintln!`; the rest of the app uses the `warn!` log added for EXTRAS-6. None of the four prints item content.
- **Why tests miss it:** Tests do not assert on log output for these paths.
- **Fix direction:** Route the three app sites through `warn!`; return the skipped trigger to the caller so the app can log it.
- **Open branches:** None. Still open on all.
- **Verified by:** `grep -n 'eprintln!'` over `crates/`.

### 11. low (unverified on Windows): building the Troubleshoot report may flash a console window

`crates/snipdeck-app/src/help_binding.rs:135-147`, `crates/snipdeck-app/src/help_binding.rs:716`

- **Scenario:** The user opens Help and asks for the Troubleshoot report. `os_summary` runs `cmd /c ver`. From a windows-subsystem exe, a console child gets a new visible console unless `CREATE_NO_WINDOW` is set.
- **Evidence:** `Command::new("cmd").args(["/c", "ver"])` with no `creation_flags`; the string `creation_flags` appears nowhere under `crates/`.
- **Why tests miss it:** Windows-only, visual.
- **Fix direction:** Set `CREATE_NO_WINDOW` through `CommandExt::creation_flags`, or read the version with `RtlGetVersion`.
- **Open branches:** None. Still open on all.
- **Verified by:** Reading. The flash itself is not observed.

### 12. low (unverified on Windows): the SEH filter does heavy work inside a damaged process

`crates/snipdeck-platform/src/windows/exception.rs`, `crates/snipdeck-app/src/crash.rs:284-304`

- **Scenario:** An access violation or stack overflow happens in native code. The unhandled-exception filter then allocates, formats strings, calls `Backtrace::force_capture()`, reads the time zone and writes a file. With a corrupt heap or an exhausted stack this can fault again or deadlock on the heap lock, leaving a hung, invisible process in place of a crash.
- **Evidence:** The module comment says the handler should do as little as possible; the handler path reaches `crash.rs:284-304`, which does all of the above. The platform audit did not read this file.
- **Why tests miss it:** A real fault cannot be raised in a unit test without killing the test process.
- **Fix direction:** Pre-allocate the buffer and the file path at install time; in the filter write only the exception code and address with `WriteFile`, skip the backtrace for stack overflow, and return `EXCEPTION_EXECUTE_HANDLER` promptly.
- **Open branches:** None. Still open on all.
- **Verified by:** Reading. Behaviour under a real fault is not observed.

### 13. low: release and gate leftovers

`.github/workflows/release.yml:278`, `.github/workflows/release-build.yml:52`, `crates/snipdeck-app/build.rs:45-50`, `scripts/gate.sh:94-95`, `.github/workflows/release.yml` (`msix-assets`)

- **Scenario and evidence:** (a) Both workflows copy README, LICENSE, notices and the user guide into the zip with `-ErrorAction SilentlyContinue`, so a renamed or missing file ships a zip without it and the job stays green (EXTRAS-3c). (b) `build.rs:45-50` shows a build date only when `SOURCE_DATE_EPOCH` is set; no workflow sets it, so About never shows one. (c) `gate.sh --staged` runs the fast cargo checks on a copy of the index but runs `checks.sh` from the working tree, so unstaged edits are what get checked. (d) `pip install cairosvg` in `msix-assets` is unpinned in a job that feeds a published package.
- **Why tests miss it:** Workflow and gate behaviour are untested.
- **Fix direction:** (a) drop `SilentlyContinue` and assert the files exist in the staged folder; (b) set `SOURCE_DATE_EPOCH` from the commit time in both build jobs; (c) run `checks.sh` in the index copy for `--staged`; (d) pin the version with a hash.
- **Open branches:** None changes these lines. Still open on all.
- **Verified by:** Reading.

### 14. info: five lockfiles sit outside audit, deny and Dependabot

`spikes/*/Cargo.lock`, `tools/windows-test/m2-harness/Cargo.lock`

- **Scenario:** These crates are outside the workspace. `cargo deny`, the audit workflow and Dependabot only see the root lockfile, so an advisory against a spike dependency is never reported. They are not shipped; the owner does build and run them on Windows.
- **Why tests miss it:** Out of scope of every check by construction.
- **Fix direction:** Add the directories to Dependabot, or note in `spikes/README` that they are unaudited throwaway code.
- **Open branches:** None. Still open on all.
- **Verified by:** `find -name Cargo.lock`, reading `dependabot.yml` and `audit.yml`.

## Dropped after second look

- `checks.sh` failing on codemap because the snapshot has no `.git`: not the cause; the map is truly stale (finding 3).
- `Snipdeck.bat` argument quoting: correct for paths with spaces.
- Embedded notices use LF line endings: Notepad on supported Windows versions handles LF.
- `Command::new("cmd")` search-path hijack: the per-user install folder is user-writable anyway, so there is no boundary crossed.
- Onboarding panel-choice radios are separate tab stops with no arrow-key movement: usable, not raised.
- The launcher pin file cannot name its own release: platform #5 covers it.
- Floating `stable` toolchain in `rust-toolchain.toml` and `release.yml:209`: platform #4 covers it.
- MSIX stage holds only exe, assets and manifest: fine now that the notices are embedded in the exe.

## Clean areas (checked, nothing found)

- Catalog completeness: 1767 entries (42 plural) in the `.pot`; all six locales have 0 missing, 0 extra, 0 empty, 0 placeholder mismatches and 0 edge-space mismatches; `i18n.py check --strict` passes.
- No network: no network crate is a direct dependency (`tokio` is transitive only), no `std::net` use in `crates/`.
- Content privacy in logs and crash reports: `warn!` sites carry no item text; `crash.rs:233-266` scrubs string payloads.
- `deny.toml` licence and source policy; workflows pin actions by SHA, set least permissions and `persist-credentials: false`; the secrets scan workflow.
- Notices embedding (`notices.rs`) and the Plex OFL text in `THIRD_PARTY_NOTICES.md`.
- CLI flags (`--version`, `--check-db`, `--troubleshoot`, `--backup`) and their exit codes, apart from finding 1.
- Language choice at start-up (order, fallback) and `tests/language.rs`.
- `Snipdeck.bat` and the test `.bat` files (logic only, not run).
- `site/index.html` content security policy and absence of third-party requests.
