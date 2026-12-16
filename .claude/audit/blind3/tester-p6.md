# P6 blind test report (slot 6: casual user returning after a week, default settings)

About 75 driver calls (many chained), ~60 minutes. Library kept (`start fresh`, never wiped).
Evidence crops are in `/opt/blind/reports/p6/`. Coordinates are screen pixels; Panel is at 800,360 320x480.

## 1. Tasks

| # | Task | Result | Actions | Notes |
|---|------|--------|---------|-------|
| 1 | Re-orient, first paste | Success | 3 clicks to first paste (1 wasted) | "Getting started" list opened first and its first card is literally "Click me to paste", footer says "Pastes into Mail": good. My own things were not visible: second tab showed only "S" (issue 2). I only learned there were 4 lists from the "All lists" chevron. I was not sure the paste had happened: no message appeared after the click (issue 1). |
| 2 | Paste five different, find two half-remembered | Success | ~8 | Pasted Tracking link, Out of office, Returns link, Refund reply (pinned chip), Case closed (template, asked for Name, Enter pasted), Office address, Billing team reply. By eye: the three replies all preview as "Hi,…" so the preview line does not help (issue 9). By search: Ctrl+F "billing" -> "1 match in all boards", Enter pasted; "regards" found Sign-off with the match highlighted. Typo "regrds" -> "Nothing matches "regrds"." and the footer offers "Enter creates "regrds" in Contact details" (issue 12). |
| 3 | Edit two, rename two, list keeps place | Success | ~6 | Pencil on a card or right-click > "Edit…". Title is hidden under "More options" below Content, but the cursor starts there. After save from search: results stayed. After save in a scrolled list: last card stayed at y=710 before and after (list kept its place). Toasts "Saved to Contact details" / "Saved to Replies". |
| 4 | Move item, new list, tab readability | Partial | ~6 | Right-click > "Move to list…" > Snippets: "Moved 1 item to Snippets". "+" > name > Enter: "List saved". Tabs with 5 lists are not readable in the Panel: 124 px for names (issues 2, 3). |
| 5 | Delete by mistake, recover | Success | 4 | Delete key: "Moved 1 item to the Trash" with "Undo"; after the toast went, More (…) > "Undo delete (Ctrl+Z)" -> "Restored 1 item", back in the same position and still pinned. Also restored from Main window > Trash > row "Restore". The first time, Delete removed a different card than the one I had just clicked (issue 6). No Trash entry in the Panel itself. |
| 6 | Dark theme + larger text | Partial | 5 | More > Settings… > Theme "Dark", Text size "150 %". Panel and Settings both changed at once, and both were kept after two restarts. The Panel stays 320x480 at 150 %: the pin toggle and the "New" label disappear, selected tab is cut on the left, a tab in Symbols is cut on the right (issues 4, 5, 7). Panel can be resized by dragging (to 480x642) but the size was not kept after restart (issue 8). |
| 7 | Multi-line snippet from Panel, pin favourite, naming | Partial | 6 | "+" opens a "New item" window with the cursor in Title, not Content: my first sentence became the title (issue 10). Then fine: 3 lines saved, "Saved to Contact details". Right-click > Pin: "Item pinned", but the new pin lands behind "+2 more" (issue 11). Naming confusions: issue 13. |

Learnability: pasting, search, edit, delete/undo, theme and text size were all findable without help. Finding my other lists, and knowing which list I was in, were not.

## 2. Issues

### 1. Paste confirmation is one paste behind (shows the previous item's name) - major
Steps: `drive 6 start fresh`; open list Snippets; click "Tracking link" (960,585); wait; click "Out of office (holiday)" (960,523); wait; click "Returns link" (960,647).
Saw: after the 1st click no message at all (a11y polled 14 times over 14 s: none). Right after the 2nd click the toast read "Pasted “Tracking link” into Mail"; after the 3rd click it read "Pasted “Out of office (holiday)” into Mail". Same with Enter from search: pasted "Billing team reply", toast said "Pasted “Office address” into Mail". Reproduced after a restart: clicked "Late delivery apology", toast "Pasted “Phone number” into Mail".
Evidence: `04-pasted.png` (1 s after click, no toast), `05-paste-immediate.png`, `48-toast-lag.png`; a11y line `label "Pasted “Returns link” into Mail" desc="Done" [812,796 296x40]` captured 0.2 s after clicking "Tracking link". The only immediate feedback is a tick replacing the row number (16 px wide column).
Could not verify: whether this is caused by the test build's pretend "Mail" target (the confirmation may only be drawn when the Panel is next activated). On screen it reads as "you pasted the wrong thing".

