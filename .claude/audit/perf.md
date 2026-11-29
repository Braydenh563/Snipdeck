# Perf audit 3 (snapshot 9168f077)

## Scope and method

Read-only audit of the snapshot of `origin/claude/compassionate-pascal-pod8ux` @ 9168f077. Nothing was run: no cargo, no benchmark, no running UI. Every cost below is derived from reading the code, or extrapolated from the optimised-Linux figures already written in `docs/PERF.md`; none is a new measurement. Windows behaviour and anything about how the running UI feels (scroll smoothness, repaint size) is unverified.

Files read (snapshot paths): `crates/snipdeck-app/src/` `index_cache.rs`, `search.rs`, `panel.rs`, `picker.rs`, `main_window.rs`, `recent.rs`, `thumb_cache.rs`, `history.rs`, `dock.rs`, `typing_worker.rs`, `main.rs` (start-up, renderer, timers), `binding.rs`, `binding/lazy_rows.rs`, `binding/colours.rs`, `main_binding.rs`, `picker_binding.rs`, `fill_binding.rs`, `toast_binding.rs`, parts of `settings_binding.rs`, `help_binding.rs`; `controller.rs`, `controller/panel.rs`, `panel_select.rs`, `main_ctl.rs`, `main_ctl/{items,lists,detail}.rs`, `recent_ctl.rs`, `use_ctl.rs`, `colour_ctl.rs`, `colour_main.rs`, `trigger_ctl.rs`, `dock_ctl.rs`, `editor_ctl/save.rs`; `crates/snipdeck-store/src/fts.rs`; `crates/snipdeck-ui/ui/` `panel.slint`, `main_window.slint`, `settings.slint`, `picker.slint`, `components/{form,feedback,tip-host}.slint` (timers, ListView/Flickable use); `tests/budget.rs`; `docs/PERF.md`, `docs/SPEC.md` budgets, `.claude/now.md`, `docs/HANDOVER.md`.

Not read in depth: `symbols_panel.rs` / `symbols_binding.rs`, the command palette, `colours.slint`, most of `settings_binding.rs` (bindings auditor), maintenance and backup (data auditor), Windows platform code.

