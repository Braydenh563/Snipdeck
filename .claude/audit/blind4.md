# Blind usability round 4

Base `claude/compassionate-pascal-pod8ux` at 078657a. Report only; no code changed.

## Method

- Same harness as rounds 1 to 3 (`blind1/harness-brief.md`, `blind1/harness-drive.txt`): the dev
  build on Linux under Xvfb + openbox, driven with xdotool, measured with ImageMagick and the
  AT-SPI tree. One local test-only patch (not committed) lets the non-Windows build take high
  contrast and the Windows text size from the environment.
- Four testers, each a subagent that saw only the app, the brief and its task list
  (`blind4/harness-personas.md`): P1 first-time mouse user, P2 keyboard-only sighted, P3 screen
  reader (keyboard, AT-SPI tree only), P4 low vision (high contrast, 225 % scale, text size).
  The testers ran on Fable, as the owner asked.
- The coordinator repeated every finding below in its own instance and gives its own
  measurement. Tester findings that were not repeated, or did not reproduce, are left out
  (listed at the end).
- Limits: Linux AT-SPI, not Windows UIA; no global hotkeys, tray or real paste target; no
  clipboard capture (so Recent stayed empty); unoptimised build (timings are relative only).
  Not reported, as instructed: menus and dropdowns clipped at the window edge on Linux; reader
  focus staying on the list container instead of the row (H5).

## Status of the items this round was asked to re-check

| Item | Result | Measurement |
|---|---|---|
| blind-3 M6 list jumps to top after save | **Open** (H1) | Panel, 14 items, scrolled to the end, hover-Edit on a row that is not the selected one, Ctrl+Enter: first row back at y=496, selection on the old row 1. Holds when the edited row is the selected one (Ctrl+E). 2 of 2. |
| blind-3 M11 menu roles and focus | **Partly open** (M1) | Still `list box` / `list item`. Panel menus open with focus on the list box and no row marked; Main marks the first row. |
| blind-3 M14 selection contrast | **Open** (M2) | Light: selected fill (235,233,231) on (251,250,247) = 1.16:1, same as hover; the 2 px bar (4,132,132) is 4.34:1. High contrast: focused row and plain row both have a 1 px white border. |
| Low #1 board button | Open (L1) | Label "Def…" is 40 px wide in a 76 px button. |
| Low #5 pinned chips | Open (L2) | Three pins: two chips and "+1 more"; four pins: two chips and "+2 more". |
| Low #6 Welcome at 225 % | Open (M9) | "Also keep what I copy?" panel [55,940 1125x184] runs under the button bar at y=1078. |
| Low #8 quick-box kinds | Fixed | Code kind switches to monospace; the kind buttons move 1 px and keep whole labels. |
| Low #13 fill dialog position | Fixed here | Fill dialog [0,844 440x356] sits directly under the Panel [44,360 320x480]. |
| Low #20 duplicate message | Not reproduced | Panel toast reads "Duplicated", whole. |
| Low #21 Panel and Main menus differ | Open (L3) | Panel only: Rename, Colour, Sensitive, Add to paste stack. Main only: Move up, Move down, icons. Right-click selects the row in Main, not in the Panel. |
| Low #22 Delete hits another row | Not reproduced in Main (3 tries); **reproduced in the Panel** (H2) | See H2. |
| audit-4 recent 4 | **Open** (M5) | Text typed in Symbols > Styles is gone after switching tab and back. |
| audit-4 recent 5 | Measured | 36,040 characters in the editor: 10 x Shift+Left cost 441 CPU ticks against 118 for a short text (unoptimised build). |
| audit-4 recent 10 | Could not test | Recent is empty without clipboard capture. |
| audit-4 bindings 7 | Mostly fixed (L4) | German leftovers: "Nothing to undo", "Nothing to redo", "Undo restore (Ctrl+Z)", style names Bold / Italic / Script / Fraktur, "near royalblue". |
| audit-4 main-19 | Open (L5) | German: "Ctrl+K/B/F/Tab", "Shift", "Esc" untranslated next to "Leertaste". |

Also seen fixed: the template paste message names the right item on the first paste (blind-3 H1).

## Findings

