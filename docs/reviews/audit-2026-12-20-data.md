# Data layer audit, 2026-12-20 (worker A1)

Scope: `snipdeck-store`, `snipdeck-portable`, `snipdeck-core` (model, undo, ids) and the app code
that calls them for save, load, backup, import, export and migration. Audit only: no product code
was changed.

How the evidence was gathered: every finding was traced in the code at the lines given. **No
finding was reproduced by a running test**, and nothing was measured; the performance findings are
complexity arguments. Findings marked (agent) were found by a delegated reader and the cited lines
were then checked by the lead, except where a row says "not re-checked". Windows-only behaviour is
unverified.

Lenses: **DL** data loss and corruption, **MIG** migrations, **IO** import/export round trip,
**BK** backup/restore, **UNDO**, **SET** settings tolerance, **SEC** security, **PERF**, **COPY**
error text shown to users.

## 1. Coverage

"-" means the lens does not apply to the file.

| File / module | Checked | Lenses checked | Not checked, and why |
|---|---|---|---|
| store `store.rs` (open, set-aside, integrity, blob GC) | yes, 145-385, 496-735 | DL MIG SEC | rest of file (plain accessors): time |
| store `migrations.rs` | yes, 165-380 | DL MIG | tests section only skimmed |
| store `schema.rs` (V2-V18) | yes, 154-345 | MIG | V1 DDL not read line by line |
| store `blobs.rs` | yes, 470-619 | DL SEC | read path and stats: time |
| store `rank.rs` | yes, 1-110 | DL | - |
| store `tags.rs` | partly, 24-58 (`name_key`, `rekey`) | MIG | CRUD: time |
| store `items.rs` | partly, 212, 588-608 | DL UNDO | rest: time |
| store `aside.rs` | outline; protocol read through `store.rs` callers | DL | body: time |
| store `trash.rs`, `batch.rs`, `recent.rs` | no | | time |
| store `crypto/*`, `keys.rs`, `codec.rs` | no | | time; **SEC of the encryption itself is unaudited** |
| store `fts.rs`, `groups.rs`, `boards.rs`, `triggers.rs`, `repo.rs`, `error.rs` | no | | time |
| portable `backup.rs` | yes, 225-569 | DL BK | - |
| portable `export.rs` | partly, 86, 118-161 | DL IO | item gathering: time |
| portable `archive.rs` | reader/writer checks by outline and grep (names, entry count, totals, ratio, file type) | SEC | not read line by line |
| portable `limits.rs` | constants | SEC PERF | - |
| portable `dto.rs` | fields compared with the core model | IO | serde attributes not read |
| portable `decoded.rs` | yes, 45-100, 190-404 | IO PERF | - |
| portable `plan.rs` | yes, 453-568 (`write`) | IO PERF DL | plan building: time |
| portable `import.rs` | outline only | | time |
| portable `folder.rs` (folder risks) | yes, whole | DL COPY | Windows paths unverified |
| portable `check.rs`, `report.rs`, `error.rs` | no | | time |
| portable `importers.rs` (`decode_text`) | yes (agent) | IO SEC | - |
| portable importers `ditto`, `copyq`, `csvtable`, `phraseexpress`, `beeftext`, `expander`, `history`, `folder` | yes (agent) | SEC PERF IO COPY | copyq visitor 264-540 skimmed; folder reparse-point code not read |
| portable importers `espanso` | partly (agent) | SEC | template mapping 556-700 not read |
| portable importers `textexpander` | partly (agent) | IO | most of `convert` not read |
| core `ids.rs`, `item.rs`, `name.rs`, `tag.rs`, `sort.rs`, `search*` | yes (agent) | DL SEC | - |
| core `content.rs`, `format.rs`, `group.rs`, `list.rs`, `board.rs`, `key.rs`, `usage.rs`, `placement.rs`, `view_filter.rs`, `error.rs` | no | | time |
| core `template*`, `trigger.rs`, `text_tools.rs`, `card_title.rs` | no | | outside the data-layer focus |
| app `maintenance.rs` | yes, 60-121, 200-350, 405-704 | BK DL COPY | - |
| app `controller/archive_ctl.rs` | partly, 246-279 | BK | rest: time |
| app `controller/settings_ctl.rs` | partly, 262-278, 405-619 (restore, rebuild, wipe list) | BK DL | rest: time |
| app `archive_job.rs` | yes, 196-385 | BK IO | - |
| app `paths.rs` | yes, 143-171, 195-245 | SET DL | - |
| app `main.rs` (startup, `open_library`) | partly, 325-342, 1366-1443 | DL COPY | - |
| app `settings.rs`, `settings_store.rs` | yes (agent); 1569 and `paths.rs` 162-166 re-checked | SET | `settings_store.rs` 51-64 not re-checked |
| app `history.rs`, `controller/history_ctl.rs` | yes (agent); 318-362 re-checked | UNDO | bulk-action and import step recording not read |
| app `editor_ctl/save.rs` | partly (agent) | UNDO | saver internals not read |
| app `drafts.rs`, `index_cache.rs`, `controller/lock_ctl.rs` (beyond header) | no | | time |

