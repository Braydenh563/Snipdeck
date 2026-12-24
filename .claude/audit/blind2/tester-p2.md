# P2 report: keyboard-only user with a screen reader

Slot 2. Input: `key` and `type` only (`focus <id>` used once per new window as Alt+Tab). "Ears": `a11y-focus`
after each move, `a11y` for the tree. Runs: `start fresh --wipe` (twice), `start fresh`, `start sample`.
Budget note: I went well over the 150-call guide (roughly 330 driver invocations, because every key press
was followed by an `a11y-focus`); elapsed app time was short (about 10 minutes).

What I could not verify anywhere: whether a real screen reader *speaks* a change (live-region / event
behaviour). I can only see roles, names, states and where focus is reported. Wherever I say "not announced"
I mean "nothing in the tree marks it as an alert/status and focus did not move to it".

Measured once and used throughout: focus ring = 2 px of rgb(40,112,212), 2 px gap. Contrast of the ring:
4.35:1 on window background rgb(245,243,241); 4.62:1 on card background rgb(251,250,247); 3.76:1 against the
dark "Next" button rgb(23,22,19); 4.28:1 against the pressed-toggle fill rgb(235,242,254). All pass 3:1.
Ring visibility itself is good; the problems are below.

---------------------------------------------------------------------------------------------------

## 1. Tasks

| # | Task | Result | Actions (approx.) |
|---|------|--------|-------------------|
| 1 | First run (Welcome, 5 steps) | partial success | 45 (two passes) |
| 2 | Save a snippet from the clipboard | partial: feature could not be tested here; typed instead | 25 |
| 3 | Paste through the Panel | success, with a scare | 20 |
| 4 | Find a snippet by search | success | 6 |
| 5 | Own list + tag on an item | success, one real detour | 25 |
| 6 | Template with a fill-in field, used once | success | 20 |
| 7 | Settings, Help, Main window, Symbols, Colours | partial | 80 |

### Task 1 - First run
- Hesitated at once: after `start fresh --wipe` the Welcome window was not the active window. Focus was in the
  small Panel behind it (`list box "Item list" ... {focusable,focused}`), so my first keys would have gone
  to the Panel. I had to Alt+Tab (`focus`) to Welcome, and then nothing in it had focus
  (`snipdeck: no focused element exposed`).
- First pass I pressed Return on "Skip" by mistake: on step 2 I had set a shortcut for Quick capture, which
  inserted a new "Test Quick capture" button into the Tab order, so my count to "Next" was one short and I
  landed on Skip. Skip closes the whole wizard with no confirmation. I wiped and went again.
- Second pass reached "Get started". Steps are named well ("Step 3 of 5", "Where the panel sits").
- Expected: focus moves to the new step's heading on Next. Happened: focus stays on "Next"; the step
  text above it changes silently.
- Learnable without help: yes, once in the window. The shortcut recorder is well described
  (`desc="Ctrl+Shift+Y. Press Delete to clear it."`, then `desc="Press the new shortcut"`).

### Task 2 - Save a snippet from the clipboard
- New > "Save from clipboard" found on first try by keyboard (Tab to "New", Return, Down, Return).
- Result both times: toast `label "Nothing to save. Copy some text first."`, even though `clipget` returned
  my text (also after copying inside the app with Ctrl+A, Ctrl+C in the New item box). Per the brief this is
  the test build not seeing the clipboard: "could not test here".
- Workaround worked: Ctrl+N, type, Return. Toast `label "Saved to Getting started" desc="Done"` with Undo /
  Edit / Dismiss buttons that are reachable with Tab. New item became the selected item.
- Learnable: yes.

### Task 3 - Paste through the Panel
- Arrow to the item, Return. First time the Panel vanished completely (`windows` printed nothing) with no
  message that I could read before it went; in this build I could not get it back and had to `start` again.
  (Probably normal "hide after paste" behaviour; the brief warns about it.)
- With "Keep Panel open" pressed, Return gave `label "Pasted into Mail" desc="Done"`. Alt+6 also pasted.
- While arrowing, the screen reader focus never leaves the container: every Up/Down/End reports
  `list box "Item list" [...] {focusable,focused,vertical}` (issue 1).
- Learnable: yes for the action; I would not know which item I am on.

### Task 4 - Find a snippet by search
- Ctrl+F puts focus in `entry "Search items"` with a helpful description of the query syntax. Typing
  "regards" gave `label "1 match in all boards"` and the match was preselected; Return pasted it.
  Escape clears, second Escape closes search and focus returns to the Item list. `tag:urgent` also worked.
