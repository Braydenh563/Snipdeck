# Audit round 7, suite A: summary

Snapshot 2375fcc1. No product code was changed. Nothing ran on Windows or with a real screen reader.

**Critical 0, high 0, medium 7, low 19.**

- Every medium finding was read again in the code by the coordinator, and its proving test was run again: each fails for the stated reason.
- The proving tests of the low findings were run again from the final patches too, and fail as described.
- "Run" means a small test asserts the right behaviour and fails today. The tests are patches in `a-proofs/`; each applies to the
  snapshot with `git apply`. "Read" means the code was read only.
- Details, steps, fixes and tests: [data](a-data.md), [platform](a-platform.md), [flows](a-flows.md), [interface](a-interface.md).

## Findings, worst first

Paths are under `crates/`.

| Id | Severity | Problem | Where | Proof | Effort |
|---|---|---|---|---|---|
| F7-5 | medium | `{calc}` with decimals can paste a sum one cent too low, without a word: 19 % of 1.50 gives 0.28, not 0.29 | `snipdeck-core/src/template/calc.rs:377` | run | S |
| F7-1 | medium | A template made from examples is lost without a word when Main closes to the tray: its editor keeps no draft | `snipdeck-app/src/controller/editor_ctl/open.rs:174`, `controller/editor_ctl.rs:707`, `:788` | run | S |
| I7-2 | medium | A control that goes away with its own key press leaves nothing with the keyboard. Most ordinary case: Ctrl+F then Esc in the item editor, then typing goes nowhere. About 30 places in Main, Panel, Settings, Help, the editor and Symbols | `snipdeck-ui/ui/editors.slint:1420`, `symbols.slint:482`, `main_window.slint:2646`; table in the report | run for 21 places, read for the rest | M |
| F7-10 | medium | After "Erase library", Recent can show a picture of the erased library in place of a new one, until restart | `snipdeck-app/src/binding.rs:3064`, `:3086` | run | S |
| F7-2 | medium | A group holding groups two deep cannot be moved to another list: always an error | `snipdeck-app/src/controller/main_ctl/items.rs:588-592` | run | S |
| I7-1 | medium | Tab in a Code or Template item empties the text field's Undo: neither the indent nor the typing before it can be taken back | `snipdeck-app/src/editor_binding.rs:958-968` | run | M |
| F7-6 | medium | A placeholder chip pressed right after typing a blank's name goes inside that blank and breaks the template | `snipdeck-app/src/item_editor.rs:384-387` | run | S |
| D7-1 | low | One damaged Sensitive item blocks every master password change, and the message wrongly says to clear Recent (round 6 #42 does not hold) | `snipdeck-store/src/keys.rs:135-141`, `snipdeck-app/src/controller/lock_ctl.rs:89` | run; the message is read | S |
| F7-7 | low | An open fill form shows a Sensitive template's text once that template is deleted | `snipdeck-app/src/controller.rs:849` | run | S |
| P7-1 | low | A template that ends in a key can empty the clipboard and say "Copied" when another window comes forward | `snipdeck-app/src/usecase.rs:482-489` | run | S |
| D7-3 | low | A restore does not bring back the first of two equal items; its trigger, tags and label stay lost | `snipdeck-portable/src/decoded.rs:262-276` | run | S |
| D7-2 | low | A restore into an empty library joins two lists, or two boards, of one name. Three tests expect this for lists and no decision covers it: decide, then fix or drop | `snipdeck-portable/src/plan.rs:700`, `:723` | run | S |
| F7-4 | low | Pin, Sensitive, Copy and the paste stack in the Panel's item menu act on one row when several are marked | `snipdeck-app/src/controller/panel.rs:562-584` | run for Pin, read for the rest | S |
| F7-3 | low | The Panel's command palette offers "Group", which groups Main's rows | `snipdeck-app/src/commands.rs:616` | run | S |
| F7-8 | low | After a reset of the shortcuts, one that Windows refused is shown as ready | `snipdeck-app/src/settings_binding.rs:1931-1942` | run | S |
| F7-9 | low | Reset does not put "When Windows starts" back in the start-up entry | `snipdeck-app/src/settings_binding.rs:1931` | run with a fake host; the entry needs Windows | S |
| I7-3 | low | The master password form says nothing when Windows refuses the key | `snipdeck-ui/ui/master_password.slint:296-345` | run; the cause needs Windows | S |
| I7-5 | low | The item editor ignores Ctrl+Z and Ctrl+F when the letter arrives as a capital (Caps Lock) | `snipdeck-ui/ui/editors.slint:1494`, `:1488` | run for Z, read for F; Caps Lock needs Windows | S |
| I7-4 | low | A hidden "Ask each time" bar swallows Esc | `snipdeck-ui/ui/editors.slint:1284` | run | S |
| I7-9 | low | Picker, "This list" with no match says "Nothing pinned matches"; a test expects the wrong sentence | `snipdeck-ui/ui/picker.slint`, `snipdeck-ui/tests/picker_logic.rs:718` | run | S |
| I7-8 | low | The Picker is always 560 px wide: scope names are cut at large text, and German loses the Esc hint at 100 % | `snipdeck-app/src/picker_binding.rs:35` | run | S |
| I7-11 | low | Settings at its smallest width and large text: two choices end outside the window, one line covers the next row | `snipdeck-ui/ui/settings.slint:1106`, `:1356`, `components/hotkey_health.slint:22-45` | run | S |
| I7-7 | low | Colours at 225 % text: a contrast name is drawn over its ratio | `snipdeck-ui/ui/colours.slint:1010-1035` | run | S |
| I7-10 | low | Paste stack at 225 % text: a two-figure place runs out of its mark | `snipdeck-ui/ui/components/item-card.slint:494` | run | S |
| P7-2 | low | Caps Lock changed at an administrator prompt can stay wrong in the typing hook (a gap in the fix of round 6 #15) | `snipdeck-platform/src/windows/typing_hook.rs:529-531` | read, needs Windows | S |
| I7-6 | low | Four Simplified Chinese messages still use the old word for the library | `snipdeck-ui/lang/zh-Hans/LC_MESSAGES/snipdeck-ui.po:4736` and on | read | S |

Not counted, worth one line of code: `snipdeck-portable/src/export.rs:455` marks a file as written before the write succeeds. No path in
the app reaches it today (see "Checked and dropped" in the data report).

## Do the round-6 fixes hold

- Do not hold in full: #42 (D7-1) and #15 (P7-2, one gap).
- Shown by a run: #2, #3 and #33. The other fixes in the snapshot hold by reading; the live behaviour of the Windows ones is not verified.
- Not in the snapshot, so not judged: the undo and lock package (UL), P6 and P9. The rows are in section 4 of each report.

## What was run and passed

Export and import round trips, restore and rebuild, backups across password changes, every older schema version, interrupted restore,
password change and migration, random group steps, a full disk during export, and missing files. Sizes are in section 5 of the data
report. All six translations are complete, with no placeholder or plural fault. New colour pairs pass in light and dark by calculation.

## Coverage gaps

- **Windows:** everything in `snipdeck-platform/src/windows` was read and mostly compared with Microsoft Learn, never run. DPAPI, Hello, file
  locks, sign-out, a lost key file, the real start-up entry and round-6 #32 in use need Windows.
- **Screen reader and high contrast:** names and roles were read in the code; nothing was heard. High contrast was traced to the
  Windows colours, not measured. Whether a number field's limit and "Use last answers" should be announced is open.
- **Data:** not run: a read-only folder, a full disk during the sweep or checkpoint, a killed process. Not read: the unchanged bodies of the
  Beeftext, CopyQ, Espanso, expander, history, PhraseExpress and TextExpander importers, `ditto.rs` after 420, `recent.rs` 1-215, and part of
  `archive_job.rs`.
- **Flows:** learned templates from items with HTML, and from identical or empty examples, were not run. The middle of `render` in
  `settings_binding.rs` was skimmed. Whether a library repair shows old pictures as F7-10 does was only read.
- **Interface:** Panel menus (`panel.slint` 3426-4085) and the board and list editors (`editors.slint` after 2340) by search only. Not read: the
  inner layout of Main's detail pane, part of `settings.slint` 2236-2405. Not checked: buttons that switch themselves off with their own press.
- **Unseen branches:** `claude/p10-clipboard-edges` and `claude/editor-edges` were not on the remote. They may already cover P7-1, F7-6 and I7-1.
