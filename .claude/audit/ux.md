# UX audit 3 (snapshot 9168f077)

## Scope and method (files read, what was not verified)

Read-only. Nothing was built or run except `python3 scripts/i18n.py check --strict` in the snapshot (exit 0) and a
contrast script over `design/tokens/palette.json` (WCAG relative luminance; every token against every background,
both themes; list hues at step 600 / 400; six Windows contrast themes).

Read in the snapshot (paths under `crates/snipdeck-ui/ui/` unless said): `theme.slint` whole; `components/button.slint`,
`icon-button.slint`, `menu.slint`, `chooser.slint`, `command-palette.slint`, `tab.slint`, `choice.slint`, `feedback.slint`,
`tag.slint`, `label-chip.slint`, `group-header.slint`, `sidebar-item.slint`, `item-card.slint`, `board-switcher.slint`,
`suggest-dropdown.slint`, `month_grid.slint`, `list-nav.slint` (line ranges); `main_window.slint`, `panel.slint`,
`picker.slint`, `editors.slint`, `symbols.slint`, `settings.slint`, `help.slint`, `onboarding.slint`, `toast_texts.slint`,
`command_texts.slint`, `tip_texts.slint`, `tray_texts.slint`, `menu_texts.slint`, `dialog_texts.slint` (grep, then line
ranges); `DESIGN.md` sections 5 (shortcuts, item menu, Names, confirm and undo), 8, 9 and both "Not done" lists;
tests `hc_contrast.rs`, `ux_matrix.rs`, `ux_keys.rs`, `wording_lint.rs`, `token_lint.rs` (headers and tables);
`snipdeck-app/src/palette.rs` (contrast tests, `list_color`), `controller.rs` (`look()`, toast timings),
`snipdeck-platform/src/windows/system_look.rs` (header).

Not verified: anything about a running UI (no pixel, no bounding box, no Tab walk was measured in this pass); every
high-contrast statement is from token mappings and arithmetic, not from Windows. The Windows 11 contrast theme
colours (Aquatic, Desert, Dusk, Night sky) are from memory, not from a machine; the two stock sets are the ones
`hc_contrast.rs` carries. Narrator output, real `GetSysColor` values, and whether `AppsUseLightTheme` stays as
it was when a contrast theme is switched on are unverified. Layout at 1x and 2.25x was not re-measured; it rests on
`ux_fit.rs`, `ux_fit_c.rs`, `ux_matrix.rs`, which I read but did not run.

## Earlier findings: status

