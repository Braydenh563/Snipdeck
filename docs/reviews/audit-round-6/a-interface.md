# Audit round 6: untrusted input / round trip, and interface

Snapshot e370ee29. Everything below is from reading the source; nothing was run (no cargo, no app).
Findings that need the running app or Windows say so.

## 2. Findings, worst first

### F1 (medium, S-M) Every Import drops items whose content equals another item of the same file, with their trigger, title and place

- Where: `crates/snipdeck-app/src/archive_job.rs:370-385` (`read_options`: any layout but KeepBoards gets
  `MergeStrategy::SkipDuplicates`), `crates/snipdeck-portable/src/decoded.rs:204-212` (`seen.insert(content_hash)`
  over the library's hashes *and* the file's own earlier items), `plan.rs:176-205` and
  `importers/expander.rs:286` (`PlanItem::text`: the hash is the text only; title, trigger, list, label are not in it).
- Steps: (a) Espanso `base.yml` with `:sig` and `;sig` (or `:br` and `:regards`) that expand to the same text;
  Settings > Import > Espanso. (b) A `.snipdeck` export from the old PC, opened on the new PC with Import
  (not Restore), from a library where two lists hold the same text: the same colour `#1A73E8` in two palettes, the
  same address in "Work" and "Private", the same snippet under two triggers.
- What happens: the second and later twins are not written. In (a) the trigger `;sig` is gone; in (b) the second
  palette is short of a colour and a list that only held twins is created empty (SkipDuplicates only drops whole
  boards, `decoded.rs:388-392`). The preview line is "N already in your library, skipped"
  (`settings.slint:2279-2280`), which is untrue for these (they were never in the library) and names none; there
  is no switch. `docs/format.md:233-243` calls this "Skip duplicates (option)" and says the default import makes new copies;
  the app has no such option and always skips.
- Should: a twin inside the same file is not a duplicate of something the user already has; skip only against the
  library (and then say which), or hash title + trigger with the content.
