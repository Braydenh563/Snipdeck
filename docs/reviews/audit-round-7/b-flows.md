# Audit B, round 7: flows

Snapshot 2375fcc, branch claude/audit-7-b.

## Findings

### F1 (medium): several marked items dragged or Alt-moved onto a group header: only one joins

- Where: `crates/snipdeck-app/src/controller/group_ctl.rs:873` (`group_drop_on`, arm `(None, Some(t))` calls `join_dropped` with the one dragged row) and `:1089` (`drop_above_group`, same). Reached from `main_ctl/lists.rs:277,285` and `panel_ctl.rs:362,372`.
- Steps: a list on Manual sort with a group. Mark two items outside it (Ctrl+click) and drag them onto the group's header. The ghost shows 2.
- What happens: only the item under the pointer joins the group; the other stays where it was. The same for a drop on the top half of a header (only one item moves above the group). Keyboard: with two marked rows right under a header (or the first two members), Alt+Up hands the cursor row alone to `group_drop_on`.
- Should: every marked item moves, in order, as one history step, as a drop on an item row, a list, a tag or Trash already does (`panel_drop_row` says so in its doc).
- Why no test: `tests/main_groups.rs` drags single rows only.
- Smallest fix: in both paths take `dragged_items(from)` (Main) / `drag_targets(from)` (Panel) and join or place each inside one `atomically`, one `record_step`.
- Failing test: patches/b-flows-F1.patch.
- Effort: S. Proof: read.
