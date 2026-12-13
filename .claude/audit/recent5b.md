# Audit 5: recent changes, pass B (PRs #123-#180)
Snapshot dfa50fd7. Method: read from source only (no cargo, no app run; every UI statement is "read from source", every Windows statement "unverified on Windows"). Triage by risk: read in full the palette copy/export and shades/contrast code (#171, #177), the drop-down window host (#129, #135, non-test part to line 600), the backups UI diff (#174), the help tooltip diff and the tooltip host (#175), the Ctrl+Shift+R diff (#167), the press queue (#168), the Main query debounce (#130); sampled the fix batches by commit list. Not read: the polish sweeps (#140, #145-#151), z-order (#163), Styles spacing/font (#164, #166, #169), icons scroll (#165), opaque popups (#172), detail scroll (#176), blind-3/blind-4 batches beyond the items below.

## Earlier findings
| Id | Title | Status | Evidence |
|---|---|---|---|
| recent-b 3 | Quick box clears its text before the save is known to have worked | fixed | `crates/snipdeck-ui/ui/components/quick-add.slint:34, 66-72, 79-86` (`keep-ticks` compared before `reset()`); host raises it when it did not take the text: `crates/snipdeck-app/src/binding.rs:1521-1556`, `main_binding.rs:1476-1509` (Panel and Main both) |
| recent-b 4 | Panel Tags menu "New tag…" with several rows selected tags one row | fixed | `crates/snipdeck-app/src/controller/panel_select.rs:465-472`: the row is offered only for `items.len() <= 1` |
| recent-b 5 | Tab with a selection inside one line replaces it with four spaces (info) | unchanged, by design | pinned by a test in audit 4; not re-read |
| recent 4 | Styles editor text thrown away on leaving the Symbols tab | fixed | `crates/snipdeck-app/src/symbols_binding.rs:61-72`: `opened` clears only `query` and `selected`; the editor state stays |
| recent 5 | Styles editor rebuilds 14 styled copies on every caret move | partly | `symbols_binding.rs:179-195`: no rebuild when the previewed text is unchanged (caret moves). A selection drag still rebuilds per step, and each call copies the preview (`to_owned`); no length cap. Low |
| recent 10 | Panel click settings do not apply to Recent rows | fixed | `crates/snipdeck-ui/ui/panel.slint:2968-2975` (`route-clicks: true`, `pull-on-click`, `pull-on-double`, `clicked => recent-clicked`) |
| recent 17 | `paste_create` / `submit_fill` called only by tests | open (low), re-verified | `crates/snipdeck-app/src/controller/create_ctl.rs:72`, `use_ctl.rs:492`; grep for `.paste_create(` and `.submit_fill(` outside tests finds nothing (the windows call `paste_begin`, `binding.rs:1622`) |

## New findings
No critical, high or medium finding in the code read.

### recent-b 1. [low] Main search: Enter within 120 ms of a short CJK/Thai term uses the first hit of the previous query
- Where: `crates/snipdeck-app/src/main_binding.rs:1121-1145` (debounce, `QUERY_DEBOUNCE` 120 ms at `:3074`), `crates/snipdeck-ui/ui/main_window.slint:1660-1671` (Enter in the search field acts on row 0).
- Scenario: the field holds "abc" with hits shown; the user adds a one- or two-character CJK word and presses Enter at once. The controller has not run the new query yet (`is_slow_query` delayed it), so `root.act(use, 0)` pastes the first hit of "abc", not of what the field says.
- Why tests miss it: `query_debounce_tests` cover the timer and the stale-field guard, not an action inside the wait.
- Fix for the class: any act taken from the search field must run on the query the field shows. In `on_query_changed`'s owner keep the pending query; add a `flush_query()` that stops the timer and calls `main_set_query` when one waits, and call it first in the Main `act` path (the `on_act`/row-action handlers) and in `section_selected`. Test: set a slow query, do not advance time, send the use action, assert the item used is the new query's first hit (or nothing when it has none).
- Second look: needs Enter inside 120 ms after an IME commit, which is rare by hand; kept low. Effort S.

### recent-b 2. [low] Palette "Export …" does nothing and says nothing when the machine has no file dialog
- Where: `crates/snipdeck-app/src/binding.rs:631-635` (`let Ok(prepared) = prepared else { return; }`), `crates/snipdeck-app/src/controller/palette_ctl.rs:171-174` (`SaveOutcome::Unavailable`, no toast).
- Scenario: on a build without a file picker the three Export rows close the menu and nothing else happens. On Windows the picker is always there (unverified on Windows), so this is the Linux/dev build only.
- Fix for the class: one rule for every Save-dialog door (icon save, palette export): `Unavailable` shows the same toast as `Failed`, or the rows are left out of `choose_menu_view` when `file_picker()` is `None` (`panel_select.rs:475-490`). Test: controller with no picker, `choose_palette(6)` gives a toast or the menu has no Export rows. Effort S.

### recent-b 3. [low] Palette export: the toast is the icon one, and the suggested file name passes Windows device names
- Where: `crates/snipdeck-app/src/controller/symbol_ctl.rs:471-475` (`ToastMessage::IconSaved` for a palette file too; check its words read right for a palette in all six languages), `crates/snipdeck-colour/src/palette.rs:155-172` (`file_stem` keeps `CON`, `NUL`, `COM1`…, and has no length cap for a long list name).
- Scenario: a palette list named "CON" suggests `CON` in the Save dialog; Windows refuses the name there (unverified on Windows), so no data is lost, the user just has to retype.
- Fix: in `file_stem`, prefix a reserved device name with `palette-` and cut the stem at about 100 characters on a char boundary; add both cases to its tests. Effort S.

### recent-b 4. [info] Palette "Copy all" and "Export" take the whole list, not what a search or filter shows
- Where: `crates/snipdeck-app/src/panel.rs:831-850` (`palette_items` reads `list_items()`), used by `palette_ctl.rs:32-41`.
- Sensitive items are left out (`:840`), which is right. With a search typed in the Panel the strip and the menu still act on every colour of the list. Looks deliberate (the strip is the list's palette); noted so the owner can say.

### recent-b 5. [info] Contrast grid figures are small text drawn in the pair's own colours
- Where: `crates/snipdeck-ui/ui/components/contrast-grid.slint:86-112`: the ratio and code are `Type.xs` in `c.fg` on `c.bg`, so on a failing pair the figures are as unreadable as the pair. The screen-reader text (`accessible-label: c.speak`, `:83-84`) is complete. A sighted user reads a low pair only with effort; the "Aa" sample is meant to show that, the figures are not.
- Fix direction: draw the ratio and code in the better of black/white on `c.bg` (the helper the Colours tab uses for its marks), keep "Aa" in `c.fg`. Effort S.

## Checked and found sound (code)
- Palette menu index mapping: `choose_palette` (`palette_ctl.rs:79-101`) against the row order of `choose_menu_view` (`panel_select.rs:475-490`); no underflow (the earlier branches return for every smaller index). Shades rows and `choose_palette_shades` both index `palette_items()`.
- Export write path: `finish_icon_save` (`symbol_ctl.rs:450-480`) writes through a temp file and rename (`write_new_file`, `:589-607`); the extension is added only when missing and never lands on an existing file the dialog did not ask about (`without_clobbering`, `:574-587`). The path comes only from the Save dialog. PNG size is bounded (`palette.rs:298-310`, about 2048 px a side).
- Export text: GPL and TXT titles are folded to one line (`palette.rs:234, 261`); JSON and Tailwind names are escaped (`:146-149`); SCSS names are made unique after the digit prefix (`:93-108`).
- `Effect::SavePalette` is asked only in `act_effects` (`binding.rs:651-659`); the one producer, `choose_item_menu_as`, is reached through `item_menu_chosen` (`binding.rs:593`). Main ignores it by design (`main.rs:1125`); the palette menu is a Panel menu.
- Contrast grid state `panel_grid` is cleared on viewer open/close, dock, lock, list change (`controller.rs:1326, 1352, 1495`, `dock_ctl.rs:401`, `lock_ctl.rs:703`, `panel.rs:812, 818`, `panel_ctl.rs:216`); a palette that is gone gives `None` (`palette_ctl.rs:111-113`).
- Tooltips: every window with tooltip-bearing controls has a `TipLayer` (board/list managers, four editors, Help, Main, Onboarding, Panel, Settings, Fill form); the windows without one (Picker, Unlock, toast, suggest hint, drop-down) use no `IconButton`/tooltip. Tips are asked on hover or keyboard focus and Esc closes them (`components/tip-host.slint:5-8, 73-78, 83-101`).
- Backups UI (#174): the new "newest" strings are in all six `.po` files; the button keeps a distinct accessible name in both states (`settings.slint:1876-1883`).
- Ctrl+Shift+R (#167): handled in the window's `capture-key-pressed` (`main_window.slint:1629, 1673-1685`), so it works from the search field and the lists; listed in the shortcut catalogue and the command palette (`commands.rs:275`, `shortcuts.rs`).
- Drop-down windows: every window that holds a `SelectField` is served (`settings_binding.rs:3303`, `list_manager.rs:149`, `main_binding.rs:936, 989`, `editor_binding.rs:314`, Panel `binding.rs:1150`); `board_manager.slint` only imports the field. A failed window or show answers the field with -1 (`dropdown_window.rs:476-480, 541-551`).
- i18n: `python3 scripts/i18n.py check --strict` exits 0; an independent read of the six `.po` files finds no missing or empty entry, no fuzzy flag and no placeholder-count mismatch (2018 template strings). Entries equal to the source are format-only strings (`{} - Snipdeck`, a colour example, `PNG, {} × {}, {}`).

## Dropped candidates
- `&self.text[self.sel]` in `styles_editor.rs:68-70` panicking on a byte offset inside a character: `select` and `typed` clamp to char boundaries (`:53-64, 199-212`).
- `index - files - PaletteFile::ALL.len()` underflow in `choose_palette`: not reachable, see above.
- Viewer actions acting on the palette's first item while the grid is shown (`ViewerView.item = first.id`): the viewer has only Close, scroll keys and reveal, and `masked` is false.
- Panel-toggle press queue losing a press (`presses.rs`): `push`/`take` are a counted swap; a press after `take` posts again.
- "The first {} of {} colours." as a plural problem: the total is always above 6.

## Not verified / what a Windows run must check
- Drop-down windows (#129, #135): placement under and over the field at the screen edge and on a second monitor at another scale, close on parent move/scroll/click/Alt+Tab, Tab and Shift+Tab leaving the list, keyboard going back to the Target from the Panel, high contrast and text scale copied to the list. All unverified on Windows; `dropdown_window.rs:600-775` (finish, wire, tests) not read.
- Palette export on Windows: the Save dialog's filter and default extension per kind, a reserved or very long list name, the toast wording after a palette save.
- Panel toggle spam (#168) and panel z-order (#163): behaviour under a held hotkey and a full-screen app, Windows only.
- Running-UI claims above (tooltip placement, contrast grid legibility, backups button widths in German/French) are read from source, not measured.
- Not read at all: polish sweeps, #164-#166, #169, #172, #176 and most of the blind-3/blind-4 batches; a regression there would not have been seen by this pass.

## Files read
`controller/palette_ctl.rs`, `controller/symbol_ctl.rs:440-607`, `controller/panel_select.rs:455-600`, `controller/panel.rs:500-530, 800-830`, `binding.rs:590-700, 940-1008`, `main_binding.rs:930-990, 1112-1165, 3070-3085`, `symbols_binding.rs:55-200`, `styles_editor.rs:45-100, 195-213`, `presses.rs`, `dropdown_window.rs:1-600`, `panel.rs:810-850` (app); `snipdeck-colour/src/palette.rs`, `palette_grid.rs`; `ui/components/quick-add.slint:30-100`, `palette-strip.slint`, `contrast-grid.slint`, `item-viewer.slint:40-170`, `tip-host.slint:1-170`, `ui/panel.slint:2940-2975`, `ui/main_window.slint:1011-1026, 1640-1690`; diffs of #167, #171, #174, #175, #177 (wording and menu texts); the six `.po` files (scripted read).