### 2. Panel tab strip shows about one list name; second tab is a 17 px sliver - major
Steps: `drive 6 start fresh` (default size, 100 %).
Saw: "Getting started" then "S" then ‹ › ⌄ +. a11y: tab list `[876,424 240x32]`, but scroll/all/add buttons start at x=1004, so names get 124 px of the 320 px window; "Snippets" tab is `[983,424 68x32]` (17 px visible). Clicking the middle of that a11y box (1015,440) hits "Scroll left" and nothing happens. With my new list the single tab reads "Shipping & delivery." (tab 144 px wide, 20 px clipped, no clean ellipsis). Tabs scrolled out of view are missing from the a11y tree altogether.
Evidence: `01-start.png`, `02-snippets.png`, `12-tabs-scrolled.png`, `26-newlist.png`.

### 3. After choosing a list from "All lists", the tab strip does not scroll to it: no tab looks selected, or a wrong one is the only one visible - major
Steps: `drive 6 start fresh`; click "All lists" chevron (1072,440); click "Replies".
Saw: cards of Replies, tabs still "started | Snippets", neither underlined; a11y has no selected page tab. Later: All lists > "Contact details" while the strip showed only "Shipping & delivery." -> the Contact details cards sit under a lone "Shipping & delivery." tab.
Evidence: `09-replies.png`, `28-deleted.png`.

### 4. At 150 % text the "Keep Panel open" pin button vanishes from the Panel header - major/minor
Steps: `drive 6 start fresh`; More (…) > Settings… > Text size > "150 %".
Saw: header a11y before: `toggle button "Keep Panel open" [1016,388 32x32] {pressed}`; after: no such element; "New text item" shrinks from 57x32 with label "New" to an icon 40x40; "Open Main window" shrinks from 141x28 with text to a 28x28 icon. The toggle is still under More > Window > "Keep Panel open" (3 steps, below the fold of the menu). It does not come back when the Panel is dragged to 480 px wide although the header then has free space.
Evidence: `32-panel-dark150.png`, `47-resized.png`.

### 5. At 150 % the selected tab is cut on the left ("ontact details") - minor
Steps: as issue 4 with list Contact details open.
Saw: a11y `page tab "Contact details" [850,430 150x42]` while the strip starts at x=876: first 26 px hidden. Small icons do not grow with the text: Symbols/Colours tabs 32 px wide, scroll chevrons 24x24, type tile 32x32.
Evidence: `32-panel-dark150.png`, `33-restart.png`.

### 6. Delete pressed just after clicking a card removed a different card - minor (seen once in two tries)
Steps: `drive 6 start fresh`; All lists > Contact details; click "Office address" (960,585); 0.3 s later press Delete.
Saw: "Phone number" (row 1, the previously selected row) went to the Trash: "Moved 1 item to the Trash". Repeating with a 1.5 s pause deleted "Office address" as expected.
Evidence: `28-deleted.png` (Office address still there, Phone number gone, pinned chip gone too).
Could not verify: the exact cause (selection seems to follow the click only after the paste finishes).

### 7. At 150 % things overflow the 320 px Panel - minor
- Symbols tab: kind tab "Characters" `[1074,512 113x42]` ends at x=1187, window ends at 1120; on screen "Char" (`40-symbols.png`).
- Card context menu `list box "Item actions" [808,368 315x416]` is 3 px wider than the window and scrolls; Panel menu needs scrolling, "Quit" is the last entry and I quit the app by accident after scrolling (no confirmation) (`34-menu150.png`, `37-ctx150.png`).
- Toast wraps to two lines `[812,773 296x63]` and covers the footer "Open Main window" button `[1088,808 28x28]`; my click on that button did nothing until the toast went (`41-toast150.png`).
- Pinned chips shrink to "Refun…" / "Phon…" (label 63 px) (`32-panel-dark150.png`).

### 8. Panel size is not remembered - minor
Steps: at 150 %, drag corner 1118,838 -> 1300,1000 (window becomes 480x642); `drive 6 start fresh`.
Saw: `windows` reports 320x480 again. Theme, text size and last list were remembered.
Could not verify: whether quitting through the driver skips a normal save-on-exit.