Lens gaps overall: concurrent instances were checked only as far as the folder lock and the
second-launch path; crash-mid-write was read, never injected; 10k-item performance was never run.

## 2. Findings

| Id | Sev | Lens | Where | What fails | Scenario | Suggested fix | Effort |
|---|---|---|---|---|---|---|---|
| A1-1 | high | BK | `snipdeck-app/src/controller/archive_ctl.rs:254-261`; `maintenance.rs:324-327` | With a master password the daily backup is deferred while the library is locked, and the deferral is silent (`Cause::Locked` makes no toast). | A user sets a master password, uses only non-sensitive snippets, and so never unlocks. No automatic backup is written for months and nothing says so. The disk fails; the newest backup predates the password. | Back up while locked (the stored ciphertext needs no key), or warn once the newest backup is older than N days. | M |
| A1-2 | medium | COPY MIG | `snipdeck-app/src/main.rs:1423-1428`; `ui/toast_texts.slint:274`; `paths.rs:205-207` vs `store.rs:218-223` | An open error that is not "damaged" (failed migration, I/O) is shown as raw English store text and the app exits. No route to Rebuild or to the `.pre-vN.bak` copy is offered. The `paths.rs` doc says a failed migration is set aside; `store.rs` says it is not. | An update's migration step fails (disk full during `VACUUM INTO`). Every later start shows the same untranslated error and quits; the user cannot reach Settings to restore a backup. | Give the startup failure dialog a "Restore from backup / open folder" action and a plain sentence per cause; correct the doc. **Fixed (F7): a start-up failure window (`open_failure.rs`, `startup_failure.slint`) gives one translated sentence per cause, with Open data folder and Quit; a failed migration and a failed read also offer Restore from backup (the library is set aside with `Store::open_setting_aside`, a fresh one opens, the notice points at Settings > Restore). The `paths.rs` doc was the wrong one and now matches `store.rs`. Windows: unverified.** | M |
| A1-3 | medium | SEC PERF | `snipdeck-portable/src/importers/beeftext.rs:47,59`; `limits.rs:46` | The whole file (cap 256 MiB) is parsed into a `serde_json::Value` tree before `max_items` applies. (agent) | A 256 MiB file `[0,0,0,...]` is chosen for import: about 128 M `Value`s, several GiB, and the process is killed with unsaved editor state. | Stream with a visitor as `copyq.rs` does, or cap Beeftext files at about 32 MiB. **Fixed (F2):** the Beeftext importer now streams the combos and groups with a serde visitor, keeps only the fields it uses, and keeps nothing past `max_items` snips or four times that many elements looked at (the rest of the file is walked, not stored, so later groups are still read and a broken tail is still refused). | S-M |
| A1-4 | medium | PERF | `snipdeck-portable/src/decoded.rs:347-376`; `plan.rs:498-508, 543-544` | Preview scans and re-sorts the full trigger list per item; `write` reloads all triggers per item with a trigger and all boards and lists per list, inside the one import transaction. Quadratic in triggers. | An Espanso or CSV import with 10k-100k abbreviations (`max_items` is 100,000): the preview and then the write stall the UI for minutes. Not measured. | Exact match by `HashSet`, prefix overlap by a `BTreeSet` range; load triggers, boards and lists once per write. **Fixed (F2): preview and write use `TriggerIndex`; boards, lists and codes are read once per import (`plan.rs` `Existing`, `TriggerBook`).** | M |
| A1-5 | medium | IO | `snipdeck-portable/src/importers.rs:95-137` | Text that is neither UTF-8 nor BOM-marked UTF-16 is decoded lossily: each byte >= 0x80 becomes U+FFFD. (agent) | A PhraseExpress or TextExpander CSV saved by Excel as "CSV (comma delimited)" is Windows-1252. "café" is imported as "caf�" in every snippet; the warning says only "not valid UTF-8". | When UTF-8 fails and there are no NULs, decode as Windows-1252 and say so in the warning. | S-M |
| A1-6 | medium, **fixed** (unknown top-level fields and a newer version number are kept on save) | SET | `snipdeck-app/src/settings.rs:1569` | `sanitize` sets `version = VERSION` with no check for a newer file; unknown fields are dropped on the next save. (agent) | The user runs a newer build, then an older one (portable copy on two PCs, or a rollback). The older build rewrites `settings.json`, and the newer build's settings are gone without notice. | Keep unknown fields (`#[serde(flatten)]` map), or refuse to save over a newer version and say so. | S-M |
| A1-7 | medium, **fixed** (the editor records the left spot and group with the edit; `editor_ctl/save.rs`) | UNDO | `snipdeck-store/src/items.rs:595-604`; `history_ctl.rs:339-355` | Undo of an edit replays the old snapshot through `update_item`; a changed list places the item `Placement::Last` and clears `group_id`. | The user moves an item from the middle of a grouped list to another list in the editor, then presses Undo. The item returns to the end of the old list, outside its group. Redo then Undo does not repair it. | Record rank and group in the `Update` snapshot and restore them, as `Change::Move` does. | M |
| A1-8 | medium | BK | `snipdeck-portable/src/export.rs:86` | Backups and exports hold live records only; the Trash is not in them. Whether the Rebuild and Restore screens say so was not checked. | The library is damaged and rebuilt from yesterday's backup. Items deleted two days ago, still inside the Trash retention period, cannot be recovered. | Include trashed records in backup archives (flagged), or state the limit on the Rebuild screen. | M |
| A1-9 | low | UNDO | `snipdeck-app/src/controller/history_ctl.rs:343-353`; `maintenance.rs:53` | When the formats an edit dropped are no longer stored (blob GC grace is 1 hour), Undo falls back to plain text and still reports success. (agent) | "Remove formatting" on a rich snippet; Undo 90 minutes later. The toast says undone; the HTML and image formats are not back. | Hold blobs referenced by history steps, or report "restored as plain text". **Corrected 2026-12-22:** the 1 h grace covers only `gc_blobs`; the save deletes the replaced files at commit. The notice shipped; the loss is still open. | S-M |
| A1-10 | low | SET | `snipdeck-app/src/paths.rs:162-166`; `settings.rs:1365-1380` | An unparsable `settings.json` resets everything but the no-paste lists, and is renamed onto the single `settings.json.bad`, replacing an earlier one. (agent, rename re-checked) | A half-synced file breaks settings twice in a week; the second set-aside destroys the first, which was the only good copy of hotkeys and options. | Salvage field by field; name the set-aside file with a timestamp and keep a few. | S |
| A1-11 | low | IO | `snipdeck-portable/src/importers/csvtable.rs:49-70` | `in_quotes` is not checked at end of input. (agent) | A cell `"Hello,world` with no closing quote: every later row becomes part of one snippet, with no warning. | Warn or fail on an unterminated quote, naming the line. | S |
| A1-12 | low | IO | `snipdeck-portable/src/importers/` (`decode_csv`) | An unrecognised header row falls back to positional columns and is imported as a snippet. (agent, not re-checked) | A German export with header "Inhalt": one junk snippet titled by the header. | Detect a likely header and ask, or list it in the preview as skipped. | S |
| A1-13 | low | IO COPY | `snipdeck-portable/src/importers/ditto.rs:210` and `read_clips` / `read_groups` | Every open error maps to `NotDitto`; rows with a non-integer id are skipped uncounted; a NULL date becomes 1970; lossy text gets no warning. (agent, line 210 re-checked) | Ditto is running and holds the file: the message says "is not a Ditto database". | Map busy and permission errors to their own text; count skips; fall back to "now" for dates. | S |
| A1-14 | low | DL | `snipdeck-portable/src/folder.rs` | `folder_risks` does not recognise a mapped network drive letter or Google Drive for desktop (`G:\My Drive`), though its doc says mapped paths are covered. Windows behaviour unverified. | The library is moved to `Z:\Snipdeck` on a NAS; no sync or network warning appears; SQLite WAL on SMB can corrupt. | Use `GetDriveTypeW` on Windows; add the Google Drive pattern. | S |
| A1-15 | low | DL | `snipdeck-store/src/migrations.rs:275, 322`; `settings_ctl.rs:272` | `.pre-vN.bak` copies are deleted only by a library wipe. | A 2 GiB library that crosses several schema versions keeps a full copy per upgrade run for ever. | Remove a `.pre-vN.bak` after N days or after the next good daily backup. | S |
| A1-16 | low | UNDO | `snipdeck-app/src/controller/history_ctl.rs:453-455` vs `snipdeck-store/src/tags.rs:24-30` | Undo of a tag delete matches names by `to_lowercase`, the store by `name_key`. (agent, not re-checked) | Tags "Straße" and "STRASSE": undo of the delete fails or attaches the wrong tag. | Use `name_key` in both places. | S |
| A1-17 | low | DL | `snipdeck-store/src/items.rs:212`; `snipdeck-core/src/name.rs:16-29` | The 200-character title limit is enforced in the editor and the importer, not in the store; `Name::new` accepts names made only of invisible characters. (agent, not re-checked) | A future caller or a hand-edited archive path stores a 1 MB title; a board named U+200B looks nameless. | Enforce both in `check_item` and `Name::new`. | S |
| A1-18 | low | IO | `snipdeck-portable/src/importers/expander.rs` (~283); `importers/folder.rs` | After 1000 groups the rest fold into the default list with no note; one file over the remaining byte budget stops the folder import and drops later smaller files under one generic warning. (agent, not re-checked) | A 1200-folder TextExpander export loses 200 folder names silently. | Note each in the import report. | S |

