# Audit 4: extras

Snapshot c7e8365d. Read-only; no cargo, nothing run on Windows, no UI rendered.
Read: `.github/workflows/{release,release-build,ci,audit}.yml` in full, `packaging/inno/snipdeck.iss` in full, `packaging/msix/AppxManifest.xml`, `scripts/{bump_version,checks.sh}`, `tools/launcher/release.ps1` (asset, pin, install and update paths) and the launcher diff since 9168f077, `crates/snipdeck-app/src/{headless.rs,startup.rs}`, the start of `main.rs` and its diff since 9168f077, `instance_names.rs` (installer mutex), README, SECURITY, CHANGELOG head, site diff, `docs/packaging.md` (release, pin, MSIX data parts).
Ran in the snapshot (Python only): `scripts/checks.sh` in full: "checks ok" (codemap, `i18n.py check --strict`, symbols, installer_check, msix, bump, pin, notices, halfbuilt, palette, and their tests). A script of my own over the six `.po` files: 1906 entries each, 0 fuzzy, 0 empty, plural headers right for each language (ja and zh-Hans one form; fr and pt-BR `n > 1`), 49 plural entries each.
Read the pinned release action's source (softprops/action-gh-release 3bb12739 = v2.6.2, `src/github.ts`, `src/main.ts`) to check the draft-then-publish order.

## Earlier findings

