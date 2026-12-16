# Fable deep audit 4 (merged, final pre-release)

Audited a `git archive` snapshot of `origin/claude/compassionate-pascal-pod8ux` at c7e8365d (458 commits after audit 3's
9168f077). Eleven areas, one auditor each, plus a second recent-changes pass over what the first auditors listed as unread.
Each auditor re-checked its area's `final3.md` findings, then audited fresh with a release-blocker focus (data loss, crashes,
broken flows, i18n, accessibility, first run, packaging). No cargo was run; nothing was compiled, tested or seen in a running
app. Scripts run: `scripts/i18n.py check --strict` (exit 0), `scripts/checks.sh` (passes), `scripts/symbols.py --check`
(passes), and read-only Python measurements of the symbol data and fonts. Every UI claim is from reading Slint and Rust; every
Windows-only claim is unverified on Windows. Each high was given a second look by its auditor and re-read by the coordinator.

Detail for each line (scenario, evidence, why tests miss it, fix direction, dropped candidates, earlier-finding status table)
is in the area file named in brackets: `recent4.md`, `recent4b.md`, `data4.md`, `platform4.md`, `library4.md`, `main4.md`,
`panel4.md`, `ux4.md`, `bindings4.md`, `extras4.md`, `tools4.md`, `perf4.md`. The number after the area is the finding's
number in that file. "(earlier)" marks a finding carried over from audit 3 with its `final3.md` id.

Checked against work in flight: open PRs #119 and #121 (diffs read) and the six deferred items in
`reconcile-2026-12-05.md`. Nothing below is covered by them. Not reported, as accepted by the owner: dropdowns clipped at the
window edge, H5 reader focus.

## Counts

| Severity | New | Earlier, still open | Total |
|---|---|---|---|
| critical | 0 | 0 | 0 |
| high | 2 | 0 | 2 |
| medium | 15 | 6 | 21 |
| low | 28 | 17 | 45 |
| info | 3 | 10 | 13 |

New findings per area (H/M/L/I): recent 1/4/4/1 (two passes), data 1/1/3/0, platform 0/2/2/0, library 0/2/1/0, main 0/2/4/0,
panel 0/0/1/1, ux 0/0/3/0, bindings 0/0/2/0, extras 0/1/3/0, tools 0/3/1/0, perf 0/0/4/1. One duplicate was merged
(bindings 1 into recent 2: same root cause).

Earlier findings (audit 3: 4 high, 27 medium): **all four highs fixed** (H1 restore strategy, H2 undo after a sensitive edit,
H3 release smoke test, H4 symbol sections). Mediums: 21 fixed, 6 still open or partly (M6, M23, M24, M25, M26, M27). No
finding regressed. Per-area tallies are in each area file's table.

## High

**H1. Backups cannot be restored into a new install** [data 1]
`crates/snipdeck-app/src/settings_binding.rs:1001-1002`, `crates/snipdeck-app/src/help_binding.rs:709-712`,
`crates/snipdeck-portable/src/backup.rs:126-128`, `crates/snipdeck-store/src/store.rs:449-466`
A side effect of the audit 3 M4 fix. Each data folder has a `library.id`; the Backups list and Help's Rebuild drop every backup
file stamped with a different id, and a fresh data folder always gets a new id. After a new PC or a reinstall, a user who
points Snipdeck at their kept backup folder sees an empty Backups list and "Rebuild" fails. The files are intact; Import still
reads one, but flattens it into one board with duplicate skipping instead of restoring. Coordinator re-read: confirmed
(`scan_backups` retains only `!is_foreign_to(library)`; `newest_readable` filters the same way; no other Restore entry).
A user who copies the whole data folder keeps the id and is not affected.

**H2. Find: the second Enter replaces the found match with a line break** [recent 1]
`crates/snipdeck-ui/ui/components/find-bar.slint:44`, `crates/snipdeck-ui/ui/editors.slint:956-959`,
`crates/snipdeck-ui/ui/symbols.slint:172-175`
Enter in the Find field steps to the next match; the host then selects the match with `place-selection`, which calls
`content-field.focus()`. Focus is now in the multi-line text with the match selected, so the next Enter types a line break
over it. Item editor and Styles editor both. Visible and undoable, but it breaks Find's main use. Coordinator re-read:
confirmed from source (`accepted` -> `step(true)`; `place-selection` focuses the content); the main auditor agrees. Read from
source only: one minute in the running app confirms or drops it.

## Medium

