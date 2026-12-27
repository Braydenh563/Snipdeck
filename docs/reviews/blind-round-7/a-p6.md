# P6 report: sorting cards with the mouse

Time used: 14:33 to 15:09. All data were my own ten cards (Apple to Juniper) in a new list "Fruit". Orders are read from the accessibility tree. `[Red]` is a section header, and `>` means "inside the section above". Drags from the section tasks on: `p6/drags.log` (an entry with "pointer 0" is a mistake in my script, not a drag). The first 12 drags are in `p6/undo.log`, which lists every order backwards.

## Top of the list: cards that land where the line does not say

**1. HIGH. Dropping onto the first card of a section puts the card in the section above (or outside), although the line is drawn inside.** Seen in the Main window, the Panel as List and the Panel as Cards, more than six times.
Steps: `start fresh --wipe`, make a list of ten cards, right-click a card > Group… twice (names "Red", "Blue"), then drag a card upwards onto the first card of a section and release.
- Before: `Damson Elder Cherry Banana Juniper [Red 4] >Iris >Fig >Grape >Hazel [Blue 1] >Apple`. Dragged Hazel onto Iris. The line is directly under the header "Red", above Iris. After: `… Juniper Hazel [Red 3] >Iris >Fig >Grape …`. Hazel is outside, above the header. Evidence: `p6/f1.png` (left: line, right: result).
- Hazel, second in Blue, dropped on Apple, first in Blue: Hazel becomes the LAST card of Red.
- Three marked cards dropped on Cherry (first in Red, coming from further down in Red) all went to Blue.
- Panel, List: Hazel onto Damson, line at y=318 under the header (header 284 to 312), Hazel left the section. Panel, Cards: Fig onto Grape (first in Red) went to Blue.
- So dragging up onto the first card can never make a card first in that section. Only dropping on the header itself does.

**2. HIGH. On a section header, the same line gives two different results.** The line depends only on the direction of the drag; the result depends on which half of the 28 px header the pointer is over.
- Main window, dragging down onto "Red": line under the header (y=475). Pointer at the middle or higher (454 on header 440 to 468): the card stays outside, above the header (Damson, Elder, Hazel: three of three). Pointer at 464, same line: the card goes in as first (Juniper). Evidence: `p6/f2.png`.
- Panel, dragging Damson up from inside Blue onto the middle of the Blue header: line ABOVE the header (y=160), but Damson stays inside as first card. Pointer 10 px higher, same line: Apple goes outside.

**3. HIGH. When the list scrolls by itself during a drag, the line stays on an old card and the card lands somewhere else.** The line does not follow the pointer until the mouse moves again.
- Panel 320x480, List. Before: `Apple Juniper [Blue 3] >Damson >Hazel >Banana [Red 5] >Cherry >Fig >Grape >Elder >Iris`. Dragged Juniper to the bottom edge (y=765), held still 0.7 s, released. The line was under Banana, the last card of Blue (y=567, 198 px above the pointer). Juniper landed in Red between Elder and Iris. Evidence: `p6/f3-1.png`, `p6/f3-2.png`.
- Upwards: Elder held at the top edge, line under Cherry in Red (y=692, pointer 470). Elder landed second in the list, outside every section. Evidence: `p6/f4-1.png`, `p6/f4-2.png`.
- If you hold longer, the line scrolls out of sight and there is no line at all.
- Main window, 720 high, twice: the line stays between Elder and Juniper even after 3 s, and Hazel lands after Juniper (`p6/main-autoscroll-line.png`).

**4. HIGH. Undo after a delete does not restore the paste stack.** Twice, once from each window.
- Mark Hazel, Grape, Iris > right-click > Add to paste stack (Panel: "1 of 3 · next: Hazel"). With the same cards marked: Move to Trash, then Ctrl+Z. The cards return to the right places, but the paste stack is empty.
- With a stack of four (Banana, Hazel, Iris, Apple), deleting three and undoing left "1 of 1 · next: Iris". The message says only "Restored 3 items". Evidence: `p6/panel-deleted.png`, `p6/panel-restored-stack-lost.png`.

**5. HIGH. New text typed after a search is lost without a word.** It happened on four occasions.
- Steps: Ctrl+N, type "Kiwi", Enter. Click Search items, type `zzz`, click "Clear search". Press Ctrl+N: no form appears. Type "Test1", Enter: nothing is saved and nothing is said. The accessibility tree reports the focus on an entry "New item" [255,148 468x68] that is not on the screen (`p6/clearsearch.png`).
- "Kiwi" itself was lost once too, when I left a search by clicking the list in the sidebar.
- Not every time: once, when the focus after "Clear search" was in "Search items", Ctrl+N opened the form and the text was saved. I did not find the exact condition.

## 1. Tasks

