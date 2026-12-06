# Audit 4: perf
Snapshot c7e8365d. Read-only: code read in the snapshot, diffs 9168f077..c7e8365d read with git. Nothing was run, nothing measured; every cost is derived from the code. Windows behaviour and how the running UI feels are unverified.
Read: `controller/main_ctl.rs`, `main_ctl/{detail,boards,list_manager}.rs`, `main_window.rs` (rows, keys, item), `main_binding.rs` (sync, thumbnails), `binding.rs` (sync, timers), `index_cache.rs`, `recent.rs`, `recent_ctl.rs`, `thumb_cache.rs`, `history.rs`/`history_ctl.rs` (redo memory), `long_text.rs`, `editor_binding.rs` (find), `closed_window.rs`, `maintenance.rs`, `main.rs` (start-up order, timers), `log.rs`, store `fts.rs`, `recent.rs`, `store.rs` (integrity, gc), `schema.rs`/`migrations.rs` (V17, V18). Not read in depth: `symbols_binding.rs` and `styles_editor.rs` (reported by others), `settings.slint` body, Windows platform code.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M20 (recent 2) | Open viewer on a picture re-decodes the PNG on every sync | fixed | `controller/main_ctl/detail.rs:265-281`: `viewer_pics` keeps two decoded pictures by (id, updated_at). |
| M25 (perf 1) | Main does whole-library work several times per sync; selection x library | partly | Quadratic part gone: `MainModel::item` is a hash lookup (`main_window.rs:1539-1544`). Still per sync: `rows()` builds every row fresh (`main_window.rs:1442`), `keys()` rebuilt by `selected_count`, `selected_pins`, `detail_view`, `main_thumbnail` (`main_window.rs:1047-1060`, `detail.rs:75,118`), `label_chips`, `counts` (`main_ctl.rs:325-420`). Linear, not cached. |
| M26 (perf 2) | Settings and long pages are one unvirtualised Flickable under the software renderer | open | `main.rs:1364` still `renderer_name("software")`; `settings.slint:678` one `FormScroll`. Owner-reported lag; not measurable here. |
| M27 (perf 3) | 1- and 2-character searches run a LIKE scan on the UI thread per keystroke | open | `snipdeck-store/src/fts.rs:59-72` unchanged; no debounce found. |
| perf 4 | Recent showing: every sync copies every thumbnail and lowercases every entry | fixed | `recent.rs:459` thumb is `Arc<RecentThumb>`; `recent_ctl.rs:487-490` returns early on an empty query. Rows are still rebuilt per sync (cheap). |
| perf 5 | Every `redraw_all` builds the Panel's whole View up to four times | fixed (small rest) | Picker, Fill, Toast use `side_view()` (`picker_binding.rs:80`, `fill_binding.rs:80`, `toast_binding.rs:75`). The Panel still builds `view()` before its visibility check (`binding.rs:757-759`). |
| perf 6 | Main thumbnails and Detail pictures decoded from the full PNG on the UI thread | open; suggest medium | `detail.rs:73-98` and `main_binding.rs:2562-2584` unchanged: 8 full decodes per zero-delay pass, each with a `keys()` rebuild. Second read: `main_thumbnail` reads the whole PNG, decodes it at full size and only then shrinks it; the 8 decodes of a pass run inside one `core.act` with no return to the event loop. A list of full-screen screenshots (the app has its own Take screenshot) can hold the UI for about a second or more per pass when Main opens on it or scrolls, and a normal launch now opens Main (`main.rs` `plan.show_main`). Time is an estimate, not measured. |
| perf 7 | A copied picture is decoded, hashed and thumbnailed on the UI thread | open | `recent.rs:270-293` unchanged (up to 16 MP / 8 MiB). Unverified on Windows. |
| perf 8 | At 100k items each unhinted write re-reads the library, then rebuilds the index | partly | Trash now patches (`Hint::Removed`, `index_cache.rs:388,484`, commit dd44efd3). Create, reorder, move, bulk, undo still fall to `store.all_items()` (`index_cache.rs:282`). Not a concern at a few thousand items. |
| perf 9 | SPEC and PERF docs say a 100 ms tooltip timer | fixed | `docs/SPEC.md:214`, `docs/PERF.md:111-116` say 500 ms. |
| perf 10 | Small leftovers | open (info) | `settings_binding.rs:1318` and `recent_ctl.rs:264,306,407` still clone all Recent entries (thumbs are `Arc` now, so cheap); hotkey retry timer still repeats for the life of the process (`main.rs:507-512`). |
| PERF-9, PERF-21 | Selection repaint area; idle memory | not re-checkable | Need the running app. |

