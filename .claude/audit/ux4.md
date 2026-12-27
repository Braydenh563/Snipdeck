# Audit 4: ux
Snapshot c7e8365d. Read from source only (no build, no run, nothing measured on a running UI or on Windows). Read:
`theme.slint:119-175`, `tests/hc_contrast.rs` PAIRS, `onboarding.slint` whole, `onboarding_binding.rs:107-135,285-515`,
`controller/onboarding_ctl.rs`, `main.rs:680-740`, `components/find-bar.slint`, `palette-strip.slint` whole;
line ranges of `button.slint`, `icon-button.slint`, `command-palette.slint`, `tab.slint`, `form.slint`, `choice.slint`,
`hotkey_recorder.slint`, `group-header.slint`, `dock-handle.slint`, `list_manager.slint`, `colours.slint`, `symbols.slint`,
`editors.slint`, `main_window.slint`; DESIGN.md Names table; the toast_texts diff since 9168f077. Two scripts over every
`.slint` under `ui/`: (a) every Button / IconButton / Toggle / Checkbox / Radio / TextField / SelectField / NumberStepper /
Segmented / Swatch use has a text, label, tooltip or a11y name (no miss); (b) every `TouchArea` without an
`accessible-role` within 25 lines (all are scrims, drag areas, resize strips or have a role further up).
`python3 scripts/i18n.py check --strict` in the snapshot printed nothing. Both open PR diffs and reconcile.md were
grepped before each finding. M17 / M18 not re-checked (as instructed).

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M14 (ux 1) | HC: a control in its "on" state loses its icon or label | fixed at rest; hover remainder is new finding 1 | `components/icon-button.slint:70,99,110` (accent fill, `text-on-accent`); `main_window.slint:165,170`; `editors.slint:383`; `symbols.slint:722,736`; `components/group-header.slint:89,110,152`; `components/button.slint:68` |
| M15 (ux 2) | Command palette current row has no mark in HC | fixed | `components/command-palette.slint:37-38`: 2 px `focus-ring` border when `hc-border` is set (light/dark still the 1.16:1 fill only; the keyboard row there is otherwise unmarked, as before) |
| M16 (ux 3) | HC: Panel open tab underline in an app-theme hue | fixed | `components/tab.slint:123`: underline is `text-primary` in HC; `:25` drag outline uses the system accent. Still a 2 px underline as the only mark |
| ux 4 | HC: chosen list/board icon vanishes on hover | fixed | `editors.slint:2142`: selected comes before hover |
| ux 5 | Filter button announced "expanded" whenever a filter is set | open (low) | `main_window.slint:162` `accessible-expanded: root.caret && root.active;` and `:2455` `active: root.filter-menu-open \|\| root.filter-count() > 0;` unchanged; not in PR 119 / 121 |
| ux 6 | three HC pairs outside the system pairs and the test | fixed | `theme.slint:154,156,161` (`text-on-ink-hover`, `text-on-danger`, `toast-action-hover`); `tests/hc_contrast.rs:51-68` |
| ux 7 | Picker empty state "Open Snipdeck" | fixed | `picker.slint:731` "Open Panel" |
| ux 8 | Names table leftovers | fixed | `toast_texts.slint:594`, `settings.slint:1108`, `command_texts.slint:67`, `main_window.slint:2467,3941`, `tip_texts.slint:16,20` |
| ux 9 | "item" vs "snippet" | fixed | DESIGN.md Names, first row; no `@tr` string in `onboarding.slint` says "snippet"; the rest are comments, the `{snippet:}` token and importer names |
| ux 10 (info) | `Radius.xs` 3 px vs DESIGN.md "locked 4/6/8" | open (info) | `theme.slint:104`; DESIGN.md:293 still lists three radii, no `radius.xs` |

Tally: 8 fixed, 2 open (1 low, 1 info), 0 partly, 0 regressed.

## New findings

