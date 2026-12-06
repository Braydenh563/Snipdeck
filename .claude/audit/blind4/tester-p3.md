# P3 - blind screen-reader user, keyboard only - Snipdeck blind test (slot 3)

Method: navigation only by keyboard, `a11y-focus` and `a11y` (AT-SPI on the Linux build). Crops were taken
only afterwards as evidence. No mouse was used at all. `drive focus <id>` was used as a stand-in for Alt+Tab.
About 105 shell calls (well over 160 single driver commands), ~15 minutes of wall time.
General limit: I read the AT-SPI tree, not Windows UIA/NVDA/Narrator. Whether a label is a live region
(spoken on its own) cannot be seen in this tree: wherever I write "exposed", it means "present in the tree",
not "announced". The driver prints no text value for entries and combo boxes; see issue 6.
Three times the app quit under me (Escape on the Panel, twice; Alt+F4/Ctrl+W once). The brief lists this as
a build limit, so it is not reported as a bug, but see issue 20.

## 1. Tasks

| # | Task | Result | Shell calls | Notes |
|---|------|--------|-------------|-------|
| 1 | First run | partial | 10 | Controls and states fine; body text is not focusable, one paragraph missing, step change silent |
| 2 | Save a snippet (one line, several lines) | partial | 9 | One line: fine, "Saved to Getting started". Several lines: Enter silently changes meaning |
| 3 | Paste from the Panel, get back | partial | 4 | "Pasted “…” into Mail" exposed; focus lands on nothing; found my way back only through Ctrl+K "Show Panel" |
| 4 | Search | success | 2 | "1 match in all boards", "No matches in all boards", Esc leaves |
| 5 | Item menu and Panel overflow menu | partial | 7 | Usable; wrong roles, no first row on open, submenu opens on row 3, Esc closes everything |
| 6 | Template with a blank | partial | 9 | Enter on "Make it a template" saved the item as Code; then trapped by Tab in the Code editor. Fill-in dialog itself is good |
| 7 | Panel tabs (symbols, colours, styled text, recent) | partial | 13 | Symbols and styles are named; reaching the tabs is a puzzle; "Recent" in the Panel not found |
| 8 | Main window | partial | 10 | Toolbar names good, multi-select count good, Trash/Restore good; sidebar cursor invisible to the tree |
| 9 | Settings, Help/Tips | partial | 9 | Toggle, number field, radios good; every dropdown valueless; Jump lands on a Reset button |

Learnability: saving, searching, the command palette (Ctrl+K) and the fill-in dialog I could have found alone.
Symbols/Colours tabs, the symbol kinds (Ctrl+Right), leaving the Code field and the sidebar cursor I could not
have worked out by ear; I found them by reading the whole tree or by luck.

Hesitations: (a) after every arrow key in any list `a11y-focus` still said `list box "Item list"`; (b) after
pasting, "no focused element exposed"; (c) ten Tabs in the Code editor went nowhere; (d) Left from the first
list tab did nothing twice.

## 2. Issues

### 1. Lists never move focus to the row: focus sits on an empty list box, rows live in a sibling - major
Steps: `start fresh --wipe`, finish Welcome, `focus` the Panel, Down, Down, Up, End, Home.
After every key `a11y-focus` = `list box "Item list" [44,144 320x352] {focusable,focused,vertical}`. That list
box has no children. The rows are children of a second, sibling `list box "Items" [48,144 312x320]`; only
their `selected` state moves. Same in the Main window (`list box "Item list" [642,331 508x604]` +
`list box "Items" [646,331 500x604]`), Symbols grid (`list box "Symbols"` focused, rows in a nameless
`list box ""`), Trash. Rows carry no position ("n of m") except kaomoji ("smile, 1 of 74") and the palette.
Rows scrolled out of view are absent from the tree (sample Panel list: 5 of 7 rows present).
Not verified: whether Windows UIA gets selection events that a screen reader would speak instead.

### 2. Main-window sidebar: arrow keys move a cursor the tree cannot see - major
Steps: `start sample`, Main window, Tab to `list box "Navigation"`, Down x3.
Tree after each key: focus = `list box "Navigation" [410,247 232x720]`, selected = `list item "All items"`.
Screen (nav-cursor.png): a focus ring is on "Trash" [418,385 216x28]. Only Enter changes anything (window title
becomes "Trash - Work - Snipdeck"). Counts are exposed only as a numeric value (`list item "Trash" value=0.0`),
not in the name. No shortcut found to move between panes: F6 did nothing, Item list to Navigation is 17 Tabs.

