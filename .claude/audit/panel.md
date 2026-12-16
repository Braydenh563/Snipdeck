# Panel audit 3 (snapshot 9168f077)

## Scope and method (files read, what was not verified)

- **Read in the snapshot** (line ranges, after grepping): `crates/snipdeck-ui/ui/panel.slint` (window header 196-208, properties 590-690, functions 930-1235, the whole key handler 1244-1720, frame strip 1960-1990, tab row 2120-2165, dock handle 3470-3487); `picker.slint` (150-200, 280-300, 355-560, 640-700); `components/command-palette.slint` (whole); `main_window.slint` (palette host 3676-3696, capture guard 1420-1436); `controller/panel.rs` (770-930); `controller/use_ctl.rs` (655-900); `controller/trigger_ctl.rs` (20-236, 370-457); `controller/commands_ctl.rs` (46-58); `usecase.rs` (86-100, 190-345); `snipdeck-platform/src/pipeline.rs` (poll, constants); `keys.rs` (75-100); `frame.rs` (clamp); `picker.rs` (scope, load, search); greps over `commands.rs`, `binding.rs`, `dock_ctl.rs`, `typing_worker.rs`, `windows/typing_hook.rs`, `windows/keyboard.rs`, `tip-host.slint`, `lists-menu.slint`, `pinned-strip.slint`, `quick-add.slint`, the Picker and palette tests.
- **Run:** `python3 scripts/i18n.py check --strict` in the snapshot: exit 0. No cargo, no app.
- **Earlier reports read:** the audit 1 panel report (45 findings, head 2d8ec99f), `final.md`, `final2.md`. The reports of `recent3`, `data` and `platform` were skimmed; nothing below repeats them.
- **Open branches:** for every file a finding names, `git diff --stat 9168f077 origin/claude/<b>` was run for `dropdowns`, `template-help`, `boards-manage`, `boards-drag`, `ci-split`. The first four differ only by lacking the snapshot's last commits (the same 53 deleted lines in each); `ci-split` does not touch the files. `edge-polish` is an older tree (see recent3). None fixes a finding below. `claude/perf-lag` and `claude/symbols-math-runes`: not on remote, could not check.
- **Not verified:**
  - Nothing was run. Every finding is from reading code. No pixel, bounding box or screen reader was checked.
  - Findings 1 and 2 depend on Slint behaviour (default Tab order; the key text for Alt+key on a non-US layout). The Slint source was not on this machine, so both are unconfirmed.
  - Everything Windows-only: the typing hook, Backspace counts, `SendInput`, docking, minimum window sizes enforced by the OS.
  - Not re-read: `dock.rs`, most of `dock_ctl.rs`, `panel_ctl.rs`, `panel_select.rs`, `recent_ctl.rs`, `picker_binding.rs`, `lists-menu.slint` beyond greps, the Symbols and Colours tabs, layout at 2.25x (no measurement possible).

## Earlier findings: status

Audit 1 (PANEL-1 to PANEL-45):

