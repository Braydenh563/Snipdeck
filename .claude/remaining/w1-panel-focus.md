# w1-panel-focus remaining work

## Done
- #220 build tokens, #221 paste target (#10/#11), #224 drop-down + unlock (#5): merged.
- #230 Panel keyboard (#8.1, #17 focus, #22, text-field Ctrl+V/C): open, head on `claude/w1-panel-keyboard`.

## Next
- Watch #230 CI; fix at root cause if red.

## Open notes (from the #230 review, not changed)
- `take-typing` moves focus to search on every show, also a repeat "Open Panel" over a draft.
- `overlay-open` in panel.slint does not list the Colours drop-down or rename.
- No test drives the winit hook in main.rs (`press_without_keyboard`) or the activate retry timer.

## Blocked
- Windows behaviour is unverified until the owner runs the steps in the PR.
