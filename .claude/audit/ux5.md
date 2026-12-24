# Audit 5: ux
Snapshot dfa50fd7. Read from source only (no build, no cargo, nothing measured on a running UI or on Windows).
Read: `onboarding.slint` (diff since c7e8365d, plus `:262-350, 418-430, 478-575`), `controller/onboarding_ctl.rs` whole,
`onboarding_binding.rs:290-400, 500-517`, `main.rs:365-395, 735-800, 196-222, 888-900`, `startup.rs:42-87`, `hints.rs:1-140`,
`controller/hint_ctl.rs` whole, `controller/tests/hints.rs` (test names, `:120-135`), `tips.rs:1-80`, `components/hint-bar.slint`
and `hint_texts.slint` whole, `components/button.slint` (diff and `:50-134`), `components/form.slint` (diff and `:384-432`),
`components/find-bar.slint:95-112`, `main_window.slint:150-170, 2496-2545`, `panel.slint:2470-2500, 3572-3592`,
`theme.slint:26-38, 93-203`, `design/tokens/palette.json`, `scripts/glossary.json`, `scripts/i18n.py:252-283`,
`tests/learnability_a11y.rs:395-440`, DESIGN.md token and radius lines; greps of `text_field`, `choice`, `icon-button`,
`tip-host`, `dropdown_window`. Contrast ratios below are computed from `design/tokens/palette.json` (WCAG relative luminance).
`python3 scripts/i18n.py check --strict` in the snapshot: no output, exit 0. Two own Python passes over the six `.po` files
(2023 entries each).

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| final4 ux 1 | HC: a toggled-on button loses its label while hovered | partly: `Button` fixed, `ToolbarButton` open (low) | fixed: `components/button.slint:66-67`, `checked` comes before `hovered` in both fill expressions. Open: `main_window.slint:157` still reads `touch.pressed ? bg-selected : touch.has-hover ? bg-hover : root.active ? bg-selected : transparent` while the label and icon follow `active` only (`:183` `text-on-selected`, `:178` `accent-on-selected`). In high contrast the Main toolbar's "Filter (2)" (active while a filter is set, `:2504`) is HighlightText on Window under the pointer: the original scenario. Fix: `root.active` before `touch.has-hover` at `:157`; add a `hc_contrast`-style test that renders an active ToolbarButton hovered in HC and compares label and fill. Effort S |
| final4 ux 2 | Welcome tour: Back / Esc leaves the keyboard focus nowhere | fixed | `onboarding.slint:324` `changed step => { next-button.take-focus(); }`; Esc after step 1 now does nothing (`:331-336`), so it no longer removes a step under the focus |
| final4 ux 3 | Find bar: match count not announced | fixed | `components/find-bar.slint:108` `accessible-live-region: polite` |
| final4 ux 5 | Filter button announced "expanded" whenever a filter is set | fixed | `main_window.slint:164-166` new `menu-open` property drives `accessible-expanded`; `:2504-2505` passes `menu-open: root.filter-menu-open` |
| info ux 10 | `Radius.xs` 3 px vs DESIGN.md "locked 4/6/8" | open (info) | `theme.slint:107` `xs: 3px`; `DESIGN.md:297` still lists only sm/md/lg |

Tally: 3 fixed, 1 partly (low remainder open), 1 open (info), 0 regressed.

## First run, in order (read from source)
1. `main.rs:375-381`: a starter board with cards is written in the chosen language, so no window is empty.
2. `startup.rs:42-49`: a first run is never hidden, even with `--hidden`; Panel, then Main, then the tour on top (`main.rs:755-794`).
3. Tour: focus starts on Next (`onboarding.slint:319-321`), returns to Next on every step change (`:324`); every step's
   controls are Tab stops with names; Skip, Esc on step 1 and the title-bar close all finish it (`onboarding_binding.rs:306-318, 384-390`).
   The Recent question is on step 1 (default No); leaving the tour by any route records it as answered (`onboarding_ctl.rs:60-68`).
4. After the tour: one-time hints (none while the tour is open, `hint_ctl.rs:55-60`), the starter cards, empty states with next actions
   (`tests/learnability_a11y.rs:252-371`).
5. Second start: `onboarded` is set, so no tour (`settings.rs:1308`); a tour quit half-way from the tray comes back next start
   as long as the library is still untouched. Nothing found that strands the user or loses the keyboard in the tour itself.

## New findings