- Learnable: yes (button is named "Search (Ctrl+F)").

### Task 5 - Own list + tag on an item
- List: Tab to "Add list", Return, type "Work replies", Return. Focus returned to "Add list". Good.
- Tag: Menu key on the item > "Tags…" > "New tag…". Expected a small "tag name" box. Got the full
  "Edit item" window with focus in `entry "Content"` and no tag field in sight; tags are under a collapsed
  "More options" button, 3 Tabs + Return, then 4 more Tabs to `entry "New tag"` (issue 5).
- After saving, nothing in the Panel item's accessible name says it has a tag.
- Learnable: the Menu key hint is in the tab description and the tutorial card; the tag field is not.

### Task 6 - Template with a fill-in field
- Guessed `Hello {name}, ...` with kind Template. The app opened the full editor and put a very good
  message in the field's description: `This template can’t be read: unknown placeholder “{name}”, did you
  mean “{field:name}”? Placeholders are {field:Name}, {field:Name|default}, {choice:Name|a|b}, ...`.
  Fixed it, Ctrl+Enter saved.
- Using it: Return opens "Fill in template" with focus in `entry "name, Required"`, a live Preview label
  (`"Hello Sam, your ticket is closed."`), Return pastes, focus returns to the Item list.
- But the "Pasted into Mail" confirmation comes at the wrong moment (issue 3).
- Learnable: yes, thanks to the error text.

### Task 7 - Settings, Help, Main window, Symbols and Colours
- Settings (Ctrl+, or More > Settings…): opens with no focused control; Escape does not close it; there is
  no Close/Done button; Ctrl+W closed it. "Jump to a section" works but is silent while arrowing.
- Help: F1 / More > Help > "User guide" gives only `label "Couldn't open the link" desc="Warning"`
  (external link: could not test here). Ctrl+/ opens the in-app Help window (Troubleshoot, About,
  Shortcuts, Tips); Escape closes it and focus returns to the Panel list.
- Main window (sample library): "Open Main window" works; same container-focus problem in its list.
- Symbols and Colours: NOT reachable with Tab, and Left from the first list tab moves selection to them
  while focus is still reported on "Getting started". Ctrl+Shift+Tab reaches them. Symbols is usable but
  the grid has no exposed focus; Colours opens with focus on an invisible 0x0 element.

---------------------------------------------------------------------------------------------------

## 2. Issues

### 1. Item lists never report the current item as focused (Panel and Main window) - MAJOR
Steps: `start fresh --wipe`, focus Welcome, Skip; in the Panel press Down, Up, End.
Saw: after every key `a11y-focus` is `list box "Item list" [179,456 320x352] {focusable,focused,vertical}`.
The item only gets `selected` (`list item "Kind regards, Pat Example - Support desk" [808,710 304x56]
{focusable,selectable,selected}`).
Same in the Main window (`start sample`, Tab, Return, Down, Down -> `list box "Item list" [233,104 508x604]
{focusable,focused,vertical}`). Also the tree holds two sibling list boxes for one list: `list box "Item list"`
(focusable, empty) and `list box "Items"` (holds the items) - the focused one has no children.
Contrast: menus do it right (`list item "Save from clipboard" [270,428 217x32]
{focusable,focused,selectable,selected}`).
Could not verify: whether selection-changed events make a real screen reader read the item anyway.
Evidence: 05-after-paste.png (selected card with the 2 px ring), 12-main-focus.png.

### 2. Symbols and Colours tabs are not in the Tab order; arrow keys reach them with a stale focus report - MAJOR
Steps: `start fresh`, Tab through the whole Panel twice. Order was: Open Main window, Board: Default, Search
(Ctrl+F), New, Keep Panel open, More, Close panel, selected list tab, Add list, Item list.
`page tab "Symbols" [187,424 32x32]` and `page tab "Colours" [221,424 32x32]` are never focused although
they are `{focusable,selectable}`. They sit outside
`page tab list "Lists" desc="Left and Right or Ctrl+Tab switch the tab"`.
Then: focus the "Getting started" tab and press Left: `a11y-focus` still says
`page tab "Getting started" ... [817,424 105x32] {focusable,focused,selectable}` but it has lost `selected` -
another tab is now showing while the screen reader still names the old one. Ctrl+Tab from there reported
`list box "Item list" [960,632 0x0] {focusable,focused,vertical}`.
Evidence: 10-panel-tabs.png; the two tabs are 32x32 px, icon only.

### 3. "Pasted into Mail" is shown when the template form opens, and nothing is shown after the real paste - MAJOR
Steps: `start fresh`, make a Template item `Hello {field:name}, your ticket is closed.`, press "Keep Panel
open", select the item, Return.
Saw: 0.3 s after Return, with `title="Fill in template" ACTIVE`, the Panel already holds
`label "Pasted into Mail" desc="Done" [812,760 296x40]`. After typing the name and Ctrl+Return: polled at
once and 0.5 s later, count of that label = 0. Done twice (once with Return, once with Ctrl+Return), same
result. So I am told "pasted" before I filled anything and get no confirmation when it happens.
Could not verify: what is shown if I cancel the form.
Evidence: 07-fill-template.png; counts "open: 2 (one in the Panel frame, one in the hidden Main frame),
after: 0, after2: 0".

### 4. Colours tab opens with keyboard focus on an invisible element; sliders expose no value - MAJOR
Steps: `start fresh`, in the Panel press Ctrl+Shift+Tab until Colours is selected.
Saw: `a11y-focus` = `list box "Item list" [960,632 0x0] {focusable,focused,vertical}` (zero size, not
visible). The three sliders are `slider "Saturation and brightness" [808,564 292x120] {focusable}`,
`slider "Hue" [808,692 292x24] {focusable}`, `slider "Alpha" [808,724 292x24] {focusable}` with no `value=`
(the Main window's `slider "Sidebar width" [220,0 24x720] value=232.0` does have one). One Tab stop after
`combo box "Values as"` gives `snipdeck: no focused element exposed`. A two-dimensional "Saturation and
brightness" slider cannot be read as one number at all.
Could not verify: whether arrow keys change the colour (I pressed Right once on Alpha; the tree still said
`image "#2870d4, near royalblue"`). No crop taken of this tab.

### 5. "Tags… > New tag…" opens the whole item editor, focus in Content, tag field hidden - MAJOR (learnability)
Steps: `start fresh`, select an item in the Panel, Menu key, End, Up, Up (Tags…), Return, Down (New tag…),
Return.
Saw: new window `title="Edit item"` (560x490), focus `entry "Content" [1145,524 516x128]`. No tag control in
the tree until `push button "More options" desc="Title, colour, tags, trigger, privacy"` is pressed; then
`entry "New tag"` is 4 more Tabs away. 9 key presses between choosing "New tag…" and typing the tag.
"More options" exposes no expanded/collapsed state before or after.
Evidence: 06-editor-tags.png (window grown to 560x700, "New tag, then Enter" field at the bottom).

### 6. Welcome window does not take focus at first run; no initial focus inside it - MAJOR
Steps: `start fresh --wipe`.
Saw: `id=4194310 x=179 y=360 w=320 h=480 title="Snipdeck" ACTIVE` (the Panel), `a11y-focus` =
`list box "Item list" [179,456 320x352] {focusable,focused,vertical}`. Welcome is at x=681 y=322 w=560 h=610
but inactive. After Alt+Tab to it: `snipdeck: no focused element exposed`. First Tab lands on
`radio button "No" [958,818 244x24]`, so the heading and the five explanation panels are skipped; the intro
sentence on screen ("Snipdeck keeps the text you paste again and again, one shortcut away. The basics:")
is not in the tree at all (tree: `label "Step 1 of 5"`, `label "Welcome to Snipdeck"`, then the panels).
Also two different panels carry the same name `panel "Also keep what I copy?"`.
Evidence: 01-welcome-next-focus.png.

### 7. Wizard steps and toasts are not marked as announcements; "Pasted" toast lasts about 2 s - MAJOR if silent
Steps: `start fresh --wipe`, focus Welcome, Tab to Next, Return: `a11y-focus` stays
`push button "Next" [1164,860 52x28] {focusable,focused}`; the new `label "Step 2 of 5"` is only a label.
Toasts are plain `label "Pasted into Mail" desc="Done"`, `label "Couldn't open the link" desc="Warning"`,
`label "Nothing to save. Copy some text first."` (no desc) - role label, no alert/status role.
Measured life of "Pasted into Mail": present at 1 s, gone at about 2.5 s (polled once a second for 6 s).
Could not verify what a screen reader speaks.

### 8. Pressed toggles and selected segments use the same blue outline as keyboard focus - MINOR
Steps: `start fresh`, press "Keep Panel open", move focus to the list.
Saw: the pin button keeps a 1 px rgb(40,112,212) border with rgb(235,242,254) fill while the focused card has
the 2 px rgb(40,112,212) ring: two blue outlines on screen. Same in the Main window (Hide Panel toggle
outlined while the focus ring is on "Commands (Ctrl+K)") and in the editor ("Text" kind outlined while focus
is in "New tag"). A low-vision keyboard user cannot tell which one is focus.
Evidence: 05-after-paste.png, 12-main-focus.png, 06-editor-tags.png.

### 9. Menus and pop-ups are exposed as list boxes; no expanded / has-popup / disabled states - MINOR
Steps: `start fresh`, Tab to "New", Return; Tab to "More", Return; Menu key on an item.
Saw: `list box "New" [266,424 225x104]`, `list box "Panel menu" [825,376 257x408]`,
`list box "Item actions" [824,368 225x416]` with `list item` children. `push button "New"`,
`push button "More"`, `combo box "Jump to a section"`, `push button "More options"` never show an expanded
state. Disabled entries only lack `selectable` (`list item "Nothing to redo" {focusable}`,
`list item "Move up" desc="Alt+Up" {focusable}`); Down does skip them. "Help" in the Panel menu is an
in-place expander (Return adds "Keyboard shortcuts", "Troubleshoot…", "User guide", "About Snipdeck" below
it) with no state. Opening a menu puts focus on the list box, not the first item (one extra Down).
Evidence: 03-new-menu.png.

### 10. Combo box pop-up is silent while arrowing; combo boxes expose no value - MINOR
Steps: `start fresh`, Ctrl+comma, Tab, Tab, Return, Down x4.
Saw: each Down -> `list box "Jump to a section" [1145,488 240x298] {focusable,focused,vertical}` (no item).
`combo box "List" [1145,724 516x28] {focusable}` in the editor shows "Work replies" on screen
(06-editor-tags.png) but no value in the tree; likewise `combo box "Text size"`, `"Language"`,
`"Accent colour"`.

### 11. Radio groups behave three different ways - MINOR
- Welcome step 1: only the checked `radio button "No"` is a Tab stop (arrows not tried).
- Welcome step 3: both `radio button "Floating"` and `radio button "Docked to the right"` are Tab stops;
  Right and space on "Floating" changed nothing.
- New item "Kind": one Tab stop, Right moves and checks
  (`radio button "Template" [919,620 81x24] {checkable,checked,focusable,focused}`).
- Help sections ("Troubleshoot / About / Shortcuts / Tips") are radio buttons acting as tabs; the focus ring
  is drawn round the whole group, not the segment (09-help-tabs-focus.png, ring pixel at x=1715).
Unfocused radios never carry `focusable` in the tree.

### 12. Settings: Escape does not close it, no Close button, no initial focus - MINOR
Steps: `start fresh`, Ctrl+comma: `frame "Settings" [1129,380 640x760] {active,focusable,focused}`,
`snipdeck: no focused element exposed`. Escape: window still `ACTIVE`. No button named Close/Done/OK/Cancel
in the frame. Ctrl+W closed it. Help, Edit item and Fill in template do close on Escape. Every setting is two
Tab stops ("Help: <name>" then the control). After "Jump to a section > Privacy" focus lands on
`push button "Reset Privacy" [1693,380 48x24]`: a reset button as the first thing under my finger, at the
very top edge of the window (the frame starts at y=380).
Evidence: 08-settings-privacy.png (the "Privacy" heading is not visible after the jump and two Tabs).
Could not verify: what "Reset Privacy" does or whether it asks first (not pressed).

### 13. "Help: ..." buttons do nothing when activated - MINOR
Steps: `start fresh --wipe`, focus Welcome, Next x3 (step 4), Tab to
`push button "Help: Start with Windows" [826,426 24x24]`, Return, space.
Saw: no change in the tree, nothing new on screen (02-welcome-help-popup.png). In Settings the same kind of
button shows a tooltip on focus ("Older copies are deleted when there are more than this many.",
08-settings-privacy.png), and that text is already the parent panel's description, so the button is a Tab
stop that only works by resting on it. Could not verify whether the tooltip also shows in Welcome if I wait
without pressing a key.

### 14. Symbols grid: no focused element exposed - MINOR
Steps: `start fresh`, Ctrl+Shift+Tab to Symbols (focus correctly lands in `entry "Search symbols"
[808,460 304x32]`), type "heart", Down, Right.
Saw: `snipdeck: no focused element exposed` after each key; the item is only `selected`
(`list item "heart with ribbon" desc="Emoji" [860,552 40x40] {focusable,selectable,selected}`). Return pasted
(`label "Pasted into Mail" desc="Done"`); the toast does not say which symbol. Visually fine: ring on the
40x40 cell, name "heart with ribbon" in the status bar (11-symbols-focus.png).

### 15. Skip sits in the Tab order right before Back/Next and ends the wizard without asking - MINOR
Steps: `start fresh --wipe`, focus Welcome, Next, Tab to "Quick capture", Return, Ctrl+Shift+K: a new
`push button "Test Quick capture" [1148,608 40x24]` appears in the Tab order, so the same number of Tabs now
lands on `push button "Skip" [704,860 51x28]`; Return closes Welcome for good and focus goes to the Panel list.

### 16. Focus after closing the "More" menu with Escape goes to the Item list, not back to "More" - POLISH
Steps: `start fresh`, Tab to "More", Return, Down x3, Escape ->
`list box "Item list" [800,456 320x352] {focusable,focused,vertical}`. Same after New > Save from clipboard.
(Add list, by contrast, returns focus to "Add list".)

### 17. A hidden second window is in the accessibility tree and disagrees with itself - MINOR
Steps: `start fresh`, add a list "Work replies" and one item in the Panel, never open the Main window.
Saw: `windows` lists only the Panel, but the tree has `frame "Work replies - Default - Snipdeck" [0,0
1100x720] {focusable}` holding `list item "Work replies" [8,258 216x28] value=0.0`, `label "Add an item, or
move items here from another list."` and at the same time `label "1 item" [232,688 508x32]`. Closed dialogs
stay too (`frame "Fill in template" [180,61 440x237] {focusable}` with the last preview text). A screen
reader's object navigation could wander into these.
Could not verify: whether this is the test build only.

