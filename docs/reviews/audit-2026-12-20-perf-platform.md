# Performance and platform re-check audit, 2026-12-20 (worker A3)

Audit only: no product code was changed. Base: `claude/compassionate-pascal-pod8ux` at `bf53b1e`.

**Part 1 (performance) is measured**, on a 4-core Linux cloud container (16 GiB, ext4 on a virtual
disk), with the `#[ignore]`d harness `crates/snipdeck-portable/tests/perf_large.rs` built with
`CARGO_PROFILE_DEV_OPT_LEVEL=3` (the header of that file has the command). Each import ran in a
fresh process, so the peak memory is that phase's own. Numbers are one run each unless a range
is given; treat them as good to about 20%. Nothing here was run on Windows, where the disk
(NTFS, Defender) is usually slower.

**Part 2 (platform) is read, not run.** Every A2-14 to A2-18 row was re-read by the lead at the
cited lines. The files A2 left unread were read by a delegated reader (Opus); the lead re-opened
the lines of each finding it reported (marked "lead checked") and a sample of its "sound"
items. Everything under `cfg(windows)` is **unverified on Windows**.

The seeded library: 5 boards, 200 lists, 2,000 tags, 10,000 items with one to three tags each;
9,800 text items of 100 to 2,000 characters (about 1 KiB on average, a 24-word vocabulary),
100 text items of 1 MiB, 100 pictures of 256 KiB of noise. "Small" below means the same library
without the 1 MiB texts and the pictures.

Lenses: **PERF**, **SEC**, **PRIV** privacy, **DISK**.

## 1. Coverage

| Area | Files | How |
|---|---|---|
| Store open, read, body search | `snipdeck-store` (`store.rs`, `items.rs`, `fts.rs`, `triggers.rs`) | measured |
| Export, import (preview and apply), restore preview | `snipdeck-portable` (`export.rs`, `import.rs`, `decoded.rs`, `plan.rs`) | measured at 1k / 5k / 10k |
| Import and backup threading | `snipdeck-app/src/archive_job.rs`, `controller/settings_ctl.rs:821-880` | read |
| Per-keystroke search call sites | `snipdeck-app/src/panel.rs:380-400`, `:495`, `picker.rs:280-296`, `main_window.rs:38` | read; the store half measured |
| Panel, Picker, in-memory index, row build at 10k | `snipdeck-app/tests/budget.rs` | measured: the existing `--ignored` probes, five runs (optimised app and core, `snipdeck-ui` at opt-level 0 because its optimised build is killed for memory here; one of the four cores was busy with a build) |
| Undo history memory | `snipdeck-app/src/history.rs:28`, `:715-732`, `controller/history_ctl.rs:120-225` | read, bound worked out, **not measured** |
| Migration cost | `snipdeck-store/src/migrations.rs:98`, `schema.rs:225-228` | read, **not measured** (no old-schema library to open) |
| Start-up to first frame | none | **not measured** (needs the app binary and a display) |
| A2-14 paste pieces | `usecase.rs:325-430`, `use_ctl.rs:1036-1053`, `:1350-1378`, `pipeline.rs:202-349`, `windows/target.rs:395-420` | read by the lead |
| A2-15, A2-17 single instance | `windows/single_instance.rs:150-170`, `:318-356`, `:565-644`, `main.rs:866-902`, `create_ctl.rs:336-350`, `explorer_save.rs:140-160` | read by the lead |
| A2-16 clipboard history | `windows/clipboard_history.rs:75-98`, `clipboard_watch.rs:105-155`, `recent.rs:120-180`, `settings_binding.rs:2325-2365`, `importers/history.rs:40-70` | read by the lead |
| A2-18 `--open` | `handover.rs:215-262` | read by the lead |
| A2's unread files | `crypto/provider.rs`, `codec.rs`, `unlock_binding.rs`, `hello_job.rs`, `doctor.rs`, `log.rs`, `diag.rs`, `crash.rs`, `cli.rs`, `packaging/msix/AppxManifest.xml`, duplicate (`main_ctl/items.rs:171-222`) and tag merge (`tags.rs:183-194`, `history_ctl.rs:99`) for sensitive items | delegated reader, in full; findings lead checked |

## 2. Measurements

Thresholds: a key press should answer within 16 ms (SPEC §9) and is felt from about 100 ms; a
pause of the window is felt from about 1 s and looks like a hang from about 5 s (Windows marks
the window "Not responding").

