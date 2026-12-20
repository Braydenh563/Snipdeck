# w1-panel-focus (playtest 2026-12-20: #5, #8.1, #10, #11, #17 focus, #22, Styles find/replace, unlock)

Base `claude/compassionate-pascal-pod8ux`; hub moved it to 5624069 (docs only): merge it into each
branch before its push. PR into the base, never main. After each PR: message @parent (number,
title, head sha) and subscribe to its activity.

## Done
- Diagnosis: a click routed from the Target cached at the last foreground-window change; a Target
  behind one of our windows has no readable focus; Slint hears no modifier on an unfocused
  window; nothing gave the Panel the keyboard or reset focus on show; a drop-down that never had
  the keyboard has no close path on Alt+Tab.
- PR1 `claude/w1-paste-target` (main tree, 3 commits, not pushed): `win_logic::TargetMemory`,
  use-time Target read (`target_for_use`, `target_held` for Picker/fill), `panel_hover`,
  `modifier_mirror.rs`, build.rs writes tokens.slint only when changed. App lib tests 1905 pass,
  platform lib 443 pass, red seen without the fix, platform compiles for x86_64-pc-windows-gnu
  (app does not here: no MinGW gcc for sqlite; CI covers it). Sonnet reviewer: one medium finding
  (Picker/fill re-read) fixed; hover probe cost and remembered `None` accepted (not regressions).

## Root cause of #10 / #11 (paste target, Shift+click)
1. A click decided paste or copy from `model.target`, which is only refreshed when the foreground
   *window* changes (`on_foreground_changed`) or on show. The focus inside that window moves
   without one (a click into the text, an app that sets its focus a moment after coming forward),
   so the Panel kept "cannot take text" for Notepad and VS Code until a hide and show re-read it.
   Fix: read the Target at the use (`target_for_use`) and when the pointer comes onto the Panel.
2. While one of our windows holds the foreground (the Panel after a search or a hotkey show), the
   Target is a background window and its focus cannot be read, so the probe answered `None`. Fix:
   `win_logic::TargetMemory` answers with what that window had while it was in front.
3. Shift+click pasted because Slint only learns a modifier from key events sent to a focused
   window; the Panel is non-activating. Fix: `modifier_mirror.rs` tells Slint the modifiers winit
   reports on pointer events, and releases them on focus change or pointer leave.
"Regular click only copies" was 1 and 2 together; "worked once" was Shift pressed while focused.

## State at W1b's stop (2026-12-20 ~11:05 UTC, context full)
- `claude/w1-paste-target`: base 5624069 merged (244eb9d), pushed. `cargo test -p snipdeck-app --lib`
  was started cold and had not finished; bf0af14 is still uncompiled. Next: that test, gate
  `--changed`, `python3 scripts/codemap.py`, PR. build.rs fix (8fcb94c) may go first as its own PR.
- `claude/w1-panel-keyboard`: base merged locally only (not pushed); first build was OOM-killed
  before the 16G swap was added. Never compiled.
- `claude/w1-dropdown-unlock`: untouched. W1b's review note: `on_foreign` fires for late foreground
  events too, so a drop-down opened just after an app switch could be closed at once; guard
  `notify_foreign` in `foreground_hook` with "the live foreground window is not ours"
  (`!inner.is_own(GetForegroundWindow())`).
- W1b's extra #10 finding (not implemented): a drop-down's `release()` hands the foreground to the
  Target and the Panel may ask for the keyboard again before the Target has its caret back, so
  `TargetMemory::keep` can store a "no text field" probe; a settle window (~400 ms after
  `refocus_target` switched, keep the earlier text-field probe) would cover it.
- Slint detail confirmed in source: `i-slint-core` 1.18.1 `process_key_input` is the only place
  modifiers are set; the winit backend ignores `ModifiersChanged`; winit calls `update_modifiers`
  before each mouse button event on Windows, focused or not.

## Next
- PR1 (pushed, NO PR yet, gate NOT passed): the last gate run failed clippy `too_many_lines` on
  `run_use_erasing` (101/100). The last commit folds the typed-trigger check into
  `target_for_use(mode, typed)` to fix it: that commit is NOT compiled or tested. Run
  `CARGO_BUILD_JOBS=1 cargo test -p snipdeck-app --lib --locked`, then
  `GATE_BASE=<base> CARGO_BUILD_JOBS=1 scripts/gate.sh --changed`, regenerate the codemap, merge
  base 5624069, open the PR (Review: sonnet reviewer verdict is in Done above).
- PR2 `claude/w1-panel-keyboard` (worktree `scratchpad/w2`, WIP commits, never compiled): Panel
  takes the keyboard and focuses search on hotkey show (one retry), every text field asks for the
  keyboard, parked focus on a press into an unfocused Panel, Colours tab press takes it. Seven new
  tests in `crates/snipdeck-ui/tests/panel_logic.rs`. Needs: build, red/green, decision line in
  `.claude/now.md`, codemap, gate, ux-auditor, PR.
- PR3 `claude/w1-dropdown-unlock` (worktree `scratchpad/w3`, WIP commit, never compiled):
  `TargetTracker::install(on_change, on_foreign)`, `Callbacks::on_foreign_foreground`,
  `dropdown_window::dismiss_all_soon` (registry `Living`), `lock.panel_was_up` re-reveals the Panel
  in `complete_unlock`; tests in `tests/master_password.rs` and `dropdown_window.rs`. Needs: build,
  red/green, codemap, gate, reviewer, PR.
- `scripts/gate.sh --full` once before the last push; final message to @parent; `retro`.

## Blocked
- Nothing. Windows behaviour is unverified here; each PR lists the owner steps.
- Worktrees live in the scratchpad: if it is cleared, the branches are only local unless pushed.
