# Release checklist: shipping 1.0.0

Owner steps in order. Agents cannot do these (accounts, secrets, signing, Windows, merging). Do not merge PR #5, tag or
run the Release workflow until you decide to (`docs/HANDOVER.md`, "Owner-only release steps"). Each step names the file
it comes from. Nothing here has been run; where a source says "check before relying on it", so does this page.

The steps are those of `docs/HANDOVER.md` ("Owner-only release steps", 1 to 8) and `docs/going-public.md` (sections 1 to 7),
put in the order of `going-public.md` (hygiene, public, release) rather than HANDOVER's numbering (release is its step 3,
hygiene its steps 4 and 7). The repository goes public before the SignPath application, because the programme asks for a
public repository (`docs/packaging.md`, section 2, SignPath steps).

## 1. Test on Windows

0. Follow `docs/windows-playtest.md`. It starts with the steps that protect data.
1. Run `Test Snipdeck on Windows.bat` and press Enter for the v1 check (about an hour). It covers the M3 app shell,
   the M2 platform steps, the S1 floating-panel steps and the S2 IME steps (`tools/windows-test/README.md`, "Automation"
   and the Full test section). Drag the zip it leaves on your Desktop into the Claude chat.
2. Run the by-hand parts in `tools/windows-test/README.md`: "Dock and drag" (D1 to D27), "Drop-down lists" (1 to 7, with 4b)
   and "Audit 4 and spike checks" (1 to 11: S1, S2, S4, M9, M10, M15, M17, M19/M20/M25, perf 3, data 8, dropdown windows).
3. Re-test findings T1 to T13 from 2026-10-21 (`docs/reviews/owner-test-2026-10-21.md`, `.claude/inbox-archive.md`;
   `docs/HANDOVER.md`, owner step 1).
4. Anything that fails goes back to the chat. Behaviour you have not run stays marked "unverified" in the docs
   (`docs/going-public.md`, section 4).

## 2. Gate and CI

5. `scripts/gate.sh --full`, `cargo deny check`, and a green Windows job (`docs/going-public.md`, section 4; the commands
   are in `CLAUDE.md`).

## 3. Microsoft Store and Entra (start early)

6. Open a Partner Center developer account at `https://storedeveloper.microsoft.com`. An individual account needs a
   government ID and a selfie; manual verification can take 2 to 5 business days; an individual account cannot later become
   a company account, so decide first (`docs/store-submission.md`, section 1; `docs/packaging.md`, "Microsoft Store route"
   step 1). Check the fee before relying on it: `packaging.md` says no fee is shown, older notes said US$19.
7. Verify your email in Action Center so certification mail arrives (`docs/store-submission.md`, section 1).
8. Reserve the name `Snipdeck` (Apps and games > New product > MSIX or PWA app). A name not submitted is held only for a
   limited time (`docs/packaging.md`, "Microsoft Store route" step 2).
9. Copy the identity (Product management > Product identity: `Package/Identity/Name`, `Publisher`,
   `PublisherDisplayName`). Set them as the repository variables `MSIX_IDENTITY_NAME`, `MSIX_PUBLISHER` and
   `MSIX_PUBLISHER_DISPLAY_NAME`; the Release workflow builds the MSIX only when all three are set
   (`.github/workflows/release.yml`, header; `docs/packaging.md`, "Microsoft Store route" step 3).
10. Entra is optional. It is needed only to submit from the command line or GitHub Actions (`msstore`), not for a first
    manual submission (`docs/store-submission.md`, section 1 and "Code or asset work needed" item 10). Your notes say the
    Entra app "Snipdeck Store CI" exists, the `STORE_*` secrets were being added and the Manager role in Partner Center
    was not found, parked until after the first Store publish (`.claude/now.md`, 2026-11-16 entries).

## 4. Merge PR #5 into `main`

11. Review PR #5 (branch `claude/compassionate-pascal-pod8ux`) and merge it into `main` only when you say so
    (`docs/HANDOVER.md`, owner step 2). Wait for CI to go green on `main`.

## 5. Repository hygiene, then public

12. Delete the repository secret `SNIPDECK_LICENCE_PUBLIC_KEY`; it is no longer used. Agents may not edit workflows, so
    copy `THIRD_PARTY_NOTICES` and clean any remaining licence mentions in `release.yml` and `release-build.yml` by hand
    (`docs/HANDOVER.md`, owner step 4; `docs/going-public.md`, section 2).
13. Open items of `docs/going-public.md`, section 1: confirm no private key sits in the repo, the working folder, cloud
    backups or CI logs, and decide about the 6 commits that carry a personal email address and the four
    `claude.ai/code/session_...` links in commit messages (only a history rewrite removes them). Review the CodeQL test-password
    alerts and the secret-scanning alert "Used in tests" (`docs/HANDOVER.md`, owner step 7). Optionally run gitleaks
    yourself.