| Goal | Result | Notes | Without being told? |
|---|---|---|---|
| 1. Sort by dragging, Main window | done | 12 drags, up, down, next to and far: always where the line was. A drop on a card means "take its place", so moving down puts it below that card. | Yes |
| 2. Sections | done with trouble | "Group…" in the card's right-click menu; I looked at the list's menu first. Issues 1, 2, 7. | Yes, second try |
| 3. Fold, drag, unfold | done | 5 drags with Blue folded, 4 with Red folded. Hidden cards kept their place. A card dropped on the lower half of a folded header goes in as first card. | Yes |
| 4. The same in the Panel, List and Cards | done with trouble | Issues 1, 2, 3. Cards is only in Settings > Panel layout > Layout. In a list without sections the two-column drag was right five times out of five. | Only by scrolling through Settings |
| 5. Several cards at once | done | Ctrl+click, drag any one of them; all move together and keep their order. Issue 1 applies. | Yes |
| 6. Undo and redo | done | Main window: 57 steps back to the order before the first drag, all redone, every step identical. Panel (Ctrl+Z, Ctrl+Y): 34 steps, identical. Folding is a step too. One step more removes the list: issue 6. | Yes |
| 7. Menu of marked cards | done with trouble | Exactly the marked cards were meant every time. Copy is greyed in the Main window (issue 8). Pin, paste stack, delete, undo, redo and Restore from Trash hit the right cards; order and sections came back. Issue 4. | Yes, except Copy |

## 2. Other issues

**6. MEDIUM. One undo too many removes the whole list with all ten cards.** After undoing the first drag, the button says "Undo list change". Adding cards is not a step, so the next undo removes the list "Fruit" with the ten cards added since. I saw no message; the view jumps to All items. Redo brought everything back. Seen once.

**7. MEDIUM. A section disappears, with its name, when its last card is dragged out.** Twice (Blue, Solo). The message is only "Moved to position 11 of 12" (`p6/section-vanished.png`). Undo restores it.

**8. MEDIUM. Copy is greyed for several marked cards in the Main window, but works everywhere else.** With Banana, Hazel, Iris marked, right-click: Use, Copy, Paste as… and Edit… are grey, with no reason given. Ctrl+C with the same marks copies all three (`landed`: Banana / Hazel / Iris), and Copy in the Panel's menu copies all marked cards.

**9. MEDIUM. Clicking a greyed menu entry clicks the card behind the menu.** Mark three cards, right-click, click the grey "Copy": the menu closes, the three marks are gone and Apple, which was behind it, is selected. Twice. The same with the grey "Tile view" in the View menu, twice.

**10. MEDIUM. Escape does not cancel a drag in the Main window.** Hold a card, press Escape, release: the card still moves (Damson went from second to sixth in Blue; an earlier try with Grape gave the same). In the Panel, Escape during a drag closed the Panel, which ends this test build, so I could not judge that further.

**11. MEDIUM. A drop in the empty space well below the cards does nothing and says nothing.** Main window, Grape and Banana, released about 100 px or more below the last card: no line, no move. Dropping on the last card works, but the card then joins the last section. I found no way to drag a card below the last section and keep it outside.

**12. LOW. Position messages count headers in the Main window.** "Moved to position 8 of 12" while the footer says "10 items". The Panel says "5 of 10" for the same list. After moving three cards the message still names one position.

**13. LOW. Messages that do not say how many.** "Copied" for three cards. "Marked for the paste stack…" gives no number. "3 items pinned" when two of the three were already pinned.

**14. LOW. The Main window does not show on the cards what is pinned or in the paste stack.** The Panel shows both.

**15. LOW. A drag that changes nothing still adds an undo step.** Panel: Iris onto the lower part of its own header, where it was already first. The next undo then appears to do nothing.

**16. LOW. The dragged card is not marked.** In the Main window it does not fade or follow the pointer, and the blue frame can stay on another card (`p6/f1.png`, Juniper framed while Hazel moves).

**17. LOW. "Tile view" is grey in a list with sections, without a reason** (no crop kept). Settings describes the Panel's Cards as "two per row"; with sections it is one per row.

**18. LOW. Settings search finds nothing for "tile", and "panel" does not list the Layout setting under "Panel layout".** That is how I missed Cards at first.

**19. LOW. In the Panel, the colour menu for marked cards opens at the top left of the window, while its button is at the bottom** (about 700 px apart in a Panel 1000 high). Seen once.

Seen once, not reproduced: after making the first section in the Main window, the Panel showed only the last card, Grape, with empty space below.

Not testable here: global shortcuts such as Ctrl+Shift+U, pasting the stack into a real app, the docked Panel. Not tested: the Compact layout, touch.

## 3. The three worst moments
1. I dropped a card right under the header "Red", where the line was, and it jumped out of the section.
2. In the Panel the list scrolled under my card, the line stood still, and the card ended up in another section.
3. I typed a new card after a search and it was simply gone.

## 4. What worked well
- Undo and redo of drags, sections and folds: exact at every step in both windows.
- Folded sections are safe to drag around.
- Marks survive a drag, a pin and a copy.
- "Moved 3 items to the Trash" with Undo, and "Restored 3 items", are clear.
- The Panel numbers the cards in the paste stack and names the next one.
- Order and sections were still there after a restart.
