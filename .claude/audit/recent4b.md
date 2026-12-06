# Audit 4: recent changes, part 2
Snapshot c7e8365d. Method: read from source only (no cargo, no app run; every UI statement is "read from source"). Read the diff 9168f077..c7e8365d of `fill_binding.rs`, `template_fill.slint`, `unlock_binding.rs`, `quick-add.slint`, `text_tools.rs`, `item_editor.rs`, `tab.slint`, `item-card.slint`, the second half of `panel.slint`; in full `closed_window.rs`, `main_binding/list_manager.rs`, `main_ctl/list_manager.rs`, `list_manager.slint`, the first 250 lines of `main_ctl/boards.rs`, the delete/clear parts of `board_manager.slint`; the quick-add, fill and sensitive-toggle paths in `use_ctl.rs`, `editor_ctl/open.rs`, `editor_ctl/save.rs`. Every added non-test Rust line in the range was scanned for `unwrap`/`expect`/index/subtraction: all hits are guarded (listed under Dropped). Checked against `ctx/pr119.diff`, `ctx/pr121.diff`, `ctx/reconcile.md` and the other `*4.md` files: nothing below is covered there (PR #121's "New tag…" is the Main command palette entry, not the Panel Tags menu).

## Earlier findings
Not re-checked here (done by the first recent-changes auditor, `recent4.md`).

## New findings

### recent-b 1. [medium] Quick box: the typed text is thrown away when an item editor is already open (More options, Ctrl+Shift+Enter, a broken template, a too-long title)
- Where: `crates/snipdeck-ui/ui/components/quick-add.slint:61-66` (`more()`), `:69-77` (`submit()`), `crates/snipdeck-app/src/controller/editor_ctl/open.rs:89-91`, `crates/snipdeck-app/src/controller/use_ctl.rs:564-567, 585-591`
- Scenario: an item editor is open (say, an edit left half done). The user opens the Panel, Ctrl+N, types a note and presses "More options" (or Ctrl+Shift+Enter). The old editor comes to the front, the quick box is empty and folded, and the note is nowhere. The same happens on Enter when the text is a template that does not parse or the title is too long: `quick_add` hands the text to the editor instead of saving it.
- Evidence: `more()` calls `full-editor(...)` and then always `reset()` and folds. The host's `open_new_item_with` starts with `if self.raise_item_editor() { return; }`: the text is dropped, no toast. The secret-paste path next to it (`open.rs:132-135` doc) shows a toast for the same case; this path does not. The reset in `more()` is new in this range (blind test 1 fix "the editor has the draft now"); before it the box kept its text.
- Why tests miss it: the tests of `open_new_item_with` (`controller/tests/panel_select.rs:366, 875, 2204`) start with no editor open; the Slint test checks only that the box folds.
- Fix direction: let the host answer whether it took the text (a bool from `full-editor`/`create`), and reset the box only then; or, with an editor open, keep the box and show a toast.
- Second look (not a high, done anyway): the editor is its own window and not modal; `raise_item_editor` exists because actions do arrive while it is open. Loss is of text just typed, with no trace. Needs an open editor, so medium.

### recent-b 2. [medium] Quick box with "Sensitive" on stores the item in plain text first, and leaves it plain when an item editor is open or the key cannot be opened
- Where: `crates/snipdeck-app/src/controller/use_ctl.rs:592-630`, `crates/snipdeck-app/src/controller/editor_ctl/open.rs:165-178`, `crates/snipdeck-app/src/controller/editor_ctl/save.rs:376-397`
- Scenario: the user types a password in the quick box, turns Sensitive on, presses Enter. (a) With an item editor open somewhere: toast "Saved", the item is stored and shown unmasked, not sensitive; nothing says so. (b) With a master password set and the library locked: the item is stored plain, then the editor opens on it with a failure banner; closing the editor leaves the plain item.
- Evidence: `quick_add` saves with `capture_as` (no sensitive flag), then calls `toggle_item_sensitive(item)`. That function returns at once when `raise_item_editor()` is true; otherwise it runs the editor's save, whose `ensure_key` fails on a locked master-password library (`unlock_key_ring(&ring, None)`), and `item_editor_save` keeps the editor open (`save.rs:59`). In every case the text is first written unencrypted (row, preview, search index) and only then re-saved.
- Why tests miss it: quick-add tests run with no editor open and an unlocked key.
- Fix direction: save the item as sensitive in one step (as `save_item` does for a new item: `ensure_key`, then insert with `sensitive`), and when that cannot be done open the editor with the text and Sensitive on, storing nothing.
- Second look: `open.rs:166-168` re-read: nothing after the early return touches the item. Not high: (a) needs an open editor, (b) is shown to the user. This path was not changed in this range; no earlier audit file names it.

### recent-b 3. [low] Quick box: the text is cleared before the save is known to have worked
- Where: `crates/snipdeck-ui/ui/components/quick-add.slint:69-77`, `crates/snipdeck-app/src/controller/use_ctl.rs:572-581, 633-640`
- Scenario: the save fails (store error, text over 5 MB, no list): a toast says so, but the box is already empty and folded.
- Evidence: `submit()` calls `create(...)`, then `reset()` whatever happened; `quick_add` returns `false` after a toast and the bool is not sent back to the window.
- Fix direction: as finding 1, reset only on success.

### recent-b 4. [low] Panel Tags menu: "New tag…" with several rows selected tags only the clicked row
- Where: `crates/snipdeck-app/src/controller/panel_select.rs:531-546`, `crates/snipdeck-app/src/binding.rs:663-668`
- Scenario: select five rows, open Tags on one, choose "New tag…". Every other row of that menu acts on all five; this one opens the item editor of the one row on its tag field, so the new tag lands on one item.
- Evidence: `choose_tag` clears `menu_targets` and returns `Effect::EditItemTag(id)` with one id; the tag rows use `menu_targets.clone()`.
- Fix direction: hide the row while more than one item is the target, or make the tag and put it on all targets.

### recent-b 5. [info] Tab in the Code/Template editor with a selection inside one line replaces the selection with four spaces
- Where: `crates/snipdeck-app/src/item_editor.rs` `indent_selection` (the `!outdent && !multi` branch); test `tab_indents_and_shift_tab_outdents` pins it.
- Tested and the same as common code editors; Ctrl+Z undoes it. Noted only because it removes text on a key that otherwise moves focus.

## Dropped candidates
- Fill form window freed inside its own callback (`fill_binding.rs:194`, `sync` at `:87`): `Shell::release` hands the window to `closed_window::let_go`, which drops it on the next turn (`closed_window.rs:37-42, 103-105`).
- Fill form state after release: `shown` is set to `None` on both close paths, so the next form is a `new_form` and takes its own height; `size` is only compared after that.
- Fill form: answers lost when the paste fails after submit: unchanged since audit 3, not re-reported.
- Unlock window released while a password step runs: the close handler cancels first (`unlock_binding.rs:229-235`); the result reaches a weak handle. The slot is emptied only if the window is still hidden (`closed_window.rs:86-93`).
- List manager: delete while rows change: the dialog closes when the rows differ (`list_manager.rs:77-81, 107-109`); a row index is turned into an id from the rows last shown.
- List manager keys: every `lists[cursor]` is behind a length check (`list_manager.slint` key handler); an empty model clamps the cursor to 0.
- Board delete fallback `-1` (delete the contents) when no move target (`board_manager.slint:394`): `choices` holds every other board and delete is off with one board, so the fallback is not reached.
- "Clear board" acts on one click: items go to the Trash with an Undo toast (`boards.rs` `main_clear_board`); owner-kept feature (#105).
- Deleting the start board: `start_board()` falls back to the first board.
- `text_tools.rs` find/replace: regex errors give no match and `invalid_pattern`; empty matches dropped; all slices are at match or char boundaries; plain replace does not expand `$`.
- `item_editor.rs` `open_placeholder`, `complete_placeholder`, `indent_selection`: caret clamped to a char boundary; the position map cannot go below zero (each line removes at most `pos - start`).
- Indexing added in the range: `binding/colours.rs` `lists[i]` (after `cmp`), `rows[at]`/`pics[at]` (from `position`), `editor_binding.rs` `parts.len() - 1` (after the empty check), `binding.rs` `whole[..cut]` (from `char_indices`).
- Row tooltips showing a secret: `row_tip` returns "" for a sensitive item (`binding.rs:2530-2533`) and the card also drops it (`item-card.slint` `tip-text`).
- Panel "All lists" menu not closed on some path: closed by Esc, outside click, choice and dismiss, like the New and Pinned menus.
- Tab strip `overflowing` loop: it compares the strip's preferred width with the bar width, not with the scroll area that the buttons shrink.
- Empty-list buttons swapped (New item first, Save from clipboard second): handlers were swapped with the labels (`panel.slint:2947-2968`).
- Split New button: both halves have a role, a name and Enter/Space; the arrow no longer opens on Down (not a blocker).

## Not verified
- Nothing was built or run. Findings 1 to 3 are code-path certain; what the user sees (focus, which window comes forward) is read from source.
- Master-password window (`master_password.slint`, `master_password.rs`, `master_job.rs`): no change in the range, so not re-read; only the Unlock window's release-on-close change was read.
- The blind1/blind2/blind3 fix merges were checked through the files above and the panic-pattern scan, not commit by commit. Not read: `main_binding.rs` diff beyond the manager wiring, `empty_state.slint`, `onboarding.slint`, `form.slint`, `history_ctl.rs` (library auditor read it), `fancy.rs`, palettes UI, the `.po` files (strict check passed for part 1).
- Board manager sync on the Rust side (`main_binding.rs` board rows, `board_manager_acted`) was read only at the callbacks.
- All Windows-only behaviour: unverified on Windows.
