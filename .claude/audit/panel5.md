# Audit 5: panel
Snapshot dfa50fd7. Method: read from source only. Read by hunk: `git diff c7e8365d dfa50fd7` for `panel.slint` (all 429 changed lines), `panel.rs`, `paste_next.rs`, `controller/use_ctl.rs`, `controller/panel_select.rs`, `controller/panel.rs`, `fill.rs`, `fill_binding.rs`, `frame.rs`, `item-card.slint`; the #190 diff for `symbol_ctl.rs`, `symbols_binding.rs`, `binding.rs`, `formatted.rs`; then the code those hunks call (`pipeline.rs` `Waiting::poll`, `dock_ctl.rs` `after_use`, `palette_ctl.rs`, `presses.rs`, `controller.rs` hotkey dispatch and `hide`). `scripts/i18n.py check --strict` in the snapshot: no output. No cargo, nothing run: every running-UI statement is "read from source", every width is arithmetic from tokens, all Windows behaviour is unverified on Windows.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| final4 panel 1 | A use refused with "Still pasting" closed its Picker or form; answers lost | fixed | `StillPasting` is gone: `controller/use_ctl.rs:1015-1018` `begin_use` drains the waiting paste (at most `RESTORE_DELAY` 500 ms, `snipdeck-platform/src/pipeline.rs:32, 243-246`) and never refuses; `picker_take` `:317`, `picker_take_number` `:333`, `take_fill` `:456` call it before they close anything. No double paste: the second use starts after the first one's restore |
| recent-b 4 | Tags menu "New tag…" with several rows tags one row | fixed | `controller/panel_select.rs:465-472`: the row is offered only for one target; `choose_tag` `:575-589` unchanged, the index is no longer reachable with several |
| recent-b 3 | Quick box clears before the save is known | fixed | `ui/components/quick-add.slint:65-86` resets only when `keep-ticks` did not move; `binding.rs:1523-1558` raises it when `quick_add_taken` (`use_ctl.rs:634-646`) says no |
| PANEL-30 | Collapsed dock tab is 6 px thick | open (low, re-verified) | `crates/snipdeck-app/src/frame.rs:16` `HANDLE_THICKNESS = 6` |
| recent 10 | Recent rows ignore the click settings | fixed | `ui/panel.slint:2968-2984` `route-clicks`, `pull-on-click`, `pull-on-double`; `binding.rs:1269-1276` to `controller/panel_ctl.rs:521` `recent_click`; Enter goes the same way `ui/panel.slint:1764` |
| info panel 2 | Row descriptions joined with ", " in code | open (info, re-verified) | `ui/components/item-card.slint:441, 544-545, 551-552` |
| panel 11 | Palette status joins label and hint with ": " in code | open (info, re-verified) | `ui/components/command-palette.slint:157` |

Tally: 4 fixed, 3 open (1 low, 2 info), 0 partly, 0 regressed.

## New findings

