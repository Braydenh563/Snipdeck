# Audit 5: main
Snapshot dfa50fd7. Method: read from source only (no build, no run, no cargo). Read the whole diff c7e8365d..dfa50fd7 of `main_window.slint`, `board_manager.slint`, `list_manager.slint`, `controller/main_ctl/*` and `main_binding.rs`, the diff of `components/item-card.slint`, all of `components/detail-pane.slint` and `components/hint-bar.slint`, `components/icon-button.slint` (disabled state), the Trash paths end to end (`controller/main_ctl/items.rs` restore / purge / empty, `controller/main_ctl/editors.rs:trash_board`, `controller/history_ctl.rs:apply`, `crates/snipdeck-store/src/trash.rs`), and `main_window.rs` (trash slots, `targets`). Every UI claim is "read from source"; nothing here is verified on Windows. `mw` = `crates/snipdeck-ui/ui/main_window.slint`.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M11 / main4 1 | Recent: Page/End put the cursor on a row that is not built | fixed (read from source); a rest is new finding 6 | `changed cursor-row` estimates `rlist.content-y` for a jump of more than one row and for row 0: mw:3228-3243. The page step is still the hidden item list's (mw:2690-2691, 1504). |
| M12 / main4 2 | Manage lists / boards: cursor not scrolled, no mark in high contrast, F2/Delete act with a button focused | partly | (a) scroll fixed: `changed cursor` in `list_manager.slint:94-102`, `board_manager.slint:104-113`, plus Home/End/Page keys (`:147-152`, `:163-168`). (c) fixed: `scope.has-focus` on F2/Delete/Enter (`list_manager.slint:153, 157`; `board_manager.slint:169, 173, 177`). (b) open: the cursor row is still only `Theme.bg-hover` (`list_manager.slint:193`, `board_manager.slint:213`), which is the window colour in a contrast theme (`theme.slint:135`); no ring. See new finding 4. |
| main4 3 | Focus after a dialog or the palette goes to the pane of the last menu | fixed | `note-key-origin` (mw:1064-1070) called by `ask` (mw:1123) and `open-palette` (mw:738); `changed nav-total` clamps the sidebar cursor (mw:3776). |
| main4 4 | Rail: tag rows one heading too low | fixed | second heading only when `!root.compact`, mw:3773. |
| main4 5 | Menu Move up/down moves the cursor row | fixed | `select-requested(index, replace)` before the reorder, mw:1475-1480. |
| main4 6 | Detail splitter: "increase" lowers the value | fixed | actions swapped, mw:3702-3703. |
| MAIN-19 / main4 5 (earlier) | Key names in menus and key caps are English | closed by decision | `.claude/now.md:25` (2026-12-06: chords are printed with English key names in every language). Not a finding any more. |
| main 11 (info) | Small i18n joins | open, and two more | Still joined: mw:3292 (`entry.app + " · " + ...`), `controller/main_ctl/detail.rs:153` (", "). New since audit 4: `list_manager.slint:196, 262` (`@tr("Palette") + " · " + ...`), `board_manager.slint:216, 281`. |

Tally: 4 fixed, 1 fixed with a low rest, 1 partly, 1 closed by decision, 1 info open. 0 regressed.

## New findings