New
- **M1. Quick box with "Sensitive" on saves the item plain first, and leaves it plain when an item editor is open or the key cannot be opened** [recent-b 2] `crates/snipdeck-app/src/controller/use_ctl.rs:592-630`, `controller/editor_ctl/open.rs:165-178`, `controller/editor_ctl/save.rs:376-397`. A "Saved" toast shows either way. Coordinator re-read: confirmed (`toggle_item_sensitive` returns silently on `raise_item_editor()`). Kept at medium because it needs an open editor or a locked master-password library; treat as the first medium to fix.
- **M2. Quick box: typed text is thrown away when an item editor is already open** [recent-b 1] `crates/snipdeck-ui/ui/components/quick-add.slint:61-66`, `controller/editor_ctl/open.rs:89-91`.
- **M3. Restore skips an item matched by id even when its text changed, so an overwritten item cannot be recovered from a backup** [data 2] `crates/snipdeck-portable/src/decoded.rs:199-208`.
- **M4. Undoing an import deletes for good what was put into the imported lists afterwards** [library 1] `controller/settings_ctl.rs:875-880`, `controller/history_ctl.rs:107-124`, `crates/snipdeck-store/src/trash.rs:143-193`.
- **M5. Ctrl+Z on a new secret item deletes it for good, with no Redo and no notice** [library 2] `controller/history_ctl.rs:144-146, 611-633`, `crates/snipdeck-app/src/history.rs:767-781`.
- **M6. Settings "Reset" stores defaults but does not apply them: hotkeys stay registered until restart (no conflict check), text size, `panel_in_taskbar`, tray double-click and density likewise** [recent 2, bindings 1] `crates/snipdeck-app/src/settings_binding.rs:2504-2505`, `settings.rs:1118-1155`. Hotkey part unverified on Windows.
- **M7. One click on Reset in Privacy or Programs wipes the excluded-apps and paste-rule lists, no confirm, no Undo** [recent 3] `settings.rs:1155-1166`, `crates/snipdeck-ui/ui/components/form.slint:222-228`.
- **M8. A second Release run after a failed one publishes the stale draft: tag and notes on the old commit, files from the new one** [extras 1] `.github/workflows/release.yml:155-164, 394-401`. From reading the pinned action's source, not from a run. Workaround: delete the draft by hand before re-running.
- **M9. `{clipboard:2}` and the Windows-history import wait on WinRT on the UI thread with no time limit** [platform 1] `crates/snipdeck-app/src/host.rs:155-169`, `settings_binding.rs:439-443`, `crates/snipdeck-platform/src/windows/clipboard_history.rs:36,62`. Unverified on Windows.
- **M10. The earlier clipboard is restored 50 ms after the first read by anyone, so a slow or multi-read Target can paste the old clipboard under a "Pasted" toast** [platform 2] `crates/snipdeck-platform/src/pipeline.rs:244-262`, `windows/clipboard.rs:31-34, 503-505`. Unverified on Windows.
- **M11. Recent in Main: Page Down, Page Up and End put the cursor on a row that is not built and the list does not follow; Enter and Delete then act on an unseen entry** [main 1] `crates/snipdeck-ui/ui/main_window.slint:2626-2645, 841-847, 3183-3204`. Rests on ListView virtualisation; not confirmed in a running app.
- **M12. Manage lists / Manage boards: the keyboard cursor is not scrolled into view, has no mark in high contrast, and F2/Delete act on the cursor row even when another row's button has focus** [main 2] `ui/list_manager.slint:57-125`, `ui/board_manager.slint:82-90, 113-158, 191`, `ui/theme.slint:132`.
- **M13. Ten of the 17 character group names stay English in all six languages** [tools 1] `crates/snipdeck-symbols/src/catalog.rs:618-632`, `data/symbols/i18n.tsv`.
- **M14. Applying a style rewrites characters it does not own (fullwidth punctuation, U+3000, circled digits, maths letters): hits Japanese and Chinese text** [tools 2] `crates/snipdeck-symbols/src/fancy.rs:181-224`.
- **M15. Styled text has no glyphs in the bundled fonts for 10 of 13 styles; drawing depends on a fallback DESIGN.md calls unreliable** [tools 3] `ui/symbols.slint:758-766`, `DESIGN.md:147-149`. Unverified on Windows: needs one look at the Styles tab there.

Earlier, still open
- **M16. Data folder in a synced or network folder is warned about only in Help's check, by path name, not at start-up (M6, partly)** [data] `crates/snipdeck-app/src/doctor.rs:398-410`.
- **M17. Eyedropper hides only Main and Panel (M23)** [tools] `crates/snipdeck-app/src/main.rs:1054-1055`.
- **M18. Most character, kaomoji and icon names are English in every language; wider now: 512 of 3,817 characters named (M24)** [tools] `crates/snipdeck-symbols/data/names-*.tsv.z`.
- **M19. Main rebuilds every row and key list several times per sync (M25, partly: the quadratic lookup is gone)** [perf] `crates/snipdeck-app/src/main_window.rs:1442`, `controller/main_ctl.rs:325`.
- **M20. Settings is one unvirtualised page under the software renderer (M26)** [perf] `ui/settings.slint:678`, `crates/snipdeck-app/src/main.rs:1364`.
- **M21. One- and two-character searches run a LIKE scan on the UI thread per keystroke (M27)** [perf] `crates/snipdeck-store/src/fts.rs:59-72`.

