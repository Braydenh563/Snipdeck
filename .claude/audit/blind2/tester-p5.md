# P5 blind test: ordinary office worker, one working "day"

Slot 5, default settings (scale 1, light theme, 1920x1200), mouse and common keys.
About 180 driver calls. Library left in place (not wiped): list "Snippets" holds 12 items,
Trash holds 1 ("address").

Tester errors, stated up front: three times I clicked at y=820 meaning to hit a toast button
(toast is at y=760-800) and hit the footer button "Open Main window" instead. An earlier note of
mine ("toast Edit opens the Main window on the wrong item") was caused by that and is
**retracted**; the toast's own Undo/Edit buttons were therefore never actually tested.

## 1. Tasks

| Task | Result | Driver actions | Notes |
|---|---|---|---|
| First run (5 welcome steps) | success | 5 clicks (Next x4, Get started) | Read everything, changed nothing. Did not understand "Quick capture: Not set" or "Paste next" on step 2. |
| First paste (tutorial card "Click me to paste") | partial | 1 click, then 1 restart + 1 click on "Keep Panel open" | Panel vanished after the paste; no window left on screen (issue 1). |
| Save from clipboard (button) | failure here (test-build limit) | 2 (clip, click) | "Nothing to save. Copy some text first." |
| Save from clipboard (workaround) | success | 4 (clip, Ctrl+N, Ctrl+V, Enter) | Smooth once known. URL was auto-switched to kind "Link": nice. |
| Save by typing, one line | success | 3 (Ctrl+N, type, Enter) | Fast. |
| Save by typing, several lines | failure first time, then success | first try 3 + 7 to repair; later 5 (Ctrl+N, type, Shift+Enter, type, Enter) | Enter saved my half-typed sign-off (issue 2). Shift+Enter found by guessing. |
| Paste by eye (click a card) | success | 1 | Toast "Pasted into Mail". |
| Paste by number | partial | 1 once known (Alt+4); first try pressed "4"/"2" which started a search | The card shows "4", not "Alt+4" (issue 4). |
| Find by search and paste | success | 3 (Ctrl+F, type, Enter) + 1 to 3 Escapes to get the list back | Good highlighting; Ctrl+F again selects the old query so retyping replaces it. |
| Find by eye among canned replies | failure | - | Two replies show only "Hi," and "Hello," (issue 3). Search "address" finds neither address (no titles). |
| Fix a typo | success | 4 (pencil, double-click word, type, Save); +3 to add a title | Opens a separate "Edit item" window. Afterwards the list jumped to the top (issue 12). |
| Delete one | success | 3 (card "...", scroll the menu, Move to Trash) or 1 (Del on the selected card) | "Move to Trash" is below the fold of the menu (issue 6). No confirmation, toast offers Undo. |
| Get it back | success | 3-4 via Main window > Trash > restore icon (1 via panel menu "Undo delete (Ctrl+Z)", seen but not used) | Came back at its old position. No Trash entry in the Panel itself. |
| Restart mid-day | success | 1 | All items, the selected list and "Keep Panel open" were kept; welcome did not reappear. |

