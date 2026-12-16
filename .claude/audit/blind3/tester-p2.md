# P2 - keyboard-only, screen-reader user - blind test of Snipdeck

Slot 2. Builds: `drive 2 start fresh --wipe` (tasks 1-6, 8), `drive 2 start sample` (task 7 extras).
Scale 1, light theme, 1920x1200. About 100 shell calls (several driver commands chained in each),
about 75 minutes. No mouse command was used at any point. "Announces" below means what
`drive 2 a11y-focus` returned; I could not hear a real screen reader, so live-region / event
announcements (toasts, counters) are unverified everywhere.

## 1. Tasks

| # | Task | Result | Actions (keys) | Notes |
|---|------|--------|------|------|
| 1 | First run by keyboard | success | ~25 | 5-step "Welcome to Snipdeck" wizard, all reachable. Focus starts on "Next" and stays on "Next" after each step, so the step content is never announced by focus (issue 6). Shortcut recorder is excellent: Enter -> "Press the new shortcut", chord -> "Ctrl+Shift+Q. Press Delete to clear it.", Escape cancels recording without closing the wizard. |
| 2 | Save a snippet; then a multi-line one | success / partial | 3 + 8 | Ctrl+N guessed (shown nowhere on the Panel; found only later in the menu). Single line: type, Enter. Multi-line: hesitated; the hint for Shift+Enter is only in a truncated, non-exposed placeholder (issue 7). After the first line break Enter silently changes meaning ("Enter adds a line. Ctrl+Enter saves.") and my Enter added a blank line instead of saving. |
| 3 | Paste from the small window; confirmation; back | partial | 2 (+restart) | Enter pastes. Panel then disappears; nothing on screen, nothing in the tree says what happened (issue 2). In this build I could not get back (no hotkey/tray) and had to `start` again. With "Keep Panel open" on, the only immediate confirmation is a tick drawn over the row number, not exposed (issue 2); the text toast names the previous paste (issue 1). |
| 4 | Search; leave search | success | 3 | Ctrl+F -> `entry "Search items"` with a helpful description; "1 match in all boards", "No matches in all boards", "Nothing matches “regardszzz”." Typing in the list also starts a search. Escape leaves search to the list; a second Escape closes the Panel (and in this build the whole app, even with the Main window open). |
| 5 | New list; move; tag; verify | success | ~20 | "Add list" -> dialog "New list" (name, colour, icon, sort; all named). Menu key -> "Move to list…" -> "Work"; toast "Moved 1 item to Work". Menu -> "Tags…" -> "New tag…" opens the whole "Edit item" dialog focused on `entry "New tag"`; Enter adds, Ctrl+Enter saves. Verified: item desc becomes "Text, tags: urgent", Main sidebar shows "urgent 1", Work shows "Kind regards, Pat". |
| 6 | Snippet with a blank; paste it | success | ~10 | Choosing Kind "Template" reveals "Use {field:Name} for a blank to fill in each time." (I had first typed {name}). Paste opens "Fill in template": `entry "Name, Required"`, live preview "Dear Sam, thank you for your order.", Enter with empty field gives desc "This field is required". Best flow in the app. |
| 7 | Every tab/area, pickers, Main window, menus, palette | partial | ~150 | Everything is reachable, but focus reporting is wrong in the three central lists (issue 3), Symbols/Colours have phantom/silent stops (issues 4, 5), and menus are inconsistent (issues 9-12). Command palette (Ctrl+K) is good: "New item, 1 of 52" status line, shortcuts spoken as "Control Shift N". |
| 8 | Settings: sections, number, choice, close | success / partial | ~25 | One long page + "Jump to a section" combo (9 sections) + search. Jump lands focus in the wrong section (issue 8). Spin box takes typed "12", rejects "abc", turns "999" into 9 silently (issue 14). Density radio "Compact" applied instantly (row height 56 -> 36 px in the Main list). Escape closes and focus returns to where I was. |

