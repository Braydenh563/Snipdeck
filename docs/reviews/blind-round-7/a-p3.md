# P3 – low vision (high contrast, 225 % scale, Windows text size, dark)

22 Dec 2026, 12:42–13:06. Screenshots in `p3/`.

**Data loss: none seen. Crashes: none. Blocked: bringing back ONE list from a safety copy (task 8, issue 5).**
**Most serious: two windows shrink by themselves at 150 % and 225 % scale and hide what I just asked for (issue 1); with large text the main window is bigger than the screen (issue 2) and the Panel cannot show an item (issue 3).**

## 1. Tasks

| # | Result | What happened | Findable without help? |
|---|---|---|---|
| 1 First start | done | 5 steps, all text and buttons whole. Step 1 needs scrolling (scroll bar visible, "Next" always on screen). At the first start the Welcome window lay completely behind the main window; I found it through the window list (may be the test window manager). | Yes, once the window was in front |
| 2 Save three, "ask for three" | done | "Ask each time…" is well named and the selection stays marked while I name the question. The first question got "<name>" as suggested answer because I had typed that; the `{field:Name}` button did not do that. Second use: "Use last answers" filled in name and day and kept my new number. `landed`: "Dear Bob, your parcel 99 arrives on Monday". Remembered answers are clear: they are listed next to a button and the fields start empty. | Yes |
| 3 Leave one out | done with trouble | Before accepting: yes, "‹day›" in the preview and "Required" by the field. On "Paste" it refuses, but the window shrinks and cuts off the reason (issue 1). | Yes |
| 4 Ask for "Tom" | done | "Tom" black on cyan; afterwards "Snipdeck asks for “Who” each time you use this item, and suggests “Tom”." with Undo. The best moment of the test. | Yes |
| 5 Named section | done with trouble | Not in the list's menu. It is called "Group" (item menu, Ctrl+G); the command search does find it under "section". Name row has an arrow, bold text, a count and no card border; items are indented. Folding works. | Only after a search |
| 6 Delete and bring back | done | Toast with Undo; Trash > Restore put it back in its section. Recent shows copies with source and time. | Yes |
| 7 Colours | done with trouble | Swatch plus HEX, RGB, HSL, HSB, CMYK, OKLCH and a name, each copied by a click. No way found to change the saved item itself: I typed the HSL value over it. Find and replace with "All" changed all three, also the lower-case one. | Yes, except changing the item |
| 8 Safety copy | copy and full restore done; one list **not done** | "Back up now" and "Restore" are easy. The question appears inside Settings, fits and is readable, but has no rows to choose from (issue 5). | Copy yes |
| 9 Password | done | Set, lock (Ctrl+K "lock"), wrong password ("That password is not right. Try again."), unlock: all whole and readable. | Yes |
| 10 Settings | done with trouble | Searching "text size" finds it. Rows are whole at 225 %. The largest text pushes windows off the screen (issue 2). Measurements in section 3. | Yes |
| 11 damaged / inuse | done | "inuse": whole and clear. "damaged": the only notice is a toast that goes away (issue 6). | – |
| 12 failed update | done | "Your library was left as it was" and "Nothing is deleted" gave me the courage to press. "Start a new library…" > "Set library aside and start" > Settings > Restore: 12 items back, all that were in the last copy. | Yes, but nervously |

## 2. Issues

### 1. HIGH – At 150 % and 225 % scale, windows shrink by themselves and hide the thing I just opened
Repeated from fresh starts. At 100 % the same windows grow, as they should.

| Window, action | 100 % | 150 % | 225 % |
|---|---|---|---|
| "Fill in template", Paste with an answer missing | 440x357 → 440x397 | 660x536 → 480x414 | 990x803 → **720x518** (720x479 with one missing) |
| "New item", press "More options" | 560x530 → 560x700 | 840x1050 → 630x570 | 1260x1175 → **945x855** |

- Steps A: `start fresh --scale 2.25`; an item with three questions; Enter; fill in one; Ctrl+Return. The empty field is cut through the middle and "This field is required" is outside the visible part; I had to scroll to find it. `t3-shrink.png`, `t3-miss4.png`, `fill-shrunk-fresh.png`
- Steps B: `start fresh --scale 2.25`, Ctrl+N, type, click "More options". The window jumps to a smaller size, the view stays at the top, and the section I opened is not visible. The Kind buttons lose their words. `r-shr.png`, `r-shr3.png`
- A form with two questions (sample "Invoice reminder") did not resize and showed its message correctly.

### 2. HIGH – Large text makes the main window bigger than the screen
`start fresh --scale 2.25`, Settings > Text size > 225 %. Main window **2430x1823 on a 1920x1200 screen**, also after a restart. "New item", "Sort by", the item buttons and the lower part (Settings, Help, messages) are off the screen. The Settings window is 1721x1215, so its lower edge is off too. `t10-big.png`, `t10-big2.png`
- The Windows text size does the same (`start sample --scale 2.25 --wintext N`): 150: 1918x1215, 175: 1918x1418, 200: 2160x1620, 225: 2430x1823. With `--scale 1.5 --wintext 225`: 1650x1215.
- Not verified: whether real Windows would limit or maximise the window.

### 3. HIGH – Panel at Windows text size 225 %: no item visible, and the add form hides its text field
`start sample --hc --wintext 225`, seen in both high contrast and light. The Panel is 369x500.
- The hint "To paste several items in order…" takes 184 px. The item list has **17 px** left for cards of 93 px. `w-panel.png`
- Ctrl+N in the Panel: the text field is not visible, and the buttons read "More opti…", "Ca…" and **"…"**. The main button ("Add") has no readable word: its box is 57 px wide. `w-add.png`
- Closing the hint brings the next hint. `w-add2.png`

