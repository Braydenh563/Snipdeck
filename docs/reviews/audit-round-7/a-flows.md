# Audit round 7, suite A: flows (snapshot 2375fcc)

`src` below is `crates/snipdeck-app/src`. Line numbers are those of the snapshot.

## 1. Coverage

### Pass A: the diff since e370ee295664

| File | Lines read | Not read, and why |
|---|---|---|
| src/last_answers.rs | all | |
| src/fill.rs | 1-560 | the rest: its tests |
| src/fill_binding.rs | the diff | the unchanged part |
| src/controller/use_ctl.rs | all (1-1981) | |
| src/usecase.rs | the diff, 1-620, 820-880 | the unchanged rest |
| src/item_editor.rs | the diff, 305-560 | the unchanged rest |
| src/editor_binding.rs | the diff, 318-420, 700-850 | the unchanged rest |
| src/selection.rs | 1-330, names of the tests | the test bodies |
| src/held.rs, src/ownership.rs | held all; ownership 1-140 | ownership tests |
| src/controller/editor_ctl.rs, editor_ctl/open.rs, editor_ctl/save.rs | 395-900; 60-638; 1-420 | |
| src/controller/settings_ctl.rs | the diff | the unchanged rest |
| src/controller/history_ctl.rs, trigger_ctl.rs, toast_ctl.rs, library.rs, main_ctl.rs, main_ctl/items.rs, main_ctl/detail.rs, commands_ctl.rs, grab_ctl.rs, group_ctl.rs, panel.rs, recent_ctl.rs | the diffs, and what pass B lists | |
| crates/snipdeck-core/src/template/ask.rs, learn.rs, calc.rs, locale.rs, template.rs | ask all; learn 1-980; calc diff and 235-330; locale diff; template.rs in parts | learn beyond 980: tests |
| crates/snipdeck-ui/ui/editors.slint, template_fill.slint | 893-1000 and 1484-1520; the diff | layout: another area |

### Pass B: gaps of round 6

| File | Lines read | Not read, and why |
|---|---|---|
| src/controller/main_ctl/items.rs, lists.rs, boards.rs, editors.rs, detail.rs | all | |
| src/controller/group_ctl.rs, create_ctl.rs, recent_ctl.rs, colour_ctl.rs, commands_ctl.rs, item_menu.rs | all (item_menu without its tests) | |
| src/controller/palette_ctl.rs | from line 60 | the names at its top |
| src/controller/panel_select.rs, panel.rs | all; 336-1193 | panel.rs 1-335 |
| src/controller/colour_main.rs | 40-168 | |
| src/controller/panel_ctl.rs, controller.rs, lock_ctl.rs | 600-736; 1480-1720; 770-853 | the view building in controller.rs: time |
| src/commands.rs, command_binding.rs | 555-680; the context it fills | the table of words |
| src/main_window.rs | 734-900, 1105-1860 | 900-1105, tree and tag building: time |
| src/panel.rs (rows, marks, cursor) | 330-1057 | 1-330, 1070 on |
| src/main_binding.rs | 280-420 | render (2001-): time |
| crates/snipdeck-store/src/groups.rs, items.rs | 58-80, 359-422; 560-625, 678-704 | |

### Round two: what passes A and B left out

| File | Lines read | Not read, and why |
|---|---|---|
| src/settings.rs | 121-360, 700-960, 1160-1202, 1295-1902 | the rest: doc comments of the fields, and tests |
| src/controller/settings_ctl.rs | all | |
| src/history.rs, controller/history_ctl.rs | 95-560, 573-1110; 66-660 | tests |
| src/controller/group_ctl.rs, main_ctl/items.rs, lists.rs, boards.rs, editors.rs | again, for groups: 95-420 and 645-900; 170-300 and 540-700; 270-400; 200-360; 330-460 | |
| src/controller/main_ctl/list_manager.rs, main_binding/list_manager.rs | all | |
| src/starter.rs, controller/views.rs, query_wait.rs, last_answers.rs | all | |
| src/index_cache.rs, src/toast.rs | 1-560; 1-877 | tests |
| src/main_window.rs, src/controller.rs | 900-1105; 520-1480 | |
| src/controller/use_ctl.rs, item_editor.rs | 455-560; 300-563 | (round one read the rest) |
| src/binding.rs | 60-3150 | tests |
| src/settings_binding.rs | all but its tests | the middle of `render` was only skimmed |
| crates/snipdeck-store/src/groups.rs, items.rs | 1-760; 121-150, 488-507 | |
| crates/snipdeck-portable/src/plan.rs | 800-910 (groups) | the rest: the data area |

