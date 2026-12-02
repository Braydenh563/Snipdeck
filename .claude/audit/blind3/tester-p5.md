# P5 blind test report: office worker (customer service), default settings, mouse + basic keys

Build: `drive 5 start fresh --wipe`, scale 1, light theme, 1920x1200. About 85 driver calls.
Library left in place (not wiped). Evidence crops are in `/opt/blind/reports/p5/`.

## 1. Tasks

| # | Task | Result | Driver actions | Notes |
|---|------|--------|----------------|-------|
| 1 | First run + save 12 items | Success | wizard 5 clicks; 3 actions per item (New, type or Ctrl+V, Save) | "Save from clipboard" did not work here; see issue 9 |
| 2 | Paste 15+ times | Partial | 1 click per paste | Panel vanished after the first paste; confirmation names the wrong item (issue 1, 2) |
| 3 | Find by eye / search | Partial | 2 per search | "address", "phone", "holiday" found nothing until I gave titles; three "Hi," cards look the same (issue 3) |
| 4 | Fix typo, rename, change phone | Success | 3-5 per item | List jumps to top after each save (issue 4) |
| 5 | Lists, move, reorder, delete 2, restore 1 | Partial | list: 3; move: 3 (menu) or 1 (drag in Main window); delete: 2; restore: 2 | Accidental Undo (issue 5); tab strip overflow (issue 6); some drags did nothing (issue 10) |
| 6 | Three favourites fastest; reopen | Success | 2 per pin | Third pin hidden behind "+1 more" (issue 7). After `start fresh`: lists, pins, Keep Panel open all as left |

