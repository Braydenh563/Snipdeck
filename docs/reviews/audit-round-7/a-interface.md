# Audit round 7, reader A: interface

Snapshot: HEAD of the checkout. No product file was changed. "Run" means a headless test (Linux, testing backend) failed at the
quoted assertion. "Read" means the code only. Nothing here was tried on Windows or with a real screen reader.

## 1. Coverage

### Pass A: the diff e370ee295664..HEAD

| File | Read | Not read, and why |
|---|---|---|
| `crates/snipdeck-ui/ui/*.slint` and `ui/components` | every changed hunk | - |
| `crates/snipdeck-ui/src` | every changed hunk | - |
| `crates/snipdeck-ui/lang` | all six catalogues and the `.pot`, by script; new strings by eye | the last few KB of the new strings were not read by eye |
| `crates/snipdeck-app` binding files, `wording.rs`, `toast.rs`, `selection.rs`, `item_editor.rs` | every changed hunk | - |
| test changes | skimmed only | time |

Translation checks: `python3 scripts/i18n.py check --strict` prints nothing. A separate script compared the sources and the
catalogues: 2170 strings in `.slint`, the same 2170 in the `.pot`; all six languages complete; no fuzzy flag, empty entry, stale
entry, wrong plural count or placeholder mismatch. One wording leftover: I7-6.

### Pass B: gaps left by round 6

| File | Read | Not read, and why |
|---|---|---|
| `components/tag`, `tooltip`, `suggest-dropdown` | all | - |
| `components/item-card.slint` | 560-1250 and every `accessible-` line | 1-560: properties and helpers |
| `symbols.slint` | 1-1028 | - |
| `colours.slint` | 640-1186, 1263-2056 | 1-640, 1186-1263: not in the gap list |
| `main_window.slint` | 1900-3425, 3425-3800 (sidebar, filter row, list, grid, Recent, drag, bulk bar, status, splitter, detail pane shell) | the detail pane's inner text layout |
| `settings.slint` | 40-300 in part, 575-1800, 2072-2236, 2405-2570 | 1800-2072 and 2236-2405 only at the places named in I7-2 |
| `editors.slint` | 955-1000, 1200-1300, 1398-1600, 1660-2340 | the board and list editors after 2340: grep only |
| `master_password.slint` | 222-300, 395-530 | - |
| `onboarding.slint` | 120-575 | - |
| `panel.slint` | 1700-2960, 3120-3426 (header, search, tab bar, strips, rows), 4085-4125 (dock) | 3426-4085: menus, grep only |
| `picker.slint` | 60-330, 470-874; key handler 330-470 in part | - |
| `gallery/inputs.slint`, `lib.slint` | the changed lines and the first 75 lines (demo window); exports | the rest of the demo |

Not checked: a button that switches itself off with its own press ("Next part" at the last part of a large text).

Pixels: about ten stored golden pictures were looked at (light, dark, high contrast, 225 %) and one new Colours picture at 225 %.
Not judged: high contrast in most windows, right-to-left, Chinese/Japanese/Korean layout.

## 2. Findings, worst first

### I7-1 Tab in a Code or Template item wipes the text field's Undo
- **Severity** medium. **Effort** M. **Proof** run.
- **Where** `crates/snipdeck-app/src/editor_binding.rs:958-968` (indent) and `:944-956` (placeholder completion);
  `crates/snipdeck-ui/ui/editors.slint:1019-1026` sets `has-backup = false`.
- **Steps** New item, kind Code. Type some text. Press Tab. Press Ctrl+Z.
- **Happens** Nothing. The indent stays, and the typing before it can no longer be undone either. Three presses change nothing.
- **Should** Ctrl+Z takes the indent back, then the typing before it.
- **Why no test catches it** The indent tests check the text after Tab, not Undo.
- **Tried to disprove** The test types and undoes inside the Code kind first, so neither the kind nor the shortcut is the cause. Slint
  clears a field's undo steps when the host sets its text. Placeholder completion takes the same path, but was only read, not run.
  Older than this diff. Not found in the round-6 list, the finish plan or the decisions; may be covered by the unseen branch
  claude/editor-edges.