## 2. Findings

### F7-1 A template made from examples is lost without a word when the Main window closes

- Severity: medium. Effort: S. Proof: run. It fails with `assertion left == right failed: the template is kept as a draft`, left `""`, right `"Hi {field:Customer},\nyour order {field:Order} has left our warehouse.\nBest, Sam"` (`learned_template.rs:292`).
- Where: `src/controller/editor_ctl/open.rs:174` (`slot.no_draft = true`), `src/controller/editor_ctl.rs:707` (`item_editor_autosave` returns early), `src/controller/editor_ctl.rs:788` (`item_editor_park` drops the slot), called from `src/editor_binding.rs:329-335`; the owner closes at `src/main_binding.rs:1581` (Main) and `src/binding.rs:766` (Panel).
- User steps: in Main select two similar text items, "Make a template from these…", rename the blanks and polish the text, then close Main with its X (the app goes to the tray).
- What happens: the editor closes with Main, without a question or a toast. Everything typed is gone; "New item" opens empty. A crash loses it too, since no draft is ever written.
- What should happen: the text comes back, as an ordinary new item's does. The function's own words say it "keeps what was typed as its draft".
- Also hit by every other editor opened with supplied text, such as "More options" of quick add. The examples stay, so the template can be made again; the edits cannot.
- Why no test catches it: the parking tests (`controller/tests/panel_select.rs:886-919`) use ordinary editors, and the learned-template tests never close the owner.
- Tried to disprove: looked for a close question (there is none on this path), for another keeper of the text (`latest` is only for Sensitive text), and in the undo-and-lock branch (it adds more `no_draft`, not less).
- Smallest fix: set `no_draft` only when a draft of a half-typed new item is on disk; when one is, let parking say that the text was not kept, or refuse to close.
- Failing test: `a-proofs/flows-learned-template-lost.patch`.

### F7-2 A group with groups two deep inside it cannot be moved to another list

- Severity: medium. Effort: S. Proof: run. It fails with `assertion left == right failed: the whole branch left`, left `["Outer", "Inner", "Deep", "One", "Two", "Three", "Greeting"]`, right `["Greeting"]` (`group_nesting.rs:411`). The store's refusal as the cause is read, not printed by the test.
- Where: `src/controller/main_ctl/items.rs:588-592` (`main_move_to`), refused by `crates/snipdeck-store/src/groups.rs:359-399`.
- User steps: in a list on Manual sort make a group in a group in a group (three levels, which the app allows). On the outermost header choose "Move to list…" and pick a list.
- What happens: a red toast says it failed, and nothing moves. It fails every time.
- What should happen: the whole branch moves, as a group with one level inside does.
- Cause: each nested group is made again with only the items directly in it (`old.items`). The store wants a nested group's members to be members of its parent, but the third level's items are still held by the outermost. A middle group with no items of its own is refused as well ("group member" not found).
- Why no test catches it: `group_nesting.rs:269` and `:298` move two levels only.
- Tried to disprove: the undo-and-lock branch has the same lines; the store has no path that lets a member skip a level; nothing in the plan or the round-6 list names it. The library is unchanged after the failure (one transaction).
- Smallest fix: give a nested group its whole run (its own items and those nested in it), in place of `old.items`.
- Failing test: `a-proofs/flows-group-three-levels-move.patch`.
- Same mistake elsewhere: looked for it in round two and found none. This move is the only caller that makes a nested group again with `create_group` and its direct members alone. Undo of an ungroup and Redo of a group go through `restore_group` or work outermost first; an import makes each parent whole; Restore from the Trash and a list moved to another board never touch the groups. There is no copy of a list, a group or a board. Three levels were run through ungroup, delete, duplicate, nesting in and out, a member's Restore, a list's Restore, a board's Restore, a board move, and Undo and Redo of these: all hold.

### F7-3 The Panel's command palette offers "Group", which groups the Main window's rows

- Severity: low. Effort: S. Proof: run. It fails with `acts on Main's rows` (`commands.rs:1058`). That Main's rows are then grouped is read.
- Where: `src/commands.rs:616` (`ctx.has_item && ctx.in_list`), run at `src/controller/commands_ctl.rs:241`.
- User steps: Main last showed list A. In the Panel, with an item of list B selected, press Ctrl+K and choose the group command.
- What happens: the row at Main's cursor (or Main's old selection) in list A is grouped. The Panel's item is untouched.
- What should happen: like Move, Tags and Make template, it is not offered for a Panel row (or it groups that row). The palette says it acts on the row the Panel had selected.
- Why no test catches it: the test for a Panel row (`commands.rs:1045-1047`) checks only Make template, and 1575-1587 only Move and Tags.
- Tried to disprove: `run_item_command` takes the Panel's item and then answers false for a group command, so the call falls through to `main_group_marked(cursor)`. Undo works, hence low.
- Smallest fix: `ctx.main_item && ctx.in_list`.
- Failing test: `a-proofs/flows-panel-palette-group.patch`.