### 3. Panel new-item box: Enter on a focused button saves the item instead of pressing the button - major
Steps: `start sample`, focus Panel, Ctrl+N, type `Hello {field:Name}, order {field:Order} is ready.`, Tab, Tab
(focus `radio button "Template"` checked: the kind switched itself), Right (now "Code"), Shift+Tab x1 more to
`push button "Make it a template" [196,668 135x28]` (shown next to `label "This has a blank to fill in."`), Return.
Result: the editor closed, toast `label "Saved to Email replies"`, item saved as
`list item "Hello {field:Name}, order {field:Order} is ready." desc="Code"`. The button was not pressed.
Not verified: Space on that button.

### 4. Code items: Tab is trapped in "Content"; the way out is on screen but not in the tree - major
Steps: after issue 3, Ctrl+E (window "Edit item"), Tab x10.
Focus stays `entry "Content" [389,524 516x128]` (each Tab inserts 4 spaces). The screen shows, under the field,
"Tab indents. Press Esc, then Tab, to leave the field." (codetrap.png). That sentence is not in the a11y tree:
the entry has no description and no label with that text exists in `frame "Edit item"`. Esc then Shift+Tab
does work (lands on `radio button "Code"`), nothing is exposed when Esc flips the mode.

### 5. Panel new-item box: Enter silently stops saving after Shift+Enter - minor
Steps: `start fresh`, focus Panel, Ctrl+N, type "Dear team", Shift+Return, type "see below", Return.
Nothing is saved; a line is added. A new `label "Enter adds a line. Ctrl+Enter saves." [56,677 296x18]`
appears and the button's description changes from "Add (Enter)" to "Add (Ctrl+Enter)" (multiline.png). The
focused `entry "New item"` has no description, so nothing tells a screen-reader user in the field.
Also: the body field is named "New item" (the same as the "New item" command), not "Text" or "Content".

### 6. Every dropdown is exposed without its value or expanded state - major
`combo box "List" [1375,599 516x28] {focusable}` (editor; screen shows "Email replies"),
`combo box "Jump to a section"`, `"Panel opens"`, `"Accent colour"`, `"Text size"`, `"Language"`,
`"Clicking an item"`, `"Dock to"` (Settings), `"Values as"` (Colours; screen shows "HEX"). None has a value or
an expanded/collapsed state in the tree, closed or open. The open list is fine
(`list item "Getting started" {checkable,checked,focused,selected}`). "Sort by" is a push button whose
current value "Manual" is only a child label. "Text tools" and "More options" in the editor are disclosure
rows exposed as plain push buttons without expanded state.
Not verified: text entries also print no value in this driver (`entry "Colour"`, `entry "HEX"`), so I could
not tell whether that is the tool or the app; spin buttons and sliders do print values.

### 7. Menus are list boxes; submenu opens on the wrong row; Escape closes everything - major (roles) / minor
Steps: `start fresh`, focus Panel, Down x3, Menu key.
- `list box "Item actions" [68,368 225x416] {focusable,focused}` with `list item "Use" desc="Enter"` ...: no
  menu / menu item roles. On open no row is focused (focus = the list box) in the Panel; in the Main window
  Trash the same menu opens with `list item "Restore" {focused,selected}`: inconsistent.
- Rows that open a submenu ("Paste as…", "Colour", "Move to list…", "Window", "Help") have no has-popup or
  expanded state; "Sensitive" has no checked state.
- Down, Down, Down to "Paste as…", Right: nothing. Return: `list box "Paste as"` opens with focus on
  `list item "lowercase" [72,428]`, the third row, the same position as the parent row; "Plain text" and
  "UPPERCASE" above it are skipped.
- Escape in the submenu closes the whole menu (focus = `list box "Item list"`), not one level.
- Panel overflow menu (`push button "More"`, Return): `list box "Panel menu"`; rows "Nothing to undo",
  "Nothing to redo", "Paste stack (mark items)" show no disabled state (they only lack `selectable`); Down
  skips them to "Commands…". "Window" expands in place ("Dock to the left edge", "Move panel (arrow keys)",
  "Resize panel (arrow keys)") with no expanded state, and "Help"/"Quit" drop out of the tree. Escape returns
  focus to the Item list, not to the "More" button that opened it.
Not verified: whether disabled state is exposed on Windows; the driver prints only positive states.

### 8. After a paste the focus is on nothing, and hidden windows stay in the tree - major
Steps: `start fresh`, focus Panel, select a row, Return.
Windows: the Panel disappears; a 282x40 window titled "Snipdeck" is ACTIVE; `a11y-focus` =
"snipdeck: no focused element exposed". The message is there:
`label "Pasted “Right-click for more” into Mail" desc="Done" [75,93 282x40]`, three times (toast window,
Main window, hidden Panel). Six seconds later, with both gone from `windows`, the tree still holds
`frame "Snipdeck" [44,360 320x480]` (the hidden Panel, all its rows) and `frame "Snipdeck" [75,93 282x40]`
with the stale "Pasted…" label. Three frames share the name "Snipdeck".
Getting back: nothing says how. I used Ctrl+K in the Main window, typed "panel", `list item "Show Panel"
desc="Control Shift Y"`, Return. In `start sample` the Panel stayed open after a paste (different setting).
Not verified: the global shortcut (not available in this build).

