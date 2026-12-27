# Audit 5: library
Snapshot dfa50fd7. Method: read the diff c7e8365d..dfa50fd7 of `history.rs`, `controller/history_ctl.rs`, `editor_ctl/open.rs`, `create_ctl.rs`, `main_ctl/{boards,editors,items}.rs`, `fill.rs`, `usecase.rs`, `snipdeck-core/template.rs`; then read whole (product part): `history.rs:420-898`, `history_ctl.rs:1-870`, the store's `trash.rs` and `triggers.rs`, the import record in `settings_ctl.rs:840-1000`, `editor_ctl/save.rs:222-460`, `text_tools.rs:175-323`. Read from source only: no build, no test run, nothing checked in a running app or on Windows.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M4 / library4 1 | Undoing an import deletes for good what was put into the imported lists afterwards | fixed | The import step now names every list and item it added (`controller/settings_ctl.rs:881-888`); `undo_targets` removes a list or board only when all that is left in it is imported, else the imported items one by one (`controller/history_ctl.rs:727-803`); a redone import is a creation again (`history.rs:855-866`); tests `history_ctl.rs:888-983`, `history.rs:925-969` |
| M5 / library4 2 | Ctrl+Z on a new secret item deletes it for good, with no Redo and no notice | fixed | A creation that cannot be kept (secret, or over 16 MB) goes to the Trash and the toast says "moved to Trash" (`controller/history_ctl.rs:627-651, 660-663`). The toast's own Undo of a step-less add still erases (`main_ctl/items.rs:890-906`): deliberate, comment there |
| library4 3 | Quick box "More options" overwrites the kept draft of a new item | fixed | `controller/editor_ctl/open.rs:125-127` sets `slot.no_draft = true` |
| library 6 (audit 3) | Image items accept PNG only | open (accepted) | cut from 1.0 |
| library4 8 | "Restored" toast counts selected rows | open (info), wider since #193 | `controller/main_ctl/items.rs:292-306`: the count is still `entries.len()`; restoring one item of a trashed board now brings the whole board back under "Restored 1". See library 1 below |

## New findings