### F7-4 In the Panel's item menu, Pin acts on one row when several are marked

- Severity: low. Effort: S. Proof: run for Pin. It fails with `assertion left == right failed: both marked rows are pinned`, left `1`, right `2` (`panel_select.rs:2374`). Sensitive, Copy and the paste stack: read.
- Where: `src/controller/panel.rs:581-584` (Pin); the same for Sensitive (562-565), Add to paste stack and Copy beside it.
- User steps: mark three rows in the Panel, right-click one, choose Pin (or Sensitive).
- What happens: only the row clicked changes. Move to, Colour, Tags, Duplicate, Group and Delete in the same menu act on all three, and Pin in Main pins them all.
- What should happen: the same as its neighbours, or a row that cannot act on several is off. For Sensitive it matters most: two of the three stay plain, and only the missing lock on their rows says so.
- Why no test catches it: `the_item_menu_on_a_marked_row_acts_on_every_marked_row` tries only Delete.
- Tried to disprove: no word in SPEC, DESIGN, the plan or the decisions says that these rows act on one item.
- Smallest fix: use `targets` for Pin and Stack; switch Sensitive off with several rows marked, as Edit is in Main.
- Failing test: `a-proofs/flows-panel-menu-pin-marked.patch` (Pin only).

### F7-5 A sum with decimals can be a cent too low

- Severity: medium. Effort: S. Proof: run. It fails with `assertion left == right failed: rounded to the cent`, left `["5 % of 2.50: 0.12, not 0.13", "10 % of 1.05: 0.10, not 0.11", "19 % of 1.50: 0.28, not 0.29"]`, right `[]` (`template/tests.rs:1475`).
- Where: `crates/snipdeck-core/src/template/calc.rs`, `format_number` (`write!(text, "{value:.places$}")`).
- User steps: a template with `{number:Price}` and `{calc:Price*10/100|2}`. Type 1.05.
- What happens: 0.10 is pasted. A half goes to the even digit, and sums that are not exact in binary (0.285 is held as 0.28499…) go down. Counted outside the app with the same arithmetic, over all prices from 0.01 to 100.00: 500 of 10,000 are a cent off at 10 %, 250 at 5 %, 50 at 19 %, none at 20 %. Whole numbers do it too: 2.5 with `|0` gives 2.
- What should happen: 0.11, as a spreadsheet and an invoice have it.
- Why no test catches it: the tests of `format_number` and of sums use values that are not halves.
- Tried to disprove: SPEC 5.4a and the user guide promise "with 2 decimals" and name no other rounding; no decision or earlier review speaks of it; the open branches do not touch the file.
- Smallest fix: before writing, round half away from zero on the value's 15 significant digits.
- Failing test: `a-proofs/flows-sum-rounding.patch`.

### F7-6 A placeholder chip pressed after typing a blank's name goes inside that blank

- Severity: medium. Effort: S. Proof: run. It fails with `assertion left == right failed`, left `"{field:Customer{number:Name}}"`, right `"{field:Customer}{number:Name}"` (`item_editor.rs:1701`). That the caret stands there after typing is read.
- Where: `src/item_editor.rs:384-387` (`choose_placeholder`, the branch with no words selected).
- User steps: in a template select a word and press the Field chip. The name of the blank is now selected; type "Customer" over it. Press another chip.
- What happens: the caret is still before the closing brace, so the second placeholder lands inside the first. The template no longer parses.
- What should happen: it goes in after the first, as it does when the name is still selected. The function's own words say "no token goes inside another one".
- The editor's Undo takes it back, so nothing is lost.
- Why no test catches it: `a_placeholder_never_goes_inside_another_one` tries only selections.
- Tried to disprove: the window passes its anchor and caret on unchanged (`editor_binding.rs:877-903`); no earlier review names it. May be covered by an unseen branch (editor-edges).
- Also there: the Optional chip pressed inside an optional section puts a section in a section when nothing is selected, or when a selection starts in the opening tag and ends in the section. The guard against it counts only what stands before the selection, and runs only when words are selected.
- Smallest fix: use `past_placeholder` for the caret in that branch, and test for an open section at the place where the token goes in.
- Failing test: `a-proofs/flows-chip-inside-chip.patch`.