### 18. Other small things
- Template placeholder help lines have role unknown: `unknown "Asks for a value each time" [1328,664 333x24]`. (polish)
- Tag chip is `toggle button "urgent" [1145,968 72x24]` with no pressed state. (polish)
- Panel item name does not include its kind or tags (kind is only a child `image "Template"`). (minor)
- Saving from the full editor leaves selection on the first item; quick-add selects the new item. (polish)
- "Saved to ..." toast [191,752 296x48] covers the bottom of the just-added card [187,710 304x56] and the
  "New item in ..." button [187,776 304x28] (04-panel-saved-toast.png). (polish)
- "Couldn't open the link" does not say which link or offer to copy it. (minor; link opening itself not
  testable here)
- Welcome says "Import from TextExpander, ... in Settings, under Import."; the Settings section list has no
  "Import" entry (Shortcuts, Appearance, Panel layout, Opening the Panel, Privacy, Programs, Typing, Backups
  and your data, Support). (minor; I did not open "Backups and your data" to look)
- "Fill in template" opened at x=180 y=2 (second time y=61), far from the Panel at x=800 y=360. (polish)
- Focus tooltip "Commands (Ctrl+K)" [501,66 109x16] covers the "Filter" button [512,68 72x32]
  (12-main-focus.png). (polish)