### main 1. [medium] Trash: "Delete for good" on a selection that holds a board (or list) and an item of it trashed earlier fails as a whole
- Scenario: Delete an item, later delete its list with its items, or its board (since #193 a board delete always takes everything). The Trash now lists the board and, as its own row, the item trashed before it (`trash.rs:34-39`: an inner record trashed before its parent keeps its entry). Ctrl+A, Delete, "Delete for good": the toast says it failed and nothing is deleted. The same happens with just those two rows selected. Empty Trash works; so does deleting the item first and the board second.
- Evidence: the Trash is ordered `deleted_at DESC` (`trash.rs:97`), so the parent comes first in `targets` (`main_window.rs:1750-1759`, row order). `purge_entries` runs `purge_entry` per entry in that order inside one `atomically` (`controller/main_ctl/items.rs:331-337`). Purging the board cascades to the item (`trash.rs:219`, foreign keys); the item's own `purge_entry` then finds it is no longer listed and returns `not_found` (`trash.rs:197-208`), the batch rolls back, `failed()` is shown (items.rs:343-345).
- Why tests miss it: `crates/snipdeck-store/tests/trash.rs:533-536, 597-601` purge the item first, then the list; no controller test selects a parent and a child entry together.
- Fix for the class: in `purge_entries` (items.rs:331) order the entries items, then lists, then boards before the loop (a stable sort on the `Trashable` variant), so a child is always purged before the parent that would take it. Test: trash an item, trash its board, select both in the Trash view, `MainAction::DeleteForever`; expect an empty Trash and the `DeletedForever { count: 2 }` toast; the same for item + list.
- Second look: searched for a guard (a filter of entries whose parent is in the set, an "already gone is fine" arm): none in items.rs or `batch.rs:628`. `history_ctl.rs:114-118` has a retry wrapper but it is for Undo's erase, not this path. Not data loss (it rolls back), so medium, not high.
- Effort: S.

### main 2. [medium] Trash: restoring one item that sits in a trashed board brings the whole board back, the toast says one item, and Undo does not take the board back out
- Scenario: Same Trash as finding 1: an item trashed on Monday, its board (300 items) deleted on Tuesday. Select only the item row, Restore. The board, its list and all 300 items are live again (by design of the store, `trash.rs:7-10`), the board's Trash row is gone, and the toast reads "1 item restored". Undo puts the one item back in the Trash; the board and the 299 others stay restored. The user deleted that board on purpose and now has to find out it is back and delete it again. The same with a list deleted "with its items".
- Evidence: `restore` drops what `restore_reporting` revived (`controller/main_ctl/items.rs:271`, return value unused) and records `Change::Restore(entries)` with the picked entries only (items.rs:306); the message counts `entries.len()` (items.rs:286-305). Undo applies the inverse to those targets only (`controller/history_ctl.rs:324-331`).
- Why tests miss it: the store tests check the revival; no controller test restores a child of a trashed parent and then undoes it.
- Fix for the class: in `restore` collect the vectors returned by `b.restore_reporting(*entry)` (dedup), record `Change::Restore(all revived)` so Undo trashes the parents again, and when a list or board was revived that was not picked, word the toast with it (a new `ToastMessage::RestoredWith { count, board/list name }`, six `.po` files). Test: trash item, trash board, restore the item, expect the toast to name the board; undo; expect the board and the item both in `store.trashed()` and no live board.
- Second look: the revival itself is documented and wanted (an item cannot be live inside a trashed list). What does not survive a second read is only "designed": the Undo gap and the count are not covered by any decision in `.claude/now.md` (line 8 covers board delete and the Trash row look). Kept at medium: nothing is lost, but one click silently undoes a deliberate bulk delete, and that may bring Sensitive items back into search and the Panel.
- Effort: M.

### main 3. [medium] Detail pane: the new Tab stop draws no focus indicator
- Scenario: Detail pane open, press Tab from the item list (or Shift+Tab from the splitter). The focus lands on the pane's scroll scope (#176): arrows and Page keys now scroll the preview, Space opens the viewer, Esc goes back, but nothing on screen shows where the focus is. A keyboard user sees the list's ring vanish and the arrow keys "stop working". WCAG 2.4.7.
- Evidence: `components/detail-pane.slint:127-166` is a `FocusScope` with the default Tab navigation and a key handler; the file has no use of `has-focus` at all, and the host passes none (mw:3628-3635).
- Why tests miss it: the detail-scroll tests drive the keys and read `content-y`; none reads a ring.
- Fix for the class: in `detail-pane.slint` draw the standard ring while `scope.has-focus` and the focus came by key (a 2px `Theme.focus-ring` border `Rectangle` inset in the pane, as the splitters do with `detail-ring`; a click that focuses the pane sets a `mouse-focus` flag and draws none). Add a UI test that focuses the scope and reads the ring's `border-width`/`visible`. Check the other `FocusScope`s added since audit 4 for the same gap (the scope in `hint-bar` has none; the managers' `scope` relies on the row fill, finding 4).
- Second look: looked for a ring drawn by the host around the pane (mw:3628-3760): only the splitter's line. Confirmed from source.
- Effort: S.