Learnability: saving and pasting are discoverable from the empty state ("New item", "Save from
clipboard", "Press Ctrl N anytime"). Multi-line entry, Alt+number, Trash and "keep the panel
open" I only found by accident, by the accessibility tree, or by a menu.

Expected but did not find: a visible hint for a new line in the Panel's new-item box; a title
field in that box; a hover preview of a card's full text; the "Alt" on the card numbers; a
Trash entry in the Panel; "Move to Trash" without scrolling the card menu; which snippet a
"Pasted into Mail" toast refers to.

## 2. Issues

### 1. First tutorial paste makes the Panel disappear, with nothing telling me how to get it back
Severity: major (first minute of use). Partly unverifiable here: on Windows the tray icon and
Ctrl+Shift+Y exist.
Steps: `drive 5 start fresh --wipe`; Next x4; "Get started"; click the card "Click me to paste".
Saw: the panel is gone; `drive 5 windows` printed no window at all, and the screen crop of the
panel area [179,360 320x480] was entirely black. The a11y tree still listed
`frame "Snipdeck" [179,360 320x480]`. The card text says only "Click a card in the Panel and
Snipdeck pastes it into the app you were typing in." Nothing says the panel will hide or how to
bring it back. After a restart I pressed the pin (`toggle button "Keep Panel open"
[1016,388 32x32]`); then a paste shows "Pasted into Mail" and the panel stays.
Evidence: measurements above; no crop kept (the crop was a black rectangle).
Could not verify the hide/return behaviour on real Windows.

### 2. Enter saves in the Panel's new-item box, so a multi-line snippet is saved after its first line
Severity: major (sign-offs, addresses and canned replies are all multi-line).
Steps: `drive 5 start fresh`; list "Snippets"; Ctrl+N; type "Best wishes,"; press Enter to
start line 2.
Saw: item saved as just "Best wishes," with toast "Saved to Snippets"
(crop `03-enter-saved-half-signoff.png`). The box is a multi-line entry
(`entry "New item" [812,652 296x76] {multi line}`), 3 lines tall, so it looks like a place to
type several lines. The only hint is the placeholder "Add an item... (Enter to save)", which
disappears at the first keystroke; nothing mentions Shift+Enter (it works: guessed). The full
editor is the opposite: `push button "Save" desc="Save (Ctrl+Enter)"` and Enter makes a new
line. Repair cost 7 actions (open Main window, right-click, Edit..., Ctrl+End, Enter, type, Save).

### 3. Canned replies that start with a greeting are indistinguishable: card shows "Hi," and "Hello," and nothing else
Severity: major for finding by eye.
Steps: `drive 5 start fresh`; save two texts whose first line is "Hi," / "Hello," followed by a
blank line and the body (Ctrl+N, Ctrl+V, Enter).
Saw: cards 6 and 7 read "Hi," and "Hello," with an empty second row
(crop `07-hi-hello-no-preview-toast-hides-new.png`; a11y `list item "Hi,, ` then a newline; card
[808,522 304x56]). The preview row shows only the 2nd line of the text, which is blank. Same
effect on "Kind regards," -> "Pat Morgan..." (preview label 128x16 px where other cards use
230 px: cut at the line break although there is room). Hovering a card for 1.5 s at (930,500)
showed no tooltip or preview (crop `11-hover-no-preview-titles-cut.png`). A title can be added
but it is under "More options" in the editor (placeholder "Optional: the first line of the text
is used"): 3 extra actions per item.
Related: a long one-line snippet is cut at "Thanks for sending this over. Could y..." (title
label [878,538 230x20]) while the row under it stays empty.

### 4. Card numbers show "1".."9" but the shortcut is Alt+number; pressing the number starts a search
Severity: minor to major (the fastest paste path cannot be discovered by sight).
Steps: `drive 5 start fresh`; with the panel focused press `2`.
Saw: a search opens with "2" and "3 matches in all boards"
(crop `05-alt4-pasted-vs-digit-searches.png`, right half). The on-card label is 16 px wide and
draws only the digit; only the a11y tree says `label "Alt+4" [816,646 16x56]`. Alt+4 pasted
card 4 (left half of the crop: tick on the card and "Pasted into Mail"). Items 10 and up carry
no number and nothing explains why.

### 5. The toast covers the Add/Cancel buttons and the item just saved
Severity: minor.
Steps: `drive 5 start fresh`; save an item (Ctrl+N, type, Enter), immediately Ctrl+N again; or
save when the list has more than 5 items.
Saw: toast `label "Saved to Snippets" [812,760 296x40]` lies over
`push button "Cancel" [987,772 65x28]` and `push button "Add item" [1060,772 48x28]`: the whole
28 px button row is hidden (crop `06-toast-covers-add-button-search-stuck.png`). With 10 items
the newly saved card sits at [808,770 304x56], i.e. under the toast, so I could not see what I
had just saved (crop `07-...`). The toast was still up after about 10 s.

### 6. "Move to Trash" is below the fold of the card menu
Severity: minor.
Steps: `drive 5 start fresh`; click "..." on a card in the Panel.
Saw: 15 entries (Use, Copy, Paste as..., Edit..., Duplicate, Move to list..., Colour, Sensitive,
Pin, Add to paste stack, Move up, Move down, Tags..., Group..., Move to Trash). The menu ends at
"Group..." with a small down chevron; "Move to Trash" only appears after scrolling the menu
(crop `09-card-menu-delete-below-fold.png`; after scrolling it is at [891,752 217x28]). Also
"Use" is not an obvious word for "paste this".

### 7. Enter on a search with no result silently creates a junk snippet
Severity: minor (easy to do by habit).
Steps: `drive 5 start fresh`; Ctrl+F; type "address"; Enter.
Saw: "Nothing matches “address”." / "Searched every board and list." / button
"Create “address”" / "Adds a text item to Snippets"; footer "Enter creates “addre…" (cut off).
Enter added an item "address" to my list (crops `12-search-nomatch-enter-creates.png`,
`13-enter-created-junk-address.png`). I expected Enter to do nothing.

### 8. Leaving search takes 1 to 3 Escapes, and an empty search says "11 matches in all boards"
Severity: minor.
Steps: `drive 5 start fresh`; Ctrl+F; type "purchase"; Enter (pastes); Escape.
Saw: the field is emptied but the search bar stays, with `label "11 matches in all boards"
[808,472 304x20]` and a shortened list (crop `10-empty-search-11-matches.png`). A second Escape
closes it; when the history dropdown is open a third is needed (crop
`14-search-history-covers-result-and-esc-leaves-search.png`, right half: after two Escapes the
bar is still there, "12 matches in all boards"). The button "Close [Esc]" suggests one press.

### 9. Search-history dropdown covers the first result
Severity: minor.
Steps: `drive 5 start fresh`; search "office", Enter; later Ctrl+F, type "out of off".
Saw: a dropdown row "office" drawn over the match count and the title of the only result;
the title "Out of office reply" is half hidden (crop `14-...`, left half; dropdown about
186x40 px at panel offset 8,110).

### 10. "New" in the Panel header opens a menu, not a new item
Severity: polish.
Steps: `drive 5 start fresh`; click "New" (`push button "New" [942,388 61x32]`).
Saw: a 3-row menu "Save from clipboard / New item (Ctrl+N) / New list": one more click every
time, and text typed straight after the click is lost. The welcome page calls it "choose New
item in the Panel menu". Evidence: measurement above (no crop kept).

### 11. Thin stacked lines at the top/bottom edge of a scrolled list
Severity: polish (looked like a drawing glitch to me; maybe meant as a "more above" hint).
Steps: `drive 5 start fresh` with 10+ items; scroll the Panel list down.
Saw: two outlined slivers under the tab row (crop `08-stripes-top-of-scrolled-list.png`, 3x
zoom): lines of rgb(222,220,216) at panel y=100 and y=106 on rgb(251,250,247). Also visible at
the bottom of the Main window list.

### 12. After saving an edit the Panel list jumps to the top
Severity: polish.
Steps: `drive 5 start fresh`; scroll to card 7; click its pencil; change text; Save.
Saw: toast "Saved to Snippets", list back at card 1 with card 1 selected; the edited card was
out of view (it sits below the 5 visible cards, each 56 px + 6 px gap in a 352 px list), so I
could not check my fix without scrolling. No crop kept.

### 13. Main window opens on top of the Panel
Severity: polish.
Steps: `drive 5 start fresh`; click "Open Main window".
Saw: Panel at [800,360 320x480], Main window at [1,20 1100x720]: it hides 301 of the Panel's
320 px width although "Keep Panel open" was on. I twice typed into the wrong window because of
it. Evidence: window bounds from `windows`/a11y (no crop kept).

### 14. Welcome step 3: the two choice cards are very unequal
Severity: polish.
Steps: `drive 5 start fresh --wipe`; Next; Next.
Saw: `radio button "Floating" [704,434 119x188]` versus
`radio button "Docked to the right" [835,434 368x188]`; the Floating text "A small window you
can drag anywhere." wraps to 3 short lines (crop `01-step3-uneven-cards.png`).

### Could not verify / test-build limits / retracted
- "Save from clipboard" always answered "Nothing to save. Copy some text first."
  (crop `02-clipboard-nothing-to-save.png`) although `clip` was set and Ctrl+V in the box
  pasted the same text. Reported as "could not test here".
- Retracted: "toast Edit opens the Main window on a wrong item" (my mis-click on
  "Open Main window"). Toast Undo / Edit buttons were not tested.
- Once, the first click on "Trash" in the Main window sidebar (0.4 s after the window opened)
  only hovered the row; the second click selected it. Seen once, not re-tested.
- Details pane showed "Used: Never" for "Click me to paste" after I had clicked it in the
  first session; I do not know whether that paste counted.
- Double-clicking a word in the editor also took the following space ("Tuesdayand"); normal
  for Windows text boxes, noted only.
- Whether the text really landed in "Mail": judged only by the app's own toast.

## 3. Worked well
- Empty list state: "This list is empty / Copy something, then save it here." with both buttons
  and "Press Ctrl N anytime".
- Ctrl+N, type, Enter for one-liners is very quick; Ctrl+V of a URL switched the kind to Link.
- Search: instant, highlights the word in the body, shows "Default · Snippets", Enter pastes the
  top hit; Ctrl+F again selects the old query.
- Clear paste feedback when the panel is kept open ("Pasted into Mail", tick on the card) and
  the footer "Pastes into Mail".
- Delete is recoverable: toast with Undo, "Undo delete (Ctrl+Z)" in the "..." menu, and Trash
  with a restore icon; the item returned to its old place.
- Restart kept everything, including the pin and the selected list.