| Scenario | Size | Measured | Threshold | Verdict |
|---|---|---|---|---|
| Store open, current schema | 10k items, 452 MiB folder | 0.3 to 0.6 ms | 2 s | pass |
| Read every item with tags (`all_items`) | 10k | 20 to 26 ms | 50 ms (Panel load) | pass |
| Read every plain format | 10k | 19 ms | 50 ms | pass |
| Body search, worst key, a word in every item ("reply template ") | 10k, 1 KiB bodies | 59 to 70 ms per key; 816 ms over the 19 keys of the phrase | 16 ms | **over** (A3-3) |
| Body search, a rare term ("zzzz", "big body 3") | 10k | 0.3 to 0.4 ms per key | 16 ms | pass |
| Insert 10k items, one transaction | small | 2.8 s (0.28 ms an item) | none (seed) | - |
| Insert 10k items, one transaction | with 100 texts of 1 MiB | 10.9 s: about 80 ms for each 1 MiB text | 100 ms a save | at the limit (A3-4) |
| Export (every tag) | 10k small | 0.76 s, 6.4 MiB file | off the UI thread | pass |
| Export (every tag) | 10k with 1 MiB texts and pictures | 4.1 s, 45.6 MiB file | off the UI thread | pass |
| Data folder on disk | 10k small (about 10 MiB of text) | 68 MiB | none | note (A3-7) |
| Data folder on disk | 10k, about 135 MiB of content | 452 MiB (database 328 MiB, blobs 126 MiB) | none | note (A3-7) |
| Import preview (worker thread) | 1k / 5k / 10k small, no triggers | 18 / 84 / 167 ms | 2 s | pass, linear |
| Import preview (worker thread) | 1k / 5k / 10k, a trigger on every item | 27 / 238 / 852 ms | 2 s | pass; quadratic (A3-5) |
| Import apply (UI thread) | 1k / 5k / 10k small, no triggers | 0.37 / 1.5 / 3.2 s | 1 s | **over** from about 3k items (A3-2); fixed: the write runs on the worker, the UI thread takes ≤ 77 ms (debug) |
| Import apply (UI thread) | 10k with 1 MiB texts and pictures | 11.6 s | 1 s | **over** (A3-2); fixed: the write runs on the worker, the UI thread takes ≤ 69 ms (debug) |
| Import apply (UI thread) | 1k / 5k / 10k, a trigger on every item | 2.1 / 42.7 / 179 s | 1 s | **over**, quadratic (A3-1) |
| Import apply, same files, triggers left out | 1k / 5k / 10k | 0.32 / 1.6 / 3.0 s | 1 s | the trigger path is the whole difference |
| Seed with a trigger on every item (`set_trigger` alone) | 1k / 5k / 10k | 1.3 / 27 / 106 s; about 20 ms for one `set_trigger` at 10k codes | 100 ms a save | pass for one save; the cause of A3-1 |
| Restore preview over the same library | 10k | 0.42 s | 2 s | pass |
| Peak memory (RSS), any phase above | 10k | 36 to 39 MiB | 500 MiB | pass: files are streamed |
| Panel load, cold (builds the index) / warm (`tests/budget.rs`, 55-character bodies) | 10k | 18 to 24 ms / 0.5 to 0.6 ms | 50 ms | pass |
| Cold snapshot, pin, use, visible rows built (206) | 10k | 18 to 21 ms, 4.5 to 4.8 ms, 0.2 ms, 0.1 ms | 16 ms a step | pass |
| Picker open, warm index | 10k | 3.0 to 3.5 ms | 80 ms | pass |
| Picker, worst key of "reply template 9999" (`measure_picker_and_palette_budgets`) | 10k | 54 to 68 ms in five runs; **the probe fails** (PERF.md records 8.4 ms) | 16 ms | **over** (A3-3) |
| Search probe, "reply template 9999" (`measure_search_and_panel_load_budgets`) | 10k | 32 to 41 ms; **the probe fails** (PERF.md records 0.7 to 4.1 ms); "topic 42" and "dear customer" 13 to 15 ms | 16 ms | **over** (A3-3) |
| Command palette filter | catalogue | 0.2 ms | 16 ms | pass |
| Undo history memory | 100 steps | not measured; bound is 100 x 16 MiB = 1.6 GiB | 500 MiB | lead (A3-6) |
| Migration to schema 11 (search index rebuilt) | 10k | not measured; the same indexing work as the insert rows above, so seconds, once | 2 s | lead (A3-8) |
| Backup (`run_manual`: write, then read back) | 10k | not measured; expect about twice the export, off the UI thread | - | - |