| id / title | status | evidence |
|---|---|---|
| UX-1 Ctrl+P two meanings | fixed | Preview is Alt+P; `tests/ux_keys.rs:93`; DESIGN.md:330-331 |
| UX-2 no Ctrl+S in editors | fixed | `ux_keys.rs:70`; DESIGN.md:332 |
| UX-3 three close rules | fixed | Ctrl+W in `settings.slint:639`, `help.slint:138`, `editors.slint:977,1982,2372`; `ux_keys.rs:38` |
| UX-4 Ctrl+F / F1 gaps | fixed, except F1 in Onboarding and unlock (left out by decision, DESIGN.md:337) | `settings.slint:631,635`, `help.slint:143`, `editors.slint:2368` |
| UX-5 chords missing from Help | fixed | `snipdeck-app/tests/shortcut_coverage.rs` |
| UX-6 no PageUp/Down, type-ahead | fixed | `components/list-nav.slint`; `menu.slint:384-398`; `chooser.slint:211-223`; `command-palette.slint:197-217` |
| UX-7 four names for item delete | fixed | "Move to Trash" in `menu_texts.slint:250`, `panel.slint:1947,2833`, `main_window.slint:3188` |
| UX-8 Move / Tags / New names | fixed | "Move to list…" `menu_texts.slint:118`; "New item" everywhere |
| UX-9 bulk mode and Sort names | bulk mode fixed; Sort still open (finding 8) | `panel.slint:332-334`, `main_window.slint:2258` still say "Sort by: {}" |
| UX-10 Main window name | fixed except the Picker (finding 7) and one tip (finding 8) | `tray_texts.slint:7`, `menu_texts.slint:8`; `picker.slint:729` |
| UX-11 pin / stay-open names | partly open (finding 8) | "Keep Panel open" `panel.slint:1882`, `menu_texts.slint:51`; toast `toast_texts.slint:559` |
| UX-12 Quick capture / Paste next | fixed | `settings.slint:525-526`, `onboarding.slint:244-245` |
| UX-13 Trigger names | partly open (finding 8) | `settings.slint:1605`, `tip_texts.slint:16` |
| UX-14 six names for Recent | fixed | `wording_lint.rs:52`; `tray_texts.slint:13` "Pause Recent" |
| UX-15 library / database | fixed | `wording_lint.rs:52` forbids "database" |
| UX-16 ellipsis rule | fixed | `wording_lint.rs:82` |
| UX-17 toast punctuation | fixed | `snipdeck-app/tests/toast_texts.rs:462` |
| UX-18 two tag-delete questions | fixed | `dialog_texts.slint:4-11` used by both |
| UX-19 item menu differs by window | fixed | `controller/item_menu.rs`; `controller/tests/item_menu_parity.rs` |
| UX-20 confirm / undo rule | fixed | DESIGN.md:382-389 and the tests it names |
| UX-21 Help loses focus after Rebuild dialog | fixed | `ux_keys.rs:111` |
| UX-22 toast actions mouse-only | fixed | F6: `main_window_logic.rs:2809,2823`, `panel_logic.rs:1956` |
| UX-23 danger toast polite | fixed | `components/feedback.slint:149` |
| UX-24 no expanded / checked state | fixed, with a new wrong state on Filter (finding 5) | `icon-button.slint:83-87`; `main_window.slint:151-152` |
| UX-25 no busy state | fixed | `settings.slint:1814,1845,1858`, `help.slint:232`; `archive_busy.rs` |
| UX-26 Picker cannot reveal | fixed | `picker_logic.rs:777`; `controller/tests/picker.rs:318` |
| UX-27 recorder ignores keys silently | fixed | `review_fixes_logic.rs:158` |
| UX-28 tray lacks Settings / Help | fixed | `tray_texts.slint:9-10` |
| UX-29 tour skips boards, lists, tags | fixed in text (not driven) | `onboarding.slint:448-468` |
| UX-30 off-token radii | fixed; the token and DESIGN.md disagree (finding 10) | `token_lint.rs:48`; `theme.slint:101` |
| UX-31 literal font weight | fixed | `token_lint.rs:61` |
| UX-32 tertiary as text | fixed | no `Text` reads `text-tertiary` except the "·" separator (`board-switcher.slint:80`) and disabled menu rows; `palette.rs:348` |
| UX-33 accent / danger under 3:1 on dark selected | fixed | `Theme.accent-on-selected`; `palette.rs:370` |
| UX-34 high-contrast pairs not guaranteed | partly open (findings 1 and 6) | `hc_contrast.rs` covers 15 pairs; the pairs below are outside its table |
| UX-35, 41, 42, 43, 44 fixed minimum sizes, overlaps | fixed per tests (not re-measured) | `tests/ux_fit_c.rs` |
| UX-36 tag x overlap above 1.0 | fixed | `components/tag.slint:66,108` both use `hit-min * text-scale` |
| UX-37, 38, 45 test coverage, invisible Tab stop | fixed | `tests/ux_matrix.rs` (4 looks x 2 scales) |
| UX-39 dump tests assert nothing | fixed | `#[ignore]` at `audit_final1.rs:121-305` |
| UX-40 content behind a dialog stays in the tree | still open, by decision | DESIGN.md "Not done (UX audit batch C)" |
| final2 2 sidebar focus ring in high contrast | still open | see `recent3.md` 3; `sidebar-item.slint:46,109` unchanged |
| final2 3 Panel cursor row a 2 px bar in high contrast and Cards | still open | see `recent3.md` 4; `item-card.slint:483-488,622-629` |
| final2 4 Recent and Picker cursor use the selection fill | still open | see `recent3.md` 14 |
| final2 8 docs drift | still open | see `recent3.md` 18; finding 10 adds one item |

## New and still-open findings, most severe first

