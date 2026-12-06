# Audit 4: library
Snapshot c7e8365d. Method: read the diff 9168f077..c7e8365d of `history.rs`, `controller/history_ctl.rs`, `editor_ctl/*`, `main_ctl/items.rs`, `main_ctl/boards.rs`, `main_ctl/editors.rs`, `panel_select.rs`, `create_ctl.rs`, `snipdeck-core/template.rs`, plus the store's trash/purge code. Read from source only: no build, no test run, nothing checked in a running app or on Windows. `fill.rs`, `list_manager.rs`, `item_editor.rs` and `text_tools.rs` changes were not read (time box).

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| H2 / library 1 | Second Ctrl+Z after a sensitive edit undoes an older snapshot of the same item | fixed | `crates/snipdeck-app/src/controller/history_ctl.rs:597-607` calls `forget_barrier`; `crates/snipdeck-app/src/history.rs:803-817` drops every older undo step and every redo step that overlaps the item; by-id undo is blocked by `peek_undo` overlap check (`history.rs:742-754`) |
| M7 / library 2 | Panel "Move to..." records no undo step | fixed | `controller/panel_select.rs:328-372` records `Action::Move` with regroup changes and shows an Undo toast |
| library 3 | Tag merge/undo match with `to_lowercase` | fixed | `controller/main_ctl/items.rs:730,738` use `snipdeck_store::name_key` |
| library 4 | Trashed list/board rows show English "List"/"Board" | fixed | `main_window.rs:1497` returns an empty string for list and board keys; no literal left |
| library 5 | List editor save with a board change: failed move leaves no undo step | fixed | `controller/main_ctl/editors.rs:346-351` records the earlier changes when the move fails |
| library 6 | Image items accept PNG only | open (accepted) | cut from 1.0, `ctx/reconcile.md` |
| library 7 | New empty tag is not an undo step | fixed | `controller/main_ctl/items.rs:605-611` records `Change::MakeTag` |
| library 8 | "Restored" toast counts selected rows | open (info) | `controller/main_ctl/items.rs:309` still `Restored { count: entries.len() }`; the restore is all-or-nothing, so the count is right for top-level rows |

## New findings

No critical or high finding. The H2 fix was re-read end to end (Ctrl+Z, toast Undo by id, Redo stack) and holds.

### library 1. [medium] Undoing an import deletes for good what was put into the imported lists afterwards
- Where: `crates/snipdeck-app/src/controller/settings_ctl.rs:875-880` (import recorded as `Change::Create` of the new boards and lists), `controller/history_ctl.rs:107-124` (`erase`), `crates/snipdeck-store/src/trash.rs:143-193` (purge of a list or board deletes every item in it).
- Scenario: the user imports a file that makes a new list. They then save into that list by a path that records no undo step: save from the clipboard (`controller/use_ctl.rs:513-535`, toast-only Undo), Recent "save to list" (`controller/recent_ctl.rs:406-466`), a saved colour (`controller/colour_ctl.rs:393`). Or they add a secret there and edit it, press Ctrl+Z and see "Undo stopped": that forgets the secret's own steps (`history.rs:803-817`) but not the import step, which names only the list. The next Ctrl+Z is "Undo import": the list is removed outright with every item in it, the later ones too. Nothing goes to the Trash.
- Evidence: `erase` trashes then purges the list; the purge cascades to all items of the list, not only the imported ones. Redo can bring it back only while the redo stack lives (any new action clears it, `history.rs:690`), and not at all when one item in the list is sensitive or the blobs pass 16 MB (`history_ctl.rs:127, 144-146`; `history.rs:773-777`).
- Why tests miss it: the import-undo tests undo straight after the import; none adds an item by a step-less path first.
- Fix direction: on undo of an import, erase only the items the import made (keep their ids in the step) and send anything else in those lists to the Trash, or trash the whole list instead of erasing when it holds items the step did not make.
- Second look: re-read `made_since` (`settings_ctl.rs:1052-1073`), `erase` and `purge_entry`. Confirmed in code. Kept at medium, not high: it needs an import in this session, a later step-less save into an imported list, and a deliberate Undo of the import.

