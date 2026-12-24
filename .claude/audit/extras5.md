# Audit 5: extras

Snapshot dfa50fd7. Read-only; no cargo, nothing compiled, nothing run on Windows, no UI rendered. Every Windows claim below is **unverified on Windows**.
Read: `pr195.diff` (platform.rs and shell parts); `.github/workflows/release.yml` in full, `ci.yml` in full, `release-build.yml` (cargo, zip and upload lines), `audit.yml` (paths); `packaging/msix/AppxManifest.xml` in full, `packaging/inno/snipdeck.iss` (`[Setup]`, `[Files]`, `[Registry]`), `packaging/msix/README.md` (assets, makepri, pack); `crates/snipdeck-shell` (Cargo.toml, lib.rs, command.rs, server.rs:1-80); `crates/snipdeck-platform/src/explorer_menu.rs:1-140`, `windows/explorer_menu.rs` (function list, `state`); `crates/snipdeck-app/src/platform.rs:705-755`, `settings.rs:365-390`; `scripts/{bump_version,check_ci_green,copy-launcher.ps1,checks.sh}`, `tools/launcher/{release.ps1 (asset, pin, verify), zip-exclude.txt, release-sha256.txt, data.ps1:406-407}`; `Cargo.toml` profiles, `.cargo/config.toml`, `Cargo.lock` (shell entry), `THIRD_PARTY_NOTICES.md` (windows-core); README (note, features, hotkeys), SECURITY (supported versions), CHANGELOG `[Unreleased]` (grep), `docs/{user-guide,privacy,packaging,windows-playtest,store-listing,RELEASE-CHECKLIST}.md` (grep and ranges), `site/index.html` hotkeys.
Ran (Python only): `scripts/checks.sh` in the snapshot: every check ok except `launcher-zip-tests`, which needs a git work tree (`git ls-files`); the same test in the repository at the same sha: 7 tests OK. So: codemap fresh, `i18n.py check --strict` ok, notices fresh (they cover `windows-core 0.62.2`, the new crate's one new direct dependency), bump tests ok, msix tests ok (class ids equal `server.rs`).

Scope note: the Explorer DLL (`snipdeck_shell.dll`) is **Store (MSIX) only** by design (`explorer_menu.rs:6-11`, `snipdeck-shell/src/lib.rs:1-8`). Setup and the portable zip ship no DLL and use plain HKCU verbs that start `snipdeck.exe`, so "file in use on upgrade", restart manager and the launcher update path do not apply to them; an MSIX update is the system's job. `bump_version.py` covers the new crate (`version.workspace = true`; lock entries are rewritten for every member of `crates/*`).

## Earlier findings

| id | title | status | evidence |
|---|---|---|---|
| M8 / extras4 1 | Second Release run publishes the stale draft | fixed (from reading; no run) | `release.yml:214-229` deletes every draft with the tag before `Create the release` (`:230-239`). |
| extras4 2 | Release cannot be rehearsed; a green first run is public at once | open (low) | `release.yml:38-42` has the one `version` input; `:463` `draft: false` unconditional; no `prerelease:` either, so a typed `1.0.1-rc.1` would be published as "latest", which `Snipdeck.bat` installs (`release.ps1:14`). |
| extras4 3 | Portable library left in `app.old` is deleted by the next update | open (low) | `tools/launcher/release.ps1` and `core.ps1` unchanged since c7e8365d (`git diff --stat` empty); `release.ps1:338, 370-382`, `core.ps1:232`. |
| extras4 4 | Shipped texts say there is no release; stale numbers | fixed, new stale lines (new 5) | `README.md:31-33`, `SECURITY.md:19` say "1.0.0 is the first release"; `CHANGELOG.md:35` and `user-guide.md:400` say 284 to 480; no "New snippet" left. |
| extras 12 | SEH filter does heavy work in a damaged process | open (low) | `exception.rs`, `crash.rs` unchanged since c7e8365d. |
| extras 14 (info) | Five lockfiles outside audit/deny | open (info) | `audit.yml:7` paths; `spikes/s1..s4`, `tools/windows-test/m2-harness` each have a `Cargo.lock`. |
| PLATFORM-36 | Release toolchain floats on stable; smoke test is `--check-db` only | open (low), by decision for the toolchain | `release.yml:285-290` (stable, version written to the summary); `:296-308` `--version` and `--check-db`. The DLL has no smoke test at all (new 2). |
| PLATFORM-39 / platform 5 | Pinned-hash file has no entries | open (low), now automated after the fact | `release-sha256.txt` has comments only; `release.yml:470-518` `pin-launcher` commits the pin to main after publishing. The zip of a release can never hold its own pin, so a zip user is still asked at `update` (`release.ps1:274-275`); a git clone gets the pin. |
| tools 4 (notices) | pykakasi, UnicodeData, Unihan not credited | open (low) | grep `pykakasi\|UnicodeData\|Unihan` in `THIRD_PARTY_NOTICES.md`: no hit. |
| platform 7 (info) | Setup has no Simplified Chinese | open (info), a written choice | `snipdeck.iss` `[Languages]` comment unchanged. |

Tally: 2 fixed, 6 open (5 low, 0 medium), 2 info open, 0 regressed.

## New findings

### extras 1. [medium] Setup creates two empty Explorer verb keys: a raw "Snipdeck.SaveFile" / "Snipdeck.SavePath" entry on every file until the app next starts, and for good when the user turned the menu off
- Where: `packaging/inno/snipdeck.iss:153-155` (and the comment at `:146`, "Setup writes nothing").
- Scenario (unverified on Windows): (a) the user turned **Show Snipdeck in the Explorer right-click menu** off, so the app deleted both keys. They install an update with Setup. Setup creates `HKCU\Software\Classes\*\shell\Snipdeck.SaveFile` and `...SavePath` again, empty. Explorer lists a verb key with no `MUIVerb` under its key name, so every file's menu (Windows 10: the menu; Windows 11: Show more options) gets "Snipdeck.SaveFile" and "Snipdeck.SavePath", and choosing one gives Windows' "no app associated" error. At this head nothing removes them while the setting is off (`platform.rs:738-745` returns early when off). With PR #195 the next app start removes them, so the window is install to first start. (b) A silent install that does not start the app (`/VERYSILENT`, the Store EXE route, winget) leaves the two raw entries until the first start.
- Evidence: an Inno `[Registry]` entry with `ValueType: none` creates the key unless `dontcreatekey` is set (Inno help, "[Registry] section": `none` = "Setup will create the key but not a value"; `dontcreatekey` = "will not attempt to create the key"). The two lines have `Flags: uninsdeletekey` only. The same pattern on `Software\Snipdeck` (`:152`) is harmless (an empty key nobody lists).
- Second look: the app at start (setting on) rewrites all values (`is_current` false for an empty key), so the common path (install, app relaunched, setting on) heals itself; that is why it is medium and not high. Whether Explorer shows a verb with no `command` subkey is the one thing a Windows run must confirm; the fix is right either way because the comment's promise ("writes nothing") is what the uninstall design relies on.
- Why tests miss it: `installer_check.py` compares the key list with `registration.json`, not the flags; the release smoke test never looks at the registry.
- Fix for the class (S): add `dontcreatekey` to every leftover-only line (`:149, 150, 152, 154, 155`): `Flags: dontcreatekey uninsdeletekey` (or `uninsdeletevalue`). In `installer_check.py`, require `dontcreatekey` on every `[Registry]` line whose subkey is in `registry_leftovers`, with a test in `test_installer_check.py` (a line without it fails). Add to the release smoke test after the silent install: `if (Test-Path 'HKCU:\Software\Classes\*\shell\Snipdeck.SaveFile') { throw }` (use `-LiteralPath`).

### extras 2. [medium] The Store DLL is linked for the first time in the Release run, never loaded by any check, and a link failure stops the GitHub release too
- Where: `.github/workflows/release.yml:293` (`cargo build --release -p snipdeck-app -p snipdeck-shell`), `:296-308` (smoke test: exe only), `:401-402` (staged into the MSIX); `release-build.yml:43` (dev build: `-p snipdeck-app` only); `ci.yml:117` (Windows: clippy, which checks the rlib and links no cdylib); `Cargo.toml:131-136` (`lto = "fat"` with `crate-type = ["cdylib", "rlib"]`).
- Scenario: on release day the first ever `link.exe` of `snipdeck_shell.dll` runs inside the Release workflow, after the bump commit is on main. If it fails (fat LTO with a mixed crate type, a missing export, an unresolved import), no Setup and no zip are built although neither needs the DLL: the MSIX variables may not even be set. If it links but exports nothing usable, the Store package ships a menu that never appears, and nobody learns before certification or users do.
- Evidence: no workflow other than release.yml names `snipdeck-shell`; `test_msix_manifest.py:113-129` checks strings only (class ids, the file name in release.yml).
- Second look: clippy on Windows does type-check the crate and `#[unsafe(no_mangle)] pub extern "system"` functions in a private module are exported from a cdylib, so a failure is not expected; cargo is expected to skip LTO for the mixed crate type rather than fail. Neither was run. Medium because the cost of being wrong lands on the release run.
- Why tests miss it: no job builds the cdylib; nothing loads it.
- Fix for the class (S): (1) `release-build.yml:43`: build `-p snipdeck-app -p snipdeck-shell`, so every push to main links the DLL. (2) In both workflows after the build, a PowerShell step that loads it and resolves the two exports: `Add-Type` with `LoadLibraryW`/`GetProcAddress`, throw unless `DllGetClassObject` and `DllCanUnloadNow` are found (or `dumpbin /exports` and match both names). (3) In release.yml build the DLL in its own step guarded by the MSIX variables, or keep it in the main build but let (1) catch failures early. (4) After `makeappx pack`, `makeappx unpack` to a temp folder and assert `snipdeck.exe`, `snipdeck_shell.dll`, `AppxManifest.xml` are there.

### extras 3. [medium] The Store package from CI has no `resources.pri`, and the by-hand recipe builds a package without the DLL its manifest declares
- Where: `.github/workflows/release.yml:385-414` (stage, `makeappx pack`; no `makepri`); `docs/packaging.md:194-205` and `packaging/msix/README.md:59-70` ("Windows picks the scale and target-size files only through a resource index ... run `makepri new` ... before `MakeAppx pack`"); `docs/packaging.md:227-235` (by hand: `cargo build --release -p snipdeck-app`, stage `snipdeck.exe`, `Assets`, manifest).
- Scenario (unverified on Windows): (a) the owner uploads the CI artifact `windows-msix` to Partner Center. It holds the scale and target-size PNGs but no index, so by the project's own notes Start, the taskbar and Alt+Tab use the plain 44 px logo scaled up (blurry, plated), and the seven `<Resource Language>` entries have nothing behind them; the certification kit may flag it. (b) The owner follows "By hand" for the sideload test that playtest step 41 needs (Explorer's first menu, Store build only). The package has no `snipdeck_shell.dll`: the entries never show, or the package fails to register, and the test reports the feature as broken.
- Evidence: grep `makepri` in `.github/workflows/`: no hit; `installer_check.py:360-364` only checks that the two documents mention the step. `packaging.md:229` lists the staged files without the DLL.
- Second look: `packaging.md:171-175` already records a different gap of the same step (notices and LICENSE not staged; the Help row is hidden in the Store build), so the staging step is known to be incomplete, but neither `makepri` nor the DLL is listed there or in `.claude/now.md` (grep `makepri`: no hit).
- Why tests miss it: the MSIX step runs only when three repository variables are set; it has never run.
- Fix for the class (S): in release.yml after the manifest is written: find `makepri.exe` beside `makeappx.exe`, run `makepri createconfig /cf dist\priconfig.xml /dq en-US /o` and `makepri new /pr $stage /cf dist\priconfig.xml /mn $stage\AppxManifest.xml /of $stage\resources.pri /o`, throw on a non-zero exit; also `Copy-Item THIRD_PARTY_NOTICES.md, LICENSE $stage` (the open item of `packaging.md:171`). In `packaging.md` "By hand" and `packaging/msix/README.md`: build `-p snipdeck-app -p snipdeck-shell` and stage `target\release\snipdeck_shell.dll` next to the exe. Extend `test_msix_manifest.py`: release.yml must contain `makepri new`, and both documents must name `snipdeck_shell.dll`.

