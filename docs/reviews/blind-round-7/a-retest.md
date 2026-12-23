# Round 7, blind test A: retest and short round

2026-12-22. Builds: **train 2** = 6ced42a0 (with 4db62078), **train 3** = 683b6290, old = a966f04e. Linux stand-in, not Windows.
Two fresh testers used train 2 only: `a-p6.md` (dragging, several cards), `a-p7.md` (lock, templates). Their evidence crops (`p6/`, `p7/`) are not in the repository. "Repeated" below means repeated by the coordinator with an own script.

## Retest

| Item | Result |
|---|---|
| H1 wrong card moves | Fixed on train 2. No wrong card in 54 drags: Main 30 (rows, tiles, several cards, groups, after Undo, Redo, new item, delete, sort), Panel 24 (List, Cards, Compact, folded group; one card at a time). Old build: 6 of 9 failed in the same Main script. |
| H2 marked card is not the deleted card after a drag | Still there on train 2 (1 of 1). Fixed on train 3 (4 of 4: highlight elsewhere, on the dragged card, down, up). |
| H5 Delete, Ctrl+Z, Delete | Right on train 2 and train 3 (once each). |
| Ctrl+D then Delete | Right on train 3, also with both keys at once. |
| M8 drop on the first card of a group | Still there on train 2 (3 of 3), see R1. |

## High, repeated

| # | Finding | Steps | Train 2 | Train 3 |
|---|---|---|---|---|
| R1 | Drop line inside a group, card lands above its header (old M8) | Drag EEE up onto CCC, first card of "Two": line under the header, EEE goes to the end of "One"; if "One" is folded the card is out of sight. Main and Panel. P6: also on the upper half of a header. | yes | not tried |
| R2 | A kept sensitive draft is lost when the app closes | Password set, new item, text, Sensitive on, open in the editor, lock. Toast: "What you were typing in the sensitive item is kept, and comes back when you unlock." Close, start, unlock: nothing. Without closing it comes back. | yes | yes |
| R3 | Locking a second time throws away a sensitive draft | Locked already: new item, text, Sensitive on, editor, Ctrl+K "Lock Snipdeck". "Your library locked after a while. The sensitive item you were editing was closed without saving." | yes | yes |
| R4 | The quick add box in Main stays readable while locked | Text in the box, Sensitive on, lock: text still on the screen (`img/a-retest-quick-add-locked.png`) | yes | yes |
| R5 | New text typed after a search is lost | Ctrl+N, "kiwi", Enter. Search "zzz", Clear search, Ctrl+N, "test1", Enter: no box appears, nothing is saved. Cause seen: focus returns to a "New item" field that is not on the screen (accessibility tree), and Ctrl+N does not open it. The New item button does work. | 2 of 2 | 2 of 2 |
| R6 | Adding from the quick add box or the Panel is not an Undo step, so Ctrl+Z undoes something older | (a) Delete AAA, add CCC in the Panel, Ctrl+Z: AAA is back, CCC stays. (b) New list "Work", add four cards, Ctrl+Z: the list and its four cards are gone from view. Ctrl+Y brings them back. | yes | yes |
| R7 | Enter pastes another card than the marked one after adding | All items, click BBB, Ctrl+N, NNN, Ctrl+Enter, Enter: BBB is marked, AAA is pasted. P7 pasted a private phone number this way. | yes | fixed |
| R8 | Drop line stands still while the list scrolls during a drag | 18 cards, drag AAA to the bottom edge, hold: the line is under JJJ, the card lands after NNN (0.7 s) or RRR (2.5 s). `img/a-retest-autoscroll.png` | yes | yes |
| R9 | Undo of a delete does not restore the paste stack | Mark BBB CCC, Add to paste stack, Delete, Ctrl+Z: cards back, stack empty | yes | yes |

## Medium, repeated

- No way to unlock directly: the lock button does nothing when locked. Typing the password there and pressing Enter made it a readable card in "Getting started" (train 2). P7 rates this high.
- Holding Delete empties the list: 8 cards in about 1 s more after a short hold, no question. Both builds.
- After Delete has emptied the list, Ctrl+Z works once and then stops: the focus is on the window. Click the returned card and Ctrl+Z brings back the rest (tried on train 3). 6 of 6 runs, both builds.
- Escape does not cancel a drag in Main; the card moves on release. Both builds.
- In the Panel a message covers the lowest cards for some seconds; a drag from or onto them does nothing.

## Only seen by the testers

- P6 medium: Copy is grey for several marked cards in Main though Ctrl+C copies them; a click on a grey menu entry selects the card behind it and drops the marks; a group vanishes with its name when its last card leaves; a drop below the last card does nothing.
- P7 medium: "1.250" is taken as 1.25 and "1,250" as 1250 without a word; editing a titled template starts in Title and Shift+Tab skips the text; the main window never shows that it is locked; search does not say that private text is left out; the action that asked for the password is dropped after unlocking.
- Low findings: see the two reports.

## Worked

Undo and Redo of drags gave the same order at every step (P6: 57 in Main, 34 in the Panel). Menu actions met exactly the marked cards. Every sum P7 checked was right. P7 found no private text readable while locked, but did not try the quick add box (R4).

## Not tried, or not possible without Windows

- Windows: real mouse and key repeat speed, global shortcuts, pasting into a real app, tray, docked Panel, Windows Hello, locking with Windows, clipboard clearing.
- Not tried: automatic lock after 15 minutes, several cards dragged in the Panel by the coordinator (P6 did), touch, whether R2 and R3 also hit changes to an item that was already saved, the medium tester findings above on train 3.
