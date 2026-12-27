# Audit 4: panel
Snapshot c7e8365d. Method: read from source only (snapshot files plus `git diff 9168f077 c7e8365d` for use_ctl.rs, usecase.rs, trigger_ctl.rs, panel.rs, panel_select.rs, frame.rs, picker.rs, recent.rs in full; panel.slint diff about half, then targeted ranges of the key handler, list scope, Recent rows; picker_binding.rs use path; command-palette.slint handler). `scripts/i18n.py check --strict` run in the snapshot: no output. pr119.diff and pr121.diff grepped: in this area they only change `item-card.slint:473` and `panel.slint:2641` (scroll gutter), no overlap with anything below. No cargo, nothing run; every running-UI statement is "read from source"; all Windows behaviour is unverified on Windows.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M11 / panel 1 | Palette does not keep Tab inside it | fixed | `crates/snipdeck-ui/ui/components/command-palette.slint:205-210` accepts Tab and Backtab |
| M12 / panel 2 | Alt+1-9 on layouts with shifted digits | fixed (unverified on Windows) | Shift no longer excluded: `ui/panel.slint:1519-1530`, `ui/picker.slint:483-487` |
| panel 3 | Undo of an expansion over 512 characters | fixed | `crates/snipdeck-app/src/usecase.rs:321-325`: no count above `MAX_BACKSPACES`, so no undo offered; test `:832` |
| panel 4 | Undo counts code points | fixed | `usecase.rs:322-324`: grapheme count must equal char count; test `:841` |
| panel 5 | Second use blocks the UI up to 2 s | fixed | `controller/use_ctl.rs:851-866` `begin_use` waits 200 ms (`controller.rs:111`), then a "Still pasting" toast. Side effect: new finding 1 |
| panel 6 | Keyboard Move/Size ignores a pointer drag | fixed | `controller/panel.rs:790-791`, `controller/dock_ctl.rs:773-774` clear `frame_keys` |
| panel 7 | Delete on a tab or header button trashes the item | fixed | `ui/panel.slint:1680` needs `search-focused` |
| panel 8 | Rust frame limits ignore the text-scale floor | fixed | `frame.rs:185-212` `panel_min_w`, used at `:218, :312`; fed from the window at `binding.rs:775` |
| panel 9 | "Hold Space to reveal" shown with a query | fixed | `ui/panel.slint:2583`, `ui/picker.slint:671`: the hint changes while a query is typed |
| panel 10 | Collapsed dock tab is 6 px thick | open (low) | `frame.rs:16` `HANDLE_THICKNESS = 6` |
| panel 11 | Palette status joins label and hint with ": " in code | open (info) | `command-palette.slint:157` |
| recent 7 | Two quick grips on one edge reset the size | fixed | `controller/panel.rs:955-962` drops `last_grip` when the size changed |
| recent 10 | Recent rows ignore the click settings | open | reported by the platform auditor; not repeated |
| recent 14 | Recent and Picker cursor use the selection fill | fixed | `ui/panel.slint:2814` `cursor: i == root.rsel`; `ui/picker.slint:670` `cursor: i == root.sel` |
| recent 15 | Recent does not keep its place when a copy arrives | fixed | `binding.rs:1875-1892` moves the cursor with its entry; `ui/panel.slint:2781-2785` keeps a scrolled list where it is |

Tally: 12 fixed, 3 open (1 low, 1 info, recent 10 low counted by platform), 0 partly, 0 regressed.

