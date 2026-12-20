# W2 capture/clipboard/toast feedback (owner playtest 2026-12-20)

## Done
- (a) branch claude/w2-capture-toast: toast window shows while the Panel is collapsed at its edge and for capture/Explorer saves made outside Snipdeck; outside saves go to the list the Panel last showed, never a palette. Tests red then green (picker_window 24, lib 1895).
- (b) branch claude/w2-file-text-copy (worktree scratchpad/wt-copy): "Save contents to Snipdeck", text-file toast, Settings/guide copy, 6 locales. Committed wip; tests not run yet.
- (c)+(d) branch claude/w2-clipboard-exclusion (worktree scratchpad/wt-excl): CanUploadToCloudClipboard=0 and browser password pages excluded; Win+V decision in now.md, SPEC, privacy, user guide, playtest 13/13a. Committed wip; tests not run yet.

## Next
- (a) gate --changed, review (sonnet reviewer), push, PR, tell @parent.
- (b) run tests (toast_texts, explorer_save, goldens for Settings), gate, review, PR.
- (c) run platform tests, clippy 1.100.0, gate, review, PR.
- gate --full once before the final push; final @parent message; retro.

## Blocked
- Windows-only behaviour (toast window on a real desktop, Edge wallet copy, Explorer label) needs the owner's playtest.