| id / title | status | evidence |
|---|---|---|
| PANEL-1 palette: "trash" + Enter trashes the item | fixed | `commands.rs:267-295` (`destructive()` never wins a tie); test `:1008-1012`. |
| PANEL-2 palette lacks commands | mostly fixed | Undo, Redo, NewBoard, Lock, Quit, UsePlain, Restore, DeleteForever, Import, Export, BackUpNow, EmptyTrash added (`commands.rs:116-138, 200-211`). Still none for dock or float, layout, typing expansion, pause Recent, sort, go to a board or list by name, move to list, paste stack. Info. |
| PANEL-3 palette only in Main, wrong context | fixed (by passing the context) | `commands_ctl.rs:50-56` `ask_commands` arms `palette_armed` with the Panel's row. The palette still opens in Main. |
| PANEL-4 toggle names, hidden unavailable commands | fixed | "Hide Panel" / "Show Panel", "Let Panel close" (`commands.rs:111, 468-470, 849`); unavailable rows stay, dimmed, with a reason (test `:1273`). |
| PANEL-5 no fuzzy match, no Page/Home/End | fixed | `commands.rs:570-603` (`fuzzy`, folded); `command-palette.slint:197-218`. |
| PANEL-6 palette JSON parsed per call | fixed | `palette.rs:14-15` `LazyLock`. |
| PANEL-7 Ctrl+Z in Symbols search | fixed | `panel.slint:820, 1426-1430` `field-owns-edit-keys`. |
| PANEL-8 Ctrl+F and Ctrl+N on Symbols and Colours | fixed | `panel.slint:1171-1184` (`search-ticks`), `:1411-1414`. |
| PANEL-9 lists-in-menu: Symbols and Colours unreachable | fixed | `lists-menu.slint:20-26, 40`; `panel.slint:682`. |
| PANEL-10 no Home/End, no Alt+1-9 or F2 on Recent | fixed | `panel.slint:1334-1341, 1466-1470, 1596`; `picker.slint:442-445`. |
| PANEL-11 stale query after Symbols | fixed | `panel.slint:1007-1013` `leave-list-view`, called by both. |
| PANEL-12 min and max width do not follow the text scale | partly open | Slint `min-width` now grows with the header (`panel.slint:204`). The Rust limits do not: finding 8. |
| PANEL-13 paste sleeps on the UI thread | mostly fixed | Polled tail (`controller.rs:238-241`, `use_ctl.rs:740-760`, `pipeline.rs:242-278`). Residual: finding 5. |
| PANEL-14 three target probes per foreground change | fixed | `controller.rs:1340-1341` "One probe for the whole event". |
| PANEL-15 app names from file stems | fixed | `panel.rs:1611`, `snipdeck-platform/src/app_names.rs`. |
| PANEL-16 no undo of an expansion | fixed, with two new defects | `trigger_ctl.rs:27-34, 406-457`. Findings 3 and 4. |
| PANEL-17 silent skipped trigger | fixed | `trigger_ctl.rs:52-110` `SkipReason`, shown in Troubleshoot. |
| PANEL-18 hook drops all injected keys | fixed | `typing_hook.rs:335` skips only `OWN_INPUT_TAG`; `keyboard.rs:131`. |
| PANEL-19 dead keys and IME | partly fixed | Dead keys are composed (`typing.rs:172-186`, `ToUnicodeEx` flag 0x4). IME composition still resets the buffer (`typing.rs:156`), so no trigger fires while composing in ja or zh-Hans. By design in the comment; info. |
| PANEL-20 worker wakes every 100 ms, N+1 reads | fixed | `typing_worker.rs:362-366` blocks unless a hint shows; `trigger_ctl.rs:126-144` one pass over the cached library. |
| PANEL-21 erase checks only the exe name | fixed | final.md ("`fill_erase` now keeps the window"); `trigger_ctl.rs:427-441` compares app and window. |
| PANEL-22 silent drops | fixed | `use_ctl.rs:82` `FormClosed`, `:639` `StackRunning`. |
| PANEL-23 Picker scopes, no "more" line | fixed | `picker.rs:23-37` (List, Recent, Tag); `picker.slint:617` "Showing the first {}". |
| PANEL-24 Picker open clones every item | not re-measured | `picker.rs:119-135` uses the cached snapshot, `positions` is a field (`:78`). `tests/budget.rs:254-255` now measures it (ignored test). Places are still built per open. |
| PANEL-25 Picker dismisses on any focus loss | fixed for chips and rows | Tests `picker_logic.rs:606-660`; rows are `keyboard-focusable: false`. Row action buttons and the scrollbar have no click test. |
| PANEL-26 Picker item shortcuts | fixed | `picker.slint:454-469, 493` (Ctrl+P, Ctrl+D, Delete, Alt+Enter, Space). |
| PANEL-27 partial send | fixed | `pipeline.rs:369` `PartlySent`. |
| PANEL-28 `wScan: 0` | fixed | `keyboard.rs:127` `MapVirtualKeyW`. |
| PANEL-29 no keyboard move or size | fixed, one defect | `panel.rs:848-910`. Finding 6. |
| PANEL-30 6 px collapsed tab | name fixed, size open | `panel.slint:3480` "Open Snipdeck Panel"; `frame.rs:16` `HANDLE_THICKNESS = 6` (WCAG 2.5.8). The pointer reveal zone is 12 px (`dock.rs:213`). Low, unchanged. |
| PANEL-31 flat More menu | fixed | `controller/panel.rs:43, 223` grouped `APP_MENU` with folding. |
| PANEL-32 per-row tooltip | fixed | `panel.slint:2359-2360, 2631-2632` `row-tip: ""`. |
| PANEL-33 tooltip not hoverable | fixed | `tip-host.slint:150, 263`. |
| PANEL-34 tooltip over its control | fixed | `tip-host.slint:116-124` (beside when neither side fits). |
| PANEL-35 100 ms ping | fixed | `tip-host.slint:22` (twice a second). |
| PANEL-36 verb and noun drift | fixed | `template_fill.slint:78` "Paste"; `quick-add.slint:112-194` "New item" / "Add". |
| PANEL-37 pin name, Esc in the name | fixed | `panel.slint:1882-1883, 1912-1913`. |
| PANEL-38 Target missing during a stack | fixed | `panel.slint:2855-2866`. |
| PANEL-39 bulk bar icon, stack bar role | not re-checked | No `flag` or `accessible-role: text` hit in a `bulk-bar`/`stack-bar` component; the bars are inline in `panel.slint` and were not re-read. |
| PANEL-40 missing paste features | partly fixed, rest deferred | F3 preview and "Paste as" built (`docs/SPEC.md:91`); paste-then-Enter and per-position chords deferred by decision (`docs/V1-PLAN.md:66`). |
| PANEL-41 empty states without an action | fixed | `picker.slint:728, 734`. |
| PANEL-42 Picker window title | fixed | `picker.slint:87`. |
| PANEL-43 dock tick every 50 ms | fixed | `dock_ctl.rs:171-180`, `dock.rs:28` `IDLE_TICK` 250 ms. |
| PANEL-44 pinned chip name | fixed | `pinned-strip.slint:45-47`. |
| PANEL-45 budget test coverage | fixed | `tests/budget.rs:254-255, 355-356` (still ignored, run by hand). |

