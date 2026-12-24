# Audit 4: bindings
Snapshot c7e8365d. Read: `settings_binding.rs` (wiring 2296-2660, backups, master password, language, open/close 3040-3095), `settings.rs` (reset_section, from_json/from_fields), `controller/panel_ctl.rs` update_settings, `closed_window.rs`, `language.rs`, `toast_binding.rs`, `main.rs:600-625`, the diffs 9168f077..c7e8365d of `help_binding.rs`, `onboarding_binding.rs`, `toast_binding.rs`, and the matching parts of `settings.slint`, `help.slint`, `form.slint`. Every `callback` of settings.slint, help.slint and onboarding.slint was matched to an `on_...` in Rust by script: none is unconnected. Settings struct fields were matched to the field-by-field reader: none is missing. `python3 scripts/i18n.py check --strict` exits 0. Nothing was run in the app; all UI claims are read from source; Windows behaviour is unverified on Windows. pr119/pr121 touch none of these files.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M21 (bindings 1) | "Install these triggers" carries over between imports | fixed | `settings_binding.rs:2071, 2098, 2152-2161` `reset_install_triggers` sets controller and page on preview, after import, on cancel |
| M22 (bindings 2) | Toast shown nowhere while Main or Settings is minimised; Help left out | partly | `main.rs:612-619` a minimised window no longer counts. Help is still not in `others`, though Help shows toasts itself (`help.slint:564`): with only Help up the toast window is shown as well (low, runtime unverified) |
| Low 3 | Settings/Help toasts: no action button, no hover pause | fixed | `settings_binding.rs:2572-2574`, `help_binding.rs` `on_toast_undo` / `on_toast_hover_changed`, `help.slint:568-570`. The 480px cap was not re-checked |
| Low 4 | Help replaces the checks model on every redraw | fixed | `help_binding.rs:598-608` replaces only when a row differs |
| Low 5 | Opening Settings while open discards forms | fixed | `settings_binding.rs:3065-3072` `was_up` skips `reset-asks` |
| Low 6 | Backup folder listed and newest backup opened on the UI thread | fixed | `settings_binding.rs:1512-1548` `off_ui` scan with a ticket; each file opened once (`checked`) |
| Low 7 | After a language change Rust-worded text stays in the old language | partly | Settings and tray fixed (`settings_binding.rs:2464-2471`). No other window is told: Main/Panel/Help Rust-worded text set only on change (`main_binding.rs:2059, 2128-2129, 1753`, Help check labels) stays old until its value changes; starter words are read once (`main_binding.rs:226`) |
| Low 8 | Counts without plural forms; joined sentences | partly | `help.slint:180, 549` now use plural forms. Still none at `settings.slint:1287` ("{} copies or {} days", days can be 1), `:1516-1517` ("{} minutes", can be 1). `help.slint:549` still joins three sentences with " " |
| Low 9 | Esc on "Delete what Recent has kept?" closes Settings | fixed | `settings.slint:665-669` `recent-off-ask` is in the chain |
| Low 10 | One key on "Daily backups to keep" deletes backups | fixed | `form.slint:882` `single-steps` swallows Home/End/PageUp/PageDown; set at `settings.slint:1678` |
| Info 11 | Small leftovers | partly | search query cleared on open (`settings_binding.rs:3070`); data-folder text reworded (`settings.slint:1580`). Dates from Rust are still ISO (`backup_label`, `settings_binding.rs:595-600`, `:1968`) in every language |

## New findings

