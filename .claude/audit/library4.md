# Audit 4: library
Snapshot c7e8365d. Method: read from source only (no build, no tests run). In progress.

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
(being written)

## Dropped candidates

## Not verified
