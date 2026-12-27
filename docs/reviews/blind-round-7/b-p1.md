# Snipdeck blind test, slot 1: keyboard only, sighted (scale 1, light theme)

No mouse command was used. `drive focus` was used twice as a stand-in for Alt+Tab (task 8, and once to return).
Crops are in /opt/blind/reports/p1/.

## 1. Tasks
| # | Task | Result | Driver calls (approx) | Hesitated | Expected | Happened |
|---|------|--------|------|------|------|------|
|1|First launch|done|20|Looking for how to drive it by keys|Welcome tells me Enter/Tab/search/help keys|5 steps all passable by Tab/Enter. It teaches global shortcuts, Ctrl+N, Menu key; not Ctrl+K, Ctrl+/ or Enter to use. Ctrl+N and Menu were true. F1 gave "Couldn't open the link". Found Ctrl+/ via Ctrl+K|
|2|Booking with 3 questions, use twice|done|20|none much|-|"Ask each time..." + Shift-select worked well; "Use last answers" solved the repeat|
|3|Priya -> ask for name|done with trouble|10|Priya was still pre-filled|an empty question|Kept "Priya" as suggestion; had to delete "\|Priya" from the code by hand|
|4|Leave one empty|done with trouble|5|no warning|a warning before sending|Field with a suggestion: blank is sent silently. Field without: blocked with "This field is required"|
|5|Delete/restore; reuse most recent|done with trouble|35|"Recent" is not recently used|Recent = what I used|Del + Ctrl+Z fine; Sort by > "Recently used" works but see P1|
|6|Second board, rename, delete, restore|done with trouble|35|"Move to list" offers only this board's lists|move items to a board|Had to move the whole list: Manage lists > Edit > Board. Delete confirm and Trash restore were very clear|
|7|Change colour, other format|done|10|-|-|Colour detected with swatch; HEX/RGB/HSL... panel with copy buttons; "Copied" shown (clipboard itself not testable here)|
|8|Panel <-> Main, Settings|done with trouble|10|no in-app way from Main to Panel|a command|Panel "Open Main window" (Tab+Enter) and Ctrl+, / Esc work. Back to Panel needed Alt+Tab stand-in|

## 2. Problems

### P1. After using items in "Recently used" order, highlight and keyboard focus sit on different rows; Delete trashes the unhighlighted one. MAJOR
Steps: `start fresh` (library with a few items already used), Sort by > Recently used, in the list arrow to a row below the top (e.g. 4th, "Shift+click to copy"), Enter, then Enter again.
Seen: list re-sorts. Row 1 "Shift+click to copy" has the blue selected fill; row 4 "Hi {field:Customer}, ..." has the focus ring, and the detail pane shows row 4. Toast: 'Pasted "Shift+click to copy" into Mail'. Pressing Delete here removed "Hi {field:Customer}" (the ring row), not the blue one (Ctrl+Z restored it). In a first occurrence (blue "Click me to paste", ring "Hi {field:Customer}") pressing Enter opened the Customer fill form, i.e. used the ring row.
Evidence: selection-vs-focus-mismatch.png, three-current-items.png. Reproduced twice. Not tried from a wiped library.

### P2. "Ask each time" keeps the old customer name pre-filled. MAJOR
Steps: new item "Hi Priya, your order has shipped", F2, select "Priya", "Ask each time...", name it "Customer", save; Enter on the item, Enter again.
Seen: 'asks for "Customer" each time you use this item, and suggests "Priya"'. The form opens with "Priya" filled and selected; the second Enter pasted it ('Pasted "Hi ..., your order has shipped" into Mail'). This is the mistake I was trying to stop. I saw no option to drop the suggestion; deleting "|Priya" from {field:Customer|Priya} made it show "Required". The same keeps a real guest name inside the booking item and its title.

### P3. Emptied field that has a suggestion is sent blank with no warning. MAJOR
Steps: use the booking item, select all in Room, Backspace, Ctrl+Enter.
Seen: no "Required", no message; Paste stays enabled; the only clue is a double space in Preview "in room  is confirmed." It pasted. Compare P2's field without a suggestion, which shows "This field is required" and blocks.