### 9. Panel tab strip: Symbols and Colours unreachable with Tab or arrows; focus lands on containers - major
Steps: `start sample`, focus Panel, Tab to `page tab "Email replies"`, Right, Left, Left, Left, Left.
Focus: "Addresses", "Email replies", then `page tab list "Lists"` (the container) twice, then wraps to
`page tab "Code"`. `page tab "Symbols" [52,424 32x32]` and `page tab "Colours" [86,424 32x32]` sit outside
the tab list and are never a Tab stop (Close panel goes straight to the first list tab). Only Ctrl+Tab reaches
them (the tab list description says "Left and Right or Ctrl+Tab switch the tab"), and then focus is on
`page tab list "Lists"` (Symbols selected) or on `list box "Colours" [204,632 0x0]`, never on the tab.
"Scroll left" / "Scroll right" are Tab stops of no use to a keyboard user.

### 10. Symbols: invisible Tab stop; kinds and "Show all" unreachable; no result count - major
Steps: `start sample`, focus Panel, Ctrl+Tab until Symbols.
- `list box "Symbols" [204,632 0x0] {focusable}` is a real Tab stop with zero size (also "Colours" 0x0).
- `page tab list "Kinds of symbols"` (All, Emoji, Kaomoji, Icons, Characters, Styles) is not in the Tab order
  (order: Add list, 0x0 list box, "Search symbols", grid, "Open Main window"). Ctrl+Right on the 0x0 stop
  did change the kind (All to Emoji); nothing says so. Three buttons are all named "Show all" and are not
  Tab stops.
- Type "arrow" in "Search symbols": no count and no "no matches" text in the tree (item search has both).
- Good: every emoji and icon has a name ("heart with arrow", "acorn"); styles read "Bold: 𝐇𝐞𝐥𝐥𝐨". Two
  kaomoji share a name ("smile, 1 of 74", "smile, 3 of 74"). Styles hint says "then click a style".
- `page tab "Styles" [336,496 52x32]` lies beyond the window's right edge (window ends at x=364).

### 11. Colours: one Tab stop exposes nothing; 2-D slider value is the wrong quantity - minor
Steps: Colours tab, Tab through: "Picker", radio "Square"/"Wheel", sliders, `combo box "Values as"`, Tab.
`a11y-focus` = "snipdeck: no focused element exposed", and no focus ring is visible in colours-nofocus.png;
the next Tab is `entry "HEX"`. Sliders are otherwise good: `slider "Hue" desc="215 degrees" value=215.0`,
`slider "Brightness" desc="82 percent"`, `image "#286cd1, near royalblue"`. But
`slider "Hue and saturation" desc="Hue 216 degrees, saturation 81 percent, brightness 83 percent" value=83.0`:
the numeric value is brightness, which this slider does not change. Footer text is mouse-only:
"Click makes a swatch current · Shift+click copies it". Swatches below were not reached (not verified).

### 12. Welcome: body text not focusable, one paragraph not exposed, step change silent, odd Tab order - major
Steps: `start fresh --wipe`.
- All explanatory text is `panel "…" desc="…"` or `label`, none focusable; Tab visits only Next, Skip and the
  controls. Tab order is Next, Skip, then the content above them.
- Step 3 screen text "Pick how the panel sits. You can change this any time in Settings, along with the other
  edges, hiding when you switch apps and the taskbar button." (welcome3.png) is missing from the tree (gap
  between `label "Where the panel sits" [25,640 512x26]` and the radios at y=728).
- Pressing Next leaves focus on `push button "Next"`; the window title stays "Welcome to Snipdeck"; only
  `label "Step 2 of 5"` changes. On step 5 the button under focus becomes "Get started".
- Good: radios `"Yes"`/`"No"`, `"Floating"`/`"Docked to the right"` with checked state and descriptions,
  arrows work; toggles report `pressed`; shortcut buttons read `desc="Ctrl+Shift+Y. Press Delete to clear it."`
  and the test status is a label "Open the picker: Press the shortcut now".
- Toggles have no description of their own (it is on the parent panel).

### 13. Welcome step 4: "Help: …" buttons do nothing from the keyboard - minor
Steps: step 4, Tab to `push button "Help: Start with Windows" [147,720 24x24]`, Return (also Space).
No new node in the tree and nothing new on screen 1 s later (welcome4-help.png shows only the focus ring).
In Settings the same kind of button works: Return on "Help: Leave delay" adds
`label "How long the pointer stays off the open Panel before it tucks away, from 0 to 5000 milliseconds."`
(a loose label, not tied to the button; no expanded state).