Counts: 1 high, 7 medium, 10 low.

## 3. Checked and found sound

- Folder lock (`snipdeck.lock`): a second launch stops before touching any file.
- Open path: damaged-file set-aside and recovery markers; refusal of an empty database over a
  known library; `SchemaTooNew` refusal for a newer file.
- Migrations: each step in its own immediate transaction, `VACUUM INTO` copy before the run,
  scrubs, tag re-key on clashes, table rebuilds in V13 and V18.
- Blob store: temp file created new, `sync_all`, rename; GC grace, pending and hold sets.
- Rank renumbering.
- Export: `.part` file, `sync_all`, rename.
- Backup: read-back check, the shrink guard before pruning, retention tiers, other libraries'
  files left alone, symlinks not followed, future-dated files not ranked.
- Restore: nothing removed, duplicates matched by origin id or content, one transaction.
- Rebuild: key record check, history and index reset.
- Maintenance state file: atomic write, tolerant load, Trash purge held after a clock jump.
- Archive reader: entry names (no `..`, absolute paths or backslashes), entry count checked
  against the end record, total size and compression ratio caps, regular files only.
- Importers (agent): Ditto opened read-only with defensive flags and schema check; Espanso YAML
  budget and no followed includes; CopyQ streamed with caps; folder import opens without following
  links and bounds every read.
- Core (agent): UUIDv7 ids, tag uniqueness by `name_key`, total sort orders, query parser caps and
  FTS quoting, undo pruning on purge, settings atomic write.
