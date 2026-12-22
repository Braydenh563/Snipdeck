# Audit round 7, reader A: interface

Snapshot: HEAD of the checkout. No product file was changed. "Run" means a headless test (Linux, testing backend) failed at the
quoted assertion. "Read" means the code only. Nothing here was tried on Windows or with a real screen reader.

## 1. Coverage

### Pass A: the diff e370ee295664..HEAD

| File | Read | Not read, and why |
|---|---|---|
| `crates/snipdeck-ui/ui/*.slint` and `ui/components` | every changed hunk, except the next column | `gallery/inputs.slint` (demo window), `lib.slint` (exports): time |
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
| `components/item-card.slint` | 640-860, and every `accessible-` line | the rest of the body: time |
| `symbols.slint` | 560-1028 | 1-560: time |
| `colours.slint` | 640-1186, 1263-1420 | 1420-1770, 1800-2056: time |
| `main_window.slint` | 1900-2690 (sidebar, toolbar, heading, filter row), 3385-3425 | detail overlay, drag code, the list from 2690: time |
| `settings.slint` | 575-739, 840-1075, 1715-1800 | 1-575, 1075-1700: time |
| `editors.slint` | 1200-1300, 1480-1600 | the rest of the form body: time |
| `master_password.slint` | 222-300, 395-530 | - |
| `onboarding.slint` | 330-440 | the rest: time |
| `panel.slint` header, tab bar, rows, dock; Picker layout | - | not read: time |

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

### I7-2 Main: "Clear filter" and removing a filter chip leave nothing with the keyboard
- **Severity** medium (same class and grade as round 6 #11, which does not list these two). **Effort** S. **Proof** run.
- **Where** `crates/snipdeck-ui/ui/main_window.slint:2643-2650` (button), `:2628-2638` (chips). The empty-state action at `:3412` has the
  same shape; read only.
- **Steps** Filter Main by two kinds. Tab to "Clear filter" (or to a chip) and press Enter.
- **Happens** The control is destroyed with the keyboard on it. Down and then Ctrl+F still leave nothing focused. Only Tab (or a click)
  brings the keyboard back, and Tab starts again at the board button at the top of the window.
- **Should** The keyboard moves to the Filter button or the list, or to the next chip.
- **Why no test catches it** The filter tests call the callbacks; none looks at the focus afterwards.
- **Tried to disprove** Control: Ctrl+F works before the press. origin/claude/p6-interface does not change these lines.
- **Smallest fix** Add 1 to the existing `filter-focus` in both handlers and in the empty-state action.
- **Test** `interface-main-filter-focus.patch`, two tests:
  `I7 no keyboard after Clear filter [now, Tab, Ctrl+F]: [None, Some("Board: Work"), Some("Search items")]`, and the same for
  `chip Some("Template")`. (The Down then Ctrl+F result is from the first version of the test.)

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

## 4. Do the round-6 fixes hold

All rows are by reading; no round-6 fix was run again here.

| Number | Result |
|---|---|
| 3 | holds |
| 33 | holds |
| 72 | holds, in all six languages too |
| 5, 13, 19, 28, 41, 51 | not in snapshot (P6, in flight on origin/claude/p6-interface) |
| 4, 11, 20, 21, 22, 37, 40, 50, 61-65, 70, 73, 80-82 | not in snapshot (P9) |
| 2, 14, 23, 27, 34-36, 38, 39, 45, 66-69, 71, 83 | data and import items; not checked here |
