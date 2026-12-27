# P4: first-time office worker, mouse first, default settings

No crash. No saved item was permanently lost. **Worst find: with a section folded, dragging a card moves a different card (issue 1, reproduced 7 of 7).**
Driver note: Ctrl/Shift+click cannot be sent, so I selected several cards with Shift+Down. Run time 11:36 to 12:09.

## 1. Tasks
| # | Result | What happened | Findable alone? |
|---|---|---|---|
| 1 | done | "It keeps texts I type often and puts them into my mail with one click." It shows you round (5 steps, plus tips). The Welcome window opened behind the main window. "Paste stack" is not explained there. | yes |
| 2 | done with trouble | "New item" in All items opens a window with "Save"; in a list it opens a small form with "Add". My first item landed in the tutorial list "Getting started". I lost typed drafts (issue 3). | yes |
| 3 | done | Clicked it in the small window. Told by "Pasted “Hi Ben, your invoice 1002 is at…” into Mail". `landed` agrees. | yes |
| 4 | done | Selected 3, right-click, "Make a template from these…". It gave `Hi {field:Name}, your invoice {field:Invoice} is attached.` Removing the three old ones is not offered ("which stay as they are"); I binned them by hand. | yes, once several are selected |
| 5 | done | 1004 and 1005 landed correctly. "Use last answers" fills only empty boxes. Left out: "This field is required", nothing pasted. | yes |
| 6 | done | Edit, select Monday, "Ask each time…", name it, "Add question". Monday stays as the suggestion. "Friday" landed. | yes |
| 7 | done with trouble | Right-click, "Group…", type a name; the arrow folds it. I looked for "section". Dragging afterwards went wrong (issues 1, 2). | yes |
| 8 | done | Trash, Restore arrow. It went back into its section. | yes |
| 9 | done with trouble | Keeping copies is off by default, so what I copied before was gone. The Recent page says what to turn on, but its button misses the switch (issue 5). After that both texts were kept. | partly |
| 10 | not done in one go | Search finds all 3 items. Found no way to replace in several items: not in the commands ("replace": "No commands match"), the menu for several selected items, or the filter. Only per item, in the editor. I changed one (both places) and stopped. | no |
| 11 | done | Settings, "backup", "Back up now"; deleted the list with its items; Restore brought back 12 items, both sections. | yes, with the word "backup"; "safety copy" finds nothing |
| 12 | done | Tooltips on all four toolbar buttons I hovered. Help > Keyboard shortcuts: Ctrl+Shift+Space opens the Picker at the cursor, then Enter pastes. | yes |
| 13 | damaged: done with trouble; inuse: done | Damaged: looks like a new empty app, with one message for about 9 s (issue 4). Got all 17 items back from my backup. Inuse: clear text, nothing at risk. | damaged: only if you read fast |
| last | done | "Snipdeck couldn’t update your library for this version. Your library was left as it was." Starting again gave the same window. I hesitated at "Start a new library…", but the next page says "Nothing is deleted." Dared it, restored the backup, 17 items. | yes |

## 2. Issues
**1. HIGH: with a section folded, dragging a card moves a different card.**
`start fresh --wipe`, Skip, list Snippets, add AAA to GGG. Select AAA+BBB, Group… "One". Select CCC+DDD, Group… "Two". Fold "One". Drag DDD (a11y `[y 735]`) below GGG.
CCC moves, DDD stays. 7 of 7, including after switching lists and after unfold/refold; grabbing at y 743, 763 or 783 gives the same.
Dragging DDD onto the list "Getting started" sends CCC there. The message is only "Moved 1 item to Getting started", with no name, so you do not notice.
Other rows are sometimes wrong too: FFF was right once, then moved DDD after a refold. EEE was right all 3 times. In my first library the link and "Dear Sir" rows also moved other cards.
Unfolded: DDD and EEE were right (one wrong move seen once, not reproduced). In another run the same row could not be dragged at all.
Guess: the grab uses row positions from before the fold; the wrong cards match the unfolded positions in most cases. Undo repairs it. Crops 80 (before), 82, 36, 37, 38.