### P4. Keyboard focus is lost after saving in Manage boards / Manage lists; Esc is dead. MAJOR (keyboard)
Steps: Ctrl+K "Manage boards", Tab to "Edit board Front desk", Enter, type a name, Enter.
Seen: back in Manage boards with no focus ring; a11y-focus says "no focused element exposed"; two Esc presses do not close it. Pressing Tab restores focus (it restarts from the top, so about 8 Tabs to get back to the same row). Same symptom after saving "Edit list" from Manage lists (Esc twice and Ctrl+K did nothing).

### P5. Two focus rings at once in the fill form. MINOR
Steps: fill the booking item with "Use last answers", then clear Room.
Seen: blue ring on both the Room field (real focus per a11y) and the "Use last answers" button. empty-field-two-rings.png

### P6. Focus ring on the welcome Yes/No control shows only its top edge. MINOR
Steps: `start fresh --wipe`, Tab until "No" is focused (third Tab from Next).
Seen: a 2 px blue line (RGB 40,112,212) at y=807-808 over control [706,813 496x24]; nothing on the sides or bottom. It looks like a divider, not focus; this is the clipboard-history consent choice and Left arrow flips it at once. welcome-radio-focus.png

### P7. Tooltip of "Ask each time..." covers the text I just selected. MINOR
Steps: in New item type a line, select a word with Shift+arrows, Shift+Tab to "Ask each time...".
Seen: black tooltip over the first lines of the Content box (box [1125,164 516x128]), so I cannot check the selection before pressing Enter. Esc dismisses it. tooltip-covers-text.png
Related: "Add question" stays disabled if nothing is selected, even after typing a name; no way to insert a question at the cursor from that bar (add-question-disabled.png). The "Select the part of the text that changes" hint does explain it.

### P8. Detail pane "Used" count does not refresh after a paste. MINOR
Enter on "Shift+click to copy" (Used: Never): toast says pasted, pane still "Used: Never" 3+ s later.

### P9. New item is not selected after saving when sorted by Recently used. MINOR
Saved "#1f6feb"; selection and detail stayed on the first row, the new item at the bottom (F2 would have edited another item). With Manual order the new item was selected.

### P10. Colours opened from the Main window shows a focused field that does not get my typing. MINOR, may be this Linux build
Ctrl+K > Colours: the Panel's hex field has a focus ring and selected text, but Main stays the active window and typing "#0a5cc2" changed nothing. Verify on Windows.

### P11. Polish
- Untitled template items are titled with raw code: "Hi {field:Guest name|Alex}, your booking on {field:Date|12 January} in ..." (list, detail, toast uses "Hi ..., your booking on ... in room...").
- Help > Shortcuts: the note "Undo and Redo reach the last 100 changes ... closes o" is cut at the right edge (help-note-clipped.png).
- Colour panel: HSL, HSB, CMYK and OKLCH values are cut with "..." at the default window size (colour-formats-truncated.png); a developer cannot read them on screen.

### Confusion (not bugs)
- "Recent" in the sidebar means copied text (off by default), not recently used items; used items are only under Sort by.
- No command to move items to another board, or to go from Main to the Panel (Ctrl+K "panel": Reset size, Keep open, Hide).
- Welcome speaks mostly in mouse terms ("Click one to paste it there"); no mention of Ctrl+K, Ctrl+/ or Enter.

## 3. Three worst moments
1. Delete removed a different snippet from the one highlighted (P1).
2. After making the app "ask for the name", Enter still sent "Priya" (P2).
3. Renaming a board left me with no focus and Esc doing nothing (P4).

## 4. What worked well
"Ask each time..." from a selection, all by keyboard; live preview; "Use last answers"; Ctrl+K palette with shortcuts shown and Ctrl+/ sheet; Del + Ctrl+Z with toast; board delete confirmation (focus on Cancel) and Trash restore; colour detection and conversions; Esc returns focus to where I was from Settings.

## Not testable / not verified
Global hotkeys, tray, real paste into another app, system clipboard after "Copy" (clipget returned nothing), F1's web link ("Couldn't open the link", presumably no browser here; it is the first key I tried for help), offline, high contrast, scaling, screen reader speech. Starting the sample library: it has no "Priya" reply, so I created it in the fresh one. App error log was empty at the end.
