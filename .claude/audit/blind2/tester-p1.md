# Blind test report - P1 (first-time office worker, mouse-first, no manual)

Slot 1, scale 1, light theme, 1920x1200. About 150 driver calls. Evidence crops are in `reports/p1/`.
Coordinates are screen pixels from the app's accessibility tree (a11y) unless stated.

What I understood the app to be for (after the 5 welcome steps): "Snipdeck keeps the text you paste
again and again, one shortcut away." A small window (the Panel) sits beside my other program; I click
a card and the text goes into the program I was typing in. That came across clearly on step 1.

## 1. Tasks

| # | Task | Result | Driver actions | Findable without help? |
|---|------|--------|----------------|------------------------|
| 1 | First run / welcome | success | 6 | yes |
| 2 | Save a snippet from the clipboard | partial | ~12 | the command yes; here the app could not see the outside clipboard |
| 3 | Paste through the Panel | success | 2 | yes ("Click me to paste" card says it) |
| 4 | Find a snippet by search | success | 3 | yes |
| 5 | Own list + tag on an item | list: success; tag: failed first time, success second time | list 4, tag ~14 | list yes; tag no (see issues 1-3) |
| 6 | Template with a fill-in field, used once | partial (2 wrong attempts before it worked) | ~22 | only after an error message taught me the syntax |

Task 1. Five steps, "Step 1 of 5" with Skip/Back/Next. I read everything. Hesitated on step 2
("Your shortcuts"): "Quick capture - Not set" and "Paste next" are not explained on that page, and I
did not know whether I had to press "Test". Step 5 tells me "Press Ctrl+N in the Main window, or
choose New item in the Panel menu". Expected to land somewhere obvious after "Get started": the welcome
window just closed and the Panel was already there with a "Getting started" list. Good.

Task 2. `New` > "Save from clipboard" was the first thing I tried and the name is exactly right. It
answered "Nothing to save. Copy some text first." although `clipget` printed my text (test-build limit,
not counted as a bug). Workaround: the Copy button on a card, then "Save from clipboard" in the empty
"Snippets" list: "Saved to Snippets. The same text was already in Getting started." - a helpful message.
On the way I lost the Panel: pressing Copy on a card hides the Panel (issue 9).

Task 3. Clicked a card; toast "Pasted into Mail"; footer says "Pastes into Mail". Clear. In the sample
library, with the pin off, the Panel showed the toast and then went away about 1 s later; fine.

Task 4. Magnifier icon, typed "template": "1 match in all boards", the word highlighted, and
"Default · Getting started" under it. "braces" (body only) and a typo "adress" (sample) also found the
right item. Best part of the app for me.

Task 5. "+" at the end of the tabs opened "New list" (name, colour, icon); "List saved". For the tag I
right-clicked the card > "Tags…" > "New tag…". That opened a big "Edit item" window with no tag field
in sight. I found "More options", the tag box was cut off by the button bar, I scrolled, typed
"signoff", clicked Save - and the tag was gone. Second time I pressed Enter in the box and it stuck.
Afterwards nothing on the card shows it has a tag.

Task 6. First I typed "Hello {name}, your invoice {number} is attached." (the only example I had seen
was "Today is {date} and it is {time}. Placeholders in braces fill in when you use the card"). It was
saved as plain text and pasted with the braces. Second try: New item > "Template" > "Dear {name}, …"
> Add: a large editor opened, scrolled down to a "Title" box; the reason (a red error) was above the
visible area. After scrolling up the error itself told me to write {field:Name}; that worked. Using it:
"Fill in template" window with "Name Required", "Order number Required", a live Preview and "Paste".
That window is easy. In the sample library "Invoice reminder" worked first time (3 actions).

## 2. Issues

