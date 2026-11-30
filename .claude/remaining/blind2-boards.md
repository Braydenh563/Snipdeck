# blind2-boards remaining work

## Done
- H2 (tag typed in New tag): committed on Save, Add button, "New tag..." opens expanded and focused.

- H10: undo of a creation (add, paste, Ctrl+D, backup restore) erases outright and is not redoable (Change::Create/Erase); Undo keeps what it erased whole (Change::Recreate) so Redo makes it again with the same ids; the Delete forever toast offer is removed; the delete-list dialog names the list that keeps the items (restore from Trash still returns the list empty, by design now named).
- M12: one list name per board (NameError::ListTaken).

## Next
- M13, M15, M19, L8, L11, L14; lib tests + clippy; i18n extract + translations.

## Blocked / unverified
(none yet)

## M13 done
Board manager sized to rows (fit-height, 420..640), keeps focus on the list after an action, Ctrl+Z / Ctrl+Y route to undo/redo, counts lead the sub-line.
Golden board-manager-light changed (crop in .claude/audit/blind2-boards/); dark and delete goldens not reached by the test (it stops at the first failure), same sub-line change expected. Pixel size on Windows unverified.

## M15 done
Hovering the number cell shows an "Alt+N" tooltip (item-card.slint over-number); test hovering_a_cards_number_names_the_key_alt_and_the_digit.

## Next
M19, L8, L11, L14, i18n extract/translate/check, codemap, lib tests for Change::Create/Erase.

## M19 done
PanelModel::refresh keeps the selection on its item (not its row number) when a sort or edit moves it; test a_refresh_keeps_the_selection_on_the_same_item_when_the_sort_moves_it. The scroll offset was already kept (models refresh in place). Tester-only report, original jump not reproduced; unverified in the running app.
Also: panel_select test paste_create... expects redo after undoing a creation (restored).

## L11 done
Details pane leaves out "Formats: Text" when plain text is the only format (test the_detail_pane_names_formats_only_when_there_is_more_than_plain_text). Settings text no longer says "pinned Panel" / "the pin": it says "kept open" / "Keep Panel open", so "pin" means only an item. The Panel header button keeps the pushpin icon (icon unchanged, unverified visually).
i18n: 5 new/changed strings translated in 6 locales; check --strict passes. CODEMAP regenerated.

## Done in the follow-up
- L14: Move to board... in the sidebar list menu and the palette (Command::MoveList), shared helper move_list_to_board; 6 locales translated.
- H10 restore: restoring a deleted list from Trash names the list that kept the items (ListRestored toast; plain message when the delete step is not in history).
- Review fixes: creation undo prunes redo; New tag on an open editor expands More options and focuses the field; Save keeps a refused new tag; board manager fit height never below the minimum window height, focus-list only after its own actions.
- Golden crops: 8 changed goldens cropped in .claude/audit/blind2-boards/ (rendered with SNIPDECK_SHOTS_DIR, no bless). CODEMAP regenerated.

## Not done
L8 (split-button New, Main beside Panel, double-click setting): not started.
Goldens are NOT blessed: the owner decides (board-manager x3, deck-parts x2, item-editor x3).

## Redo of a creation fixed
Undo of a creation erases outright and keeps a snapshot (items, blob bytes up to 16 MiB, trigger, tags, spot, group; lists and boards with their items). A creation with a sensitive item or too many bytes is forgotten at Undo (no redo), as before. b8fee32 pruning removed.

## H10 restore (replaces the "names the list that kept them" toast) and M19 test
- Store v17: table list_kept_items (list, item, kept_in, position); TrashRepo::keep_list_items / list_kept_items. Deleting a list records the items it handed over; restoring it moves back those still live in the receiving list (recorded in the same Undo step), toast "Restored list X with its N items" or "with 5 of 7 items; 2 had moved". Old records (no rows) keep the ListRestored kept_by fallback. Items trashed with the list come back with it already.
- M19: test the_list_keeps_its_scroll_offset_after_a_save_and_after_a_move (panel_window.rs) passes without a code change; original jump still not reproduced in the running app.