No critical findings.

### High

**H1. Panel list jumps to the top after editing a row that is not the selected one (blind-3 M6).**
Repro: `start sample`, add items until the list scrolls (14), scroll to the end, hover a low row,
press its Edit button, change the text, Ctrl+Enter.
Measured: before, edited row at y=648 (second run 586); after, "Thanks, received" at y=496
(scroll offset 0), `selected` on the row that was selected before, focus on `list box "Item list"`
or nowhere. P1 saw the same on item 9 of 9.
Cause as seen from outside: after a save the list reveals the selected row, and hover-Edit never
selects the row it edits.
Fix: select the edited row when its editor opens (or keep the scroll offset over the model
refresh) and reveal that row after the save.
Area: `crates/snipdeck-ui/ui/panel.slint` (hover Edit), `controller/editor_ctl/save.rs`,
`controller/panel_select.rs`.

**H2. In a pinned Panel a click pastes a card without selecting it, so Delete removes a different card.**
Repro: `start fresh` with a few cards, "Keep Panel open" on, click card 4, press Delete.
Measured: before, `selected` on row 1 "Could we move our meeting to next week?"; after the click
the tree still has `selected` on row 1 and focus on `list box "Item list"`; Delete: row 1 is gone,
toast `label "Moved 1 item to the Trash"`, card 4 is still there. Undo brings it back.
Fix: a click on a card moves the selection to it before it is used; or Delete in the Panel does
nothing unless the row was chosen by keyboard.
Area: `crates/snipdeck-ui/ui/panel.slint` (card click), `controller/panel_select.rs`,
`controller/use_ctl.rs`.

**H3. Picking a list from "All lists" does not bring its tab into view.**
Repro: Panel with three lists ("Getting started", "Snippets", "Customer replies"), press the
"All lists" arrow, pick "Customer replies".
Measured: the cards change to that list, but the strip still shows "started" and "Snippets";
the tree holds two `page tab` entries, neither `selected`, and no tab for "Customer replies".
After one press on "Scroll right": `page tab "Customer replies" [153,424 117x32] {selected}`,
whose right end (x=270) is under "Scroll left" [248,428 24x24]. Related: arrowing Left from the
first tab wraps to `page tab "Code" [295,424 46x32]`, also under the scroll buttons (248 to 300).
Fix: reveal the current tab after every change of list, and end the visible strip at the first
scroll button (x=248), not at the strip's own right edge.
Area: `crates/snipdeck-ui/ui/panel.slint` (tab strip), `controller/panel_ctl.rs`.
![strip after pick](blind4/coord-tabstrip-pick-not-revealed.png)

**H4. "Delete board" in the Edit board dialog deletes at once, and Tab reaches it before Cancel and Save.**
Repro: `start sample`, Ctrl+K, "manage", Return (Manage boards), Tab to "Edit board Work",
Return, Tab x3, Return.
Measured: Tab order in the dialog: `entry "Board name"`, colour radios, icon radios,
`push button "Delete board" [1475,564 125x28]`, Cancel, Save. Return on it: no question, the Main
title becomes "All items - Personal - Snipdeck", `label "Deleted board “Work”"` with Undo shows
in the Main window [782,887 228x40] and the Panel [56,764 296x40] but not in the Manage boards
window that has the keyboard; focus there is "no focused element exposed" (also right after the
window opens). The dialog text says deleting "asks what happens to its lists". Deleting a list
does ask.
Fix: ask as the text promises (default Cancel), put Delete last in the Tab order, show the toast
in the active window and give focus to the board list.
Area: `crates/snipdeck-ui/ui/board_manager.slint`, `controller/main_ctl/boards.rs`,
`controller/toast_ctl.rs`.

### Medium

