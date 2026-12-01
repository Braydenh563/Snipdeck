# audit3-data remaining

## Done
- H1 restore/rebuild strategy; H2 barrier forgets older steps; H3+M2 release smoke test + draft release (Windows/CI unverified)
- M3 CI scripts job + platform tests on Windows; M1 launcher portable data (PowerShell, unverified on Windows)

## Next
- M7 Panel Move-to undo; M5 locked backup retry; M4 shared backup folder; M6 sync-folder warning
- lows: data 5-11, library 3-5, extras 5-13, platform 2-5, bindings 3-10, final2 #2-#9 in scope

## Blocked
- none

## Update
- done: data 10 (draft cap), library 3 (tag merge uses name_key)
- done: M6 (Help check warns for network/synced data folder, English only)
- done: data 9 (missing db beside attachments or WAL is refused; chosen backup folder not passed in)
- done: library 5 (failed list move keeps rename undoable)
- done: library 7 (new tag undo), library 8 (restored count; no reachable test)
- next: data 7/8/9/11, library 4/5, extras 5-13, platform 2-5, bindings 3-10, final2 #2-#9
- blocked: M4 (design, asked hub); data 5/6 wording (translation round); data 11 (Windows file lock)
- done (unverified on Windows): platform 3 (erase.rs read-back), platform 1 (Recent gate closed around selection capture; a late listener event after reopen is not covered)

## audit3-data-2 (after #42 merged)
- done (Windows unverified): platform 2 (drain updates only the ledger), platform 8 (activation wait limited to 2 s), platform 4 part (rustc version in the run summary)
- blocked / not done: platform 4 window start+quit smoke (cannot verify the start flow off Windows); platform 5 (pin file needs a published release); platform 6 (ARM64, info: after x64 verified); platform 7 (zh-Hans installer needs a vendored .isl)
- done (unverified in a running window): bindings 1, 2 (Help not covered), 5, 9, 4 (checks model replaced only when a row differs; live region not added)
- not done: bindings 3 (toast wiring in Settings/Help), 6 (async backup list), 7 (language change redraw), 8 (plural forms need a translation round), 10 (stepper prune), 11

## audit3-extras (branch claude/audit3-extras)
- done: extras 5 (ja toast), 7 (tray relabel, unverified), 8 (PDB artifact), 9, 10 (3 app sites), 11 (unverified), 13a-d (a/b/c/d; cairosvg version-pinned only), 14 (README note)
- not done: extras 6 (plural-fragment sentences, needs translation round); 10 store trigger skip (still stderr); 12 (SEH filter, needs Windows); i18n reorder-tolerant check
- M4 is PR #58

## audit3-rest (branch claude/audit3-rest, PR #64)
- Done: data 6, data 11, data 5 (toast text only).
- Next (highest first): data 5 rebuild picks newest readable; data 8 (Help warning near whole-library limit); data 7 (restore by id, `plan.rs:432-460`); library 4 (Trash row kind to Slint); extras 10 (`snipdeck-store/src/triggers.rs:65`); bindings 3/6/7/10/11; final2 #2-#9 (read final2.md); bindings 8 / extras 6 / reorder-tolerant i18n check (translations for de es fr ja pt-BR zh-Hans).
- Blocked/owner: extras 12 and platform 4-7 need Windows/owner.

## Worker-2 branch 3 (claude/audit3-data-3, off base 1bf425f9; #70 holds the earlier batch)
- done: bindings 7 (language list and Rust-worded lines reworded on a language change; test in settings_window.rs). Stored conflict sentences (`hotkey_conflicts`) still hold the translated text: not changed.
- done: final2 #5 (Recent cursor follows its entry; `binding.rs cursor_after`, unit tests). final2 #6/#7/#8/#9 are in #70.
- done: bindings 3 cap only (Settings/Help toast width cap scales with text size; editors 36/36). Still open in 3: undo/edit labels and hover-pause wiring in Settings/Help.
- next: bindings 3 wiring, 6, 10 (check #70 stepper fix covers it), 11; final2 #1, #2, #3, #4 (design call); translation items.
- no push until a batch is ready (hub: CI saturated; do not push to #70).
## audit3-data-2 worker 2 (this branch)
- done: data 5 (rebuild uses `backup::newest_readable`), data 7 (restore matches boards/lists/items by archive id first; `origin` on plan structs), data 8 (Help Library check warns at 80 000 items; English sentence, code 26), library 4 (trash row `trash-note` kind, Slint words it), extras 10 (store counts skipped trigger rows, app logs via `warn!`; the 3 app sites were already `warn!`), bindings 10 (stepper `single-steps` for Daily backups), bindings 11 (comments, search cleared on fresh open; Privacy text path NOT done: needs 6 translations), final2 #6 (preview_of for revealed text), #7 (`paste_create`, `read_inline`, `submit_fill` are `#[cfg(test)]`), #8 (docs), #9 (checked_sub)
- final2 #2 and the high-contrast half of #3 were already fixed in the code (ring and outline). Still open: #1 (symbols strip gap), #3 Cards tile cursor, #4 (Recent/Picker cursor look: needs a design decision), #5 (Recent scroll/cursor on new copy)
- not done: bindings 3, 6, 7; bindings 8, extras 6, i18n reorder-tolerant check (translation round)

## audit3-data-4 (off claude/audit3-data-3)
- done: bindings 3 (Settings/Help toast Undo button + hover pause; no Edit button there: no editor window to open), bindings 6 (backup list + newest-backup check on a worker via `ui_thread::off_ui`, inline in tests), bindings 11 (Privacy text names default or chosen folder), bindings 8 + extras 6 (plural forms, whole sentences), i18n check allows numbered placeholders to reorder, final2 #3 Cards tile cursor (accent border; golden panel-cards-light NOT blessed, crop in .claude/audit/audit3-data-4/)
- already fixed in code: final2 #1 (strip loops over `groups`), #2, #3 high-contrast half
- design call, not built: final2 #4
- Windows-only, unverified: extras 12, platform 4-7
