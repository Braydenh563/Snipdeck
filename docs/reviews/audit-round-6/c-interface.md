# Audit: interface (area B), snapshot e370ee2

All findings are from reading Slint, Rust and the Slint 1.18.1 sources. Nothing was run. Items 1-3 should be confirmed with a UI test or on Windows.

## 1. Coverage

| File or flow | Read | Not read, and why |
|---|---|---|
| editors.slint: TagManager | 2713-3199, plus host main_binding.rs 560-770 and controller items.rs 621-960 | - |
| editors.slint: ItemEditor keys, footer, discard dialogs, IconPicker, EntityEditor | 1096-1300, 2040-2460 | most of the form body (audited earlier) |
| dialog, colour-picker, hotkey_recorder, template_field, item-viewer, feedback, form (FormScroll) | read | - |
| toast_window, suggest_hint, dropdown_window, template_fill, startup_failure, master_password | read | - |
| help.slint | 60-200, 300-460 | rest (strings and layout) |
| colours.slint | ChipGrid, ChannelField, popup menu, focus restore, saved section | drawing surfaces and format rows |
| main_window.slint | confirm dialog, nav menu, group colour dialog, row actions | the rest (audited repeatedly) |
| panel, picker, symbols | key handlers for Delete and Tab, grep-guided | most of the layout (audited repeatedly) |
| list_manager, board_manager, month_grid, quick-add, command-palette, lists-menu | read (list_manager/board_manager from the callbacks down; host main_binding/list_manager.rs) | - |
| onboarding.slint | 60-575 | struct header |
| settings.slint | 98-186 (ProgramList), 754-800 keys, 1990-2095 backup rows, 2370-2465 erase; section reset in settings.rs 1240-1330 | the other rows and pickers, PasteRuleList body, master password block, import preview markup (audited repeatedly) |
| (area A) portable: archive, limits, folder, dto, export, decoded, import; plan.rs 1-800 | read (not test modules) | plan.rs tests |
| (area A) importers: espanso 1-640, expander, textexpander, phraseexpress, beeftext 1-420, csvtable 1-260, copyq 1-330, folder 1-406, ditto 195-560, importers.rs 1-230 | read | backup.rs, check.rs, report.rs, error.rs, history importer: time |
| (area A) core: trigger.rs matcher, template.rs render and parts of parser, template/calc.rs 1-200; platform/cf_html.rs | partial | rest of the template parser, transform.rs, locale.rs, findings.rs |

## 2. Findings, worst first

### F1. Tags window: rows beyond the first screenful cannot be reached by keyboard (medium, S)
- **Where:** `crates/snipdeck-ui/ui/editors.slint:3135-3156` (the "Nest under" list in "Colour and place…", at most 4 rows), `:3096-3116` (nest dialog, at most 6 rows), `:2937-3052` (main tag list).
- **Steps:** have 4 or more tags. Sidebar "+" (New tag), then "Colour and place…", then Tab through the "Nest under" buttons.
- **What happens:** only "Top level" and the first 3 tags can be reached. Tab after the last one goes to the dialog's focus trap and back to the card. The nest dialog stops after about 5 tags. The main list stops after about one screenful, so the Rename, Nest, Colour and Delete buttons of later tags are unreachable. No arrow or Page key scrolls these lists.
- **Why:** they are `ListView`s, which only instantiate rows that start above the bottom edge (`i-slint-core/model/repeater.rs:392`, `while y < listview_height`). In the dialogs the height is exactly n rows, so row n+1 does not exist. Tab only walks existing items. Slint's std `ListView` has no key handling.
- **Should:** every tag is reachable by keyboard and by screen reader.
- **Why no test:** `editors_logic.rs` sets properties and invokes callbacks; no test tabs through a long tag list.
- **Smallest fix:** tag counts are small, so use a `Flickable` or `FormScroll` with a plain `VerticalLayout` in the three places. Slint already scrolls the focused button into view.
- **Test that would fail today:** TagManager with 12 tags and `options-open`; send Tab up to 20 times, pressing nothing, and assert that a button labelled with the 8th tag takes focus.
- **Disproof tried:** `try_scroll_into_visible` does not help, because a fully visible last button needs no scroll, and revealing a partly visible one still leaves the next row below the edge (about 4px).

