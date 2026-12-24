# Performance, size and RAM

The budgets are in [`SPEC.md`](SPEC.md) §9. This note says how the code keeps them and how
to measure them.

## Budgets

| What | Budget |
|---|---|
| Search over 10,000 items (title, tags, first 64 characters) | under 16 ms |
| Panel load (boards, lists, items, search index) | under 50 ms |
| Idle RAM, Panel visible | under 40 MB |
| Installer | under 15 MB (under 36 MB once OCR ships, ADR-0009) |

## What is cached, and when it is dropped

The Panel and the Picker search the whole library through one `SearchIndex`
(`snipdeck_core::search`). Building it means reading every tag and indexing every item, so
`IndexCache` (`crates/snipdeck-app/src/index_cache.rs`) builds it once and reuses it.

* **Key:** `ItemRepo::change_counter()`, the number of rows SQLite changed through the open
  handle (SQLite's `total_changes`). Reads never move it. Every write does, in a `Store` and
  in a `Batch` (transaction) alike: boards, lists, items, tags, the trash, imports.
* **Hit:** the counter is unchanged since the last build, so a Panel load, a Panel refresh,
  a list or board switch and a Picker open all share the same `Rc<SearchIndex>`. The tags are
  not even read.
* **Patch:** a counted use, a pin, a move or a colour change made through
  `IndexCache::note_use` / `edit_item` / `edit_item_meta` is not a miss. The snapshot is patched:
  items are shared (`Rc<Item>`, index entries `Arc<Entry>`), so a patch copies pointers and
  one item. The suggestions are rebuilt only if a title, tag or sensitive flag changed, the
  rich set only if content changed, the pinned list only if the item was or is pinned.
* **Miss:** any other write (an import, a tag rename, a trash, a write made without a hint)
  builds a new index on the next load. A rolled-back write also moves the counter, which costs
  one needless rebuild and is never stale.
* **Main:** the Main window reads boards, lists and items through the same cache, not its own
  copy. A hidden (shown once, then hidden) Panel or Main is not drawn; showing draws once.
* **Lazy index:** reading the library builds no search index. `Snapshot::index()` / `suggest()` build it on first use, and the Panel builds it 60 ms after a frame that finds it unbuilt (`arm_warm`), so the first keystroke finds it ready. A patch made before the index exists builds nothing.
* **Recent:** a thumbnail image is built once per entry id (`recent_thumb`).
* **Rows:** `PanelModel::rows()` is cached until the query, the marks or the ghosts change.
* **Owner:** the `Controller` owns the cache and gives a handle to each model it loads.
* **Per board:** there is no separate index per board. The shared index covers the library
  and a board's results are the hits in its lists, which is a filter, not a rebuild.

## How the tests keep it honest

The regular suite has no wall-clock assertions. `crates/snipdeck-store/tests/change_counter.rs`
checks the counter. `index_cache.rs` and `crates/snipdeck-app/tests/budget.rs` check the
rebuild count (a second load with no write does not rebuild, a write does) and the budget
check itself against an injected stopwatch.

## Measuring speed

```sh
CARGO_PROFILE_DEV_OPT_LEVEL=3 CARGO_PROFILE_DEV_DEBUG=0 \
  cargo test -p snipdeck-app --test budget -- --ignored --nocapture
```

In a cloud container the optimised build of `snipdeck-ui` is killed for memory: add
`--config 'profile.dev.package.snipdeck-ui.opt-level=0'` (no search code lives there), build with
`CARGO_BUILD_JOBS=1` and the swap file of `docs/HANDOVER.md`, and run on an idle machine. Each
number is one wall-clock sample, so run it three to five times: a stray run over budget on a
shared VM is noise, the same line over budget every time is not.

(The test profile is built
with optimisations instead of a release build.) This builds a 10,000 item library and prints the cold and warm Panel load and five searches,
and fails if one is over budget. Do not drop the opt-level: an unoptimised build is many times slower.
Numbers depend on the machine, so compare runs on the same one. The probe now uses the audit
seed (5 boards, 50 lists, 200 tags, 10,000 items, each in a seeded-random list with one to
three tags) and also measures the Picker and the command palette.

Run on a 4-core Linux VM (optimised test profile, `snipdeck-ui` unoptimised, idle, 2026-12-20,
five runs; bodies of 1 KiB since this date, 55 characters before):

| What | Measured | Budget |
|---|---|---|
| Picker open (warm index) | 2.2 to 5.5 ms | 80 ms |
| Picker, worst key of "reply template 9999" | 9.7 to 13.0 ms | 16 ms |
| Picker, clearing the query / changing scope | 0.05 to 0.11 ms | 16 ms |
| Search (index only), "reply template 9999" (the slowest of five) | 5.3 to 8.0 ms | 16 ms |
| Panel load, warm | 0.5 to 0.6 ms (one run 1.9) | 50 ms |
| Panel load, cold (builds the index) | 20 to 30 ms (one run 56) | 50 ms |

The 2026-11-22 run recorded 8.4 ms for the Picker key and 0.7 to 4.1 ms for the search. By
2026-12-20 they were 63 to 84 ms and 33 to 49 ms (audit A3-3), from three things:

* The typing-slip match of 2026-12-02 (`swapped_run`: "regrads" finds "regards") built a string
  for every pair of letters of a word, for every title and tag the word did not match. It is one
  pass now and allocates nothing; `crates/snipdeck-core/tests/search_alloc.rs` counts allocations
  to keep it so.
* Every key asked the full-text index about every word of the query again. The store keeps the
  answers until the next write (`TermCache` in `crates/snipdeck-store/src/fts.rs`), so a key asks
  about the one word it changed; `crates/snipdeck-store/tests/search.rs` counts the look-ups.
* The search index is built on first use. The app builds it in the idle time after the first
  frame (`IndexCache::warm`); the Picker probe did not, and its first key paid the build.

What is left: a look-up of a word that most items hold (a few milliseconds at 10,000 items of
1 KiB) still runs on the UI thread, once per changed word.

The cold load was over budget (89 to 121 ms on this seed) and is fixed. It was reading all
10,000 items with their tags (about 55 ms: a sort of every row, and three look-ups per tag
link), the typing-suggestion index (about 25 ms) and the search index (about 9 ms). Now the
suggestion index is built on first use (`Snapshot::suggest`), not on load, and `all_items`
reads in library order through the three rank indexes (no sort) with one scan of the tag links
(`fetch_all` in `snipdeck-store/src/items.rs`), about 20 to 32 ms. The cold load is paid once
per start and after a write that is not an edit or a use (`IndexCache`). The first typing
suggestion pays the 25 ms build, once per snapshot.

The Picker's worst key was noisy while other builds ran on the same container (9 to 45 ms). On a quiet
machine, five runs: 7.2, 7.3, 7.8, 7.9, 8.1 ms, median 7.8 ms (budget 16 ms).

### Symbols grid scroll

```sh
cargo test -p snipdeck-ui --release --test symbols -- --ignored --nocapture probe_scroll_cost
```

Scrolls the whole Icons and Emoji kinds 60 wheel steps at 320 px with the Windows-style kept
buffer and prints the time per step, the pictures asked for and the pixels redrawn. Each picture
that scrolls in is loaded on the UI thread, so the grid takes icons as raw RGBA
(`Catalog::icon_rgba`), never through a PNG: in the cloud container (release) that took Icons
from 4.1 ms to 1.7 ms a step (Emoji 0.6 ms). Only the probe sees that cost;
`scrolling_icons_renders_only_the_rows_that_scroll_in` bounds how many pictures a scroll asks for.

## Release size and idle RAM

* **Size:** `cargo build --release --locked -p snipdeck-app`, then the size of
  `target/release/snipdeck-app` (`snipdeck-app.exe` on Windows). The release profile is
  fat LTO, one codegen unit, stripped. The installer size comes from the packaging step
  (`docs/packaging.md`).
* **Idle RAM on Windows:** start the release build, let the Panel show once and hide it,
  wait 30 seconds, then read the **Private working set** of `snipdeck-app.exe` in Task
  Manager (Details tab, add the column) or run in PowerShell:
  `(Get-Process snipdeck-app).PrivateMemorySize64 / 1MB`. Repeat with the Panel visible.

**UNVERIFIED:** no Windows size or RAM figure has been recorded yet. The owner runs the two
steps above on Windows and writes the numbers here.

## Probe (10,000 items)

`measure_pin_use_and_rows_at_ten_thousand_items` in `crates/snipdeck-app/tests/budget.rs`
(same command as above) prints the cold snapshot, a pin patch, a use patch and a row build.
Windows figures: **UNVERIFIED** (the owner runs the probe and the size and RAM steps on Windows).

## PERF-17: the tooltip liveness timer (deferred, with numbers)

`tip-host.slint` wakes a 500 ms timer only while a tooltip is wanted and watched (the pointer
rests on a control with a tooltip), 2 wake-ups a second, and not at all otherwise. Slint has no
destruction hook, so a control an `if` removes cannot give its tooltip back; the ping/answer
round is the only way to notice it, and an event-driven version would leave that tooltip stuck.
Measured (a one-off wall-clock run of `a_resting_tooltip_stays_up_across_many_liveness_wake_ups`, optimised build, item editor,
Linux VM, mock clock): **0.0025 ms per wake-up**, so about 0.005 ms of work a second at the 500 ms interval (the figure was taken at the earlier 100 ms one). Not changed. Windows wake-up cost and the Panel's larger widget count: UNVERIFIED.

## Disk: the search index is several times the text

The search index (FTS5, trigram tokenizer, `snipdeck-store/src/schema.rs`) stores every three
letter window of the folded text, so it is several times the size of the text it covers.
Measured in audit A3 (`docs/reviews/audit-2026-12-20-perf-platform.md`, row A3-7), 10,000 items:

| Library | Text | Data folder | Ratio to the text |
|---|---|---|---|
| Small items | about 10 MiB | 68 MiB | about 7 |
| With 100 texts of 1 MiB and 25 MiB of pictures | about 110 MiB | 452 MiB (database 328 MiB, blobs 126 MiB) | database about 3 |

An export of the second library is 45.6 MiB: it holds the items, not the index.
There is no budget for the folder's size. Since 2026-12-22 only the first 256 KiB of a text is
indexed (A3-4; `fts::BODY_INDEX_LIMIT`), so a long text no longer costs the index its whole length
(the table above was measured before that). Saving a new item with an 8 MiB text took about
420 ms before and 25 ms after (a 1 MiB text: 50 ms and 11 ms; Linux container, store
crate built at `opt-level=3`, three saves each). A text already saved keeps its whole-text index
until it is saved again, unless an upgrade from below schema 11 or a rebuild from a backup indexes
it again. One more way to shrink the index is known and not taken: FTS5
`detail=none` (about half of it, at the cost of phrase checks).

## The weekly integrity check runs on a worker

`Store::check_integrity` reads the whole database, so since 2026-12-22 the scheduled check runs
on a worker with its own read connection, on one snapshot, as a backup does. Measured on 10,000
items in a 511 MiB database (Linux container, store crate built at `opt-level=3`, three runs):

| | Before | After |
|---|---|---|
| Held on the UI thread | 7.0 to 7.2 s | under 0.5 ms (opening the reader) |
| The check itself | on the UI thread | 7.0 to 7.2 s on the worker |

The check only reads: `PRAGMA integrity_check` covers the search index too (FTS5's
`xIntegrity`, SQLite 3.44 on; the bundled one is 3.54.1), so a save made meanwhile does not wait.
The separate FTS5 `integrity-check` command it used to run is an `INSERT` and holds the write
lock. Measured with saves every 100 ms beside each, on 10,000 items in an 813 MiB database
(Linux container, store crate built at `opt-level=3`, three runs each):

| | Old `INSERT` check of the index | New whole check |
|---|---|---|
| Time taken | 8.1 to 9.0 s (the index alone) | 8.9 to 9.0 s |
| Longest save meanwhile | 5.0 s, and it failed, in every run | 3 to 56 ms, none failed |

Every open also tries to fold the write-ahead log (a quit while a worker was reading can leave
removed text in it). With nothing to fold, opening that library took 0.4 to 1.5 ms.

## The search rebuild of an old library

A library older than database format 11 has its search index rebuilt the first time it is opened, behind the
"Updating your library…" window. 10,000 texts of 2,000 characters: **1.7 s** (2026-12-22, a Linux cloud
container, unoptimised build with `CARGO_PROFILE_DEV_OPT_LEVEL=3`; not measured on Windows).

```sh
CARGO_PROFILE_DEV_OPT_LEVEL=3 cargo test -p snipdeck-store --lib time_the_search_rebuild -- --ignored --nocapture
```
