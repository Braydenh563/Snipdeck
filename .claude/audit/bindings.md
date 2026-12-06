# Bindings audit 3 (snapshot 9168f077)

Settings, Help and Toast windows and their Rust bindings and controllers.

## Scope and method (files read, what was not verified)

Read in the snapshot (short paths: `app/` = `crates/snipdeck-app/src/`, `ui/` = `crates/snipdeck-ui/ui/`):

- `ui/settings.slint` (properties, callbacks, `reset-asks`, key handling, Recent, Privacy, Backups, Import, toast),
  `ui/help.slint`, `ui/toast_window.slint`, `ui/components/form.slint` (FormScroll, SettingsFilter, FormSection,
  SettingRow, Segmented, SelectField, NumberStepper), the `Toast` part of `ui/components/feedback.slint`.
- `app/settings_binding.rs`, `app/help_binding.rs`, `app/toast_binding.rs`, `app/controller/settings_ctl.rs`,
  `app/controller/toast_ctl.rs`, parts of `app/controller/archive_ctl.rs`, `app/controller/panel_ctl.rs` (settings
  saver), `app/main.rs:606-618, 665`, `app/wording.rs:565-581`, `app/settings.rs` (ranges),
  `crates/snipdeck-portable/src/folder.rs:32-65`, `backup.rs:314`.
- Tests looked at for coverage: `crates/snipdeck-app/tests/settings_window.rs` (test names and the tests named
  below), `toast_texts.rs`; grep of `crates/` and `tools/` for each symbol in a finding.

Wiring check: every `callback` on `SettingsPage` (75), `HelpWindow` and `ToastWindow` was matched by script against
the `on_*` calls in the bindings. Each is wired exactly once; `close_requested` on Settings has the page callback and
the window X by design. Every `in` property is set from Rust. The `in-out` properties `erase-open`, `erase-text`,
`forget-key`, `master-mode` and `import-install-triggers` are UI state and are never set from Rust (see finding 1).

`python3 scripts/i18n.py check --strict` in the snapshot: exit 0, no output.

Not verified: nothing was run (no cargo, no running window). Every claim about focus, what a screen reader says,
or what is on screen is from reading the code. Windows-only behaviour (minimised windows, the non-activating toast
window, UNC backup folders) is unverified. `ui/master_password.slint`, `ui/components/hotkey_recorder.slint`,
`hotkey_health.slint` and `doctor.rs` were not read in full this round. Branches perf-lag and symbols-math-runes
are not on the remote and could not be checked.