## New findings

No critical or high finding. Nothing found that freezes the UI on a library of a few thousand text items, grows without bound over days, or is quadratic on a common action.

### perf 1. [low] Manage boards open: every Main sync reads every item of every list from the store, only to count them
- Where: `crates/snipdeck-app/src/controller/main_ctl/boards.rs:80-109`, called from `main_ctl.rs:354` (`main_screen`).
- Scenario: The user opens Manage boards on a library of a few thousand items and renames, recolours or drags boards. Each action (and each toast change) re-reads the whole library from SQLite on the UI thread; drags and typing feel slow as the library grows.
- Evidence: `board_rows()` runs in every `main_screen()` while `boards_manager` is set. Per board it calls `store.lists(b.id)` and, per list, `store.items(l.id).map_or(0, |i| i.len())`, which loads full items to take a length. `docs/PERF.md` gives 25 to 34 ms for a 10,000-item read on optimised Linux. The loaded snapshot already has every item with its list (`self.main` / `Snapshot`), and `side_lists()` already carries a count per list (used by `list_manager.rs:76`).
- Why tests miss it: tests check the row values with a handful of items; nothing counts store reads per sync.
- Fix direction: count from the snapshot (items per list, summed per board), or cache the rows by the store's change counter.

### perf 2. [low] The Recent list is read and decrypted again after any library write, not only after a Recent write
- Where: `crates/snipdeck-store/src/recent.rs:739-741`, `crates/snipdeck-app/src/index_cache.rs:577-590`, `crates/snipdeck-app/src/controller/main_ctl.rs:361-364`.
- Scenario: Recent is on with many entries (default 200, up to 1,000; text up to 64 KB each, thumbnails up to 64 KB). With Main or the Panel showing, each pin, edit, use or paste is followed by a full read and decrypt of every Recent entry on the UI thread, because Main asks for the Recent count on every sync.
- Evidence: the cache key is `recent_revision()`, which is `conn.total_changes()`: it moves on every write of the connection, a counted use included. `main_screen` calls `recent_shared().len()` each sync; a miss runs `store.recent()`, which opens every row's text, app name and rich extras (`recent.rs:499-549`). Worst case is tens of megabytes per write; the common case (short texts) is small.
- Why tests miss it: tests check that the cache refreshes after a Recent write, not that it stays for other writes.
- Fix direction: keep a counter that only Recent writes move (add, delete, clear, prune), or use a cheap `SELECT count(*)` for the sidebar count.

### perf 3. [low] The weekly integrity check runs on the UI thread, first two seconds after start
- Where: `crates/snipdeck-app/src/maintenance.rs:479-492` (and `:45` `FIRST_DELAY` 2 s), `crates/snipdeck-store/src/store.rs:616-656`.
- Scenario: Once a week, two seconds after start (or at a six-hour tick), the app runs `PRAGMA integrity_check`, `PRAGMA foreign_key_check` and the FTS5 `integrity-check` in the timer callback. On a library with a lot of text (the trigram index is several times the text size) the window does not answer until it ends. The daily backup already goes to a worker (`main.rs:860-865`); this does not.
- Evidence: `tick` calls `jobs.check_integrity()` directly; `Jobs::check_integrity` calls `store().check_integrity()` on the controller's connection. The same tick also runs the Trash purge and the blob sweep (a directory listing) inline.
- Why tests miss it: tests use tiny libraries and a mock job; no test measures the tick.
- Fix direction: run the check on a worker with its own read connection, as the Help window's checks do (`help_binding.rs:352`), and report the outcome when it comes back.
- Not measured; duration on a real library is unverified.