### panel 1. [medium] The stack bar's "Paste next" button hides the Panel after every paste on a new install
- Scenario: a new user marks three items, sees the bar and clicks "Paste next" (the bar's own button, the path for someone with no chord or a chord that did not register). The first item is pasted and the Panel hides. To paste the second the user must open the Panel again, each time. The hotkey path does not hide.
- Evidence: `crates/snipdeck-app/src/binding.rs:1236-1239` runs `ctl.after_use(&used)` after `paste_next()`; `controller/dock_ctl.rs:432-437` hides when `Done`, visible, `panel_hide_after_use` and not on top; `settings.rs:1278` `new_install()` sets `panel_hide_after_use: true` with `panel_pinned: false`. The hotkey arm drops the result (`controller.rs:1181-1184`). `hide` keeps the stack (`controller.rs:1342-1355`), so nothing is lost, the walk is only interrupted.
- Second look: no guard in `after_use` for a stack; `dock_after_use` is the docked path only. No decision in `.claude/now.md` (lines 12-13 describe the bar and the button, not the hide). Survives.
- Why tests miss it: `controller/tests/capture_stack.rs` calls `paste_next()` directly; `snipdeck-ui/tests/stack_bar.rs` only checks the callback fires. Nothing runs the button with `Settings::new_install()`.
- Fix (class: a use that is one step of a run must not put the Panel away): in the `on_stack_pasted_next` wire, do not call `after_use` while the stack has items left; simplest is a controller method `stack_next_clicked()` that calls `paste_next()` and returns `after_use` only when `self.stack.is_empty()` afterwards (the walk ended) or the result is not `Done`. Test: new-install settings, three marks, three `stack_next_clicked()` calls, assert no `Effect::HidePanel` before the last and the bar's position 1, 2, 3.
- Effort: S.

### panel 2. [medium] The stack bar's second row does not fit at large text sizes or in the longer languages; "Restart" is cut off
- Scenario: text scale 225 % (or 150-200 % in German, French, Spanish, Portuguese): the row Back / Paste next / Restart is wider than the Panel. The row is `alignment: start` with each button fixed at its preferred width and nothing wraps or shrinks, so the last button ("Restart", then part of "Paste next") lies outside the window and cannot be clicked. Its hotkey is off by default.
- Evidence: `ui/panel.slint:3254-3294`: three `Rectangle { width: <button>.preferred-width }` in a `HorizontalLayout { alignment: start }`. Button sm: text `Type.sm` = 12 px x text scale (`theme.slint:67`), padding `Space.s2` each side (`components/button.slint:57`). Arithmetic at about 0.52 em per character: English 21 characters at 225 % is about 295 + 48 padding + 16 gaps + 20 row padding = about 380 px, against a Panel floor of about 336-369 px at 225 % (`ui/panel.slint:215, 784`) and a default width of 320. French ("Retour", "Coller le suivant", "Recommencer", 34 characters) needs about 295 px at 100 % (over the 284 floor), about 400 px at 150 % and about 560 px at 225 %, over the 480 maximum. German ("Zurück", "Nächsten einfügen", "Von vorn") is similar.
- Second look: whether the row's minimum width pushes the window's `min-width` up could not be read for certain (the bar is a `Rectangle` holding the layout, and `min-width` is set explicitly at `:215`); if it did, the Panel would exceed its 480 maximum instead. Either way the row does not fit. Needs a measurement in the running app; kept at medium because 225 % is a tested size for this project.
- Why tests miss it: `snipdeck-ui/tests/stack_bar.rs:16` uses 320 x 560, English, text scale 1 only.
- Fix (class: a fixed row of text buttons at any text size): let the row give way. Either give the three buttons `horizontal-stretch: 1` with `min-width: 0` and `overflow: elide` inside the button text so they share the width, or switch Back and Restart to icon buttons (arrow-left, arrow-counter-clockwise, with the same tooltips and names) when `root.width < back.preferred-width + next.preferred-width + restart.preferred-width + paddings` (the same pattern as `new-icon-only`, `ui/panel.slint:799`). Test in `stack_bar.rs`: at text scale 2.25 with the Panel at `floor-width`, and once with the `fr` translation, each button's right edge is inside the window and its height is at least 24 px.
- Effort: M.

### panel 3. [low] The bar says "next:" with nothing after it for an item without a title
- Scenario: a captured or quick-added item has no title of its own (its row shows its first line). Marked for the stack, the bar reads "1 of 3 · next:  · into Notepad", and the screen reader's group name says "next: , into Notepad".
- Evidence: `controller/use_ctl.rs:806-811` takes `i.title`; rows use `card_texts` (`panel.rs:242-259`) and the paste toast uses `toast::item_name(&title, &preview)` (`use_ctl.rs:1072`).
- Why tests miss it: `capture_stack.rs:157, 569, 612` mark titled items only.
- Fix: `next_title` from `crate::panel::card_texts(&item).0` (for a Sensitive item that is its title, or empty, never its body: check that `preview` of a Sensitive item is empty in `Item`, else use the title and a "Sensitive item" wording). Test: mark an untitled item, the bar names its first line.
- Effort: S.

### panel 4. [low] Symbols, Styles/Formatted, Recent, colour and non-item trigger pastes start over a waiting item paste
- Scenario: an item is pasted (the clipboard holds it for 500 ms, the user's own clipboard is held aside). Inside that half second the user clicks a Recent row, a symbol, a Formatted row or a colour format. That second paste takes its snapshot of the clipboard while it holds the first item, blocks 500 ms, then puts "the item" back. The first paste's restore then finds the clipboard changed and does nothing, reporting `Pasted`. Result: the user's own clipboard is lost and the first item stays on the clipboard; if that item is Sensitive no clear timer is armed (`Pasted` arms none).
- Evidence: `begin_use` is called only in `use_ctl.rs:317, 333, 456, 1170`. `controller/symbol_ctl.rs:190-199` (`use_payload`, also `use_formatted_text` from #190 and `use_text`/`use_colour` `colour_ctl.rs:220-234`), `controller/recent_ctl.rs:284-292` and `controller/trigger_ctl.rs:450` call `pipeline::use_item(_erasing)` with no drain. `pipeline.rs:243-262`: `restore` answers `Ok(false)` for a changed clipboard, mapped to `Pasted`; `use_ctl.rs:1087-1095` then arms nothing.
- Second look: needs two uses of different kinds within 500 ms, with the Panel still up (pinned or hide-after-use off). Hard to hit by hand, so low, but the Sensitive outcome is the kind this app promises not to have.
- Why tests miss it: the drain tests (`controller/tests/use_paste.rs`) use two `use_item` calls.
- Fix (class: every paste entry point): make `begin_use` `pub(super)` and call it first in `use_payload`, `recent_use` and the trigger's builtin path, or better move the call into one helper every path uses to build its `Env` (`fn paste_env(&mut self) -> Env<...>` that drains first). Test: item paste left waiting, then `activate_symbol` and `recent_use`; assert the first paste was finished (clipboard restored to the user's text) before the second wrote.
- Effort: S.

### panel 5. [low] Paste next pressed again while a stack template's form is open throws the typed answers away
- Scenario: the next stack item is a template with questions. Paste next opens its form. The user, seeing nothing pasted, presses the chord again: the form is rebuilt empty.
- Evidence: `use_ctl.rs:894-931` `paste_next` has no `self.fill` check; `run_use_erasing` returns `NeedsAnswers` again and `open_fill` (`:341-361`) replaces `self.fill` with a new `FillModel` (and bumps `fill_seq`).
- Fix: in `paste_next`, when `self.fill.is_some()`, bring the form to the front (or do nothing) and return `None`. Same guard for `paste_back`/`paste_restart` is not needed. Test: stack with a template, two `paste_next()` calls, the form's values survive.
- Effort: S.

### panel 6. [low] The "Set a Paste next shortcut…" line in the bar is a 16 px pointer-only target
- Evidence: `ui/panel.slint:3219-3241`: a `TouchArea` over a `Type.line-sm` (16 px x scale) line, role button, no focus scope, so Tab does not reach it and it is under 24 px at text scale 1 (WCAG 2.5.8; Settings is reachable from the kebab menu, which is the equivalent-control exception, hence low).
- Fix: make the line a `Button` (ghost, `ButtonSize.sm`) or wrap it in the project's link component with a focus scope and a 24 px minimum height.
- Effort: S.

### panel 7. [info] i18n of the stack bar
- The bar's accessible name is built with `". "` in code (`ui/panel.slint:3193-3198`): same class as panel 11 (ja and zh-Hans end sentences with "。").
- "All {} pasted" has no plural form (`ui/panel.slint:3193, 3210`): a one-item stack reads "All 1 pasted" / es "Los 1 pegados".
- de mixes address: "Sie sind beim ersten Textbaustein" beside "Drücke {} in deiner App…" and "Wechsle zuerst…" (`lang/de/LC_MESSAGES/snipdeck-ui.po`). zh-Hans uses both "堆栈" ("结束堆栈") and "栈" ("粘贴栈") for the stack.
- Fix: one `@tr("{}. {}")` join; `@tr("{} pasted" | "All {} pasted" % n)`; unify the two translations.

## Walked and found sound (read from source)
- Stack states: empty (no bar, `use_ctl.rs:802`); one item; at the end ("All N pasted", Back enabled, the next press ends the stack with a toast, `:937-941`); Back at the first item (button off with its reason, hotkey toasts, `:858-872`); Restart mid-run (`:875-890`, marks can change again because `running` is `position > 0`); marking while running refused with a toast (`:832-835`); marking resets the walk (`:847`); End stack/Clear (`:851-854`); Back drops a stale offer (`paste_next.rs:98-107`, tested).
- Stack across a Panel hide: kept. Across an app restart: in memory only, gone (by design, nothing persisted, so nothing Sensitive on disk). Locked library: a Sensitive stack item fails with its own toast and the walk stays on it.
- #182: a second use waits at most 500 ms on the UI thread and then runs; no refusal, no lost Picker or form, no shared clipboard (item paths).
- #168: only the Panel chord is coalesced (`main.rs:253-266`, `presses.rs`); Paste next presses are not merged, each one pastes.
- Palette menu indexes: `palette_ctl.rs:83-98` cannot underflow (both `get` misses precede the subtraction); swatch index and strip order come from the same `palette_items()`.
- `cycle-tab` (`ui/panel.slint:1291-1310`) with every combination of Recent/Symbols/Colours on or off.

## Dropped candidates
- "Still pasting" removal causing an unbounded UI block: `Waiting::poll` answers once `RESTORE_DELAY` has passed, whatever the Target does.
- `take_fill` reading `self.fill` after `begin_use`: the drain does not touch `fill`.
- `toggle_stack_mark` with a stale `order` after Back to 0: it resets the queue.
- `Finished` calling `end_stack` for a list run: the stack is empty then.
- Stack ids after "Replace library" (`settings_ctl.rs:984` resets the queue, not `self.stack`): same class as the already reported trashed-item block; the fix for that one (prune `self.stack` against the store in `stack_view`/`paste_next`) covers it.
- Lock mark not a Tab stop: "Lock now" is in the kebab menu and the palette (comment at `ui/panel.slint:3414-3416`).
- Paste next button with the Panel focused pasting into the Panel: disabled without a Target (`enabled: root.pastes`), and the use refocuses the Target.

## Not verified / what a Windows run must check
- panel 2 by measurement: the bar at 225 % at the narrowest Panel, and at 100 % in French and German at 284 px.
- panel 1 on a new install: click the bar's Paste next and see whether the Panel stays.
- panel 4: item paste then a symbol within half a second; what the clipboard holds afterwards (unverified on Windows).
- Narrator on the bar: whether the group name is re-read when the position changes (no live region was found in the bar itself; the toasts carry the announcements).
- #180 first-frame guard (`repaint.rs`) and #163 z-order (`native_window.rs`, `windows/target.rs`): not read line by line here; both are Windows-only behaviour.
- `picker.slint` changed by one line only; `picker.rs`, `picker_binding.rs` unchanged since audit 4 and not re-read.

## Files read
`crates/snipdeck-ui/ui/panel.slint` (diff, plus 208-222, 777-800, 3185-3300), `ui/components/quick-add.slint:55-90`, `ui/components/button.slint` (sizes, names), `ui/components/item-card.slint` (diff), `ui/theme.slint` (tokens); `crates/snipdeck-app/src/paste_next.rs`, `panel.rs` (diff, 242-259), `controller/use_ctl.rs` (diff, 60-135, 336-480, 795-1300), `controller/panel_select.rs` (diff, 575-598), `controller/panel.rs` (diff), `controller/palette_ctl.rs:58-125`, `controller/symbol_ctl.rs:190-240`, `controller/recent_ctl.rs:275-296`, `controller/trigger_ctl.rs:436-452`, `controller/colour_ctl.rs:220-240, 650-670`, `controller/dock_ctl.rs:428-441`, `controller/toast_ctl.rs:140-158`, `controller.rs:1135-1195, 1231-1268, 1342-1355, 1466-1479`, `binding.rs:1225-1290, 1515-1562, 2185-2195`, `presses.rs`, `settings.rs:1168-1176, 1272-1280`, `frame.rs` (diff, 205-231), `fill.rs` and `fill_binding.rs` (diff); `crates/snipdeck-platform/src/pipeline.rs:181-300`; `crates/snipdeck-symbols/src/formatted.rs`; the six `.po` files for the stack bar's strings; `.claude/now.md` lines 12-13, `.claude/audit/panel4.md`, `final4.md` (panel lines).