### ux 1. [low] High contrast: a toggled-on button loses its label while the pointer is over it
- Where: `crates/snipdeck-ui/ui/components/button.slint:60-61,68`; `crates/snipdeck-ui/ui/main_window.slint:155,165,170`
- Scenario: contrast theme on. A filter is set, so the Main toolbar shows "Filter (2)" filled with the highlight colour. The user moves the pointer onto it: the label disappears until the pointer leaves. Same for a checked secondary or ghost `Button` (the editor's Preview toggle).
- Evidence: fill order is `pressed ? … : hovered ? Theme.bg-hover : checked/active ? Theme.bg-selected : …` (hover wins), while the text is `checked/active ? Theme.text-on-selected : …` (hover ignored). In HC `bg-hover` is `hc-window` (`theme.slint:130`) and `text-on-selected` is `hc-highlight-text` (`:143`): HighlightText on Window, which is not a system pair (near 1:1 in the stock black and white sets). This is the ux 4 pattern from audit 3; `editors.slint:2142`, `sidebar-item.slint:46` and `label-chip.slint:28` have the right order, these two components do not.
- Why tests miss it: `hc_contrast.rs` checks token pairs, not which fill a component draws under which text; no test renders a hovered, checked control in high contrast.
- Fix direction: put `checked` / `active` before `hovered` in both fill expressions (as the three components above do).

### ux 2. [low] Welcome tour: Back from step 2 (or Esc from a step's own control) leaves the keyboard focus nowhere
- Where: `crates/snipdeck-ui/ui/onboarding.slint:548-551` (`if root.step > 0: Button { Back }`), `:383,424,462,476,514,535` (each step's content exists only on its step), `:303-306` (focus is given once, in `init`)
- Scenario: keyboard only. On "Your shortcuts" the user Shift+Tabs to Back and presses Enter. The tour shows step 1, where the Back button no longer exists. Enter now does nothing and Esc (documented as Skip on the first step, `:7`) does nothing, until the user presses Tab. The same happens when Esc is pressed while the focus is in a recorder, a toggle or the Panel cards: the step that held the focus is removed.
- Evidence: there is no `changed step` handler and `onboarding_binding.rs` never moves the focus (the only focus line is `:178`, a comment about recorders). `next-button.take-focus()` runs in `init` only. Next is safe because the Next button persists. Read from source; what Slint 1.18.1 does with a destroyed focus item (keys dropped until Tab) is from my reading of Slint, not run here.
- Why tests miss it: `tests/blind2_welcome.rs` sets `step` from the test and checks the Tab order per step (`:65-91,149`); it never changes step while Back or a step control holds the focus.
- Fix direction: `changed step => { next-button.take-focus(); }` in `OnboardingWindow`.

### ux 3. [low] Find bar: the match count is not announced
- Where: `crates/snipdeck-ui/ui/components/find-bar.slint:99-108`
- Scenario: a screen-reader user presses Ctrl+F in the item editor and types a word. "3/12" or "No matches" appears beside the field but nothing is spoken; an invalid regular expression only turns the same text to the danger colour.
- Evidence: the count `Text` has `accessible-role: text` and no `accessible-live-region`; the field's `error` is fixed to `""` (`:49`). Elsewhere changing status texts are live (`form.slint:65`, `onboarding.slint:364`).
- Why tests miss it: no test reads the find bar's accessible properties.
- Fix direction: `accessible-live-region: polite` on the count text.

No high or critical finding. Nothing found that blocks the release in this area: every control type carries a role, a name and a keyboard handler; the tour can be finished with Enter alone from the first frame (`onboarding.slint:303-306`, Next persists on every step), closing or skipping it marks it done (`onboarding_ctl.rs:57-69`), and the Panel is already shown behind it on a first run (`main.rs:695-708`).

## Dropped candidates
- Colour tool's "previous colour" corner is a pointer-only button (`colours.slint:1242-1258`): tools area, reported fixed there with a keyboard path (TOOLS-24); unchanged since audit 3.
- Tab underline in HC is still only 2 px: it is now a system text colour and the tab also reports `selected`; not a blocker.
- Command palette current row in light/dark is still a 1.16:1 fill: the HC half of M15 was the reported defect and is fixed; the row is also spoken.
- Dock handle never takes keyboard focus (`dock-handle.slint:9-10`): by design, the hotkey and the tray are the keyboard way in.
- Tour says "the panel" / "the picker" in lower case (`onboarding.slint:278,353,396,401`): the Names table does not rule on case.
- Pressed (not hovered) states that put WindowText on Highlight (`main_window.slint:155`): transient, under the pointer.
- "Restored list … with {} of {} item; {} had moved" plural choice (`toast_texts.slint`): i18n area.
- Find bar's Replace field does not close the bar on Esc itself (`find-bar.slint:156-170`): the host form may take Esc; not traced.

## Not verified
- Anything on a running app or on Windows: Narrator output, real contrast-theme colours, the focus behaviour in finding 2.
- Text scale 100-225 %: rests on `onboarding_fit.rs`, `ux_fit_c.rs`, `ux_matrix.rs`, `locale_fit.rs`, which were not run; no new unscaled size was found in the files read, but `panel.slint`, `settings.slint`, `symbols.slint` and `colours.slint` were only sampled.
- The tour in each of the six languages: only the i18n check script was run; layout per language was not measured.
- Styles editor, palettes UI, quick-add, chooser, template fields, master-password window: covered by the two scripts only, not read end to end.
