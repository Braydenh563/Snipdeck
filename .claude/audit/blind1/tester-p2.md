# P2 report: keyboard-only user with a screen reader

Slot 2. Input used: `key` and `type` only, plus one `focus` after the first start (the Welcome window
was not the active window). "Ears" = `a11y-focus` / `a11y` (Linux AT-SPI; what Windows UIA/Narrator
reports may differ and is NOT verified). About 190 driver calls (over the 150 budget). Evidence crops
are in `/opt/blind/reports/p2/`. I opened crops 01, 02, 03, 06, 07, 08, 10, 18, 19, 21; the others
(04, 05, 09, 11-17, 20, 22, 23) were saved as evidence but not looked at, so claims about them rest on
the a11y tree only.

Measured colours used below (from `shots/w1.png`, `w2.png`, `p2.png`):
focus ring `rgb(40,112,212)`, 2 px thick, 2 px gap; on window background `rgb(245,243,241)` = 4.35:1;
on panel background `rgb(251,250,247)` = 4.62:1 (WCAG non-text needs 3:1: passes).

## 1. Tasks

| # | Task | Result | Driver actions (approx.) |
|---|------|--------|--------------------------|
| 1 | First run | Success | 30 (incl. exploring) |
| 2 | Save snippet from clipboard | Partial | 12 |
| 3 | Paste via Panel | Success (2nd try) | 10 |
| 4 | Find by search | Success | 3 |
| 5 | Own list + tag | Success, slow | 45 |
| 6 | Template with field, use once | Success | 25 |

1. **First run.** The Welcome window opened but the Panel was the active window and nothing had
   focus; I had to "Alt+Tab" (`focus`). After that: 5 steps, Tab/Enter worked, Escape cancelled a
   shortcut recording. Hesitations: the "Also keep what I copy?" choice announces as
   `panel "Also keep what I copy?"` with no Yes/No value; step 2 never tells me what the shortcuts
   are (issue 3); pressing "Test" lost focus (issue 5). Learnable: yes.
2. **Save from clipboard.** New > "Save from clipboard" answered "Nothing to save. Copy some text
   first." although `clipget` returned "Kind regards, Sam Carter" (the brief warns the test build may
   not see the system clipboard: not counted as a bug). Workaround: Ctrl+N, Ctrl+V in the quick-add
   box, Tab x5 to "Add item", Enter. Toast "Saved to Getting started". Learnable: yes (the New menu
   names both, and shows Ctrl+N).
3. **Paste.** Enter on the selected item: the Panel vanished at once, no window left, no message I
   could hear, and I had no way back (no global hotkey in this build; restarted). Second try with
   "Keep Panel open" pressed, Alt+6: label "Pasted into Mail" desc "Done" appeared and the clipboard
   I had set ("zzz") was intact afterwards. Learnable: yes, the "Alt+N" labels are inside each item.