Learnability: tasks 4, 5, 6, 8 I could do unaided because names and descriptions are thorough
("Right-click or press Menu for list actions", "Left and Right or Ctrl+Tab switch the tab").
Tasks 2 (multi-line) and 3 (what confirms a paste, how to come back) I could not have worked out
from what a screen reader reads.

## 2. Issues

### 1. Paste toast names the PREVIOUS item, and the first paste gets no toast - major
Steps: `drive 2 start sample`; Tab x6 to `toggle button "Keep Panel open"`, space; Tab x8 back to the
list; wait; `key alt+4` (row "Meeting follow-up"); wait 1.5 s -> no "Pasted" label anywhere in the
tree, and still none 8 s later; `key alt+5` (row "Design spec") -> 1.5 s later the tree has
`label "Pasted “Meeting follow-up” into Mail" desc="Done" [812,796 296x40]`.
Seen three more times in a row: Enter on "Thanks, received" showed "Pasted “Out of office” into Mail"
(the Alt+3 before it); Alt+3 then showed "Pasted “Thanks, received” into Mail"; Alt+2 then showed
"Pasted “Out of office” into Mail". A paste from the pinned "+1 more" list ("Retry helper") was the
only one named correctly, as the first paste of the session.
Evidence: p2/15-toast-lag.png; a11y lines above. Not verified: whether the text that lands in the
other app is also one behind (this build cannot show it), and whether real Windows behaves the same.

### 2. Nothing tells a screen-reader user that a paste happened - major
Steps: `start fresh --wipe`, finish the wizard, Ctrl+N, type, Enter, then Enter on the item.
Result 0.4 s later: `drive 2 windows` prints nothing, `a11y-focus` says "snipdeck: no focused element
exposed", the screenshot is entirely black (difference bbox None), no label containing "Pasted".
With Keep Panel open (same steps plus the toggle): the only change 0.3 s after Enter is a tick drawn
in place of the row number (p2/05-after-paste-keepopen.png, about 12x10 px at 821,733); the a11y label
of that cell is still `label "Alt+7" [816,710 16x56]`; item name, description and states unchanged.
Not verified: a toast shorter than 0.3 s; announcements via events.

### 3. Arrow keys never move reported focus in the item list, the Navigation sidebar or the symbol grid - major
Steps: `start fresh` -> focus is `list box "Item list" [179,456 320x352] {focusable,focused,vertical}`;
`key Down Down` -> a11y-focus is still that list box; only the `selected` state moves to
"Try a template…". Same in the Main window list (`list box "Item list" [233,136 508x572]`).
In the Main sidebar it is worse: Tab to `list box "Navigation"`, press Up twice -> a focus ring is
drawn round "Snippets" (p2/11-nav-cursor.png, ring at about [9,248 216x28]) while the tree says
focus = "Navigation" and `selected` = "Work"; "Snippets" carries neither state, so the cursor
position is not exposed at all (pressing Menu there acted on an item I had not been told about).
By contrast every popup menu does report focus on its items (`list item "Use" … {focused}`).
Not verified: whether selection-changed events make a real screen reader speak the row.

### 4. Symbols and Colours: focus lands on an invisible "Item list" of size 0x0 - major
Steps: `start fresh`; Shift+Tab x? to a list tab (or Tab x9); Left until Symbols opens; Tab x4 ->
`list box "Item list" [960,632 0x0] {focusable,focused,vertical}`. Down there moves the emoji
selection ("face with tears of joy" becomes selected); typing there puts the text in another control
(on Colours, typing "heart" at this stop filled `entry "Colour"`, p2/06-colours.png). The real
`list box "Symbols" [800,528 320x232]` is a second, later stop. Also on Symbols:
`page tab list "Kinds of symbols"` (All / Emoji / Kaomoji / Icons / Characters) and the three
`push button "Show all"` (identical names) were never reached by Tab from the top bar to
"Open Main window"; I could not verify another keyboard route to them.
While a Symbols/Colours tab is active, a11y-focus on the tab row says
`page tab list "Lists" … {focusable,focused}` instead of the selected `page tab "Symbols"`; and
Left from the first list tab silently switches to Symbols although those two tabs are outside the
"Lists" tab list.

