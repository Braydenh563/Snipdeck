# P6 – returning casual user, one week away (slot 6)

Persona: average user, set Snipdeck up a week ago with about a dozen everyday snippets, has
forgotten how it works. Default settings, mouse and common keys. Started with
`drive 6 start fresh` (no `--wipe`); the library of 12 items in list "Snippets" plus the
"Getting started" list was there.

Driver calls in total: 196 (4 set-up, 191 on tasks, 1 stop). The budget was "near 180"; I went
16 over, mostly in task 4. Every count below is one `drive` invocation, including screenshots,
crops and a11y reads (about two thirds of every count is looking, not acting).

Not tested: the Main window (never opened it), tags, groups, the tray, global shortcuts, the
real paste target, start-up and Panel-position settings (I did not scroll that far in Settings).

## 1. Tasks

| # | Task | Result | Driver calls |
|---|------|--------|--------------|
| 1 | Re-orient, paste two snippets | success | 25 |
| 2 | Find three items by eye, then by search | success, with two misses on the way | 18 |
| 3 | Edit two items, name unnamed ones | success | 38 |
| 4 | Make a list, move four, reorder, pin | success, with one wrong move that I undid | 63 |
| 5 | Change two settings, check, restart, re-check | partial: text size did not reach the Panel until restart | 27 |
| 6 | Delete two, change my mind about one | success | 20 |

### Task 1 – re-orient and paste (success, 25)
- What I saw: a small 320x480 window, a list "Snippets" with numbered cards, and a footer
  "Pastes into Mail". Nothing on the first screen says "click a card to paste"; the footer is
  the only hint. I guessed a click, and it worked.
- First click (on "Best wishes,"): when I looked about two seconds later there was no message
  left on screen, only the selection had moved (`02-after-click.png`). I was not sure it had
  pasted. Second click ("Thanks,"), captured at once, showed the toast "Pasted into Mail" and a
  tick in place of the row number (`03-after-click2.png`). So the confirmation exists but is
  easy to miss, and it does not say what was pasted.
- Relearned from the "Getting started" tab: "Click me to paste", "Shift+click to copy",
  "Right-click for more". The explanations are cut off in the Panel ("Shift+click (or
  Shift+Enter) only copies a ...", `04-getting-started.png`), so the list reminded me of the
  headlines only.
- Second paste with Alt+9 (the link): worked, toast "Pasted into Mail" (`06-alt9.png`). I only
  knew the grey numbers mean Alt+number because the accessibility tree says `label "Alt+1"`;
  on screen it is a bare "1". Items 10 to 12 have no number.
- Learnable without help: yes for clicking; no for Alt+number.

### Task 2 – find old items (success, 18)
- By eye: one scroll showed all 12. Three of them are hard to recognise because the title is
  only the first line: "Hi,", "Thanks," and "Kind regards,".
- Search (magnifier, then typing): "holiday" for my out-of-office reply gave "Nothing matches
  “holiday”." with a big black button "Create “holiday”" and a footer "Enter creates “holiday”
  in Snippets" (`07-search-holiday.png`). "office" found it: "1 match in all boards", with the
  word highlighted (`08-search-office.png`). "phone" found nothing although I have a phone
  number saved (its text was "Accounts desk: 020 7946 0155"). "invoice" gave "2 matches in all
  boards" (`09-search-invoice.png`).
- Learnable: yes. The search itself is quick and the "Default · Snippets" line under each
  result is useful.

### Task 3 – edit two items and name them (success, 38)
- Pencil button on the hovered row opened a separate "Edit item" window (560x700) beside the
  Panel. It opened with "More options" already expanded and the cursor in the empty Title box
  ("Optional: the first line of the text is used"), not in Content (`10-edit-item.png`). Good
  for naming, but I came to change a number and had to click into Content first.
- Changed 020 7946 0155 to 0199, titled it "Accounts phone", Save: toast "Saved to Snippets"
  (`12-after-save.png`). The same number also sits in "Best wishes," and in the out-of-office
  reply; the app did not tell me, and I saw it only because my search happened to list the
  other item still showing "…he Accounts desk on 020 7946 0155."
