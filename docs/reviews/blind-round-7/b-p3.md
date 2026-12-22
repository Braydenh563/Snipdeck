# Blind test p3: low vision (HC, 225%, large text, dark)

## Tasks
Driver-call counts are approximate (about 130 in total).

| Task | Result | Calls | Hesitated | Expected | Happened |
|---|---|---|---|---|---|
| 1 First launch | done with trouble | 8 | Welcome opened behind the main window (may be the test window manager) | Read and reach all | 5 steps readable, Enter/Next works; Yes/No question is below the fold; Panel board name shows "De..." |
| 2 Ask name and date | done with trouble | 20 | "Add question" stays disabled until a word is selected | See what goes out | Preview shows it exactly; "Use last answers" does not repeat an empty answer (#4) |
| 3 Word into question | done | 7 | none (my own mis-click was undone with Undo) | | "Snipdeck asks for When each time... suggests today" |
| 4 Delete, restore, recent | done with trouble | 9 | "Recent" is copied clipboard text, not used items | Used items under Recent | Trash restore works; used items are under Sort > Recently used |
| 5 Boards | done | 18 | board restore button only appears on hover | | Create, manage, delete, restore all work; confirm dialog is very clear |
| 6 Colours | done with trouble | 35 | Save is below a small scroll area; "New palette..." asks no name | | Save, replace (Edit), rename, GPL export all work (#1) |
| 7 Backup/restore | done | 9 | none | | List and preview readable; restore brought the item back |
| 8 Damaged / unreadable | done with trouble | 6 | | Warning that stays | #2, #5 |

## Problems

1. **Major. Editing a saved colour leaves the old value as its title.** `start sample --hc --scale 2.25`; Panel > Colours > Save (#2870d4); right-click the saved swatch > Edit or rename; replace content with #33aa55; Ctrl+Enter; View list. Card shows title "#2870d4 ≈ royalblue", a green swatch and "#33aa55". The big text says the wrong colour. Crop p3/colour-title-stale.png.
2. **Major. Damaged-library warning is a toast that vanishes by itself.** Save things, then `start fresh --damaged --hc --scale 2.25`. The app shows the 5 starter items; my added item is gone. Toast at the bottom: "Your library couldn't be opened, so it was moved aside to snipdeck.damaged-... Settings > Backups and your data > Restore brings back a backup." Gone within about 28 s (a11y match count 0, not on screen). Nothing else on the main window says the data was not loaded. With magnification it is easy to miss. It names no Restore button to click. Crop p3/damaged-toast.png.
3. **Major. Large text: the Panel shows almost no items.** `start sample --wintext 225`. Panel 369x500; list box "Items" [24,728 361x17]: 17 px, not one card. Pinned row plus a rotating tip fill it. Closing a tip brings another; after three dismissals the list is 201 px (about one and a half cards). Tab "Email repli" and pinned chips "Thank...", "Home..." are cut. Crop p3/wintext-panel.png. Not tried: resizing the Panel.
4. **Minor/major. "Use last answers" skips an empty answer and says nothing is left.** Template made with Ask each time (Name, Date). Use it, Name=Sam, clear Date, Ctrl+Enter. Use again, click "Use last answers": Date stays "DATE", the label reads "Nothing left to fill in". Paste would send "...visit is on DATE." Also an untouched form sends the literal words NAME and DATE, because the selected word becomes the default.
5. **Minor (major if it happens to you). Unreadable file is blamed on another program.** `start fresh --unreadable --hc --scale 2.25`. "Another program is using your Snipdeck library... Close any other Snipdeck..." Details: "unable to open database file". Nothing else held it in this scenario. Buttons "Open data folder", "Quit" are readable and reachable; there is no retry. Crop p3/unreadable.png.
6. **Minor (bug). "Copy" on a deleted board gives an unrelated message.** `start sample --hc --scale 2.25`; delete a board; Trash; hover the board card; click "Copy". Toast: "Nothing to save. Copy some text first." Reproduced twice. A board should not offer Copy. Crop p3/trash-copy-board.png.
7. **Minor. Escape did not close "Edit item".** Opened with the card's pencil, nothing changed, focus in the text box, Escape twice: window stayed; Cancel closed it. Seen once; other ways of opening not tried.
8. **Minor. Panel header at 225%.** First launch: board button reads "De..." (155 px wide); tab "Getting starte" is clipped with no ellipsis; the Close button's right edge sits on the window edge (x 1839 = 1200+639). Colours view: header plus tip leave about 420 of 1080 px to scroll in, so Save is out of sight; "More formats..." starts at x=0, touching the edge. Crop p3/panel-head.png.
9. **Polish. Trash cards are too short for their buttons.** Card y 218-344, buttons 272-344: they sit on the bottom border. Crop p3/trash-card.png.
10. **Polish.** "Ask each time..." overlaps the text box focus ring (p3/ask-overlap.png). The paste toast reads "Pasted 'Dear ..., your visit is on ....'", which does not show what went out. In Settings, a delete toast covered a line of the restore preview. Renaming a new list does not preselect the name (mine became "New palette 1Brand"), while New board does.

Confusion, not bugs: "Recent" versus "Recently used"; New item cannot add a question until you have typed and selected a placeholder word.

## Three worst moments
1. My item had disappeared after the damaged start and the only explanation was gone half a minute later.
2. Large text: opening the Panel and finding no snippets at all.
3. A card saying royalblue while holding green.

## What worked well
- HC: white on black, strong cyan focus ring, filled cyan for the current view. disabled 'New item' in Trash: (63, 242, 63) on (0, 0, 0) = 14.0:1, readable.
- Fill-in preview shows exactly what will be sent. Undo on toasts. Delete-board dialog. Restore preview. Toasts wrap and fit.
- Welcome, Settings search, palette actions menu and the "couldn't start" window fit 1920x1200.
- Dark theme at 225%: card body text 6.8:1, disabled Undo glyph 4.0:1, focused card clear.

## Not tested / not testable here
- Global hotkeys, tray, real paste into another app, Windows UIA/screen reader: not testable here.
- Multi-select appearance, resizing windows, offline, keyboard-only run of every task: not tried.
- Hover in HC shows row buttons only (no border change); focus is the cyan border. In dark, hover background is only 1.09:1 against normal, so the buttons are the cue.
- No crash or hang seen; `drive log` was not needed.
