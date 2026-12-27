# P1: keyboard only, sighted (slot 1)

Session 12:24-13:05, 22 Dec 2026. All work by keyboard; `focus` was used only to bring a window forward. No mouse click was needed.
Key presses came in bursts from a script, so I judged speed of use by key count, not by time.

## Data loss, crash, blocked (read first)

- **No crash.**
- **Data loss after damage or a failed update (issue 1).** I worked 25 minutes and had 13-14 items. After `start damaged` and after `start failed`, the app offered one backup only, from the first start, with the 5 tip items. None of my own items could be restored inside the app. Seen in both states.
- **No task was blocked for good**, but issue 2 (focus behind a delete question) left me 16 Tabs away from the question I had to answer.

## 1. Tasks

| # | Result | Where I hesitated / what happened | Found without being told? |
|---|---|---|---|
| 1 First start, five items | Done | 5 steps, Enter on Next all the way. Ctrl+N is named on step 5. The link and phone were saved as Text because I left the kind alone. | Yes |
| 2 Item with three questions | Done with trouble | "Ask each time..." is easy to find. After the first question the Tab key changed meaning and my next key replaced selected text (issue 4). First version was saved broken; I retyped it. | Yes |
| 3 Same customer, then a new one | Done | "Use last answers": from the form, Shift+Tab, Enter, then go back and change the order number. I also typed a new number first and the button left it alone. | Yes |
| 4 "Anna" becomes a question | Done | Ctrl+E, select Anna, "Ask each time...", name, Enter. Very good. One question: Enter pastes. | Yes |
| 5 Leave one answer out | Done with trouble | Depends on how the question was made (issue 5): one kind is stopped with "This field is required", the other pasted `Dear Tom Baker, your order 2002 has shipped to ` with no warning. | Preview yes, warning no |
| 6 Section inside a list | Done with trouble | Refused in All items with "Open a list to group its items" (clear). In the list: Ctrl+G, name, F2, Left, Right all work. No command to take an item out (issue 8). | Yes, except moving out |
| 7 Delete two, restore first, delete for good | Done with trouble | Trash restores any item. Issue 2 happened here. | Yes |
| 8 Copies from other programs | Done with trouble | Recent says what to turn on, but its button opens Settings in the wrong place and focus is lost afterwards (issue 3). Three copies then arrived; "Save to..." kept one. Copies made before turning it on are not there (expected). | Yes |
| 9 Big window, menus, settings | Done | Menus and submenus close one level per Escape and focus returns to the button. Changed "Recent: most copies kept" 200 to 150 (arrows step 10, typing works) and opened and changed "Time format" (I did not re-read the new value). | Yes |
| 10 Keys | Done with trouble | The list of keys cannot be scrolled by keyboard (issue 6). Results below. | Partly |
| 11 Colour as an item, other notation | Done with trouble | Saved #1e7a5c with Ctrl+Shift+S. "Paste as..." offers HEX, RGB, HSL, HSB, CMYK, OKLCH, Name; `rgb(30, 122, 92)` landed. I found no command that changes the saved item itself: "Change the text" has six options, none for colours. | Paste yes, change no |
| 12 Damaged, in use | Damaged: back to work, items not recovered. In use: understood | Issues 1 and 7. In use: "Another program is using your Snipdeck library..." with Open data folder and Quit. Clear. No "Try again". | Partly |
| Last: failed update | Understood, items not recovered | See issue 1. I dared to press: "Nothing is deleted." is what convinced me. | Partly |

### Keys tried (task 10)

| Key | Claimed | Result |
|---|---|---|
| Ctrl+K | Commands | works |
| Ctrl+N | New item | works in All items; quick add inside an open list not checked |
| Ctrl+Shift+N | New list | works |
| Ctrl+F | Search | works, except after lost focus (issue 3) |
| Ctrl+, | Settings | works |
| Ctrl+E | Edit the item | works |
| Shift+Enter | Copy the item | works (`copied`) |
| Ctrl+D | Duplicate | works |
| Ctrl+P | Pin | works |
| Delete | Move to Trash | works |
| Alt+Up / Alt+Down | Move the item | Alt+Down works; Alt+Up not tried |
| Ctrl+G, F2, Left/Right | Group, rename, fold | works |
| Ctrl+Tab | Next list | works in the Panel; does nothing in the Main window |
| Alt+1 | Use the first item (Panel) | works |
| Ctrl+Shift+S | Save colour to a list | works |
| Ctrl+W | Close the window | works |
| F1 | User guide | "Couldn't open the link" (no browser here, not judged) |

