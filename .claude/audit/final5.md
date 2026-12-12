# Fable deep audit 5 (merged, final before the merge to main)

Audited a `git archive` snapshot of `origin/claude/compassionate-pascal-pod8ux` at dfa50fd765ffc865419a5b2cc213e091e64753d9
(75 first-parent merges after audit 4's c7e8365d; 703 files changed, +39,341 / -9,320). Eleven areas, one auditor each; the
"recent" area took three passes (A: #181-#194, B: #123-#180, C: what A listed as unread). Each auditor re-checked its area's
`final4.md` findings, then audited fresh with a release-blocker focus (data loss, crashes, broken flows, i18n, accessibility,
first run, packaging, security and privacy of Sensitive items). At most three auditors ran at once.

No cargo was run; nothing was compiled, tested or seen in a running app. Scripts run (read-only): `scripts/i18n.py check
--strict` (exit 0), `scripts/symbols.py --check` (ok), `scripts/checks.sh` (passes), and Python reads of the six `.po` files
(2023 entries each, none empty or fuzzy, placeholders match, plural counts right). Every UI claim is from reading Slint and
Rust; every Windows-only claim is unverified on Windows. No candidate high survived its auditor's second look (two were
raised: platform 1 and tools 1, both kept at medium). The coordinator re-read the code for recent 1, main 1, panel 1 and
perf 1: all four hold as written.

Detail for each line (scenario, evidence, why tests miss it, fix, dropped candidates, earlier-finding status table) is in the
area file named in brackets: `recent5.md`, `recent5b.md`, `recent5c.md`, `data5.md`, `platform5.md`, `library5.md`,
`main5.md`, `panel5.md`, `ux5.md`, `bindings5.md`, `extras5.md`, `tools5.md`, `perf5.md`. The number after the area is the
finding's number in that file. "(earlier)" marks a finding carried over from audit 4. Effort: S, M or L.

Checked against work in flight: open PR #195 (diff read by the recent, platform, bindings and extras auditors). Nothing below
is covered by it, except where a line says so. Not reported, as accepted by the owner: dropdowns and menus clipped at the
window edge on Linux, H5 reader focus on list rows, no menu/menu-item AccessibleRole, and decisions in `.claude/now.md`.

## Counts

| Severity | New | Earlier, still open | Total |
|---|---|---|---|
| critical | 0 | 0 | 0 |
| high | 0 | 0 | 0 |
| medium | 21 | 6 | 27 |
| low | 40 | 27 | 67 |
| info | 10 | 12 | 22 |

Counts are after merging duplicates (13 merged: the same root cause found by two or three auditors; the merged ids are named
on each line). New mediums per area: recent 5 (three passes), data 1, platform 3, library 0, main 3, panel 2, ux 2,
bindings 0, extras 3, tools 0, perf 2.

Earlier findings (audit 4: 2 high, 21 medium): **both highs fixed** (H1 backups restore into a new install, H2 Find's second
Enter). Mediums: 13 fixed (M1-M5, M7, M8, M10, M11, M13, M15, M16, M17; M15 and M17 unverified on Windows), 2 fixed with a
low rest (M6, M12), 6 still open or partly (M9, M14, M18, M19, M20, M21). No finding regressed.

## High

None.

## Medium

New: data and Sensitive items
- **M1. Explorer "Save to Snipdeck" never opens the library key** [recent 1, library 4] `crates/snipdeck-app/src/controller/create_ctl.rs:322-372`, `crates/snipdeck-store/src/items.rs:523-527`. (a) With no key ring yet (fresh install, Recent off) a secret-looking file is flagged Sensitive but stored in plain text. (b) On a locked master-password library a mixed selection fails part-way: files already inserted stay with no Undo step, no count and no refresh. Fix: `ensure_key(true)` before the loop when any file `looks_secret` (as `quick_add`, `use_ctl.rs:686`); skip and count secrets when it fails; on an error `break` and always end in `finish_create`; better, make `insert_item` refuse any sensitive insert without a key. Tests: secret file with no ring ends encrypted; mixed batch on a locked library. **S**. Unverified on Windows.
- **M2. Trash "Delete for good" on a board (or list) plus one of its items trashed earlier deletes nothing** [main 1] `controller/main_ctl/items.rs:331-345`, `crates/snipdeck-store/src/trash.rs:97, 197-208`. The parent is purged first, the child's purge then answers not-found and the batch rolls back. Fix: sort entries items, lists, boards in `purge_entries` (or skip an entry already gone with its parent); controller test for item + board and item + list. **S**.
- **M3. Restoring one item that sits in a trashed board or list brings the whole board back; the toast says one item and Undo re-trashes only the item** [main 2, library 1] `controller/main_ctl/items.rs:262-309`, `controller/history_ctl.rs:324-331`, `store/src/trash.rs:286-330`. Fix: record everything `restore_reporting` revived in the `Change::Restore` step (item, list, board order) and undo all of it; name the revived board or list in the toast (new message, six catalogues). **M**.
- **M4. Restoring a backup with two or more boards into a newer library makes a restored board the home board, and Undo of that restore then fails every time and blocks all older Undo** [data 1, library 3, recent 6] `crates/snipdeck-portable/src/plan.rs:465`, `store/src/trash.rs:56-65`, `controller/main_ctl/boards.rs:121-127`, `controller/history_ctl.rs:466-479, 680-691`. Fix: in `plan.rs` `write`, clamp a new board's `created_at` to just after the current oldest live board (same in import); add `HomeBoard | LastBoard` to `permanent()` so a refused step is dropped; tests: restore into a fresh store in `restore_identity.rs`, and an app undo test. **S**.
- **M5. "Delete for good" on a board or list row in the Trash says "The selected item is deleted for good"** [recent-c 3, main 7] `crates/snipdeck-ui/ui/main_window.slint:1135, 1140, 1191-1193`. It removes the board with all lists and items, no Undo. Fix: pass the row's kind and the counts of lists and items to the confirm and word it per container, plural-aware, six catalogues. **S-M**.

New: paste, clipboard and capture
- **M6. A paste-stack item that is deleted, trashed, erased or un-added blocks the stack for good** [recent 2, library 2] `controller/use_ctl.rs:851-854, 894-943`, `crates/snipdeck-app/src/paste_next.rs:46-76`, `controller/settings_ctl.rs:984`. Every Paste next re-offers the dead item; the only way out is End stack. Fix: drop non-live ids from the stack in `library_changed()` (adjusting the queue position), skip a missing offered item in `paste_next`, call `end_stack()` in `erase_library`. Test: mark a, b, c; trash b; presses paste a, c, then Finished; same after Empty Trash and Erase. **S**.
- **M7. The capture hotkey sends Ctrl+C without knowing who has the keyboard, and ignores exclusion marks** [recent-c 1, platform 5] `controller/use_ctl.rs:503-559`, `crates/snipdeck-app/src/selection.rs:55-93`, `controller.rs:1176-1179`. (A) With a Snipdeck window in front the Ctrl+C goes to Snipdeck itself. (B) `quick_capture` does not refresh the Target as `paste_next`/`open_picker` do. (C) The answer is read with `read_text()`, so a password manager's exclusion mark is ignored and the text is saved plain; `looks_secret` is never applied. Fix: `on_target_changed()` first; add `TargetSource::own_foreground()` and skip the copy when true; read with `read_rich()` and drop an excluded answer; set Sensitive from `looks_secret` behind `ensure_key`. **S-M**. Unverified on Windows.
- **M8. The capture hotkey sleeps on the UI thread: 400 ms whenever nothing is selected, about 1.8 s worst case** [perf 2] `selection.rs:55-93`, `crates/snipdeck-platform/src/pipeline.rs:368-380`, callers `use_ctl.rs:504-513, 1128-1145`. Fix: make the capture a polled state on the paste timer chain (`PendingCapture` + `capture_tick`), no sleep; do with M7. **M**. Estimate from code.
- **M9. After any paste or selection capture, the restore stamps Snipdeck's privacy markers on the user's own clipboard; save-from-clipboard then refuses it as excluded ("Nothing to capture")** [platform 1] `crates/snipdeck-platform/src/windows/clipboard.rs:1203-1219, 1249-1252`, `controller/use_ctl.rs:521-526, 577-581`. Fix: the ledger records whether the restored snapshot was itself excluded; `read_rich_job` ignores markers on our own restore of a non-excluded snapshot; model it in the fake and test. **S-M**. Unverified on Windows.
- **M10. Undo of an expansion, the capture hotkey, and symbol / Styles / Recent / colour pastes start a clipboard sequence over a waiting paste: the user's earlier clipboard is lost and the pasted item (Sensitive included) stays on it** [platform 2, panel 4] `controller/trigger_ctl.rs:408-457`, `use_ctl.rs:503-512, 541-559`, `controller/symbol_ctl.rs:190-199`, `controller/recent_ctl.rs:292`. The window is 500 ms after every paste since #181. Fix: one rule: every clipboard-writing entry point calls `drain_paste()`/`begin_use` first; tests that keep the tail pending for each entry. **S**.
- **M11. "Save to Snipdeck" on a UNC, WSL or over-long path shows the start-up failure box with the full CLI usage, once per file (up to 15); the Store build silently does nothing** [platform 3] `crates/snipdeck-app/src/main.rs:138-146`, `cli.rs:158-186`, `handover.rs:268-276`, `crates/snipdeck-shell/src/command.rs:125-126`. Fix: a refused Explorer save becomes an empty or partial `Request::Save` with `left_out`, so the running instance toasts `FilesNotAdded`; never a message box. **S**. Unverified on Windows.
- **M12. Every paste redraws every window about 50 times** [perf 1] `crates/snipdeck-app/src/binding.rs:173-196`. `paste_tick_after` calls `redraw_all()` on each 10 ms tick of the 500 ms restore window; each redraw rebuilds Main (earlier M19) and the Panel even when hidden. Fix: redraw only when `paste_timer_next()` returns false; same for the screenshot poll (`binding.rs:1024-1038`); test counting `rows_built()` across the ticks. **S**.

New: Panel, Main, hints
- **M13. The stack bar's "Paste next" button hides the Panel after every paste on a new install** [panel 1] `binding.rs:1236-1239`, `controller/dock_ctl.rs:432-437`, `settings.rs:1278`. The hotkey path does not hide. Fix: a `stack_next_clicked()` that returns `after_use` only when the stack is empty afterwards; test with `new_install()` settings and three clicks. **S**.
- **M14. The stack bar's second row (Back / Paste next / Restart) is cut off at large text or in French** [panel 2] `crates/snipdeck-ui/ui/panel.slint:3254-3294`. By token arithmetic about 380 px in English at 225 % and about 295 / 400 / 560 px in French at 100 / 150 / 225 % against a 284 px floor. Needs a measurement in the running app. Fix: buttons share the width with elide, or Back and Restart become icon buttons when the row does not fit; UI test at 2.25 at `floor-width` and with `fr`. **M**.
- **M15. The Panel's `?` shortcut sheet accepts every key: it cannot be scrolled or closed with its button by keyboard, and stays open across a Panel hide** [recent-c 2] `panel.slint:1416-1422, 4001-4040`. Fix: arrows and Page keys move the `FormScroll` viewport, Tab/Enter/Space pass through so Close is reachable, clear `shortcuts-open` on hide. **S**.
- **M16. The Detail pane's new Tab stop draws no focus indicator (WCAG 2.4.7)** [main 3] `crates/snipdeck-ui/ui/components/detail-pane.slint:127-166`, `main_window.slint:3628-3635`. Fix: draw the standard ring while the scope has keyboard focus, as the splitters do; UI test. **S**.
- **M17. The Boards hint shows only while the board menu is open, is recorded as seen at once and is removed when the menu closes; its close button sits behind the menu's scrim** [ux 1] `controller/hint_ctl.rs:77-79, 91-93, 110-112`, `hints.rs:98-104`, `panel.slint:2495, 3575-3588`. Fix: `Hint::sticky()` (true for Boards), skip the "surface left" removal for a sticky hint; test in `controller/tests/hints.rs`. **S**.
- **M18. German mixes "du" (about 124 strings) with "Sie" (12); French mixes "vous" (about 157) with "tu" (3, one in the Welcome tour)** [ux 2, panel 7] `crates/snipdeck-ui/lang/de/…/snipdeck-ui.po`, `lang/fr/…`. Fix: retranslate the 15 strings (listed in `ux5.md`), add a per-locale register rule to `style_problems` in `scripts/i18n.py` driven by `scripts/glossary.json`, samples in `scripts/test_i18n.py`. **S**.

New: packaging
- **M19. Setup creates empty `*\shell\Snipdeck.SaveFile` / `Snipdeck.SavePath` keys: dead raw-named entries in every file's menu** [extras 1] `packaging/inno/snipdeck.iss:149-155`. `ValueType: none` without `dontcreatekey`. Seen after an upgrade when the user turned the menu off, and after a silent install with no app start. Fix: `Flags: dontcreatekey uninsdeletekey` on every leftover-only line; `installer_check.py` requires the flag for every `registry_leftovers` key (plus test); smoke test asserts the key is absent after a silent install. **S**. Unverified on Windows.
- **M20. `snipdeck_shell.dll` is linked for the first time in the Release run and nothing ever loads it; a link failure blocks Setup and the zip too** [extras 2] `.github/workflows/release.yml:293, 296-308`, `release-build.yml:43`, `ci.yml:117`. Fix: build `-p snipdeck-shell` in `release-build.yml` on every main push; add a LoadLibrary/GetProcAddress (or dumpbin) step for `DllGetClassObject` and `DllCanUnloadNow`; unpack the MSIX and assert its three files. **S-M**. Owner-only: agents may not edit workflows.
- **M21. The MSIX step runs no `makepri` although the docs say the icons need `resources.pri`; the "By hand" recipe builds and stages no shell DLL, so the sideload package for playtest step 41 lacks the DLL its manifest declares** [extras 3] `release.yml:385-414`, `docs/packaging.md:194-205, 227-235`, `packaging/msix/README.md:59-70`. Fix: add `makepri createconfig/new` to the MSIX step; add the DLL to the by-hand recipe and the msix README; `test_msix_manifest.py` asserts both. **S**. Owner-only for the workflow part.

Earlier, still open
- **M22. `{clipboard:2}` and the Windows-history import wait on WinRT on the UI thread with no time limit (M9)** [platform] `crates/snipdeck-app/src/host.rs:155-169`, `crates/snipdeck-platform/src/windows/clipboard_history.rs:36,62`. Fix: run on a worker with a 1-2 s limit, as `package.rs::on_worker_for` does. **S**. Unverified on Windows.
- **M23. Styles and Formatted rows still rewrite characters the user typed (M14, partly)** [tools 1] `crates/snipdeck-symbols/src/fancy.rs:181-203, 229-234`, `crates/snipdeck-app/src/styles_editor.rs:75-77`. `２０２４年，東京！` with "Format: bold" pastes as `2024年,東京!`; `ℝ`, `①`, IPA letters fold to ASCII. Fix: narrow the automatic fold to U+1D400-1D7FF and delete the `fullwidth_letters` switch, keeping the full map for the Plain row only (**S**); or track the ranges the editor styled (**M**). Tests: `unstyle` leaves `２０２４年，東京！`, `x ∈ ℝ`, `①`, `ɪ` unchanged.
- **M24. Most character, kaomoji and icon names are English in every language: 512 of 3,817 named (M18)** [tools] `crates/snipdeck-symbols/data/names-*.tsv.z`. **L**.
- **M25. Main rebuilds every row and key list several times per sync (M19); now multiplied by M12** [perf] `controller/main_ctl.rs:327-427`, `main_window.rs:1497`. **L**.
- **M26. Settings is one unvirtualised page under the software renderer (M20)** [perf] `ui/settings.slint:741`, `main.rs:1446`. **M**.
- **M27. Short-query LIKE scan per keystroke (M21, partly: Main waits 120 ms, the Panel still scans on every key)** [perf] `binding.rs:1192`, `crates/snipdeck-store/src/fts.rs:59-72`. Fix: the same debounce for the Panel, flushed before any act (see the Main search low). **S**.

## Low

Data
- Rebuild from backup can pick another library's backup in a shared folder; the confirm does not say so [data 2] `help_binding.rs:751`, `portable/src/backup.rs:388-393`. S
- "N of them are also in the Trash" misses items inside a trashed list or board [data 3] `portable/src/decoded.rs:91-105`, `store/src/trash.rs:29-41`. S
- (earlier) An unreadable `library.id` is replaced by a new id [data 5] `store/src/store.rs:449-466`
- (earlier) No warning at the attachment-bytes or `items.json` backup limits [data 8] `doctor.rs:462-471`
- (earlier) Missing-database check looks only at `<data>/backups` [data 9] `store.rs:150-171`

Explorer menu
- A save that cold-starts Snipdeck opens the Panel, against the decision [recent 3] `main.rs:388-392, 689-693`. S
- Portable, `--demo` and `--data-dir` runs write the HKCU verbs; a deleted portable copy leaves dead entries; two copies rewrite each other [recent 4, platform 10] `platform.rs:709-745`, `main.rs:392-395`. S
- N files from the classic menu give N serial saves, toasts and undo steps; a cold start over 5 s ends in "did not answer" boxes [platform 7] `single_instance.rs:569-613`. M
- `DllCanUnloadNow` always answers `S_FALSE` [platform 8] `snipdeck-shell/src/server.rs:83-87`. S
- The handler reads every selected file's name before keeping 21 [platform 9] `snipdeck-shell/src/command.rs:55-72`. S
- Explorer save reads files on the UI thread: a cloud placeholder or dead drive freezes every window [platform 11] `explorer_save.rs:73-85`. M
- The Explorer switch stays on when the registry write fails (still so with PR #195) [bindings 4] `settings_binding.rs:2734-2740`. S

Capture and clipboard
- A Target slower than 400 ms: the old clipboard is saved as the item, the late copy lands in Recent [platform 4] `selection.rs:26-28, 77-92`. Do with M7/M8
- A capture whose `restore_forced` finds the clipboard busy leaves the probe or the selection on it, no retry [platform 6] `selection.rs:87-91`. S
- A second paste inside the 500 ms window sleeps on the UI thread in `drain_paste` [perf 4] `use_ctl.rs:1013-1030`. M
- (earlier) A copy made during a restore never reaches Recent [platform4 3] `windows/clipboard.rs:1373-1391`
- (earlier) `held_after_release` waits up to 1 s on the calling thread [recent 13] `pipeline.rs:368-380`

Main
- Manage boards: the reason the home board cannot be deleted never shows; it is passed as `tooltip`, not `disabled-reason` [main 5] `board_manager.slint:85-90, 348-352`. S
- The delete-board confirm does not say how many lists and items go, nor that the Trash removes them after the retention period [recent 5, recent-c 5] `board_manager.slint:384-385`. S
- Main search: Enter within the 120 ms debounce uses the previous query's first hit [recent-b 1] `main_binding.rs:1121-1145`; a sync inside the debounce wipes the typed CJK character [main 8, perf 3] `main_binding.rs:2178-2180`. Fix both: flush the waiting query before any act and before a redraw writes the field. S
- Dismissing a hint by keyboard leaves focus on a destroyed button; the documented Esc is not implemented [main 9, ux 4] `components/hint-bar.slint:46-55`, `main_window.slint:2537-2541`. S
- One-time hints are burned or blocked by a Main window nobody sees [recent-c 4] `main_binding.rs:462-470`, `hints.rs:98-112`. S
- (earlier, rest of M12) Manage lists / boards cursor row has no mark in a contrast theme [main 4] `list_manager.slint:193`, `board_manager.slint:213`
- (earlier, rest of M11) Recent Page Down/Up step about two screens [main 6] `main_window.slint:2690-2691`
- (earlier, partly) High contrast: an active, hovered `ToolbarButton` loses its label [ux 1 of audit 4] `main_window.slint:157`

Panel
- The stack bar says "next:" with nothing after it for an untitled item [panel 3, recent 7] `use_ctl.rs:806-811`. S
- Paste next pressed while a stack template's form is open rebuilds the form empty [panel 5] `use_ctl.rs:894-931`. S
- "Set a Paste next shortcut…" is a 16 px pointer-only target, not a Tab stop [panel 6] `panel.slint:3219-3241`. S
- The Panel builds its rows twice per redraw until all six hints are seen [perf 6] `controller/hint_ctl.rs:97-115`. S
- (earlier) Collapsed dock tab is 6 px thick (PANEL-30) `frame.rs:16`

Settings and bindings
- The opt-in diagnostic log writes the Main search text verbatim [bindings 3] `main_binding.rs:1128`. Fix: log the length; source test. S
- Changing one shortcut drops the re-registration result for the others [bindings 5] `settings_binding.rs:659-672, 1776-1779`. S
- Range repairs for six fields live only in the fallback reader, not in `sanitize`; `shortcut_tips_shown` unbounded [bindings 6] `settings.rs:1483-1528`. S
- The "Long" and "12-hour" date/time choices are English layouts in five locales [recent-c 6] `moment_format.rs:95-110`. M
- A Custom date pattern's result is never shown in Settings [recent-c 7]. S
- Deleting a backup runs the file delete on the UI thread [perf 8] `settings_binding.rs:2197-2204`. S
- (earlier, rest of M6) Reset stores but does not apply tray double-click and row density [bindings 1] `settings_binding.rs:1862-1887`
- (earlier, partly) A master password step that fails after Settings was closed shows nothing [bindings 2] `settings.slint:714-717`
- (earlier) Help is not counted as a toast-showing window `main.rs:665-677`
- (earlier, partly) After a live language change an open item editor and an on-screen toast keep the old language [bindings 7] `editor_binding.rs:576, 945-1048`

UX and copy
- Core nouns translated two ways within a locale (de tag, Picker, Panel; pt-BR tag; fr and zh-Hans paste stack; zh-Hans library) [ux 3]. Fix: glossary entries, rerun the check. S
- Segmented control outline is `border-default`, 1.67:1 light / 1.28:1 dark [ux 5] `components/form.slint:389-392`. S

Tools
- Palette "Export …" is a silent no-op with no file dialog (Linux/dev only) [recent-b 2] `binding.rs:631-635`. S
- Palette export shows the icon-saved toast; `file_stem` passes Windows device names, no length cap [recent-b 3] `controller/symbol_ctl.rs:471-475`, `colour/src/palette.rs:155-172`. S
- The Styles font is first fallback for every script [tools 2] `crates/snipdeck-ui/src/fonts.rs:57-82`. S, unverified on Windows
- Contrast ratios read `4.47` in every language while the de/fr legend says `4,5` [tools 3] `colour/src/contrast.rs:63-66`. S
- A translucent palette colour enters the contrast grid as a different opaque hex, no note [tools 4] `colour/src/palette_grid.rs:66-85`. S
- (earlier, partly) Styles editor rebuilds per selection-drag step, no length cap [recent 5] `symbols_binding.rs:179-195`
- (earlier) `paste_create` / `submit_fill` have no non-test caller [recent 17] `controller/create_ctl.rs:72`

Release and docs
- No PDB kept for the shell DLL [extras 4] `release.yml:415-421`. S
- Stale docs: README and site on Quick capture; no Explorer menu in README; `docs/privacy.md` omits the Explorer verb keys and `HKCU\Software\Snipdeck`; CHANGELOG lacks the date/time format setting; playtest has no steps for capture, paste stack, backups, date format [extras 5]. S
- `git ls-remote` failure reads as "tag does not exist" [extras 6] `release.yml:85-87`. S
- (earlier) No release rehearsal; an rc would become "latest" [extras4 2]
- (earlier) A portable library left in `app.old` is deleted by the next launcher update [extras4 3]
- (earlier) SEH filter allocates in a damaged process [extras 12] `windows/exception.rs:37-50`
- (earlier) Release toolchain floats on stable; smoke test is `--check-db` only (PLATFORM-36)
- (earlier) Launcher pinned-hash file has no entries until the first release (PLATFORM-39)

Perf
- Start-up asks the font collection for the fallbacks of about 160 scripts before the first window [perf 5] `ui/src/fonts.rs:57-82`. Unverified on Windows
- The #192 long-text timing test compares wall-clock times and can fail under load [perf 7] `long_text.rs:403-470`. S
- (earlier) Manage boards reads every item per sync [perf4 1]; Recent re-read and decrypted after any write [perf4 2]; weekly integrity check on the UI thread [perf4 3]; regex find re-scans the long text per keystroke [perf4 4]; thumbnails decoded from the full PNG on the UI thread, now also Trash pictures [perf 6]; copied picture decoded on the UI thread [perf 7]; library re-read at 100k items [perf 8, partly]

## Info

New: recent-b 4 (palette Copy all / Export take the whole list, not the filtered rows), recent-b 5 (contrast-grid text drawn in the
pair's own colours), recent-c 8 (locked-Panel lock mark announced as a button; hints and tips not re-armed by Reset), library 5
(a trigger code taken from a trashed item is not given back on undo), main 10 (Detail "Show all" keyed on title plus minute),
panel 7 (stack bar joins and plural), ux 6 (HintBar edge in high contrast; English `{field:Name}` in the Placeholders hint),
extras 7 (Store handler may not see the packaged app's `HKCU\Software\Snipdeck`; ARM64 by-hand recipe omits the DLL), tools 5
(`--3a7bd5-steelblue` export names), perf 9 (tooltip 2 Hz timer may run in a hidden window).
Earlier, still open: platform 6 (no ARM64), platform 7 (installer lacks zh-Hans), library 8 ("restored" count; see M3), main 11
(i18n joins, two more), panel 2, panel 11, ux 10 (`Radius.xs`), bindings 11 (backup rows fixed ISO, ignore the new date format),
extras 14, tools 10, perf 5 and perf 10 (retry timers for the life of the process).

## Release-blocker view

- No critical, no high. Nothing found loses stored data silently; the two worst data paths are M1 (a secret-looking file
  stored plain on a library with no key yet) and M2-M4 (Trash and restore of boards: wrong or failing, not lossy).
- Checked clean by reading: no migration since audit 4 (trashing boards uses `boards.deleted_at`); exports and backups carry
  live records only; backup delete by index; board trash, Undo and Restore bring a board back whole; the home-board rule is
  enforced in the store, the controller and both editors; Formatted rows' HTML and RTF escaping; all 13 style tables;
  snipdeck-shell unsafe (sound apart from what PR #195 covers); Explorer hand-over (path validation, 2 MiB cap, quoting);
  Setup's uninstall removes both verb keys; every callback and property in the Slint files has a Rust handler; all 83 Settings
  fields read back; first run cannot strand the user and the tour does not return; six catalogues complete; colour maths and
  every export format's syntax; drop-down windows, toggle-spam coalescing and blank-open repaint leave no timer or leak.
- Suggested before 1.0.0: M1, M2, M4, M6, M7 (with M8), M10, M12, M13, M19; M20 and M21 before the first Release run (owner,
  workflows). One Windows look each at M9, M11, M14, M19 and the Styles glyphs.

## Not verified

- Anything about a running UI (focus, scroll, layout at 1x/2.25x, screen-reader output): read from source only. M14 is token
  arithmetic; M17 rests on the menu scrim covering the hint bar.
- All Windows-only paths: the Explorer menu and shell DLL, clipboard timing and markers, selection capture, hotkeys, the
  installer, the MSIX, font fallback. Performance figures are estimates from code.
- Not read in the time boxes: polish sweeps #140 and #145-#151 and most blind-3/blind-4 batches outside the Main and Panel
  hunks; `dropdown_window.rs:600-775`, `native_window.rs` (#163); `unlock_binding.rs`, `hello_job.rs`, `master_job.rs`,
  `help.slint`; `picker.rs` (unchanged since audit 4); icons scroll (#165), `tips.rs` / `tip_art.slint` (#183); the tag
  manager; text scale 2.25 at Main's minimum size; store encryption, FTS, Recent and the importers (unchanged since audit 4).
- The extras auditor reported tools4 4 (notices) as open; the tools auditor and the coordinator found the credit at
  `THIRD_PARTY_NOTICES.md:8-9`: counted as fixed.
- Process note: the coordinator started `scripts/gate.sh --staged` once by mistake before the last commit (it runs cargo fmt
  and clippy) and stopped it after two minutes, before it printed a result. No finding rests on it; the gate was not run
  for this report, which changes no code.
