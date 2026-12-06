# Audit 4: main
Snapshot c7e8365d. Method: read from source only (no build, no run). Read `crates/snipdeck-ui/ui/main_window.slint` (root, sidebar, item-list and splitter key handlers, confirm dialog, menus, chooser, empty state, Recent pane, scroll/reveal code, bulk bar), `components/empty_state.slint`, `list_manager.slint`, the key parts of `board_manager.slint`, `main_binding.rs` (section, cursor, list delete wiring), `main_binding/list_manager.rs`, `controller/main_ctl/{items,lists,boards,list_manager}.rs`, `main_window.rs` (targets, select, refresh clamp), and the whole diff 9168f077..c7e8365d of `main_window.slint`. Not verified: anything in a running app (focus, scroll, screen-reader output, high-contrast pixels) and all Windows behaviour. Paths below are in the snapshot; `mw` = `crates/snipdeck-ui/ui/main_window.slint`.

Find bar (other auditor's finding): I agree, read from source. The find field's Enter calls `step`, the editor answers with `place-selection`, which focuses the content field and selects the match (`editors.slint:956-959`), so the next Enter is typed into the content over the selection.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M8 / main 1 | Secret shown by holding Space stays shown when cursor or focus moves | fixed (Main) | `held-reveal` remembers the row; un-reveal on key release and on focus loss, repeat presses swallowed: mw:2590, 2598-2602, 2790-2797, 2806-2812. Viewer part (L-recent 9) is not in this area. |
| M9 / main 2 | Delete on a sidebar list opens "Delete for good?" whose button does nothing | fixed | Kind 1 has its own title, body and button (mw:1103, 1108, 1113) and `confirmed()` handles it (mw:1120-1121); toggle "Also delete its items" mw:4132-4136. All kinds 1 to 5 are handled. |
| M10 / main 3 | Tile view: End, Home, Page keys leave the cursor off screen; page step too large | fixed (read from source) | `avg-grid-row-h` and a tile `page-rows` (mw:1462-1466); `changed cur` estimates `grid.content-y` for a jump (mw:1506-1517). |
| main 4 | Status line names the board though search covers all boards | fixed | "No matches in all boards" and the two other forms, mw:~3672-3674. |
| main 5 | Key names in menus and key caps are fixed English (MAIN-19) | open | Still literals: `shortcut: "Del"`, `"Shift+Enter"`, `"Ctrl+E"`, `"Alt+Up"` at mw:1356, 1361-1378; `["Ctrl", "N"]` at mw:3275. |
| main 6 | Empty state ignores Filter menu criteria | fixed | "Nothing matches the filter" and "Clear filter" on `filter-chips` / `filter-count()`: mw:3259, 3270, 3277-3278, 3295-3301. |
| main 7 | Sidebar cursor reveal under-counts header rows | partly | The rail's heading height is now right (mw:3682), but see new finding 4: the rail has no Tags heading and the sum still adds one. |
| main 8 | "Nest under" and Filter > Tags choosers clamp unscaled at 225 % | fixed | The chooser is placed by `Dropdown.y` (mw:4012-4013); anchors set at mw:1193-1195, 1240-1241. |
| main 9 | Keyboard-opened sidebar and Recent menus at a fixed spot; focus after Filter/board menus | fixed | Sidebar menu at the cursor row (mw:1844); Recent at its row (mw:3167-3174); Filter returns to its button (origin 4, mw:1303, 1033); board menu returns to the switcher (mw:874-881). |
| main 10 | Enter with several rows selected uses the first selected item | fixed | `main_action` takes the asked row when it is in the selection: `controller/main_ctl/items.rs:42-47`. |
| main 11 (info) | Small i18n joins and wording | open (wording part fixed) | Still joined: mw:3218 (`entry.app + " · " + ...`), `controller/main_ctl/detail.rs:60` (fixed date form) and `:142` (", "), `components/detail-pane.slint:97`. "snippets" is now "items" (mw:3271). |

Tally: 8 fixed, 2 open (1 low, 1 info), 1 partly, 0 regressed.

## New findings

### main 1. [medium] Recent: Page Down, Page Up and End move the cursor to a row that is not built, and the list does not follow
- Where: mw:2626-2645 (keys), mw:841-847 (`rcur`, `move-recent`), mw:3183-3204 (the only code that scrolls `rlist`), mw:1466 (`page-rows`).
- Scenario: Recent holds more entries than fit (the cap is 10 to 1000, `settings.rs:43`). Focus the list and press End, or Page Down. The cursor index moves, nothing on screen changes, no row shows the ring. Enter then copies, and Delete removes, an entry the user cannot see. Arrow keys keep moving the unseen cursor. Only the wheel or the scrollbar brings it back.
- Evidence: `rlist.content-y` is written only inside a row's own `reveal()` (mw:3188-3192), called from that row's `init`, `changed is-active` and `changed y`. A row outside the viewport is not instantiated by the ListView (the item list's own comment says so, mw:1500-1501), so nothing runs for it. The item list has an estimate for such jumps in `changed cur` (mw:1503-1522); Recent has none (`changed rcur` only sets `rfollow-cursor`, mw:844). The page step is taken from the hidden item list (`list.height / avg-row-h`, and `avg-row-h` is `Space.hit` when `rows` is empty), so it is larger than a page of the taller Recent cards: a single Page Down from the top already lands past the built rows.
- Why tests miss it: The Rust tests drive the controller, not the Slint scroll; no test reads `rlist` after a cursor move. Audit 3 found the same fault for tiles only.
- Fix direction: Give Recent the item list's estimate: on `changed rcur`, when the jump is more than the built rows, set `rlist.content-y` from `rcur * (rlist.content-height / recent-rows.length)`; take the page step from `rlist`.
- Second look (not a high, but checked): searched every writer of `rlist.content-y` (mw:3188-3192 and the scrollbar at 3245): none runs without the row existing. Rests on ListView virtualisation; not confirmed in a running app.

### main 2. [medium] Manage lists and Manage boards: the keyboard cursor is not scrolled into view, is invisible in high contrast, and F2/Delete act on it even when another row's button has the focus
- Where: `crates/snipdeck-ui/ui/list_manager.slint` key handler (the `scope` FocusScope, about :75-125), row fill `background: root.cursor == i ? Theme.bg-hover : transparent`; `ask-delete` (:57-66); `board_manager.slint:113-158, 191, 82-90`; `theme.slint:132`.
- Scenario: (a) Open Manage lists with more lists than fit and press Down repeatedly: the cursor leaves the visible rows and the list never scrolls (the file has no write to `list-view.content-y` except the scrollbar, :293). (b) In a Windows contrast theme the cursor row has no mark at all: `bg-hover` is the window colour there (`theme.slint:132`) and the row has no ring or border. (c) Tab to the Edit button of row 5 and press Delete or F2: the key is not handled by the button, reaches the scope and acts on `root.cursor` (row 0 unless clicked). A list with no items (a board with no lists) is deleted at once, with no dialog (`ask-delete`), so the wrong row can go without a question. An Undo toast follows.
- Evidence: as cited; the rows are not focusable themselves (`scope` has `focus-on-tab-navigation: false`), so the cursor is the only keyboard way to F2/Delete/Alt+arrow a row besides the per-row buttons.
- Why tests miss it: `main_binding/list_manager.rs` tests cover `move_choices` and `board_runs` only; no test moves the cursor with keys or reads the scroll position; high contrast is checked by token arithmetic for other components (ux audit), not these two windows, which were merged after audit 3.
- Fix direction: On `changed cursor` set `content-y` from `cursor * row-h`; draw the cursor row with the focus ring (or `bg-selected` plus `text-on-selected`) while `scope` has the focus; let Delete/F2 act only when `scope` itself has the focus.
- Second look: the per-row buttons (named "Edit list X", "Delete list X") still work by Tab and Enter, so the windows stay usable by keyboard and screen reader. That keeps this at medium.

### main 3. [low] Focus after a dialog or the palette goes to the pane of the last menu, not to where the user was
- Where: mw:1012, 1038-1042 (`nav-origin` in `restore-focus`), mw:1095-1100 (`ask` does not set it), mw:1832-1838 (sidebar Delete), mw:1157-1162 (`act` to `ask(4)`), mw:4063-4072 (palette).
- Scenario: Arrow to a list in the sidebar, press Delete, then Cancel: the focus lands in the item list, not back on the sidebar (`nav-origin` is false unless a sidebar menu was opened last). The reverse: after any sidebar context menu, Delete in the Trash list and Cancel, or Ctrl+K and Esc, puts the focus in the sidebar. Also, after deleting the last tag from the sidebar the cursor index is one past the end (never clamped when `n-tags` shrinks; mw:1812-1824 clamp only on the next arrow), so no row shows the ring until an arrow key.
- Evidence: `nav-origin` is written only by the menu openers (mw:1046, 1262-1322).
- Why tests miss it: focus-return tests cover Help, View, Sort and the menus, not the confirm dialog opened from a key.
- Fix direction: Set `nav-origin = nav-scope.has-focus` in `ask` and `open-palette`; clamp `nav-cursor` on `changed nav-total`.

### main 4. [low] Rail: tag rows are placed one heading too low for the keyboard reveal and the keyboard menu
- Where: mw:3683-3685 (`nav-row-top` always adds a second `nav-head-h` for tags), mw:1990 (`if !root.compact: SidebarHeading` for Tags; the rail's Manage tags button was removed by rail-one-gear).
- Scenario: Narrow window (rail), arrow down into the tags: the reveal scrolls about one control height too far, and the Menu key opens the tag's menu beside the row below. With many lists and tags the cursor tag can sit one row above what the scroll assumes.
- Evidence: in the rail only the Lists heading row exists (mw:1929-1941); the sum counts two.
- Why tests miss it: no test reads the rail scroll or menu position for a tag.
- Fix direction: Add the second heading only when `!root.compact`.

### main 5. [low] Menu "Move up" / "Move down" moves the cursor row, not the row the menu was opened on, when they differ
- Where: mw:1443-1445 (`root.cursor = index; item-reorder-requested`), `controller/main_ctl/lists.rs:176-178` (`from = self.main.cursor()`), mw:2940-2944 (a right-click on a selected row does not move the cursor).
- Scenario: Click row 2, Ctrl+click row 5, Ctrl+click row 5 again (row 2 stays selected, the cursor is on 5). Right-click row 2, Move up: row 5 moves. One Undo puts it back.
- Evidence: the Slint cursor is set but the controller's cursor is only set by `select-requested`; the sync then overwrites the Slint cursor (`main_binding.rs:2122-2124`).
- Why tests miss it: reorder tests select the row first.
- Fix direction: Send `select-requested(index, replace)` before the reorder, or pass the row to the reorder callback.

### main 6. [low] Detail-pane splitter: a screen reader's "increase" makes the value smaller
- Where: mw:3619-3622.
- Scenario: With Narrator on the "Resize detail pane" slider, the increase action lowers the announced value (the width) by 8 and decrease raises it.
- Evidence: `accessible-value: root.detail-width` with `accessible-action-increment => set-detail-width(detail-width - 8)`.
- Why tests miss it: no test calls the accessible actions.
- Fix direction: Swap the two actions (Left/Right keys can stay as they are).

## Dropped candidates
- Confirm dialog with a button that does nothing: all kinds 1 to 5 reach a callback (mw:1117-1131); none found.
- Empty-state hint "Press [Ctrl][N] anytime" built from two fragments: all six catalogues translate the pair with their own word order (de "Jederzeit … drücken", ja, zh-Hans); not a defect.
- Search-field Enter uses row 0: search results have no group headers, and `main_action` ignores a header anyway.
- Out-of-range section after a sidebar delete: the binding drops an unknown index (`main_binding.rs:2469-2470`), no crash.
- Indexing in `main_ctl` (`rows[at]`, `pics[at]`, `order[index]`): each index comes from a `position` or bounds check.
- Bulk bar Move/Tag focus return when the selection ends: a chosen move resets the origin and focuses the list (mw:4051-4056).
- Use button sets only the Slint cursor: the sync puts it back; no wrong item is used (the row is passed).
- Filter button announced "expanded" while a filter is set (mw:161-162, 2452): ux 5 in final3, not this area's.
- `dismiss-overlays` leaves the viewer and the two small dialogs open on window close: cosmetic.

## Not verified
- Everything about the running UI: actual focus moves, ListView row instantiation (finding 1), pixel look in a contrast theme (finding 2), screen-reader output (finding 6).
- All Windows-only behaviour.
- `main_binding.rs` beyond the wiring named above, `detail.rs`, `editors.rs`, `item-card.slint`, `item-viewer.slint`, `menu.slint` and the editors hosted in Main were not re-read in full (time box).
