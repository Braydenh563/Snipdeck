# Worker brief, run of 2026-12-22

For every cloud session the hub starts in this run. The work list is `docs/plans/finish-2026-12-22.md`.

## Set up

- Base branch of every PR: `claude/compassionate-pascal-pod8ux` (the branch of PR #5, not `main`). Work on the branch your session was given.
- Read CLAUDE.md, "Start here" in `docs/HANDOVER.md`, your part of the plan, the Decisions in `.claude/now.md` that touch your files (grep, read ranges; the file is large) and DESIGN.md for UI work.
- Build with `CARGO_BUILD_JOBS=1` and a swapfile, or snipdeck-ui is OOM-killed: `fallocate -l 16G /swapfile && chmod 600 /swapfile && mkswap /swapfile && swapon /swapfile`.
- CI uses the newest stable Rust: also check with `cargo +1.100.0`.

## Work

- Re-check each row in the code first. If a row is wrong or already fixed, close it with the reason.
- Tests first: see the test fail, then fix. Tests use a fixed clock. Never weaken, skip or loosen a test. If a pinned test must change because the behaviour is meant to change, say so in the PR.
- Replace, do not layer. No new dependency without a `cargo deny check` and a sentence on why.
- New strings go through all six locales (`scripts/i18n.py todo LOCALE`, then `apply`).
- Goldens: package 6 owns them. If yours move, bless only those, view every diff in light and dark, and list them in the Review.
- Windows-only code is unverified until the owner runs it. Say so, and send the hub the playtest step it needs (what to do, what to expect). Do not edit `docs/windows-playtest.md` unless you are package 5.
- Commit and push at least every 20 minutes. Keep `.claude/remaining/<branch>.md` current: done, next, blocked.
- Run targeted tests while you work and one full `scripts/gate.sh --full` before the PR is ready. Run independent slow checks at the same time where memory allows.
- The context compacts by itself: never wait for or ask for /compact. The lean-workflow stop and budget lines do not apply to this run (owner, 2026-12-22). A hard limit that refuses calls does: push, note the state, tell the hub.

## Limits

Never: touch PR #5 or `main`, merge any PR, tag, release, force-push, delete branches, add network or telemetry features, edit `.github/` or Claude settings, or send the owner's email or name to an outside service. No model names in commits, PRs or code, except the attribution lines the harness gives.

## The PR

- One PR per package, or two or three if the parts are independent. Ready for review, not a draft. Tick the plan rows it fixes.
- An independent reviewer (`lean-workflow:reviewer`, given the diff range and the criteria, not your conclusions) checks risky or UI changes, and `lean-workflow:ux-auditor` also checks UI. You do not grade your own work. Fix what they find.
- The body has `## What and why`, `## Checks` (the gate's lines), `## Review` (who checked what, each finding and what happened to it) and `## Not verified`.
- CHANGELOG.md, `docs/CODEMAP.md`, the `.pot` and toast variant numbers conflict between PRs. Merge the latest base into your branch (never rebase), keep both sides, and regenerate.
- Watch your own CI until all 8 required checks are green on the current head. An "Linux (test)" failure whose log says cancelled is a superseded run. Subscribe to the PR for this; do not poll.
- The hub reads the Review and merges. If the base moves, the hub tells you.

## Report

Send the hub (`send_message`, session `@parent`) one short message when a PR is green, or when you are blocked: PR number, full head sha, what was verified, what was not, what your reviewer found, playtest steps for Windows. No progress messages.