### F7-7 An open form shows a Sensitive template's text once the template is deleted

- Severity: low. Effort: S. Proof: run. It fails with `shown: Some("secret ‹Name›")` (`learned_template.rs:291`).
- Where: `src/controller.rs:849` (`fill_view`: `is_ok_and(|i| i.sensitive)`).
- User steps: use a Sensitive template, so its form opens with the preview masked. Leave it open and delete the template in Main.
- What happens: the form stays, and its preview now shows the text unmasked. `store.item` finds no live item, and that counts as not Sensitive.
- What should happen: it stays masked. The comment above the line says "an unreadable item masks too".
- Low, because it takes two windows and a delete by the same person. It matters on a shared screen.
- Why no test catches it: the masking tests keep the item.
- Tried to disprove: nothing closes the form on a delete; locking closes it correctly (`close_sensitive_fill` treats an unreadable item as Sensitive); no open branch changes the line.
- Smallest fix: `map_or(true, |i| i.sensitive)`, or close the form.
- Failing test: `a-proofs/flows-deleted-sensitive-form.patch`.

### F7-8 After "Reset" of the shortcuts, one that Windows refused is shown as ready

- Severity: low. Effort: S. Proof: run. It fails with `Ctrl+Shift+Space belongs to another program, the row says Ready` (`settings_window.rs:4277`).
- Where: `src/settings_binding.rs:1931-1942` (`apply_section_to_host`). It clears the problems that are gone, but never tells the controller the new ones, as `settled_hotkeys` does.
- User steps: another program owns the Picker's default shortcut, so the user chose another. Press Reset on the Shortcuts section. Close Settings and open it again.
- What happens: at the reset the row says why it fails. After reopening, the row looks fine while the shortcut does nothing. The reset's Undo goes the same way.
- What should happen: the row keeps saying that the shortcut does not work. It does after the next start, which registers them all again.
- Why no test catches it: no reset test has a shortcut in use elsewhere.
- Tried to disprove: `hotkey_health` reads only the controller's list; the open branches have the same lines. The known fault of round 6 (Undo from the Panel or Main does not register again) is another one.
- Smallest fix: `ctl.set_hotkey_problems(&problems)` in place of the loop.
- Failing test: `a-proofs/flows-reset-shortcut-refused.patch`.

### F7-9 "Reset" does not put "When Windows starts" back in the start-up entry

- Severity: low. Effort: S. Proof: run with a fake host. It fails with `assertion left == right failed: the entry`, left `Some(false)`, right `Some(true)` (`settings_window.rs:4268`). The real entry needs Windows.
- Where: `src/settings_binding.rs:1931` on (`apply_section_to_host`, section 3), against `:2092` (`panel_start_visible_chosen`), which rewrites the entry.
- User steps: "Start with Windows" on, "When Windows starts" set to Show the Panel. Reset that section and restart Windows.
- What happens: Settings says "Stay in the tray", but the Panel opens, once: that start writes the entry anew (`main.rs:435`). The reset's Undo is wrong the other way round. The Store build is not hit, since it reads the setting.
- What should happen: the entry changes with the setting.
- Why no test catches it: the reset tests do not look at the start-up entry.
- Tried to disprove: no other code writes the entry after a reset; nothing in the plans or reviews names it.
- Smallest fix: in section 3, rewrite the entry the way the choice itself does.
- Failing test: `a-proofs/flows-reset-start-up-entry.patch`.

### F7-10 After "Erase library", Recent can show a picture of the erased library

