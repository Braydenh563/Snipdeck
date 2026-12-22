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
- Failing tests: patches/b-flows-F1.patch (two tests; applies cleanly, **not run**: see below).
- Effort: S. Proof: read.

Ran: nothing to completion. Three attempts to build the `snipdeck-app` tests ended with rustc for `snipdeck-ui` killed for memory (about 13.8 GB resident, more than the container allows) even with one job, so the tests were never compiled.

## Checked, nothing found (by reading)

- Round-6 fixes: rebuild while locked now stops before the swap; typing in "backups to keep" applies when finished; calc reads "1,000" by the locale; case tools leave placeholders alone.
- Last answers: not kept for sensitive or cancelled forms, cleared at lock, hidden once the template is deleted or sensitive (`Store::item` returns live records only).
- Fill form: paste next raises the open form; another use or the Picker keeps the typed answers.
- Templates from examples, Ask each time, blank from a selection: sensitive sources make a sensitive item with no title; rich formats are rebuilt from the new text on save.
- List and board delete or move: items kept or trashed as chosen, in one transaction with an undo step.

## Coverage

| Files | Coverage |
|---|---|
| app `last_answers.rs`, `fill.rs`; core `template/ask.rs`, `template/learn.rs` | read |
| `controller/main_ctl/boards.rs`, `main_ctl/lists.rs`, group drag and drop in `group_ctl.rs` | read |
| `use_ctl.rs` (fill, picker, queue, paste next), `settings_ctl.rs` (rebuild, import, erase), `lock_ctl.rs` (lock now), `editor_ctl/open.rs`, `editor_ctl/save.rs`, `main_ctl/items.rs`, `editor_binding.rs`, `editors.slint` (Ask) | read in part |
| `item_editor.rs`, `usecase.rs`, `fill_binding.rs`, `settings.rs`, store `groups.rs`, `items.rs` (changed lines only) | skimmed |
| `dock_ctl.rs`, `views.rs`, `history_ctl.rs`, `history.rs`, `palette_ctl.rs`, `colour_ctl.rs`, `updating.rs`, `trigger_ctl.rs`, `archive_ctl.rs`, rest of `group_ctl.rs` | not read |