### F2. Tag colour and group colour dialogs commit and close on the first arrow key (medium, S)
- **Where:** `components/colour-picker.slint:130-146` (arrows call `chosen`), `editors.slint:3081-3087`, `main_window.slint:4245-4249` (`chosen` closes the dialog and applies).
- **Steps:** Tags window, palette button on a tag, Tab to the swatches, press Right once to start browsing towards Amber.
- **What happens:** Blue is applied and the dialog closes. Each opening moves only one step (Home and End jump to the ends), and each step is a separate change in undo history. Reaching Amber from "No colour" takes four openings. The same applies to group colours in Main.
- **Should:** arrows move the choice; Enter, Space or a click applies and closes.
- **Why no test:** `colour_reselect.rs` covers clicks; `library_views_walk.rs` only opens the dialog.
- **Smallest fix:** in the two dialogs, give ColourPicker a "browse" mode (arrows move a local highlight, Enter or Space commits). The inline pickers in the editors are correct as they are.
- **Test that would fail today:** set `colour-index` to 0, focus the picker, send Right, assert the dialog is still open.

### F3. "Delete for good?" acts on a row number, so it can erase a different entry (medium, S)
- **Where:** `main_window.slint:1143-1184` (`ask(4, index)` keeps the index; `confirmed()` sends `item-action(delete-forever, target)`), `controller/main_ctl/items.rs:29-31` (resolves the index after `main_fresh()`), `main_window.rs:1780-1795` (with one row selected, `keys[index]` is used and the selection is ignored), `snipdeck-store/src/trash.rs:116` (Trash is sorted newest first).
- **Steps:** Main, Trash, select the second row, press Del; the confirmation opens. With the Panel open beside it, delete any item there. Go back and press "Delete for good".
- **What happens:** every Trash row has moved down one, so the row now at that index (the first one you had, not the one you asked about) is purged. This cannot be undone. The dialog body only says "The selected item is deleted for good", with no name.
- **Should:** the entry that was asked about is purged, or the dialog closes when the list changes.
- **Why no test:** tests confirm against an unchanged list. Nothing closes the dialog on a row change (only `dismiss-overlays` on window close).
- **Smallest fix:** capture the target keys when asking, as `set_chooser` already does for Move and Tags, and act on those.
- **Test that would fail today:** controller test: record the key at Trash row 1, trash another item, run `main_action(DeleteForever, 1)` as the dialog would, assert the recorded key is the one purged.
- **Limits:** needs a second window acting while the confirm is open, so it is rare. A multi-row selection is safe (it is by key). The list, tag and board delete confirms are index-based too (`main_window.slint:1175-1177`, `editors.slint:3171-3178`), but those deletes can be undone.

### F4. Holding Delete to clear a search goes on to delete items (low, S)
- **Where:** `panel.slint:1863-1871`, `picker.slint` (`Key.Delete && root.query == ""`). No handler checks `event.repeat`.
- **Steps:** type a query, press Home, hold Delete.
- **What happens:** once the query is empty, the repeats move the selected item to the Trash, then the next, and so on. The toast's Undo returns only the last (the rest are in the Trash and undo history).
- **Should:** a repeated key press never starts deleting items.
- **Fix:** ignore `event.repeat` in the item-delete branches (also Recent delete in Panel and Main, which is permanent).
- **Test:** dispatch a repeated Delete with an empty query; assert no `delete-requested`.

### F5. Deleting the last saved colour with the Delete key loses keyboard focus (low, S)
- **Where:** `colours.slint:1722` (saved `removed` has no last-item handling, unlike Recent at `:1618-1623`), `:1707` (the grid exists only while `saved.length > 0`).
- **Steps:** Colours tab, one saved colour, focus its swatch, press Delete.
- **What happens:** the focused grid is destroyed and nothing takes focus.
- **Fix:** mirror `recents-gone()` (move on to the format rows). Test: after that Delete, the format list has focus. Needs confirming how the Panel behaves with a destroyed focus item.

