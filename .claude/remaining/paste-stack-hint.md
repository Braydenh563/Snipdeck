# paste-stack-hint (worker for hub session_01NKjURvsEA3dFnaaLRKtoag)

Branch `claude/paste-stack-hint` (pushed). No PR opened (paused by hub: owner out of credits).

## Done
- No Start step: marked items ARE the stack. `toggle_stack_mark` / `end_stack` / `paste_next` (Source::Stack when marks exist) in `controller/use_ctl.rs`; `PasteQueue::position_in`; `StackView.running` = "something pasted", `chord`, `chord_failed`.
- Bar (`panel.slint`): "N of M · next: X · into App", hint line (chord / "Set a Paste next shortcut…" / "{} isn't available…", last two open Settings), Paste next button (off with tooltip when no Target), Clear -> End stack after the first paste. Menu row = "End paste stack".
- First-mark toast `StackMarked` (once per session). Help tip, SPEC 5.1, user guide, now.md Decision updated.
- Tests: capture_stack (marks, hotkey with Panel hidden / search open / nothing marked, chord states), stack_bar goldens + click tests, toast_texts, help_window, panel_window, everything_free.
- SNIPDECK_LOG traces: hotkey received, hotkey registered, paste next (source, count, run position, target set/none, outcome).
- i18n extract/apply for 6 locales; `check --strict` passes. Codemap regenerated, fmt run.
- Passed before the last edits: capture_stack + paste_next lib tests, toast_texts, help_window, panel_window, everything_free.

## Unverified / next
1. Re-run `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --locked --test stack_bar` (CARGO_BUILD_JOBS=1; swapfile needed after a container restart) and LOOK at the crops: the hint was shortened to "{} pastes next" and "{} isn't available…" and the fixtures got a next title after the first bless. The committed goldens may be from the run in flight at the pause. Then run it again without UPDATE_GOLDEN.
2. Re-run the touched app tests once; `cargo clippy --workspace --all-targets --locked -- -D warnings`; check Slint warning at panel.slint ~3184.
3. One Sonnet low-effort review (no ux-auditor agent exists). Make before/after images (before: scratchpad before-all.png; after: crop bottom 60 px of the stack_bar goldens).
4. Open PR against `claude/compassionate-pascal-pod8ux`, ready for review, with a "## Review" section: owner's real cause was the old chord Ctrl+Alt+V; "select several › Start stack" Help claim omitted (no such route); first-mark toast instead of first-paste (hub wording was ambiguous); Paused shortcuts not shown on the bar; unverified: Windows behaviour, hover/focus, other-locale truncation. Subscribe to the PR; at 8/8 green send_message to the hub with PR number and head sha. Do not merge.

## Follow-ups (not started)
(a) Back/Restart buttons in the stack bar + optional global shortcuts (no default; two new HotkeyAction variants; no room at 320 px; SPEC 5.1, Help, controller tests). After this PR merges.
(b) Main-window fixes as a separate small PR: list row highlight under the scrollbar, splitter overlapping the list scrollbar, blue line at the Detail pane edge that never clears.
(c) `claude/trash-boards`: Trash row kinds, non-deletable default board, board delete/restore round trip (possible data loss: restoring a board left it empty), board explainers.
