# Audit 5: perf
Snapshot dfa50fd7 (git archive). Read-only: code read in the snapshot, diffs c7e8365d..dfa50fd7 read with git. No cargo, nothing run, nothing measured: every cost is derived from the code, and every number is an estimate for the seeded library of the brief (10,000 items, 50 lists, 5 boards, 200 tags, some 1 MB pictures). Windows behaviour is unverified on Windows; running-UI claims are read from source.

Read: `binding.rs` (redraw registry, paste/toast/dock/drag/idle/settings timers, Panel sync), `main_binding.rs` (sync entry, query debounce, thumbnail passes), `controller/main_ctl.rs` (`main_screen`), `main_ctl/boards.rs`, `main_ctl/detail.rs`, `main_ctl/editors.rs` (trash board), `controller/use_ctl.rs` (capture, paste stack, paste tick, drain), `controller/hint_ctl.rs`, `hints.rs` (outline), `controller/toast_ctl.rs` (shortcut tips), `controller/palette_ctl.rs`, `selection.rs`, `presses.rs`, `repaint.rs`, `dropdown_window.rs`, `settings_binding.rs` (backups), `long_text.rs` (diff), `main.rs` (diff, timers), `main_window.rs` (`rows`), `index_cache.rs` (Recent cache), store `fts.rs`, `trash.rs` and `repo.rs` (diff), `snipdeck-platform/src/pipeline.rs` (waits), `snipdeck-ui/src/fonts.rs`, `ui/components/tip-host.slint`, timers in every `.slint`.
Not read in depth: `moment_format.rs`, `styles_editor.rs`, `explorer_save.rs`, `symbols_binding.rs` (reported by other auditors, per the task), the Settings page body, Windows platform code beyond the grep below.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M19 (M25, perf4 "perf 1" row) | Main rebuilds every row and key list several times per sync | open (re-verified), worse in one case | `controller/main_ctl.rs:327-427`: `rows()`, `fill_thumbs`, `detail_view` (`keys()` again, `detail.rs:129`), `label_chips`, `counts`, `selected_count`, `selected_pins` per sync; `main_window.rs:1497-1540` builds every `Row` fresh. New per-sync pass: `offer_main_hints(&rows)` (`main_ctl.rs:343`, one linear walk, cheap). The sync count per paste is the new concern: see perf 1 below. |
| M20 (M26) | Settings is one unvirtualised page under the software renderer | open | `main.rs:1446` `renderer_name("software")`; `ui/settings.slint:741` one `FormScroll`. The page grew by 223 lines since audit 4 (date formats, backups). Not measurable here. |
| M21 (M27) | One- and two-character searches scan on the UI thread per keystroke | partly | Main waits 120 ms for a slow query (`main_binding.rs:1122-1145`, `:3074-3083`); Latin words under 3 characters never ask the store (`snipdeck-core/src/search/query.rs:52-54`), so only CJK/Thai words are slow. The Panel is not debounced: `binding.rs:1192` calls `set_query` on every key, and the scan is unchanged (`snipdeck-store/src/fts.rs:59-72`). The debounce brings a new fault: perf 3 below. |
| perf4 perf 1 | Manage boards open: every Main sync reads every item to count them | open | `controller/main_ctl/boards.rs:74-106`: `store.lists(b.id)` and `store.items(l.id).len()` per board per sync, unchanged. With perf 1 below this is 50 whole-library reads in the half second after a paste while Manage boards is open. |
| perf4 perf 2 | Recent is re-read and decrypted after any library write | open | `snipdeck-store/src/recent.rs:739-741` (`total_changes()`), `index_cache.rs:577-590`, `main_ctl.rs:371`. Files unchanged since audit 4. |
| perf4 perf 3 | Weekly integrity check runs on the UI thread 2 s after start | open | `maintenance.rs:480` calls `jobs.check_integrity()` in the timer callback; file unchanged since audit 4. |
| perf4 perf 4 | Regex find in a long text re-scans the whole text per keystroke | open | `long_text.rs:126-132` (`v.join()` then `count_matches`), `ui/editors.slint:928`. PR #192 changed only the test (see perf 7). |
| perf 6 | Main thumbnails and Detail pictures decoded from the full PNG on the UI thread | open, wider | `controller/main_ctl/detail.rs:75-108`, `main_binding.rs:2658-2680`. Now also for pictures in the Trash (`detail.rs:86-99`, `usecase.rs:503-512` `trashed_png` reads the whole blob). Each pass still ends in a full Main sync (`core.act`). |
| perf 7 | A copied picture is decoded, hashed and thumbnailed on the UI thread | open | `recent.rs:281-290`; file unchanged since audit 4. Unverified on Windows. |
| perf 8 | At 100k items create, reorder, move, bulk and undo re-read the library | open (partly, as before) | `index_cache.rs` unchanged since audit 4. Not a concern at 10,000 items (25 to 34 ms per read, `docs/PERF.md`). |
| info perf 5 | 5-second backup-retry timer for the life of the process | open (info) | `main.rs:944-957`, still `c.borrow_mut()`. |
| info perf 10 | Small leftovers | open (info) | Hotkey retry timer still repeats every 15 s for the life of the process (`main.rs:562-567`); the Panel still builds `view()` before its visibility check (`binding.rs:847-854`) and now also `hide_panel_hint()`. |
| PERF-9, PERF-21 | Selection repaint area; idle memory | not re-checkable | Need the running app. |

