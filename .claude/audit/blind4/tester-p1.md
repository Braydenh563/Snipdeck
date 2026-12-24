# P1 blind test report (slot 1)

Persona: first-time office worker, mouse-first, no manual, default settings.
Run: `drive 1 start fresh --wipe`, screen 1920x1200, scale 1, light theme. One session, no restart.
About 80 shell calls (roughly 330 single driver commands; over the 140 budget). Evidence crops: `/opt/blind/reports/p1/`.
Coordinates are screen pixels; a11y lines are quoted as `[x,y WxH]`.

Positions used below: Panel first at 44,48 (320x480); after issue 3 it sat at 44,360, so later
coordinates are +312 in y. Editor windows open right of the Panel (374,88 or 374,400; 560x498).

## 1. Tasks

| # | Task | Result | Driver actions (approx.) | Learnable without help? |
|---|------|--------|--------------------------|-------------------------|
| 1 | First run | success | 8 | yes |
| 2 | Save eight things | success (clipboard button not testable here) | 60 | yes |
| 3 | Paste, get Panel back, paste again | partial: getting the Panel back was hard | 25 | pasting yes; Panel back no |
| 4 | Search | partial: no typo tolerance | 10 | yes |
| 5 | Own list, two snippets, tag | success with stumbles; list name not readable | 30 | mostly |
| 6 | Blank and date templates | success | 30 | yes (placeholder list is in the editor) |
| 7 | Edit last item, click + Delete, get it back | failure on two of three points | 35 | no |
| 8 | Pin four, compare menus | partial: only 2 of 4 visible | 15 | yes |
| 9 | Symbols / Styles, Recent | partial: text leaks into symbol search; Recent empty | 12 | yes |
| 10 | Help / tips | success | 4 | yes |

**Task 1.** Three windows opened at once: Panel, "Welcome to Snipdeck" (5 steps), main window. I clicked Next four
times and "Get started", leaving "Also keep what I copy?" on "No". In one sentence: "Snipdeck keeps the text you
paste again and again" and pastes a card into the app you were typing in when you click it. Hesitation: the main
window was active and covered the right part of the welcome text (issue 12).

**Task 2.** "+ New" in the Panel opens "New item" (Kind: Text / Code / Link / Template / Image / File, Content,
List, Save). Saved a 3-line reply (typed), link, phone number, office hours, address, two short replies and a
6-line Python snippet as Code. "New ▾ > Save from clipboard" answered "Nothing to save. Copy some text first."
(test-build limit; Ctrl+V in the editor worked, so I used that.) Code is shown in a fixed-width font with its
indentation while typing (09-code-edit.png) and afterwards: card has a `</>` icon and a fixed-width preview
"result = 0…" (10-panel-8.png). Saving the same text twice gives an "Already saved" dialog with "Keep editing /
Open it / Save anyway"; its sentence is cut (issue 7). Expected new cards at the top or bottom; they land in
second place (issue 9). The pasted link stayed kind "Text" (issue 15).

**Task 3.** One click on a card: the Panel disappears and a small dark message appears: "Pasted “Please find the
invoice attache…” into Mail". That message is the only sign. The Panel does not come back by itself and the main
window shows no button for it (issue 2); I found "Show Panel" only by opening Commands and typing "panel".
Second paste right after: "Pasted “Could we move our meeting to ne…” into Mail" - the right item each time. The
two messages appeared in different places (issue 11) and the Panel came back in a different place (issue 3).

**Task 4.** "invoice": "1 match in all boards", word highlighted, list name "Default · Snippets" under the card.
"invioce": "Nothing matches “invioce”." "Searched every board and list." plus a big "Create “invioce”" button.
"zebra": the same. Clear, but a typo finds nothing and Enter would create a junk item (issue 8).

