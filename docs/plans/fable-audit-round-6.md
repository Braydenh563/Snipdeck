# Snipdeck deep audit, 2026-12-22 (round 6): brief

Three suites used this brief on the same snapshot. Result: `docs/reviews/audit-round-6-compared.md`.

Read-only source snapshot: a `git archive` snapshot (commit e370ee295664d64d5448fcc95fad09b9c8a2cb06). Do not touch /home/user/snipdeck, do not edit product code,
do not run cargo, do not push, comment or message anyone. Write only your report file, given in your task.

Snipdeck: Windows-first Rust + Slint sticky-note snippet deck; local only, no network. Start with
docs/architecture.md, then grep docs/CODEMAP.md, then read line ranges.

## Goal
Real defects that five earlier audits and a December set missed: data loss, wrong target or wrong content pasted, secret
leaks, crashes, hangs, broken flows, races, wrong Undo, unusable for keyboard or screen-reader users. Depth over count.
Follow whole flows across crates (event -> controller -> store -> undo -> UI) instead of skimming files.
Read the code named as unread by earlier rounds first.

## Already known: do not report again
- docs/plans/finish-2026-12-22.md: every row there is being fixed now. If you think a planned fix is wrong or too narrow,
  that IS worth reporting.
- .claude/audit/final5.md, docs/reviews/audit-2026-12-20-*.md, docs/reviews/security-v1.md (known or fixed).
- .claude/now.md Decisions and the plan's "Checked and closed" list are settled product decisions.
Grep these for your candidate before you write it up.

## Proof
For each finding: file:line, the exact steps a user takes, what happens, what should happen, why no test catches it, the
smallest fix, a test that would fail today, effort S/M/L, severity (critical/high/medium/low). Then try to disprove your
own finding: read the callers and guards. Drop it if you cannot name the path; list dropped candidates in one line each.
State plainly what is only read, and what needs Windows to confirm. An empty section is a fine result; never pad.

## Report format
1. Coverage table: file or flow, lines read, what was not read and why. 2. Findings, worst first. 3. Dropped candidates.
4. Three sentences: the weakest part of this area and what you would do about it.
Write the report as you go, so a cut-off loses nothing. Time box 75 minutes. Final message: counts by severity and one line
per critical, high and medium finding, nothing more.

## Areas (one Fable auditor each, read-only, four at once)

1. **Data and secrets** (`data.md`): `snipdeck-store` with `crypto/*`, keys, codec, trash, batch, recent, fts, groups, triggers, aside; undo recording,
   editor save, maintenance, lock and unlock. Can any sequence lose an item, blob, order or key, or leak a Sensitive text?
2. **Windows layer** (`platform.md`): `snipdeck-platform`, `snipdeck-shell`, typing worker, host, start-up and shutdown. Unsafe blocks, clipboard contention,
   stuck keys, paste into the wrong window, DPI and monitor changes, sleep, logoff.
3. **App flows and state** (`flows.md`): `snipdeck-app` controllers and bindings. Several windows open on the same item, late worker results,
   re-entrancy, bulk actions on mixed or hidden rows, import or restore while editing. Ten daily flows end to end.
4. **Interface and imports** (`interface.md`): `snipdeck-portable`, `snipdeck-core` templates and triggers (round trip, hostile files); `snipdeck-ui`
   (keyboard, focus, names, missing states, wording).
