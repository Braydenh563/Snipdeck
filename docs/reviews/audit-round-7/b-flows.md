# Audit B, round 7: flows

Snapshot 2375fcc, branch claude/audit-7-b.

## Findings

### F1 (medium): several marked items dragged or Alt-moved onto a group header: only one joins

- Where: `crates/snipdeck-app/src/controller/group_ctl.rs:873` (`group_drop_on`, arm `(None, Some(t))` calls `join_dropped` with the one dragged row) and `:1089` (`drop_above_group`, same). Reached from `main_ctl/lists.rs:276,286` and `panel_ctl.rs:362,372`.
- Steps: a list on Manual sort with a group. Mark two items outside it (Ctrl+click) and drag them onto the group's header. The ghost shows 2.
- What happens: only the item under the pointer joins the group; the other stays where it was. The same for a drop on the top half of a header (only one item moves above the group).
- Keyboard: `main_reorder_items` (`main_ctl/lists.rs:176`) turns Alt+Up with marked rows into a drop of the cursor row on the row above. When that row is a header the cursor row joins that group alone. With a folded group above two marked rows, one of them disappears into the folded group (one row alone steps past a folded group). With the first two members of a group marked, Alt+Up moves the cursor row to the top of the group, so their order is swapped.
- Should: every marked item moves, in order, as one history step, as a drop on an item row, a list, a tag or Trash already does (`panel_drop_row` says so in its doc).
- Why no test: `tests/main_groups.rs` drags single rows only.
- Smallest fix: in both paths take `dragged_items(from)` (Main) / `drag_targets(from)` (Panel) and join or place each inside one `atomically`, one `record_step`.
- Failing tests: patches/b-flows-F1.patch (two tests, both run, both fail: the header drop joins 3 of 4; Alt+Up puts one marked row inside the folded group).
- Effort: S. Proof: run.

Ran: F1's two tests, later, after swap was added to the container (the first three builds of `snipdeck-ui` were killed for memory).

### F2 (medium): "Move group to list…" fails for a three-level group

- Where: `crates/snipdeck-app/src/controller/main_ctl/items.rs:587-593` (`main_move_to`, the loop that recreates the carried groups).
- Steps: a group inside a group inside a group (the deepest nesting allowed). On the outer header choose "Move group to list…" and pick another list.
- What happens: "change failed" toast, nothing moves. A nested group is recreated with its direct items only (`old.items`), so the level 3 items are not yet in the new level 2 group when level 3 takes them; the store answers "a nested group takes members of its parent only" and the transaction rolls back. A level 2 group with no direct items gets an empty member list, which `create_group` also refuses.
- Should: the branch moves and keeps its nesting (docs/SPEC.md:66, "carries the branch and recreates the nesting in the other list").
- Why no test: `controller/tests/group_nesting.rs` moves a two-level group only, where `items` and `run` of the inner group are the same.
- Smallest fix: give each nested group its whole subtree (`old.run.clone()` instead of `old.items.clone()`); parents are made first, so each child then takes its part from the parent.
- Failing test: patches/b-flows-F2.patch (`zz_bflows_moving_a_three_level_group_to_another_list_works`; fails with `ChangeFailed(Other)`).
- Effort: S. Proof: run.

### F3 (low): a template ending in a key stop can replace the clipboard with empty text

- Where: `crates/snipdeck-app/src/usecase.rs:482-489` (`paste_in_pieces`, `copy_rest`); reached from `:538`, `:543`, `:550`.
- Steps: use a template that ends in `{key:enter}` or `{key:tab}` (a login: `{ask:user}{key:tab}{ask:pass}{key:enter}`). The window in front changes, or the key cannot be sent, after the last text was pasted and before the last key.
- What happens: the text still to copy is empty, but `Payload::new` accepts an empty string, so it is written to the clipboard for good. What the user had on the clipboard (just restored after the paste) is lost, and the toast says "Copied. The window you were using went away."
- Should: with nothing left to copy, the clipboard is left alone and the toast does not say "Copied".
- Why no test: the piece tests end in text, so there is always a rest.
- Smallest fix: write only when `!text[from..].is_empty()`. The outcome then needs its own choice (the text went in, the key did not).
- Failing test: patches/b-flows-F3.patch (the empty write is in the fake clipboard).
- Effort: S. Proof: run.

## Second pass

Run: `cargo test -p snipdeck-app --lib --locked zz_bflows` with the F2 and F3 patches: both fail as described. The patches are reverted in the tree. No in-flight branch (p6-interface, ul-undo-lock, roam-d-picker-per-app) changes either path.

Checked, nothing found (by reading): palette, updating, integrity check and blob release, the non-drag group actions apart from F2, undo and redo replay, fill form keep and fill-last bindings, later-version settings preservation.

| Files | Coverage |
|---|---|
| `palette_ctl.rs`, `updating.rs` | read |
| `history_ctl.rs`, non-drag parts of `group_ctl.rs`, `colour_ctl.rs`, `archive_ctl.rs` | read in part |
| `dock_ctl.rs`, `views.rs`, `history.rs`, `trigger_ctl.rs`, `item_editor.rs`, `usecase.rs`, `fill_binding.rs`, `settings.rs` | changed lines since e370ee295664 |
| Unchanged lines of the files in the row above; `history.rs` as rewritten on ul-undo-lock | not read |

## Checked, nothing found (by reading)

- Round-6 fixes: rebuild while locked now stops before the swap; typing in "backups to keep" applies when finished; calc reads "1,000" by the locale; case tools leave placeholders alone.
- Last answers: not kept for sensitive or cancelled forms, cleared at lock, hidden once the template is deleted or sensitive (`Store::item` returns live records only).
- Fill form: paste next raises the open form; another use or the Picker keeps the typed answers.
- Templates from examples, Ask each time, blank from a selection: sensitive sources make a sensitive item with no title; rich formats are rebuilt from the new text on save.
- List and board delete or move: items kept or trashed as chosen, in one transaction with an undo step.

## Coverage (first pass)

| Files | Coverage |
|---|---|
| app `last_answers.rs`, `fill.rs`; core `template/ask.rs`, `template/learn.rs` | read |
| `controller/main_ctl/boards.rs`, `main_ctl/lists.rs`, group drag and drop in `group_ctl.rs` | read |
| `use_ctl.rs` (fill, picker, queue, paste next), `settings_ctl.rs` (rebuild, import, erase), `lock_ctl.rs` (lock now), `editor_ctl/open.rs`, `editor_ctl/save.rs`, `main_ctl/items.rs`, `editor_binding.rs`, `editors.slint` (Ask) | read in part |
| `item_editor.rs`, `usecase.rs`, `fill_binding.rs`, `settings.rs`, store `groups.rs`, `items.rs` (changed lines only) | skimmed |
| `dock_ctl.rs`, `views.rs`, `history_ctl.rs`, `history.rs`, `palette_ctl.rs`, `colour_ctl.rs`, `updating.rs`, `trigger_ctl.rs`, `archive_ctl.rs`, rest of `group_ctl.rs` | not read |