**Task 5.** "+" at the right of the tabs opens "New list" (name, colour, icon, sort); typed "Customer replies",
Enter, toast "List saved". Right-click card > "Move to list…" > "Customer replies" twice; toast "Moved 1 item to
Customer replies  Undo". Right-click > "Tags…" shows only "New tag…", which opens the whole "Edit item" window
with a tag box; typed "urgent", Enter, Save. The tag is visible afterwards: plain grey text "urgent" on the card
in the Panel and a chip in the main window (both 5.75:1). Board name in the Panel reads "Def…" and the list name
is clipped or wrong (issues 4, 5): not readable.

**Task 6.** Kind "Template" shows a "Placeholders" list with buttons; `{field:Name}` "Asks for a value each
time" and `{pickdate:Date}` "Asks for a date, today if left empty" did the job. Clicking the card opens "Fill
in template" with a live preview ("Hello Mr Patel, thank you for calling."). Position: a11y `[0,844 440x356]`
while the Panel was `[44,360 320x480]`: directly under the Panel (4 px below its bottom edge), 44 px further
left, flush with the left and bottom screen edges. With the calendar open it grows upward to `[0,723 440x477]`
and covers the bottom 117 px of the Panel (40-calendar.png). Date field hint: "YYYY-MM-DD, empty for today".
Toasts: "Pasted “Hello …, thank you for calling.” into Mail", "Pasted “Your appointment is on …” into Mail".

**Task 7.** Scrolled a 9-item list to the bottom, edited item 9, saved: the list jumped back to the top with
item 1 selected (issue 6). Clicked card 3 and pressed Delete: card 1 went to the Trash, card 3 was pasted
(issue 1). I missed the 5-second Undo (issue 10) and got the cards back from Trash in the main window (hover,
"Restore", toast "Restored 1 item"); they returned to their old places.

**Task 8.** Right-click > Pin, four times. A strip appears above the list with two chips "Please find t…",
"Best wishes,…" and "+2 more"; the other two are in a popup. So two of four are visible (issue 13). Menus:

- Panel (no icons): Use, Copy, Paste as…, Edit…, Rename, Duplicate, Move to list…, Colour, Sensitive, Pin,
  Add to paste stack, Tags…, Group…, Move to Trash.
- Main window (icons on every row): Use, Copy, Paste as…, Edit…, Duplicate, Move to list…, Unpin, Move up,
  Move down, Tags…, Group…, Move to Trash.

Only the Panel has Rename, Colour, Sensitive and Add to paste stack; only the main window has Move up / Move
down at top level (in the Panel they sit inside "Move to list…"). 23-panel-ctx.png, 53-main-ctx.png.

**Task 9.** Smiley tab > "Styles": typed two lines in "Type text to restyle"; a list of styles appears (Bold,
Italic, Script…). Went to "Emoji" and back: my two lines were still there (good), but on the Emoji tab they
had become the symbol search (issue 14). "Recent" has no rows (I answered "No" in the welcome): it says "No
recent items", "Turn on “Keep what you copy in Recent” in Settings." with an "Open Settings" button. Click
behaviour in Recent not tested.

**Task 10.** "Help" at the bottom left of the main window: User guide (F1), Keyboard shortcuts, Tips,
Troubleshoot…, About Snipdeck, Recent messages, Hide Panel. "Tips" opens a Help window with picture cards and
"Try it" buttons (60-tips.png). The first tip says "Press your Panel shortcut in any app" without naming the
shortcut.

## 2. Issues

