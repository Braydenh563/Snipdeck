# Recent changes audit 3 (snapshot 9168f077)

## Scope and method

- **Range:** `b20e19eb..9168f077` (79 commits, 143 files, +6337/-1906). Every non-doc change was read as a diff (`git diff b20e19eb 9168f077 -- <path>`), then the surrounding code in the snapshot.
- **Read:** all changed Rust in `snipdeck-app`, `snipdeck-platform`, `snipdeck-portable`, `snipdeck-symbols`, `snipdeck-core`; all changed Slint (`item-viewer`, `item-card`, `detail-pane`, `empty_state`, `settings`, `symbols`, `panel`, `main_window`); the test diffs (checked for weakened tests); `scripts/symbols.py`, `third_party_notices.py`, `tools/windows-test/*`; the `.po` changes for reused msgids.
- **Run:** `python3 scripts/i18n.py check --strict` in the snapshot: exit 0. No cargo, no app run.
- **Open branches:** `dropdowns`, `template-help`, `boards-manage`, `boards-drag`, `ci-split` were diffed against the merge base for every file a finding names. `edge-polish` has no merge base with the snapshot; by content it is an older tree (no `item-viewer.slint`, no `last_grip`), so it fixes nothing here. `claude/perf-lag` and `claude/symbols-math-runes` are not on remote, could not check (perf-lag could bear on finding 2).
- **Not verified:**
  - Nothing was measured in a running app. The a11y findings are from reading the Slint, not from a screen reader.
  - Windows-only code (`windows/edge_reset.rs` subclass, `held_after_release` on real keys, AltGr) was read, not run.
  - Golden images were not viewed. The contrast of the key caps on the primary `EmptyAction` button is unchecked.
  - Not read: `scripts/symbols_font.py`, the `.pot` diff, `Cargo.lock`, `controller/tests/click_modes.rs`, `tests/dock.rs`.

## Earlier findings: status

final.md's four findings were reported fixed in final2 and nothing in this range reopens them. final2.md:

| id / title | status | evidence |
|---|---|---|
| 1. Symbols group strip hides rows / gap | fixed | Strip is `for grow in root.groups` over a `SymbolGroup` model (`symbols_binding.rs:186-194`); test `the_group_strip_has_one_button_per_group`; commit afe7ea01. |
| 2. HC sidebar focus ring invisible on the selected row | still open | `sidebar-item.slint:107-112` unchanged: ring is `Theme.focus-ring`, inset. File not in the range. |
| 3. HC / Cards Panel cursor row is only a 2 px bar | still open | `item-card.slint:486` cursor fill is still `bg-hover`; the bar now takes `bar-tint` but in HC falls back to the accent. No HC border for the cursor row was added. |
| 4. Recent list and Picker cursor use the selection fill | still open | `panel.slint:2629` `selected: i == root.rsel`; `picker.slint:668` `selected: i == root.sel`. |
| 5. Recent does not keep its place when scrolled | still open | `panel.slint:2600-2604`: only `viewport-y` was renamed to `content-y`; `rsel` still does not follow the shifted rows. |
| 6. Revealed secret cut by `chars().take(PREVIEW_CHARS)` | still open, one more copy | `use_ctl.rs:256`, `controller.rs:790`, and now `main_ctl.rs:302` (`reveal_sensitive`). None calls `Item::preview_of`. |
| 7. `paste_create` / `read_inline` / `submit_fill` only called by tests | still open | `create_ctl.rs:68`, `use_ctl.rs:451`; no caller outside tests. |
| 8. Docs drift | still open | `DESIGN.md:276` ("Selection is a fill ... No coloured edge"), `DESIGN.md:89` ("2px offset"), `docs/SPEC.md:63` ("quick new note"). The HANDOVER strip line is now true. |
| 9. Test names / `first_row_of` u32 underflow | still open | `crates/snipdeck-ui/tests/panel.rs:180` `bar_top - 4`; names at `:224`, `:1228` unchanged. |

No open branch touches any of the files above in a way that fixes 2 to 9 (`boards-manage`/`boards-drag` change `main_ctl.rs` but not `reveal_sensitive`).

## New and still-open findings, most severe first

### 1. medium: the viewer's text is labelled "Content", so a screen reader reads the label and not the text
`crates/snipdeck-ui/ui/components/item-viewer.slint:171-172`
- **Scenario:** a screen-reader user presses Space on an item to read the whole text. The body `Text` announces "Content". The picture has the same shape ("Picture") but that is correct for an image.
- **Evidence:** `accessible-role: text; accessible-label: @tr("Content");` on the `Text` whose `text` is the item. In Slint the label of a `Text` defaults to its text; setting it replaces it. The focused element is the `FocusScope` (`:49-51`, groupbox "Viewer: title"), which carries no content either.
- **Why tests miss it:** the UI tests check that the viewer opens and what `data.text` holds, not the accessible tree.
- **Fix direction:** drop the label (the default is the text), or put the text in `accessible-value` / `accessible-description`.
- **Open branches:** none touch the file.
- **Verified by:** second read of the file. Not verified with a screen reader.

