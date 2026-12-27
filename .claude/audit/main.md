# Main window audit 3 (snapshot 9168f077)

## Scope and method (files read, what was not verified)

Read-only. Source read only from the snapshot of `origin/claude/compassionate-pascal-pod8ux` at `9168f077`;
the git repository was used only for `git show` / `git grep` against the open branches. Nothing was compiled,
run, measured or seen on Windows. Every finding below is from reading code; none was reproduced in a running
app. Layout statements at 1x and 2.25x are arithmetic on the source, not pixels.

Read in full or in the ranges given:

- `crates/snipdeck-ui/ui/main_window.slint` lines 225-262, 300-312, 690-3771 (lines 1-224 and 263-689, the
  small local components and the property block, were not read line by line; they were grepped).
- `crates/snipdeck-ui/ui/components/detail-pane.slint` (all), `item-card.slint` 1081-1124 (focus and reveal).
- `crates/snipdeck-app/src/controller/main_ctl.rs`, `main_ctl/detail.rs`, `main_ctl/items.rs`,
  `main_ctl/lists.rs` (the parts the window calls), `main_ctl/editors.rs` (board choice only).
- `crates/snipdeck-app/src/main_window.rs` (search, rows, targets, the two search tests),
  `crates/snipdeck-app/src/main_binding.rs` (`sync`, `wire!`, row diff, thumbnail queue).
- Tests: `crates/snipdeck-ui/tests/main_window_logic.rs` (the tests named below), `main_fit.rs`,
  `onboarding_fit.rs`, `hc_contrast.rs` (existence and what they assert, not run).

Not read: `sidebar-item.slint`, `group-header.slint`, `chooser.slint`, `menu.slint`, `quick-add.slint`,
`command-palette.slint`, `editors.slint` beyond the lines cited, `item-viewer.slint` (covered by `recent3.md`),
most of `main_binding.rs`. `scripts/i18n.py check --strict` was not run. Settings and onboarding findings
from the earlier report are outside this area; where I did not re-check one, the table says so.