- Why no test: every importer test runs `ImportOptions::default()` = `ImportAsNew`
  (`tests/expanders.rs:885-904` imports 150 matches with the same `replace: shared` and asserts 150 items; with
  the app's options it would be 1). The app-level tests import files without in-file twins.
- Smallest fix: in `keep_flags` (SkipDuplicates) start `seen` from `known.hashes` but do not insert the file's own
  hashes (`.map(|i| !known.hashes.contains(&i.content_hash))`); importing the same file twice still adds nothing.
- Failing test today: `espanso_one_anchor_merged_into_many_matches_imports` run with
  `merge: MergeStrategy::SkipDuplicates` (assert 150 items, 150 triggers); a round-trip test with one text in two
  lists, export, then import with the app's `read_options`.
- Disproof tried: Restore/Rebuild use `MergeStrategy::Restore` (placed by board, list, title, content) and are not
  affected; `archive_job.rs:428` passes `read_options` for every `ImportSource`, so all importers are.

### F2 (medium, S-M) Espanso import rewrites unquoted numeric text: `+4915112345678` loses the `+`, `1.50` becomes `1.5`, `0xFF8800` becomes `16746496`

- Where: `crates/snipdeck-portable/src/importers/espanso.rs:372-390` (`visit_i64/u64/f64` store `v.to_string()`)
  and `:420-440` (options: only booleans, leading-zero and underscored numbers are kept as text). Checked against
  `serde-saphyr-2.1.1/src/de/deserializer.rs:1003-1045` and `parse_scalars.rs:232-261`: a plain scalar is tried as
  bool, then integer (`+` stripped, `0x`/`0o`/`0b` read as a radix), then float, and only then text.
- Steps: an Espanso match file with `- trigger: ":tel"` / `replace: +4915112345678`, `replace: 1.50`,
  `replace: 3.10`, `replace: 1e3`, `replace: 0xFF8800`, `replace: True`; import it.
- What happens: the items hold `4915112345678`, `1.5`, `3.1`, `1000`, `16746496`, `true`. No note: the report
  shows a clean import, and the wrong text is what gets pasted. `replace: .inf` or `.nan` anywhere makes the whole
  file "not valid YAML" (non-finite float is rejected), so none of its matches import. The same applies to
  `trigger:`, `label:`, `echo`, `values:` and `default:`.
- Should: Espanso reads these fields as strings (the source text); so should the importer.
- Why no test: `espanso_scalars_stay_text` (`tests/expanders.rs:893-896`) covers `yes`, `007`, `1_000`, `no` only.
- Smallest fix: read scalars as text. `Seed` cannot get the raw text back from `visit_u64/f64`, and no option turns
  number inference off (`no_schema`, `options.rs:378-384`, rejects such scalars instead of keeping them). Read the
  fields that are text (`replace`, `trigger(s)`, `label`, `form`, `markdown`, `html`, `echo`, `values`, `default`,
  `format`) through a typed struct with `String` fields (a `String` target gets the scalar as written), keeping the
  budget charge; or wrap the tree in `serde_saphyr::Spanned` and slice the source. Not run here.
- Failing test today: extend `espanso_scalars_stay_text` with
  `replace: +4915112345678`, `1.50`, `0x10`, `True`, `1e3` and expect the same text back.
- Read only; not run.

### F3 (medium, S) Main window: while a group's name is being typed, the window's own keys still win: "/" jumps to the search and keeps the half-typed name, Ctrl+Z undoes the last library step (often the grouping itself)

- Where: `crates/snipdeck-ui/ui/main_window.slint:1656-1773` (`root-scope`, `capture-key-pressed`). The only guards are `search.composing`, `overlay-open`, `search.has-focus` and `quick-typing` (`:1746`, `:1750`, `:1769`). The inline rename field is a plain `TextInput` inside `GroupHeader` (`components/group-header.slint:118-144`); Main wires `renamed` and `rename-ended` only (`main_window.slint:2970-2986`) and never listens to `rename-started`. The Panel has the guard: `panel.slint:1512-1516` (`header-renaming-row >= 0` -> `reject`) and `field-owns-edit-keys` at `:1020` for Ctrl+Z.
- Steps (a): Main window, select two items, Ctrl+G. The header opens for its name. Type `Work/Home`.
  What happens: at `/` line 1769 runs (`!search.has-focus && !root.quick-typing`), `focus-search()` takes the keyboard, the field loses the focus and `changed has-focus` (`group-header.slint:138-143`) saves the name as `Work`; `Home` lands in the search box and filters the list. A name with a slash (`24/7`, `12/22`, `A/B`) cannot be typed in Main at all; it can in the Panel.
- Steps (b): same start, type `Wrok`, press Ctrl+Z to take the typing back.
  What happens: line 1746 sends `undo-requested` -> `Controller::undo` (`main_binding.rs:1371`). Making a group is a history step (`history.rs:55-56`, `Action::Group`), so the group just made is dissolved under the open field; had the user pressed F2 on an old group instead, the step undone is whatever came last (a delete is restored, an edit reverted) with only a toast to say so. Ctrl+Y, Ctrl+N (a new item opens), Ctrl+F, Ctrl+W (the window closes, the name is saved half typed) and Ctrl+B are taken the same way.
- Should: while the name field has the keyboard, text keys and the editing chords belong to it, as in the Panel.
- Why no test catches it: `panel_logic` tests the Panel's guard; `crates/snipdeck-ui/tests/main_window_logic.rs` has one test that opens the header's field (`a_header_made_with_a_rename_request_opens_its_editor_at_once`, `:333`) and one for F2 on a header (`:388-410`); neither sends `/` or a Ctrl chord while the field is open. Earlier rounds list the Panel's handler order (`.claude/audit/panel.md:187`) but not Main's.
- Smallest fix: a `header-renaming: bool` in Main set by `rename-started` and cleared by `renamed` / `rename-ended`; first lines of the capture handler: `if (root.header-renaming) { return reject; }` (after the tooltip Esc). Esc and Enter are already the field's own.
- Test that fails today: in `main_window_logic.rs`, rows with one header, set `rename-row`/`rename-seq`, send the key `/`; assert `search-focused` is false and no `group-renamed` fired; send Ctrl+Z; assert `undo-requested` did not fire.
- Read only; not run. The key order (capture on the outer scope before the focused `TextInput`) is the same mechanism the Panel's guard exists for.

### F4 (low, S) Settings > Privacy: "Clear Recent" and "Clear recent emoji and colours" delete the focused button when pressed, and nothing takes the keyboard

- Where: `crates/snipdeck-ui/ui/settings.slint:1574-1601` and `:1610-1630`. The ghost button sits in `if !root.clear-recent-ask`, the Cancel / danger pair in `if root.clear-recent-ask`; neither of the new buttons has a `focus-request`, and Cancel, the danger button and Esc (`:788-792`) bring back a new ghost button that is not focused either.
- Steps: Settings by keyboard, Tab to "Clear Recent", Space. The button under the focus is removed; the question's Cancel and "Clear Recent" (danger) appear beside it but the focus is on nothing. The next Tab starts from the window's first stop, a whole page away from the question (Esc does cancel). Same for "Clear recent emoji and colours", and again after Cancel.
- Should: the project's own rule, "an act that closes or removes the focused control hands the keyboard to a defined control" (blind test 5 H1), which the backups row follows (`:2060-2075`, same button re-labelled; `anchor-seq` after the delete).
- Why no test catches it: `restore_cancel_and_backup_delete_hand_the_keyboard_on` (`crates/snipdeck-app/tests/settings_window.rs:3948-3974`) covers Restore and backup delete only; `the_clear_recent_button_asks_first_and_cancel_clears_nothing` (`:2664`) presses through the accessibility action and never reads the focus. The plan's `critic-hint-dismiss-focus-and-esc` is the same class on another control.
- Smallest fix: a counter bumped when the ask opens, bound to Cancel's `focus-request`; a second bound to the ghost button's `focus-request` when the ask closes.
- Test that fails today: in that H1 test, press "Clear Recent" and assert `focus_label` is "Cancel"; press Cancel and assert it is "Clear Recent".
- Read only. Where Slint puts the focus after the focused element is destroyed needs a run; the hint-bar row in the plan reports "nowhere" for the same pattern.

### F5 (low, S) Picker: Delete moves the row to the Trash, and its Undo cannot be reached from the keyboard there

- Where: `crates/snipdeck-ui/ui/picker.slint:494-498` (Delete with an empty search -> `trash-requested`), `crates/snipdeck-app/src/controller/use_ctl.rs:160-168` (`picker_trash`: Trash plus Undo toast, the Picker stays open). The Picker's key handler (`picker.slint:426-546`) has no Ctrl+Z and no F6; the toast is the separate toast window, whose Undo is wired for the pointer only (`toast_binding.rs:111`, no key handling in `toast_window.slint`). Main (`main_window.slint:1746`, `:1765`), the Panel (`panel.slint:1660`, `:1734`) and the board manager have both.
- Steps: open the Picker (search empty), press Delete (one key, no hint in the footer says it deletes). The first result goes to the Trash. Press Ctrl+Z or F6: nothing. The toast leaves after its hold.
- Should: DESIGN.md "Confirm and undo" (act, then an Undo the user can reach) and "Shortcut conventions" (F6 to the toast's action). The way back by keyboard today is to close the Picker, open the Panel or Main and press Ctrl+Z there, or restore from the Trash, which a Picker user has to know.
- Why no test catches it: `picker_logic.rs` and `controller/tests/picker.rs` cover Delete reaching the Trash; no test presses Ctrl+Z or F6 in the Picker (grep finds neither key there).
- Smallest fix: in the Ctrl block of the Picker's handler, `z` with an empty search -> a new `undo-requested` -> `Controller::undo` then `refresh_picker`.
- Test that fails today: Picker logic test: Delete, then Ctrl+Z, assert the row count is back.
- Read only; whether the toast window can take a click while the Picker is up (it closes on losing the keyboard, `picker.slint:186-193`) needs Windows.

### F6 (low, S) Colours tab: a saved colour's menu says "Delete" for what is Move to Trash

- Where: `crates/snipdeck-ui/ui/colours.slint:1936` (`@tr("Delete")`), which runs `delete_saved_colour` -> `trash_items` (`controller/colour_ctl.rs:786-788`; a saved colour is an item of the "Saved colours" list).
- DESIGN.md §5 Names (line 373): soft delete of an item is "Move to Trash", never "Delete (for items)". A user who reads "Delete" next to "Remove from recents" (which is final) cannot tell that this one is recoverable.
- Fix: `MenuTexts.item-trash()`. Test: the wording check that guards the item menu (`item_menu_parity.rs`) does not look at this menu; add the string to it.

## 1. Coverage

| File or flow | Read | Not read, and why |
|---|---|---|
| portable `archive.rs` | 1-587, every line | - |
| portable `dto.rs`, `limits.rs` | all; serde attributes compared with `schema.rs` V1-V19 | - |
| portable `export.rs` | 1-654 | - |
| portable `plan.rs` | 1-860 | tests 860-1183 |
| portable `decoded.rs` | 30-398 | - |
| portable `import.rs` | 40-800, 860-1130 (manifest and version, counts, `distrust_claims`, tags, asset references, shape check, start of `verify`) | 800-860, 1130-1294 (rest of `verify_item`, tests): time |
| importers `espanso.rs` | 1-635 (all), scalar handling checked against serde-saphyr 2.1.1 source | - |
| importers `expander.rs`, `textexpander.rs` | all | `csvtable.rs` not read (rows already in the plan) |
| importers `folder.rs` | 35-360 incl. `open_without_links` | Windows reparse behaviour is from Rust's documented `is_symlink`; needs Windows to confirm |
| importers `copyq.rs` | 109-300 | visitor bodies 300-654 only by outline: time |
| importers `ditto`, `beeftext`, `phraseexpress`, `history`, `backup.rs`, `check.rs`, `report.rs` | no | time; still unread after the second pass |
| core `template.rs` | 300-362, 1243-1400, limits and section/snippet nesting by grep; `calc.rs` limits | parser 1530-2050, `transform.rs`, `locale.rs`, `findings.rs`: time |
| core `trigger.rs`, `trigger_index.rs`, rich text | no | time; only `SUGGEST_MIN_CHARS` use in `decoded.rs` |
| app `archive_job.rs` 355-520, `settings_ctl.rs` 855-945 | yes (which options every import gets) | rest |
| UI `DESIGN.md` | 1-470 (all sections; long table cells cut at 400-900 characters) | - |
| UI `picker.slint` | 1-874, every line; `picker_binding.rs:225-240`, `use_ctl.rs:100-215`, `panel_select.rs:595-640`, `toast_binding.rs:95-125` for Delete / Undo | - |
| UI `main_window.slint` | 1040-1100, 1420-1780 (menus, scrolling, whole window key handler), 2690-2800 (list keys), 2965-2992 (group header), 4141-4300 (chooser, palette, dialogs, viewer), confirm texts 1146-1175, grep of every `.focus()` and every text input | sidebar, toolbar, filter row, Recent view, drag code, detail overlay: not read |
| UI `panel.slint` | 1505-1700 (frame mode, rename guard, popups, whole Ctrl block), greps of rename, undo, F6 and delete callbacks | header, tab bar, rows, Recent, dock and strip code, 1700-4215 otherwise: not read |
| UI `editors.slint` | outline of all components, 1060-1260 (save, cancel, chords, Esc), close guard in `editor_binding.rs:560-573` | form body, tag popup, list / board editors, TagManager 2713-3199: not read |
| UI `settings.slint` | 770-800 (Esc ladder), 1476-1640 (Recent and Privacy asks), 2040-2085 (backups row), list of every destructive callback and its call site | other sections, import preview, erase form, master password: not read |
| UI `colours.slint` | 1190-1262 (focus on open, popup open/close), 1630-1655, 1905-2056 (all five menus); `binding/colours.rs:794-806`, `colour_ctl.rs:327-360, 786-788` | sliders, contrast, schemes, palettes, chip grid keys: not read |
| UI `symbols.slint` | 380-470 (search / Styles tools), 728-975 (grid keys, cells, header link) | rest |
| UI components | all of `dialog`, `group-header`, `quick-add`, `palette-strip`; `item-viewer` 1-200; `menu` 440-500 (keys); `board_manager` and `list_manager` delete, clear and focus paths by grep plus `boards.rs:152-165` | `item-card`, `form`, `tab`, `text_field`, `chooser`, `command-palette`, `detail-pane`, `choice`, `hotkey_recorder`, `lists-menu`, `month_grid`, `shortcuts-sheet`, `contrast-grid`: not read |
| UI `onboarding`, `master_password`, `help`, `template_fill` | no | time |

Nothing was run: no cargo, no test, no app. No UI claim here is measured; every interface finding is from reading the `.slint` and its binding, and F4 and F5 say which part needs a run. High contrast, 225 % text, CJK / RTL layout, very long text and thousands of rows were not judged at all: they need pixels, and the code alone showed nothing new beyond the plan's rows.

## 3. Dropped candidates

- EOCD signature inside a stored asset makes the app refuse its own backup: needs a 4-byte signature plus a matching 2-byte length in the last 64 KiB; chance is negligible, and the comment-decoy cases are tested.
- Nested group whose parent holds no item of its own is lost on export: `groups_of` sorts by (first item, depth), so a parent precedes its children and `group_dtos` keeps it (`export.rs:602-610`); the importer's "parent listed first" rule holds.
- Tag nesting lost for unused parents: `tag_dtos` walks up the parents; the importer creates parents first.
- Template recursion or calc depth from a hostile `.snipdeck`: sections never nest, snippets stop at depth 4 and 32 uses, calc at depth 24 and 200 characters, output at 16 MiB.
- Folder import follows a link swapped in after listing: `open_without_links` re-checks the open handle (dev/inode on Unix only; on Windows only `is_symlink` on the handle, a swap between check and open is not detected there; needs Windows and an attacker with write access to the chosen folder, so low and not written up).
- CopyQ file that is one 256 MiB string: about three copies are alive at once (bytes, decoded text, entry) before the 5 MB check; user-chosen file, worker thread; low.
- Palette strip squares and the Symbols header link have no keyboard path: both state a second, keyboard route (the rows; the kinds tab list); by design.
- "Remove all" saved colours with no confirmation: goes to the Trash as one step with Undo.
- Restore drops a one-character trigger (`vet_triggers`): noted in the report per item; the editor's own minimum was not checked.
- An unknown list sort, view, label or icon key in a newer 1.x file fails the whole import (`import.rs:775-792`), although unknown fields are ignored: only matters once a later version adds a key; worth a note in `format.md`, not a defect today.
- Quick add (Panel and Main): Enter and Esc are taken in `capture-key-pressed` with no `composing` guard (`components/quick-add.slint:155-173`), unlike the Picker, Main and the palette. Whether Slint on Windows delivers Enter to the handler while an IME composition is open is not known from the code; needs Windows with a Japanese or Chinese IME. If it does, Enter that confirms a composition saves the item early. Not written up without that run.
- Picker empty state: its one button ("Open Panel") has no keyboard path because Tab cycles the scopes (`picker.slint:512-519`); with an empty library the Picker has nothing else to do and the Panel hotkey works; low, not written up.
- An open menu does not handle Tab (`components/menu.slint:440-500`), so Tab can move the focus behind it: same class as the known UX-40.
- Board manager "Clear board" with no question: Trash plus Undo toast (`boards.rs:152-165`), as the rule says. Its icon is `tray`, which the icon table reserves for "All items"; cosmetic.
- List delete, board delete, Empty Trash, Clear Recent (Main), tag delete, erase library: each has the destructive dialog with Cancel first or a typed word; texts say whether Undo exists. Nothing found.
- Item editor closed by the window's X with unsaved text: `editor_binding.rs:560-573` opens the discard question. Fine.
- Item viewer: Esc, scroll keys, Space reveal released on focus loss, Tab kept inside. Fine.
- Import that is not a restore sets use counts and last-used to nothing (`import.rs` `distrust_claims`): decided (DATA-10).

## 4. Weakest part

The importers are tested with `ImportOptions::default()` while the app always imports with `SkipDuplicates`, so the behaviour users get (F1) is the one no importer test exercises; the Espanso reader trusts a YAML library's type guessing for fields that are text by definition (F2). In the interface the Main window's key handler takes keys in the capture phase and names its exceptions one by one (search, quick add), so every new text field inside Main is broken until someone adds it to the list (F3); the Panel solved this with one `field-owns-edit-keys` property and Main should share it. The focus hand-off rule from blind test 5 is enforced by a test for two controls only (F4): a test that walks every button whose press removes it would find the rest, and the parts of the interface this report did not read (see the table) are where such a walk is most likely to pay.