### 2. medium: an open viewer on a picture decodes the PNG and re-sends the image on every sync
`crates/snipdeck-app/src/controller/main_ctl/detail.rs:265-271`, `crates/snipdeck-app/src/controller/panel.rs:783-788`, `crates/snipdeck-app/src/thumb_cache.rs:42-46`, `crates/snipdeck-app/src/binding.rs:1742`, `crates/snipdeck-app/src/main_binding.rs:1719`
- **Scenario:** the viewer is open on a large picture. Each `sync` (any callback, a new clipboard copy, a dock or drag timer tick) rebuilds the view.
- **Evidence:**
  - `viewer_content` runs `item_png` → `decode_preview` → `thumbnail_within(.., VIEWER_SIDE = 2048)` → `Thumb::new` on every call. There is no cache, unlike `detail_body`.
  - `Thumb`'s `PartialEq` is `Rc::ptr_eq`, so a fresh `Thumb` never equals the last one. `differs(&|p| p.viewer == view.viewer ...)` is then always true and `set_viewer` uploads a new image each time.
  - In the Panel, `shown != view` is also always true, so the whole render pass runs.
  - For text, up to 200 000 characters are read and compared on each sync.
- **Why tests miss it:** tests assert the content of one `viewer_view()` call, never that two calls are equal or cheap.
- **Fix direction:** cache the `ViewerView` by `(item id, revealed, item updated stamp)` as `detail_body` does; return the cached `Thumb`.
- **Open branches:** none touch these lines. `claude/perf-lag` is not on remote, could not check.
- **Verified by:** second read of all five sites. Cost not measured.

### 3. medium (still open, final2 #2): high contrast: sidebar focus ring invisible on the selected row
`crates/snipdeck-ui/ui/components/sidebar-item.slint:107-112`
- **Scenario / Evidence:** as in final2 finding 2. The file is unchanged in the range.
- **Why tests miss it:** no HC render of a focused, selected sidebar row.
- **Fix direction:** in HC use the highlight-text colour for the ring on the selected row.
- **Open branches:** none touch the file (`edge-polish` holds an older copy with the same ring).
- **Verified by:** snapshot read.

### 4. medium (still open, final2 #3): high contrast and Cards: the Panel cursor row is shown by a 2 px bar only
`crates/snipdeck-ui/ui/components/item-card.slint:486`
- **Scenario / Evidence:** as in final2 finding 3. The range changed the bar's colour source (`bar-tint`), and HC still gets the accent bar with no border or fill change.
- **Why tests miss it:** no HC golden for the cursor row.
- **Fix direction:** an HC border on the cursor row.
- **Open branches:** none.
- **Verified by:** snapshot read.

### 5. low: the viewer has no Tab trap
`crates/snipdeck-ui/ui/components/item-viewer.slint:49-88`
- **Scenario:** viewer open, press Tab. `key-pressed` rejects Tab, so focus moves to the viewer's own buttons and then on to controls behind the scrim. Keys then act on hidden content while the viewer still covers it.
- **Evidence:** no Tab / Backtab branch in the handler. `dialog.slint:88-90, 168` has the trap this overlay lacks.
- **Why tests miss it:** viewer tests send Esc, Space and arrows only.
- **Fix direction:** the Dialog's pattern: cycle Tab inside the card.
- **Open branches:** none touch the file.
- **Verified by:** second read. Not run.

### 6. low: Main window, "Single click uses it": a double-click uses the item three times
`crates/snipdeck-ui/ui/main_window.slint:2708-2714` (rows), `:2881-2886` (tiles), `crates/snipdeck-ui/ui/components/item-card.slint:863-866, 891-892`
- **Scenario:** the new single-click setting is on; the user double-clicks a row out of habit.
- **Evidence:** `MainCard` is `pick-mode: true` (`main_window.slint:233`). Each button release calls `picked`, which now calls `root.act(ItemAction.use, i)`. The `double-clicked` handler also calls `root.use()` in pick mode. That makes use, use, use. Two would be inherent to the mode; the third is not.
- **Why tests miss it:** `click_modes` tests drive the controller; the Slint tests click once.
- **Fix direction:** in `double-clicked`, skip `use()` when the single click already used (pass `click-uses` to the card), and ignore the second release.
- **Open branches:** `dropdowns`, `boards-manage`, `boards-drag` change `main_window.slint` but not these handlers.
- **Verified by:** second read of both files. Not run.

