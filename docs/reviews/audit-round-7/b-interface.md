# Audit round 7 B: interface

Snapshot 2375fcc. Areas: `crates/snipdeck-ui` and the app code that feeds it.

## Findings

### I1 (medium) Main window: a filter or selection button that removes itself leaves focus nowhere

- Where: `crates/snipdeck-ui/ui/main_window.slint:2586-2660` (filter strip: chips and Clear filter
  live inside `if root.label-chips.length > 0 || root.filter-count() > 0`, Clear filter inside
  `if root.filter-count() > 0`) and `:3610-3630` (bulk bar, Clear selection). Host:
  `crates/snipdeck-app/src/main_binding.rs:1242,1293,1309`.
- Steps: by keyboard, filter the list, Tab to Clear filter, press Enter. Or select two items, Tab to
  Clear selection, press Enter.
- Happens (run): the focused button is destroyed by the redraw it asked for. Neither the Slint
  markup nor the three handlers hand focus anywhere, unlike the toast buttons (`:3445-3447`), which
  call `focus-items()` first.
- Should: focus lands on the item list.
- No test: the filter and bulk tests press these buttons and check the callback, not the focus after
  the host's redraw.
- Fix: call `root.focus-items()` in the `clicked` handlers of the buttons that remove themselves.
- Test: `patches/b-interface-I1.patch`. Run, fails: Ctrl+N works with the button focused; after Enter, focus is
  empty and Ctrl+N does nothing, for both Clear filter and Clear selection. One Tab starts over at the
  board switcher, so the place in the window is lost. Filter chips share the cause (read).
- Effort S. Proof: run.

### I2 (low) Item editor: the Ask each time bar takes focus back when Kind returns to Template

- Where: `crates/snipdeck-ui/ui/editors.slint:1558` (`if root.can-ask && root.ask-open: AskBar`,
  `focus-request: root.ask-focus-request` at `:1568`).
- Steps: in a Template, open Ask each time, then go to Kind and arrow to Link and back to Template.
- Happens (read): `ask-open` and the old focus request survive the change, so the bar is made again
  with a request above zero and its name field takes focus from the Kind control.
- Should: focus stays on Kind.
- No test: no editor test changes Kind with the bar open.
- Fix: clear `ask-open` when `can-ask` turns false.
- Test: `patches/b-interface-I1-I2.patch`, `probe_ask_bar_focus`. It prints the focus and has no assert yet; never built.
- Effort S. Proof: read.

Not found in the round-6 reports, the finish plan, `.claude/now.md` or `claude/p6-interface`
(its `focus-items()` additions cover hint dismissal only).

I1 was measured afterwards (above); I2 was not (its probe in `b-interface-I1-I2.patch` never compiled).

## Checked and dropped

- Ask bar after success: the host places the caret, which focuses the content field.
- Start-up failure and Updating windows do get the text size (`set_look_globals`).
- Number stepper: a typed number is finished on focus loss, close and Back up now; Esc drops it. No
  Reset button sits beside the Backups steppers.
- Ctrl+Z after typing goes to the field, not the Ask undo (`edited` clears `has-backup`).
- Backup password window showing the Windows Hello button: cannot happen. A locked library reports
  `LibraryLocked` before `AsksPassword`, and locking withdraws the offer.
- `scripts/i18n.py check --strict` passes.

## Coverage

| Area | State |
|---|---|
| Pass A: ask-bar, template_fill, template_field, text_field, editors | read |
| Pass A: form (NumberStepper), settings, startup_failure diffs | read |
| Pass A: main_window, master_password, left_out_texts, toast_texts diffs | read |
| Pass A: editor_binding (ask, chips), fill_binding (last answers), fill_form, updating | read |
| Pass B: colour sliders and surface, main filter strip and bulk bar | read |
| item-card accessibility, wording.rs diff, toast.rs diff | skimmed |
| Main: sidebar, Recent view, detail overlay, drag | not read |
| Panel: header, tabs, rows, Recent, dock | not read |
| Settings: other sections, PasteRuleList, import preview markup | not read |
| Colour schemes, palettes, chip grids; symbols; tooltip, tag and suggest dropdowns | not read |
| doctor_texts, import_texts | not read |
| 225% text, CJK, right to left, high contrast pixels; Windows and Narrator | not checked |