### library 2. [medium] Ctrl+Z on a new secret item deletes it for good, with no Redo and no word about it
- Where: `controller/editor_ctl/save.rs:236-241` (new item is `Change::Create`), `controller/history_ctl.rs:144-146` (a sensitive item is never kept), `:611-614`, `history.rs:767-781` (`undone` forgets the step when nothing was kept), toast at `history_ctl.rs:623-633`.
- Scenario: the user makes a new item with Sensitive on (or duplicates a secret, `main_ctl/items.rs:202`; or imports a file with one secret in it), then presses Ctrl+Z in the list. The toast says the add was undone. Ctrl+Y does nothing: the item is not in Redo and not in the Trash. Every other delete in the app can be taken back. The same holds for a creation over 16 MB of blobs.
- Evidence: `keep_made` returns `None`, `undone(id, None)` drops the step, and the toast is the plain `Undone { action }` in both cases.
- Why tests miss it: tests cover "a secret cannot be redone" as wanted behaviour; none checks what the user is told.
- Fix direction: keep the design (no plaintext copy), but say so: a toast "Removed for good, cannot be redone" for this case, or ask before Ctrl+Z erases a creation that cannot be kept.
- Second look: the erase is deliberate (`main_ctl/items.rs:871-872`, blind-1 M14). The gap is only the silent loss of Redo. Not high: it is the user's own Undo of an item made in this session; later edits of a secret put a barrier in front of the creation step.

### library 3. [low] Quick box "More options" with text overwrites the kept draft of a half-typed new item
- Where: `controller/editor_ctl/open.rs:117-125`, `controller/editor_ctl.rs:696-731` (tick), `:753-771` (clear on Cancel/Save).
- Scenario: a new item was half typed and its window closed, so its text is kept as the New draft (`editor_ctl.rs:777-784`). Later the user types in the quick box and opens the full editor from it. The comment says the old draft "neither replaces it nor is cleared by it", but `no_draft` is not set (unlike `open_new_item_secret`, `open.rs:149`): within two seconds the tick saves the new text under the same `DraftKey::New` (or clears it at once when Sensitive is on, `editor_ctl.rs:706-714`), and Cancel or Save clears it. The older text is gone without notice.
- Evidence: `draft_key()` is `DraftKey::New` for every new item (`editor_ctl.rs:221-226`); the baseline is the empty editor (`open.rs:341`), so prefilled text counts as a change.
- Why tests miss it: tests of `open_new_item_with` (`controller/tests/panel_select.rs:366, 875, 2204`) check the fields shown, not the draft file afterwards.
- Fix direction: set `slot.no_draft = true` on this path, as the secret path does, or offer the old draft first.

## Dropped candidates
- Toast Undo on a just-added item erases it even after a later step touched it (`main_ctl/items.rs:865-875`): that is what the button says; history is pruned after.
- Delete board with "move lists to" is not one transaction (`main_ctl/boards.rs:212-225`): a failure part-way still records the lists already moved, so Undo works.
- Delete of a board's only list makes a "Default" list that Undo sends to the Trash (`boards.rs:371-378`): a stray Trash row, no loss.
- Sensitive toggle from the menu with unchanged text is a plain `Update` step, not a barrier (`save.rs:124-126`, `:416-418`): the store re-encrypts or decrypts on the flag change (`snipdeck-store/src/items.rs:648-674`), Undo just flips it back; no text is held in memory.
- Tags choice in the Panel indexes the tag tree re-read at click time (`panel_select.rs:532-546`): can only differ if tags change while the menu is open.
- Template errors are English in `snipdeck-core`: the UI uses translated texts (`wording.rs:1087-1097`).
- `{datetime:FORMAT}` copied from the help now means "no format" (`template.rs`): harmless.

## Not verified
- Nothing was built or run; toast wording and focus were read from source only.
- That `Change::Restore` of a Trash restore records everything `restore_reporting` brought back (`main_ctl/items.rs:271, 308`): the return value is unused there; not traced in the store.
- Template fill form (`fill.rs`), list manager, `item_editor.rs` (+257 lines) and `text_tools.rs` changes since audit 3: not read.
- Windows-only behaviour: none claimed.