## 3. Findings

| Id | Severity | Lens | File:line | What fails | Scenario / number | Suggested fix | Effort |
|---|---|---|---|---|---|---|---|
| A3-1 | medium | PERF | `snipdeck-store/src/triggers.rs:134-147`; `snipdeck-portable/src/plan.rs:543-551`; `snipdeck-app/src/controller/settings_ctl.rs:873` | Each trigger written reads and parses every stored trigger three times: `lib.triggers()` in the import loop, then `triggers(conn)` and `SELECT trigger FROM triggers` inside `set_trigger`. An import with n triggers is O(n²), in one transaction on the UI thread. Confirms A1-4 for `plan.rs`. | Measured: 1k triggers 2.1 s, 5k 42.7 s, 10k 179 s of frozen window; the same files with triggers left out take 0.32 / 1.6 / 3.0 s. A TextExpander or espanso import of 1,000 codes is the realistic case (2 s). | In `apply`, read the live triggers once into a set and keep it up to date; give the store a batch form that checks `same_code` against an in-memory index (or a folded-code column with a unique index) instead of a scan per call. **Fixed (F2): the store answers `set_trigger` from `snipdeck_core::TriggerIndex` (look-ups, no walk); the import reads the codes once into a `TriggerBook` and writes through it. `tests/import_linear.rs` counts the work.** | M |
| A3-2 | medium | PERF | `snipdeck-app/src/controller/settings_ctl.rs:873` (also `:690`, `:698`); `docs/SPEC.md:309` | Import and Restore write on the UI thread in one transaction. SPEC calls the pause "brief" and says it was never timed. | Measured: 3.2 s for 10k small items, 11.6 s with 100 texts of 1 MiB: past 5 s Windows shows "Not responding". About 0.3 ms an item plus 80 ms per MiB of text. | Do the write on the archive worker (the job queue DATA-24 asks for), or commit in slices of a few hundred items between frames with a progress line. Until then, correct SPEC §"Known limits" with these numbers. **Fixed (F6): Import, Restore and the Rebuild's restore write on the archive worker through a second connection (`Store::open_writer`), in one transaction. The owner store refuses writes meanwhile (`pause_writes`). `perf_apply.rs` measures at most 77 ms on the UI thread for 10k items, debug build. `tests/archive_jobs.rs` and `tests/rebuild.rs` cover a failure part-way, a stopped worker, and quitting.** | L |
| A3-3 | medium, **fixed** | PERF | `snipdeck-app/src/picker.rs:284-293`, `panel.rs:495`, `main_window.rs:38`; `snipdeck-store/src/fts.rs:58-77`; `snipdeck-app/tests/budget.rs:248`, `:317` | The body look-up runs on the UI thread on every key and returns the id of every matching item with no limit. The project's own `--ignored` budget probes fail on this base: both assert 16 ms. | Measured, app probes (55-character bodies), five runs: Picker worst key 54 to 68 ms, search "reply template 9999" 32 to 41 ms; `docs/PERF.md` records 8.4 ms and under 4.1 ms for 2026-11-22, so this is either a regression since then or this machine (one core was busy; not separated). Measured, store alone with 1 KiB bodies: 59 to 70 ms per key when the term is in every item, 816 ms of look-ups while typing a 19-character phrase; a rare term costs 0.3 ms. The harness's 24-word vocabulary is the worst case; a real library has such words too. | First re-run the two probes on a quiet machine and bisect against the 2026-11-22 numbers. Then debounce the body look-up (the in-memory index answers at once; add body hits when typing pauses) or run it on the reader connection off the UI thread. Seed the budget test with bodies of realistic length. **Fixed 2026-12-20 (F3).** Re-measured on an idle machine, optimised: still over (Picker 63 to 84 ms, search probe 33 to 49 ms), so not the machine. Three causes: (1) the 2026-12-02 typing-slip match (`swapped_run`, commit 4b6313b0) built up to seven strings for every field a word did not match: the in-memory search went from 4 ms to 33-49 ms; now one pass, no allocation (guard: `snipdeck-core/tests/search_alloc.rs` counts allocations). (2) Every key asked the full-text index about every word again (30 look-ups for the phrase); the store now keeps the answers until a write (`fts.rs` `TermCache`), so a key asks about the word it changed (guard: `snipdeck-store/tests/search.rs`, look-up counts). (3) The Picker probe paid the lazy index build (about 30 ms) on its first key; the app builds it at idle after the first frame, and the probe now does the same. Seed bodies are 1 KiB. After: Picker worst key 9.7 to 13.0 ms, search probe 5.3 to 8.0 ms, five runs. Not done: the look-up still runs on the UI thread, one per changed word. | M |
| A3-4 (not done) | low | PERF | `snipdeck-store/src/fts.rs:84` onward (index of the `text` format), `schema.rs:225-228` (trigram tokenizer) | Indexing a text is about 80 ms per MiB, paid on the UI thread at every save of that item. | Measured from the insert rows: 100 texts of 1 MiB add 8.0 s. One save of a 1 MiB item is at the 100 ms edge; the 8 MiB text the growth test uses would be about 0.6 s. | Index only the first part of a long text (say 256 KiB), or index off the UI thread. **Not done in the lows pass (F5):** the fix is in `fts.rs` and changes what body search finds, which is the search worker's area (F3, with A3-3). | S-M |
| A3-5 | low | PERF | `snipdeck-portable/src/decoded.rs:347-376` | Confirms A1-4: for each trigger a linear scan, a second scan for overlaps, a push and a full sort. O(n²). | Measured: preview with 10k triggers 852 ms against 167 ms without; 5k: 238 ms against 84 ms. On the worker thread, so nothing freezes. | Keep the codes in a `BTreeSet` (exact hit and prefix neighbours by range); sort once at the end. Worth doing with A3-1, not alone. **Fixed (F2): the preview asks the same `TriggerIndex` as the write.** | S |
| A3-6 (not done) | low | PERF | `snipdeck-app/src/history.rs:28` (`HISTORY_LIMIT = 100`), `controller/history_ctl.rs:127` (`KEEP_LIMIT = 16 << 20`), `:145-153` | Every "made" step keeps the bytes of the new item's blobs for Redo, up to 16 MiB a step, for 100 steps; the history has no total budget. **Not measured.** | Bound: 1.6 GiB. A realistic run: 100 screenshots of 2 MiB saved in a session hold 200 MiB until the app closes. | One byte budget for the whole history (say 64 MiB): past it, the oldest steps lose their bytes and can no longer be redone. Or re-read the blob from the store at Redo and keep only its hash. **Not done in the lows pass (F5):** `history.rs` and `history_ctl.rs` are the undo worker's area (F4). | S-M |
| A3-7 (documented) | low | DISK | `snipdeck-store/src/schema.rs:225-228` | The trigram index is several times the size of the text it covers. | Measured: 10 MiB of text makes a 68 MiB folder; 110 MiB of text plus 25 MiB of pictures makes 452 MiB (database 328 MiB). The export of the same library is 45.6 MiB. | Same as A3-4 (cap the indexed length); FTS5 `detail=none` roughly halves a trigram index at the cost of phrase checks. Say the ratio in `docs/PERF.md`. **Documented (F5):** the ratio is in `docs/PERF.md` ("Disk: the search index is several times the text"). The index itself is unchanged: capping it or `detail=none` changes what search finds (F3's area, with A3-4). | S-M |
| A3-8 (open) | low | PERF | `snipdeck-store/src/migrations.rs:98` (`post: Some(crate::fts::rebuild_v11)`) | A library from before schema 11 has its whole search index rebuilt at the first open, before any window. **Not measured.** | From the insert numbers: a few seconds at 10k small items, about 10 s with 100 MiB of text, with no window on screen. One-off, and only for old libraries. | Nothing to change in the migration; show the start-up window (or a tray tip) before migrating. Time it once on a real old library. **Open (F5):** not changed and still not timed. Nothing of the app is on screen when the store opens (no window, no tray, no event loop), so a notice before the migration is a new start-up surface: a design decision, and Windows behaviour that needs the owner's run. No old real library was at hand to time. | S |
| A3-9 (fixed) | low | PRIV | `snipdeck-app/src/doctor.rs:680-684`; `headless.rs:239` (reader, lead checked) | The doctor report hides the data folder with one exact, case-sensitive `replace` of `folder.display()`. A path written another way (`\\?\C:\...`, other case, `/`), a backup folder elsewhere under the profile, or a path in the 20 log-tail lines (`:674-678`) keeps the Windows user name. No caller that writes such a form was found: the mechanism is fragile, not shown broken. | The user pastes the report into a public issue. | Also replace the profile folder (`%USERPROFILE%`) and the `\\?\` form, ignore case on Windows, and scrub the log tail the same way. **Fixed (F5):** `doctor::hide_folders` replaces the data folder (`<data folder>`) and the profile folder (`<home>`) over the whole report, log lines included, ignoring case, either separator, and the `\\?\` prefix. Both callers pass the profile folder (`paths::home_dir`). Not covered: 8.3 short names (`ANNSMI~1`), a profile reached by another path than `%USERPROFILE%` (a UNC or redirected folder) and a user name outside a path. | S |
| A3-10 (checked) | low | SEC | `snipdeck-app/src/unlock_binding.rs:215`, `:252` (reader, lead checked) | The typed master password lives in Slint `SharedString` buffers (the callback argument and the field's text) that are freed without being wiped. The controller side copies into `Zeroizing` (`master_job.rs:72`, `:86`). | A memory dump or the pagefile after an unlock can hold the password. Mostly inherent to the toolkit. | Record the residual risk in `docs/crypto.md`; check that the password field keeps no undo history. **Done (F5):** the residual risk was already in `docs/crypto.md` (Argon2id parameters, "Only the Rust-side copies are zeroized"); it now names this row. The undo check: Slint 1.18.1 drops a field's undo and redo history when its text is set from outside, and the host clears the field after every try; pinned by `undo_does_not_bring_back_a_password_the_host_cleared` (`snipdeck-ui/tests/password_copy_logic.rs`). | S |
| A3-11 | info | SEC | `snipdeck-app/src/controller/lock_ctl.rs:103-105` (reader, lead checked) | The wrong-password wait is kept in memory only: a restart clears it. The comment calls it a speed bump; Argon2id is the real cost. | Someone at the unlocked desktop restarts Snipdeck to skip waits of up to 30 s. | Optional: persist the count and the deadline. | S |

### A2-14 to A2-18: verdicts

| Id | Verdict | Evidence |
|---|---|---|
| A2-14 | **confirmed**, medium stands; **fixed** except `Refocus::None` | `usecase.rs:400-401`: `let always = &\|\| true; let mut asked = proceed;` and `:412` `asked = always;` after the first piece, so later pieces skip the check. `:420-426`: the key stop is sent with `env.keyboard.send` and no check at all. `:340-354`: the `{cursor}` Left presses likewise. `use_ctl.rs:1364-1371`: `proceed` is `erase.as_ref().is_none_or(...)`, so a use that is not a typed trigger is never checked, even for its first piece. `use_ctl.rs:1046-1053`: `refocus_for_paste` only asks `must_wait()`; `Refocus::None` (`windows/target.rs:408`, `:418`: the window is gone, or `SetForegroundWindow` was refused) is dropped and the paste key goes to whatever is in front. `pipeline.rs:331` is the only `proceed()` call. Worker W1 is changing this code on another branch; this is the base. |
| A2-15 | **confirmed**, low stands | `single_instance.rs:162`: `D:(A;;GA;;;{sid})S:(ML;;NW;;;ME)`: a medium label on purpose, so a normal-integrity launch of the same user can write the mailbox of an elevated instance. `main.rs:881-893` `apply_request` acts on `Request::Save` and `Request::OpenFile` with no look at the own token; `create_ctl.rs:344` and `explorer_save.rs:148-158` then read the named files and file them at once. No code asks whether Snipdeck itself is elevated (the only `GetTokenInformation` calls are the own user SID, `single_instance.rs:127-140`, and the target's integrity, `target.rs:858`). Needs the user to run Snipdeck as administrator, which nothing suggests. |
| A2-16 | **confirmed in part**, low stands (near info) | Confirmed: `clipboard_history.rs:82-95` takes every text entry, with none of live Recent's checks (`recent.rs` `Skipped::{ExcludedFormat, ExcludedApp, UnknownSource, Sensitive}`; `clipboard_watch.rs:135-155` password page). Refuted parts: (1) "no size cap": `importers/history.rs:55-70` applies `max_items`, `TEXT_LIMIT` and the memory budget; (2) "no secret-looking check, unlike live Recent": live Recent has none either (`looks_secret` is used only by `create_ctl.rs:249`, `grab_ctl.rs:176`, `explorer_save.rs:54`); (3) the example: a copy carrying `CanIncludeInClipboardHistory = 0` is kept out of the history by Windows itself, so it never reaches the import. What is left: copies from an app on the user's own Recent exclusion list, and copies from a browser password page that carry no marker. The import is started by the user and shows a preview first (`settings_binding.rs:2325-2337`). |
| A2-17 | **confirmed**, low stands | `single_instance.rs:321-325`: `existed` is read from `ERROR_ALREADY_EXISTS` and nothing else is asked of an existing object; `:334-356` `Objects::open` opens all six names that way; the section (`CreateFileMappingW`, `:225-234`) has no such check either. `:571-644` `hand_over` then writes the request (`mailbox.put(request)`, `:590`), calls `AllowSetForegroundWindow(pid)` with the pid read from the mailbox (`:601`) and waits on that process. A process of the same user gains nothing it could not read anyway; the case that crosses a boundary is a low-integrity or other-user process in the same session that made the names first and so receives file paths and Save payloads. Not checked: whether a low-integrity process can create these names in the session's object directory. |
| A2-18 | **confirmed**, severity **low to info** | `handover.rs:233-238`: a `\\server\share\file` path counts as absolute; `:248-261` `parse_file` has no UNC refusal, while the Save path refuses UNC twice (`cli.rs:182`, `handover.rs:277`). `main.rs:883-887` hands the path to the import preview, which opens it. Lowered because the realistic way in is the user double-clicking a `.snipdeck` on a share in Explorer, which has already signed in to that server; refusing UNC outright would also stop opening a backup kept on a NAS. A confirmation naming the server is the proportionate fix. |

## 4. Sound

- **Memory is flat.** Seed, export, import and preview of the 452 MiB library peak at 36 to
  39 MiB: blobs and archive entries are streamed, nothing is held whole.
- **Open is instant** on the current schema (under 1 ms), whatever the library size.
- **Reads scale linearly**: 10k items with their tags in 20 to 26 ms, inside the 50 ms Panel
  budget with the 2,000-tag, 200-list seed (PERF.md measured 200 tags and 50 lists).
- **Import without triggers is linear**: 0.37 / 1.5 / 3.2 s for 1k / 5k / 10k. Duplicate
  detection in a restore over itself is cheap (0.42 s for 10k).
- **Export and backup run on the worker** (`archive_job.rs:249-304`); 4.1 s for the full
  library never blocks the window. The archive is a tenth of the data folder.
- **Rare-term search is fast** (0.3 ms): the trigram index does its job when the term selects.
- **A2's unread files** (delegated reader, sample lead checked): `MemoryKeyProvider` is test-only
  (`provider.rs`, `cfg(any(test, feature = "testing"))`); `codec.rs` maps SQL columns and turns
  bad lengths into `Corrupt`, no panics (`:51-53`, `:65-67`, `:122-125`); the password field is
  cleared before every answer and on close (`unlock_binding.rs:252`, `:368`, `:378`); Hello job
  `Debug` hides keys and a panic drops the key (`hello_job.rs:52-56`, `:333-342`); the doctor
  report holds counts, dates and error strings only; log lines are flattened and cut at 400
  characters (`log.rs:50-58`); crash reports drop run-time panic text except listed std
  prefixes (`crash.rs:243-276`); the CLI takes a file or URL only as the single argument and
  refuses UNC for saves (`cli.rs:127`, `:157`, `:182`); the MSIX manifest asks only
  `runFullTrust` and registers a per-user surrogate COM server with no elevation
  (`AppxManifest.xml:104-107`, `:124`).
- **Sensitive items**: Duplicate refuses a sensitive item while locked
  (`main_ctl/items.rs:181-182`, lead checked) and copies the flag, so the copy is encrypted by
  `insert_item`; tag merge touches tag links only (`tags.rs:183-194`). No plaintext copy, index
  entry or undo snapshot of the content was found.

## Not finished

- The app probes ran with one core busy and `snipdeck-ui` unoptimised; whether A3-3's probe failures are a regression was not bisected.
- Nothing was run on Windows. Start-up to first frame, the migration, the backup and the undo
  history's memory were not measured (see the table).
- A2-17: whether a low-integrity process can pre-create the instance names was not checked.
- The delegated reader did not trace every `warn!` / `trace!` call site (a grep only), the
  inside of `fts::index`, or `DataKey`'s `Drop`.
- Leads not timed: `keep_items` (`history_ctl.rs:136`, `:224`) reads every item of the list to
  keep one new item for Redo; `plan.rs:499-507` walks every board and list for each restored
  list.