### 4. HIGH – High contrast: drop-down lists do not show which row is chosen by the keyboard or mouse
`start sample --hc`, Ctrl+comma, open "Jump to a section", press Down three times. The accessibility tree says "Opening the Panel" is focused and selected, but the screenshots before and after differ by **0 pixels**. Also seen on "Change the text" and "List" in the editor; there, hovering showed nothing either. `t7-dd1.png`, `t7-dd2.png`, `t10-jump.png`, `t7-listcb.png`
- The Sort menu does show a cyan frame (`t7-sort.png`). In the light theme the drop-down has a grey row, but it is faint: #ebe9e7 on #fbfaf7, about 1.2:1.

### 5. MEDIUM – No way to bring one list back from a safety copy
Settings > "backup" > Restore, and Import > ".snipdeck file". Both say only "12 items will be added. 2 lists are affected." (Restore said "1 list is affected.") with Cancel and Restore/Import. Searching the settings for "one list" gives "No settings match". `t8-r3.png`, `t8-imp.png`
- The count confuses too: after `start damaged` it said "7 items will be added. 0 lists are affected." `dm-4.png`

### 6. MEDIUM – "Your library couldn't be opened" is only a passing toast
`start damaged --scale 2.25`, twice. The message disappears after roughly 10 seconds. After that the window shows five example items and nothing says that my own library was set aside. With low vision I read slowly and could easily miss it. `dm-1.png`, `dm-2.png`

### 7. MEDIUM – High contrast: example text in empty fields looks like real text
`start fresh --hc --scale 2.25`. Example text is pure white (#ffffff on black, 21:1), the same as typed text. "No programs yet." stands above a field that seems to contain "notepad.exe"; "Replace with" looks like the replacement. `t9-1.png`, `t7-f2.png`
- The fill-in form does not have this problem: its empty fields are empty.

### 8. LOW – High contrast: working copy icons have the "not available" colour
Colour details: the copy icons are #3ff23f, the same green as a disabled Redo button, but they work. Disabled controls also come in two styles: green in most places, dimmed grey for the Theme choice (#727272, 4.4:1) and "Stay in the tray" (1.9:1). `t7-d0.png`, `s-2.png`

### 9. LOW – "Recent" says "0 items" while showing two
`t6-recent.png`. The sidebar says 2. Seen once.

### 10. LOW – "Detail pane" button is lit, but no pane appears
At 225 % scale the button is on, yet a selected text item shows no pane and pressing it changes nothing I can see. At 100 % the pane is there, and at 225 % it did appear for a colour. `det-off.png`, `det-on.png`, `det-1.png`

### 11. LOW – Smaller things
- The focus ring of the Content field runs over the lower edge of "Ask each time…". `t2-ask-overlap.png`
- After "Find and replace" the top of the Find field is cut by the header, and the "3 matches" are not marked in the text. `t7-f2.png`
- After unlocking, the editor still says "Unlock your library to save this item." and I have to press Save again. `t9-16.png`
- Tooltips cover the next item in the list. `t2-use.png`
- "Help" touches the Import/Restore button (0 px between them). `t8-imp.png`
- Renaming a section: the field has no frame, and its selection is blue #0078d4 instead of the cyan used elsewhere. `t5-g1.png`
- "failed" screen: the text says "restore from a backup" but there is no button for it; the way there is only explained behind "Start a new library…". `fa-1.png`, `fa-2.png`

### Seen, not confirmed
- After setting the password I brought the main window to the front; Ctrl+N and typing did nothing until I pressed Escape. Not repeated; may be the test window manager.
- "Open in Colours" opened the colour page in the Panel, which lay behind the main window, so nothing seemed to happen. May be the test window manager.

## 3. Measurements (task 10)

| | Light | Dark | High contrast |
|---|---|---|---|
| Chosen row: fill | #d0e3fe | #05306a | #1aebff (cyan), black text |
| Second line of text on the chosen row | 5.25:1 | 4.8:1 | 14.4:1 |
| Hovered row: fill against list | #ebe9e7 on #fbfaf7, about 1.2:1 | #201e1b on #171613, about 1.1:1 (very faint, but buttons appear) | cyan frame and buttons |
| Focus ring | 4 px #2870d4 | 4 px #74acff | cyan frame |
| Normal second line | 6.56:1 | 6.77:1 | white on black |
| Disabled icon (Undo) | 3.24:1 | 3.98:1 | 13.98:1 (green) |
| Toast text | 17.3:1 | 14.9:1 | 21:1 |

Chosen, hovered and focused rows can be told apart in all three themes, except in the drop-down lists in high contrast (issue 4). Dark: the chosen row also has a frame and a bar at the left.

## 4. Three worst moments
1. I press "Paste", the window suddenly becomes smaller, and I cannot see why nothing was pasted.
2. I choose the largest text to see better, and "New item" and Settings leave the screen.
3. In high contrast I press Down in a drop-down list and nothing on the screen moves.

## 5. What worked well
- "Ask each time…" with a plain sentence of what became what, and Undo.
- "Use last answers": shows the answers before use and does not overwrite what I typed.
- Preview with ‹day› for what is missing.
- Strong contrast for text in all three themes; settings search; whole rows at 225 %.
- Restore from the Trash returns the item to its section.
- Calm wording when things go wrong: "Nothing is deleted."

## 6. Not testable or not tested
- Help (F1) opens a link: "Couldn't open the link" here, so I could not read the guide.
- Global shortcuts, tray, Windows Hello, docking, real Windows window placement.
- Not tried: dark theme with large Windows text; the Picker; the Symbols page.
