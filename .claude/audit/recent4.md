# Audit 4: recent
Snapshot c7e8365d. Method: re-read each recent3 finding's site in the snapshot; then read the newest feature merges of 9168f077..c7e8365d: styles editor (#112: `styles_editor.rs`, `symbols_binding.rs`, `symbols.slint`, `panel.slint` diff), find bar (#108: `find-bar.slint`, `editor_binding.rs` find/replace wiring, `long_text.rs`), section Reset and the new settings fields (`settings.rs` diff, `settings_binding.rs`), palettes store step (#113 migration v18, only as far as foreign keys). No cargo, no app run: every UI claim is "read from source". `python3 scripts/i18n.py check --strict` in the snapshot: exit 0. Checked against `ctx/pr119.diff`, `ctx/pr121.diff`, `ctx/reconcile.md`: none of the new findings is covered there.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M19 / recent 1 | Viewer text labelled "Content" | fixed | `ui/components/item-viewer.slint:198-199` role text, no label |
| M20 / recent 2 | Viewer re-decodes the PNG on every sync | fixed | `controller/main_ctl/detail.rs:266-282` `viewer_pics` cache keyed by (id, updated_at) |
| M17 / recent 3 | HC sidebar focus ring invisible on selected row | fixed | `ui/components/sidebar-item.slint:122` ring is `text-on-selected` in HC |
| M18 / recent 4 | HC Cards cursor row is a 2 px bar only | fixed | `ui/components/item-card.slint:939` 2px border on the HC cursor row |
| recent 5 | Viewer has no Tab trap | fixed | `item-viewer.slint:63-64, 154` Backtab kept, last stop returns to the viewer |
| recent 6 | Single-click mode: double-click uses three times | fixed | `main_window.slint:2900, 3063` `double-click-uses: !click-uses`; `item-card.slint:949` |
| recent 7 | Two quick resizes reset the size | fixed | `controller/panel.rs:955-961` clears `last_grip` when the size changed |
| recent 8 | "Last backup" mixes two files | fixed | `settings_binding.rs:1348-1361` date, size, count from `last_backup` |
| recent 9 | Viewer secret stays revealed on focus loss | fixed | `item-viewer.slint:50-54` `changed has-focus` resets `held` and calls `reveal(false)` |
| recent 10 | Panel click settings skip Recent rows | open (low) | `ui/panel.slint:2800-2830` `rcard` has no `route-clicks`; `use` calls `recent-used` directly |
| recent 11 | Backup row label joins a translated adjective | fixed | `ui/settings.slint:1771-1774` one string per kind |
| recent 12 | Viewer has no sideways keyboard scroll | fixed | `item-viewer.slint:82-89` Left/Right move `content-x` |
| recent 13 | `held_after_release` waits up to 1 s on caller's thread | open (low, unverified on Windows) | `snipdeck-platform/src/pipeline.rs:384-391`, `snipdeck-app/src/selection.rs:75` unchanged |
| recent 16 | Revealed secret cut three ways | fixed | no `take(PREVIEW_CHARS)` left in `controller/` |
| recent 17 | `paste_create`/`submit_fill` test-only | open (low) | `controller/create_ctl.rs:70`, `use_ctl.rs:453`: no non-test caller found by grep |
| recent 19 | `first_row_of` u32 underflow | fixed | `crates/snipdeck-ui/tests/panel.rs:178-180` `saturating_sub`, `checked_sub` |
| recent 14 | Recent list and Picker cursor use the selection fill | not re-checkable | not re-read in the time box (panel / ux auditors own these files) |
| recent 15 | Recent does not keep its place on a new copy | fixed (per record) | reconcile.md DONE: 6ad28d7b, 1e7da867 "cursor stays on its entry"; code not re-read |
| recent 18 | Docs drift | not re-checkable | not re-read; README.md:95 still says of the Styles tab "Click one to paste it" (release-prep refresh is an open item in reconcile.md) |
| recent 20 | Leftovers (info) | not re-checkable | not re-read |