### 1. Delete removes the highlighted card, not the card just clicked - major
Steps: `drive 1 start fresh --wipe`; finish the welcome; save 9 items into "Snippets"; Panel pinned open ("Keep
Panel open"); item 1 is highlighted. `click 200 612` (card 3) then `key Delete`.
Saw: toast "Moved 1 item to the Trash  Undo". Card 1 ("Please find the invoice attached.") was gone; card 3
("Reference number:") was still there. Repeated with a 1.2 s wait between click and Delete: toast "Pasted “Out
of office until Monday.” into Mail" (the clicked card), a11y still showed card 1 `{selected}`, Delete trashed
card 1 ("Best wishes, Dana Reed, Accounts").
Evidence: 45-delete.png, 46-click-wait.png; main sidebar "Trash" value went 0 > 1 > 2.
Also: the toast does not name the deleted item, so the mistake is easy to miss.
Not verified: behaviour when the Panel is not pinned open (it hides on click).

### 2. After a paste the Panel is gone and nothing visible brings it back - major
Steps: `drive 1 start fresh --wipe`, finish the welcome, click any card in the Panel.
Saw: Panel window closed (`windows` lists only the main window and a 349x40 toast). Main toolbar at default
size has: Search, Undo, Redo, Commands, View, Detail pane, New item - no Panel button (12-main-top.png). View
menu has no Panel entry (13-viewmenu.png). Found "Show Panel" in Commands (Ctrl+K), and later as the last row
of the **Help** menu ("Hide Panel  Ctrl+Shift+Y", 59-help-menu.png). A toolbar button "Hide Panel
(Ctrl+Shift+Y)" `[785,253 32x32]` exists only while the sidebar is collapsed.
Not verified: the tray icon and the global shortcut (not available in this build), which may make this milder
on Windows. Why the sidebar collapsed once on its own (I never pressed Ctrl+B) I could not reproduce.

### 3. The Panel came back in a different place - minor
Steps: fresh start; paste (Panel hides); Commands > "Show Panel": Panel at 44,48. Paste again; Commands >
"Show Panel" again: Panel at 44,360 (`windows`: `x=44 y=360 w=320 h=480`). I never dragged it.
16-panel-moved.png.
Not verified: the rule behind it (pointer position, or the faked "Mail" window).

### 4. The Panel shows the wrong list name once there are three lists - major
Steps: fresh start, add a third list "Customer replies", choose "Snippets" from the "All lists" chevron.
Saw: the tab strip shows only "Customer replies" in grey; the list below is Snippets. a11y: `page tab
"Snippets" [57,424 68x32] {selected}` while the strip starts at x=120, so 5 px of the selected tab are in view;
`page tab "Customer replies" [127,424 117x32]` is not selected. Earlier state: "ted | Snippets | Cu" with names
cut mid-word under the arrows (24-moveto.png, 43-bottom.png).

### 5. Board name is cut to "Def…" - minor
Steps: fresh start, look at the top left of the Panel.
The board button is `[52,76 76x32]` but its label is 40 px wide and reads "Def…" for the 7-letter name
"Default" (03-after-save1.png). Contrast is fine (16.5:1); it is only the cut.

### 6. Saving an edit throws the list back to the top - major
Steps: fresh start; Snippets with 9 items, `scroll 200 600 down 15` (items 5-9 visible), pencil on item 9, add
text, Save.
Saw: toast "Saved to Snippets"; list shows items 1-5 again, item 1 selected (43-bottom.png before,
44-after-edit.png after; first visible row changed from "12 Harbour Street…" to "Please find the invoice
attached.").

### 7. "Already saved" sentence is cut mid-word - minor
Steps: fresh start; save "Our office is open Monday to Friday, 9:00 to 17:30." twice.
Saw: "This text is already saved as Our office is open Monday to Friday, 9:0 in Snippets." - the title stops
at "9:0", with no quotation marks and no "…" (08-dup.png; a11y `panel "Already saved" desc="…9:0 in
Snippets."`). The dialog and its three buttons are otherwise clear.

### 8. Search has no typo tolerance and offers to create the typo - minor
Steps: fresh start with an item containing "invoice"; Panel search, type "invioce".
Saw: "No matches in all boards", "Nothing matches “invioce”.", primary button "Create “invioce”", footer
"Enter creates “invioc…”" (17-search-typo.png). One Enter makes a junk card (not pressed, so not verified).

### 9. New cards land in second place - minor
Steps: fresh start; with card 1 selected, save several new items.
Saw: each new card appears at position 2, pushing the earlier ones down (order after 4 saves: first, 4th, 3rd,
2nd; 08-dup.png). After "Saved to Snippets" from another tab the Panel also stays on the old tab, so the new
card is not shown at all (03-after-save1.png).

### 10. Undo toast lasts about 5 seconds and clicks then fall through - minor
Steps: fresh start, Panel pinned open, `key Delete` on a selected card, wait.
Measured by pixel at (100,752) after Delete: dark until 4.9 s, gone at 5.7 s. A click on the "Undo" spot
(288,752) after that hit the pencil of the card underneath and opened "Edit item" (48-stray-edit.png).

### 11. Messages overlap or move - polish
- A hover tooltip covered the toast "Moved 1 item to Customer replies  Undo": only "Moved 1 ite" and "ndo" were
  readable (25-moved1.png).
- Paste toasts appeared at 30,93 (349x40) the first time and 777,4 (365x40) the second (11-paste1.png,
  14-paste2.png).
- The tooltip for a Code card shows the code in a proportional font (25-moved1.png).

### 12. First run: main window covers part of the Welcome window - minor
Steps: `drive 1 start fresh --wipe`.
`windows` at start: Welcome `x=2 w=560`, main window `x=411`, main ACTIVE. The right 150 px of the welcome text
are hidden ("Click e…", 01-firstrun-left.png). The Next button stays visible.
Not verified: may be this Linux window manager.

### 13. Only two of four pinned items are visible - minor
Steps: fresh start, right-click > Pin on four cards in the Panel.
Strip `[44,456 320x36]`; chips 117 px wide each, texts cut to about 13 characters; "+2 more" popup holds the
rest (51-pin4.png, 52-pin-more.png). Pinned cards carry no pin mark in the list itself.

### 14. Restyle text becomes the symbol search - minor
Steps: fresh start; smiley tab > Styles, type "Big sale today", Return, "Second line here"; click "Emoji".
Saw: the one-line search box (32 px high) holds both lines, cut at top and bottom, and the page says "No
symbols match “Big sale today Second line here”" (57-emoji-tab.png). Also: the "Styles" tab is cut to "Sty" at
the Panel edge when the smiley tab opens (`[336,496 52x32]`, Panel ends at x=364; 54-symbols.png); style
samples show "Big.sale.today…" with dots for spaces and the first row is cut at the top (56-styles-typed.png).
One emoji shows as a box "01F AE8". The last three may be fonts of this Linux build: not verified.

### 15. Smaller things - polish
- A pasted web address is saved as kind "Text" (T icon), not "Link" (10-panel-8.png).
- Template editor: the "Placeholders" list is cut after 2.5 rows; the window stays 498 px high and
  `{pickdate:Date}` needs scrolling to find (32-template-editor.png). Example "{date+1d} → 2026-10-18" is not
  tomorrow (today's stamps in the app read 2026-12-06).
- "Tags… > New tag…" opens the full item editor, scrolled so the Kind row is half cut (30-edit-tags.png).
- First click on "+" (Add list) right after closing search only showed the tooltip "Add list"; the second
  click worked. Seen once, not reproduced.
- Pop-up menus and calendar day cells mostly did not appear in the a11y tree (New ▾ menu, calendar days).

## 3. What worked well
- Welcome is short, has Skip and Back, and explains the privacy choice.
- New item window is plain: six kinds with icons, one text box, a list chooser, Save.
- Code keeps fixed-width font and indentation in the editor and on the card.
- Duplicate check, "Discard your changes?" check, and Undo on move / delete / pin toasts.
- Paste toast names the right item every time; footer always says "Pastes into Mail".
- Search highlights the match and says which board and list it is in.
- Template fill-in window has a live preview and a calendar; the placeholder list explains each code.
- Trash restores cards to their old position. Empty states (empty list, Recent off) say what to do next.