### ux 1. [medium] The Boards hint can only be read while the board menu covers it, and is spent when the menu closes
- Where: `crates/snipdeck-app/src/controller/hint_ctl.rs:91-93, 110-112` (the surface is "the board menu is open"); `crates/snipdeck-app/src/hints.rs:98-104` (a hint whose surface left is taken away); `hint_ctl.rs:77-79` (recorded as seen the moment it shows); `crates/snipdeck-ui/ui/panel.slint:2495` (the bar is in the column under the header) and `:3575-3588` (the board menu drops from the header over that column, behind a click-anywhere scrim).
- Scenario: a new user opens the board switcher for the first time. The line "Boards keep separate sets of lists. Tags label items across every list and board." appears in the row under the header, where the open menu is drawn; the user picks a board or presses Esc, the menu closes, and the hint goes with it, for good. Its close button cannot be used either: the first click lands on the menu's scrim and closes the menu. The one hint that explains board versus tag is in practice never read. (The other five hints have a surface that stays: rows, a tab.)
- Second look: `offer` clears `active` on the first draw where `surfaces` lacks the hint, and `offer_main_hints` / `offer_panel_hints` run before every draw; no test names `Hint::Boards` (`controller/tests/hints.rs` covers Palettes, Sensitive, Marking only), and nothing keeps a hint after its surface leaves. Whether the menu covers the whole bar depends on widths (read from source, not measured), but the removal on close does not.
- Why tests miss it: the hint tests use the Colours tab and rows as surfaces; `learnability_a11y.rs:400` sets `hint` directly on the window.
- Fix for the class: separate "what brings a hint up" from "what takes it away". In `Hints::offer` keep an active hint until it is dismissed or its window hides, when the hint is one whose trigger is a transient overlay: add `Hint::sticky(self) -> bool` (true for `Boards`), and in `offer` skip the `!surfaces.contains(&hint)` removal for a sticky hint. Then the Boards hint comes up when the menu opens and is still there, readable and dismissable, after it closes. Test in `controller/tests/hints.rs`: open the board menu, offer, close the menu, offer again, assert `showing == Some(Hint::Boards)`; then `dismiss_hint` and assert `None`.
- Effort: S

### ux 2. [medium] German mixes "du" and "Sie", French mixes "vous" and "tu"; the check script has no rule for it
- Where: `crates/snipdeck-ui/lang/de/LC_MESSAGES/snipdeck-ui.po`: about 124 strings address the user as "du/dein", 12 as "Sie/Ihr" for the same English "you/your". Formal ones (msgid starts): "Adds a password on top of Windows’ own protection for your sensitive items.", "Logs are written when Snipdeck crashes, or when you turn on diagnostics", "Optional. Snipdeck is free and stays free.", "Palettes keep your colours", "Sensitive items in a backup or export can only be restored by this Windows", "Snipdeck couldn’t start.", "Starts the paste stack over from its first item.", "Steps the paste stack back one item", "Windows follows your Windows light or dark setting.", "You are at the first item", "Your library lives in one folder", "Your sensitive items will be protected by Windows alone.", and "Pick the tag it goes under. Its own nested tags go with it. Esc closes." ("Wählen Sie", while its sibling "Pick a colour and the tag it goes under" is "Wähle").
  `crates/snipdeck-ui/lang/fr/LC_MESSAGES/snipdeck-ui.po`: about 157 strings use "vous", 3 use "tu": "The Store version keeps your library inside the app" ("garde ta bibliothèque"), "Turn this off and closing the Panel or the Main window quits Snipdeck." ("Si tu désactives", shown in the Welcome tour, step 4), "When Keep Panel open is off, the Panel hides as soon as you" ("dès que tu passes").
- Scenario: a German user reads "Deine Bibliothek" in one toast and "Ihre Bibliothek liegt in einem Ordner" in Help; the start-up failure box, the master-password dialog and the Welcome tour (French) switch register mid-flow. Reads as machine-assembled.
- Second look: the regex hits for German "Sie/Ihre" that mean "she/it/their" were removed by hand; the 12 listed are second-person. es and pt-BR are consistent (tú; você). `scripts/i18n.py:252-283` checks dashes, end punctuation, identity and glossary stems only.
- Why tests miss it: no register rule in `scripts/i18n.py`, no entry in `scripts/glossary.json`.
- Fix for the class: (1) retranslate the 12 German strings to "du" and the 3 French to "vous". (2) In `scripts/i18n.py` `style_problems`, add a per-locale register rule read from `glossary.json` (`"register": {"de": {"avoid": "\\b(Sie|Ihnen|Ihr(e|en|em|er|es)?)\\b(?=.*)", "only_when_source": "\\b(you|your)\\b"}, "fr": {"avoid": "\\b(tu|ton|ta|tes|toi)\\b"}}`); for German apply it only when the source has you/your and the match is not at a sentence start following a feminine/plural noun, or keep an explicit allow-list of msgids. (3) `scripts/test_i18n.py`: one failing and one passing sample per locale.
- Effort: S