Tally: 13 fixed (1 by record only), 3 open (all low), 0 partly, 0 regressed, 3 not re-checked.

## New findings

### recent 1. [high] Find: the second Enter replaces the found match with a line break (item editor and Styles editor)
- Where: `crates/snipdeck-ui/ui/components/find-bar.slint:44` (`accepted(t) => { root.step(true); }`), `crates/snipdeck-ui/ui/editors.slint:956-959` (`place-selection` calls `content-field.focus()`), `crates/snipdeck-app/src/editor_binding.rs:688-691`; Styles: `crates/snipdeck-ui/ui/symbols.slint:172-175` (`changed select-ticks => { search.focus(); search.set-selection(..) }`), `crates/snipdeck-app/src/symbols_binding.rs:205-214, 270-281`.
- Scenario: Ctrl+F, type a word, Enter. The first match is selected and the keyboard moves out of the Find field into the text. The user presses Enter again for the next match (the habit from every other find bar): the multi-line field takes the key and the selected match is replaced by a line break. Same after Enter in "Replace with": the replace runs, the next match is selected, focus is in the text, and the next Enter deletes that match instead of replacing it. Shift+Enter (previous) has the same end.
- Evidence: the find field's Enter calls `step`; the host answers with `invoke_place_selection`, whose Slint side focuses the content field before selecting. Nothing gives focus back to the find field (`find-focus-request` only goes up in `open-find`, `editors.slint:922-924`, `symbols.slint:203-206`), and no key handler in the content field looks at `find-open` (only uses: `editors.slint:865, 901, 923, 1317, 1336`). In the Styles tab `panel.slint:1570` hands Enter to the editor on purpose.
- Why tests miss it: `editors_logic.rs:558` checks only that Find opens with the keyboard; `symbols.rs:1230` types once and presses Esc. No test presses Enter twice and reads the text.
- Fix direction: select without moving focus when the step came from the find bar (set the selection offsets only), or bump `find-focus-request` after the step; add a test "Enter, Enter leaves the text unchanged and selects match 2".
- Second look: re-read the whole path for both editors. `TextField.set-selection` alone (`text_field.slint:145`) does not move focus; the explicit `.focus()` calls do. I found nothing that returns focus. The harm is visible (the match vanishes, the count drops) and Ctrl+Z or not saving undoes it, so this is not silent loss; it stays high because the precondition is the normal gesture and it edits user text in two just-merged features. Not run: one minute in the app settles it; if focus does stay in the Find field, drop this.

### recent 2. [medium] Settings "Reset Shortcuts" changes the stored hotkeys but does not register them
- Where: `crates/snipdeck-app/src/settings_binding.rs:2504-2505`, `crates/snipdeck-app/src/settings.rs:1118-1121`, `crates/snipdeck-app/src/controller/panel_ctl.rs:35-38`.
- Scenario: the user changed the Panel hotkey, then presses Reset on Shortcuts. The page shows the default chords, but Windows still has the old ones: the shown hotkey does nothing and the old one still opens the Panel, until the next start (or Pause/Resume hotkeys). A default that another app holds is shown as fine, with no conflict line.
- Evidence: reset is `ctl.update_settings(|s| s.reset_section(i))`. `update_settings`' own doc says "Hotkey changes are not re-registered here". The normal path (`hotkey_recorded`, `settings_binding.rs:1643-1665`) calls `try_register` -> `host.apply_hotkeys` first; the only non-test callers of `apply_hotkeys` are `:652, :656`. Also in "Opening the Panel" reset, `panel_in_taskbar` is stored without `host.set_panel_in_taskbar` (`:2478-2481` does both). Unverified on Windows.
- Why tests miss it: `settings_window.rs:1171-1210` checks the stored values (theme, width) and that the buttons exist; the fake host's registered chords are not read.
- Fix direction: for section 0 call `apply_hotkeys(defaults)` and show refusals as conflicts; for section 3 call `set_panel_in_taskbar`.