### 1. medium: in high contrast, a control in its "on" state loses its icon or label
`components/icon-button.slint:66-68,90`; `main_window.slint:146,164,169`; `editors.slint:290,321`;
`symbols.slint:441,460,474`; `components/group-header.slint:34,89,122`; `components/button.slint:57-61`
- **Scenario:** Windows contrast theme on. In the Main window the user picks the Compact view: the Compact button's icon disappears. In the Panel the "Keep Panel open" pin, once on, is an empty outlined square. With any filter applied, the "Filter (2)" button's label is white on cyan (stock black theme). In the item editor the chosen type chip ("Template") loses its name. In Symbols the chosen character or icon is unreadable.
- **Evidence:** in high contrast `bg-selected` is `hc-highlight` (`theme.slint:127`) and `accent-text` is also `hc-highlight` (`:157`); the theme's own comment at `:142-143` says "both would vanish" and provides `accent-on-selected`, `text-on-selected`, `text-secondary-on-selected`. These sites do not use them:
  - `icon-button.slint:68` `root.active ? Theme.bg-selected` with `:90` `tint: root.active ? Theme.accent-text` : Highlight on Highlight, 1.00:1. Used with `active` at `panel.slint:1884` (pin), `main_window.slint:1582, 2054, 2161, 2175, 2191` (sidebar, Panel-visible, the three view buttons), `template_field.slint:166`.
  - `main_window.slint:146` ToolbarButton `root.active ? Theme.bg-selected`, icon `:164` `Theme.accent-text` (1.00:1), label `:169` `Theme.text-primary` (WindowText on Highlight). `active` is `filter-menu-open || filter-count() > 0` (`:2249`), so it stays for as long as a filter is set.
  - `editors.slint:290` kind chip `self.selected ? Theme.bg-selected`, name `:321` `color: Theme.text-primary`.
  - `symbols.slint:441` chosen cell `Theme.bg-selected`; icon `:460` `colorize: Theme.text-primary`, characters `:474`.
  - `group-header.slint:34` selected header: caret `:89` `text-secondary`, count `:122` `text-primary` (the name at `:110` is right).
  - `button.slint:57-61` a checked secondary or ghost button: `bg-selected` with `text-primary` (the editor's Preview toggle, `editors.slint:1011-1016`).
  WindowText on Highlight, computed: 1.46 (High Contrast Black), 1.39 (High Contrast White), 1.44-1.91 (Aquatic, Desert, Dusk, Night sky, values from memory).
- **Why tests miss it:** `hc_contrast.rs` checks 15 named token pairs in `theme.slint`, not which token a component draws on which fill. `ux_matrix.rs` in the high-contrast look checks names, sizes and that Tab changes the frame, not contrast, and none of its scenes has a toggled-on button measured.
- **Fix direction:** one rule in the components: whatever sits on `bg-selected` uses the three `-on-selected` tokens. Add a lint (as `token_lint.rs`) or a render test of each toggled control in high contrast that measures glyph against fill.
- **Open branches:** not fixed. `main_window.slint:147,165` on dropdowns, boards-manage and boards-drag and `:126,141` on edge-polish carry the same lines; `editors.slint` on dropdowns keeps the chip.
- **Verified by:** second read of `theme.slint:119-170` and each site; no `hc` guard in those components (`icon-button.slint` has one for the border only, `:71-72`); no decision in HANDOVER or `.claude/now.md`. Not run on Windows.

### 2. medium: the command palette's current row is marked by a 1.16:1 fill, and by nothing in high contrast
`components/command-palette.slint:35`
- **Scenario:** Ctrl+K, type "pin", press Down twice, press Enter. In the light theme the row that Enter will run differs from its neighbours by `#EBE9E7` on `#FBFAF7` (1.16:1; dark 1.18:1). With a contrast theme on, `bg-overlay-hover` and `bg-overlay` are both `hc-window` (`theme.slint:128-130`), so no row is marked at all and the user runs a command blind.
- **Evidence:** `background: root.current ? Theme.bg-overlay-hover : transparent;` is the only visual use of `current` in `PaletteItem` (`:25-110`): no border, no bar. `MenuItem` adds a 2 px ring for the keyboard row (`menu.slint:60-61`) and the Chooser does too (`chooser.slint:272-273`); the palette does not. The footer live region speaks the row, so a screen reader user is served; a sighted keyboard user is not (WCAG 1.4.11, 2.4.7 for the virtual focus).
- **Why tests miss it:** no test renders the palette in high contrast (`set_high_contrast` appears in 7 UI test files, none of them a palette scene); `list_nav_logic.rs` checks which row is current, not how it is drawn.
- **Fix direction:** give the current row the same 2 px `focus-ring` border as `MenuItem.ring` (the keyboard is always in the palette), or `bg-selected` with the on-selected tokens.
- **Open branches:** not fixed (no branch touches `command-palette.slint`; edge-polish has the same line at `:31`).
- **Verified by:** computed from `palette.json`; re-read of `PaletteItem` end to end. Not rendered.

### 3. medium: in high contrast the Panel's open list tab is marked only by a 2 px underline in a palette colour that follows the app theme, not the contrast theme
`components/tab.slint:79,109`; `snipdeck-app/src/palette.rs:47-55`; `snipdeck-app/src/controller.rs:913-922`
- **Scenario:** the user runs Snipdeck with Theme: Dark (or Windows in dark app mode) and switches on a light contrast theme (Desert, or High Contrast White). The Panel's list tabs all have the same text colour; the open one has a 2 px underline in the list's step-400 colour on a near-white window.
- **Evidence:** selected and unselected tab text are `text-primary` / `text-secondary`, both `hc-window-text` in high contrast (`theme.slint:137-138`), so the underline (`tab.slint:109`, `root.accent`) is the only mark. `list_color` picks step 400 when `dark`, step 600 otherwise, and `look()` takes `dark` from the Theme setting or `AppsUseLightTheme`, independent of `high_contrast`. Computed: step 400 on `#FFFFFF` 2.20-2.47:1, on Desert `#FFFAEF` 2.11-2.37:1; step 600 on Dusk `#2D3236` 2.47-2.91:1 (light app theme with a dark contrast theme). The same colours feed `ListAccent.color` (swatches, sidebar marks, group dots); `label-chip.slint:51` and `item-card.slint:618` already swap to `text-primary` in high contrast, the tab does not.
- **Why tests miss it:** `palette.rs` tests the list colours against the light and dark `bg.app` only; no test pairs `dark` with a contrast theme of the other polarity.
- **Fix direction:** in high contrast draw the selected tab with the system pair (Highlight fill with HighlightText, or a WindowText underline of 3 px or more), and stop using palette hues as the only carrier of a state there.
- **Open branches:** not fixed (no branch changes `tab.slint` or `list_color`).
- **Verified by:** re-read of `Tab` (`:20-125`), `look()`, `list_color`. Whether Windows keeps `AppsUseLightTheme` when a contrast theme is applied is unverified; with matching polarity the underline has 3.1-4.7:1 but is still the only mark.

### 4. low: in high contrast the chosen list or board icon disappears while the pointer is on it
`editors.slint:1764-1768`
- **Scenario:** contrast theme on, list editor open; the user moves the pointer over the icon that is already chosen. The glyph vanishes until the pointer leaves.
- **Evidence:** `background: touch.pressed ? Theme.bg-sunken : touch.has-hover ? Theme.bg-hover : root.selected ? Theme.bg-selected : transparent;` then `tint: root.selected ? Theme.text-on-selected : Theme.text-secondary;`. Hover wins over selected for the fill but not for the tint: HighlightText on Window, 1.00:1 in both stock sets (1.04-1.48 in the Windows 11 themes).
- **Why tests miss it:** no hover state is rendered in high contrast.
- **Fix direction:** put `root.selected` first in the fill, as `editors.slint:290` and `label-chip.slint:28` do.
- **Open branches:** not fixed (dropdowns has the same line at `editors.slint:1804`).
- **Verified by:** re-read of the component (`:1740-1785`); the 2 px `text-primary` outline of the chosen cell stays, so the choice is not lost, only the glyph.

### 5. low: the Filter button is announced as expanded whenever a filter is set
`main_window.slint:152,2249`
- **Scenario:** a screen reader user sets one filter, closes the menu and later tabs back to the button: it says "Filter (1), expanded" with no menu on screen.
- **Evidence:** `accessible-expanded: root.caret && root.active;` and `active: root.filter-menu-open || root.filter-count() > 0;`. The comment at `:150` says `active` is "the menu is open"; for Filter it also means "a filter is applied".
- **Why tests miss it:** `ux_matrix.rs` checks that elements are named, not their states; no test reads `accessible-expanded` on this button with a filter set and the menu shut.
- **Fix direction:** a separate `menu-open` input for the expanded state, as `IconButton` has (`icon-button.slint:86-87`).
- **Open branches:** not fixed (same line `:153` on dropdowns, boards-manage, boards-drag).
- **Verified by:** both lines re-read; Sort and View pass only their `*-menu-open` flag and are correct.

### 6. low (UX-34 remainder): three high-contrast pairs are outside the guaranteed system pairs and outside the test
`theme.slint:148-150,154,167`; `components/button.slint:52-60`; `components/feedback.slint:28,38`; `tests/hc_contrast.rs:19-61`
- **Scenario:** a user with a custom contrast theme whose Highlight is close to Window, or whose HighlightText is close to WindowText, hovers a primary button or sees a danger button: the label can drop below 4.5:1.
- **Evidence:** primary hover and press: `text-on-ink` (`hc-window`) on `ink-hover` / `ink-pressed` (`hc-highlight`). Toast action hover: `toast-action` (`hc-window`) on `ink-hover`. Danger button: `text-on-accent` (`hc-highlight-text`) on `danger-solid` (`hc-window-text`). None is a pair Windows defines; `PAIRS` lists `text-on-ink` only on `ink`. In the two stock sets and the four Windows 11 themes they compute to 6.8-21:1, so this bites custom themes only.
- **Why tests miss it:** the pairs are absent from `PAIRS`.
- **Fix direction:** hover as HighlightText on Highlight; danger as Window on WindowText (as `text-on-ink` on `ink`); add the pairs to `PAIRS`.
- **Open branches:** not fixed.
- **Verified by:** computed for six themes; not seen on Windows.

### 7. low: the Picker's empty state says "Open Snipdeck" and opens the Panel
`picker.slint:170,729`
- **Scenario:** a new user opens the Picker with an empty library, presses "Open Snipdeck" and gets the Panel; everywhere else the app's windows are "Panel" and "Main window" (`tray_texts.slint:5-7`), and DESIGN.md Names lists "Open Snipdeck" under "Not".
- **Evidence:** `: @tr("Open Snipdeck");` with the comment at `:170` "close the Picker and show the Panel, where snippets are made".
- **Why tests miss it:** `wording_lint.rs` forbids five phrases; "Open Snipdeck" is not one of them.
- **Fix direction:** "Open Panel", the tray's string.
- **Open branches:** not fixed (edge-polish rewrites `picker.slint`; its copy was not compared line by line, the branch has no merge base with the snapshot).
- **Verified by:** comment and string read together.

### 8. low: leftovers against the Names table in DESIGN.md
`toast_texts.slint:559`; `settings.slint:1084,1605`; `command_texts.slint:66`; `panel.slint:332-334`; `main_window.slint:2258-2259`; `tip_texts.slint:16,20`
- **Scenario:** the user clicks the pin named "Keep Panel open" and the toast answers "Panel stays open" (a name the table rules out). The setting behind it is "Hide the Panel when it loses focus" in Settings, "Close Panel when I click away" in the palette and "Panel closes when you click away" in the toast: three wordings for one switch. The Sort control reads "Sort by: {}" in Main and in the Panel list menu, the form the table rules out. A tip is titled "Type a short code, get an item" and Settings says "Expand abbreviations as I type" where the field is "Trigger". A tip says "the Panel or Main".
- **Evidence:** the strings at the lines above; DESIGN.md:364-377.
- **Why tests miss it:** `wording_lint.rs:52-60` checks five forbidden phrases only, not the "Not" column of the table.
- **Fix direction:** put the whole "Not" column in the lint; pick one wording for hide-on-blur.
- **Open branches:** not fixed in dropdowns, template-help, boards-manage, boards-drag (none touches these strings); edge-polish rewrites `tip_texts.slint` and `toast_texts.slint` and was not compared.
- **Verified by:** grep over every `@tr` literal for each name.

### 9. low: the thing a user saves is an "item" in most places and a "snippet" in 21 strings
`onboarding.slint:292,331,345,448,458,463,467`; `components/pinned-strip.slint:47`; `main_window.slint:3056`; `toast_texts.slint:152`; `picker.slint:87`; `template_texts.slint:135-158`; `editors.slint:909`; `command_texts.slint:75`
- **Scenario:** the tour says "Your first snippet" and then "choose New item"; the pin tip says "Pin the snippets you use most" above a menu that says "Pin item". A translator gets two nouns for one concept, and the Names table does not settle it.
- **Evidence:** 21 `@tr` literals contain "snippet"; menus, toasts and the catalogue use "item" ("New item", "Moved N items to the Trash").
- **Why tests miss it:** not in the Names table or the lint.
- **Fix direction:** decide one noun in DESIGN.md Names (the starter list "My snippets" can keep its name as a title) and add the other to the lint.
- **Open branches:** not addressed.
- **Verified by:** grep count; the template error texts name the `{snippet:}` token and may be meant.

### 10. info: `Radius.xs` is 3 px; DESIGN.md says radii are locked to 4 / 6 / 8 and the token's comment speaks of a 2 px mark
`theme.slint:99-101`; DESIGN.md:293,421,452
- **Scenario:** a contributor follows DESIGN.md rule 3 ("4/6/8 radii … No exceptions without updating this file") and finds a fourth radius in use (`command-palette.slint:69` among others).
- **Evidence:** `// Bars and pips only (a 2px mark cannot take a 4px corner).` / `out property <length> xs: 3px;`.
- **Why tests miss it:** `token_lint.rs` checks literals, not the token set against the document.
- **Fix direction:** add `radius.xs` to DESIGN.md section 5, or drop the token.
- **Open branches:** edge-polish changes `theme.slint` (not compared); others do not.
- **Verified by:** grep of DESIGN.md for "Radius".

### Still open by decision (not counted)
- UX-40: content behind an open dialog stays in the accessibility tree (DESIGN.md "Not done (UX audit batch C)").
- UX-4 remainder: F1 is not wired in Onboarding and the unlock window (DESIGN.md:337).
- final2 2, 3, 4: see `recent3.md` 3, 4, 14.

## Dropped after second look

- `text-tertiary` (3.5-4.5:1) used as text: only the "·" separator, disabled menu rows and glyphs read it.
- Toast gone too fast (WCAG 2.2.1): errors hold 10 s, Undo 5 s, long text gets reading time, hover and focus hold it (`controller.rs:97-123`).
- Literal colours outside the theme: only the colour tool's own swatches and checkerboards (`colours.slint`, `item-card.slint:738-744`).
- Literal durations: all are timers or hold times, none an `animate`; every `animate` reads `Motion`, and `Motion.fade` is used on opacity and a scrollbar tint only.
- Reduced motion: `Skeleton` pulse is off under it (`feedback.slint:250-252`).
- Hover fills that vanish in high contrast (`bg-hover` = Window): hover feedback is not required; the keyboard rows of Menu and Chooser keep their ring.
- Main sidebar splitter mouse-only: it takes keyboard focus (`main_window.slint:3275-3281`).
- Dark toast action text while pressed is 3.82:1 on `ink.pressed`: transient, under the pointer.
- Icon-button, Toggle, Checkbox and Radio in high contrast at rest: system pairs hold.
- Selected item rows in light theme (fill 1.08:1): they also carry a 2 px accent bar or accent border (`item-card.slint:606,622-629`).

## Clean areas (checked, nothing found)

- Token contrast, light and dark: every text token is 4.78:1 or more on every background and on its own tinted background (status pairs 5.5-8.2:1, kind glyph on tile 4.8-7.9:1); `focus.ring` 3.98:1 or more; `border.strong` 3.3:1 or more except the pairs `palette.rs` lists as not drawn.
- Tokens: no literal font size, no literal font weight, no off-token radius above 2 px in `ui/` outside the galleries.
- i18n: `scripts/i18n.py check --strict` exits 0.
- Chords: Ctrl+W, Ctrl+S, Ctrl+F, F1, Alt+P, F6 as DESIGN.md states, in the handlers read.
- Toast: assertive for danger, polite otherwise; action buttons have a role, a name, a focus ring and Space / Enter.
- Target size: no `TouchArea` with a literal width or height under 24 px; tag x and body share one scaled size.
- Accessible roles: Menu, Chooser, palette rows, tabs, toggles, radios, icon buttons and the board switcher set role, name and state; menu buttons set expandable and expanded.