- Second edit through right-click > "Edit…": titled "Ask for PO number", replaced the text,
  saved with Ctrl+Enter (learned from the Save button's description). Worked.
- Naming is possible only inside the editor; I did not find a rename on the card itself.
  I named two of the unnamed items and left "Hi," unnamed for lack of budget.

### Task 4 – organise (success, 63)
- Chose a list rather than a tag, because the lists are tabs I can see at the top and I think
  in folders; "Tags…" is far down a right-click menu and I do not remember what tags did here.
- "+" (Add list): my first click, straight after closing search with Esc, showed only the
  tooltip "Add list" and no window (`14-add-list.png`); the second click opened "New list"
  (`16-new-list.png`). Typed "Replies", Enter: toast "List saved", new tab selected, empty state
  "This list is empty / Copy something, then save it here."
- Moving: dragging a card onto the "Replies" tab worked first time: "Moved 1 item to Replies"
  (`18-after-drag.png`). Right-click > "Move to list…" > "Replies" also worked
  (`19-move-to-list.png`).
- After each move the list re-scrolled, so my next drag at the same screen position picked a
  different card: one drag moved nothing and one moved "Deliveries: ..." by mistake. The toast
  said only "Moved 1 item to Replies" (no item name, no Undo button, `20-moved.png`). Ctrl+Z
  gave "Undid move" and put it back.
- Reorder: dragged "Ask for PO number" from row 4 to the top: "Moved to position 1 of 4". Clear.
- Pin: right-click > "Pin": toast "Item pinned" and a chip "Ask for PO number" appeared in a
  strip above the list (`22-pinned.png`). It was still there on the Snippets tab and after the
  restart.

### Task 5 – settings (partial, 27)
- "..." > "Settings…" opened a 640x760 window that starts with "Shortcuts"; "Appearance" is the
  second block (`23-settings.png`). The header says "Changes apply at once."
- Theme > Dark: applied at once in Settings and Panel, toast "Theme: Dark".
- Text size > "125 %" (the grey second lines are small for me): the Settings window grew at
  once, the Panel did not. It grew only after the restart (issue 1).
- After `drive 6 start fresh`: Dark, 125 %, the Replies list, the order and the pin were all
  still there (`27-after-restart.png`). At 125 % the Panel loses several labels (issue 2).

### Task 6 – tidy up (success, 20)
- I could not select a card with a plain click to delete it (a click pastes), so I used
  right-click. "Move to Trash" is the last of 15 entries and was below the visible part of the
  menu; I had to scroll the menu to find it (issue 3).
- "milk, stamps, ring dentist" > "Move to Trash": no question asked, toast "Moved 1 item to the
  Trash" with "Undo" (`29-trashed.png`).
- Trashed "Deliveries: ..." the same way, changed my mind, Ctrl+Z: "Restored 1 item", back in
  its old place as row 5 (`30-undo-trash.png`).

## 2. Issues

### 1. Text size changes the Settings window at once but the Panel only after a restart (major)
Steps: `drive 6 start fresh`; "..." (1066,404) > "Settings…"; Appearance > Text size > "125 %".
Seen: Settings header reads "Changes apply at once." Settings text grew immediately
(`26-settings-after-125.png`; the Theme row went from 596x48 to 596x55 in the a11y tree). The
Panel did not change: the title "Ask for PO number" measured 109 px wide (x 89 to 198) before
the change (`22-pinned.png`) and 108 px (x 89 to 197) after it (`25-panel-dark-125.png`). After
restarting it measured 137 px (x 89 to 226, `27-after-restart.png`) and rows went from 56 to
61 px high. Dark theme, changed in the same visit, did apply to the Panel at once.
Not verified: whether closing and reopening only the Panel would have been enough.

### 2. At 125 % text the 320 px Panel drops labels and clips names (major)
Steps: as issue 1, then `drive 6 start fresh`.
Seen (`27-after-restart.png`): the board name reads "Def…" instead of "Default"; the "New"
button is a bare "+"; "Open Main window" in the footer is a bare icon; the first tab
"Getting started" shows as the single letter "d" (a11y: tab at x=800, width 128, inside a tab
strip that starts at x=876). The window stays 320x480. 125 % is the smallest step up.

### 3. "Move to Trash" is hidden below the fold of the right-click menu (major)
Steps: `drive 6 start fresh`; right-click any card in "Snippets".
Seen: the menu has 15 entries and is confined to the 480 px Panel. At 100 % it ends at a
half-cut "Group…" with a small chevron (`13-context-menu.png`); at 125 % it ends at a half-cut
"Move down" (`28-menu-125.png`). a11y: "Move to Trash" at y=747 only after scrolling the menu
6 notches; before that the last entry in view was "Tags…" at y=777 of a window ending at 840
with the footer over it. A returning user looking for "Delete" sees no such word at all.
Also: the menu opened with the entry under the pointer already highlighted ("Move up" at 125 %,
"Move to list…" at 100 %).

### 4. After a search with no result, Enter creates a new item (major)
Steps: `drive 6 start fresh`; click the magnifier (924,404); type `holiday`.
Seen (`07-search-holiday.png`): "Nothing matches “holiday”." / "Searched every board and list."
/ button "Create “holiday”" (the most prominent thing on screen, about 260x36 px, black) /
"Adds a text item to Snippets" / "Clear search"; footer "Enter creates “holiday” in Snippets".
Pressing Enter after typing a search is a habit; here it would add a junk snippet.
Not verified: I did not press Enter, so I did not see what the created item looks like or
whether it offers an undo.

### 5. Paste confirmation is brief and does not say what was pasted (minor)
Steps: `drive 6 start fresh`; click the card "Best wishes,".
Seen: a screenshot taken about 2 s after the click shows no message, only the selection bar on
that row (`02-after-click.png`). A screenshot taken immediately after clicking "Thanks," shows
the toast "Pasted into Mail" (a11y `[848,760 220x40]`) and a tick replacing the row number
(`03-after-click2.png`). The toast covers the last visible card and names the target but not
the snippet. After the paste the selection bar jumped back to row 1, not the card I used.
Not verified: the exact time the toast stays; I cannot see the text land in this build.

### 6. Titles are the first line only, so greetings look alike (minor)
Steps: `drive 6 start fresh`; look at "Snippets", scroll down.
Seen: cards titled "Kind regards,", "Thanks,", "Hi,". The "Hi," card shows no second line at
all (`21-replies.png`, row 3: a11y has only `label "Hi," [878,774 17x20]`), because the second
line of its text is empty. "Out of office reply" shows just "Hello,…". The preview line holds
one line of the body even when that line is one word, in a 230 px wide space.

### 7. Search result does not show why it matched when the match is cut off (minor)
Steps: `drive 6 start fresh`; magnifier; type `invoice`.
Seen (`09-search-invoice.png`): "2 matches in all boards". Result 1 highlights "invoice".
Result 2 reads "Thanks for sending this over. Could y…" with no highlighted word and no body
line; the matching word is in the cut-off part of the title (a11y label width 230 px).

### 8. Hovering a card hides the end of its text behind the buttons (minor)
Steps: `drive 6 start fresh`; magnifier; type `desk`; move the mouse over the first result.
Seen (`12-after-save.png`): "Accounts desk: 020 7…" – the phone number, the whole point of the
card, is cut. a11y: the preview label is 128 px wide on the hovered or selected row and 230 px
on the others. To read a number I have to move the mouse off the card.

### 9. Move toast in the Panel has no Undo and no item name (minor)
Steps: `drive 6 start fresh`; drag any card from "Snippets" onto another list's tab.
Seen: "Moved 1 item to Replies" with only a close "x" (`20-moved.png`). The Trash toast does
have one: "Moved 1 item to the Trash  Undo" (`29-trashed.png`). Ctrl+Z works for both ("Undid
move", "Restored 1 item"), and "..." lists "Undo pin (Ctrl+Z)", but nothing in the move toast
says so. Because the list re-scrolls after every move, I moved the wrong card once and could
not tell from the toast which one.

### 10. Two different "pins" (minor)
Steps: `drive 6 start fresh`; look at the toolbar; then right-click a card > "Pin".
Seen: the toolbar has a highlighted pin icon whose name is "Keep Panel open" (a11y
`toggle button "Keep Panel open" [1016,388 32x32] {pressed}`), and the card menu has "Pin"
(Ctrl+P), which puts the card in a strip above the list. Looking for "pin a favourite" I
looked at the toolbar pin first. Its meaning is only in a tooltip.

### 11. Three lists already overflow the tab strip (minor)
Steps: `drive 6 start fresh`; "+" (1102,440); type `Replies`; Enter.
Seen (`17-tabs-clipped.png`): the tabs read "< tarted | Snippets | Replies"; "Getting started"
is cut to "tarted" (a11y: tab at x=847, strip starts at x=876, strip width 240 px for tabs of
105 + 68 + 60 px).

### 12. First click on "+" after Esc showed only the tooltip (minor, seen once)
Steps: `drive 6 start fresh`; magnifier; type `purchase`; Escape; click "+" at (1102,440).
Seen: after 0.6 s only the tooltip "Add list" and one window in `windows`
(`14-add-list.png`). A second click at the same spot opened "New list".
Not verified: I did not repeat it, so it may be a slow window rather than a lost click.

### 13. Editor opens with the cursor in Title, not in Content (polish)
Steps: `drive 6 start fresh`; hover a card with no title; click the pencil.
Seen: a11y-focus = `entry "Title" desc="0 of 200 characters" [1145,836 516x28]`, "More options"
expanded (`10-edit-item.png`). For an untitled card this nudges naming, which I liked, but
typing straight away puts the new text in the wrong box. In the same window the a11y tree
places the "New tag" box at `[1145,1016 516x28]` and "Move to Trash" at `[1145,1039 131x28]`,
5 px of overlap; on screen the tag box is cut by the button bar.
Not verified: whether a card that already has a title opens with the cursor in Content.

### 14. Thin stacked outlines at the top and bottom of a scrolled list (polish)
Steps: `drive 6 start fresh`; scroll the "Snippets" list down 5 notches.
Seen (`05-scrolled.png`, enlarged in `31-strip-zoom.png`): between y=110 and y=119 of the crop
there are lines of colour (222,220,216) on a (251,250,247) background forming two nested flat
boxes about 10 px high, across the whole list width; the same shape sits above "New item". It
looks like squashed cards. Cause unknown.

### 15. Right-click menu entries are announced as list items (polish, a11y)
Steps: `drive 6 start fresh`; right-click a card; read the tree.
Seen: `list item "Use" desc="Enter" [891,372 217x28]`, `list item "Move to list…"`; no menu or
menu-item role. In the "Move to list…" submenu the current list "Snippets" is offered,
highlighted, with no mark that the card is already there (`19-move-to-list.png`).

## 3. What worked well
- One click pastes, and the footer "Pastes into Mail" says where it will go.
- Search is instant, searches every board, highlights the word and shows "Default · Snippets".
- Dragging a card onto a list tab, and dragging to reorder ("Moved to position 1 of 4").
- Undo: Ctrl+Z reversed a move and a delete, and deleting goes to a Trash with an Undo button.
- Everything I changed survived the restart: edits, the new list, order, pin, theme, text size.
- The editor's "Optional: the first line of the text is used" explains titles in one line.
- Text contrast measured fine: grey preview text (93,90,87) on (251,250,247) = 6.6:1 in light;
  (158,156,152) on (23,22,19) = 6.6:1 in dark; row numbers (101,98,95) on (245,243,241) = 5.5:1.
