# P2 report: blind, screen-reader user, keyboard only (slot 2)

Session 21:52-22:14 UTC, about 140 driver calls. Navigation was by keyboard plus `a11y-focus` / `a11y` only; the eight crops in `p2/` were taken afterwards as evidence. No mouse was used (never forced to).
Caveat for every "state not exposed" claim below: I only see what the driver prints (role, name, desc, states, value, bounds). It never printed a text value for an entry, nor an "expanded", "has popup", "disabled" or "showing" state for anything, so those may be driver limits; each such item is marked (driver?).

## 1. Tasks

| # | Task | Result | Actions | Notes |
|---|------|--------|---------|-------|
| 1 | First run | partial | ~22 | All five steps are in the tree with good names/descriptions; choices have checked state. But the wizard is not the active window on first run, a step change is silent, and I skipped the wizard by accident once (Skip sits right after Next in Tab order). No tour/checklist afterwards; only a Panel hint and the "Getting started" sample items. Shortcut key names are spoken ("Ctrl+Shift+Y", Help > Shortcuts "Control Shift Y"). |
| 2 | Save snippet + code snippet (Panel) | partial | ~14 | Text snippet: easy (Ctrl+N, type, Enter; toast "Saved to Getting started"). Code: lost two items because Enter saved a one-line code item and my next line was typed into the search box. Full editor (Main window Ctrl+N) is good: Content desc "Tab indents. Press Esc, then Tab, to leave the field." and it works. |
| 3 | Paste | success | 3 | Toast 'Pasted “Shift+click to copy” into Mail' desc "Done" in a small toast window that becomes active. |
| 4 | Item menu + Panel overflow menu | partial | ~9 | Focus lands on a row; no submenu/expanded state; Escape closes the whole menu; Panel menus return focus to the list, not the button. |
| 5 | Paste stack | success with issues | ~16 | State is spoken very well: 'Paste stack, item 2 of 3, next: Try a template, into Mail. Press Ctrl+Shift+U in your app to paste the next item'. Back/Restart/Clear give weak or no confirmation. Found only through the Panel hint; the Main window item menu has no "Add to paste stack". |
| 6 | Fancy Unicode text | success with issues | ~8 | Found under Symbols > Styles (guessed). Rows are named "Bold: 𝐇𝐞𝐥𝐥𝐨 𝟏𝟐" desc "Style". "Paste as…" in the item menu has 9 named formats but no result preview. |
| 7 | Colours / palettes | partial | ~22 | Swatches named with value ("#2870d4, near royalblue"). Palette created, opened, exported; but no name was asked, the colour count is not spoken, the confirmation is only "Copied". |
| 8 | Main window | partial | ~14 | Toolbar names good, command palette very good ("Show Panel, 1 of 4"). Sidebar: counts not in names, cursor row not exposed. Dropdowns have no value / open state (driver?). |
| 9 | Boards | success with issues | ~14 | Create, delete (question for a non-empty board, focus on Cancel), Trash, restore all work and are announced in the window I was in. Focus is lost after every action in Manage boards. |
| 10 | Settings | success with issues | ~20 | Date choices carry an example; errors are in the field description; backups listed with date and size. Custom pattern has no preview; deleting a backup gives no confirmation and drops focus. |
| 11 | 30,000+ characters | success | 6 | Pasted 36,689 characters. Editor label: "This text is 35 KB. It opens a part at a time, so typing stays fast; all the parts are saved together." List name is cut to the first 30 words (about 230 characters); details say "Only the start is shown." with "Show all" / "Open in viewer". |

Learnability: paste stack, palettes and styles were each found without help, but only because of the one-line Panel hints; "Add to paste stack" would not be found from the Main window. The Colours and Symbols tool tabs are reachable only with Ctrl+Tab (not Tab).

Not testable here: global hotkeys (the wizard "Test" only got as far as "Press the shortcut now"), tray icon, text landing in another app, system clipboard into the app ("Save from clipboard" answered "Nothing to capture: select or copy text first" after `clip`; Ctrl+V into a text field did work), file dialogs for the three palette "Export as …" entries, "Open the user guide (F1)" ("Couldn’t open the link").

## 2. Issues

### 1. Focus is dropped after many actions ("no focused element exposed") - major
Seen seven times; each time the next Tab starts from the top of the window or the screen reader has nothing to read.
- `start fresh --wipe`, finish wizard, Ctrl+, , search "backup", Tab to "Delete the backup of …", Enter, Enter again: `a11y-focus` = "snipdeck-app: no focused element exposed"; next Tab = entry "Search settings".
- Same Settings panel: "Restore the backup…" then Cancel: no focus.
- Ctrl+K "manage boards" Enter: window "Manage boards" opens with frame {active,focusable,focused} and no focused element. After "Move board Default down" and after "Delete board Work": no focus.
- Help window opened from wizard "See the tips": no focus.
- Panel > Colours tab, Ctrl+S: no focus. Panel paste stack "Clear": no focus.
- Panel > Colours: one Tab stop between combo box "Values as" and entry "HEX" exposes nothing at all.
Not verified: whether a real Windows screen reader recovers by itself.