### bindings 1. [medium] "Reset" on Appearance stores the default text size but does not apply it; other Reset values are also stored only
- Where: `crates/snipdeck-app/src/settings_binding.rs:2504-2505`, `crates/snipdeck-app/src/settings.rs:1121-1129, 1140-1155`
- Scenario: text size is 150%. The user presses Reset on Appearance. The Text size row now shows the default, but every window stays at 150% until Snipdeck restarts; nothing says so. Same press on "Opening the Panel": the tray keeps its old double-click behaviour until restart, and a changed row density is stored without switching the Main list's view.
- Evidence: the reset goes through `update_settings(|s| s.reset_section(i))` only. The normal paths do more: text size calls `text_scale::configure` first (`settings_binding.rs:1716-1725`; the only other call is start-up, `main.rs:355`); tray double click calls `host.set_tray_double_click_opens` (`:2392-2395`); density uses `set_row_density`, which also sets the view mode (`controller/main_ctl.rs:606-609`). `update_settings` (`controller/panel_ctl.rs:38-60`) does none of these. This is the same root cause as the already reported Reset Shortcuts / `panel_in_taskbar` item; these three settings are not in that report.
- Why tests miss it: `a_section_reset_restores_its_own_settings_and_no_others` checks the stored struct only.
- Fix direction: after `reset_section`, run one "apply settings" step that the single-setting handlers share (text scale, tray flags, hotkeys, view mode), or reset through the same handlers.

### bindings 2. [low] A backup row's Delete is sent by row number while the list is re-read on a worker
- Where: `crates/snipdeck-ui/ui/settings.slint:1831-1842`, `crates/snipdeck-app/src/settings_binding.rs:1976-1984, 1512-1548`
- Scenario: backups on a slow folder (network share). The user deletes row 1; the file goes but the list is redrawn only when the scan returns. Meanwhile the user arms Delete on row 3. The scan lands, the rows move up, and the second press deletes the backup that was row 4. No undo.
- Evidence: `backup-delete-pending` holds an index; `delete_backup(index)` reads `state.backups[index]` at the second press; `state.backups` is replaced asynchronously (new since audit 3). Nothing resets the pending index when the model changes, unless the rebuild happens to drop focus (not verified). `restore(index)` has the same shape but shows the file's date in a preview first.
- Why tests miss it: no test deletes with a scan in flight.
- Fix direction: reset `backup-delete-pending` whenever `backups` changes, or send the file name with the request and compare.

### bindings 3. [low] Esc while a master password step runs closes Settings; a failure is then never shown
- Where: `crates/snipdeck-ui/ui/settings.slint:663-672`, `crates/snipdeck-app/src/settings_binding.rs:1903-1933`
- Scenario: the user submits "Change password" with a wrong current password and presses Esc during the wait. The busy form does not take the Esc, so the chain falls through to `close-requested` and Settings closes (and is now dropped, `closed_window::release_on_hide`). The step fails; `master_finished` finds no window and returns. No message; success does toast (`controller/lock_ctl.rs:485-525`), failure does not.
- Evidence: the Esc branch tests `!root.master-busy` and has no branch that swallows Esc while busy; `master_finished` writes the problem only to the window.
- Why tests miss it: the Esc tests cover the idle form.
- Fix direction: swallow Esc (and Ctrl+W, the X) while `master-busy`, or raise a toast for a failure when the window is gone.

## Dropped candidates
- Redraw loop from `refresh_backups` -> `redraw_all`: the registered redraw only calls `sync` (`settings_binding.rs:2290-2295`), so no loop.
- Unconnected callbacks: the four names without an `on_` (`added`, `chosen`, `removed`, `reveal`) are inner component callbacks.
- "Follow Windows" not applied live: the row says so (`settings.slint:856`).
- Settings fields not persisted: all 77 fields are read (`hotkeys`, `programs`, `no_paste_apps`, colours by their own code); unknown and old versions tolerated.
- Reset "Opening the Panel" leaves the autostart entry's `--hidden` stale: `main.rs:351-353` decides from settings and re-syncs at start.
- Reset Privacy lowering the Recent limits may prune kept copies: prune path not traced; covered in spirit by the reported Privacy Reset item.
- Strings built in Rust that bypass translation: none found in the binding files besides ISO dates (info 11).

## Not verified
- Anything at runtime; all Windows behaviour (tray relabel, autostart, toast window with Help only).
- Whether replacing the backups model drops focus (would hide finding 2).
- Whether a second "open Settings" restores a minimised Settings window (`was_up` path, `settings_binding.rs:3067-3090`).
- The Toast 480px cap (Low 3), Supporter link beyond `open_support` (`settings_binding.rs:2184-2190`: failure toasts).