final.md and final2.md, panel side:

| id / title | status | evidence |
|---|---|---|
| final 1: Picker reveal blank | fixed | final2; `use_ctl.rs:244-270`. |
| final 4: test-only commands | fixed | final2. |
| final2 3: HC and Cards cursor row is a 2 px bar | still open | recent3 finding 4. |
| final2 4: Recent and Picker cursor use the selection fill | still open | `panel.slint:2629`, `picker.slint:668`; recent3 finding 14. |
| final2 5: Recent cursor moves when a copy arrives | still open | recent3 finding 15. |
| final2 6: revealed secret cut differently | still open | recent3 finding 16. |
| final2 7: `paste_create`, `submit_fill` test-only | still open | recent3 finding 17. |
| final2 9: test names, `first_row_of` underflow | still open | recent3 finding 19. |

## New and still-open findings, most severe first

### 1. medium: the command palette does not keep Tab inside it
`crates/snipdeck-ui/ui/components/command-palette.slint:183-225`; `crates/snipdeck-ui/ui/main_window.slint:1428-1430, 3680-3696`
- **Scenario:** the user presses Ctrl+K, then Tab (to reach the Clear button, or by habit). The focus leaves the palette for a control of the Main window behind the scrim. The palette stays open. Esc no longer closes it, arrows no longer move it, and Enter or Space presses the hidden control.
- **Evidence:** the palette's `capture-key-pressed` handles Esc, arrows, Page, Home, End and Return and ends with `return reject`; Tab and Backtab are not named. `PaletteItem` has no focus scope (a `TouchArea` only, `:105`), `text_field.slint` has no Tab handling, so the default focus walk runs. The Main window's handler steps aside: `if (root.overlay-open) { return reject; }` (`overlay-open` includes `palette-open`, `:794`). Compare `dialog.slint:88-92`, which stops Shift+Tab at its first stop, and `picker.slint:509-516`, which takes Tab for itself.
- **Why tests miss it:** `the_palette_swallows_the_windows_other_shortcuts_while_it_is_open` (`tests/main_window_logic.rs:3160`) sends Ctrl+N only. No palette test sends Tab.
- **Fix direction:** accept Tab and Backtab in the palette's capture handler (keep the focus in the field, or cycle field and Clear). Add a test: Tab, then Esc still closes.
- **Open branches:** none touch `command-palette.slint` or these lines.
- **Verified by:** second read of both handlers and the three components under the palette. Not run; rests on Slint's default Tab order.