### extras 4. [low] No debug symbols are kept for the DLL
- Where: `release.yml:415-421` uploads `target\release\snipdeck_app.pdb` only.
- Scenario: a crash inside the handler (it runs in a COM surrogate, outside Snipdeck's crash log) leaves a Windows Error Reporting entry with module offsets and nothing to read them with.
- Fix (S): add `target\release\snipdeck_shell.pdb` to the `path:` list (multi-line).

### extras 5. [low] README, site and privacy page are stale on Quick capture and on what is written outside the data folder
- `README.md:129` ("Choose a hotkey for it in Settings (it is off until you do) ... save the clipboard text") and `README.md:198` ("*none until you set one*"): new installs have `Ctrl+Alt+C` (`settings.rs:373`), and Capture saves the selected text first (`user-guide.md:59-62, 629`). `site/index.html:147` says "four global hotkeys" and lists three (no Capture row). `docs/store-listing.md:57` says clipboard only.
- `README.md` has no word on the Explorer menu (grep `Explorer`: 0), which is on by default.
- `docs/privacy.md:21-22` ("Nothing is written outside it except the Windows autostart entry ..., the clipboard ..., and the files you ask for in Documents"): the app also writes the two Explorer verb keys under `HKCU\Software\Classes\*\shell` (default on), `HKCU\Software\Snipdeck`, and `%USERPROFILE%\Snipdeck paste files`. "Removing everything" (`:86-94`) gives the portable user no step for the registry keys (turn the menu and Start with Windows off first, or `Snipdeck.bat uninstall`).
- `CHANGELOG.md [Unreleased]` has no line for the date and time format setting (#191; grep "Settings > Typing": only the user guide has it) nor for the shortcut hints of #187.
- `docs/windows-playtest.md` has steps for the Explorer menu (35-41) but none for the paste stack hotkeys, Capture with `Ctrl+Alt+C` (an AltGr layout is the stated risk, `settings.rs:1992`), the backups list, or the date format.
- Local-only claim: still true from reading. The DLL reads three registry values and starts `snipdeck.exe`; no network code was added.
- Fix (S): edit the lines above; add one sentence on the Explorer menu to README "What it is"/features and to privacy "What is stored"; add playtest steps for Capture on a German or Polish layout and for the paste stack.

### extras 6. [low] `resolve-version` treats "could not ask" as "the tag does not exist"
- Where: `release.yml:85-87`: `git ls-remote --exit-code --tags origin ... >/dev/null 2>&1` after a checkout with `persist-credentials: false`.
- Scenario: while the repository is private (it is until `going-public.md` step), the unauthenticated `ls-remote` fails, the `if` is false and an existing `v1.0.0` passes the check; the run then reuses the published release.
- Fix (S): ask the API with the token instead: `gh api "repos/$GITHUB_REPOSITORY/git/ref/tags/v$VERSION"` with `GH_TOKEN: ${{ github.token }}`, and treat only a 404 as "free"; any other failure stops the run.

### extras 7. [info] Store build details to settle on Windows
- The handler's switch and words are read from `HKCU\Software\Snipdeck` (`windows/explorer_menu.rs:113-118`), which the packaged app writes into its private registry. If Windows runs the handler where that private hive is not visible, absent values mean "shown, English" (`:116`, `command.rs:23-28`): the Settings switch would not hide the Store entries and they would stay English. Platform 5 lists the same check; no code path can prove it here.
- Before the app's first start the Store entries are English on every Windows language (no stored words yet).
- ARM64: release.yml builds x64 only (exe, DLL, MSIX `--arch` default); the manifest's surrogate server is out of process, so an x64 package on ARM64 should work under emulation. `packaging.md:56` and `msix/README.md:71` describe the ARM64 build by hand without the DLL (same gap as new 3).

## Dropped candidates
- DLL missing from Setup and the zip: by design (Store only); unpackaged builds use registry verbs, removed by Setup (`snipdeck.iss:154-155`) and by `Snipdeck.bat uninstall` (`data.ps1:406-407`), listed in `registration.json:15-16`.
- Upgrade while Explorer holds the DLL: not applicable to Setup or the zip (no DLL); MSIX servicing is Windows' job.
- `bump_version.py` misses the new crate: refuted (workspace version; lock rewrite by member name; `test_bump_version.py` ok).
- cargo-deny or notices miss the new crate: refuted (`cargo deny check` runs on the workspace in `ci.yml:41-43`; `THIRD_PARTY_NOTICES.md:679` has `windows-core 0.62.2`; `third_party_notices.py --check` ok).
- Static CRT not applied to the DLL: refuted, `.cargo/config.toml` sets it per target, for every crate.
- Re-run all jobs of a failed Release run re-bumps from the old commit: fails safe (`git push` is refused as non-fast-forward, `release.yml:139`).
- Release notes over the body limit: the `[Unreleased]` section is about 270 lines; capped at 120 000 characters anyway (`:204-209`).
- Asset names against the launcher and docs: `snipdeck-v<version>-windows-x64.zip` + `.sha256` match `release.ps1:29-32`; Setup name matches `packaging.md`.
- Action pins: every `uses:` in release.yml, ci.yml and release-build.yml is a full sha.
- Permissions: top-level `contents: read`; write only in `bump`, `github-release`, `windows-publish`, `pin-launcher`; the build job has read only and no persisted token.
- A failed step after the draft: nothing public (draft, no tag); what stays is the "Release vX" commit on main and the draft, which the next run deletes.
- `docs/format.md` stale: no format change since audit 4 (`git diff` of `snipdeck-portable` touches import planning and reports only).
- Codemap freshness, i18n strict check: ok at this head.

## Not verified / what a Windows run must check
- New 1: install Setup over a copy with the Explorer setting off and look at a file's menu before starting the app; and a `/VERYSILENT` install with no start.
- New 2: that `cargo build --release -p snipdeck-app -p snipdeck-shell` links with fat LTO and the DLL exports both functions.
- New 3: `makeappx pack` with and without `resources.pri` and without the DLL; icons at 100/150/200 percent; the certification kit on the CI artifact.
- Info 7: the Settings switch and a language change reach the Store menu; the entry shows in Windows 11's first menu at all; `snipdeck.exe` started by the handler reaches the running packaged instance.
- Everything audit 4 listed and nothing has run since: both smoke tests, ISCC on the runner (unpinned Inno), silent install and uninstall, the draft then publish order of the pinned action, whether main accepts the workflow's pushes, the `pin-launcher` push loop.
- Not read: `tools/windows-test/*` scripts, `scripts/promo_*`, `msix_manifest.py` body, `audit.yml` and `secrets.yml` beyond paths, translation meaning, `site/` beyond the hotkey table.
