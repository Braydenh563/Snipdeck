# boards-manage worker: remaining

Branch claude/boards-manage (PR #36, hub merges) and claude/boards-drag (off it; PR after #36 merges).

## Done
- Manage boards window, delete board/list with keep/move/delete, start board, picker icons/colours (#36).
- boards-drag: drag rows in Manage boards; Filter menu Kind/Show/Tags labels; List/Board editor Preview row (goldens blessed); first board named "Default" (de615d24).

## Next (hub Inbox, in order)
1. "All boards" view (item 1b). Design sketch: `MainModel.board: Option<BoardId>` exists; add an all-boards mode where the sidebar Lists section shows every board's lists (label via `picker_place(board, list)`), items sections already span every board. Board picker (Main only) gets an "All boards" entry at the top. "Add list" in that mode: add to the last open board. Tests first in crates/snipdeck-app/tests/board_manage.rs.
2. Item 2: Tags "+" (new-tag dialog: name, colour, nest under) and Lists gear (Manage lists window, same layout as board_manager.slint: rename/colour/icon via ListEditor, reorder, delete with keep-items toggle).
## Notes
- Disk: target/ grows past 59G; `cargo clean -p snipdeck-ui -p snipdeck-app` frees ~34G.
- Whole-workspace clippy OOMs; run `cargo +1.100.0 clippy -p snipdeck-ui --all-targets --locked -j1 -- -D warnings` alone.
- Unverified: Windows, real pointer drag feel, Panel "All" tab not built.