### recent 3. [medium] One click on "Reset" in Privacy or Programs deletes the user's app lists, with no question and no Undo
- Where: `crates/snipdeck-app/src/settings.rs:1155-1166` (`no_history_apps`, `programs`, `no_paste_apps`), `crates/snipdeck-ui/ui/components/form.slint:222-228`, `crates/snipdeck-ui/ui/settings.slint:1280-1281, 1599-1600`.
- Scenario: a ghost "Reset" button sits in the section title. One click (or Enter on it) puts back the defaults: every app the user excluded from Recent history is forgotten (their copies are kept again), and every per-program paste key and "never paste" entry is gone. No confirm step, no toast, no Undo.
- Evidence: the button's `clicked` calls `reset-requested` directly; the handler is `update_settings(reset_section)`, which shows no toast. The other destructive rows on the same page ask twice (backup delete: "Press again to delete", `settings.slint:1830`).
- Why tests miss it: the reset test asserts the reset happens, not that it asks.
- Fix direction: press-again or a dialog for sections that hold lists (4, 5), or a toast with Undo that restores the previous `Settings`.

### recent 4. [low] Styles editor: the text is thrown away when the user leaves the Symbols tab
- Where: `crates/snipdeck-app/src/binding.rs:1192-1195`, `crates/snipdeck-app/src/symbols_binding.rs:60-71`.
- Scenario: the user writes several lines in Styles, switches to the Items tab to look something up, comes back: the editor is empty (and Undo is gone). It was fine for a one-line search box; the field is now a multi-line editor.
- Evidence: `symbols-toggled(true)` -> `Glue::opened` clears `query` and sets `editor = StylesEditor::default()`.
- Why tests miss it: tests open the tab once.
- Fix direction: keep the Styles text across tab changes (clear only the search of the other kinds).

### recent 5. [low] Styles editor: every caret or selection move rebuilds 14 styled copies of the text
- Where: `crates/snipdeck-app/src/symbols_binding.rs:165-178, 320`, `crates/snipdeck-ui/ui/symbols.slint:326-327`.
- Scenario: a long pasted text; dragging a selection calls `selection-changed` on every `caret` and `anchor` change, each one a full `rebuild` (`build_styles` makes 14 strings of the selection and a row model). No length cap on the field was found. Cost not measured.
- Why tests miss it: tests use short text.
- Fix direction: cap the preview length per row, or rebuild only when the selected text changes after a short delay.

## Dropped candidates
- Styles editor offsets (chars vs bytes): `TextField` uses byte offsets (`text_field.slint:124, 143-145`) and `StylesEditor::clamp` moves to character edges.
- Styles: host text and field text out of step for find counts: `query()` calls `editor.typed` on every edit (`symbols_binding.rs:74-80`); `put_back` sets both.
- Long text: Save loses the parts not shown: `whole_text` joins all parts with the field's text for the shown one (`editor_binding.rs:904-921`).
- Long text: a match across two parts: `step` cuts the selection at the part end by design; counts use `across_count`.
- New settings fields without migration: `start_board`, `panel_list`, `main_detail_width`, `running_notice_seen` are read by `field!` with defaults and clamped (`settings.rs`, test `detail_width_clamps_240_560_and_defaults_to_360`).
- Palettes migration v18 rebuilds `lists` while items cascade from it: foreign keys are off for the step (`snipdeck-store/src/migrations.rs:208-212`).
- New strings untranslated: `i18n.py check --strict` passes for all six languages; the Styles and find bar buttons have text or tooltips as names.
- Reset Appearance leaves the old language on screen: "Follow Windows" is documented to wait for the next start (`settings_binding.rs:2460`).
- Esc in the Styles editor closes the Panel: the text survives a hide (only `opened` clears it; see finding 4).

## Not verified
- Nothing was run. Finding 1 needs a one-minute check in the app; findings 2 and 3 are certain from the code path but the Windows registration state is unverified on Windows.
- Not read in the time box: fancy-text tables (`snipdeck-symbols/src/fancy.rs`), rail-one-gear, boards manage/drag, list manager, blind3 fix diffs, empty-state, onboarding changes, the `.po` content (only the strict check), release workflow. recent 14, 18, 20 were not re-read.
