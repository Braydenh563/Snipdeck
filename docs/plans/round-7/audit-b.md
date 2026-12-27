You run AUDIT SUITE B of round 7 for Snipdeck (repo braydenh563/snipdeck), started by the hub session at the owner's request: "do another full suite of app audits and blind user tests with both sonnet and opus 5.6 then fix and finish everything". A second suite with the same brief runs elsewhere; do not look for it or read its branch.

Snapshot: `git fetch origin claude/hub3-train-all && git checkout -b claude/audit-7-b 2375fcc1e4b3e593298f6d2b68702020842ab30b`. Audit that commit only. No product code changes: you write reports, nothing else.

Four areas, one subagent each (same model as you; pass the model yourself, never a dearer one), at most four at a time, 75 minutes each:
1. data: store, migrations, undo history, backup, restore, import, export, encryption, lock.
2. platform: Windows layer, paste, capture, clipboard, typed triggers, hotkeys, docking, start-up and quit.
3. flows: whole user flows across controller, windows and store: items, groups, boards, templates, last answers, Ask each time, templates from examples, blanks from a selection, Trash, Recent, settings.
4. interface: Slint windows, keyboard, focus, screen-reader names and values, text sizes, translations, light, dark and high contrast.
Each area does two passes:
 A. The new code: `git diff e370ee295664..HEAD -- crates` for its area (about 22,800 added lines overall, joined from 20 PRs, some conflicts settled by hand). Look hardest where two changes meet, at error paths, and at whether each fix really closes the finding it names.
 B. What round 6 left unread: see the coverage tables in docs/reviews/audit-round-6/*.md.

Context to read first: docs/architecture.md, then grep docs/CODEMAP.md and read line ranges. Known, do not report again: docs/reviews/audit-round-6-compared.md, docs/plans/finish-2026-12-22.md, .claude/now.md (Decisions). A fix there that does not work, or a decision that causes harm, IS worth reporting. In flight and not in the snapshot, so check the branch before reporting something it covers: claude/p6-interface (#263), claude/ul-undo-lock (#270), claude/roam-d-picker-per-app (#254), claude/p10-clipboard-edges, claude/editor-edges.

Proof for each finding: file:line; the exact steps a user takes; what happens; what should happen; why no test catches it; smallest fix; a test that would fail today; effort S/M/L; severity. Then try to disprove it by reading callers and guards. Drop it if you cannot name the path. You SHOULD prove data, flows and logic findings by running a small failing test where that is quick (new in this round; round 6 only read). One cargo at a time in this container, CARGO_BUILD_JOBS=1, CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0, CARGO_PROFILE_TEST_DEBUG=0; watch the disk. Keep the proving tests out of the product tree: put each as a patch in the report folder. Say of each finding whether it was run, read, or needs Windows. An empty section is a fine result; never pad.

You yourself re-check every critical, high and medium finding before it goes in the final list.

Deliver on your branch: docs/reviews/audit-round-7/b-data.md, -platform.md, -flows.md, -interface.md, and b-summary.md (one table, worst first: severity, problem, file:line, run/read/Windows, effort; then coverage gaps). No model names in files, commits or branches. Commit and push at least every 30 minutes; do not open a PR. Never merge, never touch other branches, CI or Claude settings. Send the hub (send_message, session_id "@parent") any CRITICAL or HIGH finding at once, one message each, and a closing message with counts by severity, the branch sha and one line per high and medium. Time box 3 hours in all. Do not stop to ask questions.