### F6. Tags window says "You can undo it" but offers no way there (low, S)
- **Where:** `editors.slint:3155-3165` (merge dialog), `:2860-2880` (key handler has no Ctrl+Z); the Undo toast is raised for Main, which the Tags window covers in part.
- **Steps:** merge or delete a tag, press Ctrl+Z.
- **What happens:** nothing in the Tags window; the user must find Main's toast in its few seconds, or close and use Ctrl+Z in Main.
- **Fix:** handle Ctrl+Z in TagManager through the existing history undo, or show the toast there as Manage boards does. Test: Ctrl+Z in TagManager raises an undo request.

## 2b. Area A (untrusted input and round trip) and the remaining area B files

All read from source; nothing was run.

### A1. Settings "Import" drops items whose text repeats an earlier item in the same file (medium, S)
- Where: `crates/snipdeck-portable/src/decoded.rs:194-212` (`seen` starts with the library's hashes and then also collects the file's own), chosen by `crates/snipdeck-app/src/archive_job.rs:375-380` for every Import (SingleBoard + SkipDuplicates). The content hash ignores title, tags, trigger, list and the sensitive flag.
- Steps: keep the same text in two lists, or under two titles or two triggers. Settings, Export library. On an empty library, Import that file (or import an Espanso/Beeftext file with two entries with the same replacement).
- Happens: only the first arrives. The second one's title, list place, tags, pin and trigger are gone. The preview says "1 already in your library, skipped" (`settings.slint:2280`), which is false on an empty library and does not say which.
- Should: skip only what the library already holds; at least never merge entries that differ in trigger or title.
- Try to disprove: Restore (backups folder) keys on placement and keeps both, and SPEC names it as the way to move PC (DATA-20); but Export then Import is offered in the same page, and foreign imports have no Restore at all.
- Why no test: `tests/archive_roundtrip.rs:217,260` asserts SkipDuplicates as intended with a library that already holds the items; no test imports two equal-text items into an empty one.
- Fix: in `keep_flags`, compare with `known.hashes` only, or key the in-file set on (hash, title, trigger).
- Failing test: two equal-text items with different titles and triggers, export, import into an empty store, assert 2 items and 2 triggers.

### A2. Beeftext import brings disabled combos in with a live trigger (medium, S)
- Where: `crates/snipdeck-portable/src/importers/beeftext.rs:255-270` reads only snippet/text, name, group, keyword; `enabled` is skipped.
- Steps: in Beeftext untick a combo (for example an old address, or an old password reply), export, import into Snipdeck, leave triggers on.
- Happens: typing the keyword in any app now inserts text the user had switched off.
- Should: import it without the trigger and say so.
- Checked: Beeftext's `Combo.cpp` `toJsonObject` always writes `"enabled"` (read from the upstream repository). Whether a disabled group needs the same was not checked.
- Try to disprove: the preview lists triggers and can leave all of them out, but it does not mark which were off.
- Why no test: the fixtures have no `enabled: false`.
- Fix and test: read `enabled`; a combo with `enabled:false` gives `trigger == None` plus a note.

### F7. Lists menu: the keyboard highlight walks off the visible part and never scrolls (medium, S)
- Where: `crates/snipdeck-ui/ui/components/lists-menu.slint:148-150`: a clipped `Flickable` with `interactive: false`, and no write to its `content-y` anywhere in the file. The ordinary menu does this at `components/menu.slint:536-545`. Used at `panel.slint:3719` (Menu switcher) and `panel.slint:3826` ("All lists").
- Steps: have more boards and lists than the Panel's height shows (about a dozen rows), open "All lists" or the switcher, press Down repeatedly or End.
- Happens: the highlight leaves the card; Enter opens a row you cannot see. With the current list far down, the menu opens showing the top, so the tick and highlight are hidden.
- Should: scroll to the highlighted row.
- Try to disprove: the FocusScope keeps focus itself, so nothing scrolls on the items' behalf; there is no scrollbar either. Wheel behaviour was not checked.
- Why no test: `panel_logic.rs:2364-2600` uses a few lists.
- Fix: the `changed cur` reveal from menu.slint on every row. Test: 40 lists, open, press End, assert "New list" lies inside the menu's bounds.