### 9. Preview line is useless for letters: three replies all show "Hi,…" - minor
Steps: `drive 6 start fresh`; All lists > Replies.
Saw: "Damaged parcel reply / Hi,…", "Refund reply / Hi,…", "Billing team reply / Hi,…": only the first line of the body is previewed (label 128-230 px wide). The hover tooltip shows the whole text but covers the next one or two cards (tooltip `[808,618 304x55]` over card 3 `[808,620 304x56]`) and at 150 % it overlaps the toast.
Evidence: `09-replies.png`, `01-start.png`, `48-toast-lag.png`.

### 10. New item window starts with the cursor in the optional Title, not in Content - minor
Steps: `drive 6 start fresh`; click "+ New" (922-979,388); type a sentence; press Enter.
Saw: a11y focus `entry "Title" desc="0 of 200 characters"` (placeholder "Optional: the first line of the text is used"), which sits below Content under "More options". My sentence went into Title; Enter gave "Add some text, or cancel." and only then moved the cursor to Content. Same starting focus in "Edit item".
Evidence: `35-new150.png`, `36-new-error.png`, `17-edit.png`.

### 11. A newly pinned favourite is hidden behind "+2 more" - minor
Steps: right-click a card > "Pin".
Saw: "Item pinned", strip still "Refund reply", "Phone number", "+2 more"; the new pin is inside the overflow list (`list box "More pinned items" [872,508 240x84]`). At 480 px width there is still room for only two chips. No way found in the Panel to reorder pins.
Evidence: `38-pinned.png`, `39-pinmore.png`.

### 12. Search with no result offers to create an item on Enter - polish
Steps: Ctrl+F, type "regrds".
Saw: "Nothing matches “regrds”." / "Searched every board and list." and footer "Enter creates “regrds” in Contact details". Enter is the paste key one moment earlier, so a typo plus Enter makes a junk snippet. Not pressed, so the result is unverified. Also Escape had to be pressed twice to leave search after coming back from the editor (first press did nothing visible; seen once).
Evidence: `15-search-typo.png`.

### 13. Names and icons that confused me - minor/polish
- One action, three names: card title "Click me to paste", pinned chip description "Press to paste", context menu "Use" (shortcut Enter), while "Paste as…" is a different entry.
- "Add list" (button tooltip) vs "New list" (entry in All lists and the window title).
- Two different "More" buttons: header "More" (Panel menu) and each card's "More"; two different "New item" buttons plus header "New text item".
- "Recent" in the Main window is not my recently pasted snippets: it shows 0 after 9 pastes and says "Turn on “Keep what you copy in Recent” in Settings."
- "Board: Default" shows as "Def…" (button 76 px); I never needed it and did not know what a board is versus a list.
- Smiley and palette icons sit in the same row as my lists and look like lists; they are "Symbols" and "Colours" pickers.
- "Move to list…" opens a menu whose first entries are "Move up" / "Move down".
- "Theme: Dark" toast appears in both windows at once (`30-dark.png`).
- Row numbers are read out as "Alt+1" but drawn as "1".
Evidence: `20-ctxmenu.png`, `08-alllists.png`, `45-recent.png`, `49-board.png`, `22-moveto.png`.

### 14. Extra windows open far from the Panel - polish (may be the test window manager)
"Fill in template" opened at 180,2 (Panel at 800,360); Main window opened at 2,40 and covered the left part of the Panel (`42-main.png`). One emoji drew as a boxed code "01FAE8" (`40-symbols.png`): probably a font missing on this machine. Could not verify on Windows.

## 3. Worked well
- "Getting started" list explains click-to-paste in the first card; footer "Pastes into Mail" tells where text goes.
- Search across all lists with highlight and "Default · Contact details" origin line; Enter pastes the top hit.
- Template fill-in window: live preview, Enter pastes.
- Undo for delete in toast, Panel menu and Ctrl+Z; Trash with "Restore"; item returned to its place and pin.
- List kept its scroll position after an edit; search results stayed after an edit.
- Dark theme and text size apply to all open windows immediately and survive a restart. Dark theme contrast measured in the Panel: titles (235,233,231) on (32,30,27) = 13.7:1; preview text (160,158,154) = 6.2:1; footer 7.2:1; tab chevrons (142,139,136) on (17,15,13) = 5.7:1.

## Not verified
Real pasting into another app, global hotkeys, tray, clipboard capture (`clipget` returned "target STRING not available"), Windows behaviour of window placement and size saving.