### 2. medium (unverified on Windows): Alt+1 to Alt+9 cannot be pressed on keyboards whose digits need Shift
`crates/snipdeck-ui/ui/panel.slint:932-935, 1466-1476`; `crates/snipdeck-ui/ui/picker.slint:284-287, 472-481`
- **Scenario:** a French user (fr is a shipped locale) on AZERTY sees the 1 to 9 badges on rows. Alt+1 does nothing: the key without Shift is `&`. Alt+Shift+1 does nothing either. The same holds for Czech and other layouts with shifted digits.
- **Evidence:** `digit(text)` matches only the strings "1" to "9". The Panel branch requires `!event.modifiers.shift`; the Picker branch `if (!event.modifiers.shift && root.digit(event.text) > 0)`. On AZERTY the unshifted key gives "&", "é", "\"" and so on, so `digit` is 0; with Shift the text is the digit but the branch is excluded. Related: Ctrl+/ for the shortcuts sheet (`panel.slint:1433`) needs Shift on de, fr and es layouts.
- **Why tests miss it:** the harness sends the text "1" with Alt; no test sends a layout's real key text.
- **Fix direction:** accept Alt+Shift+digit as well, or match the physical digit row (the host can map the key code), and show the badge only for keys that work.
- **Open branches:** none.
- **Verified by:** second read of both handlers and both `digit` functions; no other digit path exists. What text Slint reports for Alt+`&` on Windows was not checked.

### 3. low: taking back an expansion longer than 512 characters leaves the rest of it and pastes the code in the middle
`crates/snipdeck-app/src/controller/trigger_ctl.rs:384-394, 448-455`; `crates/snipdeck-platform/src/keys.rs:88-93`
- **Scenario:** a trigger expands to a 600-character signature. The user presses Backspace to take it back. One character goes with their key, 512 more are erased, about 87 characters of the expansion stay, and the typed code is pasted after them.
- **Evidence:** `last_expansion` is stored for any `chars > 0` (`.filter(|n| *n > 0)`). The undo asks for `last.chars.saturating_sub(1)` Backspaces, and `backspaces(count)` sends `count.min(MAX_BACKSPACES)` without telling the caller. The comment at `keys.rs:86` says 512 is "as long as the longest expansion the undo ... takes back", but nothing enforces that.
- **Why tests miss it:** `keys.rs:244` checks only that the vector is capped. The undo tests use short text.
- **Fix direction:** do not record an expansion over `MAX_BACKSPACES + 1` characters (no undo offered), or make the cap an error the undo refuses on.
- **Open branches:** none touch these files.
- **Verified by:** second read from `run_use_erasing` to `pipeline.rs:361`. Logic only; not run.

### 4. low (unverified on Windows): the undo counts code points, so an expansion with emoji or combined characters can erase the user's own text
`crates/snipdeck-app/src/usecase.rs:304-317`
- **Scenario:** a snippet ends in a flag, a skin-tone emoji or a family emoji. Many editors (Chromium, Edge, VS Code, new Notepad) remove such a cluster with one Backspace. The undo sends one Backspace per code point, so it erases up to four characters too many, taken from the text the user typed before the trigger.
- **Evidence:** `text.map(|t| t.replace("\r\n", "\n").chars().count())`. A family emoji is 5 code points and one cluster. The function's own doc at `trigger_ctl.rs:404` says the key counts are unverified.
- **Why tests miss it:** ASCII fixtures.
- **Fix direction:** offer the undo only when the text has no multi-code-point cluster (compare `chars().count()` with the grapheme count), until measured on Windows per app.
- **Open branches:** none.
- **Verified by:** second read; the count is used only by the undo. What each Target removes per Backspace is not measured.