### 5. Colours: one Tab stop exposes nothing and shows no focus ring - minor
Steps: on Colours, focus `entry "Colour"`, Tab x8 (Picker, Square, Saturation and brightness, Hue,
Alpha, "Values as", then:) -> "snipdeck: no focused element exposed"; next Tab is `entry "HEX"`.
p2/07-colours-unknown-focus.png shows no ring on any control at that stop.
Also: `push button "Previous colour #2870d4. Click to go back."` [836,492 20x20] is never reached by
Tab; two different buttons are both named "Use #b36100 to pass AA"; typing "heart" in Colour gives no
error (label stays "near royalblue"); `push button "Picker"` (a disclosure) exposes no expanded state.
The sliders themselves are very good ("Hue" desc "33 degrees", Right changes by 1).

### 6. Wizard: focus starts and stays on "Next", content comes after "Skip" - minor
Steps: `start fresh --wipe`. Focus `push button "Next" [1164,855 52x28]`. Tab order measured on
step 2: Next -> Skip -> Show or hide the panel -> Test … -> Back -> Next. After Enter on Next the
focus is again "Next" and nothing focusable changed, so "Step 2 of 5 / Your shortcuts" is not read
by focus. "Test" leaves `label "Open the picker: Press the shortcut now"` waiting after I tab away
(no hotkeys in this build, so the outcome is untestable here). Step 3's docked option says
"slides out when the pointer comes to it" - no keyboard way is mentioned.

### 7. Quick-add box: the multi-line rule is hidden and changes under you - major for this persona
Steps: `start fresh`, Ctrl+N. `entry "New item" [191,652 296x76]` has no description; the visible
placeholder is cut: "Add an item… (Enter to save, Shift+Enter for a …" (p2/03-composer.png). Type
"Line one", Shift+Enter, "Line two", Enter -> not saved, a third line is added; a new
`label "Enter adds a line. Ctrl+Enter saves." [191,708 296x20]` has appeared, while the button still
says `push button "Add item" desc="Add (Enter)"`. Same crop: the Kind radios render as "T…", "…",
"Templ…", "C…" (radio "Link" is [239,738 40x24] and shows only "…") and "Sensitive" is cut at the
window edge (label [462,736 53x24] ends at x=515, window ends at 499). Names in the tree are fine.

### 8. Settings "Jump to a section" puts focus in a different section - minor
Steps: Ctrl+K, "sett", Enter; Tab; Enter; End ("Support"); Enter -> focus is
`push button "Help: Suggest items as I type" [1269,165 24x24]` (section Typing); the Support panel is
at [1125,636 596x100], two sections lower. Collapsed combo boxes everywhere expose no current value
(`combo box "Sort items by"`, `combo box "Text size"` …; unverified whether the driver simply omits it).

### 9. Escape from a Panel popup drops focus on the item list, not on the button that opened it - minor
Steps: `start fresh`; Tab x2 -> "Board: Default"; Enter; Escape -> focus `list box "Item list"`.
Same for "More new options", "More" (Panel menu) and the list-tab menu. In the Main window the
same action returns to the opener ("View", "Filter the items"), and combo boxes return to the combo.

### 10. Submenu opens with the wrong item focused; Left/Right do nothing; Escape closes every level - minor
Steps: `start sample`; Menu; Down x3 ("Paste as…"); Enter -> focus
`list item "lowercase" [828,428 172x28]`, the third entry; "Plain text" and "UPPERCASE" are above it.
Left does not return to the parent; Escape closes the whole chain. In the Panel menu "Help" shows a
">" (p2/10-panel-menu-expanded.png) but Right does not open it, Enter does; "Window" expands in place.
Neither exposes expanded/has-popup; opening one collapses the other.