### main 4. [low] Manage lists / Manage boards: the keyboard cursor row still has no mark in a contrast theme (rest of M12)
- Evidence: `list_manager.slint:193`, `board_manager.slint:213`: `background: root.cursor == i ? Theme.bg-hover : transparent`; `theme.slint:135` makes `bg-hover` the window colour in high contrast. F2, Delete, Enter, Alt+arrows and Page keys act on a row nothing marks.
- Fix: while `scope.has-focus`, draw the focus ring on the cursor row (2px `Theme.focus-ring` border), in both files. Test: with `SystemLook.high-contrast` set, read the cursor row's border.
- Effort: S. Low because every row action also has a named button reachable by Tab.

### main 5. [low] Manage boards: the reason the default board cannot be deleted is never shown to a sighted user, and Delete on it does nothing
- Scenario: the bin of "My Snippets (default)" is dimmed. Hovering it shows no tooltip; pressing Delete on the row does nothing, with no toast. Only a screen reader gets "Snipdeck always keeps the default board" (as the description). The window's intro line does not mention it either.
- Evidence: the reason is passed as `tooltip` / `a11y-description` (`board_manager.slint:348-352`), but a disabled `IconButton` shows a tooltip only through `disabled-reason` (`components/icon-button.slint:58-61`: `has-hover` is false when disabled, `reason-touch` is enabled only by `disabled-reason`). `ask-delete` returns silently for the home board and for the only board (`board_manager.slint:85-90`). The "only board" case had the same gap before #193.
- Fix: pass the two reasons as `disabled-reason` (with `reason-in-description: true` as mw:2460-2461 does) instead of in `tooltip`; in `ask-delete` raise a callback that shows the same sentence as a toast when the key is refused. Test: the disabled button's tip source is wanted on hover.
- Effort: S.

### main 6. [low] Recent: Page Down / Page Up step by the hidden item list's page, so rows are skipped unseen (rest of M11)
- Evidence: mw:2690-2691 use `root.page-rows`, which is `list.height / avg-row-h` with `avg-row-h = Space.hit` (28px) while `rows` is empty (mw:1500, 1504); a Recent card is about twice that, so one Page Down moves about two screens. The cursor is now shown (finding fixed), but the rows between are never on screen.
- Fix: a `recent-page-rows` from `rlist.height / max(Space.hit, rlist.content-height / recent-rows.length)`, used by the two keys.
- Effort: S.