### 5. low: a second use while a paste still waits blocks the window for up to 2 seconds
`crates/snipdeck-app/src/controller/use_ctl.rs:764-773, 859`
- **Scenario:** the Target's focused control ignores Ctrl+V (an Explorer file list). The user clicks a row, nothing appears, and they click again or press the paste-next hotkey. The Panel freezes until the first paste gives up (`RENDER_WAIT_CAP` = 2 s).
- **Evidence:** `run_use_erasing` begins with `self.drain_paste()`, which loops `paste_tick()` and `self.services.timing.sleep(PASTE_TICK)` on the UI thread until the paste ends. `lock_now` does the same (`lock_ctl.rs:681`). This is the remainder of PANEL-13.
- **Why tests miss it:** the fake clock's sleep advances time at once.
- **Fix direction:** refuse or queue the second use while one waits (a toast, or run it from `paste_tick` when the first ends) instead of sleeping.
- **Open branches:** none.
- **Verified by:** second read of `paste_tick`, `drain_paste` and `Waiting::poll`. Not run.

### 6. low: keyboard Move or Size does not notice a pointer drag or resize
`crates/snipdeck-app/src/controller/panel.rs:795-816, 875-896, 901-910`; `crates/snipdeck-app/src/controller/dock_ctl.rs:769`
- **Scenario:** the user starts Window > Size, then drags the Panel or an edge with the mouse (the strip stays, the grips still work). The next arrow key jumps the Panel back to the frame the mode remembered plus one step. Esc puts it back where the mode began, undoing the drag.
- **Evidence:** `frame_keys` holds `start` and `now`. Only `hide`, `dock_to`, `reset_panel_geometry` and `begin_frame_mode` clear it (four sites). `resize`, `drag_begin`, `frame_changed` and `frame_moved` do not. `frame_key` computes from `keys.now`, not from the window's real frame.
- **Why tests miss it:** `tests/dock.rs:2662-2785` drive the mode with keys only.
- **Fix direction:** end the mode (keep) in `resize` and `drag_begin`, or refresh `keys.now` from `frame_changed` and `frame_moved`.
- **Open branches:** none.
- **Verified by:** grep of every `frame_keys` site, second read. Not run.

### 7. low: Delete trashes the cursor item while the focus is on a list tab or a header button
`crates/snipdeck-ui/ui/panel.slint:1608-1618`
- **Scenario:** a keyboard user Tabs to the list tabs, lands on a list and presses Delete, expecting the list to be deleted or nothing. The highlighted item in the list goes to the Trash (with Undo).
- **Evidence:** the window-level capture handler runs before the focused control. The Delete branch checks `root.sel >= 0 && !root.searching && !root.list-hidden` only. F2, one branch above, has `!root.tabs-focused`; Enter and Space have `root.search-focused`. In delete mode the same key calls `row-delete-requested`.
- **Why tests miss it:** the Delete tests keep the focus in the list.
- **Fix direction:** add `root.search-focused` (as for Enter), or `!root.tabs-focused && !kebab.has-focus`.
- **Open branches:** none change these lines.
- **Verified by:** second read of the handler and `tab.slint` (it handles Menu and F2 only). May be intended; no decision is recorded.

### 8. low (PANEL-12, partly open): the Rust frame limits do not know the larger minimum width at a large text size
`crates/snipdeck-app/src/frame.rs:189-195`; `crates/snipdeck-ui/ui/panel.slint:204, 672, 679-680`
- **Scenario:** text scale 150 %: the Slint window's minimum width is about 334 px (260 + header growth; about 346 px at 225 %). A stored width of 300 or 320 is still placed as such. If the OS enforces the window minimum, a Panel docked right is wider than the frame the controller placed and its right edge leaves the screen until the next frame report corrects it. Keyboard Size can also step to widths the window cannot take.
- **Evidence:** `clamp` uses `PANEL_WIDTH.start()` (260) times the monitor scale. `floor-width` is read only by tests. The text scale is applied to Slint only (`binding.rs:1815`).
- **Why tests miss it:** `frame.rs` tests use the monitor scale only; the Slint test reads `floor-width` but nothing feeds it back.
- **Fix direction:** pass the window's `floor-width` (or the text scale) into `frame::clamp` and `docked_rect`.
- **Open branches:** none.
- **Verified by:** second read; arithmetic from `header-need`. Whether Windows enforces the minimum on a programmatic resize of this frameless window is not known.