## Low

Data
- Set-aside notice points to "Help > Rebuild from backup", which the fresh library does not offer [data 3] `ui/toast_texts.slint:252`, `doctor.rs:461-470`
- A list moved to another board comes back as an empty duplicate on restore [data 4] `crates/snipdeck-portable/src/plan.rs:476-483`
- An unreadable `library.id` is replaced by a new id, orphaning earlier backups (see H1) [data 5] `crates/snipdeck-store/src/store.rs:449-466`
- (earlier, partly) Over the attachment-bytes or `items.json` limit the backup fails as a whole, no warning [data 8] `doctor.rs:451-459`
- (earlier, partly) Missing-database check looks only at `<data>/backups`, not a chosen backup folder [data 9] `store.rs:150-171`

Library
- Quick box "More options" with text overwrites the kept draft of a half-typed new item [library 3] `controller/editor_ctl/open.rs:117-125`

Main
- Focus after a confirm dialog or the palette goes to the pane of the last menu [main 3] `main_window.slint:1038-1042, 1095-1100`
- Rail: tag rows counted one heading too low for keyboard reveal and keyboard menu (rest of main 7) [main 4] `main_window.slint:3683-3685, 1990`
- Menu "Move up/down" moves the cursor row, not the row the menu was opened on [main 5] `main_window.slint:1443-1445`, `controller/main_ctl/lists.rs:176-178`
- Detail splitter: a screen reader's "increase" makes the value smaller [main 6] `main_window.slint:3619-3622`
- (earlier) Key names in menus and key caps are fixed English (MAIN-19) [main] `main_window.slint:1356-1378, 3275`

Panel
- A use refused with "Still pasting" has already closed its Picker or template form; answers lost [panel 1] `controller/use_ctl.rs:851-866, 413-430`
- Panel Tags menu "New tag…" with several rows selected tags only the clicked row [recent-b 4] `controller/panel_select.rs:531-546`
- Quick box clears its text before the save is known to have worked [recent-b 3] `ui/components/quick-add.slint:69-77`
- (earlier) Collapsed dock tab is 6 px thick (PANEL-30) [panel] `crates/snipdeck-app/src/frame.rs:16`
- (earlier) Panel click settings do not apply to Recent tab rows [recent 10] `ui/panel.slint:2800-2830`

Recent changes
- Styles editor text is thrown away on leaving the Symbols tab [recent 4] `crates/snipdeck-app/src/symbols_binding.rs:60-71`
- Styles editor rebuilds 14 styled copies on every caret move [recent 5] `symbols_binding.rs:165-178`
- (earlier) `paste_create`/`submit_fill` called only by tests [recent 17] `controller/create_ctl.rs:70`

Platform
- A copy made in the moment of a clipboard restore never reaches Recent [platform 3] `crates/snipdeck-platform/src/windows/clipboard.rs:1484-1503`
- Taking back an expansion while its paste waits loses the earlier clipboard [platform 4] `controller/trigger_ctl.rs:406-457`
- (earlier) Release toolchain floats on stable; smoke test is `--check-db` only (PLATFORM-36) [platform] `.github/workflows/release.yml:215`
- (earlier) Launcher pinned-hash file has no entries (PLATFORM-39) [platform] `tools/launcher/release-sha256.txt`
- (earlier) `held_after_release` waits up to 1 s on the calling thread [recent 13] `crates/snipdeck-platform/src/pipeline.rs:384-396`

UX
- High contrast: a toggled-on button loses its label while hovered [ux 1] `ui/components/button.slint:60-61,68`
- Welcome tour: Back from step 2, or Esc from a step's control, leaves keyboard focus nowhere until Tab [ux 2] `ui/onboarding.slint:548-551, 303-306`
- Find bar: match count / "No matches" is not announced [ux 3] `ui/components/find-bar.slint:99-108`
- (earlier) Filter button announced "expanded" whenever a filter is set [ux 5] `main_window.slint:162, 2455`