No critical, high or medium finding. The two audit-4 mediums were re-read end to end (Ctrl+Z, toast Undo by id, Redo, second Undo) and hold. Every `trash` call in the app records a step (`grep "\.trash("`: `main_ctl/items.rs:242`, `lists.rs:117`, `boards.rs:361`, `editors.rs:485`, `panel_select.rs:154, 609`; `colour_ctl.rs:402` is the toast's own undo). No `unwrap`, index or byte slice on user data was found in the product part of `usecase.rs`, `fill.rs`, `history.rs`, `history_ctl.rs`, `create_ctl.rs`, `editor_ctl/*`, `main_ctl/{boards,items,lists}.rs`, `group_walk.rs`, `text_tools.rs`, `template.rs:1-1500` (slices there sit on `find`/`char_indices` offsets or behind `is_char_boundary`).

### library 1. [low] Undo of a Trash restore re-trashes only the row, not the list and board it brought back
- Where: `crates/snipdeck-app/src/controller/main_ctl/items.rs:262-309` (`restore`), `crates/snipdeck-store/src/trash.rs:286-330` (`restore_reporting` revives the parents and returns them).
- Scenario: board B is in the Trash (possible since #193). An item of B that was deleted on its own earlier has its own Trash row. The user restores that item: B, its lists and all their items come back; the toast says "Restored 1". Ctrl+Z (or the toast's Undo): only the item goes back to the Trash. The board the user had deleted stays live, with every trigger and pinned item in it active again. The same held for a trashed list before #193.
- Evidence: `restore` drops the return value of `b.restore_reporting(*entry)?` (line 271) and records `Change::Restore(entries)` (line 308); its inverse is `Change::Trash(entries)` (`history.rs:425`).
- Why tests miss it: restore tests undo the restore of a top-level row; none restores an item whose parent is trashed and then undoes.
- Fix for the class: in `restore`, collect what `restore_reporting` returns for every entry (dedupe) and record it: `Change::Restore(revived)` ordered item, list, board. `Change::inverse` of `Restore` gives `Trash` in the same order and `Step::undo_changes` reverses the changes, not the targets, so the item is trashed first, then the list, then the board (a list of a trashed board cannot be trashed, `codec.rs:172`). Make the toast count from the revived items (`item_count` in `history_ctl.rs:806`) or say "Board restored" when a board came back. Test: trash an item, trash its board, restore the item, undo; assert the board is trashed again and the item has its own Trash row or is inside the board's.
- Effort: S.
- Second look: read `restore_reporting`, `list_and_board` and `Change::inverse`. Confirmed. No data is lost, so low.

### library 2. [low] The paste stack keeps ids of items that no longer exist (Erase library, Empty Trash, undo of an add)
- Where: `controller/settings_ctl.rs:984` (`erase_library` resets `queue` but not `stack`), `controller/use_ctl.rs:851-854` (`end_stack` is the only clear), `controller/main_ctl/items.rs:906, 933, 953` and `controller/history_ctl.rs:699` (`prune_history` after a purge does not touch the stack), `use_ctl.rs:898` (a non-empty stack always wins over pinned and list).
- Scenario: the user marks three items for the stack, then erases the library (or empties the Trash holding one of them, or presses Ctrl+Z on the add of one). The stack bar still counts three; Paste next keeps picking an id that is gone. This is the same class as the "trashed stack item blocks the stack" finding of the other auditor, by three more routes; one fix should cover all.
- Why tests miss it: `tests/capture_stack.rs` never removes a stacked item from the library.
- Fix for the class: one function `drop_gone_from_stack` in `use_ctl.rs` that retains only ids for which `self.store.item(id).is_ok()` (live), resets `queue` when anything went, and is called from `library_changed()`; `erase_library` calls `end_stack()` instead of `queue.reset()`. Test: stack two items, trash one, erase one by undo, then `paste_next` pastes the survivor and finishes.
- Effort: S.
- Second look: no other write to `self.stack` exists (`grep "self\.stack"`). Read from source; the paste auditor owns the run-time side.

### library 3. [low] A store refusal that will always repeat (HomeBoard, LastBoard) keeps the step on top and blocks every older Undo
- Where: `controller/history_ctl.rs:466-479` (`permanent`), `:680-691` (a non-permanent error keeps the step), `crates/snipdeck-store/src/trash.rs:53-65`.
- Scenario: the case the other auditor reported (Undo of a restore or import that carried an older board fails with `HomeBoard`). What follows from it: the step is never dropped, so each Ctrl+Z tries it again, shows "failed", and no older step can be reached for the rest of the session. Redo has the same shape (`history_ctl.rs:575-577`).
- Fix for the class: add `E::HomeBoard | E::LastBoard` to `permanent` so the step is dropped with the "step lost" toast; better, in `undo_step` when the changes hold `Trash`/`Erase` of a board that the store would refuse, trash or erase the rest and leave that board (toast says the board stays). Test: build a step `Create([Board(older)])` in a store where that board is the oldest, undo, assert the history's next undo is the step before it.
- Effort: S.
- Second look: `permanent` is the only gate; no other code drops a failing step.

### library 4. [low] Explorer "Save to Snipdeck": a failure part-way leaves the earlier files saved with no Undo step, no count and no refresh
- Where: `controller/create_ctl.rs:341-365`.
- Scenario: five files are sent from Explorer; the third write fails (disk full, library busy). Two items are already stored. The toast says only that it failed; the two items are not in the history, the lists are not refreshed (`library_changed` is in `finish_create`, which is not reached), and a retry saves them a second time.
- Why tests miss it: `tests/explorer_save.rs` has no failing store.
- Fix: on `Err`, `break` instead of `return`; when `made` is not empty call `finish_create` with the rest counted as skipped (the "some files" toast), else show `failed()`. Or run the loop inside `store.atomically`. The same shape is worth a look in the drop/paste-files path that `finish_create` serves (`create_ctl.rs:200-310`). Test: a store that fails the second insert; assert one history step naming the first item.
- Effort: S.

### library 5. [info] A code taken from an item in the Trash is not given back when the delete is undone
- Where: `crates/snipdeck-store/src/triggers.rs:139-149` (a trashed holder's row is deleted), `controller/history_ctl.rs:322-332` (`Restore` restores rows only).
- Scenario: delete board B (its items hold `;sig`), give `;sig` to another item, undo that edit, undo the board delete: the item in B is back without its code and nothing says so. Existed for single trashed items before #193; a board delete now does it to many items at once. The rule "a trashed holder's claim gives way" is written in the code, so this is a note, not a defect: a line in the toast or the user guide would do.

## Checked and found sound (changed since audit 4)
- Board delete (#193): the app guard (`main_ctl/boards.rs:205-209`, `editors.rs:476-480`) and the store guard (`trash.rs:53-65`) agree; a new board or list is recorded as `Change::Restore`, so its Undo trashes and never erases (`editors.rs:385-388, 432-435`); Undo and Redo of a board delete are `Restore`/`Trash` of the one board row and bring lists and items with it. Items, triggers, pinned rows and searches of a trashed board are filtered by the board's flag (`snipdeck-store/src/items.rs:33`, `triggers.rs:21-23`, `codec.rs:159-186`), and a sensitive item in the Trash gives no content (`trash.rs:83-93`). `start_board`, `default_list` and `board_list` fall back when their board or list is trashed (`boards.rs:110-115`, `capture.rs:52-69`).
- Date format (#191): the one paste request (`controller/use_ctl.rs:1201`), the fill form (`use_ctl.rs:355-356`), the editor preview (`editor_ctl.rs:391`) and the engine (`template.rs:1273-1293`) all take the setting; an offset keeps it; an explicit format wins; an invalid stored pattern falls back to the locale (`template.rs:608-620`); `shifted` cannot panic on a huge offset (`template.rs:316-320`).
- Formatted rows (#190): `use_formatted_text` writes a clipboard payload only (`controller/symbol_ctl.rs`); nothing is stored in the library.
- Sensitive items in history: an edit of a secret is a `Barrier` with no text (`editor_ctl/save.rs:417-428`); `keep_items` refuses a secret (`history_ctl.rs:144-146`); the history is never written to disk.

## Dropped candidates
- Undo of a creation after Redo uses `Erase` with the snapshot of the first Undo (`history.rs:799-812`, non-import steps stay `Recreate`): every later change to the item is a later step and is undone first; only use counts could differ.
- An older `Update` step holds the plain text of an item made Sensitive later: in memory only, and a secret's next text edit drops those steps (`history.rs:837-851`).
- Toast Undo of a save that made a list erases the list (`main_ctl/items.rs:893-896`): needs another save into the new list while the first toast still shows, and a new save replaces the toast.
- Delete of a board's only list makes a list that Undo trashes with anything saved into it since (`boards.rs:340-348`): it goes to the Trash, no loss (same as audit 4).
- A new board dated before the home board after the system clock was set back becomes "home": needs a wrong clock; the other auditor's home-board finding covers the rule.
- `tags.created` in the item editor are inserted without a history change (`editor_ctl/save.rs:283-285`): Undo of the edit leaves an empty tag; cosmetic.
- Case-insensitive find walks characters, regex replace uses `captures_at` at a match start (`text_tools.rs:209-300`): no slice off a character boundary.

## Not verified
- Nothing was built or run; toast wording, focus and the stack bar were read from source only.
- That the Panel and Main window leave a trashed board at once (selection, open list): `library_changed` was not traced; the main-window auditor's area.
- `MomentFormat` settings UI and `moment_format.rs` (436 new lines) were not read, only their use in the paste and the preview.
- `fill.rs` beyond the format hand-over, `list_manager.rs`, `group_ctl.rs` undo steps, `sort.rs`, `search.rs`, `view_filter.rs`: unchanged since audit 4 and not re-read (time box).
- Windows-only behaviour: none claimed. Explorer "Save to Snipdeck" (library 4) reaches this code only on Windows: unverified on Windows.

## Files read
`crates/snipdeck-app/src/history.rs`, `controller/history_ctl.rs`, `controller/main_ctl/{boards,editors,items,lists}.rs` (parts), `controller/create_ctl.rs:322-430`, `controller/editor_ctl/save.rs:222-460`, `controller/editor_ctl/open.rs` (diff), `controller/settings_ctl.rs:840-1000`, `controller/use_ctl.rs:800-945`, `controller/toast_ctl.rs:215-240`, `usecase.rs` and `fill.rs` (diff), `capture.rs:52-92`, `group_walk.rs:55-80`, `item_preview.rs:120-228`; `crates/snipdeck-core/src/template.rs` (diff, 316-320, 1055-1068, 1255-1362, 1475-1492), `text_tools.rs:175-323`; `crates/snipdeck-store/src/trash.rs`, `triggers.rs:15-160`.
