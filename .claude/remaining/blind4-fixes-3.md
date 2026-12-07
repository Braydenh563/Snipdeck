# blind4-fixes-3 handover (written at the 150k ceiling; continues blind4-fixes-2)

## State
- Branch claude/blind4-fixes-2 (pushed, head = latest commit; base claude/compassionate-pascal-pod8ux). NO PR yet. Base not re-merged since 86c0d71.
- PR #134 (claude/blind4-fixes-1) is 8/8 green at dde0fcf (hub told). Its Review was filled by the hub. Nits left for a later batch: `typing-start` stays set if focus() does not change focus; stacked footer layout has no layout test.
- Worktree ../sd134 (branch claude/blind4-fixes-1) exists; delete with `git worktree remove ../sd134` if unused.

## Passed
- `cargo clippy -p snipdeck-app -p snipdeck-ui --all-targets --locked -D warnings`: clean (after fixing 3 lints in main_binding.rs, committed e595936).

## Not run / in flight
- `cargo test -p snipdeck-app --lib frame` and `--test main_controller back_from`: were running via scratchpad run.sh (logs /tmp/claude-0/s/625927766118/scratchpad/frame.log, mc.log). The container reboots when idle and kills background jobs: rerun them in the foreground.
- Whole snipdeck-ui suite: not run. Goldens for M2 (selected bar 4 px) and Menu focus may change. Bless with UPDATE_GOLDEN=1, then prune rewrites with no pixel diff (scratchpad prune.py logic: compare to HEAD, git checkout files whose diff bbox is None); also revert diffs outside the changed area. Local goldens differ from CI for main-*, library-chips-*, symbols-styles-320-*, palette-*, item-editor-new-errors-light (env drift): do NOT commit those.
- M4 red check (a_welcome_help_button_shows_its_tip fails without the TipLayer fix): not done. Revert onboarding.slint TipLayer temporarily, run the test, expect failure, restore.
- Then: merge origin/claude/compassionate-pascal-pod8ux, cargo fmt --all, python3 scripts/codemap.py, python3 scripts/i18n.py check, scripts/gate.sh, open PR into claude/compassionate-pascal-pod8ux, Opus reviewer (name model) fills "## Review", one push per batch, message hub with head SHA at 5/5 green.

## Queued (new branch claude/blind4-fixes-3)
- M6: DROP (polish-2, Fable, handles it).
- M10: the Language row stays visible (settings search).
- H3: only with a real repro (width / text scale); #134's test did not reproduce it.

## Environment notes
- Needs `fallocate -l 24G /tmp/swapf; chmod 600; mkswap; swapon` after each reboot; CARGO_BUILD_JOBS=1. A cold clippy build took 44 min.
- A PATCH of a PR body from here was denied by the permission classifier once; the hub edits PR bodies.
