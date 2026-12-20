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

## Next
- PR1: `GATE_BASE=c98c8d6 CARGO_BUILD_JOBS=1 scripts/gate.sh --changed` was running (log in the
  session scratchpad `gate1.log`); then merge base 5624069, push, open the PR.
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