F2 on an item, and Alt+Enter on an item without questions, were not checked properly.

## 2. Issues

### 1. HIGH: after damage or a failed update only the first start's backup exists
Steps: `start fresh --wipe`, add items for some minutes, restart once with `start fresh`, then `start damaged` (or `start failed`, "Start a new library...", "Set library aside and start").
- The app opens with 5 tip items. Settings shows `Last backup: 2026-12-22, 3 KB, 5 items`. Restore answers `Nothing to restore: your library already has everything in that backup`.
- My library had 14 items. Quitting and starting again the same day made no newer backup.
- The set-aside library cannot be brought back in the app: Import, ".snipdeck file", then its `snipdeck.db` gives `That isn't a Snipdeck file, or it is damaged.`
- Neither message says how old the backup is or how many items it holds before you give up the old library.
- Counter-check: after pressing "Back up now" first, `start damaged` offered `11 items will be added` and restore worked (5 to 16 items). So restoring works; the automatic backup is too old.
- The failed-update window says "restore from a backup" but has no button for it. It also promises "an empty one"; the new library has 5 tip items.
Evidence: `damaged-start.png`, `damaged-restore-panel.png`, `failed-start.png`, `import-db-refused.png`.

### 2. HIGH, intermittent: focus leaves the "Delete for good?" question and works behind it
Steps: Trash with two items, Down, Menu, Restore, then Down, Delete. Question opens with Cancel focused. Wait about 10-14 s, press Tab.
- Seen twice in the same session. The second time the accessibility tree said no element had focus after the wait; Tab then went to "Board: Default" behind the question.
- Enter opened the board menu behind the question, with "Clear board" in it. Escape closed that menu but no longer closed the question. Getting back took 16 Tabs.
- **Not reproduced from a fresh start** in six tries (one of them a 70 s wait). I do not know the trigger. The short message disappearing alone is not enough to cause it.
Evidence: `modal-leak.png`, `modal-leak2.png`.

### 3. HIGH: turning on Recent by keyboard: wrong place, then no focus at all
Repeated from a fresh start. Steps: `start fresh --wipe`, Escape, Ctrl+Shift+R, Tab to "Open Settings", Enter.
- Focus is on "Reset Programs" [1673,1140 48x24], in the section after the right one. The switch "Keep what you copy in Recent" is above the visible part. It takes 20-21 Shift+Tab.
- Turn it on, Escape: no element has focus. Down does nothing and Ctrl+F does nothing. It took 17-19 Tabs to reach the list.
- The list then shows a blue selected row although keys do not reach it.
Evidence: `recent-opens-settings-here.png`, `recent-list.png`.

### 4. MEDIUM: Tab changes meaning in the middle of making questions, and text is overwritten
Repeated from a fresh start. Steps: Ctrl+N, type a sentence, select a word, Shift+Tab to "Ask each time...", Enter, name, Enter. Select the next word and do the same.
- First time Shift+Tab leaves the field. Then the item becomes a Template, where Tab indents. The second Shift+Tab stays in the field, so Enter replaced the selected word with a line break and the question's name was typed into the text.
- The hint "Tab indents. Press Esc, then Tab, to leave the field." was not visible right after the first question; the green message was there instead.
Evidence: `tab-trap-overwrote-text.png`.

### 5. MEDIUM: an empty answer is pasted without a word if the question has a suggestion
Steps: item made with "Ask each time..." (suggests "Leeds"). Use it, clear City, Ctrl+Enter.
- `landed`: `Dear Tom Baker, your order 2002 has shipped to `. The preview shows the gap but nothing marks it.
- The same form with `{field:Place}` typed by hand shows "Required", `‹Place›` in the preview, and stops with "This field is required". The easy way to make questions gives the unsafe kind.
- Also: the example words stay as answers. Pressing Ctrl+Enter at once would send "Dear Ann ... Leeds" (seen in the preview, not sent).
Evidence: `two-rings.png`, `required-field.png`.