## New findings
### panel 1. [low] A use refused with "Still pasting" has already closed its Picker or its template form
- Where: `crates/snipdeck-app/src/controller/use_ctl.rs:851-866, 1018-1020` (`begin_use`), `:413-430` (`take_fill`), `:310-317` (`picker_take`); `crates/snipdeck-app/src/picker_binding.rs:181-188`; `controller/trigger_ctl.rs:376-399`.
- Scenario: a paste is still waiting for its Target (an app that does not take Ctrl+V; up to 2 s). Within that time the user (a) presses Enter in the Picker, or (b) confirms a template form (for example after clicking another Panel row beside the open form). The Picker or form closes, nothing is pasted, a neutral "Still pasting" toast shows. In (b) the typed answers are gone and the form must be filled again; a trigger's `fill_erase` is dropped too. (c) An expansion trigger refused the same way is reported as `Expanded(Failed)`, so the typing worker is not told `not_expanded`.
- Evidence: `picker_take` sets `self.picker = None` and `take_fill` sets `self.fill = None` (and takes `fill_erase`) before `run_use_erasing` runs; its first statement is `if !self.begin_use() { return UseResult::Failed; }`. Nothing reopens the Picker or the form. In `insert_typed` only `UseResult::Cancelled` maps to `Skipped`.
- Why tests miss it: the `StillPasting` tests (`controller/tests/use_paste.rs`) use a plain `use_item`; none goes through `picker_take` or `take_fill` first.
- Fix direction: ask `begin_use` before closing (a `can_start_use()` check in `picker_take` and `take_fill`, leaving the window open with the toast), and map the refusal to `Skipped` for a trigger.
- Needs a second use inside a 2 s window against a Target that ignores the paste: rare, hence low.

### panel 2. [info] Row descriptions for screen readers are joined with ", " in code
- Where: `crates/snipdeck-ui/ui/components/item-card.slint:432, 536`.
- Evidence: `root.described + ", " + @tr("label: {}", ...)` and `", " + @tr("paste stack, number {}", ...)`. Same class as panel 11; ja and zh-Hans use a different list comma. Spoken text only.
- Fix direction: one `@tr("{}, {}")` join.

## Release-blocker focus: result (read from source)
- Paste from Panel and Picker: the Picker hides before the use (`picker_binding.rs:181-186`), the route is the Target read at open (`use_ctl.rs:88`), `refocus_for_paste` brings it forward (`:783-790`); the "Pasted" toast now goes up when the keys go out and is not doubled (`:881-907, 944-947`). Nothing blocking found.
- Hotkey open/close: `controller.rs:1109-1127`; `hide` clears drag, frame mode, menu, reveal (`:1239-1250`); `close_picker` refocuses the Target (`use_ctl.rs:158-162`). Nothing found.
- Expansion erasing wrong text: the erase is still gated on same app and window and no key since (`use_ctl.rs:1058-1066`); undo is now refused for long or multi-code-point text. Nothing new beyond the platform auditor's item.
- Keyboard-only: the list scope is a real Tab stop with a ring (`ui/panel.slint:2380-2397`), Home/End, Delete and F2 are scoped to it, the palette keeps Tab. Nothing found.
- Geometry at text scale: Slint floor 284 px plus header growth, `max-width: max(480px, min-width)` (`ui/panel.slint:211-216`), Rust floor follows (`frame.rs:207-212`). By arithmetic the floor stays under 480 at 225 %.
- Screen-reader names: list scope named per tab (`ui/panel.slint:2387-2389`), palette rows are list items with a label (`command-palette.slint:40-47`).

## Dropped candidates
- `choose` on the Move menu: `index - 2` cannot underflow, indexes 0 and 1 return first (`panel_select.rs:494-506`).
- `choose_tag` "New tag" index (`tags.len()`) against `TagTree::walk()`: `walk` returns every tag, loops included (`snipdeck-core/src/tag.rs:128-160`).
- Slint floor above 480 while Rust clamps the floor to 480 (`frame.rs:208-210`): not reached at 225 % by the `header-need` arithmetic.
- A single astral code point (one emoji) erased by one Backspace in a UTF-16 edit control: would under-erase, never the user's own text; unverified on Windows.
- `hide` leaves `menu_targets` filled: every menu open sets it again.
- "Pasted" toast shown before the Target took the data: a failed tail still shows its own toast (`use_ctl.rs:944-947`).

## Not verified
- The second half of the `panel.slint` diff (split New button, lists menu, quick-add title field, palette strip, Styles find bar wiring) was not read line by line; `tab.slint` and `item-card.slint` diffs were not read.
- `apply_panel_width` (`controller/panel.rs:839-861`) with a docked Panel and on a second monitor; dock restore on multi-monitor; all of it needs Windows.
- "New tag" from the Tags menu with several rows selected: `Effect::EditItemTag(id)` carries one id (`panel_select.rs:538-543`); whether the editor tags the whole selection was not traced.
- Where the "Still pasting" toast shows when the Panel is hidden (Picker-only use).
- Focus return after a Copy from the Picker (no `refocus`; relies on Windows activating the next window).
