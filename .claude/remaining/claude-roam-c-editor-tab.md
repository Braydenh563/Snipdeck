# claude/roam-c-editor-tab

## Done
- A: item editor form stops short at large text. Test `item_editor_scrolls_to_its_real_end_at_225`.
- B: palette highlight jumps to the row under a resting pointer. Test in main_window_logic.
- C: `{choose:...}`, no remembered answer, tick in the Ask bar, Save asks only for the named words (test seen failing without the fix).
- M22: a deleted suggestion is marked before it is sent empty (fill_window, three tests seen failing).
- Merged claude/p6-interface a944cfc5. clippy 1.100.0 --all-targets passed once, on the uncommitted hub3-train-2 merge tree.

## Blocked: needs the owner's decision
- The PR conflicts with its base. Merging origin/claude/compassionate-pascal-pod8ux or hub3-train-3 (56480fea) is not done: both bring the same change to `controller/tests/panel_select.rs` that got the hub3-train-2 merge commit blocked here: the VibeGuard hook blocks it for a "GitHub token" in `controller/tests/panel_select.rs`. These are three made-up `ghp_abcdef...` fixtures, already on every branch. Auto mode refused a rewrite of the fixtures. The owner allows the commit, or makes it themselves.
- Resolutions used for hub3-train-2 (same conflict list as the base): both sides' tests and i18n rules; `SentenceTexts.join-stopped` with the plural "All {n} pasted"; `protect_typed_text` then `select_restored`; main_window.rs had two `drag` helpers (one renamed); regenerate .pot and CODEMAP after `git add`; rerun and view the five settings goldens.

## Next
- Independent review of the UI changes (M22 and the Ask bar).
- Scroll the Ask bar's "Not saved" line into view.
- snipdeck-ui builds only with the swapfile from docs/HANDOVER.md on; full test runs need about 30 GB free.