### 6. MEDIUM (high for a keyboard user): the shortcut list cannot be scrolled by keyboard
Repeated from a fresh start. Steps: Ctrl+/, then PageDown, End, Down; Tab, and the same keys.
- "Main window" stays at y=895 every time; its block is 1228 px high in a 640 px window. After Tab no element has focus.
- Only way: guess words in the search field.
Evidence: `shortcuts-not-scrollable.png`.

### 7. MEDIUM: the damaged-library message points to a word the search does not know, then disappears
- Message: "Settings > Backups and your data > Restore brings back a backup." Settings search for "restore" says "No settings match". "backup" finds it. Repeated from a fresh start.
- The message has no button to go there, and it was gone when I looked again within a minute. F6 did not bring it back. I did not check Help > Recent messages.
Evidence: `damaged-start.png`, `norestore.png`.

### 8. MEDIUM: no command to take an item out of a group
- The item menu has only "Group...". Despite the dots it asks nothing and at once makes a new group inside the group (undo works).
- Alt+Down on the last item takes it out, but it jumps past the next item too. The message said "Moved to position 9 of 14" in a list of 13 items.

### 9. MEDIUM: "Keep editing" returns to no field
Repeated from a fresh start. Steps: Ctrl+N, type "abc", Escape, Enter on "Keep editing", type "xyz".
- No element has focus and "xyz" is lost. The text field had focus before.
Evidence: `keep-editing-no-focus.png`.

### 10. LOW: two focus rings after "Use last answers"
The button and the City field both show the 2 px blue ring (40,112,212), and the button's hint covers the "Name" label. Focus goes to the last field, without selecting it, although I want the order number. Evidence: `two-rings.png`.

### 11. LOW: long way between the sidebar and the items
11 or more Tabs from Help to the list; from the list back to the sidebar 14 Shift+Tab did not get there with items selected. No key jumps between parts. Ctrl+F then Down is a good way to the list, but nothing told me.

### 12. LOW: small focus and wording points
- One Tab press lands on nothing visible between the last and first control (item editor, Fill in template). Seen in both.
- The first row of a button menu opened by keyboard is grey only (235,233,231 on 251,250,247, contrast 1.16); the ring appears after the first arrow. The item menu shows the ring at once. Evidence: `help-menu-first-row.png`.
- The hint of a focused control covers what is next to it: "Ask each time..." covers the first lines of the text, "Colours" covers the colour value.
- Recent says "0 items" at the bottom with 3 copies shown. "Save to..." shows 0 for Getting started, which had 11.
- "Used: Never" was still shown after the first paste; the count appeared later.
- Trash details say "Click one item to see its details." with one item selected.
- F2 is "Rename" in the Panel's item menu but "Edit the item" in the shortcut list.
- Theme is "System" in the View menu and "Windows" in Settings.
- Items with questions get titles like "Dear {field:Name|Ann}, your order {field:Order number|555}...".

## 3. Three worst moments
1. The library was damaged and the only backup held five tip items, none of mine.
2. Pressing Tab in "Delete for good?" and finding myself in a menu behind it with "Clear board".
3. Switching on Recent, closing Settings, and no key doing anything, not even Ctrl+F.

## 4. What worked well
- Focus ring: 2 px, blue, 2 px gap, contrast 4.3 to 1 on the window background. Visible on nearly everything.
- "Ask each time...", live preview, "Use last answers" that never overwrites what I typed.
- Ctrl+K finds commands and lists; Settings search narrows to the right rows.
- Menus: first letter jumps, Left and Escape go back one level, focus returns to the item.
- Dangerous questions start on Cancel. Undo is offered after deleting and restoring.
- In-use and failed-update windows: plain words, folder shown, safe button focused.

## 5. Not testable or not verified
- Global shortcuts, tray, the Test buttons in setup, real pasting, the online user guide.
- Which window gets focus at first start: here the Main window was active, not Welcome. This may be the test setup.
- The Picker, the paste stack, and folder buttons were not tried.