### main 7. [low] Trash: "Delete for good?" for a board or list row says "The selected item is deleted for good"
- Scenario: the row is a board holding hundreds of items; the dialog that cannot be undone speaks of one item. (The delete-board confirm in Manage boards is another auditor's; this is the purge confirm in Main.)
- Evidence: mw:1140 (kind 4 body) does not look at `rows[target].trash-note` (set at `main_binding.rs:2412-2416`).
- Fix: when a target row (or any selected row) has `trash-note != 0`, use a body that says so ("… and everything in it is deleted for good"), plural-safe, in the six catalogues.
- Effort: S.

### main 8. [low] Search: a short CJK query can be wiped from the field while it waits out the 120 ms debounce
- Scenario: type "日本" in Main's search. For 120 ms the window's `query` is ahead of the controller's. Any sync in that time (a toast changing phase, a clipboard capture, a thumbnail arriving) runs `render`, which writes the controller's older query back into the field (`main_binding.rs:2178-2179`); the timer then sees the field no longer matches and drops the query (`:1136`). The typed text is gone. Different from the Enter-within-debounce finding of another area.
- Evidence: `main_binding.rs:1121-1145` (debounce), `:2178-2179` (unconditional write-back).
- Fix: keep the pending query in the core (`pending_query: RefCell<Option<String>>`) and skip the write-back in `render` while it is set, or flush the pending query at the start of every `sync`. Test: start a slow query, run a sync, expect `get_query()` unchanged and the query applied.
- Effort: S. Rests on a sync landing inside 120 ms; not seen in a running app.

### main 9. [low] One-time hint bar: dismissing it by keyboard leaves the focus on a control that no longer exists
- Evidence: mw:2537-2541: `dismissed => root.hint-dismissed()`; the `HintBar` is inside `if root.hint >= 0`, so the focused close button is destroyed. No `focus-items()` follows.
- Fix: `dismissed => { root.hint-dismissed(); root.focus-items(); }`.
- Effort: S.

### main 10. [info] Detail pane: two items with the same title and the same Created minute share "Show all" and the scroll position
- Evidence: `components/detail-pane.slint:79-86, 135-136`: the item key is `title + "|" + created` (minute precision). A batch import gives many such pairs. Cosmetic.
- Fix: put the item id in `DetailData` and key on it.

## Dropped candidates
- Ctrl+Shift+R under a dialog: the root handler returns before it while `overlay-open` (mw:1637-1639); it only clears the query and opens Recent. No clash with another chord in the handler.
- Trash arrow "first" rule (mw:1180-1181): only a single forward step with nothing marked stays put; Page, End, Shift and Up are untouched; tile view uses `cols`.
- F2/Delete guarded by `items-scope.has-focus` (mw:2698, 2829, 2833): the keys still reach the handler from the list itself; checked that no path relied on them from a card button.
- Detail splitter strip now inside the pane (mw:3683-3686): it covers the pane's first 24px; the pane's buttons start at 28px (16 + 12, `detail-pane.slint:191, 221`), so none is covered.
- List width with `bar-clear` (mw:2884) and the last tile column's `reserve-r` (mw:3125): arithmetic checked, right edge ends `bar-clear - ring` short of the bar.
- Home board: controller (`boards.rs:120-127`) and store (`trash.rs:54-65`) pick the same board (oldest live, ties by id); the editor's Delete and the manager both refuse it; no menu in Main offers a board delete.
- Deleting the open or the start board: `start_board` falls back to the home board (`boards.rs:110-115`); the refresh re-reads the boards.
- Manage boards toast (`board_manager.slint:410-422`): Undo returns the focus to the rows; Ctrl+Z works there too.
- Indexing: `root.recent-rows[root.rcur]` with an empty model (mw:2694) yields a default struct in Slint, no panic.
- i18n: `python3 scripts/i18n.py check --strict` in the snapshot printed nothing (no complaint); I did not read the six catalogues by hand.

## Not verified / what a Windows run must check
- All of the above is read from source. On Windows: finding 1 (select a board row and an older item row of it, Delete for good), finding 2 (restore the item, look at the boards, Undo), finding 3 (Tab into the Detail pane), finding 5 (hover the dimmed bin), the Recent Page keys, Narrator on the board rows in the Trash ("Board"/"List" names from `item-card.slint`), high contrast in the two managers.
- Text scale 2.25 at the minimum window size, the new gutter under the scrollbar in pixels, and the HintBar's wrap at narrow widths were not measured.
- Not re-read in full: `main_binding.rs` outside the changed hunks, the tag manager window, `empty_state.slint`, `lists.rs`, the icon chooser scroll (#165).

## Files read
`crates/snipdeck-ui/ui/main_window.slint` (diff, and :1011-1070, 1120-1200, 1395-1480, 1496-1560, 1625-1700, 2650-2712, 2812-2835, 3718-3760), `board_manager.slint`, `list_manager.slint` (diffs and key handlers), `components/detail-pane.slint`, `components/hint-bar.slint`, `components/icon-button.slint`, `components/item-card.slint` (diff), `crates/snipdeck-app/src/controller/main_ctl/{boards,detail,editors,items,list_manager}.rs` (diff; items.rs:255-372, 840-989), `controller/history_ctl.rs:205-245, 318-345`, `main_binding.rs` (diff; :660-730, 2165-2182, 2395-2425), `main_window.rs:1165-1200, 1570-1615, 1750-1766, 755-800`, `crates/snipdeck-store/src/trash.rs`, `.claude/now.md:8, 25`.
