# W2 capture/clipboard/toast feedback (owner playtest 2026-12-20)

Base: claude/compassionate-pascal-pod8ux at 5624069 (merged into all three branches). No PR opened yet.

## Done
- (a) claude/w2-capture-toast (main checkout): toast window while the Panel is collapsed and for outside capture/Explorer saves; outside saves go to the list the Panel last showed, never a palette. picker_window 24 green, lib 1895 green, red confirmed by reverting the rule. Sonnet review: no blockers; fixed stale quick_capture doc, added controller test `a_save_while_the_panel_shows_a_palette_goes_to_an_ordinary_list_and_names_it` (NOT YET RUN). Left: queue_toast does not carry `outside` (only start-up notices use it).
- (c)+(d) claude/w2-clipboard-exclusion (worktree scratchpad/wt-excl): CanUploadToCloudClipboard=0 and browser password pages excluded; snapshot reads markers from the open clipboard; Win+V "no sync" decision in now.md/SPEC/privacy/user guide/playtest 13, 13a. clipboard_watch tests 7 green; `cargo check` and stable clippy for x86_64-pc-windows-gnu green. Sonnet review: no blockers, findings applied.
- (b) claude/w2-file-text-copy (worktree scratchpad/wt-copy): "Save contents to Snipdeck", toast AddedFileText, Settings/guide copy, 6 locales (i18n check --strict clean). Tests running (background).

## Next
- (a): run lib test explorer_save, `cargo +1.100.0 clippy --workspace --all-targets --locked -- -D warnings` (clippy component now installed), scripts/gate.sh --changed (GATE_BASE=5624069), PR, subscribe, send_message @parent.
- (b): read test results, goldens for Settings (bless, view diffs), codemap, gate, reviewer (sonnet), PR.
- (c): codemap, gate --changed in the worktree, PR.
- gate --full once before the final push; final @parent message; retro; remove worktrees (not branches).

## Blocked
- Windows-only behaviour needs the owner's playtest (items 13, 13a, 35-46).