- Clear-shortcut buttons (`push button "Clear the shortcut for Paste next" [1178,630 24x24]`) are skipped by
  Tab; acceptable because Delete clears, as the description says. (polish)
- Settings only exposes the sections scrolled into view (after the jump to Privacy, `panel "Shortcuts"` and
  `panel "Appearance"` were gone from the tree; `panel "Programs"` held only its Reset button). (minor)

---------------------------------------------------------------------------------------------------

## 3. Worked well
- Everything I needed had an accessible name; icon-only buttons are named ("Search (Ctrl+F)", "Keep Panel
  open", "Close panel" desc "Escape", "Clear the shortcut for Paste next").
- Focus ring is consistent and visible (2 px, 4.35:1 or better on backgrounds).
- Shortcut recorder: state is in the description, Delete clears, Test/Cancel are named per shortcut.
- Search: Ctrl+F, syntax in the description, match count label, Escape twice returns focus to the list.
- Template error message names the mistake and the fix; the fill form labels the field "name, Required" and
  has a live preview.
- Spin buttons in Settings have names and values (`spin button "Most copies kept in Recent" value=200.0`,
  Up -> 210.0); toggles expose `pressed`.
- Toast buttons (Undo / Edit / Dismiss) are reachable by Tab; Alt+1..9 paste by number.
- Focus returns sensibly after Add list, the editors, the fill form and Help.
- Main window details pane reads well: `label "Title: Out of office"`, `label "List: Email replies"`,
  `label "Used: Never"`.