Hesitations and learnability:
- Task 1. The wizard says "Press Ctrl+N in the Main window, or choose New item in the Panel menu"; the visible "+ New" button was easier and I found it at once. I did not find where to name an item: Title is hidden under "More options  Title, colour, tags, trigger, privacy". For the blank customer name I guessed Template; "{field:Name}" with "Asks for a value each time" was understandable, and the "Fill in template" box with live Preview is good.
- Task 2. Quickest way found: click the card (1 action). After the first paste the Panel disappeared and nothing was left on screen; in this build I had to run `start fresh` to get it back (on Windows the wizard's Ctrl+Shift+Y would do it, but that is not a key I would remember). I then found the pin button ("Keep Panel open") by trying it; the toast "Keep Panel open: on" confirmed it.
- Task 3. Hovering a card shows the whole text in a black tooltip, which is how I told the three "Hi," cards apart. Search matches only words that are in the text, so "address"/"phone"/"holiday" gave "Nothing matches “address”." until I typed titles in task 4. After that all three were found.
- Task 4. Pencil on the card, Title box already has focus, type, Save: easy. Double-click on "recieved" selected just the word. Undo exists ("Undo edit (Ctrl+Z)" in the "..." menu, toast "Undid edit") and rescued me after I overwrote the wrong card.
- Task 5. "+" at the right of the tabs made a list (name, Enter). Moving from the Panel is right-click, "Move to list...", list name. In the Main window dragging a card onto a list name in the sidebar worked and is much faster. Delete key gave "Moved 1 item to the Trash" with Undo; Trash has a Restore button on the row; "Restored 1 item" put it back in its own list.
- Task 6. "Right-click for more" tip told me about Pin. Pinned items appear as a strip of buttons above every list in the Panel.

## 2. Issues

### 1. The paste confirmation names the previous paste, not the one just made (major)
Steps: `drive 5 start fresh` (library as left) > Panel, pin is on > click card "Click me to paste" > wait 1.2 s: no toast at all > 4 s later click card "Shift+click to copy" > toast now reads "Pasted “Click me to paste” into Mail".
Also seen earlier: clicked "Office address" and the toast read "Pasted “0113 496 0123” into Mail"; clicked "Sign-off" and it read "Pasted “Brightway Ltd” into Mail"; 2.9 s after a click, and after only moving the pointer over the Panel, no toast.
Evidence: `41-toast-after-restart.png` (top strip: 1.2 s after first click, no toast; bottom: after second click), `21-toast-sequence2.png`, `20-toast-sequence.png`, `22-toast-on-move.png`. a11y line: `label "Pasted “Hi,” into Mail" desc="Done" [812,796 296x40]`.
An ordinary person reads the toast to check what went into the email, and it tells them the wrong thing every time. Could not verify: whether the right text really lands in Mail (not visible in this build), and whether real Windows shows the toast on time (the toast may be waiting for focus to come back from Mail).

### 2. Panel disappears after a paste and nothing on screen says how to get it back (major for this persona)
Steps: `drive 5 start fresh --wipe` > finish wizard with defaults > save an item > click a card. `drive 5 windows` then lists no window; the whole screen is empty (`15-paste1.png` is the 320x480 Panel area, all black).
No confirmation was visible because the window had gone. The cure is the pin ("Keep Panel open", 32x32 icon with no text label) or Ctrl+Shift+Y from wizard step 2. Could not verify: tray icon and hotkey, which do not exist in this build.

### 3. Canned replies that begin the same way cannot be told apart (major)
Steps: save three texts beginning "Hi," without opening More options. Cards are titled "Hi," three times (`14-list-a.png`, `08-six.png`); a11y `label "Hi," [257,464 17x20]`. The toast says "Pasted “Hi,” into Mail" for each. In search for "Hi" the snippet under the title jumps to the letters "hi" inside "within": "…ocess it within 5 wo…", "…ll reply within 2 working days." (`24-search-hi.png`).
Even after I gave titles, the body line under the title is only "Hi,…" (`27-ctrlz.png`: "Refund reply / Hi,…", "Sign-off / Hi,…") although the row is 304 px wide: the preview stops at the first line break.
The Title field is hidden under "More options" in the New item window, so a first-time user never names anything.

### 4. After saving an edit the list jumps back to the top (minor to major)
Steps: Panel > list with 12 items > scroll to the bottom > hover the last card > pencil > change the title > Save. The list shows card 1 again; a11y first row after save was `list item "Refund reply, Hi,` while the edited card (last) was out of view. Renaming several cards in a row means scrolling down again each time; I renamed three wrong cards this way (and overwrote one reply with the phone number) before I noticed.

### 5. The toast's Undo button lies on top of "Open Main window" (major)
Steps: Panel > right-click a card > Move to list... > Contact details > straight away click "Open Main window". The click lands on Undo and the move is silently reversed; the Main window does not open.
Measurement: toast `label "Moved 1 item to Contact details" [812,796 296x40]` with `push button "Undo" [1020,802 48x28]` covers `push button "Open Main window" [975,810 141x28]`. After my click the Main window toolbar offered "Redo move (Ctrl+Y)" and Contact details held 0 items. The same toast also hides "+ New item" (`04-after-save1.png`).

### 6. With four lists the Panel's tab strip no longer shows which list I am in (major)
Steps: Panel > "+" > "Replies" > Enter > "+" > "Contact details" > Enter > open the "All lists" arrow > Snippets. The strip shows only "es" and "Contact details" plus three arrows (`30-tabs.png`, `32-moveto.png`); the selected Snippets tab is not scrolled into view, so nothing on screen names the current list. a11y: `page tab "Replies" [833,424 60x32]` starts left of the strip `[876,424 240x32]` (43 px cut off). After `start fresh` the strip showed "Getting started | Snippets" again and the new lists were out of sight.

### 7. Three pinned items do not fit; the third hides behind "+1 more" (minor)
Steps: pin Refund reply, Phone number, Sign-off > Panel. Strip shows `"Refund reply" [808,460 107x28]`, `"Phone number" [921,460 117x28]`, `"+1 more" [1054,460 62x28]` (`38-panel-pinned.png`, `39-more-pins.png`). Sign-off needs two clicks, the same as an unpinned card. The task asked for exactly three favourites.

### 8. The quick "+ New item" form inside the Panel is cut off (minor)
Steps: Panel > "+ New item" under the cards. Kind buttons read "T…", "…", "Templ…", "C…" and the switch label reads "Sensit" (`27-ctrlz.png`). a11y: `label "Sensitive" [1083,736 53x24]` ends at x=1136, 16 px past the Panel edge (1120); `radio button "Text" [814,738 42x24]`, `"Link" [860,738 40x24]`.
Also: "+ New" in the toolbar opens a separate 560x490 window while "+ New item" under the list opens this inline form; two different things with nearly the same name.

### 9. "Save from clipboard" says there is nothing to save (could not test here)
Steps: `drive 5 clip "Hi, ..."` > Panel > arrow beside New > "Save from clipboard". Toast: "Nothing to save. Copy some text first." Ctrl+V into the New item Content box pasted the same clipboard correctly (`07-pasted.png`). Probably the test build's clipboard limit; reported as not testable.

### 10. Dragging a card to a sidebar list sometimes does nothing, with no message (unverified)
Steps: Main window > Snippets > drag "Damaged parcel reply" (row at [241,320 492x56]) onto "Replies" in the sidebar: three attempts, counts stayed Snippets 4 / Replies 5, no toast. Other drags from the same window worked ("Moved 1 item to Contact details"). Could be the test driver's drag; could not verify.

### 11. Smaller things (polish)
- Board button shows "Def…" although the button is 76 px wide and only "Default" has to fit (`02-panel-first.png`, a11y `push button "Board: Default" [187,388 76x32]`).
- "Already saved" dialog cuts the name mid-word with no ellipsis: "This text is already saved as Hi, Sorry to hear your parcel arrived da in Snippets." (`12-already-saved.png`).
- New items land in position 2 of the list (under the selected first card), not at the top or bottom (`08-six.png`), so the row numbers of every card below change with each save.
- The "Fill in template" window opened at x=180,y=2 while the Panel was at x=800,y=360: about 620 px from the card I clicked (`19-template-fill.png`). It may be following the Mail caret; could not verify.
- A pasted or typed web address is saved as kind "Text" (a11y `desc="Text"`), not "Link".
- Right-click menu differs between Panel (no icons; has Colour, Sensitive, Add to paste stack; "Move to list..." opens a submenu that starts with Move up / Move down) and Main window (icons; "Move to list..." opens a plain list chooser) (`25-context.png`, `32-moveto.png`).
- Seen once, not reproduced: after Escape from search the Panel showed "Getting started" instead of "Snippets" (`25-context.png`).
- Seen once, not explained: after closing the "+1 more" popup with Escape and clicking the "Refund reply" pin, the toast read "Pasted “Sign-off” into Mail".

## 3. Worked well
- Three actions to save an item; Ctrl+V into the Content box works; "Saved to Snippets" toast.
- Duplicate warning "Already saved" with Keep editing / Open it / Save anyway, and "Discard your changes?" on Cancel.
- Hover tooltip with the full text of a card.
- Title box focused when the editor opens; double-click selects a word; Undo edit restored an overwritten item.
- Search finds titles and body words and highlights the hit; Close/Esc returns to the list.
- Delete goes to Trash with Undo; Restore returns the item to its own list.
- Drag to reorder in the Main window: "Moved to position 1 of 6".
- Details pane shows "Used 3 times" and last used time.
- Everything survived a restart: lists, order, pins, Keep Panel open.
- Text contrast measured on the Panel: body preview (94,91,88) on (251,250,247) = 6.46:1; row number 4.93:1; footer 5.47:1; "+1 more" 6.02:1.

## 4. Library at the end (board "Default")
- Getting started: Click me to paste; Shift+click to copy; Try a template; Right-click for more; More tips
- Snippets: Out of office (holiday); Tracking link; Returns link
- Replies: Damaged parcel reply; Refund reply; Billing team reply; Case closed (asks name) [template, {field:Name}]; Order status
- Contact details: Phone number (0113 496 0199); Office address; Sign-off
- Pinned: Refund reply, Phone number, Sign-off
- Trash: Order shipped reply
- Setting changed: Keep Panel open = on