**M1. Menus: no row focused on keyboard open, submenu opens on the wrong row, Escape closes everything (blind-3 M11).**
Repro: Panel, select a row, Menu key; Down x3 to "Paste as…"; Right; Return; Escape.
Measured: on open focus = `list box "Item actions" [68,368 225x416]`, no row `focused` (the Main
item menu and Trash menu mark the first row). Right does nothing. Return opens
`list box "Paste as"` with focus on `list item "lowercase" [72,428 172x28]`, the third row, at
the parent row's index; "Plain text" and "UPPERCASE" are above it. Escape closes both levels and
focus is on `list box "Item list"`. Panel "More" menu: "Help" and "Window" expand in place with
no expanded state, Escape returns focus to the item list and not to "More"; a second Escape
closes the Panel.
Fix: focus row 1 on keyboard open; a submenu starts on its row 1; Right opens and Left / Escape
close one level; return focus to the opener. Roles stay `list item` until Slint has menu roles.
Area: `crates/snipdeck-ui/ui/components/menu.slint`, `panel.slint`.

**M2. Selected, hovered and focused rows are hard to tell apart (blind-3 M14).**
Measured: light theme, Panel: selected fill (235,233,231) against the page (251,250,247) is
1.16:1 and equal to hover; only the 2 px bar (4,132,132), 4.34:1, marks selection. High
contrast: every selected row is (26,235,255); the keyboard-cursor row and a plain row carry the
same 1 px white border.
Fix: a selected fill of at least 3:1 against the page or a wider bar; in high contrast a 2 px
focus border in the system highlight-text colour on the cursor row only.
Area: `crates/snipdeck-ui/ui/theme.slint`, row components in `components/`.
![hc focus vs selected](blind4/coord-hc-focus-vs-selected.png)

**M3. Enter on a focused button in the Panel's new-item box saves the item instead of pressing the button.**
Repro: Panel, Ctrl+N, type `Hi {field:Name}, order ready.`, Tab x2 (kind radio "Template" is
checked by itself), Right ("Code"), Shift+Tab to `push button "Make it a template" [196,668 135x28]`,
Return.
Measured: the box closes, `label "Saved to Customer replies"`, new row
`list item "Hi {field:Name}, order ready." desc="Code"`. The button was not pressed.
Fix: Enter saves only while the text field has focus; on a focused button it activates the button.
Area: `crates/snipdeck-ui/ui/panel.slint` (quick box key handler), `controller/create_ctl.rs`.

**M4. Welcome: the "?" Help buttons do nothing.**
Repro: `start fresh --wipe`, go to the shortcuts step, focus a "Help: …" button, press Space,
Return, click it, hover it.
Measured: screenshot before and after identical (pixel diff none); no new node in the tree.
Fix: show the tip on press and on focus, or remove the buttons from the wizard.
Area: `crates/snipdeck-ui/ui/onboarding.slint`.
![help](blind4/coord-wizard-help-no-tip.png)

**M5. Symbols > Styles loses the typed text on a tab switch (audit-4 recent 4).**
Repro: Panel, Symbols, Styles, type a word, switch to a list tab and back.
Measured: the Styles text field is empty and the style rows show the placeholder again.
Fix: keep the Styles input in the controller state like the symbol search.
Area: `crates/snipdeck-ui/ui/symbols.slint`, `controller/symbol_ctl.rs`.
![styles](blind4/coord-styles-text-lost.png)

**M6. Parts of the Panel cannot be reached with Tab or arrows.**
Measured: Tab order from the list: Open Main window, Board, Search, New, More new options, Keep
Panel open, More, Close panel, `page tab "Email replies"`, Scroll right, All lists, Add list.
`page tab "Symbols"` and `page tab "Colours"` are never a stop (Ctrl+Tab only). Left from the
first list tab puts focus on the container `page tab list "Lists"` twice before it wraps; Right
from the last does the same. In Symbols the order is `entry "Search symbols"`, `list box
"Symbols"`, then "Open Main window": the kind tabs (All, Emoji, …, Styles) and the "Show all"
buttons are not stops.
Fix: put Symbols and Colours in the tab strip's arrow order, never focus the strip container,
and make the kind row one Tab stop with arrow keys.
Area: `crates/snipdeck-ui/ui/panel.slint`, `symbols.slint`.