## New findings

No critical or high. Two mediums (one found in code older than audit 4 that the fixed 500 ms restore made constant), six lows, two infos.

### perf 1. [medium] Every paste redraws every window about 50 times: the paste timer calls `redraw_all()` on each 10 ms tick, not when the paste ends
- Scenario: The user pastes an item (from the Panel, the Main window, Paste next or the paste stack). The key goes out, and the clipboard is restored a fixed 500 ms later (`RESTORE_DELAY`, decision of 2026-12-08). For that half second the UI thread builds the whole Main screen and the whole Panel view on every 10 ms tick. With the Main window open on "All items" of a 10,000-item library each build makes 10,000 rows, keys, counts and chips (M19), so the app is busy for the whole half second after each paste and the toast, hover and the next key press lag; with Manage boards open each tick also reads every item from SQLite (perf4 perf 1, 25 to 34 ms each: the half second becomes more than a second). Estimate, not measured.
- Evidence: `crates/snipdeck-app/src/binding.rs:173-196`: `paste_tick_after` runs every `PASTE_TICK` (`controller.rs:108` = `pipeline::POLL_INTERVAL`, 10 ms, `snipdeck-platform/src/pipeline.rs:28`), and after `ctl.paste_timer_next()` it calls `redraw_all()` unconditionally, then re-arms. The function's own doc comment (`binding.rs:135-136`) says "redraws the windows when the paste ends". `redraw_all` (`binding.rs:98-105`) runs each bound window's full sync: Main's `sync` calls `main_screen()` whenever Main is visible (`main_binding.rs:378-391`), the Panel's `sync` builds `controller.view()` even when hidden (`binding.rs:847-854`). The restore is always 500 ms after the key (`pipeline.rs:32`, `:362`), so every paste gets about 50 ticks. The line is older than audit 4 (same at c7e8365d) but then a paste usually ended on the first ticks.
- Second look: `render` skips an unchanged view (`binding.rs:866`), but only after the view or screen was built; the build is the cost. No guard skips the tick's redraw. No test counts redraws per paste (`MainModel::rows_built` exists, `main_window.rs:1491`, and is the natural probe).
- Why tests miss it: controller tests call `paste_tick` directly; the timer chain lives in the binding and nothing counts syncs.
- Fix (whole class: a poll that redraws on every look): in `paste_tick_after` redraw only when the tick changed something: `let again = ctl.paste_timer_next(); drop(ctl); if !again { redraw_all(); }`. The toast was already shown by `start_waiting_paste` and has its own timer chain, so nothing else needs the in-between frames. Apply the same rule to `arm_screen_clip` (`binding.rs:1024-1038`: `act_effects(Controller::screen_clip_tick)` on every poll; make the tick return whether it changed anything, as the dock tick does at `binding.rs:949-952`). Test: a binding test with the fake timing that starts a waiting paste, runs N ticks and asserts `rows_built()` grew by at most one before the paste ended and by one after.
- Effort: S.