### 1. A tag typed in "New tag" is thrown away when I click Save - major
Steps: `start fresh --wipe`, finish welcome; add any item; right-click the card > "Tags…" >
"New tag…"; in "Edit item" click "More options", scroll down, click the box under "Tags", type
`signoff`, click "Save".
Saw: window closes, toast "Saved to Signatures". Right-click > "Tags…" again lists only "New tag…";
Main window sidebar "Tags" is empty. No warning. The box has no "Add" button and no hint that Enter is
needed; the line above still reads "No tags" while my text is in the box.
Evidence: `15-tag-typed-no-add-button.png` (entry "New tag" [1145,706 516x28] holds "signoff", label
"No tags" [1145,679 411x17]); `16-tag-lost-after-save.png` (a11y: `list box "Tags" [932,478 180x40]`
with the single item "New tag…"). With Enter it works: a11y `push button "Remove tag signoff"
[1195,676 24x24]`, `17-tag-added-with-enter.png`.

### 2. "Tags… > New tag…" opens "Edit item" with the tag field not visible - major
Steps: as above up to "New tag…".
Saw: window "Edit item" 560x490 with Kind / Content / Text tools / List / "More options" (collapsed);
focus is in "Content" (`entry "Content" [1145,524 516x128] {focused}`), no tag field. On the second
visit (More options stays open) focus is in "Title" (`entry "Title" [1145,836] {focused}`), still not
in "New tag". I expected a small box asking for the tag name.
Evidence: `13-new-tag-opens-edit-no-tag-field.png`.

### 3. The "New tag" box is cut off by the button bar after opening "More options" - minor
Steps: as issue 2, then click "More options".
Saw: window grows to 560x700 (a11y frame [1129,380 560x700]); `entry "New tag" [1145,1016 516x28]`
ends at y=1044 but the footer buttons start at y=1039 (`push button "Move to Trash" [1145,1039 131x28]`).
In the crop only about 8 px of the box's top edge show above the footer; "Privacy", "Pasting" and
"Trigger" are below it. Evidence: `14-new-tag-field-cut-off.png`.

### 4. A tag leaves no trace on the card - minor
Steps: after issue 1 done with Enter, look at the card in the Panel and in the Main window.
Saw: Panel card shows only the text; Main window card shows text and "Signatures". The tag exists
(Main sidebar: `list item "signoff" [9,338 216x28] value=1.0`).
Evidence: `34-main-card-tag.png` (492x68 card crop, no tag text), Panel a11y item has only the labels
"Alt+1" and the text.

### 5. Text with {braces} typed as a normal item is saved and pasted literally, no hint - major (for task 6)
Steps: `start fresh`, pin the Panel, type `Hello {name}, your invoice {number} is attached.` (typing
goes to search), click "Create “Hello {name}, your invoice {number…".
Saw: "Adds a text item to Signatures"; item icon is `image "Text"`; clicking it gives "Pasted into
Mail" with no question. The Getting-started card says "Placeholders in braces fill in when you use the
card", so I expected to be asked for name and number. Could not verify what text landed in Mail.
Evidence: `18-create-button-overflow.png`; a11y `list item "Hello {name}, your invoice {number} is
attached."` with `image "Text" [836,534 32x32]`.

### 6. Quick-add "Template" gives no hint of the field syntax; on a mistake the editor opens scrolled away from the error - major
Steps: `start fresh`; `New` > "New item"; click "Template"; type `Dear {name}, thank you for your
order.`; click "Add".
Saw: the quick-add box still shows only "Add an item… (Enter to save)" for Template. After "Add" a
window "New item" (560x700) opens with focus in "Title" at the bottom (`entry "Title" [1145,998 516x28]
{focused}`); the visible part starts at "{key:tab}" rows / "Examples" / "Rules". The red message is
above the viewport; I had to scroll up to see: "This template can’t be read: unknown
placeholder “{name}”, did you mean “{field:name}”? Placeholders are {field:Name}, {field:Name|default},
{choice:Name|a|b}, … To write a literal brace, double it: “{{” or “}}”." The first sentence is exactly
what I needed; the following 5 lines of syntax are a wall.
Evidence: `19-template-composer-no-hint.png`, `20-add-template-opens-editor-scrolled-to-title.png`,
`21-template-error.png` (error text rgb(169,29,36) on rgb(245,243,241): contrast 6.6:1, readable).