### ux 3. [low] Core nouns translated two ways inside one locale (not in the glossary)
- Where and evidence (counts of entries whose English has the term):
  - de "tag": "Schlagwort/Schlagwörter" 26, "Tag" 19 ("Tag hinzufügen", "Tag „{}“ gelöscht", "Tags verwaltest du im Hauptfenster" in the tour; "Keine Schlagwörter" in the list). "Tag" is also German for "day".
  - de "Picker": "Auswahl" 7 (Settings, tray: "Auswahl öffnen", "Position der Auswahl"), "Picker" 2 (the Welcome tour: "Den Picker öffnen", "den Picker öffnen"). The tour names a thing Settings calls something else.
  - de "Panel": "Panel" 78, "Fenster" 6 ("Fenster verschieben", "Fenstergröße ändern": Move/Resize Panel).
  - pt-BR "tag": "etiqueta" 45, "tag" 5 (toasts "Tag “{}” excluída", "Tag adicionada a {} trecho", editor section "Título, cor, tags, gatilho").
  - pt-BR "backup": "Backups" → "Cópias de segurança" (the section title) beside "backup(s)" in every sentence under it.
  - fr "paste stack": "pile à coller" 11, "pile de collage" 1 ("Pastes the next item of the paste stack into the app you are in.", the tour's shortcut help; also "appli" there against "application" elsewhere).
  - zh-Hans "library": "资料库" 46, bare "库" 7 (export/reopen/erase messages), "资源库" 1 (Store notice). "paste stack": "粘贴堆栈" 11, "粘贴栈" 1 (the same tour string).
  - ja "list": "リスト" 96, "一覧" 3 (acceptable where it means "the listing"; listed for completeness).
- Why tests miss it: `scripts/glossary.json` has item, trigger, shortcut, sensitive, settings, recent, pin, trash and key names; not tag, Picker, Panel, board, library, paste stack, backup.
- Fix for the class: add glossary entries with `stems` and `avoid` for `tag` (de Schlagwort / avoid "Tag " as a noun; pt-BR etiqueta / avoid "tag"), `picker` (de Auswahl / avoid Picker), `panel` (de Panel; fr panneau; es panel; pt-BR painel; ja パネル; zh 面板), `board`, `library` (zh-Hans 资料库 / avoid 资源库), `paste stack` (fr "pile à coller" / avoid "pile de collage"; zh-Hans 粘贴堆栈 / avoid 粘贴栈), `backup` (pt-BR backup); run `python3 scripts/i18n.py check --strict`, fix what it lists.
- Effort: S

### ux 4. [low] Dismissing a hint from the keyboard removes the focused button with the bar
- Where: `crates/snipdeck-ui/ui/components/hint-bar.slint:46-55` (the only focusable child is the close button); `panel.slint:2495-2499`, `main_window.slint:2537-2541` (`if root.hint >= 0: HintBar`, no focus hand-back; neither file has a `changed hint` handler)
- Scenario: keyboard only. The user Tabs to "Dismiss this hint" and presses Enter. The bar and its button are removed; the focus was on the button. Typing to search, arrows and Enter do nothing in that window until Tab or a click. Same class as audit 4 ux 2 (fixed in the tour with `changed step`).
- Evidence: read from source; what Slint 1.18.1 does with a destroyed focus item is from reading Slint, not run. Not checked: whether the Panel's Tab order reaches the button at all (if it does not, the hint cannot be dismissed from the keyboard in the Panel, which is the other half of the same defect).
- Why tests miss it: `learnability_a11y.rs:400-434` invokes the default action through the accessibility API and never looks at the focus afterwards.
- Fix for the class: in both windows add `changed hint => { if (root.hint < 0) { <list or search>.focus(); } }` (Panel: the search field / list scope it uses after a menu closes, `panel.slint:1032-1035` shows the pattern; Main: the item list scope), and handle Esc in `HintBar` (`hint_ctl.rs:133` already documents "or Esc on it", the component has no key handler). Test: focus the dismiss button with Tab, send Enter, set `hint = -1`, then send a letter and assert the search query changed.
- Effort: S

### ux 5. [low] Segmented control: its outline is 1.67:1 (light) and 1.28:1 (dark)
- Where: `crates/snipdeck-ui/ui/components/form.slint:389-392` (`bg-sunken` fill, 1 px `border-default`)
- Evidence: `border.default` on `bg.surface` is 1.67 light / 1.28 dark; `bg.sunken` on `bg.surface` is about 1.2. Every other control boundary uses `border-strong` (4.10 / 4.22: `text_field`, `choice.slint:60,189,285`, `form.slint:859`, secondary `button.slint:82`). The chosen segment (accent fill) and the dividers (`border-strong`, `:427`) do pass, so the control is still identifiable; the unchosen options have no 3:1 edge (WCAG 1.4.11). The tour's Recent question is a Segmented.
- Fix: `border-color: Theme.border-strong` at `form.slint:392`; update the gallery golden.
- Effort: S

### ux 6. [info] Notes
- `text.tertiary` is 4.10:1 light / 4.22:1 dark on `bg.surface` and 3.54:1 on `bg.sunken` / `bg.hover` (light). DESIGN.md:81 limits it to "hints, icons only, never essential text"; the two non-disabled uses found (`board-switcher.slint:93`, `editors.slint:2456` placeholder name) fit that. Not a finding.
- Focus ring: `focus.ring` on `bg.surface` 4.62 light / 7.83 dark, on `bg.selected` 3.69 / 5.55, on `accent.subtle` 4.28 / 5.55: all pass 3:1. It is drawn 2 px outside a 2 px gap (`button.slint:124-133`), so it never sits on the dark-theme primary fill (where it would be 1.91:1).
- HintBar in high contrast is Window on Window with no border (`theme.slint:170`, `hint-bar.slint:15`): only the lightbulb sets it apart from the rows. A 1 px `Theme.hc-border` bottom edge would do.
- The Placeholders hint shows `{field:Name}` with an English "Name" in every language (`hint_texts.slint:19`).
- Error details put into translated messages stay English (`main.rs:145,191,787` into "Snipdeck couldn’t start.\n\n{}"; "The backups cannot be read: {}"). Diagnostic text; no user-visible sentence was found built in Rust outside the `*_texts.slint` globals (toasts go through `ToastMessage`, `wording.rs`).
- fr "Add tag" → "Ajouter l'étiquette" uses a straight apostrophe; the rest of the catalogue uses ’.

No high or critical finding in this area.

## Catalogue checks (all six, 2023 entries each)
- Placeholders: equal to the msgid in every form, except zh-Hans "Cleared {} item from “{}”" which reorders with `{1}` / `{0}` (valid in Slint `@tr`; not run).
- Plural forms: de/es 2 (`n != 1`), fr/pt-BR 2 (`n > 1`), ja/zh-Hans 1; every plural entry has the right number of forms; no empty msgstr.
- No exclamation mark, no en/em dash, no "Oops"-style opener, no leading/trailing space difference in any translation. Doubled words: only fr "Gardez vos secrets secrets" (intended) and pt-BR keyword lists.
- Length: 49 (de), 50 (fr), 28 (es), 22 (pt-BR) labels of 14 characters or fewer are at least 1.9x and 9 characters longer than the English (e.g. de "Recent" → "Zuletzt verwendet", the Panel tab; fr "Tray icon" → "Icône de la zone de notification"; pt-BR "Hold to reveal" → "Mantenha pressionado para revelar"). Fit rests on `tests/locale_fit.rs`, not run here.

## Dropped candidates
- Tour: "See the tips" opens Help while the tour stays open behind it: both windows remain reachable; closing either is safe.
- Tour re-opens after a half-finished first run: intended (`settings.rs:1304-1310`).
- `help-prefix: @tr("Help: {}", "")` used as a starts-with test (`form.slint:123`, `layout.rs:50`): every locale keeps the prefix first ("Hilfe: ", "Aide : ", "ヘルプ：", "帮助："). Would break if a translator moved the placeholder; no rule guards it.
- Disabled button with a reason: name carries the reason, description variant exists, `accessible-enabled` set (`button.slint:89-93`); `reason-touch` only hovers. Fine.
- Tooltips: hoverable, dismissable, 500 ms delay (`tip-host.slint`, DESIGN.md:232). Fine.
- Reduced motion: every `Motion` duration is 0 ms except the 90 ms opacity fade (`theme.slint:115-119`). Fine.
- Target size: `IconButtonSize.sm` is `Space.hit-min` = 24 px (`theme.slint:93`, `icon-button.slint:56`); the help "?" cell is 24 px times the text scale (`form.slint:135`). Fine.
- Troubleshooting report keys in English (`help_binding.rs:407-430`): a report for the developer.

## Not verified / what a Windows run must check
- Everything on a running app: Narrator reading the hint (polite live region) and the tour steps; the focus after a hint is dismissed (ux 4); whether the Panel board menu fully covers the hint bar (ux 1). Unverified on Windows.
- `dropdown_window.slint` (#129/#135): only its accessible properties and Esc handler were grepped (`:60-68`); activation, focus return and screen-edge placement on Windows not traced. Unverified on Windows.
- Real contrast-theme colours; the ratios above are for the light and dark token sets only (HC maps to system pairs, `theme.slint:132-203`).
- Layout of the long translations at 100-225 % text scale.
- `shortcuts-sheet`, `contrast-grid`, `menu`, `detail-pane`, `quick-add`, `palette-strip`, `item-viewer` diffs since c7e8365d were not read (time box); the teach-shortcuts tips (#187) only through `tips.rs`.

## Files read
See the header. Area file only; no product file changed.
