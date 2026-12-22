# Interface area audit (suite B), snapshot e370ee29

Everything below was found **by reading only**. I ran no build, no test and no app. "Needs Windows" marks what a person must check with a
running app or a screen reader. Paths are relative to the snapshot; `ui/` means `crates/snipdeck-ui/ui/`.

**Counts:** critical 0, high 3, medium 13, low 13. The second pass added F13-F16 and L10-L13; no first-pass finding was withdrawn.

For F13, F14 and L10 I also read three public sources (Microsoft's "HTML Clipboard Format" page, Ditto's `Clip.cpp`, Beeftext's `Combo.cpp`, current `master`) to check what those programs write.

| # | Severity | Finding | Effort |
|---|---|---|---|
| F1 | high | One very compressible file item stops every backup and makes every export unreadable | S |
| F2 | high | Typing "10" into "Daily backups to keep" deletes backups at the "1" | S |
| F3 | high | The Picker never tells a screen reader which row is selected, and Enter pastes it | S |
| F4 | medium | Manage tags: tags below the visible rows cannot be reached by keyboard | S-M |
| F5 | medium | Fill form: Enter past a switched-off last field lands on Cancel, and the next Enter discards the answers | S |
| F6 | medium | Choosers, "All lists", the calendar and the Colours grids are silent while arrowing | S |
| F7 | medium | "All lists" menu: the keyboard highlight leaves the visible part and is never scrolled back | S |
| F8 | medium | `{number:...}` reads "1,000" as 1 | S |
| F9 | medium | Espanso import ignores a date's `offset`: "tomorrow" becomes today, with no note | S |
| F10 | medium | Restore makes a second group of the same name beside the existing one | M |
| F11 | medium | Recording a shortcut Snipdeck already uses runs that shortcut instead of saying it is taken (needs Windows) | S |
| F12 | medium | Manage lists says "you can undo it" but has no toast and no Ctrl+Z, and loses the keyboard after a row button | S |
| F13 | medium | A copied table range is saved without its `<table>`, so a formatted paste runs the cells together (needs Windows) | M |
| F14 | medium | Ditto import turns every picture and file clip into a text item such as "CF_DIB" | S |
| F15 | medium | Settings, "Clear Recent" and its two sisters: the keyboard is lost the moment the question appears | S |
| F16 | medium | Help, Shortcuts: the list cannot be scrolled by keyboard | S |
| L1-L13 | low | See the end of section 2 | S each |

## 1. Coverage

### A. Untrusted input and round trip

| File or flow | Read | Not read, and why |
|---|---|---|
| portable `archive.rs`, `dto.rs`, `limits.rs`, `decoded.rs`, `export.rs`, `import.rs`, `plan.rs`, `folder.rs` | all | |
| portable `check.rs` | 1-142 | the rest is tests |
| portable `backup.rs` | 1-571 | its unit tests |
| importers `folder`, `csvtable`, `textexpander` | all | |
| importers `copyq` 50-654, `expander` 40-336, `espanso` 1-635 | main bodies | their unit tests |
| importers `ditto` 1-609, `beeftext` 1-541, `phraseexpress`, `history` (second pass) | all | Beeftext's unit tests |
| core `template.rs` | 1-1200, 1243-2262 | 1200-1243 |
| core `template/calc.rs` 200-280, `template/transform.rs` 60-260, `trigger.rs` 60-470 | ranges | the rest |
| core `template/locale.rs`, `text_tools.rs` 1-325 (second pass) | all | unit tests of `text_tools.rs` |
| Rich text: platform `cf_html.rs`, `clipboard_watch.rs` 60-140, `windows/clipboard.rs` 540-760; app `paste_create.rs`, `capture.rs` 1-400, `usecase.rs` 560-800 (second pass) | all of the stated ranges | how each receiving program reads the result needs Windows |
| app `fill.rs` | 130-330, 565-595 | |
| Flows followed end to end | export to import, backup to check to prune, restore into a non-empty library, Espanso to template to paste, fill form to paste | |

### B. Interface

| File | Read | Not read, and why |
|---|---|---|
| components: menu, chooser, lists-menu, command-palette, dialog, form, tab, choice, button, text_field, find-bar, quick-add, detail-pane, item-viewer, shortcuts-sheet, contrast-grid, palette-strip, template_field, hotkey_recorder, month_grid, feedback (toast), empty_state, group-header, pinned-strip | all or nearly all | item-card body, tag, tooltip, suggest-dropdown: greps only |
| `list_manager.slint`, `board_manager.slint`, `master_password.slint`, `template_fill.slint` | all or nearly all | |
| `editors.slint` | 540-690, 950-1260, 1370-1530, 1835-1890, 1960-2130, 2380-2600, 2730-3199 | the rest: key handlers by grep |
| `onboarding.slint` | 200-575 | the drawing parts |
| `picker.slint` | 300-700, 795-874 | layout |
| `symbols.slint` | 215-470, 560-790 | the rest by grep |
| `colours.slint` | 380-640, 1148-1300, 1890-1915 | the rest; earlier rounds |
| `settings.slint` | 600-2519 | 1-600 (properties) |
| `panel.slint`, `main_window.slint` | overlay hosts, status lines and key handlers only | read closely by five earlier rounds |
| `help.slint`, `startup_failure.slint` (second pass) | all | nothing new in `startup_failure.slint` beyond the plan's row |
| Slint 1.18.1 sources | focus walk, ListView instantiation, AccessKit focus mapping | |

## 2. Findings

### F1 (high): one very compressible file item stops every backup and makes every export unreadable

- **Where:** `crates/snipdeck-portable/src/archive.rs:422-430` (reader), `ArchiveWriter::add` in the same file (writer),
  `export.rs:543` (`compress: kind != FormatKind::Png`), `backup.rs` `write_checked`, `crates/snipdeck-app/src/maintenance.rs:529-531`.
- **Cause:** the reader refuses any entry over 5 MiB that shrank more than 500 times ("zip bomb"). The writer checks count, size and total but
  not this ratio, although its comment says "so an archive this crate writes is one it can read back". Deflate reaches about 1000:1 on a
  run of one byte.
- **Steps:** 1. Save as a File item any file of 5 to 64 MiB that is mostly one byte: a blank 1920x1080 24-bit BMP (6 MB), an empty disk
  image, a pre-allocated database. 2. Wait for the daily backup, press "Back up now", or export the library and import it again.
- **What happens:** the backup is written, `check_archive_path` refuses it, the file is removed and an error returned. A failure leaves the
  last-run time alone, so it is tried again at every tick. The toast names neither the item nor the reason. **No new backup is made until
  that item goes.** An export reports success and Import then refuses the whole file, so a person moving to a new PC finds out too late.
- **Should happen:** what Snipdeck writes, Snipdeck reads.
- **Why no test catches it:** `tests/hostile.rs:330` pins the reader's refusal; no test writes such an item and reads it back.
- **Smallest fix:** in `ArchiveWriter::add`, store (do not deflate) an entry over `RATIO_FLOOR` whose compressed size would break the ratio.
  Existing exports with such an item stay refused unless the reader also accepts them, for example by the BLAKE3 name and declared size.
- **Failing test:** 8 MiB of zeros as a File item; `manual_backup` returns Ok, and export then import gives the same bytes.
- **Tried to disprove:** looked for a cap or a compression choice on the way in (none for File items) and for another check of the ratio (none).

### F2 (high): typing "10" into "Daily backups to keep" deletes backups at the "1"

- **Where:** `ui/components/form.slint` NumberStepper `key-pressed` ("applied as soon as it is inside the limits"), `ui/settings.slint:1901-1911`,
  `settings_binding.rs:2416`, `controller/settings_ctl.rs:365` `set_backups_keep`, `backup.rs:505-571` `apply_retention` (`fs::remove_file`).
- **Steps:** 1. Settings, Backups, "Daily backups to keep" is 7. 2. Tab to it, type `1` then `0`.
- **What happens:** `1` is a legal value, so it is applied at once and every daily file but the newest is deleted, except the weekly and
  monthly picks and manual copies. Then `0` sets 10. The files do not go to the Recycle Bin. Only a line of text says how many went.
  Any two-digit number does this, so **raising** the number deletes copies.
- **Should happen:** nothing is deleted until the number is finished.
- **Known history:** "one key deletes backups" was fixed with `single-steps` (`bindings4.md:16`), which blocks Home, End and Page keys. Typed digits
  came later and opened it again. It is not in the finish plan.
- **Why no test catches it:** `editors_logic.rs` `typing_99_for_the_backups_to_keep_makes_sixty_not_nine` pins the bad order: `keep:9`, then `keep:60`.
- **Smallest fix:** apply typed digits only on Enter or when the field loses focus; or let `set_backups_keep` store the number and prune at the
  next backup. The second also covers a reader's set-value action.
- **Failing test:** type `1`, `0`, Enter; the log is exactly `["keep:10"]`.
- **Also:** "Days in the Trash", "Recent: days kept" and "most copies kept" pass through the same small value, but are pruned later, so the window is short.

### F3 (high): the Picker never tells a screen reader which row is selected, and Enter pastes it

- **Where:** `ui/picker.slint` (`move-selection` ~318; results list label at 646). Its only accessibility lines are a group label, the word
  "Results" and the word "Preview".
- **Steps:** 1. With Narrator on, press the Picker shortcut. 2. Type `addr`. 3. Press Down twice, then Enter.
- **What happens:** the keyboard focus stays in the search field, so the reader's focus never moves. No result count, no title of the first
  hit, no title after Down is announced. Enter pastes a row the person was never told about into another app.
- **Should happen:** "Home address, 2 of 7" after each move, and "No results".
- **Evidence that this was missed, not decided:** blind test 2 H8 fixed exactly this for the Panel (`panel.slint:2623`), Main (`main_window.slint:2691`)
  and Symbols by giving the list the row's title as its value, and the command palette has a polite status. `.claude/remaining/a11y.md` never names the Picker.
- **Why no test catches it:** `tests/picker_logic.rs` checks roles and labels, not what changes when the selection moves.
- **Smallest fix:** the command palette's polite status text ("title, n of m", "No results"), with the hidden title for a sensitive row.
- **Failing test:** press Down; an element with a live region has a label that contains the selected row's title.
- **Needs Windows:** that Narrator says nothing today. The row does expose "selected", and a reader could choose to follow that.

### F4 (medium): Manage tags: tags below the visible rows cannot be reached by keyboard

- **Where:** `ui/editors.slint:2937-3052` (`tag-list`), `3096-3114` (`nest-list` in "Nest tag under"), `3135-3152` ("Colour and place").
- **Cause:** these are virtualised `ListView`s whose rows are ordinary buttons, with no cursor and no arrow, Page or End keys. Slint builds rows
  only until the view is full (`i-slint-core` `model/repeater.rs`, the `y >= listview_height` stop). Focusing the last built row scrolls it
  just into view, so its lower edge still reaches the view's bottom and no further row is built. The next Tab leaves the list.
- **Steps:** 1. Have 20 tags. 2. Open Manage tags (it opens at most 520 px high, about eight rows). 3. Tab through the rows.
- **What happens:** after the last visible row, Tab goes to Close. Rename, nest, colour and merge do not exist for the rest of the tags; F2 on a tag
  in the sidebar only opens this same window. A larger window shows more rows. **The two dialogs have no way out:** they are fixed at six and
  four rows, so a tag cannot be nested by keyboard under anything further down.
- **Should happen:** arrows walk every row, as in Manage boards and Manage lists.
- **Why no test catches it:** the tag tests use a handful of rows; the 60-tag test measures only the height.
- **Smallest fix:** the cursor, arrows and `reveal` that `board_manager.slint` has; for the two dialogs, the existing `Chooser`.
- **Failing test:** 30 tags, press Tab 200 times and collect focused names; "Delete tag 30" must be among them.

### F5 (medium): fill form: Enter past a switched-off last field lands on Cancel, and the next Enter discards the answers

- **Where:** `ui/template_fill.slint:151-157` `accepted(i)`; `crates/snipdeck-app/src/fill.rs:140` `refresh_enabled`; `fill_binding.rs:301` `cancel_fill`.
- **Cause:** Enter always focuses field `i + 1`, even a disabled one. A disabled text field refuses the focus and Slint walks on to the next control
  that takes it, which is the footer's Cancel (it comes before Paste).
- **Steps:** 1. Template `Hi {field:Name}{optional:Why}, because {field:Reason}{/optional}.` 2. Use it, type a name, Enter (to the tick box, which starts
  off). 3. Enter, to skip the option. 4. Enter, to paste.
- **What happens:** step 3 puts the focus on Cancel; step 4 closes the form. Nothing is pasted and the answers are gone.
- **Should happen:** Enter on the last field in use pastes.
- **Why no test catches it:** `tests/fill_logic.rs:173-212` has only enabled fields.
- **Smallest fix:** look for the next enabled field; if there is none, submit.
- **Failing test:** three fields with enabled `[true, true, false]`, Enter three times; submitted once, never cancelled. It runs headless.

### F6 (medium): choosers, "All lists", the calendar and the Colours grids are silent while arrowing

- **Where:** `ui/components/chooser.slint` (list at ~205), `ui/components/lists-menu.slint`, `ui/components/month_grid.slint` (no role at all on the focused grid),
  `ui/colours.slint` ChipGrid (384-530) and FormatList (540 on); the Colours route line (~1902) is plain text, not a live region.
- **Cause:** the keyboard focus sits on the list itself. None of these has `accessible-delegate-focus`, a changing `accessible-value` or a live region.
  Menu, dropdowns, tabs, pinned chips and the template choice all have one.
- **Steps:** Main, select an item, "Move to list...", press Down three times, Enter.
- **What happens:** the reader says "Move to list" once and nothing after that. The item is moved to a list never named. The same holds for Tags, Paste as,
  Colour label, Nest under, Move to board, Save to and Filter tags. In the date calendar only a month change is spoken, not the day.
- **Why no test catches it:** `tests/blind1_a11y.rs` and `blind2_a11y.rs` list the windows and parts fixed then; these are not among them.
- **Smallest fix:** `accessible-delegate-focus: root.current` for chooser and lists menu (their rows are all built); for the calendar, a role and the full date
  as value; for Colours, the route line as a polite live region.
- **Failing test:** after Down, the resolved reader focus (helper in `blind1_a11y.rs:79`) is the second row.
- **Needs Windows:** what Narrator really says.

### F7 (medium): "All lists" menu: the keyboard highlight leaves the visible part and is never scrolled back

- **Where:** `ui/components/lists-menu.slint` (`move()`, Home, End, `init`); hosts `panel.slint:3719`, `3826`, with a maximum height.
- **Steps:** 1. A board with more lists than the Panel's height holds, which is when "All lists" is needed most. 2. Open it. 3. Press End, or Down past the last visible row.
- **What happens:** `current` moves but the Flickable does not, and there is no scrollbar. The highlight is out of sight and Enter opens a list the person cannot see.
  Opening the menu with a list far down as the current one starts that way.
- **Should happen:** the row scrolls into view, as in Menu and Chooser, which both have a `reveal`.
- **Why no test catches it:** the tests use menus that fit. Two earlier rounds state this file was not read (`panel.md:13`, `panel4.md:56`).
- **Smallest fix:** copy Chooser's `reveal` and scrollbar.
- **Failing test:** 30 lists in a 300 px menu, press End; the last row's box lies inside the menu. It runs headless.

### F8 (medium): `{number:...}` reads "1,000" as 1

- **Where:** `crates/snipdeck-core/src/template/calc.rs:213-228` `parse_number`; `template.rs:1509`; `crates/snipdeck-app/src/fill.rs:270-275`.
- **Steps:** template `Total: {calc:Qty*Price|2}` with two number fields; type `2` and `1,500` on an English PC.
- **What happens:** the comma is taken as a decimal mark: the result is `3.00`, not `3000.00`, and `{number}` alone gives `1.500`. No error shows. German `1.500` fails the same way.
- **Known:** the guide says either mark works and test `library_23_a_number_field_accepts_either_decimal_mark_and_rejects_text` pins that. The thousands case is not mentioned in any audit or decision.
- **Mitigation:** the form's preview shows the wrong sum.
- **Smallest fix:** when the mark is not the locale's decimal mark and exactly three digits follow one to three digits, refuse it as a bad number, or read it as grouping.
- **Failing test:** decimal mark `.`, input `1,500`: refused or 1500, never 1.5. `1,5` stays 1.5.

### F9 (medium): Espanso import ignores a date's `offset`

- **Where:** `crates/snipdeck-portable/src/importers/espanso.rs:521-534`; only `format` is read.
- **Steps:** import a match file with a `date` variable, `format: "%d/%m/%Y"`, `offset: 86400`, used as `{{tomorrow}}`; then paste the item.
- **What happens:** it pastes today's date. No note, although the module promises one for what it cannot carry. `locale` and `tz` are dropped in the same way.
- **Smallest fix:** map a whole number of days, hours or minutes to the existing `{datetime+1d:FORMAT}` form; otherwise add a note.
- **Why no test catches it:** no fixture has `offset`.
- **Failing test:** the file above gives `{datetime+1d:...}`, or a warning that names the match.

### F10 (medium): Restore makes a second group of the same name beside the existing one

- **Where:** `crates/snipdeck-portable/src/plan.rs:672-701` `make_groups`: always `Group::new`, while boards and lists are matched to existing ones.
- **Steps:** 1. A group "Emails" of five items; a backup is made. 2. Delete one item for good. 3. Restore from that backup.
- **What happens:** the four present items are skipped, and the fifth comes back inside a new second group "Emails" at the list's end. Nested groups repeat the same way.
- **Should happen:** it joins the group it came from.
- **Why no test catches it:** the group tests restore into an empty library.
- **Smallest fix:** in the matched list, look for a group with the same name and parent and add the items to it.
- **Failing test:** the steps above; one group with five items.

### F11 (medium, needs Windows): recording a shortcut Snipdeck already uses runs it instead of saying it is taken

- **Where:** `ui/components/hotkey_recorder.slint` (no start signal to the host); `crates/snipdeck-app/src/controller.rs:1198` `on_hotkey_presses`, whose only exceptions are "paused" and
  "press it now". Nothing in the app reacts to `recording`.
- **Cause:** a registered global hotkey is taken by Windows before the window sees the key, so the recorder never gets it.
- **Steps:** 1. Settings or the first-run tour, "Your shortcuts". 2. Press Enter on "Show or hide the Panel" to record. 3. Press the Picker's chord, Ctrl+Shift+Space.
- **What happens:** the Picker opens, the recorder loses the focus and cancels without a word. With Quick capture's chord an item is saved; with Paste next's chord the next stack item is
  pasted into the last app. The message made for this case ("used by Open the Picker", `HotkeyRefusal::UsedBy`) can only appear while shortcuts are paused.
- **Why no test catches it:** `settings_binding.rs` tests call `with_hotkey` directly and never go through the global hotkey.
- **Smallest fix:** a `recording-changed` callback; while recording, a press of an own hotkey is handed to the recorder as its chord, or the hotkeys are unregistered.
- **Failing test:** with recording on, `on_hotkey(Picker)` returns no effect and leaves the Picker closed.

### F12 (medium): Manage lists promises an undo it does not offer, and loses the keyboard after a row button

- **Where:** `ui/list_manager.slint` (no toast, no Ctrl+Z or Ctrl+Y, no F6); `crates/snipdeck-app/src/main_binding/list_manager.rs:60-140` `sync_list_manager`; compare
  `main_binding.rs:724` and `:757` for Manage boards; `controller/main_ctl/boards.rs:224-256`.
- **Steps:** 1. Manage lists, delete a list; the text says "you can undo it". 2. Press Ctrl+Z. Separately: Tab to "Move list down", press Space, then Down.
- **What happens:** 1. Ctrl+Z does nothing there. The toast with Undo shows in Main or the Panel, behind the window. The person must know to go back. 2. The rows are made again, the focused button
  is destroyed, and arrows and F2 do nothing until Tab.
- **Known history:** blind test 2 M13 reported exactly this for Manage boards and fixed it there (`invoke_focus_list`, mirrored toast). Manage lists was built later without either.
- **Smallest fix:** share the board manager's three pieces.
- **Failing test:** Space on "Move list down", then Down; the cursor moves. Ctrl+Z in the window calls the host's undo.
- **Needs a running app:** whether Main's toast happens to be visible beside the window.

### F13 (medium, needs Windows): a copied table range is saved without its table, so a formatted paste runs the cells together

- **Where:** `crates/snipdeck-platform/src/cf_html.rs:57-76` `parse` keeps only the bytes between `StartFragment` and `EndFragment`; `:19-20` and `build` wrap them in a bare
  `<html><body>`; `clipboard_watch.rs:95-108` `rich_flavours` is the one way in, for Recent and for Ctrl+V.
- **Cause:** the format keeps the parent tags and the `<head>` styles outside the fragment. Microsoft's own page ("Scenario 2 - Fragment of a table in HTML") shows a fragment of bare `<TR><TD>` rows,
  with `<TABLE>` before the start marker. An HTML parser ignores `<tr>` and `<td>` that have no table around them (HTML standard, "in body" insertion mode).
- **Steps:** 1. Copy a range of cells from a program that writes this form; Excel is the one I expect, from memory, not from a captured clip. 2. Save it from Recent, or press Ctrl+V on a list.
  3. Paste the item with its formatting into a web mail editor.
- **What happens:** the editor takes the HTML over the text. The rows and cells are dropped and "Item 6", "Item 7" arrive as one run of words. Class-based styles kept in the head (borders, colours) go too.
- **Should happen:** the same result as pasting the original copy, or at least the tab-separated text.
- **Tried to disprove:** the RTF copy is kept unchanged, so a program that prefers RTF is fine, and Paste as plain text is fine. No code looks at the first tag of a fragment.
- **Why no test catches it:** every `cf_html.rs` test uses a whole element (`<b>`, `<p>`, `<a>`).
- **Smallest fix:** when the fragment starts with `tr`, `td`, `th`, `col`, `tbody` or `thead`, put the missing parents back in `parse`. Keeping the head's `<style>` is a larger, second step (M).
- **Failing test:** `parse` of the Scenario 2 document gives a fragment that starts with `<table`.
- **Needs Windows:** Excel to Gmail or Outlook on the web, and Excel to Snipdeck to Excel.

### F14 (medium): Ditto import turns every picture and file clip into a text item such as "CF_DIB"

- **Where:** `crates/snipdeck-portable/src/importers/ditto.rs:127-130` (a clip counts as "not text" only when `text` is `None`), `read_clips` (fills `text` from `Main.mText`), `fill_texts`.
- **Cause:** the importer assumes a picture has an empty `mText`. Ditto never leaves it empty: `CClip::SetDescFromType` stores the name of the first format, or "Copied File - name - path" for files.
- **Steps:** import a Ditto `Data.db` that holds screenshots and copied files.
- **What happens:** each screenshot becomes a text item titled and filled with the format's name ("CF_DIB", "PNG"), and each file copy a "Copied File - ..." text. The "clips that are not text were skipped" line does not appear. Pasting such an item types the format's name.
- **Should happen:** they are skipped and counted, as the module's own header says.
- **Known history:** `.claude/audit/data.md:53` (DATA-31) notes that Ditto reports `NonTextSkipped`; the warning exists but a real database does not reach it.
- **Why no test catches it:** the fixture's picture is `d.clip(4, ..., Some(""), ...)`, a shape Ditto does not write.
- **Smallest fix:** use `mText` only for a clip with no row in `Data` at all; a clip with rows but no `CF_UNICODETEXT` or `CF_TEXT` is not text. The fixture's description-only clips keep working.
- **Failing test:** set the fixture's clip 4 to `Some("CF_DIB")`; still six items added and `NonTextSkipped { count: 1 }`.

### F15 (medium): Settings, "Clear Recent" and its two sisters lose the keyboard the moment the question appears

- **Where:** `ui/settings.slint:1574-1606` (Clear Recent), `:1610-1631` (Clear recent emoji and colours), `:1495-1525` (the three buttons of "Delete what Recent has kept?").
- **Cause:** the pressed button sits in `if !root.clear-recent-ask` and is destroyed by its own click. Nothing hands the focus on: the file has seven `focus-request` bindings, none in these rows.
- **Steps:** 1. Settings, Privacy, Tab to "Clear Recent". 2. Press Enter.
- **What happens:** Cancel and the red button replace it, but nothing has the focus. A reader says nothing. The next Tab starts at "Search settings", so the person walks the whole page again to answer. Esc, which should
  back out of the question, has no focused element to pass through. The same happens again after either answer.
- **Should happen:** Cancel takes the focus; after the answer it returns to the button.
- **Known history:** blind test 5 H1 found this class at four places (paste stack, backup delete, Restore, Manage boards). These three are not among them, nor in the finish plan, whose row covers only the hint bar.
- **Why no test catches it:** `settings_window.rs:2664` presses each button through its accessible action, which needs no focus.
- **Smallest fix:** a counter bound to `focus-request` on Cancel and on the first button, as the erase form does.
- **Failing test:** focus the button, send Enter, then Esc; the question closes and Settings stays open.
- **Needs a running app:** where Tab lands; blind test 5 measured "Search settings" for the same cause.

### F16 (medium): Help, Shortcuts: the list cannot be scrolled by keyboard

- **Where:** `ui/help.slint:310-340`; `ui/components/form.slint:75-118` `FormScroll` has no key handling; `ui/components/shortcuts-sheet.slint` has no focusable part; the window's key scope (`help.slint:142-155`) knows only Esc, Ctrl+W and Ctrl+F.
- **Steps:** 1. Open Help, Shortcuts. 2. Press Down, Page Down, End or Tab.
- **What happens:** only the groups that fit in the 640 px window can be read; the rest needs a mouse. At a large text size it is a few lines. The way round is to know a word to search for.
- **Should happen:** arrows, Page Up/Down, Home and End scroll the list (WCAG 2.1.1).
- **Known history:** `recent5c.md` reported this for the Panel's own sheet and kept it at medium because "the full list is still in Help". That fallback has the same fault.
- **Why no test catches it:** no Help test sends a scrolling key.
- **Smallest fix:** in the scope, on tab 2, call the existing `scroll-by` for those keys, also from the search field for Up, Down and Page keys.
- **Failing test:** open the tab at its smallest height, send Page Down, the first group's position has moved.

### Low

- **L1. Espanso word triggers and case.** `espanso.rs` drops `word: true` and `right_word` triggers with a note, although `TriggerEnd::Delimiter` exists; `propagate_case` (there is `CaseMode::Adapt`) and
  `filter_exec`, `filter_title`, `filter_class` are dropped with no note, so a match meant for one app comes in for every app, unannounced. Pinned by `espanso_word_and_padded_triggers_are_not_typed_triggers`. Fix S.
- **L2. A crafted `.snipdeck` can keep a worker busy.** `import.rs:703-717` walks each tag's parent chain (n squared) and `plan.rs:682` scans all later groups for each group; tags, groups and lists have no cap of their own
  below the 256 MiB file limit, and decoding cannot be cancelled. The window itself stays alive. Fix S: caps, and one pass with a visited set. Test: 200,000 chained tags decode under a second or are refused.
- **L3. Manage tags after a rename.** `finish-rename()` removes the field and does not give the focus back (the Esc path does, with a comment on why). After Enter, Esc, F1 and Ctrl+W do nothing until Tab. Fix XS: `scope.focus()`.
  Test: rename with Enter, host accepts, Esc closes. The present test only covers a refused rename.
- **L4. Item editor, "Keep editing".** `editors.slint:2100` and `:2121` give the focus to the bare key scope, so typing goes nowhere. Blind test 3 M16 fixed the same in the list editor (`:2566`). Fix XS.
- **L5. `docs/format.md:210`** says 64 MiB for `items.json`; the code allows 256 MiB. Fix XS.
- **L6. Import into one board** cuts the made-up name `Board / List` at 100 characters without a note, so two long names can look the same, and drops the board's colour and icon. Fix S.
- **L7. Import with "skip duplicates"** leaves empty lists when all their items were skipped. Groups are handled (an empty one is not made). Fix S.
- **L8. Folder import** counts one opened link twice in "skipped" (`importers/folder.rs:141`, `193`, `277`), and passes over other file types without saying how many. Fix S.
- **L9. Symbols, text group strip** (`symbols.slint` ~634): one Tab stop moved with arrows whose focus holder has no role or value, so the group is not spoken. Same fix as F6.
- **L10. Beeftext import brings switched-off combos back to life.** `importers/beeftext.rs:95-134` and `:255-274` never read `enabled` of a combo or its group, so a combo the person turned off gets a live trigger once "Expand triggers as I type" is on, with no note.
  An older file's `useHtml: true` snippet is imported as raw HTML tags; Beeftext itself turns it into plain text. The test file has only `enabled: true`. Fix S: no trigger and a note for a disabled one. Test: a combo with `"enabled": false` has no trigger.
- **L11. Text tools change the inside of placeholders.** The item editor offers them for templates (`editors.slint:1468`, all kinds but Link), and `text_tools.rs:38-42` changes the whole text. "lower case" turns `{date:%d %B %Y}` into `{date:%d %b %y}`, which is still valid: "22 December 2026"
  becomes "22 Dec 26" on every paste, unannounced. Upper and Title give an unknown placeholder, which the editor can report. "Undo last change" helps only if it is noticed. Fix S: leave text between unescaped braces alone for a template. Test: Lower keeps `{date:%d %B %Y}`.
- **L12. Settings, Privacy says something untrue.** `settings.slint:1779` says that outside its folder Snipdeck writes "only" the startup entry, the Explorer entries and the clipboard. Pasting a File item also writes its files, decrypted for a sensitive one, to `%TEMP%\Snipdeck` or `%USERPROFILE%\Snipdeck paste files`
  (`windows/clipboard.rs:680-745`), where they stay until a later paste, the clipboard clear or the next start. `:1780` "To remove everything" leaves that folder out too. `extras5.md:60` got `docs/privacy.md` corrected; this text was missed. Fix XS plus six catalogues.
- **L13. Help, Ctrl+F on the Shortcuts tab does nothing.** `help.slint:149-152` only sets `tab = 2`, and the search box takes the focus only when it is created. With the focus elsewhere on that tab the key is swallowed. Fix XS: a counter that focuses the box. Test: focus the tab strip on tab 2, Ctrl+F, type; the query changes.

## 3. Dropped candidates

- HTML or RTF over 5 MiB makes a backup unreadable: such content cannot be stored.
- Zip path escape, junctions, symlinks, false end-of-archive record: refused by the scan and `folder.rs`.
- Template cycles, depth, 16 MiB expansion, date offsets, slicing inside a character: all bounded.
- Import that stops half way: applied in one batch on the worker.
- Settings Reset for Backups prunes at once: it goes through `update_settings` and does not.
- Dialog focus trap and Cancel as default; Settings erase form; two-press backup delete: sound.
- Delete dialog in Manage lists naming another list after a change: it closes when the rows change.
- Tag dialogs acting on the wrong tag after a change: every edit in the dialogs happens with the window's own rows; no outside path that is easy to name.
- Quick add dropping a draft on Esc; palette strip by pointer only: decided.
- Onboarding: focus after each step, Esc on step one, Skip last in the Tab order: sound.
- Toast: keeps itself up while focused, F6, Esc: sound.
- Calendar arithmetic and month ends: sound; only the reader gap (F6) remains.
- Item editor Tab trap: Esc then Tab leaves, and a hint says so. The hint has no accessible role; too small to list.
- Menu type-ahead, item viewer scroll limits, command palette, tab bar, find bar, master password and unlock windows: nothing found.
- Unterminated CSV quote, CSV header, non-UTF-8 files, long titles, TextExpander caps: already in the plan.
- Second pass. `text_tools` find and replace (overlap, groups, line ends, `İ`), Trim, Dedupe and Sort: sound.
- `locale.rs` reading of Windows date and time patterns, two-digit years, typed dates: sound; a pattern it cannot read keeps the language's own.
- Beeftext matching mode: "strict" needs a boundary before the keyword, and so does a Snipdeck trigger; nothing is lost.
- Ditto memory limit reached half way leaves some clips with their shortened description: only for very large files, and a warning is shown.
- `CF_HTML` offsets with multi-byte text, wrong offsets, NUL and slack: handled and tested.
- PhraseExpress and clipboard-history decoding, backup listing and deleting: nothing found beyond the plan.
- Recent "most copies" and "days kept" typed digit by digit: already under F2.
- Start-up failure window: focus on each view and Esc are sound; its other faults are in the plan.

## 4. The weakest part

The weakest part is that each fix was made in the one place a tester named, while its siblings kept the fault: the reader's row in the Picker (F3) and choosers (F6), scrolling in "All lists" (F7), undo and focus in Manage lists (F12), focus after a question in Settings (F15), scrolling in Help (F16), and the backup number that was fixed for some keys and opened again by others (F2).
I would add one shared headless test that opens every list-like part with 30 rows and checks four things after End and Enter: the row is in view, the reader's focus or a live text names it, the focus is still on something, and Undo is reachable.
On the data side I would add one property to the writer, that everything `ArchiveWriter` accepts passes `check_archive_path`, because F1 stops backups, the one feature a person only checks after a loss.