### 7. "Pasted into Mail" appears when the template card is clicked, before filling; nothing confirms the real paste - major (first half seen twice in fresh, not in sample)
Steps: `start fresh` with the items from tasks 5-6 (card 2 = text item selected, card 3 = template),
Panel pinned; wait until no toast; click the template card.
Saw: "Fill in template" opens and the Panel shows "Pasted into Mail" at the same moment (a11y count of
"Pasted into" 0 before the click, present 0.5 s after), although nothing is filled in. After filling
and clicking "Paste" the window closes and no toast appears at all (polled 5 times over 1.5 s: 0). In
the sample library the early toast did not appear (pinned and unpinned), but the missing confirmation
after "Paste" did: polled 4 times, 0; and the unpinned Panel stayed open, whereas a plain card shows
the toast and hides after about 1 s.
Evidence: `22-pasted-toast-while-fill-open.png` (label "Pasted into Mail" [812,760 296x40] while frame
"Fill in template" is active), `26-no-toast-after-template-paste.png`. Could not verify what, if
anything, reached Mail in either case.

### 8. "Fill in template": the "This field is required" text collides with "Preview"; window jumps while typing and opens far from the Panel - minor
Steps: `start fresh` (or `sample`, "Invoice reminder"); click the template card; type a Name, leave
the second field empty; click "Paste".
Saw: red "This field is required" `[216,199 110x16]` (y 199-215) and the label "Preview" `[196,211
408x16]` overlap by 4 px; in the crop the red text is cut at the bottom by "Preview". The window opens
at the top-left (frame [180,2 440x297], another time [180,31]) while the Panel is at [800,360], about
620 px away from my pointer. Its height changes as I type (297 -> 314 -> 356 px; "Paste" moved from
y=259 to 276, 305, 325; in sample 318 -> 276), so the button I was heading for moves.
Evidence: `25-required-error-overlaps-preview.png`, `23-fill-in-template.png`, `24-fill-in-filled.png`.
The window position may depend on the test machine; unverified on Windows.

### 9. Copy on a card makes the whole Panel disappear - minor (could be a blocker without a tray icon)
Steps: `start fresh --wipe`, finish welcome, click the Copy button on card 1 (`push button "Copy"
[391,484 32x32]`).
Saw: 0.5 s later the screen crop is black, `windows` lists nothing, the app still runs. I saw no
"Copied" message before it went. With "Keep Panel open" pressed the same click shows a "Copied" toast
and stays. I wanted to copy and then use "Save from clipboard"; I had to restart.
Evidence: `08-copied-toast.png` (pinned case); unpinned: `windows` output empty. In this build there is
no tray icon or hotkey to bring it back, so severity on Windows is unverified.

### 10. "Help > Tips" is promised but is not in any Help menu - major for a newcomer
Steps: `start sample` (same on fresh); Panel "More" (…) > "Help"; then "Open Main window" > "Help".
Saw: Getting-started card: "Help > Tips has short cards with a picture and a Try it button each. Open
it from Help, or from the tray icon’s menu." Welcome step 5: "You can open them again from Help."
Panel Help holds "Keyboard shortcuts", "Troubleshoot…", "User guide", "About Snipdeck". Main Help holds
"User guide", "Keyboard shortcuts", "Troubleshoot…", "About Snipdeck", "Recent messages", "Hide Panel".
No "Tips". Typing "tips" in "Commands (Ctrl+K)" returns only "Go to list “Email replies” on Work" and
"Go to list “Errands” on Personal".
Evidence: `32-main-help-menu-no-tips.png`, `30-help-submenu-clipped.png`,
`33-commands-tips-no-result.png` (a11y `list box "Commands" [343,112 416x64]`, 2 items). Not tried:
the "See the tips" button on welcome step 5 (it may be the only door), tray menu (absent here).

### 11. "User guide" answers "Couldn't open the link" - could not test here
Steps: `start sample`; Help > "User guide" (Panel or Main).
Saw: toast "Couldn't open the link" (label [390,660 194x40] in Main). Probably the missing browser in
the test build. The text does not say which link or what else to do; with Tips missing (issue 10) I
had no in-app help at all. Evidence: `31-user-guide-couldnt-open-link.png`.

### 12. Getting-started tips are cut after about 30 characters and have no tooltip - minor
Steps: `start fresh --wipe`, finish welcome, hover card 4 for 2 s.
Saw: "Right-click a card, or press the Menu key,…" (label box [257,678 230x16], full text is 163
characters); on the hovered/selected card the three buttons shrink it to 128 px: "This text was pasted
…" / "Right-click a card, or …". No tooltip after 2 s. The cards that are meant to teach cannot be
read in the Panel without opening them.
Evidence: `06-truncated-tips-no-tooltip.png`.

