# leftovers-wording (branch claude/leftovers-wording, PR into claude/compassionate-pascal-pod8ux)

## Triage (step 1, checked against the code on 2026-12-07)
1. cli.rs:67 "(0 healthy, 1 problems, 2 not run)": real. "1 problems" reads as a count. Reword as exit codes.
2. "last {} copies or {} days" (settings, onboarding, panel): real. One @tr takes one plural count; split into one sentence per count.
3. "UPPER CASE" (editors.slint:933) vs "UPPERCASE" (menu_texts:76): real; "lower case" vs "lowercase" the same.
4. fable-sweep leftovers: real. 28 `@tr` strings use a straight `'` where the rest use `’`; "Start-up" vs "Startup" (Windows says Startup: Settings > Apps > Startup). Skipped: Sensitive capitalisation, report.rs item(s), symbol toast (carry-lows).
5. Toasts: "Item pinned" is already `{} item pinned` (plural-aware); "Restored 1 item" is `Restored {} item`, fine; untitled-template toast done earlier. M19 Trash restore message: real but not wording: a backup/import skips only items live in the library, so a trashed item comes back as a copy. Saying "N are in the Trash" needs a count from portable plan/report through the app and Settings. Owner call (should a trashed item count as a duplicate?). Left, recorded in now.md.
6. undo.md toast labels: already done (`toast_texts.slint` 136-142 are `@tr`).
7. Trash/Main detail pane "Select an item to see its details." beside "1 selected": real when the cursor is on no item but items are checked. Fix: pane takes `selected-count`.
8. Symbols footer / group names: already done (c46cd55 added the ten group names to i18n.tsv; the footer showing the name only is the design).
9. Tag chips show the bare tag name: not a defect. Tag names are unique ignoring case (tag.rs:7), so the bare name is unambiguous.
10. Recent empty-state "Open Settings": already done in Main (`privacy-settings-requested`, wired in main_binding.rs:1367). The Panel has no Recent-off state.

## Done (uncommitted until tests pass)
- 1: cli.rs help + docs/troubleshooting.md: "exit code 0: healthy, 1: problems found, 2: the check could not run"; test in cli.rs.
- 2: new `recent_texts.slint` (`RecentTexts.limits`, one sentence per count); settings, onboarding, panel use it; test `the_recent_limits_pluralise_each_count_on_its_own`.
- 3: "UPPERCASE"/"lowercase" in editors.slint (old msgids dropped).
- 4: 21 straight-apostrophe @tr strings made curly (msgids renamed in the .po files, translations kept); "Start-up"/"start-up" -> "Startup"/"startup" (3 strings). Tests that quoted them updated.
- 7: DetailPane `selected-count`: with items selected and no cursor item it says "Click one item to see its details."; test in main_window_logic.rs.
- i18n: 9 new msgids in 6 locales, `i18n.py check --strict` passes.

## Next
Run targeted tests (main_window_logic, i18n, wording_lint, editors_logic, app cli + settings_window, goldens for onboarding/settings/panel Recent text), reviewer subagent, commit, push, PR, subscribe, message hub.

## Blocked
none