### 2. First run: the wizard is not the active window, and step changes are silent - major
`start fresh --wipe` (twice): `windows` shows `"All items - Default - Snipdeck" ACTIVE` and `a11y-focus` = list box "Item list" [233,104 508x604] while frame "Welcome to Snipdeck" [680,308 560x599] is only {focusable}. A blind user starts in the Main window behind the wizard. After Next, focus stays on push button "Next" [1164,855 52x28]; the new "Step 3 of 5" / "Where the Panel sits" labels are not focused, so nothing new is read. Tab order is Next, Skip, then the step's controls (Skip [704,855] is one Tab after Next); I skipped the whole wizard by one miscounted Shift+Tab, with no question asked. Could not verify whether the active-window order is a driver start-up artefact.

### 3. Panel quick form, Code kind: Enter saves the item, the newline hint appears too late - major
`start fresh`, Panel, Ctrl+N, Tab Tab Right Right Right (radio "Code" checked), Shift+Tab Shift+Tab (entry "New item"), type `aa`, Enter. Result: item saved, toast "Saved to Getting started"; button was `"Add item" desc="Add (Enter)"`. The label "Enter adds a line. Ctrl+Enter saves." [1432,677 296x18] and `desc="Add (Ctrl+Enter)"` only exist once the text already has a line break (after Shift+Enter). The label is not the entry's description. After the unexpected save, my next line went into the search box (focus = entry "Search items", footer "Enter creates “print(i)” in Getting started"). Tab in this form moves to "Title (optional)" (no indent, no hint); the full editor does it right. Evidence: `p2/t2_code_enter.png`.

### 4. The Colours tool tab disappears from the accessibility tree - major
At first start the Panel has `page tab "Symbols" [1428,424 32x32]` and `page tab "Colours" [1462,424 32x32]`. After the first paste, and for the rest of the session, only "Symbols" is listed although the palette icon is still drawn (`p2/t7_colours.png`, `p2/t7_palette_header.png`). While the Colours page is open no page tab has "selected", so nothing says which page I am on. Both tool tabs are outside `page tab list "Lists"` and are not Tab stops; only Ctrl+Tab reaches them.

### 5. Hidden and dead windows stay in the tree - major (driver?)
After a paste the Panel is gone from `windows`, but `frame "Snipdeck" [1420,360 320x480] {focusable}` with its whole content stays. The toast window `frame "Snipdeck" [834,952 276x40]` keeps `label "Pasted “Shift+click to copy” into Mail"` for the rest of the session, long after it vanished. Three frames are named "Snipdeck" or share it (Panel, toast). Each toast is also duplicated in every open window (e.g. "Saved to Getting started" at [332,660 310x40] in the Main window and [1432,724 296x48] in the Panel; "Pasted…" in three places). No "showing/visible" state printed, so I cannot tell whether a screen reader would skip them.

### 6. Paste stack: Back, Restart and Clear are not confirmed - minor
Panel with 3 stacked items, "Keep Panel open" on. "Back": the bar changes to "item 2 of 3" but the only toast is "Tip: Paste previous has no shortcut yet. Set one in Settings > Shortcuts."; nothing says whether anything was pasted (button desc says "Paste the previous item again"; Settings says "Steps the paste stack back one item"). "Restart": no toast; button renames to "Restart: You are at the first item". "Clear": bar disappears, no toast, focus lost. The paste toast after "Paste next" does not include the position. The first button is "Clear" before any paste and "End stack" [1662,784 70x24] after one. Disabled "Back: You are at the first item" is skipped by Tab, so that explanation is never reached. Command palette "stack" finds only "Paste next item, 1 of 1". "Add to paste stack" exists in the Panel item menu only; the Main window "Item actions" menu (12 rows) lacks it, as well as Rename, Colour and Sensitive.

### 7. Palettes: no name asked, no count, vague confirmation - minor
Panel > Colours > "Save to…" > "New palette…" (with ellipsis): creates "New palette 1" at once, toast "Saved to New palette 1". I typed the name "Brand" expecting a name field; the text went into entry "Colour", which then said `desc="Not a colour. Try #28cfd4"`. Opening the palette: `page tab "New palette 1" … selected`, then `unknown "" [1420,456 320x32]` (the swatch strip, unnamed, no role) holding "Palette actions"; the number of colours is not spoken anywhere. "Palette actions" > "Copy all as CSS variables": toast is just "Copied" (not what, not how many). Formats offered: HEX, CSS variables, SCSS, JSON, Tailwind, comma-separated; export PNG, GIMP .gpl, .txt. "All lists" menu shows "Snippets" as selected while the Colours page is open, and does not say which entries are palettes. Clipboard content could not be verified (build limit).