Open branches checked with `git diff --stat 9168f077 origin/claude/<branch>` over the files flagged here: dropdowns (#37), template-help (#34), boards-manage (#36), boards-drag, ci-split (#38), edge-polish. None fixes a finding below. `claude/perf-lag` and `claude/symbols-math-runes` are not on the remote and could not be checked.

Already recorded by other auditors and not repeated: recent3 #2 (viewer picture re-decoded on every sync), recent3 #15 / final2 #5 (Recent list model replaced on every change), panel #5 (2 s UI block), bindings #6 (backup listing on the UI thread).

## Earlier findings: status

| id / title | status | evidence |
|---|---|---|
| PERF-1 every unhinted write rebuilds the search index | mostly fixed; remainder is finding 8 | Pin uses `edit_item_meta` (`controller/panel.rs:688`), editor save `edit_item` (`editor_ctl/save.rs:284`), use `note_use` (`use_ctl.rs:791`, `colour_ctl.rs:655`); index is lazy (`index_cache.rs:131-150`). Delete, create, reorder, move to another list, bulk and undo still re-read the whole library. |
| PERF-2 deep clone of every item per snapshot | fixed | `Vec<Rc<Item>>`, `Arc<Entry>` (`search.rs:169`); the patch path copies pointers only. |
| PERF-3 Main keeps its own copy of the library | fixed | `MainModel::reload` reads `self.cache.snapshot(store)` (`main_window.rs:651-657`). |
| PERF-4 hidden windows do sync work | fixed for Main, Settings, Help, Onboarding; small remainder for Panel (finding 5) | `main_binding.rs:326-333` returns before `main_screen()`; `settings_binding.rs:1450`, `help_binding.rs:518`. Panel builds `view()` before the visibility check (`binding.rs:725-731`). |
| PERF-5 Panel rows rebuilt per call, linear item lookup | fixed | Rows cached as `Rc<Vec<Row>>` (`panel.rs:473-481`); `Snapshot::item` is a hash lookup. |
| PERF-6 per-row extras quadratic | fixed | One pass with a `HashMap` (`binding/lazy_rows.rs:30-65`). |
| PERF-7 full model replacement on every sync | fixed for Panel and Main | Panel uses `LazyRows`; Main uses `refreshed_model` with compare-before-set and `BULK_ROWS = 16` (`binding.rs:2154-2204`). Main still builds every row (finding 1). |
| PERF-8 every ui row built eagerly | fixed for Panel; still open for Main (finding 1) and Recent (recent3 #15) | `LazyRows` (`binding.rs:1935-1950`); Main and Recent use a full `VecModel`. |
| PERF-9 selection change repaints the list | not verifiable by reading | Selection is one window property (`binding.rs:1968`); repaint area needs the running app. |
| PERF-10 index built at start-up | fixed | Lazy index plus one 60 ms single-shot warm (`binding.rs:770-789`). `Controller::new` still reads all items (finding 8). |
| PERF-11 whole-View compare per sync | fixed | Single compare, rows by `Rc::ptr_eq` (`binding.rs:729`, `1928`). |
| PERF-12 Recent thumbnails rebuilt per sync | fixed at the Slint image level; copies remain (finding 4) | `recent_thumb` cache by id, 512 kept (`binding.rs:2370-2410`). |
| PERF-13 Recent entries cloned for a count | fixed in `main_ctl.rs:345`; remainder in finding 10 | `settings_binding.rs:1216`, `recent_ctl.rs:264,306,407` still clone all entries. |
| PERF-14 copy of a selection queries per item | mostly fixed | One `store.items(list)` for flags (`panel_select.rs:285-290`); still one `item_text` per id. |
| PERF-15 `clear_list_view` cost | fixed (code removed) | No match in `panel_select.rs`. |
| PERF-16 pinned rows scanned per sync | fixed | `Snapshot.pinned` (`panel.rs:460-468`). |
| PERF-17 tooltip liveness timer 10 wake-ups a second | fixed in code, docs stale (finding 9) | `components/tip-host.slint:227-229`: 500 ms, running only while a tooltip is wanted or held. |
| PERF-18 Skeleton never shown | closed as info | Component still defined (`components/feedback.slint:240-246`), no use found outside its definition; `loading` buttons are used in Settings and Help. |
| PERF-19 toast tick redraws everything | fixed | `redraw_toast` / `toast_changed` (`binding.rs:702-712`). `refresh_words` per Panel sync remains (finding 10). |
| PERF-20 budget tests ignored, wall clock in tests | partly open | Budget tests still `#[ignore]` (`tests/budget.rs:177,254,355`); rebuild-count tests run in the normal suite; Windows figures in `docs/PERF.md` still UNVERIFIED. |
| PERF-21 idle memory | not re-measured | Main no longer holds a second copy of the library; nothing was run. |

## New and still-open findings, most severe first

### 1. medium: the Main window does whole-library work several times per sync, and selected-count times library-size work with a large selection

`crates/snipdeck-app/src/controller/main_ctl.rs:308-405`, `crates/snipdeck-app/src/main_window.rs:946-976`, `1131-1183`, `1335-1445`, `crates/snipdeck-app/src/main_binding.rs:1637-1658`

- **Scenario:** A library of 10,000 or more items with Main open on "All items". Each arrow key, click or toast-free sync rebuilds every row several times. Ctrl+A followed by any key or a pin makes each sync do about 50 million id comparisons at 10,000 items; at 100,000 the count is about 5 billion and the window stops responding.
- **Evidence:** `main_screen()` runs on every Main sync. `MainModel::rows()` returns a fresh `Vec<Row>` each call, cloning title, preview and list label for every entry. `keys()` rebuilds the entry list and is called separately by `selected_count`, `selected_pins`, `detail_view` (`main_ctl/detail.rs:118`) and `main_colour_block` (`colour_main.rs:60`). `label_chips()` calls the uncached `unfiltered_items()`, which in "All items" collects and sorts the library (Name sort folds every title). `counts()` scans everything. `MainModel::item` is a linear `self.items.iter().find(|i| i.id == id)` (`main_window.rs:1443-1445`) and is called once per selected key in `selected_pins` (`956-976`), `tag_choices` (`main_ctl.rs:443-466`), `pin` (`main_ctl/items.rs:133-137`) and the drag filter (`main_ctl/lists.rs:337`). The binding then compares all rows, clones every ui row when they differ, and runs `any()` and `list_total()` over them each sync. `MainModel::reload` (`main_window.rs:651-750`) is also linear per write or paste while Main is visible. `Snapshot::item` already offers a constant-time lookup and is not used here.
- **Why tests miss it:** The rebuild counters and the ignored budget probes cover the Panel, Picker and palette only. Main tests use a handful of items.
- **Fix direction:** Cache Main rows per snapshot generation as an `Rc`, as `PanelModel` does; look items up through `Snapshot::item` or an id-to-index map; compute counts and label chips in `reload`; serve the list through a lazy model like `LazyRows`.
- **Open branches:** boards-manage and boards-drag touch `main_window.rs` / `main_ctl.rs` only for board start and Manage boards; no fix. Others: no change. `claude/perf-lag` is not on the remote and could not be checked; this may be in its scope.
- **Verified by:** Second read of `main_screen`, `rows`, `keys`, `item`, `selected_pins` and the Main sync path. Not measured.

### 2. medium: Settings and other long form pages scroll as one unvirtualised page under the software renderer (owner-reported lag)

`crates/snipdeck-app/src/main.rs:1320-1323`, `crates/snipdeck-ui/ui/settings.slint:664-666`, `crates/snipdeck-ui/ui/components/form.slint:72-104`

- **Scenario:** The owner scrolls Settings on a Windows laptop at 2.25x scale and it stutters. Recorded word for word in `.claude/now.md:252` ("scrolling various pages such as settings is still laggy") and queued in `docs/HANDOVER.md:6` as "scroll lag (measure first)".
- **Evidence:** The app forces `.renderer_name("software")`. The Settings page is one `FormScroll` whose `content-height` is the whole body's preferred height; `FormScroll` is a plain `Flickable`, so every section is instantiated and each scroll step repaints the visible area on the CPU, at about five times the pixel count at 2.25x. Lists elsewhere use `ListView`; the form pages do not.
- **Why tests miss it:** No test measures frame time; the cause shows only on a real display at high scale.
- **Fix direction:** Profile on Windows first, as the plan says. Then either render sections lazily (collapsed sections not instantiated, or a `ListView` of sections) or reduce per-frame paint cost (fewer shadows, clips and opacity layers in form rows).
- **Open branches:** dropdowns (#37) changes `form.slint` for dropdowns, not scrolling. Others: no change. Most likely the scope of `claude/perf-lag`, which is not on the remote and could not be checked.
- **Verified by:** Second read of the renderer choice and the page structure. The lag itself is the owner's report; cause is unverified (running UI, Windows only).

### 3. medium: one- and two-character searches scan every item's title and body with LIKE on the UI thread, on each keystroke

`crates/snipdeck-store/src/fts.rs:59-72`, `crates/snipdeck-app/src/panel.rs:441-450`

- **Scenario:** A library with long bodies (10,000 templates of a few kilobytes each, tens of megabytes of text). The user types the first letter in the Panel search box; the UI waits while SQLite scans all title and body text, then again for the second letter. From the third letter the trigram index is used.
- **Evidence:** `fts.rs` uses `MATCH` only when `term.text.chars().count() >= 3`; shorter terms run `f.title LIKE ?1 ... OR f.body LIKE ?1`, which a trigram FTS5 table cannot index. `PanelModel::set_query` calls `store.search(...)` synchronously; the Picker (`picker.rs:284`) and Main (`main_window.rs:1502`, and `reload` at `683`) do the same. There is no debounce timer on any search field. Cost follows total text bytes, and a common letter returns nearly every id into a set.
- **Why tests miss it:** `tests/budget.rs:128` seeds every body with one 55-byte sentence, so the "p" and "pa" probes (`:306`) scan about half a megabyte. `docs/PERF.md` "Search (index only)" excludes `store.search`.
- **Fix direction:** Below three characters skip the body scan (the in-memory index already covers title, tags and the first 64 characters), or run the store query off the UI thread with a short debounce.
- **Open branches:** `fts.rs` differs on edge-polish only because that branch is older; no fix. Others: no change. `claude/perf-lag` not on the remote, could not check.
- **Verified by:** Second read of `fts.rs` and the three call sites. Not measured.

### 4. low: with Recent showing, every sync copies every thumbnail and lowercases every entry's text

`crates/snipdeck-app/src/controller/recent_ctl.rs:189-196`, `487-492`, `crates/snipdeck-app/src/recent.rs:526-551`

- **Scenario:** The Panel's Recent tab holds 200 copied pictures. Each sync allocates and copies about 7 MB of thumbnail pixels, and finding 5 makes that happen four times per redraw. With the limit raised to 1,000 entries the figure is five times larger.
- **Evidence:** `matches_query` lowercases the whole entry text before looking at the query, even when the query is empty. The row builder does `thumb: entry.thumb.clone()` into `RecentRowView.thumb: Option<RecentThumb>`, an owned RGBA buffer of up to 36,864 bytes. `main_recent_rows` (`recent_ctl.rs:236-246`) does the same for Main. The Slint-side image cache (`binding.rs:2370-2410`) avoids re-creating images but not these copies, and it is cleared wholesale at 512 entries.
- **Why tests miss it:** Tests assert row content, not allocations; fixtures hold a few entries.
- **Fix direction:** Hold thumbnails behind `Rc` as `thumb_cache::Thumb` does; return early on an empty query; cache the rows by Recent revision, query and minute.
- **Open branches:** No change on any checked branch. `claude/perf-lag` not on the remote, could not check.
- **Verified by:** Second read of the row builder and `matches_query`. Not measured.

### 5. low: every `redraw_all` builds the Panel's whole View up to four times

`crates/snipdeck-app/src/binding.rs:725`, `crates/snipdeck-app/src/picker_binding.rs:80`, `crates/snipdeck-app/src/fill_binding.rs:80`, `crates/snipdeck-app/src/toast_binding.rs:75`, `crates/snipdeck-app/src/controller.rs:773-865`

- **Scenario:** Any action that redraws all windows. The Picker, Fill and Toast bindings each build the full Panel view to read one field. With a revealed sensitive row, each build clones all rows and decrypts again; with a picture in the viewer, the decode recorded in recent3 #2 runs four times.
- **Evidence:** Each of the four bindings calls `ctl.view()`. `view()` builds tabs, pinned rows, `panel_viewer_view()`, `recent_view()`, the picker view with its detail store reads (`use_ctl.rs:274-290`) and the menus. `controller.rs:783-792` does `Rc::make_mut(&mut rows)` and a decrypt when a sensitive row is revealed. The Panel binding builds the view before it checks whether the Panel is visible (`binding.rs:725-731`).
- **Why tests miss it:** Tests call `view()` once and check its content; nothing counts builds per redraw.
- **Fix direction:** Narrow accessors (`picker_view()`, `fill_view()`, and the existing toast accessor) for the three small bindings; check visibility before building in the Panel binding.
- **Open branches:** No change on any checked branch. `claude/perf-lag` not on the remote, could not check.
- **Verified by:** Second read of the four sync functions and `view()`. Not measured.

### 6. low: Main list thumbnails and Detail pictures are decoded from the full PNG on the UI thread

`crates/snipdeck-app/src/controller/main_ctl/detail.rs:73-98`, `117-126`, `176-197`, `crates/snipdeck-app/src/main_binding.rs:2172-2195`, `crates/snipdeck-app/src/thumb_cache.rs:17`

- **Scenario:** A list of a few hundred screenshots in Main. Scrolling or holding an arrow key decodes up to eight full PNGs per pass on the UI thread, and input waits behind each pass. Scrolling back past 96 pictures decodes them again.
- **Evidence:** `main_thumbnail` runs `item_png`, `decode_preview` and `thumbnail`, plus a `keys()` rebuild and a linear `item()` per call. `decode_thumbs_later` is a zero-delay timer doing `DECODES_PER_PASS = 8` through `core.act`. `read_detail_body` decodes on each cursor move to a picture row with a cache of one. `ROW_CAPACITY` is 96. Recent stores a thumbnail at capture; library items do not.
- **Why tests miss it:** Tests use tiny pictures and check the result, not where or how long it ran.
- **Fix direction:** Decode on a worker thread and post the result, or store a thumbnail with the item when it is saved.
- **Open branches:** No change on any checked branch. `claude/perf-lag` not on the remote, could not check.
- **Verified by:** Second read of the decode path and the timer. Not measured.

### 7. low: a copied picture is decoded, hashed and thumbnailed on the UI thread at each clipboard change

`crates/snipdeck-app/src/recent.rs:269-293`, `crates/snipdeck-app/src/controller/recent_ctl.rs:116-134`

- **Scenario:** The user takes a full-screen screenshot on a 4K display while Snipdeck runs. The clipboard handler decodes up to 16 megapixels, hashes the RGBA buffer and makes the thumbnail before the UI thread handles anything else.
- **Evidence:** `on_clipboard_change` runs on the UI thread and calls the capture path: `decode_preview(png)`, `blake3::hash(&preview.rgba)`, `thumbnail`, `add_recent`, bounded by `MAX_IMAGE_BYTES` 8 MiB and `MAX_IMAGE_PIXELS` 16 MP.
- **Why tests miss it:** Unit tests use small pictures; the clipboard listener is Windows-only.
- **Fix direction:** Do the decode, hash and thumbnail on a worker and hand the finished entry to the UI thread.
- **Open branches:** No change on any checked branch. `claude/perf-lag` not on the remote, could not check.
- **Verified by:** Second read of the capture path. Not measured; Windows behaviour unverified.

### 8. low: at 100,000 items each write without a hint re-reads the whole library, then rebuilds the search index 60 ms later, both on the UI thread

`crates/snipdeck-app/src/index_cache.rs:131-150`, `262`, `411-423`, `crates/snipdeck-app/src/binding.rs:770-789`

- **Scenario:** A 100,000-item library. Deleting, creating, reordering, moving an item to another list, a bulk action or an undo freezes the UI for roughly a third of a second, then again shortly after for the index. Start-up pays the same read.
- **Evidence:** Writes without a hint call `store.all_items()`. `patched()` returns `None` when the list changes, falling back to the full read. `arm_warm` then runs `warm_search` on the UI thread. `docs/PERF.md` gives 25 to 34 ms load, 25 ms suggest and 9 ms index at 10,000 items on optimised Linux; scaled linearly that is about 0.3 s plus 0.35 s at 100,000. An edit also reads tags twice and rebuilds the suggest table on a title or tag change. At 10,000 items, where the SPEC budget is defined, this is within budget.
- **Why tests miss it:** Budgets and probes stop at 10,000 items and are `#[ignore]`.
- **Fix direction:** Add hints for create, delete, reorder and move so they patch the snapshot; build the index on a worker.
- **Open branches:** No change on any checked branch. `claude/perf-lag` not on the remote, could not check.
- **Verified by:** Second read of the hint and fallback paths. Figures are extrapolated, not measured.

### 9. low: perf documents describe a tooltip timer the code no longer has

`docs/SPEC.md:211`, `docs/PERF.md` (PERF-17 section), `crates/snipdeck-ui/ui/components/tip-host.slint:227-229`

- **Scenario:** A maintainer reads the budget table and takes "10 wake-ups a second while a tooltip rests" as current behaviour, or repeats the 0.0025 ms figure for a timer that has changed.
- **Evidence:** The timer interval is 500 ms; both documents say 100 ms. `docs/PERF.md` Windows RAM and size rows are still marked UNVERIFIED.
- **Why tests miss it:** Documents are not checked against code.
- **Fix direction:** Update both notes to 500 ms; leave the Windows rows marked until the owner measures.
- **Open branches:** Not changed on any checked branch.
- **Verified by:** Read of the timer and both documents.

### 10. info: small leftovers

`crates/snipdeck-app/src/settings_binding.rs:1216`, `crates/snipdeck-app/src/controller/recent_ctl.rs:264`, `306`, `407`, `crates/snipdeck-app/src/binding/colours.rs:525-538`, `crates/snipdeck-app/src/main.rs:507-512`

- **Scenario:** None a user would notice alone; each adds to findings 4 and 5.
- **Evidence:** Settings clones every Recent entry, thumbnails included, to read a count. Three Recent actions clone all entries to find one. `refresh_words` sets about eight Slint callbacks and the starter words on each Panel sync (`binding.rs:740`); Main does the same per action (`main_binding.rs:199-206`). The hotkey retry timer fires every 15 s for the life of the process. The `Skeleton` component is defined and unused.
- **Why tests miss it:** Behaviour is correct; only cost differs.
- **Fix direction:** Use `recent_shared().len()` and a find on the shared slice; set words once and on language change; stop the retry timer once the hotkey registers.
- **Open branches:** No change on any checked branch.
- **Verified by:** Read of each site.

## Dropped after second look

- Scoped thread spawn per keystroke in `score_parallel`: starts only from 2,000 items, cheap and intended.
- `old.all.clone()` in `patched`: copies pointers only.
- Hidden Panel building `view()`: rows are a shared `Rc`; folded into finding 5.
- Dock 250 ms idle tick: runs only while docked and visible; accepted fix for PANEL-43.
- `sync_typing` per refresh: one small query, compared before sending.
- `store.items(list)` per Panel reload: one list, within budget.
- Tooltip timer: 500 ms and only while a tooltip is wanted.
- Per-row timers in the item card: run only while pulled or armed.
- Settings search `matches` callback per row: runs only when the query changes.

## Clean areas (checked, nothing found)

- Panel rows, `LazyRows`, per-row extras and the `IndexCache` patch path.
- Search scoring (`search.rs:302-383`): parallel from 2,000 items, top-N by selection.
- Timers: dock, drag (16 ms only while dragging), screen clip (250 ms only while waiting), typing worker (blocks on `recv()` when idle, `typing_worker.rs:360-365`), maintenance (6 h), toast chain (single-shot). Slint timers are all conditional.
- Virtualisation: `ListView` for Panel, Main, Picker, the Symbols grid and editor tag lists. Picker capped at 50 rows.
- Bounded growth: history limit 100 (`history.rs:28`), Main thumbnail cache 96, Recent entries 10 to 1,000.
- Hidden Settings, Help, Onboarding and Main skip their sync.
- Start-up order (`main.rs:277-470`): no extra blocking work beyond the library read in finding 8.