| id | title | status | evidence |
|---|---|---|---|
| H3 / extras 1 | Release smoke test fails on a fresh folder | fixed (unverified on Windows) | `release.yml:235-238, 275-276` now expect exit 2; `headless.rs:31-45` gives 2 for a folder with no library; `main.rs:204-226` returns it. |
| M1 / extras 2 | Launcher update/reinstall/uninstall delete a portable library | fixed, one low left (new 3) | `core.ps1:20-27` Get-DataDir follows the `portable` marker; `release.ps1:367-380` moves `portable` and `data` into the new app folder; `core.ps1:232-235` + `data.ps1:510` keep `app\` at uninstall unless the user chose to delete data. |
| M2 / extras 4 | Release and tag published before the build | fixed, one medium left (new 1) | `release.yml:164` creates a draft; `release.yml:394-406` publishes after build and both smoke tests. Action source: an existing draft is found by listing and published (`github.ts:779-797, 624-650`). |
| M3 / extras 3 | No CI job runs `checks.sh`; Windows platform tests run nowhere | fixed | `ci.yml` job `scripts` runs `bash scripts/checks.sh`; `windows-check` now tests `-p snipdeck-platform`. |
| extras 5 | Japanese "Saved N of M" reversed | fixed | `ja.po:3525-3526` reads saved-of-all in order; `i18n.py:216-225` now allows numbered reorder. |
| extras 6 | Sentences joined from plural pieces | not re-checked | Owned by bindings 8; not read here. |
| extras 7 | Tray menu keeps the old language | fixed (unverified on Windows) | `settings_binding.rs:356` calls `tray.set_labels` on a language change. |
| extras 8 | No PDB kept | fixed | `release.yml:348-354` uploads `target\release\snipdeck_app.pdb`, 90 days (`if-no-files-found: warn`). |
| extras 9 | Changelog and site disagree with code | partly | Site hotkeys fixed (`site/index.html:153-166`), tips count fixed (`CHANGELOG.md:99`), capture hotkey line gone. Left: see new 4. |
| extras 10 | Four warnings only to stderr | fixed | `main.rs:669, 760, 1085` use `warn!`; no app `eprintln!` left outside usage/fatal paths. |
| extras 11 | `cmd /c ver` may flash a console | fixed (unverified on Windows) | `help_binding.rs:99-100` sets `CREATE_NO_WINDOW`. |
| extras 12 | SEH filter does heavy work in a damaged process | open (low) | `exception.rs` and `crash.rs` unchanged since 9168f077 (`git diff --stat` empty). |
| extras 13 | Release and gate leftovers | fixed | (a) zip contents asserted `release.yml:294-297`, `release-build.yml:55-58`; (b) `SOURCE_DATE_EPOCH` set `release.yml:222`; (c) `gate.sh` runs `$TARGET/scripts/checks.sh`; (d) `cairosvg==2.7.1` pinned (no hash). |
| extras 14 | Five lockfiles outside audit/deny | open (info) | `audit.yml` still checks the root lockfile only. |

Tally: 10 fixed, 1 partly, 2 open (1 low, 1 info), 0 regressed, 1 not re-checked.

## New findings

### extras 1. [medium] A second Release run after a failed one publishes the old draft: the tag lands on the old commit, the files come from the new one
- Where: `.github/workflows/release.yml:155-164` (create the draft), `:394-401` (publish); action source `src/github.ts:732-749` (lookup by tag only), `:779-797` (oldest draft wins), `:835-866` (new draft deleted, no update).
- Scenario: the owner runs Release for 1.0.0. The build or a smoke test fails (this pipeline has never run on Windows). The draft stays. The owner pushes a fix to main and runs Release for 1.0.0 again. The run is green and 1.0.0 is public, but the `v1.0.0` tag and the "Source code" archives point at the first run's commit (without the fix), and the notes are the first run's. The Setup and zip are built from the new commit.
- Evidence: a draft has no tag, so `getReleaseByTag` gives 404 and the action takes the create path. It creates a new draft, lists recent releases with that tag name, keeps the one with the lowest id (the stale draft) and deletes the new one. On that path nothing updates `target_commitish` or the body. The publish job does the same lookup and publishes the stale draft; GitHub makes the tag at the draft's `target_commitish`. `resolve-version` (`:85-87`) only refuses an existing tag, not an existing draft.
- Why tests miss it: workflows are untested; the first green run is the real release.
- Fix direction: in `github-release`, delete any draft for the tag before creating one (`gh release delete "$TAG" --yes` when `gh release view` says draft), or stop in `resolve-version` when a draft for the tag exists. Until then: delete the draft by hand before a second run.
- Not verified: GitHub's behaviour (404 for a draft by tag; tag made at the draft's commit) is from the API documentation and the action's own comments, not from a run.

### extras 2. [low] The release pipeline cannot be rehearsed: a green first run is public at once
- Where: `.github/workflows/release.yml:82-84, 394-401`; `Cargo.toml:7` (`version = "1.0.0"`).
- Scenario: the owner wants to try the workflow before 1.0.0. A typed `1.0.0-rc.1` is refused as "lower than the current version 1.0.0", so the only version that runs is 1.0.0, and when every step passes it is published as latest with no stop for a look at the installer.
- Evidence: the version order check uses `bump_version.parse` (a prerelease sorts below its release); the publish step sets `draft: false` unconditionally. The Windows steps (ISCC, silent install, uninstall wait, artifact paths) are unverified on Windows.
- Why tests miss it: no workflow test.
- Fix direction: add a `publish` boolean input (default true); with false the run ends with the draft and its assets for the owner to check and publish by hand. Or run `release-build.yml` on the branch first and install its dev Setup by hand (that covers the installer, not the release jobs).

### extras 3. [low] A portable library left in `app.old` after a failed move is deleted by the next update
- Where: `tools/launcher/release.ps1:337-338, 367-378`; `tools/launcher/core.ps1:232` (the guard covers `app\` only).
- Scenario: needs the `portable` marker and a failed `Move-Item` of `data` (rare: same drive, folder just renamed). The message says the library is still in `app.old` and to move it by hand, "then run Snipdeck.bat update again". A user who runs update first loses it: the next run starts with `Remove-OwnedFolder $old`. The new `app\` may already hold the moved `portable` marker, so the app starts with an empty library in between.
- Evidence: the keep-data guard tests `Test-PathEquals $full (Get-AppDir)`; `app.old` is not the app dir. Unverified on Windows.
- Why tests miss it: selftest covers the pure parts, not a failed move.
- Fix direction: extend the guard to `app.old` (refuse to delete it while it holds `data`), and move `data` before `portable`.

### extras 4. [low] Texts that ship in the 1.0.0 packages still say there is no release, and two numbers are stale
- Where: `README.md:25-26` ("Snipdeck 1.0.0 is nearly ready: the first release is being tested"), `SECURITY.md` "Supported versions" ("Snipdeck has not had a release"), `CHANGELOG.md:18` (Panel menu "New snippet"; the app says "New item", the `.pot` has no "New snippet"), `CHANGELOG.md:20` and `docs/user-guide.md:378` (Panel width "260 to 480"; `settings.rs:17` is `284..=480`).
- Scenario: README, CHANGELOG and the user guide are installed by Setup (`snipdeck.iss:133-137`) and packed in the zip (`release.yml:293`); the changelog section is the release notes.
- Why tests miss it: `checks.sh` does not compare prose with code.
- Fix direction: fix the five lines before the Release run (part of the open "release prep refresh").

## Dropped candidates
- Draft never found at publish, so a second empty release goes public: refuted. The action lists recent releases, keeps the first draft (with the notes) and deletes its own (`github.ts:835-866`).
- CHANGELOG header `## [Unreleased] (1.0.0)` not renamed by the bump: refuted, `bump_version.py:71` matches the rest of the line.
- Portable-zip users always get the "no pinned hash" question at update: known (platform 5, PLATFORM-39; `docs/packaging.md` "Pin the release").
- Store (MSIX) uninstall deletes the library: by design and documented (`AppxManifest.xml:12-14`, `docs/packaging.md:144-160, 231-243`), with an in-app reminder.
- Setup has no Chinese: documented (`snipdeck.iss:78-79`), English fallback; all five other languages have every custom message (installer_check ok).
- Tag route gives generated notes because the changelog section is not renamed: by design (`release.yml:162`).
- `headless.rs` says "all three only read" while `--troubleshoot` writes and removes a probe file (`:117-121`): harmless.
- First hidden start shows a one-time message box: runs on its own thread (`platform.rs:591-598`), does not block start-up.
- zh-Hans "Cleared {} item from “{}”" uses `{1}`/`{0}` in a plural entry: allowed by `i18n.py`; Slint formats numbered arguments. Not run (see below).

## Not verified
- Anything on Windows: the two smoke tests, ISCC on the runner (which Inno version `windows-latest` or `choco install innosetup` gives, unpinned; `x64compatible` needs 6.3+), silent install/uninstall, the installer's quit-and-restart on upgrade, the erase question, the uninstall wait loop, artifact paths in `windows-publish`.
- GitHub API behaviour behind new 1, and whether `main` is protected against the bump job's push (`release.yml:12-13` names it).
- That the built app renders the one renumbered translation (zh-Hans, `{1}`/`{0}` in a plural form) correctly: needs a test run or the app.
- Translation meaning; `tools/windows-test/*`; `deny.toml` results (CI runs cargo deny); MSIX build and Store behaviour; crash handler under a real fault.
