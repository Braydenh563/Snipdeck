# Library audit 3 (snapshot 9168f077)

## Scope and method (files read, what was not verified)

Area: items, lists, boards, tags, pinned, trash, search, sort and grouping, bulk acts, reorder, undo/redo,
templates and the fill form, editor logic, duplicate detection, one item on every surface.

Source was read only from the snapshot of `origin/claude/compassionate-pascal-pod8ux` at 9168f077. Paths
below are relative to `crates/` in that snapshot. Line numbers marked `~` are within a few lines.

Read in full or in the ranges that matter:
`snipdeck-app/src/controller/history_ctl.rs`, `snipdeck-app/src/history.rs`,
`snipdeck-app/src/controller/editor_ctl/save.rs`, `snipdeck-app/src/controller/editor_ctl.rs` (470-700),
`snipdeck-app/src/controller/panel_select.rs`, `snipdeck-app/src/controller/main_ctl/items.rs`,
`snipdeck-app/src/controller/main_ctl/editors.rs`, `snipdeck-app/src/controller/main_ctl/lists.rs` (160-370),
`snipdeck-app/src/controller/group_ctl.rs` (56-215), `snipdeck-app/src/main_window.rs` (parts),
`snipdeck-app/src/index_cache.rs`, `snipdeck-app/src/fill.rs`, `snipdeck-app/src/duplicate.rs`,
`snipdeck-app/src/item_editor.rs` (parts), `snipdeck-core/src/search.rs`, `snipdeck-core/src/search/query.rs`,
`snipdeck-core/src/sort.rs`, `snipdeck-core/src/template.rs` (selected ranges), `snipdeck-store/src/items.rs`,
`snipdeck-store/src/tags.rs`, `snipdeck-store/src/trash.rs`, `snipdeck-store/src/triggers.rs`,
`snipdeck-store/src/fts.rs`, `snipdeck-ui/ui/template_fill.slint` (skim), and the test
`snipdeck-app/tests/editor_controller.rs` (760-820).