### 7. low: Panel grip: two quick resizes on one edge count as a double-click and reset the size
`crates/snipdeck-app/src/controller/panel.rs:802-811`
- **Scenario:** the user drags the right edge, lets go, and grabs it again within 500 ms to adjust. The second press resets the width and starts no resize.
- **Evidence:** `double` checks only `last == edge` and the time gap (`GRIP_DOUBLE_PRESS_MS = 500`). It does not check that the first press ended without a size change or that the pointer did not move.
- **Why tests miss it:** tests press twice with a fixed clock and no resize in between.
- **Fix direction:** clear `last_grip` when the frame changed since the first press (`remember_frame`), or compare the frame at both presses.
- **Open branches:** `edge-polish` has no `last_grip`; none fix it.
- **Verified by:** second read. Windows behaviour not run.

### 8. low: Settings "last backup" line mixes two files
`crates/snipdeck-app/src/settings_binding.rs:1246-1260`
- **Scenario:** the newest backup file is cut off (unreadable); an older one is good.
- **Evidence:** the date comes from `state.backups.first()` (newest file); size and item count come from `state.last_backup` (`newest_readable`, `:1414-1417`). The line shows the bad file's date with the good file's size and count. The comment at `:1412` says the cut-off file must never stand for a good one.
- **Why tests miss it:** the tests have a readable newest file.
- **Fix direction:** take the date from `state.last_backup` too, falling back to `first()` only when nothing is readable.
- **Open branches:** none touch the file.
- **Verified by:** second read.

### 9. low: a secret revealed in the viewer stays revealed if focus leaves while Space is held
`crates/snipdeck-ui/ui/components/item-viewer.slint:57-63, 81-86`
- **Scenario:** hold Space on a masked secret in the viewer, then Alt+Tab (or click another window). The key release never reaches the viewer.
- **Evidence:** `held` stays true and the controller's `revealed` stays set; nothing clears either on deactivation (`revealed = None` is set on lock, list change and close of the Panel, not on Main window blur). The viewer shows the whole secret, not a one-line preview. The next Space press does nothing (`held` is already true); its release hides it.
- **Why tests miss it:** tests send press and release as a pair.
- **Fix direction:** reset `held` and call `reveal(false)` when the scope loses focus and on close.
- **Open branches:** none.
- **Verified by:** second read of the viewer and the controller's clear sites. Window deactivation not run.

### 10. low: the Panel's click settings do not apply to rows in the Recent tab
`crates/snipdeck-ui/ui/panel.slint:2618-2650`
- **Scenario:** Settings: "Double click uses it". In the Recent tab a single click still pastes, and a double-click opens Save.
- **Evidence:** the item rows set `route-clicks: true` (`:2396`); `rcard` does not, so its `use` fires on a single click and calls `recent-used` directly. Middle click does nothing there.
- **Why tests miss it:** `click_modes` covers item rows only.
- **Fix direction:** route Recent rows through `click_action`, or say in the setting's description that it covers saved items only.
- **Open branches:** `dropdowns` changes `panel.slint` elsewhere; none fix it.
- **Verified by:** second read. May be intended; no decision is recorded in `.claude/now.md`.

### 11. low: backup row label builds a sentence from a translated adjective
`crates/snipdeck-ui/ui/settings.slint:1756`
- **Scenario:** German UI, screen reader on a backup row: "Täglich Backup vom ..." (ungrammatical).
- **Evidence:** `@tr("{} backup of {}, {}", root.kind-name(backup.kind), ...)`; the de `.po` has "{} Backup vom {}, {}" with "Täglich", "Wöchentlich" as the kinds.
- **Why tests miss it:** `i18n.py check --strict` checks placeholders, not grammar.
- **Fix direction:** one full string per kind.
- **Open branches:** none.
- **Verified by:** `.po` read.

### 12. low: the viewer cannot be scrolled sideways from the keyboard
`crates/snipdeck-ui/ui/components/item-viewer.slint:64-79`
- **Scenario:** Wrap off on a long line, or a picture at actual size wider than the card. Only Up, Down, Page and Home/End are handled, all on `content-y`.
- **Evidence:** no Left/Right branch and no horizontal scrollbar in the file.
- **Why tests miss it:** tests cover vertical keys.
- **Fix direction:** Left/Right move `content-x`; show a horizontal bar.
- **Open branches:** none.
- **Verified by:** second read.