### perf 4. [low] Regex find in a long text joins and scans the whole text again on every keystroke in the content
- Where: `crates/snipdeck-app/src/long_text.rs:124-132`, `crates/snipdeck-app/src/editor_binding.rs:637-651`, `crates/snipdeck-ui/ui/editors.slint:926`.
- Scenario: A text item near the 5 MB limit is open with the find bar holding a regex. Each typed character in the content re-evaluates `found`: all parts are concatenated into a new string and the pattern is run over all of it on the UI thread. Plain (non-regex) find uses the per-part cache and is fine.
- Evidence: `found` binds to `match-count(root.content, ...)`, so it runs on each content change. With `opts.regex` and more than one part, `count` returns `count_matches(&v.join(), ...)`; `join` allocates the whole text. The regex crate is linear, so this is a few megabytes of scan per key, not a hang.
- Why tests miss it: tests check counts on small texts.
- Fix direction: debounce the count while typing, or cache the regex count per part plus a bounded window over each part break.

### perf 5. [info] A new 5-second timer polls for a waiting backup for the life of the process
- Where: `crates/snipdeck-app/src/main.rs:884-897`.
- Evidence: `unlocked` is a repeated 5 s timer that takes a flag from the controller. The work per tick is one field read, so the cost is only the wake-ups (about 17,000 a day in the tray), next to the 15 s hotkey retry timer (`main.rs:507-512`) and the 250 ms dock tick while docked. It calls `c.borrow_mut()` where the dock timer uses `try_borrow_mut` (`binding.rs:846`); see Not verified.
- Fix direction: start the timer only while a backup waits for the unlock, or run the backup from the unlock path.

## Dropped candidates
- Redo keeps a created item's blobs in memory (`history.rs` `MadeItem.blobs`): bounded by a byte budget per step (`history_ctl.rs:126`) and the 100-step limit.
- Migration V18 drops and rebuilds `lists` (items cascade from lists): `migrations.rs:208-212` turns foreign keys off for the migration; not a perf matter and safe as read.
- Main opens at a normal launch (`startup::plan`): builds all rows once; linear, small at a few thousand items (covered by M25).
- Palette strip in the Panel: bounded by `shown` with a "+N more" label (`panel.slint:2363-2365`).
- Thumbnail caches: Main rows 96 (`thumb_cache.rs:17`), viewer 2 (`detail.rs:276`), Recent images 512 (`binding.rs:2652`); all bounded.
- Log files: two files of 128 KB (`log.rs:25`); toast history pops its oldest (`toast_ctl.rs:73`).
- Closed windows are released on hide (`closed_window.rs`); no window is kept for the session except the Panel.
- `tag_names` linear lookup per item tag (`index_cache.rs`): tiny lists.
- `card_texts` colour parse per Main row per sync: folded into M25.
- Blob sweep and Trash purge on the UI thread: a directory listing and one DELETE; small.
- Start-up order: instance check, open library, Panel window, language, starter board, hotkeys, then show; no new blocking work before the first window beyond the library read (perf 8).

## Not verified
- All timings: nothing was run. Windows behaviour (clipboard capture, software renderer scroll, wake-up cost) is unverified on Windows.
- Whether a Slint timer can fire while the controller is mutably borrowed (a nested message pump under a borrow). If it can, the 5 s poll (`main.rs:890-892`) and the maintenance run (`main.rs:859`) would panic on `borrow_mut()`; the dock and drag timers guard with `try_borrow_mut`. Read from source only; no such path was found.
- M26 scroll lag and PERF-9 repaint area need the running app on Windows.
- `symbols_binding.rs`, `styles_editor.rs` and the Settings page body were not re-read (others report there).