- Severity: medium. Effort: S. Proof: run, with a fake clipboard and a real erase. It fails with `assertion left == right failed: the new picture's own thumbnail`, left `(12, 8)` (the erased picture's size), right `(5, 9)`.
- Where: `src/binding.rs:3064` (`THUMBS`) and `:3086` (`recent_thumb`). Pictures are kept by entry number only, and nothing empties them. `src/controller/settings_ctl.rs:1132` (`erase_library`) makes a new database, where the numbers start at 1 again.
- User steps: Recent on. Copy a picture and look at Recent. Erase the library. Copy another picture, and look at Recent again.
- What happens: if the new entry gets the number of an old picture that was shown, its card shows the old, erased picture until Snipdeck restarts. Use pastes the right one.
- What should happen: the card shows the new picture, and nothing of the erased library is left.
- Why no test catches it: `a_recent_thumbnail_is_built_once_per_entry` tests one library only; the erase tests do not look at Recent.
- Tried to disprove: the numbers are never reused within one library (AUTOINCREMENT), so only a new database does it; `erase_library` empties the search index and the Undo steps, but not this. Library repair also makes a new database (`settings_ctl.rs:872`), so it may do the same (read only). No earlier review names it.
- Smallest fix: empty `THUMBS` when the store is replaced.
- Failing test: `a-proofs/flows-erased-thumbnail.patch`.

## 3. Checked and dropped

- A tick box and a text question of one name: the parser refuses it (`ConflictingPrompt`).
- Last answers offered after their item was deleted or made Sensitive, or after the library was replaced: `offered_answers` asks the store again and `prune_answers` drops them; locking clears them.
- A template edited while its form is open: the use answers "needs answers" again and the form reopens.
- A grabbed selection leaking into the next use: it is taken once (`selection_for_use.take()`).
- Learned title from a Sensitive item: left empty, the item is Sensitive, and a locked library refuses first.
- A Sensitive snippet pulled into a template: `StoreSnippets::text_of_item` answers unusable.
- A trigger saved on an item made Sensitive behind the editor: the store refuses it (`triggers.rs:183-187`) and expansion skips Sensitive items.
- Undo of a chip or of Ask each time after typing: typing resets the kept state.
- "New tag" from the chooser ticking another tag: the two tag lists have the same order.
- A group left over from a cancelled group chooser moving with a later item: cleared when the item chooser opens (`main_ctl/items.rs:78`).
- Undo of a drag to a list losing group membership: covered by the undo-and-lock branch.
- The Detail pane showing an item's old text after it became Sensitive: its key holds the change time, which that edit writes.
- Move, Tags and Make template from the Panel's palette acting on Main's rows: not offered (`main_item`).
- A colour save that fails after making its list: the list goes back to the Trash and the setting is cleared.

Round two, by run unless it says read:

- Last answers across a nested snippet with the same name, a field of another kind, a choice without that option, and a template edited since: only answers that fit are offered. There is no switch to stop remembering answers, so that crossing does not exist.
- Learned templates from emoji, combining marks, flags, CRLF, literal braces, existing placeholders, backslashes, percent signs, three examples and long text: they parse and give each example back. White space at the very end is dropped, and with mixed line ends the first example's are used. The Sensitive source stays Sensitive.
- Chips over every selection of five awkward texts: no character is cut, and apart from F7-6 what parsed still parses.
- Sums: negatives, German and French numbers, an empty number, division by zero. An overflow shows `#DIV/0!`, as `calc.rs` documents. `%` and a decimal comma in the sum itself are refused.
- Repeated fields, defaults, an empty option and a section that is off: right.
- Marks after a filter change in the Panel: rows out of view are not marked, so no action reaches them.
- Undo after the last member is dragged out of a group (the group is not brought back): known, in the undo-and-lock branch.
- A member in the Trash, its group ungrouped, then Undo twice: the member comes back one level too high. The undo-and-lock branch covers it (`HiddenParts`; read).
- A click within 120 ms of typing one Chinese, Japanese or Korean letter in the search may act on the row that stood there before (`binding.rs:609-616`; read). Too rare to report.

## 4. Do the round-6 fixes hold

Read, not run.

| No. | Result |
|---|---|
| 1 rebuild ending after a lock | holds: `settings_ctl.rs:576-580` stops before anything is touched |
| 5 "Delete for good?" keeps a row number | not in snapshot (interface branch) |
| 6 Sensitive editor text lost at unlock | not in snapshot (undo-and-lock branch) |
| 13 Main's cursor keeps a row number | not in snapshot (interface branch); `main_window.rs:843` still only clamps |
| 16, 17, 18, 25, 58, 59, 60, 74, 75, 79 | not in snapshot (undo-and-lock branch) |
| 23 Beeftext switched-off combos | holds: `importers/beeftext.rs` keeps the off state of a combo and of its group |
| 32 Sensitive copy returning to the clipboard | not checked: needs Windows |
| 33 Enter past a switched-off last field | holds: the host finds the next field that is on, or submits (`template_fill.slint`, `accepted`) |
| 34 "1,000" read as 1 | holds: `calc.rs` `read_number` goes by the user's number format and refuses unclear ones |
| 61, 62, 63 | not in snapshot (the keyboard package, not started) |
| 71 lower case inside placeholders | holds: `text_tools.rs:42-44` changes only the text outside them |
