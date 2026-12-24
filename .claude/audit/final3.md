# Fable deep audit 3 (merged)

Audited a `git archive` snapshot of `origin/claude/compassionate-pascal-pod8ux` at 9168f077. Eleven auditors, one per area, each
re-checked its earlier report plus `final.md`/`final2.md` and then audited fresh. No cargo was run; nothing was compiled, tested
or seen in a running app. The only script run was `scripts/i18n.py check --strict` (exit 0). Every UI claim is from reading Slint
and Rust; every Windows-only claim is from reading. Each finding was given a second look by its auditor; the four highs and the
launcher finding were read again by the coordinator (one was downgraded, see M1).

Detail for each line (scenario, evidence, why tests miss it, fix direction, dropped candidates, earlier-finding status table) is
in the area file named in brackets: `recent3.md`, `data.md`, `platform.md`, `library.md`, `main.md`, `panel.md`, `ux.md`,
`bindings.md`, `extras.md`, `tools.md`, `perf.md`. The number after the area is the finding's number in that file.

Open branches checked for each finding: dropdowns (#37), template-help (#34), boards-manage (#36), boards-drag, ci-split (#38),
edge-polish (no merge base with the snapshot: compared by file content only). `claude/perf-lag` and `claude/symbols-math-runes`
are not on the remote and could not be checked. Unless a line says otherwise, no open branch fixes it.

## Counts

| Severity | Count |
|---|---|
| critical | 0 |
| high | 4 |
| medium | 27 |
| low | 79 |
| info | 13 |

Per area (H/M/L/I): recent 0/4/15/1, data 1/3/7/0, platform 0/1/4/3, library 1/1/4/2, main 0/3/7/1, panel 0/2/8/1, ux 0/3/6/1,
bindings 0/2/8/1, extras 1/3/8/1, tools 1/2/6/1, perf 0/3/6/1. One duplicate was merged (extras 6 into bindings 8).

Earlier findings: final2 #1 fixed, #2 to #9 still open (recent3). Platform 38 of 41 fixed. Bindings all fixed (one residue).
Panel: 2 of 45 partly open. Data: DATA-1/2/3 still open in the app (H1); nine more deferred by decision (`docs/SPEC.md:278-290`),
not counted.

## High

**H1. Restore and Rebuild never use the restore strategy** [data 1] `crates/snipdeck-app/src/archive_job.rs:176-184`
`read_options` always sets `MergeStrategy::SkipDuplicates`. Restoring a backup into the library drops items with the same text,
makes duplicate boards, loses unused tags and empty lists, and zeroes use counts (DATA-1/2/3). Coordinator re-read: confirmed
the one constructor hard-codes the strategy.

**H2. Second Ctrl+Z after a sensitive edit undoes an older whole-item snapshot of the same item** [library 1]
`crates/snipdeck-app/src/controller/history_ctl.rs:378-387`, `controller/editor_ctl/save.rs:420-427`
The barrier step is dropped and Undo stops; the next Undo applies the step beneath it, which holds the item's earlier state, so
the secret is decrypted or overwritten. Coordinator re-read: the barrier is dropped with `drop_undo` and nothing clears older
steps for that item.

**H3. Every release run fails its smoke test after the release is already public** [extras 1]
`.github/workflows/release.yml:217-223, 255-261`; `crates/snipdeck-app/src/headless.rs:41-55`; `crates/snipdeck-store/src/store.rs:266-274`
The smoke test runs `--check-db` on a fresh empty folder; `open_read_only` now returns `Invalid("no library in ...")` for that,
so the exe exits non-zero and the job throws. Coordinator re-read: confirmed. See also M2 (release published before the build).

**H4. Icons and Characters tabs break into hundreds of sections** [tools 1]
`crates/snipdeck-app/src/symbols_panel.rs:311-339`, `crates/snipdeck-symbols/src/catalog.rs:359-384`
Sections are cut at every change of group, but the data is not ordered by group: 676 headers for 18 icon categories, 47 for 10
character groups, one strip button per run. `symbols-math-runes` may be in scope; not on the remote.

## Medium

- **M1. Launcher update/reinstall/uninstall delete a portable library with the app folder** [extras 2] `tools/launcher/release.ps1:334-371`, `tools/launcher/core.ps1:20-29`, `crates/snipdeck-app/src/paths.rs:38-48`. Reported high; downgraded by the coordinator: it needs a `portable` marker file in the launcher's `app\` folder, and nothing in the release workflow or launcher was found that puts one there. When the marker is there, `data\` sits inside the folder the launcher replaces while its message says the library was not touched.
- **M2. GitHub release and tag are published before anything is built** [extras 4] `.github/workflows/release.yml` (github-release job).
- **M3. No CI job runs `scripts/checks.sh`; Windows platform tests run nowhere** [extras 3] `.github/workflows/ci.yml`, `scripts/checks.sh:3`. ci-split (#38) fixes only the stale CODEMAP.
- **M4. Two libraries sharing one backup folder block and prune each other** [data 2] `crates/snipdeck-portable/src/backup.rs:209-218`.
- **M5. A locked master-password library gets no backup, silently; unlock does not retry** [data 3] `crates/snipdeck-app/src/controller/archive_ctl.rs:242-256`, `main.rs:849-857`.
- **M6. Data folder in a synced or network folder is not detected (DATA-22)** [data 4] `crates/snipdeck-app/src/paths.rs:212`.
- **M7. Panel "Move to..." records no undo step** [library 2] `crates/snipdeck-app/src/controller/panel_select.rs:327-352`.
- **M8. A secret shown by holding Space stays shown when the cursor or focus moves before release** [main 1] `crates/snipdeck-ui/ui/main_window.slint:2575-2591`, `controller/main_ctl.rs:565-598`. Same fault in the viewer: L-recent 9.
- **M9. Delete on a sidebar list opens "Delete for good?" and its button does nothing** [main 2] `main_window.slint:1654, 994-1018`. **Fixed on boards-manage (#36), boards-drag, edge-polish.**
- **M10. Tile view: End, Home, Page Up/Down move the cursor off screen; page step about 3x too large** [main 3] `main_window.slint:1340-1350, 1300-1301`. Not confirmed in a running app.
- **M11. Command palette does not keep Tab inside it; focus goes behind the scrim and Esc stops closing it** [panel 1] `ui/components/command-palette.slint:183-225`, `main_window.slint:1428-1430`.
- **M12. Alt+1 to Alt+9 cannot be pressed on layouts whose digits need Shift (AZERTY; fr ships)** [panel 2] `ui/panel.slint:932-935, 1466-1476`, `ui/picker.slint:284-287, 472-481`. Unverified on Windows.
- **M13. A template that uses the selection puts the selected text into Recent** [platform 1] `crates/snipdeck-app/src/selection.rs:76`, `crates/snipdeck-platform/src/windows/clipboard.rs:1010`.
- **M14. High contrast: a control in its "on" state loses its icon or label** [ux 1] `ui/components/icon-button.slint:66-68,90`, `main_window.slint:146,164,169`, `editors.slint:290,321`, `symbols.slint:441,460,474`, `components/group-header.slint:34,89,122`, `components/button.slint:57-61`.
- **M15. Command palette's current row is a 1.16:1 fill only, nothing in high contrast** [ux 2] `ui/components/command-palette.slint:35`.
- **M16. High contrast: the Panel's open list tab is a 2 px underline in an app-theme hue** [ux 3] `ui/components/tab.slint:79,109`, `crates/snipdeck-app/src/palette.rs:47-55`.
- **M17. High contrast: sidebar focus ring invisible on the selected row (final2 #2)** [recent 3] `ui/components/sidebar-item.slint:107-112`.
- **M18. High contrast / Cards: Panel cursor row shown by a 2 px bar only (final2 #3)** [recent 4] `ui/components/item-card.slint:486`.
- **M19. Viewer text is labelled "Content"; a screen reader does not read the text** [recent 1] `ui/components/item-viewer.slint:171-172`.
- **M20. Open viewer on a picture re-decodes the PNG on every sync** [recent 2] `crates/snipdeck-app/src/controller/main_ctl/detail.rs:265-271`.
- **M21. "Install these triggers" choice carries over between imports; the switch can disagree with what is done** [bindings 1] `crates/snipdeck-app/src/settings_binding.rs:1953-1973, 2014-2022`, `ui/settings.slint:399, 1995`.
- **M22. A toast is shown nowhere visible while Main or Settings is minimised; Help left out** [bindings 2] `crates/snipdeck-app/src/main.rs:610-618`, `toast_binding.rs:80`. Runtime unverified.
- **M23. Eyedropper hides only Main and Panel; other Snipdeck windows stay in the frozen frame (rest of TOOLS-28)** [tools 2] `crates/snipdeck-app/src/main.rs:1028-1037`, `crates/snipdeck-platform/src/windows/eyedrop.rs:823-835`.
- **M24. 2,194 of 2,705 characters and most kaomoji/icon names are English in every language (rest of TOOLS-47)** [tools 3] `crates/snipdeck-symbols/data/names-*.tsv.z`.
- **M25. Main does whole-library work several times per sync, and selection x library work with a large selection** [perf 1] `crates/snipdeck-app/src/controller/main_ctl.rs:308-405`.
- **M26. Settings and other long pages scroll as one unvirtualised Flickable under the software renderer** [perf 2] `ui/settings.slint:664-666`, `crates/snipdeck-app/src/main.rs:1320-1323`. Likely perf-lag scope; not on the remote.
- **M27. One- and two-character searches run a LIKE scan on the UI thread per keystroke** [perf 3] `crates/snipdeck-store/src/fts.rs:59-72`.

## Low

Data
- Set-aside toast names a nonexistent "Settings > Rebuild from backup" [data 5] `ui/toast_texts.slint:229`, `help_binding.rs:650-652`
- Erase says backups go, but backups in a chosen folder stay [data 6] `controller/settings_ctl.rs:875`
- Restore matches by name, so renamed boards/lists/items come back twice (latent until H1) [data 7] `crates/snipdeck-portable/src/plan.rs:432-460`
- Over a whole-library limit the backup fails as a whole [data 8] `crates/snipdeck-portable/src/export.rs:187,247,502`
- Missing `snipdeck.db` beside blobs opens a new empty library silently [data 9] `crates/snipdeck-store/src/store.rs:147-160`
- Draft recovery stops at 256 KiB (DATA-28) [data 10] `crates/snipdeck-app/src/drafts.rs:37`
- Erase releases the folder lock while it wipes (DATA-33) [data 11] `controller/settings_ctl.rs:875`

Library
- Tag merge/undo match with `to_lowercase` while the store uses `name_key` [library 3] `controller/main_ctl/items.rs:~645-655`
- Trashed list/board rows show English "List"/"Board" [library 4] `crates/snipdeck-app/src/main_window.rs:71-73, 1401-1402`
- List editor save with a board change is two writes; a failed move leaves no undo step [library 5] `controller/main_ctl/editors.rs:296-323`
- Image items accept PNG only (LIBRARY-30, accepted) [library 6] `crates/snipdeck-app/src/item_editor.rs:555-556`

Main
- Status line names the current board though search covers every board (MAIN-1) [main 4] `main_window.slint:3313-3316`
- Key names in menus and key caps are fixed English (MAIN-19) [main 5] `main_window.slint:1192-1221, 2106`
- Empty state ignores Filter menu criteria [main 6] `main_window.slint:3045-3072`
- Sidebar cursor reveal under-counts header rows [main 7] `main_window.slint:3322-3330`
- "Nest under" and Filter > Tags choosers clamp unscaled at 225 % [main 8] `main_window.slint:1072-1073, 3625-3626`. **Fixed on dropdowns (#37).**
- Keyboard-opened sidebar and Recent menus open at a fixed spot; focus after Filter/board menus [main 9] `main_window.slint:1662, 2429`
- Enter with several rows selected uses the first selected item, not the cursor row [main 10] `main_window.slint:2547-2553`

Panel
- Taking back an expansion over 512 characters erases only 512 [panel 3] `controller/trigger_ctl.rs:384-394`, `crates/snipdeck-platform/src/keys.rs:88-93`
- Expansion undo counts code points; emoji clusters can erase the user's text [panel 4] `crates/snipdeck-app/src/usecase.rs:304-317`
- A second use while a paste waits blocks the UI thread up to 2 s [panel 5] `controller/use_ctl.rs:764-773, 859`
- Keyboard Move/Size mode ignores a pointer drag; next arrow or Esc undoes it [panel 6] `controller/panel.rs:795-816, 875-910`
- Delete trashes the cursor item while focus is on a list tab or header button [panel 7] `ui/panel.slint:1608-1618`
- Rust frame limits ignore the larger minimum width at large text scale (PANEL-12) [panel 8] `crates/snipdeck-app/src/frame.rs:189-195`
- "Hold Space to reveal" shown though Space reveals only with an empty search [panel 9] `ui/picker.slint:434-440`, `ui/panel.slint:1685-1691`
- Collapsed dock tab is 6 px thick (PANEL-30) [panel 10] `crates/snipdeck-app/src/frame.rs:16`

Recent changes
- Viewer has no Tab trap [recent 5] `ui/components/item-viewer.slint:49-88`
- Single-click mode: a double-click uses the item three times [recent 6] `main_window.slint:2708-2714`
- Panel grip: two quick resizes on one edge within 500 ms reset the size [recent 7] `controller/panel.rs:802-811`
- "Last backup" line mixes two files' date and size [recent 8] `settings_binding.rs:1246-1260`
- Secret revealed in the viewer stays revealed if focus leaves while Space is held [recent 9] `ui/components/item-viewer.slint:57-63`
- Panel click settings do not apply to Recent tab rows [recent 10] `ui/panel.slint:2618-2650`
- Backup row label concatenates a translated adjective [recent 11] `ui/settings.slint:1756`
- Viewer cannot be scrolled sideways from the keyboard [recent 12] `ui/components/item-viewer.slint:64-79`
- `held_after_release` waits up to 1 s on the calling thread (AltGr) [recent 13] `crates/snipdeck-platform/src/pipeline.rs:384-396`
- Recent list and Picker cursor use the selection fill (final2 #4) [recent 14] `ui/panel.slint:2629`, `ui/picker.slint:668`
- Recent does not keep place when a new copy arrives (final2 #5) [recent 15] `ui/panel.slint:2600-2604`
- Revealed secret cut by `chars().take(PREVIEW_CHARS)`, now three copies (final2 #6) [recent 16] `controller/use_ctl.rs:256`, `controller.rs:790`, `controller/main_ctl.rs:302`
- `paste_create`/`read_inline`/`submit_fill` called only by tests (final2 #7) [recent 17] `controller/create_ctl.rs:68`
- Docs drift (final2 #8) [recent 18] `DESIGN.md:276, 89`, `docs/SPEC.md:63`
- `first_row_of` u32 underflow and stale test names (final2 #9) [recent 19] `crates/snipdeck-ui/tests/panel.rs:180`

Platform
- Clipboard restore dispatches a queued update that re-opens the clipboard; earlier clipboard not put back [platform 2] `crates/snipdeck-platform/src/windows/clipboard.rs:1298, 1043`
- Class background brush deleted while in use when `SetClassLongPtrW` fails [platform 3] `windows/erase.rs:57`
- Release toolchain floats on stable; smoke test is `--check-db` only (PLATFORM-36) [platform 4] `.github/workflows/release.yml:209`
- Launcher pinned-hash file has no entries (PLATFORM-39) [platform 5] `tools/launcher/release-sha256.txt:1`

UX
- High contrast: chosen list/board icon disappears while hovered [ux 4] `ui/editors.slint:1764-1768`
- Filter button announced "expanded" whenever a filter is set [ux 5] `main_window.slint:152, 2249`
- Three high-contrast pairs are outside the system pairs and `hc_contrast.rs` (UX-34) [ux 6] `ui/theme.slint:148-150,154,167`
- Picker's empty state says "Open Snipdeck" and opens the Panel [ux 7] `ui/picker.slint:170, 729`
- Leftovers against the DESIGN.md Names table [ux 8] `toast_texts.slint:559`, `settings.slint:1084, 1605`
- "item" in most places, "snippet" in 21 strings [ux 9] `ui/onboarding.slint:292-467`

Bindings
- Toasts in Settings and Help have no action button, no hover pause, unscaled 480px cap [bindings 3] `ui/settings.slint:2176-2185`, `ui/help.slint:557-566`
- Help replaces the checks model on every redraw: focus on a Fix button is lost [bindings 4] `help_binding.rs:545-560`
- Opening Settings while open discards an import preview, password form or Erase form [bindings 5] `settings_binding.rs:2884-2894`
- Every Settings open lists the backup folder and opens the newest backup on the UI thread [bindings 6] `settings_binding.rs:1405-1430`
- After a language change, Rust-worded text stays in the old language [bindings 7] `settings_binding.rs:2160-2163, 2318, 2511-2545`
- Two counts lack plural forms; two sentences joined from translated pieces (also extras 6) [bindings 8] `ui/help.slint:176, 541`, `ui/settings.slint:1281, 1947`
- Esc on "Delete what Recent has kept?" closes the whole Settings window [bindings 9] `ui/settings.slint:643-659`
- One key on "Daily backups to keep" deletes daily backups at once, no undo [bindings 10] `ui/components/form.slint:575-686`, `settings_binding.rs:1976-1989`

Extras
- Japanese "Saved N of M" toast has the counts reversed [extras 5] `crates/snipdeck-ui/lang/ja/LC_MESSAGES/snipdeck-ui.po:3233-3234`, `scripts/i18n.py:212`
- Tray menu keeps the old language after a live language change [extras 7] `crates/snipdeck-app/src/main.rs:451, 861-872`
- Release keeps no PDB though Cargo.toml says it does [extras 8] `Cargo.toml:124-134`
- 1.0.0 changelog and site disagree with the code [extras 9] `CHANGELOG.md:30-31, 99`, `site/index.html:153-156, 166`
- Four warnings go only to stderr, not the log [extras 10] `crates/snipdeck-app/src/main.rs:666, 736, 1044`
- `cmd /c ver` without CREATE_NO_WINDOW may flash a console [extras 11] `help_binding.rs:135-147`
- SEH filter allocates and writes a file in a damaged process [extras 12] `crates/snipdeck-platform/src/windows/exception.rs`, `crates/snipdeck-app/src/crash.rs:284-304`
- Release and gate leftovers [extras 13] `.github/workflows/release.yml:278`, `scripts/gate.sh:94-95`

Tools
- Generated Japanese readings wrong for compounds [tools 4] `crates/snipdeck-symbols/data/names-ja.tsv.z`
- Ctrl+V in Colours turns a plain number or hex-letter word into a colour [tools 5] `crates/snipdeck-colour/src/parse.rs:503-507`
- Format menu shows "Copy" and "Copy only" with no target (TOOLS-21) [tools 6] `ui/colours.slint:1809-1810`
- Colour sliders expose text as accessible-value, no PageUp/PageDown (TOOLS-25) [tools 7] `ui/colours.slint:237-330`
- Focused group button outside the strip is not scrolled into view [tools 8] `ui/symbols.slint:289-340`
- Key names in the eyedropper "keys in use" toast are English [tools 9] `controller/eyedrop_ctl.rs:196-209`

Perf
- With Recent showing, every sync copies every thumbnail and lowercases every entry [perf 4] `crates/snipdeck-app/src/recent.rs:526-551`
- Every `redraw_all` builds the Panel's whole View up to four times [perf 5] `crates/snipdeck-app/src/binding.rs:725`
- Main thumbnails and Detail pictures decoded from the full PNG on the UI thread [perf 6] `controller/main_ctl/detail.rs:73-98`, `main_binding.rs:2172-2195`
- A copied picture is decoded, hashed and thumbnailed on the UI thread [perf 7] `crates/snipdeck-app/src/recent.rs:269-293`
- At 100k items each unhinted write re-reads the library, then rebuilds the index [perf 8] `crates/snipdeck-app/src/index_cache.rs:262`
- SPEC and PERF docs still say a 100 ms tooltip timer; code is 500 ms [perf 9] `docs/SPEC.md:211`

## Info

recent 20 (leftovers), platform 6 (no ARM64, PLATFORM-41), platform 7 (installer lacks zh-Hans), platform 8 (WinRT join without
a time limit), library 7 (new empty tag is not an undo step), library 8 ("restored" toast counts selected rows), main 11 (i18n
joins), panel 11 (palette status join), ux 10 (Radius.xs 3 px vs DESIGN 4/6/8), bindings 11 (small leftovers), extras 14 (five
lockfiles outside audit), tools 10 (166 symbols twice), perf 10 (small leftovers).

## Not verified

- Anything about a running UI (focus, scroll, layout at 1x/2.25x, screen reader output): read from source only.
- All Windows-only paths; high-contrast results are from token mappings and arithmetic.
- PANEL-24, PANEL-39, PERF-9, PERF-21 were not re-checkable without running the app.
- `claude/perf-lag` and `claude/symbols-math-runes`: not on the remote.