Open branches checked for every open finding: `origin/claude/dropdowns` (#37), `template-help` (#34),
`boards-manage` (#36), `boards-drag`, `ci-split` (#38) have no diff from the snapshot in the files named in
the findings. `edge-polish` shares no merge base with the snapshot and its content is far older (843 files
differ; its `history_ctl.rs` has no barrier and its Panel move is also unrecorded), so it fixes nothing here.
`claude/perf-lag` and `claude/symbols-math-runes` are not on the remote and could not be checked.

Not verified: nothing was run (no cargo, no tests, no app). Every finding is from reading code. The running
UI, layout at 100% and 225%, high contrast, screen-reader output and all Windows-only behaviour are
unverified. `python3 scripts/i18n.py check --strict` was run in the snapshot and exits 0.

Not read: `group_ctl.rs` outside 56-215, `panel_ctl.rs`, `use_ctl.rs`, draft and autosave code
(`editor_ctl.rs` after 700, `editor_ctl/open.rs`), `view_filter.rs` beyond the filter rule, the template
date and calc modules in depth, the tag manager and filter Slint files.

Findings already in `recent3.md` (diff b20e19eb..9168f077) are not repeated here.

## Earlier findings: status

| id / title | status | evidence |
|---|---|---|
| LIBRARY-1..9, 51..54 search (two pipelines, fields, operators, folding, caps, removal cost, FTS) | fixed | `snipdeck-core/src/search.rs` is one pipeline with trigger, tag and list fields; `search/query.rs` operators, phrases, negation, 256-char and 32-term caps; `swap_remove` at `search.rs:~275`; trigram FTS in `snipdeck-store/src/fts.rs` |
| LIBRARY-10 tag filter rule | fixed | `snipdeck-app/src/view_filter.rs:29-39` |
| LIBRARY-11 sort keys | fixed | `snipdeck-core/src/sort.rs:14-22` (Name, Created, Modified) |
| LIBRARY-12 sorted list loses group headers | fixed | test at `snipdeck-app/src/main_window.rs:~2015` |
| LIBRARY-13 optional field syntax | fixed | `snipdeck-core/src/template.rs:~1850` |
| LIBRARY-14 required check ignores disabled sections | fixed | `snipdeck-app/src/fill.rs` `missing()` filters on `enabled` |
| LIBRARY-15 month and day names per language | fixed | `snipdeck-core/src/template/locale.rs:~51` |
| LIBRARY-16 date format codes | fixed | `template.rs:94, 364` (`%-d`, `%_d`, `%V`, `%G`, `%Z`, `%q`) |
| LIBRARY-17 time format | fixed | `template.rs:~1646` |
| LIBRARY-18 date picker | fixed | `fill.rs` `pick_date`, locale-order parse, month grid |
| LIBRARY-19 escapes in arguments | fixed | `template.rs:920-1010` |
| LIBRARY-20 prompt identity | fixed | `template.rs:~962` `prompt_key` |
| LIBRARY-21 limits | fixed | `template.rs:132-135` (64 prompts, 16 offsets) |
| LIBRARY-22 choice default | fixed | `PromptKind::Choice { default }`, `*` marker |
| LIBRARY-23 snippet, selection, key, calc | fixed | `template.rs:154-165` |
| LIBRARY-24 regional formats | fixed in code, Windows unverified | `template/locale.rs:6` (`Locale::with_regional`); call site not traced |
| LIBRARY-25 transforms | fixed | `snipdeck-core/src/transform.rs:26-33` |
| LIBRARY-26 remove formatting | fixed | `editor_ctl.rs:~633`, tests `editor_controller.rs:~760-795` |
| LIBRARY-27 undo of a sensitive edit | partly fixed | the barrier step exists (`save.rs:420-427`); see finding 1 |
| LIBRARY-28 partial save overwrites fields | fixed | `save.rs` `Fields::merge_onto` |
| LIBRARY-29 text tools, large-text viewer, image editor | partly fixed | text tools built (`text_tools.rs`); the viewer and image editor are marked "Not built yet" in `docs/SPEC.md:107` |
| LIBRARY-30 image items accept PNG only | still open (accepted, documented) | `snipdeck-app/src/item_editor.rs:555-556` (`SourceNotPng`); `docs/SPEC.md:107` |
| LIBRARY-31 link without scheme | fixed | `item_editor.rs:355-369` |
| LIBRARY-32 duplicate detection | fixed | `snipdeck-app/src/duplicate.rs`, `save.rs:175-184` |
| LIBRARY-33 duplicate title | fixed | `main_ctl/items.rs:~170` `copy_title` |
| LIBRARY-34 new item placement | fixed | `save.rs:215-229` |
| LIBRARY-35 tag delete has no undo | fixed | `main_ctl/items.rs:745-756` |
| LIBRARY-36 undo failure handling | fixed | `history_ctl.rs:373-430` |
| LIBRARY-37 Panel bulk acts not recorded | partly fixed | colour is recorded (`panel_select.rs:355-371`); move is not, see finding 2 |
| LIBRARY-38 list and board edits not undoable | fixed | `Change::Rewrite`, `MoveList`, `MoveBoard`, `Restore`; `prune_history` |
| LIBRARY-39 purge and history | fixed | `history.rs` `purge` |
| LIBRARY-40 toast Undo undoes the wrong step | fixed | `history.rs` `peek_undo`, `Step::overlaps` |
| LIBRARY-41 history limit not told | fixed | `snipdeck-ui/ui/shortcut_texts.slint:18` |
| LIBRARY-42 group colour vs filter | fixed | `group_ctl.rs:~96` `GroupColourFilter` |
| LIBRARY-43 groups (nesting, colour, carried on move) | fixed | `group_ctl.rs`, `history_ctl.rs` `regroup` |
| LIBRARY-44, 45 trigger end and case | fixed | `snipdeck-core/src/trigger.rs:21, 53, 216` |
| LIBRARY-46 list as text | fixed | `list_text.rs:25` |
| LIBRARY-47 untitled item name in toasts | fixed, evidence thin | `snipdeck-ui/ui/toast_texts.slint:~504` |
| LIBRARY-48 tag colour, parent, merge | fixed | `snipdeck-core/src/tag.rs:16, 19`; `main_merge_tag` |
| LIBRARY-49 title length | fixed | `item_editor.rs:340-347` |
| LIBRARY-50 search speed | fixed in code, not measured | parallel scoring in `search.rs` |
| LIBRARY-55 Trash search | fixed | `main_window.rs:57-68, ~1024` |
| LIBRARY-56 link schemes | fixed | `link_open.rs:11` |
| final.md #1, #2, #4; final2.md #3, #4, #14-19 | outside this area or covered by `recent3.md` | not re-audited here |
| final.md #3 (docs) | not re-checked | `docs/SPEC.md:66` was not compared line by line |

## New and still-open findings, most severe first

### 1. high: a second Ctrl+Z after a sensitive edit undoes an older edit of the same item, and can decrypt it or destroy its text

`snipdeck-app/src/controller/history_ctl.rs:378-387`, `snipdeck-app/src/controller/editor_ctl/save.rs:420-427`,
`snipdeck-app/src/history.rs:12-13`, `snipdeck-store/src/items.rs:585-660`

- **Scenario:** The user renames item X (step A, a whole-item snapshot with `sensitive = false`). Later they
  open X, turn "Sensitive" on, paste a password as the text and save. They press Ctrl+Z: the toast says that
  edit cannot be undone. They press Ctrl+Z again, expecting nothing or some other item. Step A is undone:
  X is written back from its old snapshot. Because the snapshot says not sensitive, the store decrypts the
  item and it is plaintext again, shown in previews and search. If step A also carried text (the common
  case: any earlier text edit of X while it was plain), the password is overwritten by the old text, and
  Redo cannot bring it back because the barrier save recorded nothing to redo.
- **Evidence:** `edit_step` returns only `Change::Barrier(after.id)` when either side is sensitive and the
  text changed; the field changes of that save are not recorded. `undo_step` meets the barrier, removes that
  step and shows `UndoStopped`; `history.rs:12-13` says "the steps before it are the next Undo". The older
  `Change::Update { before, after }` is then applied with `update_item`, which writes every field and
  re-encrypts or decrypts when the sensitive flag differs (`items.rs:~630-660`). Nothing checks that the
  item still matches the step's `after` snapshot.
- **Why tests miss it:** `a_sensitive_text_edit_is_a_step_that_undo_explains_instead_of_undoing_something_older`
  (`snipdeck-app/tests/editor_controller.rs:798-820`) stops after the first Undo.
- **Fix direction:** When a `Barrier(X)` is recorded, remove or neutralise every earlier step that names X
  (the same rule `prune_history` uses for purged items), or keep the barrier as a hard stop for X. Add a
  test that presses Undo twice.
- **Open branches:** not fixed on any of the six; `perf-lag` and `symbols-math-runes` could not be checked.
- **Verified by:** two readings of `undo_step`, `edit_step` and `update_item`; not run.

### 2. medium: Panel "Move to..." (one item or the selection) is not an undo step

`snipdeck-app/src/controller/panel_select.rs:327-352` (called at `:445`)

- **Scenario:** In the Panel the user selects five items, chooses Move to, and picks the wrong list. Ctrl+Z
  does not move them back; it undoes whatever they did before (for example, restores an item they trashed
  earlier). A second effect: if one of the moved items has an older edit in the history, undoing that edit
  silently puts the item back at the end of its old list and drops its group, because the old snapshot
  carries the old list.
- **Evidence:** `move_to_list` calls `b.move_item(*id, list, Placement::Last)` and never calls
  `record_step`. Its neighbour `label_items` (`:355-371`) does record. The Main window's `main_move_to` and
  `main_drop_on_list` (`main_ctl/lists.rs:330-365`) use `move_recorded` and record `Action::Move`.
- **Why tests miss it:** the Panel move tests assert the items' new list, not the history.
- **Fix direction:** use `move_recorded` (and the regroup change) and `record_step(Action::Move, ...)`, as
  the Main window does; one shared function for both surfaces.
- **Open branches:** not fixed on any of the six (no diff in this file on five; `edge-polish` has the same
  unrecorded move).
- **Verified by:** grep for `record_step` in `panel_select.rs` and a read of both call paths; not run.

### 3. low: tag merge and tag undo match names with a different rule from the store's uniqueness check

`snipdeck-app/src/controller/main_ctl/items.rs:~645-655`, `snipdeck-app/src/controller/history_ctl.rs:~232`,
`snipdeck-store/src/tags.rs:24-26`

- **Scenario:** A tag "Straße" exists. The user renames another tag to "STRASSE": the store refuses because
  the names are the same under its key, and the app offers to merge. Merge then fails with the generic
  failure toast, because the merge looks the target up with `to_lowercase()`, under which the two names
  differ. The same happens with a composed and a decomposed "École".
- **Evidence:** `name_key` decomposes, maps upper then lower, and recomposes; the two app sites compare
  `name.to_lowercase()` only.
- **Why tests miss it:** merge tests use ASCII names.
- **Fix direction:** expose the store's key function and use it at both app sites.
- **Open branches:** not fixed on any of the six.
- **Verified by:** reading the three sites; the failing case was reasoned, not run.

### 4. low: a deleted list or board in the Trash is described as "List" / "Board" in English in every language

`snipdeck-app/src/main_window.rs:71-73, 1401-1402`

- **Scenario:** A German user deletes a list and opens the Trash. The row's second line reads "List".
- **Evidence:** `pub const LIST_NOTE: &str = "List"; pub const BOARD_NOTE: &str = "Board";` are put in the
  row's preview and shown as-is (`snipdeck-ui/ui/main_window.slint:240`). The i18n check reads Slint
  strings only, so it passes.
- **Why tests miss it:** tests compare against the same constants.
- **Fix direction:** send a row kind to the UI and let Slint pick a translated string.
- **Open branches:** the constant is present on all five current branches; `edge-polish` is older.
- **Verified by:** grep of both constants and their one use; the UI was not run.

### 5. low: saving the list editor with a board change is two writes; a failed move leaves a rename with no undo step

`snipdeck-app/src/controller/main_ctl/editors.rs:296-323`

- **Scenario:** The user renames a list and moves it to another board in one save. If the move fails (the
  board was deleted from another surface, or the write fails), the failure toast shows, but the rename is
  already saved and Ctrl+Z does not undo it.
- **Evidence:** `update_list` runs, then `move_list(...)?` returns early before `record_step`.
- **Why tests miss it:** no test makes the second write fail.
- **Fix direction:** do both writes in one `atomically` block and record after it.
- **Open branches:** not fixed on any of the six.
- **Verified by:** one careful read; the failure path is hard to reach and was not run.

### 6. low (accepted): image items accept PNG only

`snipdeck-app/src/item_editor.rs:555-556`

- **Scenario:** The user picks a JPEG for an image item and is refused.
- **Evidence:** `SourceNotPng`; `docs/SPEC.md:107` lists wider image support as not built yet.
- **Why tests miss it:** a test asserts the refusal.
- **Fix direction:** decode other formats and store PNG, after 1.0 as planned.
- **Open branches:** not addressed on any.
- **Verified by:** grep.

### 7. info: creating an empty tag in the tag manager is not an undo step

`snipdeck-app/src/controller/main_ctl/items.rs:~527`

- **Scenario:** The user makes a tag by mistake and presses Ctrl+Z; an older step is undone instead.
- **Evidence:** `main_new_tag` writes the tag and records nothing, while tag delete, rename and merge do.
- **Why tests miss it:** no history assertion for this act.
- **Fix direction:** record `Change::MakeTag`.
- **Open branches:** not fixed on any of the six.
- **Verified by:** one read.

### 8. info: the "restored" toast counts the selected rows, not what was restored

`snipdeck-app/src/controller/main_ctl/items.rs` (`restore`)

- **Scenario:** Restoring a selection where one entry fails or is skipped still reports the full count.
- **Evidence:** the toast uses `targets.len()`.
- **Why tests miss it:** tests restore sets that all succeed.
- **Fix direction:** count the recorded changes.
- **Open branches:** not fixed on any of the six.
- **Verified by:** one read; the mismatch case was not constructed.

## Dropped after second look

- Fill form accepts a whitespace-only required field: the host sets an error for the empty case (`fill_binding.rs:199`).
- Restore that revives a trashed parent list is not recorded: not reachable, the Trash lists top-level entries only and undo is last-in first-out.
- Duplicate detection compares a prefix only: the squash step handles blank differences.
- Restoring an item whose trigger was reused: `set_trigger` clears the trashed rows with the same code.
- Index cache hinted edit with new tags or a new trigger: names are re-read.
- Search `find` indexing an empty term: terms are never empty.
- `group_marked_on` does not clear `changes` inside its closure: only matters if `atomically` re-runs the closure, which it does not appear to; not pursued.
- Multi-row reorder and drop on a sidebar list in the Main window: both record one step (`main_ctl/lists.rs:300-365`).

## Clean areas (checked, nothing found)

- Core search, query grammar and FTS matching.
- Index cache patches.
- Sort keys and grouping under a sort.
- Duplicate detection.
- Trash and purge rules in the store; trigger release on trash and on sensitive.
- Template escapes, optional sections and limits (spot read); the fill model.
- Tag delete, rename and merge as undo steps (apart from finding 3).
- Group creation and regroup recording.
- Main window reorder, list sort change and drop on list.
- i18n strict check (exit 0), apart from the Rust constants in finding 4.