**2. MEDIUM: dropping on the first card of a section puts the item in the section above.**
Same library, unfolded. Drag GGG onto CCC (first in "Two"). It becomes the last card of "One" (3 items). Seen in two libraries, drops at 3 heights. Dropping on the section's title does put it in that section. Crop 34. I could not see whether a drop line is shown during the drag. The message "Moved to position 5 of 9" counts titles too: the list has 7 items.

**3. MEDIUM: pressing "New item" again selects the unsaved text, and the next typing replaces it.**
In a list: New item, type "first long draft", New item, type "second". Only "second" is left, with no message. I lost 6 texts this way because I had not pressed "Add". Crops 07, 08, 84.

**4. MEDIUM: after a damaged start the only explanation goes away after about 9 s.**
`start damaged`. The app shows 5 tutorial items as if new. The message "Your library couldn’t be opened, so it was moved aside to snipdeck.damaged-… Settings > Backups and your data > Restore brings back a backup." has no Restore button. Measured by toast pixel: dark at 0 s, gone at 9 s.
Typing "restore" in Search settings then gives "No settings match" (2 of 2). The text can be read again under Help > Recent messages. Crops 63, 64, 66b.

**5. MEDIUM: "Open Settings" on the Recent page scrolls past the switch it names.**
Recent off, open Recent, "Open Settings". The window starts at y 424 but the Privacy section starts at y 297, so its title and "Keep what you copy in Recent" are above the visible part. You see "Keep copies from unknown sources" and may switch that on instead. 2 of 2. Crops 41, 42.

**6. MEDIUM: "Save" silently drops a question you typed but did not add.**
Edit, select Tuesday, "Ask each time…", type Day, press Save instead of "Add question". It says "Saved to Snippets", but the item is still plain text and will never ask. Tried once. Crop 85.

**7. MEDIUM: no find and replace across items** (task 10). Crops 45, 47.

**8. LOW: Undo in the toolbar while writing a new item changes something else.**
With "half written" in the form, Undo leaves the draft alone and undoes the last library change: once it removed my saved Anna item from another list, once it folded a section. No message in either crop. Crops 09, 83.

**9. LOW: "Used: Never" stays after using an item.** Select EEE, Enter; `landed` shows it, the details still say "Used: Never" after 4 s, after changing lists and after a restart, so the use seems not to be counted. Also seen with Ben (small window). The template did show "1 time" a little later.

**10. LOW: "Find and replace" shows only Find.** Replace is behind a small ">" arrow. Crop 49.

**11. LOW: Recent.** The bottom line says "0 items" while 2 are shown and the sidebar says 2. A single click copies at once; in the other lists it only selects. Crops 43, 44.

**12. LOW: cut-off help text.** Help > Shortcuts, search "paste": "…They are forgotten when it closes o" is cut at the edge. Crop 62a.

**13. LOW: search marks only the first hit in an item.** "Header #cc0033 and footer #cc0033": the second is not marked. Crop 45.

**14. LOW: the tip for "Ask each time…" covers the text** you are told to select. Crop 25.

**15. LOW: failed start.** The text says "restore from a backup", but no button says so; you have to guess "Start a new library…". The details line ("migration to database format 2 … duplicate column name: encrypted") frightens. Crop 68.

**Not verified / not testable here:** global shortcuts and their Test buttons; tray; the user guide ("Couldn’t open the link", no browser here); "Open data folder" (not pressed); Ctrl+click; whether Welcome behind the main window also happens on Windows (3 of 3 here; the window manager may cause it).

## 3. Three worst moments
1. I dragged one card and another one moved, and the message did not say which.
2. I typed six texts and only the last one was left.
3. The next morning my library looked empty and the explanation vanished while I was reading.

## 4. What worked well
- "Make a template from these…" found the changing parts and even named them Name and Invoice.
- "Ask each time…", the fill-in window with its preview, and "Use last answers".
- Restore, from Trash and from a backup, put things back in their sections and said beforehand what it would do.
- Delete list: safe default, clear text, can be undone. "Nothing is deleted" on the failed start gave me courage.
- Links are recognised by themselves. Tooltips show the shortcuts.