Open branches: template-help (#34), boards-manage (#36), boards-drag and ci-split (#38) do not touch any file named
in the findings. dropdowns (#37) changes only `ui/components/form.slint` (SelectField becomes a PopupWindow);
NumberStepper is unchanged there. edge-polish has no merge base with the snapshot; by content it is older (it has
no `recent-off-ask`, no `install_triggers`) and fixes none of the findings.

## Earlier findings: status

| id / title | status | evidence |
|---|---|---|
| SET-1 every page action re-read the start-up entry | fixed | `app/settings_binding.rs:1374-1380` `act` no longer reads it; tests `a_page_action_does_not_reread_the_start_up_entry`, `the_start_up_entry_is_read_once_...` |
| SET-2 half-open asks and forms survive close and reopen | fixed, one residue | `ui/settings.slint:579-592` `reset-asks`; `settings_binding.rs:1384-1390`; test `closing_the_page_drops_open_forms_and_old_refusals`. Residue: the import triggers switch is not reset (finding 1) |
| SET-3 old refusal and conflict lines shown on the next visit | fixed | `settings_binding.rs:1384-1390` `clear_stale_messages`, called from `opened()` |
| HELP-1 checks ran on the UI thread | fixed | `app/help_binding.rs:159-340` worker threads with tickets |
| HELP-2 a Guide link that fails to open says nothing | fixed | open failure raises the `LinkNotOpened` toast |
| HELP-3 Rebuild dialog still open on the next visit | fixed | `set_rebuild_open(false)` on open |
| HELP-4 Rebuild with the backup gone did nothing | fixed | `rebuild_target` kept; a missing file raises `RestoreFailed` |
| HELP-5 check labels and details English only | fixed | `check_label` / `check_detail` through `DoctorTexts` |
| TOAST-1 toast window shown on top of a window that shows the toast | fixed | `app/toast_binding.rs:80` |
| TOAST-2 toast button label not translated | fixed | `app/wording.rs:565-581` |
| final.md #2 chosen backup folder ignored (Settings part) | fixed | `open_backups_folder` uses `self.backup_folder()`; test `open_backups_folder_opens_the_chosen_backup_folder`. The `paths.rs` part is data.md #9 |
| final2.md | no finding in this area | by title |

## New and still-open findings, most severe first

### 1. medium: the "install these triggers" choice carries over between imports, and the switch can disagree with what is done

`crates/snipdeck-app/src/settings_binding.rs:1953-1973, 2014-2022`, `crates/snipdeck-ui/ui/settings.slint:399, 1995`, `crates/snipdeck-app/src/controller/settings_ctl.rs:768-770, 829`

- **Scenario:** (a) The user imports their own file with the switch on. Later they preview a file from someone
  else. The switch is already on, and Import installs that file's typed triggers without a fresh choice. (b) The
  user turns the switch on, then presses Cancel. On the next preview the switch still shows on, but the controller
  flag is off, so Import installs no triggers and says nothing.
- **Evidence:** the controller flag `archive.install_triggers` is set to false only in `import_cancelled` (`:2019`).
  `import_confirmed` (`:1953-1973`) does not reset it, nor does `clear_stale_messages` (`:1384-1390`), which drops
  the preview when Settings is reopened. The Slint property `import-install-triggers` occurs only at its declaration
  (`:399`) and the switch binding (`:1995`): `reset-asks` (`:579-592`) does not reset it, `render_import` never sets
  it, and Cancel does not reset it. `finish_import` reads the flag at `settings_ctl.rs:829`. The doc on the field
  (`archive_ctl.rs:125-127`) says "Off unless the user turned it on in the preview".
- **Why tests miss it:** no test under `crates/` or `tools/` mentions `set_install_triggers` or
  `import-install-triggers`; the import tests run one import each.
- **Fix direction:** keep one source of truth. Reset the controller flag and the page property whenever a preview
  opens (or ends, by any path), and have Rust set the page property with the preview.
- **Open branches:** not fixed on any (files untouched; edge-polish predates the flag).
- **Verified by:** second read of all eight occurrences of the two names in the snapshot. Not run.

### 2. medium (runtime unverified): a toast is shown nowhere the user can see while the Main window or Settings is minimised

`crates/snipdeck-app/src/main.rs:610-618`, `crates/snipdeck-app/src/toast_binding.rs:80`

- **Scenario:** the Main window is minimised to the taskbar and the Panel is hidden. The user saves the selection
  with the capture shortcut, or the daily backup fails. The toast is drawn only inside the minimised window. The
  "Saved" toast with Undo and Edit, or the danger toast, is never seen.
- **Evidence:** the toast window shows only when `!panel_visible && !(self.others)()`. `others` is
  `is_visible()` of Main or Settings. Slint's `is_visible()` stays true for a minimised window. `is_minimized` is
  used only in `binding.rs:1439` and `native_window.rs`, not here. The same test also leaves Help out: with only
  Help open, the toast shows in Help and in the toast window at once.
- **Why tests miss it:** the toast tests pass a closure for `others`; no test minimises a window.
- **Fix direction:** count a window only when it is visible and not minimised; include Help, or stop drawing the
  shared toast in Help.
- **Open branches:** not fixed (edge-polish `main.rs:425-428` has the same test).
- **Verified by:** second read of the closure and a grep for `is_minimized` in `app/`. Behaviour of a minimised
  window on Windows not run.

### 3. low: toasts shown in Settings and Help have no action button and do not pause

`crates/snipdeck-ui/ui/settings.slint:2176-2185`, `crates/snipdeck-ui/ui/help.slint:557-566`

- **Scenario:** Settings is open and the Panel is hidden. The user captures a selection with the shortcut, or
  deletes from another path that offers Undo. The toast appears in Settings without Undo or Edit, and the toast
  window is held back because Settings is visible (finding 2's test). The same holds for "Open log" and "Switch to
  manual". Resting the pointer on the toast does not hold it, as it does in Main, the Panel and the toast window.
- **Evidence:** both `Toast` uses set only `text`, `kind`, `phase` and `dismissed`. `undo-label`, `edit-label` and
  `hover-changed` exist on `Toast` (`components/feedback.slint:114-126`) and are wired in `main_window.slint:3101-3111`
  and `toast_window.slint:44-49`. The cap is `480px`, not `480px * SystemLook.text-scale` as in
  `toast_window.slint:27`, so at 225 % text a long toast wraps to many lines.
- **Why tests miss it:** the Settings and Help tests read `toast-text` only.
- **Fix direction:** give both windows the same toast wiring as Main (labels, undo, edit, hover), and scale the cap.
- **Open branches:** not fixed.
- **Verified by:** grep of the three property names over `ui/`. Not run.

### 4. low (runtime unverified): Help replaces the checks list on every redraw, so keyboard focus on a Fix button is lost

`crates/snipdeck-app/src/help_binding.rs:545-560`, `crates/snipdeck-ui/ui/help.slint:172-176`

- **Scenario:** a keyboard user tabs to "Back up now" in Troubleshooting and presses Enter. The backup raises a
  toast, the toast redraws every window, and Help gets a new `checks` model. The rows are built again and the
  focused button is gone; the next Tab starts from somewhere else. Any other redraw while Help is open (a clipboard
  capture, a toast phase) does the same. "Check again" also disables itself while it has the focus, and the list is
  empty while "Checking…" shows.
- **Evidence:** `sync` calls `window.set_checks(model(...))` with a new model each time, outside any comparison;
  the shortcuts and tips models are cached. A `for` over a replaced model re-creates its elements. The comment at
  `help_binding.rs:63` says the button "keeps the focus". The summary line ("Checking…", "Everything checks out.",
  "N of the checks need a look.") is plain text with no live region, so a screen reader user is not told the run
  ended.
- **Why tests miss it:** the Help tests read the model's rows; none holds focus across a redraw.
- **Fix direction:** set the model only when the rows differ (or update rows in place with `set_row_data`); mark
  the summary line as a polite live region.
- **Open branches:** not fixed (edge-polish `help_binding.rs:397` is the same).
- **Verified by:** second read of `sync`. Focus loss itself not observed in a running window.

### 5. low: opening Settings while it is already open throws away an open import preview, password form or Erase form

`crates/snipdeck-app/src/settings_binding.rs:2884-2894`

- **Scenario:** the user has an import preview open, or has typed the current and new master password. They click
  the tray's Settings entry, "Open Settings" in Help, or the Main window's Settings button to bring the window
  forward. The preview closes, or the typed form is gone.
- **Evidence:** the open closure runs `window.invoke_reset_asks()` and `binding.opened()` (which calls
  `clear_stale_messages`, `state.import = None`) every time, without asking whether the window was already visible.
- **Why tests miss it:** `the_main_windows_settings_button_opens_the_page_once_and_shows_it_again` reopens a page
  with nothing open in it.
- **Fix direction:** reset only when the window was hidden; when it is already up, only raise it (and jump to the
  section if one is pending).
- **Open branches:** not fixed.
- **Verified by:** second read of the closure and of `reset-asks`. Not run.

### 6. low: every Settings open lists the backup folder and opens the newest backup on the UI thread

`crates/snipdeck-app/src/settings_binding.rs:1405-1430`

- **Scenario:** the backup folder is on a network share that is slow or offline. Opening Settings freezes the app
  until the share answers or times out. The same happens after "Back up now", a change of "Daily backups to keep"
  and Erase.
- **Evidence:** `refresh_backups` calls `list_backups` and `backup::newest_readable`
  (`crates/snipdeck-portable/src/backup.rs:314`, which opens archives until one reads) synchronously. It is called
  at bind, in `opened()` and after each backup change. Restore, export and the Help checks already run off the
  thread.
- **Why tests miss it:** tests use a temp folder.
- **Fix direction:** read the list and the newest file's counts on the archive worker and draw when it returns.
- **Open branches:** not fixed.
- **Verified by:** second read of the function and its callers. Timing not measured.

### 7. low: after a language change, text worded in Rust stays in the old language until it next changes

`crates/snipdeck-app/src/settings_binding.rs:2160-2163, 2318, 2511-2545, 1519-1522`

- **Scenario:** the user switches from English to German in Settings. The page turns German, but the "Follow
  Windows" entry in the language list, a shortcut row's failure note and a stored conflict line stay English until
  the app restarts or that value changes.
- **Evidence:** `set_languages` runs once at bind with `invoke_follow_windows_text()`. `render` sets Rust-worded
  strings only when the view `differs` from the previous one, and the view does not include the language.
  `hotkey_conflicts` stores the translated sentence, not its cause. `on_language_chosen` calls
  `language::apply` and nothing clears the cached view.
- **Why tests miss it:** `the_import_problems_follow_the_selected_language` cancels and asks again after the
  switch; no test changes the language with a note on screen.
- **Fix direction:** on a language change drop the cached view and set the language list again; store the conflict
  as data and word it in `render`.
- **Open branches:** not fixed (edge-polish `settings_binding.rs:1690` sets the list once too).
- **Verified by:** second read of `render`, `set_conflict` and the language callback. Not run.

### 8. low: two counts have no plural form, and two sentences are built from translated pieces

`crates/snipdeck-ui/ui/help.slint:176`, `crates/snipdeck-ui/ui/settings.slint:1281, 1947`, `crates/snipdeck-ui/ui/help.slint:541`

- **Scenario:** one check fails: Help says "1 of the checks need a look." Recent holds one copy: Settings says
  "Recent holds 1 copies." In Polish or Arabic the number forms are wrong for most counts. The import preview line
  and the Rebuild dialog body join "{n} items will be added" with "in {n} lists" by `+ " " +`, which fixes the word
  order for every language.
- **Evidence:** `@tr("{} of the checks need a look.", root.problems)` and `@tr("Recent holds {} copies. ...",
  root.recent-count)` have no `|` plural pair, unlike the strings beside them. `i18n.py check --strict` passes
  because it checks the catalogue, not whether a counted string has forms. recent3.md #11 reports a different
  joined string (the backup row).
- **Why tests miss it:** tests use counts above one in English.
- **Fix direction:** give both strings plural forms; make each joined line one string with two placeholders.
- **Open branches:** not fixed.
- **Verified by:** grep of both strings; i18n check run in the snapshot.

### 9. low: Esc on "Delete what Recent has kept?" closes the whole Settings window

`crates/snipdeck-ui/ui/settings.slint:643-659`

- **Scenario:** the user turns Recent off, sees the question about the kept copies and presses Esc to back out.
  Settings closes. On the next open the question is gone (reset by `reset-asks`) and the switch is unchanged, so
  nothing is lost, but every other ask on the page closes on Esc and this one does not.
- **Evidence:** the Esc chain tests `import-open`, `import-choosing`, `erase-open`, `master-mode`,
  `clear-recent-ask` and `picker-recents-asking`. `recent-off-ask` (`:472`, shown at `:1279`) is not in it.
- **Why tests miss it:** `escape_closes_the_erase_question_before_anything_else` and the master form test cover
  their own forms only.
- **Fix direction:** add `recent-off-ask` to the branch that closes the small asks.
- **Open branches:** not fixed (edge-polish has no such ask).
- **Verified by:** second read of the chain and all uses of the property. Not run.

### 10. low: one key on "Daily backups to keep" deletes daily backups at once, with no way back

`crates/snipdeck-ui/ui/components/form.slint:575-686`, `crates/snipdeck-app/src/settings_binding.rs:1976-1989`

- **Scenario:** focus is on the stepper, set to 30. The user presses Home (or Page Down) meaning to scroll the
  page. The value jumps to 1 and 29 daily backups are deleted. A toast gives the count; there is no undo.
- **Evidence:** NumberStepper maps Home/End to min/max and PageUp/PageDown to large steps, and each step calls
  `stepped`, which reaches `set_backups_keep` (`settings_ctl.rs:336-345`), which prunes immediately. Applying at
  once is the recorded DATA-17 decision; the weekly and monthly copies are kept. The finding is the single-key
  jump on a destructive value, not the decision.
- **Why tests miss it:** `backups_to_keep_is_what_the_prune_keeps` checks that the prune happens.
- **Fix direction:** prune when the value is lowered only after the stepper loses focus or after a confirm that
  names the count; or drop Home/End for this stepper.
- **Open branches:** not fixed (dropdowns leaves NumberStepper as it is).
- **Verified by:** second read of the stepper keys and the callback path. Not run.

### 11. info: small leftovers

- `crates/snipdeck-ui/ui/settings.slint:306`: the comment on the text-size index lists fewer sizes than the seven offered.
- `crates/snipdeck-ui/ui/settings.slint:1551`: the Privacy text names `%LOCALAPPDATA%\Snipdeck` although the data
  folder can be elsewhere (portable build, chosen folder).
- `SettingsFilter.query` is cleared only when a section jump is pending (`settings_binding.rs:2896-2901`), so a
  search typed last time still filters the page on the next open.
- Dates from Rust are ISO (`date.to_string()`: backup rows, last backup, `set_rebuild_date`) while the property
  comment shows "17 Oct 2026".

## Dropped after second look

- `folder_risks` doing disk IO on each redraw: it only parses the path (`folder.rs:32-65`).
- Settings lost on quit inside the save delay: `flush_settings` runs at exit (`main.rs:665`).
- Recent and Trash limits deleting at once like backups: they apply at the next copy or maintenance run.
- A callback wired twice: an artefact of the script joining files; each is wired once.
- Toast window buttons not reachable by keyboard: already UX-22.
- "Last backup" line mixing two files: already recent3.md #8.
- Stepper ranges in Slint against the sanitise ranges in `settings.rs`: they agree (5-600 s, 1-240 min, trash and
  backup limits passed in from Rust).

## Clean areas (checked, nothing found)

- Callback and property wiring for the three windows: each wired once, nothing left unset.
- Persistence: every toggle and choice goes through `update_settings`, the debounced saver and the exit flush;
  `each_toggle_writes_settings_json_after_the_quiet_time` covers the toggles.
- Help checks off the UI thread with stale-result tickets; Rebuild flow and its missing-file path.
- Toast timeline: action dispatch (`toast_action`), timer claim, translated labels.
- Segmented and SelectField keyboard handling and accessible roles as written (not run).
- Translation catalogue: `i18n.py check --strict` passes.