Open branches compared: `dropdowns` (#37), `template-help` (#34), `boards-manage` (#36), `boards-drag`,
`ci-split` (#38), `edge-polish`.

## Earlier findings: status

Line numbers are in `crates/snipdeck-ui/ui/main_window.slint` (`mw`) unless a file is named.

| id / title | status | evidence |
|---|---|---|
| MAIN-1 search scope not told | still open (part) | Hits on another board name their board; the status line still says "matches in {board}" (mw:3313-3316). Finding 4. |
| MAIN-2 capped search not told | fixed | "First {} matches in {}" (mw:3315), `SEARCH_LIMIT` `main_window.rs:28`. |
| MAIN-3 Down/Enter from search | fixed | mw:1450-1461. |
| MAIN-4 Esc / type-to-search | fixed | mw:2448-2471. |
| MAIN-5 chooser placement at scale | fixed for the item chooser; remainder open | mw:1088-1089, 3161-3173. "Nest under" and Filter > Tags still clamp unscaled. Finding 8. |
| MAIN-6 keyboard menu at the cursor row | fixed for the item list; remainder open | mw:1095-1106, 2571. Sidebar and Recent still open at a fixed spot. Finding 9. |
| MAIN-7 list delete wording / Undo | fixed | List delete acts with Undo from the menu (mw:975); Recent plural mw:1000. The Delete key path is broken: finding 2. |
| MAIN-8 plural in confirm | fixed | mw:1001. |
| MAIN-9 | fixed | mw:2214-2215. |
| MAIN-10 | fixed | mw:735, 2187. |
| MAIN-11 multi-select reorder | fixed | `main_ctl/lists.rs:160-177`. |
| MAIN-12 reorder not announced | fixed | `main_ctl/lists.rs:146-149, 502-504`. |
| MAIN-13 | fixed | mw:2399-2409. |
| MAIN-14 tile probe | fixed | No probe; `need[]` from the real card (mw:2855-2856). |
| MAIN-15 sidebar keyboard gaps | fixed except Delete | F2 mw:1650, splitter Home/End mw:1977-1984, double-click mw:3298, drops mw:1710-1733, 1825-1833. Delete key: finding 2. |
| MAIN-16 rail header buttons | fixed | mw:1742-1754, 1810-1822. |
| MAIN-17 Help menu | mostly fixed | mw:3480-3488; no Tips entry. |
| MAIN-18 menu check marks | fixed | mw:3524-3534, 3568-3575. |
| MAIN-19 key names not translated | still open | Finding 5. |
| MAIN-20 window title | fixed | mw:307. |
| MAIN-21 thumbnails | fixed | `main_ctl/detail.rs:73-98`, queue `main_binding.rs:821-838`. |
| MAIN-22 Detail pane | fixed | mw:3259-3264, `main_ctl/detail.rs:117-172`. |
| MAIN-23 board choice | fixed in the list editor | `main_ctl/editors.rs:58, 432`. Move chooser grouping not re-checked. |
| MAIN-24 tag actions without Undo | fixed for tag delete | Undo toast `main_ctl/items.rs:756`. Bulk tag toggle toast not re-checked. |
| MAIN-25 export result | fixed | `main_ctl/lists.rs:43-108`. |
| MAIN-26 sorts | fixed | mw:1379-1386. |
| MAIN-27 "snippets" wording | mostly fixed | One left: mw:3056 "Pin the snippets you use most". |
| MAIN-28 empty state | part fixed | Clear search / Clear filter exist; filter criteria ignored. Finding 6. |
| MAIN-29 full rebuild per action | part fixed | Converted rows reused (`main_binding.rs:1638-1658`); `main_screen()` and `rows()` (`main_window.rs:1348-1437`) still rebuild and clone every row on each action. Not timed. |
| MAIN-30, 31, 32 tips | fixed | `onboarding.slint:475`, `tip_texts.slint:41`, `tip_art.slint`. |
| MAIN-33, 36, 38, 41, 59 | not re-checked | Settings, onboarding or shared components outside the lines read. |
| MAIN-34 | fixed | `settings.slint:562, 836`. |
| MAIN-35 scale options | part fixed | 200 % and 225 % options (`settings.slint:826`); Panel width placement not re-checked. |
| MAIN-37 | fixed, by joining two plural strings | `settings.slint:1947`. |
| MAIN-39 | fixed | `editors.slint:2406, 2624`. |
| MAIN-40 | fixed | `editors.slint:678`. |
| MAIN-42 | fixed | `editors.slint:2014`. |
| MAIN-43 toast time, message history | fixed | `toast_ctl.rs:17-20`; Recent messages dialog mw:3699-3712. |
| MAIN-44 confirm default button | fixed | `dialog.slint:39-62`, mw:3738-3758. |
| MAIN-45 | fixed | `menu_texts.slint:48`. |
| MAIN-46 | fixed | `help.slint:273-494`. |
| MAIN-47 import step in onboarding | still open (outside this area) | No import step in `onboarding.slint`. |
| MAIN-48..52, 54, 55, 62 fit at sizes and scales | fixed by code and tests (not run) | `tests/main_fit.rs` (4 sizes x 3 scales, fit and Tab walk), `onboarding_fit.rs`; min size scales mw:311-312; search floor mw:2020; toolbar tiers mw:804-821. |
| MAIN-53 bulk bar at 2.25x | not verified | Still text buttons (mw:3129-3217); did not find a multi-selection scene in `main_fit.rs`. |
| MAIN-56 focus back to the menu button | fixed for Help, View, Sort; remainder open | mw:923-943. Filter and board menus: finding 9. |
| MAIN-57 | fixed | mw:1418, 2381-2383. |
| MAIN-58 splitter | fixed | mw:722, 1946-1988. |
| MAIN-60 high contrast | not re-measured | `hc_contrast.rs` exists. |
| MAIN-61 | fixed | `settings.slint:1552`. |
| final.md 1-4 | fixed | As recorded in final2. |
| final2 2 (sidebar focus ring in high contrast) | still open | It is `recent3.md` finding 3; not repeated here. |

## New and still-open findings, most severe first

### 1. medium: A secret shown by holding Space stays shown when the cursor or focus moves before release

`crates/snipdeck-ui/ui/main_window.slint:2575-2591`, `:2385-2393`;
`crates/snipdeck-app/src/controller/main_ctl.rs:565-568`, `:583-598`;
`crates/snipdeck-app/src/controller/main_ctl/detail.rs:122`

- **Scenario:** In Main, hold Space on a sensitive row. While holding, press Down (or click another row, Tab
  away, press `/` or Ctrl+F, or Alt+Tab to another window). Release Space. The secret stays in clear text in
  the row and in the Detail pane (up to 4000 characters) until the query, filter or section changes or the
  app locks.
- **Evidence:** The release handler sends the un-reveal only when the row under the cursor at release time is
  sensitive: `if (event.text == " " && root.cur >= 0 && root.rows[root.cur].kind == ItemKind.sensitive) {
  root.reveal-requested(root.cur, false); }` (mw:2585-2591). After Down the cursor row is another kind, so
  nothing is sent. If focus left the list the release never reaches this scope, and `changed has-focus`
  (mw:2385-2393) does not un-reveal. `main_select` (main_ctl.rs:565-568) does not clear `self.revealed`.
  The card's own guard (`item-card.slint:1081-1124`, un-reveal on focus loss) is off in Main because
  `MainCard` sets `keyboard-focusable: false` (mw:235). Also, there is no held flag: each key repeat of Space
  calls `reveal-requested(cur, true)` and a full sync (mw:2575-2578).
- **Why tests miss it:** `main_window_logic.rs:541-549` and `main_controller.rs:565` send press and release as
  a pair on the same row with focus kept.
- **Fix direction:** Keep a `held-reveal` flag in the list scope. On Space release un-reveal whatever the
  row; un-reveal on cursor change and on focus loss; ignore repeats while held. Clear `revealed` in
  `main_select` as a second line.
- **Open branches:** Not changed on any of the six.
- **Verified by:** Second read of both handlers, of every writer of `revealed` (main_ctl.rs:483, 502, 510,
  517, 545; lists.rs:435; commands_ctl.rs:135; lock_ctl.rs:693; settings_ctl.rs:912) and of `detail_view`.
  Different from `recent3.md` finding 9 (viewer). Not run.

### 2. medium: Delete on a sidebar list opens "Delete for good?" and its button does nothing

`crates/snipdeck-ui/ui/main_window.slint:1654`, `:994-1018`

- **Scenario:** Move the keyboard cursor to a list in the sidebar and press Delete. A dialog titled "Delete
  for good?" says "The selected item is deleted for good. This can't be undone." Pressing "Delete for good"
  closes the dialog and nothing is deleted. The same action from the list's menu deletes at once with Undo.
- **Evidence:** The sidebar key handler calls `root.ask(1, at)` (mw:1654). `confirm-title`, `confirm-body`
  and `confirm-ok` (mw:994-1004) have cases for kinds 2, 3 and 5 only and fall through to the kind 4 text.
  `confirmed()` (mw:1005-1018) has branches for 2, 3, 4 and 5; kind 1 runs none. The kind list in the
  comment (mw:789-791) still names 1 as "delete a list". The menu path calls `list-delete-confirmed(index)`
  directly (mw:975).
- **Why tests miss it:** `f2_and_delete_work_on_a_sidebar_list` (`main_window_logic.rs:1873-1895`) asserts
  only that a confirm opens, then presses Esc. It never reads the title and never confirms.
- **Fix direction:** Make the key do what the menu does (`list-delete-confirmed(at)`, with Undo), or add the
  kind 1 texts and branch. Extend the test to confirm and check the list is gone.
- **Open branches:** Fixed on `boards-manage` (#36) and `boards-drag` (kind 1 title, body, button and
  `list-delete-confirmed(target, list-delete-items)`); `edge-polish` also has kind 1. Not fixed on
  `dropdowns`, `template-help`, `ci-split`.
- **Verified by:** Second read of the three text properties and `confirmed()`; `git show` of the same lines
  on each branch. Not run.

### 3. medium: In Tile view, End, Home and Page Up/Down move the cursor off screen and the grid does not follow

`crates/snipdeck-ui/ui/main_window.slint:1340-1350`, `:1327-1337`, `:2796-2804`, `:1300-1301`, `:1358`,
`:2531-2538`

- **Scenario:** Tile view with more items than fit. Press End. The cursor index moves to the last item but
  the grid stays where it was; no focus mark is on screen (WCAG 2.4.7). Enter then acts on an item the user
  cannot see. Page Down has the same effect, and jumps about three screens rather than one.
- **Evidence:** `changed cur` (mw:1340-1350) estimates a scroll position only for `!root.tile`. In Tile view
  the only reveal is `reveal-grid` (mw:1327-1337), called from grid rows that exist (mw:2796-2804); a
  virtualised row that is off screen is not built, so nothing calls it. No other code writes
  `grid.content-y` except edge scroll and the scrollbar. The page step uses `avg-row-h` (mw:1300), which
  reads `list.content-height`; in Tile view the list model is empty (`list-model: root.tile ? [] :
  root.rows`, mw:1358), so `avg-row-h` is `Space.hit` (28 px) and `page-rows` is the pane height over 28,
  then multiplied by the column count (mw:2531-2538).
- **Why tests miss it:** Tile tests (`main_window_logic.rs:1076-1125`) cover drag edge scroll only; no test
  presses End, Home or Page keys in Tile view and reads the grid scroll.
- **Fix direction:** In `changed cur`, for Tile view set `grid.content-y` from the target grid row and the
  tile row height (as the list branch does), and take the page step from the grid's row height.
- **Open branches:** Not changed on any of the six.
- **Verified by:** Second read of all writers of `grid.content-y` and of the page-step lines. Rests on Slint
  ListView building only visible rows; not confirmed in a running app.

### 4. low: The status line names the current board though the search covers every board (MAIN-1)

`crates/snipdeck-ui/ui/main_window.slint:3313-3316`

- **Scenario:** Search from board "Work". Results include items from "Home", each marked with its board. The
  status line reads "12 matches in Work".
- **Evidence:** `@tr("No matches in {}", root.board-name)`, `@tr("First {} matches in {}", ...)`,
  `@tr("{n} match in {}" | "{n} matches in {}" % ...)`. The Panel says "in all boards"
  (`panel.slint:2105-2106`). The test comment at `main_window.rs:2114` expects "in all boards".
- **Why tests miss it:** The Rust tests check the rows, not the Slint status text.
- **Fix direction:** Use "in all boards" while searching, as the Panel does.
- **Open branches:** Not changed on any of the six.
- **Verified by:** Second read of the status text and of `searching_covers_every_board_and_ends_when_a_section_opens`
  (`main_window.rs:2099`).

### 5. low: Key names in Main's menus and key caps are fixed English (MAIN-19)

`crates/snipdeck-ui/ui/main_window.slint:1192`, `:1198`, `:1204-1221`, `:2106`, `:3061-3063`, `:3481-3482`

- **Scenario:** German UI: menus show "Ctrl+E", "Del", "Shift+Enter" where the rest of the app and Windows
  say "Strg", "Entf", "Umschalt+Eingabe".
- **Evidence:** The shortcut strings are literals, not `@tr`; the German catalogue has "Strg" for other
  strings.
- **Why tests miss it:** The i18n check counts `@tr` strings; a literal is invisible to it.
- **Fix direction:** Build the labels from translated key names in one place.
- **Open branches:** Not changed on any of the six (`dropdowns` touches other menus only).
- **Verified by:** Grep of the listed lines.

### 6. low: The empty state ignores Filter menu criteria (MAIN-28 remainder)

`crates/snipdeck-ui/ui/main_window.slint:3045-3072`, `:1403`

- **Scenario:** Filter > "Pictures" in a list that has only text items. The pane says "This list is empty"
  with a "New item" button, though the list has items and a filter hides them.
- **Evidence:** The empty state branches on `root.searching`, `root.label-filter >= 0` and the section. It
  does not read `root.filter-chips`, which `filter-count()` (mw:1403) counts along with the label.
- **Why tests miss it:** Empty-state tests cover search and the tag filter only.
- **Fix direction:** Treat `filter-count() > 0` as the filtered case: "Nothing matches the filter" with
  "Clear filter".
- **Open branches:** Not changed on any of the six.
- **Verified by:** Second read of the empty-state branches.

### 7. low: Keyboard cursor in the sidebar can sit below the visible part on a short window

`crates/snipdeck-ui/ui/main_window.slint:3322-3330`, `:1742-1754`, `:1810-1822`

- **Scenario:** Short window, many lists and tags. Arrow down through the sidebar into the tags. The rail
  scrolls less than needed and the cursor row is partly or fully under the bottom edge.
- **Evidence:** The reveal in `changed nav-cursor` uses `nav-head-h` = `(compact ? Space.s2 :
  max(Space.hit, Type.line-xs + Space.s2)) + Space.s0-5` (mw:3322). The header rows that hold "Add list" and
  "Manage tags" are `root.ctl-h + Space.s1` high (mw:1742-1754, 1810-1822). The estimate is short by the
  difference for each header above the cursor.
- **Why tests miss it:** No test reads the rail scroll after a cursor move.
- **Fix direction:** Derive the offset from the real header height, or from the row's own `y`.
- **Open branches:** Not changed on any of the six.
- **Verified by:** Second read of both heights. The size of the error was not measured.

### 8. low: "Nest under" and Filter > Tags choosers can run off the bottom at large text

`crates/snipdeck-ui/ui/main_window.slint:1072-1073`, `:3625-3626`, `:3643`

- **Scenario:** Text at 225 %, a row near the bottom: open "Nest under" or Filter > Tags. The chooser's lower
  part is outside the window.
- **Evidence:** Both clamp with unscaled `root.width - 240px` and `root.height - 300px`; `open-chooser`
  (mw:1088-1089) scales the same numbers. The chooser re-clamps x (mw:3642) but takes y as given (mw:3643).
- **Why tests miss it:** `main_fit.rs` has no scene with these choosers open.
- **Fix direction:** Route both through `open-chooser`, or clamp y against the chooser's own height.
- **Open branches:** Fixed on `dropdowns` (#37) (placement by `Dropdown.y` / `max-h`). Not on the others.
- **Verified by:** Second read of the three places; `git show` on `dropdowns`.

### 9. low: Keyboard-opened sidebar and Recent menus open at a fixed spot; focus after the Filter and board menus goes to the list (MAIN-6, MAIN-56 remainders)

`crates/snipdeck-ui/ui/main_window.slint:1662`, `:2429`, `:2433`, `:1143-1149`

- **Scenario:** Menu key on the tenth sidebar list: the menu opens at the top of the rail, away from the
  row. The same for a Recent row far down. Open Filter from its button with the keyboard, press Esc: focus
  lands in the item list, not on the Filter button.
- **Evidence:** Sidebar opens at `(root.view-w, root.bar-h + Space.s8)` (mw:1662); Recent at
  `(sidebar-w + pad*2, bar-h*2 + s8)` (mw:2429, 2433). `open-filter-menu` (mw:1143-1149) sets no
  `menu-origin`, so `restore-focus` (mw:929-943) takes the default.
- **Why tests miss it:** Tests check that a menu opens, not where, and check focus return for Help, View and
  Sort only.
- **Fix direction:** Use the cursor row's y as the item list does (mw:1095-1106); add origins for Filter and
  the board menu.
- **Open branches:** `dropdowns` changes the placement of Sort and Filter only; these are not fixed anywhere.
- **Verified by:** Second read of the four places and `restore-focus`.

### 10. low: Enter with several rows selected uses the first selected item, not the cursor row

`crates/snipdeck-ui/ui/main_window.slint:2547-2553`, `:1206`;
`crates/snipdeck-app/src/controller/main_ctl/items.rs:44-47`

- **Scenario:** Select rows 2, 5 and 9 with the cursor on 9; press Enter. Item 2 is pasted. The menu shows
  "Use" disabled for a multi-selection.
- **Evidence:** The key handler sends Use with no multi-selection guard; `main_action` takes
  `items.first()` of the selection.
- **Why tests miss it:** Use is tested with a single row.
- **Fix direction:** Either ignore Enter for a multi-selection (as the menu does) or act on the cursor row.
- **Open branches:** Not changed on any of the six.
- **Verified by:** Second read of the key handler and `main_action`.

### 11. info: Small i18n and wording leftovers

- `crates/snipdeck-ui/ui/main_window.slint:3004`: the Recent row preview joins app and age as
  `entry.app + " · " + ...`; word order is fixed.
- `crates/snipdeck-app/src/controller/main_ctl/detail.rs:58-62`, `:141`: Detail pane dates use the fixed
  form `%Y-%m-%d %H:%M` and tags are joined with ", ".
- `crates/snipdeck-ui/ui/components/detail-pane.slint` (`format-name`): formats are joined with ", ".
- `crates/snipdeck-ui/ui/main_window.slint:3056`: "Pin the snippets you use most" (the rest says "items").
- **Open branches:** Not changed on any of the six. **Verified by:** one read each.

## Dropped after second look

- Ctrl+E / Ctrl+P / Ctrl+D / Alt+Enter on a header row: the controller filters headers out (`items.rs:35-41`, `main_window.rs:1577-1593`).
- Item menu index going stale while the menu is open: rows do not change under an open menu in normal use.
- Thumbnail queue keyed by row index: the cache is keyed by item id.
- Sidebar wheel scroll with `interactive: false`: the wheel still scrolls.
- Tag chip hue index out of range: labels are 0..7.
- Detail pane keeps "Show all" state between two items with the same title and creation minute: too rare to matter.

## Clean areas (checked, nothing found)

- Root key capture (Ctrl+B/K/F/N/W/Z/Y, F1, F6, `/`) and its guards while typing (mw:1419-1525).
- Alt+arrow reorder of items, lists and boards, with announcements.
- Confirm dialog focus (Cancel first) and kinds 2 to 5.
- View, Sort and Filter menus: check marks and state.
- Splitter: keyboard, double-click reset, 24 px target.
- Bulk bar actions and the chooser placement they set.
- Status line as a live region; Recent messages dialog.
- Detail pane: labels for assistive technology, clipped preview and "Show all".
- Export result and Undo toasts in `main_ctl/lists.rs` and `main_ctl/items.rs`.
- Minimum window size and toolbar tiers at 1x, 1.5x and 2.25x (by reading; covered by `main_fit.rs`, not run).