### 9. low: the masked row says "Hold Space to reveal", which is false once a search is typed
`crates/snipdeck-ui/ui/picker.slint:434-440, 669`; `crates/snipdeck-ui/ui/panel.slint:1685-1691`
- **Scenario:** in the Picker the user types "bank", the sensitive row shows "Hidden. Hold Space to reveal.", and Space adds a space to the search. Nothing is revealed. The Picker is a search-first surface, so this is the usual case there.
- **Evidence:** the reveal needs `root.query == ""` (Picker) or `!root.searching` (Panel); the hint is unconditional.
- **Why tests miss it:** the reveal tests run with an empty query.
- **Fix direction:** a second gesture that works with a query (Ctrl+Space), or a hint that names press-and-hold with the pointer while a query is typed.
- **Open branches:** none.
- **Verified by:** second read of both handlers.

### 10. low (PANEL-30, still open): the collapsed dock tab is 6 px thick
`crates/snipdeck-app/src/frame.rs:16`
- Unchanged: a 6 px click or touch target (WCAG 2.5.8 asks for 24 px). The hover reveal zone is 12 px. The accessible name is fixed.

### 11. info: smaller leftovers
- Palette status line joins label and hint with `": "` in code (`command-palette.slint:141`); French spacing before a colon cannot be translated.
- PANEL-2 remainder: no palette commands for dock or float, layout, typing expansion, pause Recent, sort, or go to a named board or list.
- PANEL-19 remainder: no trigger fires during IME composition (ja, zh-Hans).
- PANEL-40 remainder is deferred by decision (`docs/V1-PLAN.md:66`).

## Dropped after second look

- `held-reveal` stuck after Alt+Tab with Space held: reset by `changed revealed-index` (`panel.slint:660-664`, `picker.slint:112-116`).
- Frame mode surviving a hide: `hide` clears `frame_keys` (`controller.rs:1203`).
- `close-recent` firing `recent-toggled(false)` when only Symbols was open: `set_recent_open(false)` is idempotent.
- `changed recent-available` not telling the controller: `set_recent_open` already ands with the setting.
- AltGr characters taken as Ctrl shortcuts: every Ctrl branch requires `!event.modifiers.alt`.
- Ctrl+Tab stops when only one of Symbols and Colours is on: the index arithmetic holds.
- PANEL-25 (Picker closes on a click inside): chip and row click tests exist; rows are not focusable.
- Picker Space on an out-of-range row: `sel` is clamped by the property.
- A paste left unrestored at lock: `lock_now` drains it.

## Clean areas (checked, nothing found)

- Panel key handler order: frame mode, group rename, Colours popups, menus, suggestions, quick add, Ctrl block, Alt block, IME guard, Esc ladder.
- `field-owns-edit-keys` for Ctrl+Z and Ctrl+Y; `leave-list-view`; `open-search` per tab.
- Picker key handler: scope cycling, Ctrl+Home and End, tag stepping, Delete only with an empty query, IME guards.
- Palette: destructive commands never win a tie, fuzzy and folded match, Page, Home and End, disabled rows do not run.
- Paste tail: polled, restores only a complete snapshot, leaves the item when the Target never asks.
- Typing: own input tagged and skipped, the worker blocks when idle, sensitive items never expand, the undo checks app and window before sending.
- Dock tick interval; hide clears drag, frame mode and Panel modes.
- i18n: `scripts/i18n.py check --strict` passes; no `@tr` concatenation in `panel.slint`, `picker.slint`, `lists-menu.slint`, `pinned-strip.slint`.