Bindings
- A backup row's Delete is sent by row number while the list is re-read on a worker: a slow folder can delete the wrong backup [bindings 2] `ui/settings.slint:1831-1842`, `settings_binding.rs:1976-1984`
- Esc during a master password step closes Settings; a failure is then never shown [bindings 3] `ui/settings.slint:663-672`, `settings_binding.rs:1903-1933`
- (earlier, partly) Help is not counted as a window that shows toasts (rest of M22) [bindings] `crates/snipdeck-app/src/main.rs:612-619`
- (earlier, partly) After a language change, Rust-worded text in Main, Panel and Help stays in the old language [bindings 7] `main_binding.rs:2059, 2128`
- (earlier, partly) Counts without plural forms [bindings 8] `ui/settings.slint:1287, 1516-1517`

Extras
- The release cannot be rehearsed: `1.0.0-rc.1` is refused and a green run publishes at once [extras 2] `.github/workflows/release.yml:82-84, 394-401`
- A portable library left in `app.old` after a failed move is deleted by the next launcher update [extras 3] `tools/launcher/release.ps1:337-338, 367-378`
- Shipped texts still say there is no release; "New snippet" and Panel width 260 vs 284 are stale [extras 4] `README.md:25`, `SECURITY.md`, `CHANGELOG.md:18, 20`, `docs/user-guide.md:378`
- (earlier) SEH filter allocates and writes a file in a damaged process [extras 12] `crates/snipdeck-platform/src/windows/exception.rs:38-50`

Tools
- No notice line for pykakasi, UnicodeData or Unihan [tools 4] `THIRD_PARTY_NOTICES.md:7-14`, `scripts/symbols.py:473-492`

Perf
- Manage boards open: every Main sync reads every item to count them [perf 1] `controller/main_ctl/boards.rs:80-109`
- Recent is re-read and decrypted after any library write [perf 2] `crates/snipdeck-store/src/recent.rs:739-741`
- Weekly integrity check runs on the UI thread 2 s after start [perf 3] `crates/snipdeck-app/src/maintenance.rs:479-492`
- Regex find in a long text re-scans the whole text per keystroke [perf 4] `crates/snipdeck-app/src/long_text.rs:124-132`
- (earlier) Main thumbnails decoded from the full PNG on the UI thread; the auditor suggests medium (a list of screenshots may stall Main about a second, an estimate) [perf 6] `controller/main_ctl/detail.rs:73-98`, `main_binding.rs:2562-2584`
- (earlier) A copied picture is decoded, hashed and thumbnailed on the UI thread [perf 7] `crates/snipdeck-app/src/recent.rs:270-293`
- (earlier, partly) At 100k items create, reorder, move, bulk and undo still re-read the library [perf 8] `crates/snipdeck-app/src/index_cache.rs`

## Info

New: panel 2 (screen-reader row descriptions joined with ", " in code), perf 5 (5 s backup-retry timer for the life of the
process), recent-b 5 (Tab with a selection inside one line replaces it with four spaces; pinned by a test).
Earlier, still open: platform 6 (no ARM64), platform 7 (installer lacks zh-Hans, now a written choice), library 8 ("restored"
toast count), main 11 (i18n joins), panel 11 (palette status join), ux 10 (Radius.xs 3 px vs DESIGN 4/6/8), bindings 11
(Rust dates are ISO in every language), extras 14 (five lockfiles outside audit), tools 10 (167 symbols twice), perf 10
(small leftovers). Library 6 (PNG only) stays accepted and is not counted.

## Release-blocker view

- Checked clean by reading: migrations v17 and v18; damaged, locked and missing database open paths; Erase; every confirm
  dialog reaches a callback; every `callback` in settings, help and onboarding has its Rust handler; all 77 Settings fields
  read back; the welcome tour can be finished by keyboard; six `.po` files with 1906 entries each, none fuzzy or empty;
  fancy-text tables round-trip ASCII; no unguarded unwrap/index found in Rust lines added since audit 3; caches, undo history
  and logs are bounded; release workflow order (draft, build, smoke test, publish) holds.
- Suggested before 1.0.0: H1, H2, M1, M2 (data and secrets), M8 (release re-run), and one Windows look at M15.

## Not verified

- Anything about a running UI (focus, scroll, layout at 1x/2.25x, screen reader output): read from source only. H2 and M11
  rest on Slint focus and ListView behaviour as read.
- All Windows-only paths: the release workflow's Windows steps, hotkeys, clipboard timing, font fallback, multi-monitor dock
  restore. High-contrast results are from token mappings.
- Not re-checked: recent 14, 18, 20; extras 6 (owned by bindings 8); PERF-9, PERF-21; the nine deferred DATA items.
- Not read: the master-password window (no diff since audit 3), `empty_state.slint`, palettes UI, `main_binding.rs` beyond
  manager wiring, unsafe/FFI code unchanged since 9168f077; blind fix merges were checked by file, not commit by commit.
- Process note: for a few minutes four auditors ran at once (limit three); the fourth was stopped and restarted later.