### 8. Menus: no submenu or expanded state, Escape closes everything, focus not returned in the Panel - minor
Main window, Down, Menu: list box "Item actions", focus on `"Use" desc="Enter"`. "Paste as…" has nothing marking it as a submenu; Right does nothing; Enter replaces the menu by list box "Paste as…" [265,217 240x232] with focus on the container; Escape closes both levels. Panel "More" > "Window": rows "Dock to the right edge", "Move Panel (arrow keys)", "Resize Panel (arrow keys)" are inserted inline, "Window" has no expanded state, and "Help"/"Quit" drop out of the tree. Panel menus put focus back on list box "Item list", not on the button that opened them (the Main window "View" and "Sort by" menus do return to their button). Panel menu opens with focus on the 4th row "Commands…". The menu name "Item actions" does not include the item. (expanded/has-popup: driver?)

### 9. Disabled controls: no disabled state, and their reasons cannot be reached - minor (driver?)
Disabled things print as plain {focusable}: menu rows "Move up", "Move down", "Group…", "Nothing to undo", "Paste stack (mark items)"; buttons "Move board Default up", "Clear board Work" desc "The board has no items", "Delete board Default" desc "Snipdeck always keeps the default board", and "Restore" in the backup panel when there is "Nothing new to import". Tab skips them all, so the helpful descriptions are never heard.

### 10. Dropdowns expose neither value nor open state - minor (driver?)
`combo box "Date format" [1401,169 320x28] {focusable}`, "Date and time format", "Values as", "Scheme", "List", "Jump to a section": no value. The popup is `frame "" ` (unnamed). Button-style dropdowns keep the value in a child label only: `push button "Sort by"` + `label "Name"`, `push button "Board: Default"` is the good pattern. Inside the popups the current row is {checkable,checked}, which is good; unchecked rows lack "checkable".

### 11. Sidebar: counts not in the names, cursor row not exposed - minor
`list item "All items" [9,68 216x28]` with separate child `label "5"`. With focus on list box "Navigation", Up/Down move a cursor but no row changes state ("Trash" stays the only {selected} row until Enter). "Sidebar width" slider [221,20 24x720] is a Tab stop between Help and Search. "Board: Default" and "Collapse sidebar (Ctrl+B)" were never reached by Tab in my passes.

### 12. Settings details - minor
- Custom date pattern: a wrong code gives `desc="%Q is not a date or time code."` (good); a valid pattern `%d.%m.%Y %H:%M` gives no example at all, in the tree or on screen (`p2/t10_custom_pattern.png`), while the preset rows have one ("Long: 12 December 2026 22:06").
- Spin button "Daily backups to keep" desc "From 1 to 60": select all, type 99: value becomes 9.0 with no message.
- Deleting a backup: good two-step ("Press again to delete the backup of 2026-12-12 for good"), then no toast and no focus.
- "Help: …" buttons only repeat the panel description as a floating label; no pressed/expanded state.
- Search results: no count spoken.
- Help radio group: Left from "Tips" selects "Shortcuts" and throws focus into entry "Search the keyboard shortcuts".

### 13. Styled text - minor
Symbols > Styles: Enter on a style row moves focus to entry "Text to restyle" with no announcement of the change. The hint "Select part of it, then click a style to rewrite that part." is mouse wording. "Paste all" answers "Pasted into Mail" without saying what. Nothing warns that such letters are read badly or not at all by screen readers, and "Bold italic: 𝑯𝒆𝒍𝒍𝒐 12" leaves digits unstyled without saying so. Evidence: `p2/t6_styles.png`. Also here: two buttons both named "Show all", a nested `list box ""`, `image ""` inside every emoji cell.

### 14. Polish
- Typing while a button has focus is sent to a text field (Panel search, Colour entry, "Text to restyle").
- Kind order differs: Panel form Text, Link, Template, Code; full editor Text, Code, Link, Template, Image, File.
- Two list boxes per list ("Item list" and "Items"); "Alt+1" shortcut labels are not in the row names.
- "Manage boards" window is 420x1175 on a 1200 px screen for two rows; "Close" sits at y=1151.
- "Restored 1 item" for a board (no name); "Board saved" does not name the board; saving an item while in Trash says "Saved to Getting started" and stays in Trash.
- 35 KB note in the editor is in the tree at [1125,456 516x48] but hidden behind the footer on screen (`p2/t11_longtext_editor.png`).
- "Day first: 12/12/2026" and "Month first: 12/12/2026" were identical on the test day.
- Dialog-like panels ("Discard your changes?", "Delete board Personal?", "Commands") have role panel.

## 3. Worked well
- Names and descriptions are thorough: "Delete board Work", "Restore the backup of 2026-12-12 22:08:13", "Clear the shortcut for Open the Picker", contrast rows ("On white: 4.81 to 1. AA text pass. …"), sliders with spoken values ("Hue" desc "215 degrees").
- Paste stack bar text and the ", paste stack, number 2" suffix on rows.
- Command palette: result count label, shortcut read as "Control Shift Y".
- Errors land in the field description; destructive questions focus Cancel / "Keep editing"; toasts carry Undo.
- Full editor: "Tab indents. Press Esc, then Tab, to leave the field." and it is true.
- Trash row for a board: "Work, Board. Restoring it brings back its lists and items."