**M7. The sidebar's keyboard cursor is invisible to a screen reader.**
Repro: Main window, Tab to the sidebar, Down x3.
Measured: a focus ring is drawn on "Trash" [418,385 216x28]; the tree still says focus
`list box "Navigation" [410,247 232x720]` and `selected` on "All items". Only Enter moves the
selection. Counts are a numeric value only (`list item "Trash" value=0.0`). This is the sidebar
form of the known list-row limit (H5), but here nothing at all changes in the tree.
Fix: with the H5 work, move the selection or an accessible focus with the cursor; put the count
in the name ("Trash, 0 items").
Area: `crates/snipdeck-ui/ui/main_window.slint` (navigation rail).
![nav](blind4/coord-nav-cursor.png)

**M8. Code items: the way out of the Tab trap is on screen only.**
Repro: edit a Code item, focus "Content", press Tab.
Measured: focus stays `entry "Content" [389,524 516x128]`; the line "Tab indents. Press Esc,
then Tab, to leave the field." is drawn under the field, and the tree has no node with that text
and no description on the entry.
Fix: set the hint as the field's accessible description.
Area: `crates/snipdeck-ui/ui/editors.slint`.
![hint](blind4/coord-code-tab-hint.png)

**M9. First run at 225 % scale: the Welcome window is cut and can start behind the Main window.**
Measured: Welcome [1,20 1260x1175] on a 1920x1200 screen; the "Also keep what I copy?" panel
[55,940 1125x184] runs under the button bar at y=1078 with focus on "Next" (blind-3 Low #6).
In 2 of 2 first runs at 225 % the Main window [1,20 1918x1175] was active and covered Welcome;
at 100 % Main overlaps Welcome by about 150 px. The stacking may be the X11 window manager:
unverified on Windows.
Fix: make the wizard page scroll when it does not fit; open Main only after the wizard closes
(or raise Welcome last).
Area: `crates/snipdeck-ui/ui/onboarding.slint`, `controller/onboarding_ctl.rs`.
![welcome](blind4/coord-225-welcome-question-cut.png)

**M10. Settings search only knows the current language.**
Repro: Settings, type "language", change Language to another one.
Measured: with Spanish chosen the page reads "Ninguna configuración coincide", the Language row
is gone from under the user and focus falls on "Abrir la guía del usuario (F1)". A user who
lands in a language they cannot read and types "language" finds nothing.
Fix: match the English names as well as the current ones; keep the row being edited visible.
Area: `crates/snipdeck-ui/ui/settings.slint`, `controller/settings_ctl.rs`.
![settings](blind4/coord-settings-search-language.png)

**M11. Dropdowns expose no value.**
Measured: `combo box "Language" [1691,993 200x28] {focusable}`, likewise "Text size", "Accent
colour", "Jump to a section", "List": no value, no expanded state.
Fix: set `accessible-value` to the current choice and `accessible-expanded` while open.
Area: `crates/snipdeck-ui/ui/components/` (combo box).

**M12. At 225 % scale the Edit window shrinks when "More options" is pressed.**
Repro: `start sample --scale 2.25`, Panel, Ctrl+E, press "More options" [684,911].
Measured: window "Edit item" 1260x1121 before, 945x855 after; "Save" at [1437,782 119x63]; the
"List" dropdown and the new options are no longer in the visible tree.
Fix: never size the window below its current size when a section opens; grow to the screen's
work area and scroll the rest.
Area: `crates/snipdeck-ui/ui/editors.slint`, editor window sizing in `controller/editor_ctl/open.rs`.

### Low

- **L1. Board button reads "Def…"** in the Panel header although the label needs 40 of 76 px.
  Fix: let the label use the button's free width. Area: `panel.slint`.
  ![header](blind4/coord-panel-header-default.png)
- **L2. "+N more" hides pins that would fit a scroll.** Four pins show two chips [52,460 117x28],
  [175,460 117x28] and "+2 more" [298,460 62x28]. Fix: three narrower chips, or a scrolling row.
  Area: `panel.slint`.
- **L3. Panel and Main item menus differ** (see table). Fix: one shared row list. Area:
  `controller/item_menu.rs`, `menu_texts.slint`.
- **L4. German leftovers** (see table). Area: `i18n` catalogues, `colour_words.rs`.
- **L5. Key names in shortcuts are half translated** (see table). Area: `shortcut_texts.slint`.
- **L6. Welcome: Escape goes one step back** (step 4 to 3 to 2) instead of offering to skip or
  doing nothing. Area: `onboarding.slint`.
- **L7. Trash opens with no row marked and the first Down marks row 2.** Rows before:
  none `selected`; after one Down: "Retry helper" (row 2). Fix: first Down marks row 1.
  Area: `main_window.slint`, `controller/main_ctl/items.rs`.
- **L8. Code items read as Text in the Trash:** `desc="Text"` and the "T" icon for "Retry helper"
  and "Recent customers", which are `desc="Code, Work · Code"` outside. Area: trash row model
  (`controller/views.rs`).
  ![trash](blind4/coord-trash-code-as-text.png)
- **L9. Colours: typing a value does not replace the old one.** Ctrl+Tab to Colours (focus
  `entry "Colour" [108,464 248x28]`), type `#ff8800`: field reads "#ff8800#2870d4", swatch
  unchanged. Fix: select all on focus. Area: `colours.slint`.
  ![colours](blind4/coord-colours-typed-prepended.png)
- **L10. The "Saved to …" toast covers the row just added:** toast [56,724 296x48] over the new
  row [52,710 304x56]. Fix: show it above the footer, or scroll the new row clear. Area:
  `panel.slint` (toast placement).
- **L11. Settings "Jump to a section" puts focus on a Reset button** (`push button "Reset Panel
  layout" [1843,247 48x24]`), not on the section heading or its first setting, so Enter there acts on Reset. Area:
  `settings.slint`.
- **L12. Symbols kind row: "Styles" [336,496 52x32] ends at x=388, past the Panel's right edge
  (364),** with no scroll cue. At 225 % "Characters" [472,306 180x72] ends at x=652 in a 639 px Panel,
  and the list tab "Email replies" [171,144 209x72] runs under "Scroll left" [378,153]. Area: `symbols.slint`, `panel.slint`.
- **L13. After Undo of a delete the selection is on row 2,** not on the restored row 1. Area:
  `controller/history_ctl.rs`.
- **L14. Nothing in the Main window shows how to get the Panel back** while the sidebar is
  expanded (only Commands > "Show Panel" and the Settings shortcut row). On Windows the tray and
  hotkey exist; unverified there. Area: `main_window.slint` toolbar.

- **L15. High contrast: Settings > Theme shows nothing selected and no reason.** Radios
  "Windows", "Light", "Dark" are `{checkable}` only (not checked, not focusable) and drawn like
  enabled ones. Fix: show them disabled with the line "Windows high contrast is on". Area:
  `settings.slint`.
  ![theme](blind4/coord-hc-theme-none-selected.png)
- **L16. Colours at 225 %: the hint overlaps the "Values as" dropdown.** `combo box "Values as"
  [18,891 270x63]` and `label "Click makes a swatch current · Shift+click copies it"
  [18,918 603x90]`: 36 px overlap. Area: `colours.slint`.

## Worked well

Named toolbar and icon buttons; search counts ("1 match in all boards"); palette position
("Show Panel, 1 of 4"); the fill-in dialog ("Name, Required", "This field is required"); Trash
and Undo toasts; the template paste message; monospace in Code kind; in the light theme the Main
list's focus ring (2 px, 4.62:1) is distinct from selection.

## Tester findings left out

Not repeated by the coordinator or not reproduced: P4's Windows-text-size 225 % findings (editor stays 608x700, icon sizes, header truncation, toast covering 61 % of the list), no highlight in high-contrast dropdowns, paste toast lasting about 3 s, Panel dark-theme selection 1.09:1, search highlighting only the first term (all P4); duplicate message cut mid-word (P1; a second save of the same text gave no message here); typo
search offering "Create" (P1); first click on "+" only showing a tooltip (P1); paste toasts in
two places (P1); two focus rings in Styles, no ring after the editor closes (P2); focus lost
after Ctrl+Right in Symbols (P2); "Sensitive" save failing with "Couldn't open the encryption
key" (build limit); "Daily backups to keep" not changing (P2: only in the sample library, which is read-only; on a real library 12 and + work); stale frames in the tree after a paste (P3, AT-SPI); dialogs with role
`panel` (P3). The testers' own reports are in `blind4/tester-p*.md`.