### 14. Settings "Jump to a section" puts focus on the section's Reset button - minor
Steps: `start sample`, Ctrl+, , Tab, Return, Down x3 ("Opening the Panel"), Return.
Focus = `push button "Reset Opening the Panel" [1843,247 48x24]`. The name does tell me the section, but the
first thing under my finger is Reset, and its y=247 is the top edge of the Settings frame [1279,247 640x760],
above the search box at y=287 (not verified whether it is visible there).
Also: no Close button in Settings; with a help tip open Escape had to be pressed twice.

### 15. Dialogs and overlays have role "panel" - minor
`panel "Delete for good?" desc="The selected item is deleted for good. This can't be undone." [410,247 1100x720]`,
`panel "Commands" [410,247 1100x720]`. No dialog/alert role; the rest of the window stays in the tree.
Good: focus goes to `push button "Cancel"` in the delete confirmation.

### 16. Trash: row buttons not reachable by Tab; details pane contradicts the selection - minor
Steps: `start sample`, select two rows (Down, Down, Shift+Down: `label "2 selected"`), Delete
(`label "Moved 2 items to the Trash"`), Ctrl+K "trash" Return, Down.
Row buttons `push button "Restore" [1032,419 32x32]`, "Copy", "More" exist but Tab from the list goes to
"Resize detail pane". Menu key gives "Restore" / "Delete for good…" and works (`label "Restored 1 item"`).
With `label "1 selected"` the details pane says `label "Select an item to see its details."`; no deleted date
or days left is exposed for a Trash row.

### 17. Help window: arrow on the section switch throws focus away; shortcut list not reachable - minor
Steps: Ctrl+K "tips" Return (window "Help", focus on the frame), Tab (`radio button "Tips"` checked), Left.
"Shortcuts" becomes checked and focus jumps to `entry "Search the keyboard shortcuts"`, so the group cannot be
arrowed through. Tab from that entry: "no focused element exposed". Shortcut rows are
`panel "Show or hide the Panel" desc="Control Shift Y"`, tips are `panel "…" desc="…"` with a
`push button "Try it: …"`: readable text, none focusable; tip pictures have no node at all. F1 did nothing
in Settings.

### 18. Toasts and status lines are plain labels; toast buttons not in the Tab order - minor
`label "Saved to Getting started" desc="Done"` with `push button "Undo"`, "Edit", "Dismiss". Tab from the list
went to "Open Main window", not to Undo. The same toast is in the tree once per window (Panel and Main).
Not verified: live-region behaviour.

### 19. Hover tooltips stay in the tree as stray labels - polish
`label "Right-click for more\nRight-click a card, or press the Menu key…" [473,623 845x40]` under the Main
frame during the whole fresh session; `label "Close panel (Esc)" [245,424 111x24]` and `label "Add list"`
under the Panel after focus passed those buttons.

### 20. Escape on the Panel list closes the Panel with no warning - minor (build quits; on Windows it would hide)
Steps: `start fresh`, focus Panel, Escape (twice it followed an Escape that had just closed a menu).
`windows` prints nothing and the tree is gone ("no accessible applications on the bus"); app.log is empty.
One Escape too many after a menu or search loses the window. Not verified on Windows.

### 21. After saving in the Main window nothing is selected - polish
Steps: `start fresh`, Main window, Ctrl+N, text, Ctrl+Return. `label "Saved to Snippets"`, focus = Item list,
no row has `selected`; the first Down selects row 2 ("Shift+click to copy"), so row 1 was the silent cursor.
The new row is last, not selected.

## 3. Worked well
- Every toolbar and icon button I met has a name, often with its shortcut: "Collapse sidebar (Ctrl+B)",
  "Commands (Ctrl+K)", "Keep Panel open", "Hold to reveal", "Clear the shortcut for Paste next".
- Search: `label "1 match in all boards"`, `"No matches in all boards"`, `"Nothing matches “zzqq”."`.
- Command palette: `label "Show Panel, 1 of 4"` updates with the arrows; it was my rescue everywhere.
- Fill-in dialog: `entry "Name, Required"`, after an empty Ctrl+Enter `desc="This field is required"`, focus
  on the first empty field, live preview label "Hello Sam, order A-17 is ready.".
- Multi-select count ("2 selected"), "Moved 2 items to the Trash", "Restored 1 item", "7 items".
- Settings: toggles report `pressed`, `spin button "Hover delay" desc="From 0 to 2000" value=150.0` with
  named step buttons, radios with checked state, descriptions on each row.
- Sensitive item: `desc="Sensitive, Hidden. Hold Space to reveal."`, body shown as bullets.

## Evidence files (reports/p3/)
welcome3.png, welcome4-help.png, multiline.png, codetrap.png, colours-nofocus.png, nav-cursor.png, fill-error.png