### 13. Card right-click menu and the Help submenu do not fit the Panel - minor
Steps: (a) `start fresh`, right-click a card. (b) `start sample`, "More" > "Help".
Saw: (a) the menu ends at "Group…" cut in half with a small "v"; I could reach "Tags…" only because it
was the last full row. (b) "Help" opens inside the same menu; only "Keyboard shortcuts" shows, and
`list item "Troubleshoot…" [829,763 249x28]` (to y=791) runs past the menu box `[825,368 257x416]`
(to y=784); "User guide", "About Snipdeck", "Quit" need a wheel scroll.
Evidence: `12-context-menu-clipped.png`, `30-help-submenu-clipped.png`.

### 14. "Create “…”" button is wider than the Panel - polish
Steps: `start fresh`, type a 48-character phrase that matches nothing.
Saw: `push button "Create “Hello {name}, your invoice {number} is attached.”" [824,662 389x36]` reaches
x=1213; the Panel ends at x=1120, so 93 px (and the end of the text) are cut; "Clear search"
[824,730 389x28] is off-centre for the same reason. Evidence: `18-create-button-overflow.png`.

### 15. Search suggestion covers the match count and the top of the first result - polish
Steps: `start sample`, pin, search icon, type `address`.
Saw: `list box "Search suggestions" [808,470 187x42]` ("Addresses", to y=512) lies over `label
"2 matches in all boards" [808,472 304x20]` and the first result's title `[878,504 86x20]` (8 px).
Evidence: `28-search-suggestion-covers-result.png`.

### 16. Third list already pushes the first tab out of view - polish
Steps: `start fresh`, "+" > name "Signatures" > Save.
Saw: tabs read "‹ ‹ed  Snippets  Signatures  +": "Getting started" is reduced to "ed" behind a
`push button "Scroll left" [880,428 24x24]`. The Blue colour I chose shows only as the 2 px underline
of the selected tab (pixel (1043,454) = rgb(40,112,212)). Evidence: `11-new-list-tabs-overflow.png`.

### 17. Words I did not understand - polish
"Quick capture - Not set" and "Paste next" (welcome step 2, `02-shortcuts-step2.png`); "Paste stack
(mark items)" greyed out, "Pause shortcuts", "Commands…" (Panel "More" menu, `29-panel-more-menu.png`);
"Add to paste stack", "Group…" (card menu). On step 2, "Ready. Press Test to check it." did not tell me
whether testing was required. No measurement beyond the quoted text.

### Not app bugs / could not verify
- Outside clipboard not seen by the app ("Nothing to save. Copy some text first." while `clipget` had
  text): stated limit of the test build. The toast stays about 3.5 s (present at 3.3 s, gone at 3.9 s).
- My first template was saved with its text twice ("…{field:Order number}.Dear {field:Name}…"). One of
  my typing commands seemed to do nothing and I repeated it; I believe this is the driver, not the app.
- The Main window opened at [1,20], partly over the Panel; placement is the test window manager's.
  File dialogs, tray, hotkeys, the real paste target: not testable.

## 3. What worked well
- Welcome step 1 says what the app is in one sentence; step count and Skip/Back/Next are clear.
- "Click me to paste" card + footer "Pastes into Mail": pasting needed no explanation.
- `New` menu wording: "Save from clipboard", "New item", "New list".
- "Saved to Snippets. The same text was already in Getting started." and the Undo/Edit buttons in the
  "Saved to …" toast.
- Search: instant, highlights the word, shows board and list, forgives "adress", says "1 match in all
  boards"; the empty result offers to create the item.
- "New list" dialog with live preview; empty list state ("This list is empty - Copy something, then
  save it here." with two buttons).
- "Fill in template": field names, "Required", live Preview, clear "Paste" button.
- The template error's first sentence ("unknown placeholder “{name}”, did you mean “{field:name}”?").
- Icon buttons have tooltips ("Copy") and the pin "Keep Panel open" does what it says.