14. Section 2: leave "Send secrets to workflows from fork pull requests" off; set Actions permissions to read-only by
    default (`release-build.yml` raises to `contents: write` itself).
15. Make the repository public.
16. Section 3, after the switch: secret scanning and push protection; Dependabot alerts and security updates; private
    vulnerability reporting (`SECURITY.md` points to it); branch protection on `main` (pull request, required CI checks,
    no force pushes or deletion, up-to-date branches); a tag ruleset for `v*`; `.github/CODEOWNERS`; approval for
    first-time contributors' workflows; check the issue and pull request templates; set description, topics and licence
    (GPL-3.0-only).
17. If branch protection stops direct pushes, let `github-actions` bypass the rule on `main` (or bump the version in a PR
    first), because the Release workflow commits to `main` (`docs/packaging.md`, "Releasing a version"). The same pages do
    not say whether the `v*` tag ruleset also needs that bypass: check it before the first run.

## 6. Release 1.0.0

18. Actions > Release > Run workflow, branch `main`, version `1.0.0` (no `v`). It refuses a version lower than the one in
    `Cargo.toml` (now 1.0.0), an existing tag and any branch but `main`. It renames `## [Unreleased]` in `CHANGELOG.md` to
    `## [1.0.0] - <today>` (this fixes the date, `docs/HANDOVER.md` owner step 8), commits `Release v1.0.0` to `main`, tags
    it, and publishes the GitHub Release with the Setup `.exe`, the portable zip, `.sha256` files and build attestations
    (`.github/workflows/release.yml`, header; `docs/packaging.md`, "Releasing a version").
19. Pin the release for the launcher. The workflow's `pin-launcher` job does this and commits `Pin v1.0.0`; check that
    it did, and only if it failed do it by hand (do not pin twice): download the zip(s), run
    `python3 scripts/check_release_pin.py add --tag v1.0.0 --zip <zip>`, commit `tools/launcher/release-sha256.txt` to
    `main` (`Pin v1.0.0`), then run its `check` form. Use the signed zip when signing is on
    (`docs/packaging.md`, "Pin the release"; `docs/HANDOVER.md`, owner step 3). Add the new hash if the launcher needs one,
    then tag a fix release if so (`docs/going-public.md`, section 4).
20. On a clean Windows PC, download the zip from the release page, check its SHA-256 and run it
    (`docs/going-public.md`, section 4).

## 7. Store submission

21. Pre-test the MSIX with the Windows App Certification Kit (`appcert.exe`, `reset`, then `test`), and work through the
    "What is unverified until run on Windows" list: `MakeAppx pack`, a test-signed install, tray, hotkeys and paste in the
    package, where the packaged data lives, icons (`docs/packaging.md`, "Build an unsigned or test-signed package" and
    "What is unverified until run on Windows"; `docs/HANDOVER.md`, owner step 6).
22. Submit the MSIX from the workflow artifact: price, properties, age rating (IARC), listing text and screenshots,
    privacy URL, certification notes (`docs/store-submission.md`, sections 5 to 9; text in `docs/store-listing.md`;
    `docs/privacy.md`). Choose "do not publish until I select Publish now" for the first release
    (`docs/store-submission.md`, section 9). Describe `runFullTrust` plainly in the notes (`docs/packaging.md`, "Microsoft
    Store route" step 6). Certification takes up to three business days (`docs/store-submission.md`, section 10).
23. Once listed, put the Store link in the About window constant and the README (`docs/going-public.md`, section 5).

## 8. Signing (SignPath)

24. Read the SignPath Foundation terms (open-source licence, public repository, a release process in CI, a project page
    with the signing policy), apply as the owner, and expect a wait. After acceptance install their GitHub App and add the
    API token as a repository secret (`docs/packaging.md`, section 2, "SignPath Foundation: steps").
25. Split the release workflow into build, sign and package, in a separate reviewed PR, so the zip, its hash and its
    attestation cover the signed `snipdeck.exe`; re-pin the launcher hash from the signed zip; add the signing statement to
    the README (`docs/packaging.md`, "What changes in the release workflow" and "SignPath Foundation: steps" item 4).
26. Check SmartScreen behaviour on a clean PC. A signed file with no history can still warn at first. Until signing is
    live the README's SmartScreen note stays (`docs/packaging.md`, "SmartScreen expectations"; `docs/HANDOVER.md`, owner
    step 8). The Setup `.exe` route to the Store needs signing (`docs/store-submission.md`, section 0); the MSIX route does
    not.

## 9. After going public

27. Look at the first Dependabot and `cargo audit` results and watch the Security tab for the first week. If a secret ever
    leaks, revoke and rotate it and note it in a security advisory (`docs/going-public.md`, section 7).

## Not decided by the docs

- Whether the first Release runs before or after the Store submission is not stated; the order above puts the GitHub
  release first because the MSIX is built by the same workflow (`docs/packaging.md`, "Releasing a version").
- GitHub Pages is later work (`docs/going-public.md`, section 6).
