# claude/roam-c-editor-tab

## Done
- A: item editor form stops short at large text. Test `item_editor_scrolls_to_its_real_end_at_225`.
- B: palette highlight jumps to the row under a resting pointer. Test in main_window_logic.
- C: `{choose:...}`, no remembered answer, tick in the Ask bar, Save asks only for the named words (test seen failing without the fix).
- M22: a deleted suggestion is marked before it is sent empty (fill_window, three tests seen failing); a held Enter does not send it.
- A refused Save scrolls the Ask bar's "Not saved" line into view.
- Merged claude/p6-interface a944cfc5.

## Base merge: left to the hub
- Merging origin/claude/compassionate-pascal-pod8ux or hub3-train-3 is not done here; the coordinator says the hub joins the branch. The hub3-train-2 merge commit was blocked by the VibeGuard hook ("GitHub token": three made-up fixtures in `controller/tests/panel_select.rs`), and auto mode refused a rewrite of the fixtures.
- Notes for that merge: both sides' tests and i18n rules; `SentenceTexts.join-stopped` with the plural "All {n} pasted"; `protect_typed_text` then `select_restored`; main_window.rs had two `drag` helpers (one renamed); regenerate .pot and CODEMAP after `git add`; rerun and view the five settings goldens. `TemplateErrorKind::NoOptions` now has a `choose` flag.

## Next
- Independent review found, left unfixed: an emptied field that is off screen is marked where it is not seen; an open Ask bar question is dropped when the item's kind changes.
- claude/roam-c-unlock (not started): from claude/hub3-train-3, the lock button unlocks while locked (tooltip and accessible name Unlock), Main shows plainly that Snipdeck is locked, editing a titled template starts in the text; the search note is in PR #288, do not rebuild it. Source: docs/reviews/blind-round-7/a-retest.md on claude/blind-7-a.
- snipdeck-ui builds only with the swapfile from docs/HANDOVER.md on; full test runs need about 30 GB free.