### perf 2. [medium] The capture hotkey holds the UI thread for 400 ms whenever nothing is selected, and for up to about 1.8 s in the worst case
- Scenario: The user copies something, then presses the capture hotkey to save it (the documented fallback: "the text selected in the app, or else the text on the clipboard"). With no selection in the Target the app sleeps on the UI thread until the 400 ms answer window runs out, then saves and shows the toast. If the user still holds Alt or Win from the chord, up to another second is spent waiting for the release first. During that time no window of the app paints or takes input, and other hotkeys queue. The same wait applies to the first use of a template with `{selection}`.
- Which thread, how long: the UI thread (the hotkey is posted with `on_ui_thread`, `main.rs:256-262`; `quick_capture` runs inside the controller). `crates/snipdeck-app/src/selection.rs:55-93`: up to 16 x 25 ms waiting for the probe write to be confirmed (`:66-72`), then `held_after_release` (`snipdeck-platform/src/pipeline.rs:368-380`, up to `RELEASE_WAIT_CAP` = 1 s in 10 ms sleeps), then up to 16 x 25 ms waiting for the Target's copy (`:76-84`). Typical with a selection: one or two polls (25 to 50 ms). Typical with no selection: 400 ms. Worst case 400 + 1,000 + 400 = 1,800 ms of `timing.sleep`, plus the clipboard calls themselves (each waits for the clipboard thread up to `REPLY_TIMEOUT` 5 s, `snipdeck-platform/src/windows/clipboard.rs:101`, `:382`). Callers: `controller/use_ctl.rs:504-513` (`quick_capture` -> `grab_selection` `:541-558`) and `:1128-1145` (`read_use_inputs`). The module says the sequence is unverified on Windows (`selection.rs:8-9`).
- Second look: there is no early exit for "the Target has no selection" (the clipboard simply stays the probe), and no worker; `copy_is_safe` only excludes consoles. The 400 ms is the designed answer time, so the wait is real each time. Kept at medium, not high: the user is in another app, so what they see is a late toast and a Panel that does not answer for half a second; no data is lost.
- Why tests miss it: `FakeTiming` advances a counter; tests assert the wait is 400 ms (`selection.rs:146-157`) but not which thread pays it.
- Fix: make the capture a polled state like the paste already is (`usecase::Pending::poll` + `paste_tick`): `quick_capture` writes the probe, sends Ctrl+C and stores a `PendingCapture { snapshot, clip, polls_left }`; the existing paste timer chain (or a twin of `arm_paste`) calls `capture_tick` every 25 ms, which reads the clipboard once, never sleeps, and on an answer or on the last poll restores the clipboard and saves. `read_use_inputs` does the same before the fill form opens. Also wait for the release with the same tick instead of `held_after_release`. Test: with the fake timing, assert that `quick_capture` returns without any `sleep` call and that the save happens on the tick where the clipboard changes.
- Effort: M.

### perf 3. [low] Main search: a redraw during the 120 ms debounce puts the old query back in the box and the typed CJK character is lost
- Scenario: A user types a one- or two-character Japanese, Chinese or Thai word in Main's search box while anything else redraws Main in the next 120 ms: a toast changing phase, a thumbnail pass after a scroll, the 10 ms paste ticks of perf 1, a clipboard capture. The box snaps back to the previous text and the search never runs.
- Evidence: `crates/snipdeck-app/src/main_binding.rs:1128-1139`: a slow query is not given to the controller until the timer fires. Every Main sync runs `if window.get_query() != screen.query { window.set_query(screen.query) }` (`main_binding.rs:2178-2180`), and `screen.query` is still the old one. When the timer fires, `w.get_query() == query` is false (`:1136`), so the query is dropped as stale. Read from source; not run.
- Why tests miss it: `is_slow_query` has a unit test; nothing drives a sync between the key and the timer.
- Fix: keep the waiting text in the binding (`pending_query: RefCell<Option<String>>` set in `on_query_changed`, cleared when the timer fires or a fast query runs) and skip the `set_query` in `render` while it is `Some`; or give the controller the typed text at once (`main_set_query_typed`) and debounce only the store lookup inside the model. Test: a Main binding test that types "日", calls `redraw_all()`, advances 120 ms and asserts the box and the model both hold "日".
- Effort: S.