### 11. Menus are exposed as list box / list item, and open differently in the two windows - minor
`list box "Item actions" [824,394 225x390]`, `list box "Panel menu"`, `list box "List actions"`.
Panel: after Menu the focus is the list box and no item is selected (first Down gives "Use").
Main window: after Menu focus is already `list item "Use" desc="Enter"`. Unavailable entries
("Nothing to redo", "Paste stack (mark items)", "Move down") only lack `selectable`; no disabled
state is shown. The two windows offer different item menus (Panel: Colour, Sensitive, Add to paste
stack; Main: Move up, Move down).

### 12. The current list can vanish from the tab strip and from the tree - minor
Steps: `start fresh` with three lists; go to "Work" with Ctrl+Tab; Ctrl+N, add an item. The tree then
has only `page tab "Getting started"` and `page tab "Snippets"`, neither `selected`; the strip shows
"Getting started", "Sn…" (p2/09-tabstrip-work-hidden.png) while the list shown is Work. "Scroll left"
and "All lists" (24x24) are extra Tab stops that a keyboard user does not need.

### 13. Copy (Shift+Enter) leaves a focused "Copied" toast as the only window - minor / unverified on Windows
Steps: `start sample`; Shift+Enter -> `windows` lists only `id=… x=903 y=580 w=114 h=40 title="Snipdeck" ACTIVE`,
focus `push button "Dismiss" [985,586 28x28]`; it was still there 5 s later; my next keys (Tab, Right,
typing) went to it. p2/13-copied-toast.png. May be a test-build effect (no real target app).

### 14. Number box: out-of-range typing is silently altered - minor
Steps: Settings -> "Daily backups to keep" (`spin button … value=7.0`); Ctrl+A, type "999", Tab ->
value=9.0, no message; "45" is accepted (p2/12-spin.png); "abc" keeps the old value. No range is
stated in name or description ("Weekly and monthly copies are kept as well.").

### 15. Smaller points
- Toast "Undo" (`push button "Undo" [1020,802 48x28]` in "Moved 1 item to Work") is not in the Tab
  order (Tab from the list goes to "Open Main window"); Ctrl+Z works.
- `push button "Filter the items"` keeps that name when the visible label is "Filter (1)";
  `push button "Sort by"` does not include "Manual". After Delete / Ctrl+Z no row is selected.
- `push button "More options" desc="Title, colour, tags, trigger, privacy"` exposes no expanded state.
- Help: choosing a section with Left moves focus out of the radio group into
  `entry "Search the keyboard shortcuts"`; shortcut rows are panels, not focusable; the Help window
  opens with focus on the frame ("no focused element exposed").
- F1 / "User guide" did nothing visible in the Main window (probably opens a browser: could not test
  here); the app gave no message.
- Escape on the Panel list closed the whole app in this build, even with the Main window open and
  "Keep Panel open" on; search needs one Escape first, Settings closes on the first Escape even with
  a search query typed.
- Inline row buttons "More / Edit / Copy" are not Tab stops (Menu key covers them: fine).
- Typing in a field: the driver never showed entry text values, so I could not check that entries
  expose their content.

## 3. Worked well
- Names and descriptions are thorough: "Close panel" desc "Escape", list tabs explain Menu and
  Left/Right/Ctrl+Tab, search explains its syntax, colour contrast rows read as full sentences.
- Shortcut recorder, "Fill in template" (required-field error in the description, live preview),
  "Discard your changes?" (default "Keep editing"), New list dialog, colour sliders.
- Command palette with position line ("User guide, 1 of 2") and spoken shortcuts.
- Item descriptions carry kind, list and tags ("Text, tags: urgent", "Text, Work · Addresses").
- Tab order in both windows is a predictable ring; pinned strip is one stop with Left/Right.
- Undo for move and delete, with clear toasts ("Moved 1 item to the Trash", "Restored 1 item").