4. **Search.** Ctrl+F (in the button name "Search (Ctrl+F)"), typed "regards": "1 match in all
   boards", result named with "My snippets · Getting started"; Enter pasted it. Later `tag:signoff`
   also found it (syntax is in the field's description). Learnable: yes.
5. **List + tag.** "Add list" silently created "New list" (no name prompt); rename is Menu key on
   the tab > "Edit list…" (a separate window). Move: Menu on item > "Move to list…" > "Sign-offs".
   Tag: the item menu has NO tag entry although the starter card says "Right-click a card, or press
   the Menu key, to edit it, pin it ..., move it, tag it"; I found it under Edit… > "Show title,
   colour, tags, trigger and privacy" > "New tag" + Enter. Slow mainly because focus dropped to the
   window root after every menu/dialog (issue 2) and End did not jump to the last item.
6. **Template.** Quick-add has a Template kind but no hint of the field syntax; "More options" did
   not react to Enter (issue 8) and the full editor reset Kind to Text (issue 9). In the editor the
   placeholder buttons are good: "Insert {field:Name}" put the text in and returned focus to
   "Template text". Ctrl+Enter saved. Alt+2 opened "Fill in template" with focus in
   `entry "Name, Required"`, live preview "Dear Priya, thanks for your message.", Enter closed it
   (I did not catch a "Pasted" label that time: checked 0.3 s after, nothing in the tree).

## Focus order per window (Tab)

- **Welcome** step 1: [segmented Yes/No as one `panel`], Skip, Next. Step 2: per shortcut: recorder
  button, Test; then Skip, Back, Next. Step 3: Floating, Docked (two separate stops), Skip, Back,
  Next. Step 4: two toggles, Skip, Back, Next. Step 5: See the tips, Skip, Back, Get started.
  Logical. After Next/Back focus stays on the bottom button; the new step heading is not announced.
- **Panel**: Board, Search (Ctrl+F), New, Keep Panel open, More, Close panel, [list tabs: one stop,
  Left/Right switch], Add list, (Scroll left/right when tabs overflow), **Open Main window**,
  **item list** (announces nothing), wrap. NOT logical: the footer button comes before the list, and
  the list, the main content, is last and silent. Symbols and Colours tabs are never in Tab order.
- **Quick add (Panel)**: text, Kind (`panel`), Sensitive, More options, Cancel, Add item, Open Main
  window. Logical.
- **Edit list**: List name, Colour (`panel`), Icon (`panel`), Sort items by, Delete list, Cancel,
  Save. Logical; "Delete list" before Cancel/Save is a little risky.
- **Edit/New item**: [Kind], Content, text tools, (Template: 19 "Insert {…}" buttons), List,
  Show/Hide title…, Title, Colour label, Choose tags, New tag, Sensitive item, Always paste as plain
  text, Trigger, Move to Trash, Cancel, Save. Logical but 19 stops lie between the template text and
  Save (Ctrl+Enter saves, but nothing says so). The view scrolled to follow focus (bounds stayed
  inside the window).
- **Main**: Board, Collapse sidebar (Ctrl+B), Navigation list, Add list, Manage tags, Settings,
  Help, Sidebar width slider, Search items, Hide Panel (Ctrl+Shift+Y), Undo, Commands (Ctrl+K), View,
  New item, Filter, Sort by, Item list, Open in viewer, wrap. Logical.
- **Settings**: Search settings, Jump to a section, then every control top to bottom. Logical; opens
  with nothing focused.
- **Help > Shortcuts**: Help sections (`panel`), search entry, one stop with no focused element.

## 2. Issues

1. **Panel item list never has screen-reader focus** (blocker for this persona, if Windows behaves
   the same). `start fresh`, Tab x10 (one past "Open Main window"): `a11y-focus` =
   "snipdeck: no focused element exposed". Down, Down: still nothing, while the tree shows the 3rd
   item `{selected}`. Arrowing the main content of the main window is silent. Same after Ctrl+F +
   Escape, after Add, after a move. Evidence `06-panel-lostfocus.png`, `07-panel-list-down2.png`.
   Visually the selection is a row tint `rgb(235,233,231)` on `rgb(251,250,247)` = 1.16:1 plus a
   2 px bar `rgb(40,112,212)` at x=1089-1090; there is no focus ring and the list looks the same
   focused or not (the Main window list does draw a ring: `21-main-list-focus.png`).
2. **Focus is dropped to the window root after almost every transient UI in the Panel** (major).
   After each of these `a11y-focus` printed "no focused element exposed" and the next Tab landed on
   the first control "Board: My snippets": New menu > Save from clipboard; "Add item"; Escape out of
   search; Save in "Edit list"; Save in "Edit item"; item menu > Move to list; Cancel of quick add;
   Enter in "Fill in template"; closing Help with Escape; "Get started". Focus is not returned to the
   control that opened the menu/dialog. Counter-examples that work: Escape from the Commands palette
   and from Settings returns to "Item list" in Main; closing an item menu with Escape keeps the list.
3. **Welcome step 2 and Settings > Shortcuts do not expose the shortcut values** (major). Tree line:
   `push button "Show or hide the panel" [305,142 220x28]`; the screen shows "Ctrl Shift Y" inside
   it (`03-welcome-shortcuts.png`); "Quick capture" shows "Not set", also not exposed. I only learned
   the keys later from Help > Shortcuts (desc "Control Shift Y"). The "Clear the shortcut for …"
   buttons (24x24) are in the tree as focusable but Tab never reaches them.
4. **Segmented choices take focus as a `panel`, not as a radio button** (major). Welcome "Also keep
   what I copy?", quick-add "Kind", Edit list "Colour"/"Icon", editor "Kind"/"Colour label",
   Settings "Theme", "Main list density", "Layout", "Search field", "Lists", "Tray icon click
   opens", Help "Help sections": `a11y-focus` =
   `panel "Also keep what I copy?" [25,534 500x28] {focusable,focused}`; arrows change the checked
   radio in the tree but the focused node stays the panel, so the value and its change are not
   spoken. The radios themselves are not `focusable`. (Welcome step 3 Floating/Docked does it right:
   `radio button "Floating" … {checkable,checked,focusable,focused}`.) Also in `02-…png` the ring on
   the Welcome group shows only top and bottom lines (y=530-531 and 564-565); no blue at x=18-24,
   y=548.
5. **Welcome "Test" loses focus and leaves a test pending** (minor). Step 2, focus "Test Open the
   picker", Enter: label becomes "Open the picker: Press the shortcut now", the button is replaced
   by "Cancel the test of Open the picker", `a11y-focus` = nothing. (The hotkey cannot fire in this
   build; the lost focus is the issue.)
6. **Tab order in the Panel: "Open Main window" before the list; Symbols/Colours tabs not tabbable**
   (major/minor). See focus order. The two tabs are reachable only with Ctrl+Tab / Ctrl+Shift+Tab,
   which I found only in Help > Shortcuts ("Next list" "Control Tab"); Left from "Getting started"
   stops there.
7. **Menus are `list box`/`list item`, focus stays on the list box, state missing** (major).
   `list box "New" [1168,420 225x104] {focusable,focused,vertical}`; opening it selects nothing; Down
   marks an item `selected` but focus stays on the list box. Opener buttons expose no has-popup or
   expanded state. Disabled entries ("Nothing to undo", "Paste stack (mark items)", "Move up", "Copy
   as CSS variables") are only missing `selectable`; nothing says disabled. "Sort by: Manual / Most
   used / Recently used" expose no checked state. "Paste as…", "Colour", "Window", "Help" give no
   sign of a submenu; "Help" expands inline ("Keyboard shortcuts" desc "Ctrl+/") with no expanded
   state. The submenu of "Move to list…" is again named "Item actions" (duplicate name).
8. **Enter does not press "More options" or "Cancel" in the Panel quick add; Space does** (major).
   `start fresh`, Ctrl+N, Tab x3 to "More options: open the full editor", Enter, Enter: no window
   (`windows` shows only the Panel). Space: "New item" window opens. Same on "Cancel": Enter leaves
   `entry "New item"` in the tree, Space closes it. Enter works on buttons everywhere else I tried.
9. **Full editor forgets the Kind chosen in quick add** (minor). Quick add: Kind = Template
   (`radio button "Template" {checkable,checked}`), Space on More options: the editor shows
   `radio button "Text" {checkable,checked}`. It also opens with the "title, colour, tags…" section
   expanded and focus in "Title" instead of the content; and after saving, the stale quick-add form
   is still open in the Panel.
10. **Escape levels are unclear and the last one closes the Panel** (major here). In search:
    Escape, Escape closed the search and then the Panel; in this build the process ended (no window,
    `pgrep` empty, empty log), which the brief allows. Earlier, after a paste from search, the first
    Escape left the search open. With no confirmation and no hotkey to bring the Panel back in this
    build I could not tell hidden from quit. "Close panel" does carry desc "Escape".
11. **Enter on an item hides the Panel with no audible confirmation** (minor; cannot be judged fully
    here). After Enter `windows` was empty and the screenshot was all black; "Pasted into Mail" was
    only observable with "Keep Panel open" on, and that label has role `label` (desc "Done"), like
    "Saved to Getting started", "List added", "Nothing to save. Copy some text first.", "1 match in
    all boards". Whether they are announced as live regions is not verified. Toasts with Undo/Dismiss
    disappeared within about 10 s and are not in the Tab order I walked.
12. **"Add list" creates "New list" without asking for a name** (minor); renaming needs Menu > "Edit
    list…". Tab desc "Right-click or press Menu for list actions" does tell me that.
13. **No "tag" in the item menu although the starter card promises it** (minor). Quote: "Right-click
    a card, or press the Menu key, to edit it, pin it to the strip above the list, move it, tag it or
    delete it." Menu entries: Use, Copy, Paste as…, Edit…, Duplicate, Move to list…, Colour,
    Sensitive, Pin, Add to paste stack, Move up, Move down, Group…, Move to Trash. The tag is not in
    the Panel item's accessible name either; only the Main sidebar shows `list item "signoff"
    value=1.0`.
14. **Names and roles to fix** (minor/polish):
    - Item names repeat when title = body: `list item "Kind regards, Sam Carter, Kind regards, Sam
      Carter"`.
    - Single-line fields say `multi line` until focused ("List name", "Title", "New tag": the same
      "New tag" node read `multi line`, then `single line` once focused).
    - Many unnamed `unknown ""` icon nodes (16x16, 22x22); none took focus.
    - `push button "Nothing to redo"`: state used as the name.
    - Main has two nested lists, `list box "Item list"` and `list box "Items"`; focus stays on "Item
      list" while items only change `selected`.
    - Dialogs ("Edit list", "Edit item", "Fill in template", "Settings", "Help") are `frame`s, not
      dialogs; Welcome/Help headings are plain labels.
    - Disclosure buttons change name ("Show…"/"Hide title, colour, tags, trigger and privacy")
      instead of exposing expanded.
    - Placeholder buttons are named "Insert {field:Name}"; the explanation next to them ("Asks for a
      value each time") is not their description.
    - Combo boxes ("List", "Sort items by", Settings) and text entries showed no value in the driver
      output: could not verify what is read.
    - The closed Welcome window stays in the tree, and the tooltip label "Keep Panel open" stayed in
      the tree after focus left.
15. **Shortcut hints are uneven** (polish). Shown: "Search (Ctrl+F)", New item "Ctrl+N", item menu
    (Enter, Shift+Enter, Ctrl+E, Ctrl+D, Ctrl+P, Alt+Up/Down, Ctrl+G, Del), "Commands… Ctrl+K",
    Main toolbar names, palette ("Settings" desc "Control Comma"), Help > Shortcuts (searchable).
    Not shown: Ctrl+Enter on Save (only on "Fill in template" as "Control Enter"), Ctrl+, on
    "Settings…" in the Panel menu, Ctrl+Tab for tabs. F1 did nothing in Main. End/Home did not move
    in the Panel list. Shown ones I tried and that worked: Ctrl+F, Ctrl+N, Alt+N, Ctrl+K, Ctrl+,,
    Ctrl+Tab, Ctrl+Enter, Menu key, Escape. Global ones (Ctrl+Shift+Y) cannot work in this build.
16. **First run: Welcome is not the active window and nothing is focused** (minor). `start fresh
    --wipe`: `windows` marks the Panel ACTIVE; `a11y-focus` = nothing in both windows until Tab. The
    Welcome window is 560x1175 with Skip/Next at y=1143, about 600 px below the last content.

Mouse-only (or nearly): the per-item hover buttons "Copy", "Edit", "More" (32x32, `focusable` in the
tree) were never reached by Tab/arrows, but all have keyboard equivalents (Shift+Enter, Ctrl+E,
Menu). "Clear the shortcut for …" (issue 3): no keyboard route found. Tag chip "Remove tag signoff":
not reached in my forward Tab pass, backward not tested. "New item in Getting started" button inside
the list: not reached (Ctrl+N does the same). Toast "Undo"/"Dismiss": not reached (Ctrl+Z exists in
Main). Docked panel mode "slides out when the pointer comes to it": not tested.

Not verified: anything on real Windows/UIA/Narrator; live-region behaviour; entry and combo values;
`--hc`, `--dark`, `--scale` runs (not done); Symbols/Colours tab contents, board menu, Filter/View/
Sort menus, Manage tags, Trash, Troubleshoot/About/Tips (not walked, budget); in `start sample` I
only walked the Panel menu, Help > Shortcuts and Ctrl+Tab.

## 3. Worked well

- Focus ring is consistent, 2 px `rgb(40,112,212)`, 4.35-4.62:1, on every button, entry and toggle
  I checked and on Main list rows; a tooltip appears on keyboard focus (`10-panel-after-paste.png`).
- Almost every icon button has a name, several with the shortcut in it; toggles expose `pressed`;
  list tabs expose `selected`; "Move to list" marks the current list `checked`.
- Shortcut recorder: Enter starts ("Press the new shortcut"), Escape cancels without closing.
- Search field description explains the syntax; results name board and list; Enter pastes.
- Template editor: "Insert …" buttons return focus to the text; fill-in dialog focuses the first
  field, names it "Name, Required", has a live preview and a "Control Enter" hint.
- Commands palette (Ctrl+K) and Help > Shortcuts speak shortcuts as words ("Control Shift Y");
  palette and Settings give focus back on Escape. Tab leaves multi-line fields. Paste left my
  clipboard intact.