### perf 4. [low] A second paste inside the 500 ms restore window sleeps on the UI thread until the first ends
- Scenario: Paste next or a stack paste pressed twice quickly, or two quick clicks on Panel rows. The second use calls `drain_paste`, which loops `paste_tick` and `timing.sleep(10 ms)` on the UI thread until the first paste's restore time (up to 500 ms after its key), then starts its own paste. Five quick presses of Paste next hold the UI thread for about two seconds in total; the presses are not lost, they queue.
- Evidence: `crates/snipdeck-app/src/controller/use_ctl.rs:1013-1030` (`begin_use` -> `drain_paste`), `pipeline.rs:32`. This is the recorded decision of 2026-12-08 (`.claude/now.md:14`, `:328`: "a second use now waits for the paste to end, at most 500 ms"), so the wait itself is deliberate; what is reported is where it is spent. Only the Panel toggle is coalesced (`presses.rs`, `main.rs:256-270`); the other hotkeys post one delivery per press.
- Why tests miss it: fake timing.
- Fix: instead of sleeping, queue the second use: `begin_use` stores `next_use: Option<(ItemId, UseMode)>` when a paste is waiting and returns; `paste_tick`, on finishing, starts it. One slot is enough (a third press replaces or follows by the same rule). Test: two `use_item` calls 50 ms apart with the fake timing; assert no `sleep` and that both payloads were pasted in order.
- Effort: M.