- **Smallest fix** Keep a backup before the host changes the text, as the tools of the editor do, so Ctrl+Z and the Undo button restore it.
  That brings the indent back but not the older typing; full Undo needs the change made through the field itself.
- **Test** `interface-tab-indent-undo.patch`: `I7 three Ctrl+Z after a Tab changed nothing`, left and right both `"xyz    "`.

### I7-2 A control that goes away with its own press leaves nothing with the keyboard (class)
- **Severity** medium (same class and grade as round 6 #11, which lists only Clear Recent and its two sisters). **Effort** M: many places,
  one small line each. **Proof** run for the rows marked run, read for the rest.
- **Where** the table below. Cause: an `if` goes false, or the host sets a new model for a `for`, while the pressed control has the keyboard.
  Slint then has no focused control and the window's own key handler gets nothing.
- **Steps** The most ordinary one: in the item editor press Ctrl+F, look for a word, press Esc, go on typing. For the others: reach the
  control with Tab and press Enter or Space. A mouse press does not move the keyboard to a button, so the mouse is not hit there.
- **Happens** Nothing has the keyboard. After Esc in the find bar the typed letters go nowhere. Shortcuts of the window (Ctrl+F, Esc, arrows)
  do nothing until Tab or a click, and Tab starts again at the top of the window. In Settings, Esc no longer closes the window.
- **Should** The keyboard goes to the next control of the same row or list, or to the window's main scope.
- **Why no test catches it** Tests call the callbacks or look at the result, not at the focus afterwards.
- **Tried to disprove** Each run first checks that the control had the keyboard. Places that do hand on pass in the same runs (onboarding
  Back, backup Delete, the Panel's "Select items"). origin/claude/p6-interface does not change these places.
- **Smallest fix** Use what the files already have: a focus counter on the next control, `focus-items()` in Main, `focus-typing()` in the Panel,
  `scope.focus()` elsewhere.
- **Tests** `interface-main-filter-focus.patch` (3 tests), `interface-focus-class-ui.patch`, `interface-focus-class-panel.patch`.
  Assertion lines:
  `I7 nothing has the keyboard after (14): ["Settings, paste key: remove a program", ..., "Item editor, find bar: Esc", "Panel, Symbols, Styles,
  find bar: Esc"]`, then `after a loss: Esc closed 0 times; then Tab went to "Search settings"; Esc there closed 1`;
  `I7 no keyboard [now, Tab, Ctrl+F]: [("Clear selection", [None, Some("Board: Work"), Some("Search items")]), ("Move to Trash", [None, ...])]`;
  `I7 nothing has the keyboard after: ["Panel, select strip: Done", "Panel, delete strip: Done", "Panel, selection bar: Clear selection"]`.

| Window | Control | Place (`crates/snipdeck-ui/ui/`) | Proof |
|---|---|---|---|
| Main | Clear filter; a filter chip | `main_window.slint:2646`, `:2635` | run |
| Main | selection bar: Clear selection, Move to Trash | `main_window.slint:3587-3625` | run |
| Main | colour-label chip; action of the empty list | `main_window.slint:2624`, `:3405` | read |
| Panel | Done of the select strip and of the delete strip | `panel.slint:2307` | run |
| Panel | selection bar: Clear selection | `panel.slint:3263-3291` | run |
| Panel | Clear list, frame Done, row Undo, action of the empty list | `panel.slint:2301`, `:2337`, `:2938`, `:3218` | read |
| Settings | remove a program (paste keys; Recent) | `settings.slint:255`, `:152` | run |
| Settings | backup folder "Use the default"; Cancel of a backup row | `settings.slint:1982`, `:2114` | run |
| Settings | master password "Lock now" | `settings.slint:1745` | run |
| Settings | shortcut "Use {offered}" | `components/hotkey_health.slint:50` | run |
| Settings | Dismiss of a message | `settings.slint:2559` | run |
| Help | fix button of a check; Dismiss of a message | `help.slint:240`, `:574` | run |
| Item editor | Remove formatting | `editors.slint:1613` | run |
| Item editor | find bar closed with Esc | `editors.slint:1420` | run |
| Item editor | tag chip removed with Delete | `editors.slint:1970` | run |
| Panel, Symbols, Styles | find bar closed with Esc | `symbols.slint:482` | run |
| Settings | another paste key chosen for a program | `settings.slint:243` | run |
| Colours | last saved colour removed; fix button of the contrast check | `colours.slint:1722`, `:314` | read |
| Boards, Lists | Dismiss of a toast | `board_manager.slint:442`, list manager alike | read |

Hands the keyboard on already: Settings erase, backup delete, restore, import, set password; Main toast and detail pane; Panel toast, stack End,
shortcut sheet, rename, row delete; editor questions; startup failure; fill form; Colours recents and "Remove all"; tag, board and list rows;
menus and choosers; onboarding. Reached by pointer only: buttons on item cards, Symbols arrows.

### I7-3 Settings: the master password form says nothing when Windows refuses the key
- **Severity** low (rare cause). **Effort** S. **Proof** run for the silent form; the cause needs Windows.
- **Where** `crates/snipdeck-ui/ui/master_password.slint:296, 310, 333, 345`: together they show every problem this form can get except
  `key-rejected`. It comes from `controller/lock_ctl.rs:216`, through `master_finished` in `settings_binding.rs`.
- **Steps** Library open, master password set. Settings, Change (or Remove). Windows refuses to unprotect the key at that moment.
- **Happens** The form stays open with no message, so it looks as if the button did nothing.
- **Should** Show the message, as the unlock window does.
- **Why no test catches it** The new state is tested in the unlock window only.
- **Tried to disprove** Control: `Failed` in the same form is shown. Commit ea71c73 split this case off from `Failed`, which was shown.
- **Smallest fix** Add `key-rejected` to the condition at `:345`. Check the wording too: it speaks of unlocking.
- **Test** `interface-editors-and-master.patch`: `I7 the refused key is shown nowhere in the form`.

### I7-4 A hidden "Ask each time" bar swallows Esc
- **Severity** low. **Effort** S. **Proof** run.
- **Where** `crates/snipdeck-ui/ui/editors.slint:1284` tests `ask-open`; the bar is drawn only if `can-ask && ask-open` (`:1558`).
- **Steps** Item editor, open "Ask each time…", change the kind to Link, press Esc.
- **Happens** The first Esc closes a bar nobody can see; a second is needed. By reading: without Esc, the bar comes back when the kind
  returns to Text.
- **Should** The first Esc cancels the editor.
- **Why no test catches it** The Esc test keeps the bar on screen.
- **Tried to disprove** The test checks that the bar is gone and the focus is on the title before it presses Esc.
- **Smallest fix** Close the bar when `can-ask` turns false.
- **Test** `interface-editors-and-master.patch`: `I7 the Esc went to a bar nobody can see`, left `[]`, right `["cancel"]`.

### I7-5 Item editor: Ctrl+Z and Ctrl+F do not know the capital letter
- **Severity** low. **Effort** S. **Proof** run for Ctrl+Z with a capital Z; Ctrl+F read. That Caps Lock sends the capital needs Windows.
- **Where** `crates/snipdeck-ui/ui/editors.slint:1494` ("z") and `:1488` ("f").
- **Steps** Caps Lock on. Use a tool of the editor (for example "Ask each time…"), then press Ctrl+Z in the text.
- **Happens** The tool's change is not taken back.
- **Should** Work as in the main window, the Panel and the board manager, which test both "z" and "Z".
- **Why no test catches it** Tests send the small letter.
- **Tried to disprove** The same test passes with "z" and fails with "Z".
- **All key handlers checked (grep of `event.text ==` and its variants in every window)** Only these two lines test the small letter alone.
  Both letters are tested in: `picker.slint:456-470`; `components/text_field.slint:444-458`; `list_manager.slint:131`;
  `board_manager.slint:154-162`; `panel.slint:1563-1685` (19 places); `help.slint:144, 149`; `settings.slint:782, 786`;
  `editors.slint:1250-1263, 2552, 2556, 3008`; `main_window.slint:1708-1753, 2753-2824` (16 places). Type-ahead makes the letter small first
  (`list-nav.slint:11`); the shortcut recorder uses the key's name.
- **Smallest fix** Accept both letters in both lines.
- **Test** `interface-editors-and-master.patch`: `I7 Ctrl+Z did not take the tool back`.

### I7-6 Simplified Chinese still says 库 for the library in a few strings
- **Severity** low. **Effort** S. **Proof** read (script).
- **Where** `crates/snipdeck-ui/lang/zh-Hans/LC_MESSAGES/*.po`, lines 4736, 4739, 4815, 5293 (messages) and 5726 (search words; may be
  meant). Line 4818 is about software libraries and is right.
- **Steps** Use Snipdeck in Simplified Chinese; open the health check, or start it while the library is being updated.
- **Happens** The library is called 库 there and 资料库 everywhere else.
- **Should** 资料库 throughout, as commit 52418e7 set out to do.
- **Why no test catches it** The glossary check does not look for the bare word.
- **Tried to disprove** The plan row critic-mixed-nouns covers other nouns only.
- **Smallest fix** Change the four messages. **Test** a glossary rule: 库 without 资料 before it, with line 4818 excepted.

### I7-7 Colours tab at 225 % text: the contrast name runs into its ratio
- **Severity** low. **Effort** S. **Proof** run, and seen in the picture.
- **Where** `crates/snipdeck-ui/ui/colours.slint:1010-1035`.
- **Steps** Windows text size 225 %, Panel 320 px wide, Colours tab, Contrast section.
- **Happens** "On this colour" is drawn over "4.22:1". No overlap at 100 % or 150 %. In the same picture the letters of the Formats rows are
  cut at the bottom.
- **Should** Shorten the name or put the ratio on its own line; let the rows grow with the text.
- **Why no test catches it** The large-text test checks the height of the marks only. English only was measured.
- **Tried to disprove** Measured the drawn boxes, then looked at the picture.
- **Smallest fix** Give the name the width left of the ratio, with elide; scale the fixed row heights by the text size.
- **Test** `interface-colours-large-text.patch`: `I7 ["2.25: On this colour ends at 225, its ratio starts at 202"]`.

### I7-8 Picker at its real width: scope names are cut at large text, and German loses the Esc hint
- **Severity** low (Esc and Tab still work). **Effort** S. **Proof** run, and seen in the pictures.
- **Where** `crates/snipdeck-app/src/picker_binding.rs:35, 121` (always 560 px); `crates/snipdeck-ui/ui/picker.slint:246-256` (hints are dropped by
  window width, not by the width of the words), `:772-835` (footer), `:568` (chips).
- **Steps** Use Snipdeck in German at 100 % text and open the Picker. Then set Windows text size to 150 % or 225 %.
- **Happens** German at 100 %: the last footer hint "Esc Schließen" lies outside the window ("Schließen" ends at 619 px of 560); only the
  "Esc" key cap shows. German at 150 % and every language at 225 %, English too: the scope chips are squeezed and their names cut without
  dots; "All" shows as "A", "Diese Liste" as "Diese". The last name runs past the window: German 570 (150 %) and 626 (225 %), Spanish and
  French 582 (225 %).
- **Should** The comment at `:246` promises that "the use and Close hints stay, so the way in and the way out are always shown". Scope names stay readable.
- **Why no test catches it** Picker pictures are English; the 225 % picture is made 760 px wide, which the app never does.
- **Tried to disprove** The width is the app's own constant, used at every text size. English at 100 % fits in the same run. The run finds only what passes the window's edge; the squeezed names were seen in the pictures.
- **Smallest fix** Widen the window with the text size (this alone cures the chips at 225 % in the stored picture). Drop the secondary hints when the row's preferred width is larger than the window.
- **Test** `interface-picker.patch`, `i7_every_scope_chip_is_inside_the_window`: `I7 past the 560 px window`.

### I7-9 Picker: "This list" with no match says "Nothing pinned matches"
- **Severity** low. **Effort** S. **Proof** run.
- **Where** `crates/snipdeck-ui/ui/picker.slint`, the `body` of the empty state: it names every scope except the list and falls through to "pinned".
- **Steps** Open the Picker, choose the scope This list, type something that is not there.
- **Happens** "Nothing pinned matches “zz”." **Should** Speak of this list.
- **Why no test catches it** `crates/snipdeck-ui/tests/picker_logic.rs:718` expects the wrong sentence.
- **Tried to disprove** The scope is set to the list in the run, and the sentence is what a screen reader gets too.
- **Smallest fix** Add a list sentence and correct that test.
- **Test** `interface-picker.patch`: `I7 the scope is This list and the Picker says ["No matches", "Nothing pinned matches “zz”.", ...]`.

### I7-10 Paste stack: a two-figure place runs out of its mark at 225 % text
- **Severity** low. **Effort** S. **Proof** run.
- **Where** `crates/snipdeck-ui/ui/components/item-card.slint:494` (mark is 36 px at every text size).
- **Steps** Text size 225 %; put twelve items on the paste stack in the Panel.
- **Happens** The place of item 12 ends 12 px past its mark. One figure fits, and 100 % fits. **Should** Grow with the text.
- **Why no test catches it** No large-text test has a stack. **Tried to disprove** Three controls in the same run pass.
- **Smallest fix** Multiply the width by the text scale. **Test** `interface-picker.patch`: `I7 ["2.25: place 12 ends 12 px past the mark"]`.

### I7-11 Settings at 150 % and 225 % text, smallest width: two choices run out of the window, and shortcut lines cover the next row
- **Severity** low. **Effort** S. **Proof** run, and seen in the picture (German, 225 %).
- **Where** `crates/snipdeck-ui/ui/settings.slint:1106` and `:1356`: the choice is `360px * text-scale` wide, but the window may be
  `340px * text-scale` (`:309`). `crates/snipdeck-ui/ui/components/hotkey_health.slint:22-45`: a wrapped text in a row as high as one line.
- **Steps** Windows text size 150 % or 225 %, make Settings as narrow as it goes. For the second part use any language but English or Chinese.
- **Happens** In every language the last choice of "Search field" ("Always shown") and of "Open a docked Panel by" ("Hover and click") ends
  outside the window: 554 of 510 px at 150 %, 824 of 765 at 225 %. In German at 225 % it reads "Darüberfahren und K". In German, Spanish,
  French, Japanese and Portuguese at 225 % "Ready. Press Test to check it." wraps, and its second line is drawn over the separator, 14 px
  into the next row.
- **Should** Nothing is cut at the smallest width; the row grows with its text.
- **Why no test catches it** The large-text tests do not look for choices past the edge, and are in English.
- **Tried to disprove** The width is the window's own `min-window-width`. At 100 % the same run finds nothing.
- **Smallest fix** `min(360px * text-scale, the row's width)` in both places, or the smallest width at 376 px plus the scroll bar; give the shortcut
  text `min-height: self.preferred-height` (the import card does so; not tried here).
- **Test** `interface-settings-large-text.patch`: `I7 43 places:`, first line `1.5: choice "Always shown" ends at 554 of 510`.

## 3. Checked and dropped

- "Ask each time" bar at 225 % in a 520 x 620 window hides controls: run, passes; all stay in view.
- Undo in a text field garbles text after the host changed it: Slint clears the steps (the cost is I7-1).
- Reason for left-out texts wrong after a restore: a backup that needs a password stops before that point.
- A number typed in Settings is lost on close, Ctrl+W or Back up now: `finish_typing` is called.
- "Use last answers" leaves the keyboard on a disabled button: `next_open` (`fill.rs:283`) falls back to the last open field.
- Item menu rows shift after "Make it a template": the indices match.
- Esc in a number field closes Settings: the field takes it first.
- Health check names the wrong reason for a skipped trigger: the order matches `SkipReason::ALL`.
- Clearing the filter leaves a label filter: `main_clear_filter` (`main_ctl.rs:594`) resets the whole filter.
- Placeholder choice, unused names and the restore of a selection: sound by reading.
- Symbols strip keeps its position when a kind with fewer groups is chosen (`symbols.slint`, near 625): no visible harm shown; not proved.
- Placeholder help in the editor at 150 % and 225 %: the line box of the help text overlaps the next button by 4 px; in the picture the letters
  do not touch.
- Main: Esc is handled in two branches; the second is never needed. No harm.
- Esc of the shortcut sheet, the dock preview and the dock tab: sound by reading.

### Measured: the new parts of the diff

Headless run, English, German and Simplified Chinese, 100 / 150 / 225 % text, each window at the smallest width it allows. Looked for controls
outside the window and controls drawn over each other; German and Chinese pictures at 225 % were looked at.

| Part | Result |
|---|---|
| "Ask each time" bar; fill form with "Use last answers" (on and off); start-up failure, also when the library could not be put aside; "updating" window | no overflow, no overlap |
| Editor of a learned template | only the 4 px above |
| Settings import card and master password form | the new rows fit; older rows of the page do not: I7-11 |

At 225 % the summary beside "Use last answers" is cut to a few letters; the button's tooltip and spoken name carry all of it.

Contrast of the colour pairs the new parts use, worked out from `design/tokens/palette.json` (light / dark):

| Pair | Ratio |
|---|---|
| main text, secondary text on the window colour | 16.35 / 15.79, 6.19 / 7.15 |
| error text on the window colour and on a card | 6.49 / 11.33, 6.89 / 10.71 |
| limit notice of a number field | 8.42 / 11.62 |
| button text on the accent colour | 4.62 / 4.62 |
| focus ring on the window colour (needs 3) | 4.35 / 8.28 |

All pass. In high contrast these colours map to the window and highlight pairs of Windows (`theme.slint:135-179`); not measured there.

### Read by a screen reader: the new controls (by reading; no real reader was used)

| Control | Name, role, value, state | Change announced |
|---|---|---|
| "Ask each time" button and bar | name on every control; checkbox has its state and the count in its name | yes: message polite, error assertive |
| Number field | spin box with name, value, limits, step; the limit notice is its description | no live region for "Lowest: N" / "Highest: N"; the value itself changes |
| Start-up failure | group with the whole text; folder and details are read-only fields with name and value | yes: "could not be put aside" and the restore text, polite |
| Updating window | text | yes, polite |
| "Use last answers" | name includes the answers; disabled state gives its reason | no: how many were filled is not said; the keyboard moves to the next open field |
| Learned-template note, editor notice, import card lines | text with a name | no; they are there when the part opens |

No control without a name was found. The two "no" rows were not made a finding: the effect needs a real screen reader on Windows.

## 4. Do the round-6 fixes hold

3 and 33 were run (the existing tests passed); the other rows are by reading.

| Number | Result |
|---|---|
| 3 | holds (run: `a_typed_number_of_backups_to_keep_is_applied_once_when_it_is_finished` and `a_click_elsewhere_finishes_a_typed_number_of_backups`) |
| 33 | holds (run: `enter_passes_a_switched_off_last_field_and_pastes`) |
| 72 | holds, in all six languages too (a text; read) |
| 5, 13, 19, 28, 41, 51 | not in snapshot (P6, in flight on origin/claude/p6-interface) |
| 4, 11, 20, 21, 22, 37, 40, 50, 61-65, 70, 73, 80-82 | not in snapshot (P9) |
| 2, 14, 23, 27, 34-36, 38, 39, 45, 66-69, 71, 83 | data and import items; not checked here |
