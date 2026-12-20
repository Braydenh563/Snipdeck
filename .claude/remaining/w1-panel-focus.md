# w1-panel-focus (playtest 2026-12-20: #5, #8.1, #10, #11, #17 focus, #22, Styles find/replace, unlock)

## Done
- Diagnosis (see PR bodies).
- PR1 `claude/w1-paste-target`, in progress: remembered Target probe (`win_logic::TargetMemory`),
  use-time Target read (`run_use_erasing`, symbols, recents, Panel pointer-enter), modifier mirror
  for a Panel without the keyboard (`modifier_mirror.rs`, wired in `main.rs`).

## Next
- PR1: build, tests, Windows-target check, gate, reviewer, PR, message hub.
- PR2 `claude/w1-panel-keyboard`: Panel takes the keyboard and focuses search on every show path
  (retry once like popups); every text field asks for the keyboard (generic
  `TextInputInterface.text-input-focused`), focus parked on a press into an unfocused Panel so a
  re-click of the same field is a focus change; Colours tab click takes the keyboard.
- PR3 `claude/w1-dropdown-unlock`: Panel drop-downs close on app switch; Panel re-shown and
  focused after a successful unlock.

## Blocked
- Nothing. Windows behaviour is unverified here; each PR lists the owner steps.