### F8. Manage lists says "You can undo it" but has no way to (low, S)
- Where: `list_manager.slint:174,357` promise it; the key handler has no Ctrl+Z and the window has no toast or undo callback. Manage boards has both (`board_manager.slint`, F6 and Ctrl+Z).
- Steps: Manage lists, delete a list with items, press Ctrl+Z: nothing. Undo exists only in the Main window.
- Fix: copy the boards window's undo/redo/toast wiring. Test: Ctrl+Z in ListManager fires an undo request. Same pattern as F6.

### F9. Calendar: arrow keys are silent for a screen reader (low, S)
- Where: `components/month_grid.slint`: the grid is one focus stop with no accessible role, value or delegate focus; `cursor-day` only draws a ring. Only a month change is announced.
- Happens: a screen reader user arrows and hears nothing, then Enter picks a day they did not hear. Typing the date in the field still works.
- Fix: give the scope a label and the cursor date as `accessible-value` (or delegate focus). Test: after Right, the grid's accessible value names the next day. Needs Narrator on Windows to confirm.

### A3. Espanso options that Snipdeck supports are dropped (low, S)
- `importers/espanso.rs:~507`: `word`/`right_word` triggers are not installed at all (note "needs separator") although `TriggerEnd::Delimiter` exists; `propagate_case` is not read, silently, although `CaseMode::Adapt` exists. Fix: map both to the trigger options; test each.

### A4. Import and Restore refuse one-character triggers the editor allows (low, S)
- `decoded.rs:156-175` drops triggers shorter than 2 characters; the editor refuses only immediate, all-alphanumeric codes under 3 (`controller/editor_ctl.rs:440-465`), so ";" or "§" can be saved, exported, and then lost on Restore with a note. Fix: use `fires_in_words()`. Test: round trip of a ";" trigger keeps it.

### A5. A crafted .snipdeck can hang the import or use gigabytes (low, S)
- Only items are counted (`dto.rs:212`); tags, boards, lists and groups are unbounded inside a 256 MiB items.json, and `import.rs:703-720` (tag cycle check) and `import.rs:724-760` (group depth walk) are quadratic on a long parent chain. Needs a hostile file; runs on a worker, one transaction. Fix: cap those counts and stop the walks at the depth limit. Test: a 200k-long tag chain is refused quickly.

### Dropped (area A and the rest of B)
- Zip slip: nothing is extracted by name, names are checked.
- Half import: apply is one transaction; export writes `.part` then renames.
- Sensitive item with the encryption flag stripped: refused.
- Restore round trip of colour, icon, order, group parent/collapsed, view/sort, tag colour/parent, trigger options, pins, labels, always-plain: all carried.
- Trigger on a sensitive item dropped silently: already planned. TextExpander >1000 groups, Windows-1252 CSV, CSV header guess: known.
- Folder symlinks, YAML alias bombs, calc recursion, template output size, Ditto database: bounded or refused.
- zip64 count allocating beyond the declared entries, CSV rows x 256 cells: contrived.
- Quick-add Escape/Cancel keeps the typed text: harmless. Command palette keys, onboarding Escape, erase confirmation, armed backup delete (reset when rows change), section Reset (has Undo), list delete dialog (closed when rows change): fine.

## 3. Dropped candidates (area B, first pass)
- Template fill preview is clipped at 8 lines with no scroll (`template_fill.slint`): a preview only; the paste is unaffected. Worth a polish pass.
- Template choice field with many options does not scroll the arrowed choice into view: needs measurement; the preview shows the value.
- Enter in "New password" does nothing (`master_password.slint`): Tab and the button work.
- TagManager rename field left open while the list changes could rename the wrong row: the label shows the new name, too contrived.
- Help and tag lists rely on focus scrolling: confirmed Slint 1.18 does it, so only virtualised rows (F1) are a problem.
- Dialog Tab trap, hotkey recorder Tab escape, startup-failure focus, dropdown window keys: hold as read.

## 4. Weakest part

Import treats "same text" as "same item" and ignores what differs, and foreign importers drop settings (disabled, word-end, case) without a word; I would fix A1 and A2 first. In the interface, each custom list or window re-implements scrolling, Undo and focus, and F1, F7, F8 are places that missed one; a shared behaviour would close the class. Nothing was run, and screen-reader and wheel behaviour need Windows.