### 13. low (unverified on Windows): paste and selection capture wait up to 1 s on the calling thread while Alt or Win is held
`crates/snipdeck-platform/src/pipeline.rs:384-396`, used at `pipeline.rs:362` and `crates/snipdeck-app/src/selection.rs:75`
- **Scenario:** a hotkey with Alt is held down a moment too long: the loop sleeps in `POLL_INTERVAL` steps until release or `RELEASE_WAIT_CAP`. If this runs on the UI thread the window is frozen for that time. AltGr reports as Ctrl+Alt on Windows, so a caller reached while AltGr is down waits too.
- **Evidence:** the loop above. Which thread calls it, and whether trigger expansion reaches it with AltGr down, was not established.
- **Why tests miss it:** the fake `Timing` does not block.
- **Fix direction:** confirm the thread; if it is the UI thread, poll from a timer.
- **Open branches:** `edge-polish` holds an older `pipeline.rs` without this function.
- **Verified by:** code read only.

### 14. low (still open, final2 #4): Recent list and Picker cursor use the selection fill
`crates/snipdeck-ui/ui/panel.slint:2629`, `crates/snipdeck-ui/ui/picker.slint:668`. Unchanged. Open branches: none.

### 15. low (still open, final2 #5): Recent does not keep its place or cursor when a new copy arrives
`crates/snipdeck-ui/ui/panel.slint:2600-2604`. Rename only. Open branches: none.

### 16. low (still open, final2 #6): revealed secret is cut differently from other previews, now in three places
`crates/snipdeck-app/src/controller/use_ctl.rs:256`, `crates/snipdeck-app/src/controller.rs:790`, `crates/snipdeck-app/src/controller/main_ctl.rs:302`. Open branches: `boards-manage` edits `main_ctl.rs` but not this.

### 17. low (still open, final2 #7): `paste_create`, `read_inline`, `submit_fill` are called only by tests
`crates/snipdeck-app/src/controller/create_ctl.rs:68`, `crates/snipdeck-app/src/controller/use_ctl.rs:451`. Open branches: none.

### 18. low (still open, final2 #8): docs drift
`DESIGN.md:276`, `DESIGN.md:89`, `docs/SPEC.md:63`. Open branches: none fix these lines.

### 19. low (still open, final2 #9): `first_row_of` u32 underflow and stale test names
`crates/snipdeck-ui/tests/panel.rs:180, 224, 1228`. Open branches: none.

### 20. info: small leftovers from the range
- `crates/snipdeck-app/src/main_binding.rs:99-103`: the doc comment for `EDITOR_WIDTH` now sits above `MAIN_DEFAULT_WIDTH`.
- `crates/snipdeck-app/src/controller.rs:420-423`: `last_grip` was inserted between `resize_at`'s doc comment and its field.
- Code comments name "Settings > Panel" and "Settings > Main window"; the rows live under "Opening the Panel" and "Appearance".
- `detail-pane.slint` `item-key` is `title + "|" + created`: two items with the same title and minute share the Show all state.
- `tools/windows-test`: `Get-RunningAppLine` calls any non-`snipdeck-app` exe "The M2 test helper".
- `watch_place` calls `reset_width_on_border_double_click` on every `Resized` (cheap, but repeated). On Windows the edge reset can place the Main window partly off a small monitor: unverified.

## Dropped after second look

- Panel capture handler steals viewer keys: the viewer is a sibling of `scope`, not a child.
- Space opens the viewer for a hidden row in the Recent or Symbols tab: guarded by `!root.list-hidden`.
- Panel single-click mode pastes twice on a double-click: inherent to the mode and older than the range.
- Backup tags disagree with retention: `the_tags_shown_match_what_the_retention_policy_keeps` covers it.
- Kaomoji and character glyphs missing from the Symbols font: `tests/glyphs.rs` covers it.
- Reused msgids (Manual, Enter, Paste, Copy only, Content, Picture, Close, Show all) mistranslated: de/fr/ja read correctly in each use.
- Dock `started_docked` regression: logic and new tests agree.
- Panel tooltips still say "(Enter)" when Enter copies: no such tip in `panel.slint`.
- Main viewer left open on lock: `revealed` is cleared, so a secret is masked again.
- Weakened tests: none. `toast_fill_is_ink` moved its band with a stated reason; the "Space does nothing" assertion was replaced by the viewer expectation.

## Clean areas (checked, nothing found)

- `click_action` table and `click_row` (`panel_ctl.rs:598-643`).
- `backup::kinds` / `tier_pick` (`snipdeck-portable/src/backup.rs:436-475`).
- Pure `edge_reset.rs` logic and its tests.
- `recent::title_line`, `selected_pins` / `PinMix`, `palette::grip_tint` / `row_bar_tint`, `dock_ctl::at_edge`.
- Symbols: `blank_label` stand-ins, `SymbolGroup` strip, `selected-cell` preview, `scripts/symbols.py`, `third_party_notices.py`.
- `detail-pane.slint` Show all / Show less and "Open in viewer".
- `empty_state.slint` `EmptyAction` (structure; contrast not measured).
- i18n: strict check passes.