### perf 5. [low] Start-up: the styles font fallback asks the system font collection for the fallback families of every script before the first window shows
- Scenario: Every launch. Added with the Styles tab (#190).
- Evidence: `crates/snipdeck-ui/src/fonts.rs:57-82`, called from `main.rs` before the first show: for each of `Script::all_samples()` (about 160 scripts) it calls `collection.fallback_families(key)` and `set_fallbacks`. On Windows fontique resolves a script's fallback through the system (DirectWrite) the first time it is asked, so this is about 160 system lookups on the UI thread before the Panel appears. Cost unknown: unverified on Windows, an estimate of tens of milliseconds, possibly more on a machine with many fonts.
- Why tests miss it: no start-up timing test; Linux CI has a different font backend.
- Fix: measure first (a `trace!` with the elapsed time around the call in a Windows run). If it is over about 20 ms, register the font before the first show (cheap, `register_fonts`) and set the per-script fallbacks in a zero-delay timer after the first frame, or only for the scripts of the UI language plus Latin and Common, the rest on first open of the Styles tab.
- Effort: S.

### perf 6. [low] The Panel builds its rows twice per redraw until all six one-time hints are seen, which for many users is never
- Scenario: Any user who has not opened the Colours tab with a palette, the board menu, a template, a sensitive item and a grouped list. Each Panel sync while visible builds `self.model.rows()` for the hints and then `view()` builds them again.
- Evidence: `crates/snipdeck-app/src/binding.rs:847-854` calls `offer_panel_hints` then `view()`; `controller/hint_ctl.rs:97-115` calls `self.model.rows()`; the early return `hints_done_for` (`:127-132`) needs every id of `Hint::ALL` in `hints_seen`. Cost is one extra row build of the open list (about 200 rows in the seeded library, the search results while searching): small, but it rides on every redraw, including the 50 per paste of perf 1. `hints_seen` and `shortcut_tips_shown` are bounded (an id is pushed once: `hint_ctl.rs:79-83`, `toast_ctl.rs:116-120`).
- Fix: compute the surfaces from the rows `view()` already built (pass `&view.rows` to `offer_panel_hints` after `view()`, as Main does at `main_ctl.rs:343`), or return early when no unseen hint has a surface the Panel can show.
- Effort: S.

### perf 7. [low] The long-text timing test (#192) compares two wall-clock measurements; it can fail on a loaded machine
- What #192 did: product code is unchanged. The test `whole_text_steps_on_a_few_megabytes_are_fast` (absolute bound of 1 s on a 3 MB text) became `whole_text_steps_grow_in_proportion_to_the_text`: each whole-text step is timed with `Instant::now()` on 0.5 MB and on 4 MB, best of three runs, and must satisfy `big <= small * 20 + 10 ms` (`crates/snipdeck-app/src/long_text.rs:403-470`, `SIZE_RATIO` 8, `grows_linearly`). It measures count (cold and while typing), next match, replace all, each transform and first line. It does not measure the regex count path (perf4 perf 4), which is the one that is linear in the whole text per keystroke.
- Risk: the test reads the real clock (CLAUDE.md: tests take a fixed "now"). The ratio form and best-of-three make it far more robust than the old absolute bound, but a small run that happens to be fast against a big run hit by a scheduler pause (shared CI, `CARGO_BUILD_JOBS=1` containers) still fails it. No timing code is in product code or on the UI thread: the product `Instant::now()` uses are the trace clock (`trace.rs:34`, `host.rs:38`), the hotkey retry start (`main.rs:558`), the snapshot timing trace (`index_cache.rs:151`), a `binding.rs:3142` test and `session_end.rs:54`.
- Fix: count work instead of time: give `CountCache`/`View` a test-only counter of bytes scanned (or parts visited) and assert it is at most `k * text_len`; keep the timing print behind `--ignored`.
- Effort: S.

### perf 8. [low] Deleting a backup runs the file delete on the UI thread
- Scenario: The backup folder is on a network share that is slow or offline (the case `refresh_backups` was moved to a worker for). "Delete" on a backup row blocks the Settings window until the share answers.
- Evidence: `crates/snipdeck-app/src/settings_binding.rs:2197-2204`: `backup::delete_backup(...)` inline, then `refresh_backups()` (worker, `:1629-1660`, with a ticket so an older scan is dropped: good). The folder scan is not run per redraw: it is called from eight places, all actions (`:1542`, `:2166`, `:2201`, `:2322`, `:2341`, `:2365`, `:2474`, `:2542`).
- Fix: do the delete inside the same `off_ui` closure, before the scan.
- Effort: S.

### perf 9. [info] The tooltip layer's 2 Hz liveness timer may keep running in a hidden window
- Evidence: `crates/snipdeck-ui/ui/components/tip-host.slint:281-295`: `alive` runs while `(TipHost.wanted && TipHost.watched) || TipHost.held` and bumps `TipHost.ping`; every tip source in the window has a `changed ping` handler (`tip-host.slint:110-115`, `item-card.slint:311-316`, `form.slint:589-594`). There is one layer per window, not a timer per control, and no hover polling: good. But nothing on the Rust side dismisses the tooltip when a window hides (no `TipHost` call in `crates/snipdeck-app/src`), so if the Panel hides while the pointer rests on a row (a click that pastes does exactly that) and Slint does not clear the row's hover, the timer ticks twice a second for as long as the Panel is hidden, each tick running one small handler per visible tip source. Whether hover clears on hide is unverified (read from source; unverified on Windows).
- Fix: call `TipHost.dismiss()` from the hide paths (`Effect::HidePanel`, `closed_window`), or add `&& root.visible`-like gating from a window-visible property.

### perf 10. [info] Checked and found sound
- Drop-down windows (#129, #135): one window per host, made with `shell.ensure` and released on close (`dropdown_window.rs:484`, `:684`); the 100 ms parent-watch timer lives in `Opened._poll` and is dropped when the list closes (`:520-541`, `:672-684`); the observer is removed (`stop_watching`). No leak, no timer after close.
- Panel toggle spam (#168): presses are counted in an atomic and one delivery takes them all (`presses.rs:17-30`, `main.rs:256-270`). No timer.
- Blank-open repaint (#180): `Watch.owed` is a `u8` that counts down per frame (`repaint.rs:101-131`); a show owes `SHOWN_FRAMES` frames, each asking for the next, then stops. No timer, no counter that keeps running. `SHOWN` and `OBSERVERS` hold at most one entry per window.
- Backups UI (#174): scan on a worker with a ticket (see perf 8).
- Trashing boards (#193): `home_board()` is computed once per `board_rows()` and once per `start_board()` (`boards.rs:81-82`, `:118-124`), a 5-element scan, not per row. The store checks the home board with one indexed query per trash (`snipdeck-store/src/trash.rs`). The Trash list is read on reload (`main_window.rs:755`), not per sync, and a trashed board is one row.
- Contrast grid (#177): capped at `GRID_MAX` = 6 colours, 36 cells (`snipdeck-colour/src/palette_grid.rs:9`, `:65-76`); built in the Panel view only while the grid viewer is open (`palette_ctl.rs:110-127`).
- Paste stack: `stack_view` does one `store.item` point read per view build while the stack is not empty (`use_ctl.rs:800-826`); the bar is part of the view and is redrawn only when the view differs. The per-paste cost is perf 1.
- Shortcut tips and hints: lists bounded, no timers of their own (they ride on the toast and the sync).

## Repeating timers (every `Timer` with `Repeated` / `running:` in `crates/snipdeck-app/src` and `crates/snipdeck-ui/ui`)
| timer | where | interval | stops when its window is hidden? |
|---|---|---|---|
| hotkey retry | `main.rs:562-567` | 15 s | No: runs for the life of the process (a gate inside lets one retry through per period). info perf 10. |
| maintenance `every` | `main.rs:938` | `maintenance::INTERVAL` (six hours) | No, by design (tray app). |
| backup-after-unlock poll | `main.rs:944-957` | 5 s | No: life of the process. info perf 5. |
| dock tick | `binding.rs:928-960` | `dock_interval()` | Yes: runs only while `dock_live()` (docked, may tuck, on screen), re-checked on each sync and tick. |
| drag tick | `binding.rs:964-990` | `DRAG_TICK` | Yes: only while dragging. |
| screenshot wait | `binding.rs:1024-1042` | `screen_clip::POLL` | Runs while "Take screenshot" waits (the Panel is hidden then, by design); stops when the picture arrives or the wait ends. Each tick is a full `act_effects` (see perf 1 fix). |
| paste tick (single-shot chain) | `binding.rs:173-196` | 10 ms | Runs while a paste waits, whatever is visible; ends with the paste (about 500 ms). perf 1. |
| toast chain (single-shot chain) | `binding.rs:112-133` | per phase | Ends with the toast. |
| drop-down parent watch | `dropdown_window.rs:520-531` | 100 ms | Yes: dropped when the list closes; the parent hiding closes the list. |
| tooltip `alive` | `tip-host.slint:281` | 500 ms | Only while a tooltip is wanted or held; may survive a hide (perf 9). |
| tooltip `leave-timer`, `delay`, `warm-timer` | `tip-host.slint:238`, `:264`, `:272` | 200, 500, 250 ms | One-shot (each sets `running = false` in `triggered`). |
| edge scroll | `components/edge-scroll.slint:15-17` | per file | Only while a drag is at an edge that can scroll. |
| item card pull / reveal | `components/item-card.slint:623-633` | per file | Only while `pulled` / `reveal-armed`. |
| type-ahead reset | `components/menu.slint:257`, `components/chooser.slint:80` | per file | One-shot, started by a key. |
| "used" flash | `panel.slint:1062`, `main_window.slint:988`, `picker.slint:274` | per file | One-shot, started by a use. |
| colour input | `colours.slint:1158-1160` | per file | Only while `input-dirty`. |
| import preview focus | `settings.slint:2124-2131` | 1 ms | One-shot (`running = false` on the first tick); exists only while the import preview is open. |
| warm search, autosave, drop batch, idle lock, clipboard clear, settings save, query debounce | `binding.rs:912`, `editor_binding.rs:280`, `drop_batch.rs:70`, `binding.rs:1084`, `:1054`, `:1110`, `main_binding.rs:1134` | single shot | One-shot, re-armed by a sync only while there is something to wait for. |

## `thread::sleep`, `.join()`, `recv()` reachable from the UI thread (read from source; Windows parts unverified on Windows)
| call | where | worst case on the UI thread |
|---|---|---|
| `timing.sleep` in selection capture | `selection.rs:71`, `:83` | 400 ms + 400 ms; perf 2 |
| `held_after_release` | `snipdeck-platform/src/pipeline.rs:368-380`; called from capture and from the paste start (`pipeline.rs:216`) | up to 1 s while Alt or Win is held |
| paste confirm polls | `pipeline.rs:323` | `CONFIRM_ATTEMPTS` 10 x 10 ms = 100 ms |
| `drain_paste` | `controller/use_ctl.rs:1022-1029` | up to 500 ms; perf 4 |
| refocus wait | `controller/use_ctl.rs:952` | `REFOCUS_WAIT` 50 ms |
| clipboard requests to the clipboard thread | `snipdeck-platform/src/windows/clipboard.rs:382` (`recv_timeout(REPLY_TIMEOUT)`) | 5 s per call if the clipboard thread is stuck; `:1418` `OPEN_RETRY_STEP` sleeps run on that thread, not the UI thread |
| hotkey table request | `snipdeck-platform/src/hotkey_table.rs:211-217` | `recv_timeout` (bounded) |
| typing hook stop | `snipdeck-platform/src/windows/typing_hook.rs:183-185` | `STOP_RETRY` sleeps then `thread.join()` with no timeout, when expansion is switched off in Settings |
| hidden window / hotkey thread start | `snipdeck-platform/src/windows/hidden_window.rs:79`, `hotkey.rs:120` | `recv()` without a timeout at start-up (waits for the new thread's ready message); `:118-129`, `hotkey.rs:208-219` 10 ms sleeps then `join()` at shutdown |
| session end | `session_end.rs:64`, `:96`, `:158`, `:179` | at Windows log-off only; `recv_timeout` bounded (5 s) |
| typing worker `events.recv()` | `typing_worker.rs:365` | worker thread, not the UI thread |
| Windows Hello, package, clipboard history `.join()` on WinRT async | `windows/hello.rs`, `package.rs:129-146`, `clipboard_history.rs:36-65` | wrapped in a thread with `recv_timeout(limit)` (`package.rs:97`, `clipboard_history.rs:102`) or run by `hello_job`; not followed further |

## Dropped candidates
- Drop-down window leak or timer per open: refuted (perf 10).
- Repaint counter that keeps asking for frames: refuted, `owed` counts down to zero.
- Backup folder scanned per Settings redraw: refuted, scans only on actions and on a worker.
- `home_board` per row: refuted.
- Contrast grid n^2 without a cap: refuted, 6 x 6.
- `hints_seen` / `shortcut_tips_shown` growing without bound: refuted, each id is pushed once.
- `sync_explorer_menu` at start-up (`main.rs`): registry work on the UI thread before the first show; in the area of PR #195, not reported.
- Trash thumbnails read per sync: refuted, cached in `thumbs` by (id, trashed-at stamp); the decode is perf 6.
- `moment_preview`, Styles/Formatted rows, Explorer save reading files on the UI thread: reported by other auditors, not repeated.

## Not verified / what a Windows run must check
- All timings. Nothing was run.
- perf 1: count Main syncs during one paste with Main open on All items (trace lines of `main_screen` or `rows_built`), and the frame times.
- perf 2: time from the capture hotkey to the toast with no selection, with and without Alt held; whether the Target's Ctrl+C answer normally comes inside one poll.
- perf 5: elapsed time of `register_styles_fallback` at start.
- perf 9: whether a row's hover (and so `TipHost.wanted`) survives the Panel hiding after a click.
- M20 scroll lag in Settings and PERF-9 / PERF-21 need the running app.
- Whether a Slint timer can fire while the controller is mutably borrowed (carried over from audit 4): the 5 s poll and the idle, clipboard-clear and settings timers use `borrow_mut()` (`binding.rs:1060`, `:1090`, `:1116`, `main.rs:951`).
