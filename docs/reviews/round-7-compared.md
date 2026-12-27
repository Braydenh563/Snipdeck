# Round 7, 2026-12-22: audits and blind tests, two suites compared

Two suites, A and B, each did one code audit and one blind user test, with the same briefs (`docs/plans/round-7/`) and
without seeing each other's reports. The audits read snapshot 2375fcc1; the blind testers used the Linux test build of
2375fcc1 or a966f04e. **Nothing ran on Windows, and no real screen reader was used.**

Reports: [audit A](audit-round-7/a-summary.md), [audit B](audit-round-7/b-summary.md), [blind A](blind-round-7/a.md),
[blind B](blind-round-7/b.md).

## Result

| | Audit A | Audit B | Blind A | Blind B |
|---|---|---|---|---|
| High / medium / low | 0 / 7 / 19 | 0 / 5 / 6 | 7 / 23 / 13 | 3 / 10 / 15 |
| Reported in all | 26 | 11 | 43 | 28 |
| Found by this suite alone | 21 | 6 | 35 | 21 |
| Cost at the report | $57.41 | $19.13 | $38.43 | $14.96 |
| Cost for each finding | $2.21 | $1.74 | $0.89 | $0.53 |

- **32 different problems from the audits, 63 from the blind tests.** No crash. 5 audit problems and 7 blind problems were found by both suites.
- Every audit medium was proved by a test that fails today. Blind A repeated all its highs and all but two of its mediums itself.
- The worst problems came from using the app, not from reading it: a drag that moves another card, a first day without a backup,
  Delete on another item than the marked one. Neither audit reported any of the three.
- Suite A found more and dug further into causes; suite B cost about a third to two fifths as much and each of its findings cost less.
  Suite B alone found six audit problems (two of them medium) and 21 blind ones.
- One run per suite is a small sample. A second run could rank them differently.

## High

| Problem | A | B | Fixed by |
|---|---|---|---|
| Dragging a card moves another card, in Main and in the Panel | H1 | - | UL |
| The highlighted row is not the one that Delete and Enter act on: after a drag, after Undo, after a re-sort | H2, H5 | H1 | package 6 |
| Delete list, then Ctrl+Z: the list is back without its groups | H3 | - | UL |
| The keyboard is dead in Main after Ctrl+F and Esc, after Recent then a list, after Settings opened from Recent | H4 | M1, M2 (other windows) | P9b |
| What is made on the first day is in no backup; later, a backup is as old as that day's first run | H6 | - | KD |
| High contrast: a list that opens from a field does not show the chosen row | H7 | - | package 6 |
| "Ask each time" puts the last customer's value in, and an emptied question pastes without a word | M22 (part) | H2 | roam C |
| At Windows text size 225 % the Panel shows no items | M18 | H3 | P11 |

## Medium, audits

| Problem | A | B | Fixed by |
|---|---|---|---|
| `{calc}` with decimals can be one cent too low | F7-5 | - | P12 |
| An editor opened with text or from examples keeps no draft | F7-1 | D4 | roam B |
| The draft lacks the trigger and its options | - | D3 | roam B |
| A control that goes away with its own key press leaves nothing with the keyboard (about 30 places) | I7-2 | I1 | P9b, P12 |
| After "Erase library", Recent can show a picture of the erased library | F7-10 | - | P12 |
| A group holding groups two deep cannot be moved to another list | F7-2 | F2 | UL |
| Several marked items dropped on a group header: only one moves | - | F1 | UL |
| Tab in a Code or Template item empties the field's Undo | I7-1 | - | roam B |
| A placeholder chip goes inside the blank just typed | F7-6 | - | roam B |

## Medium, blind tests

| Problem | A | B | Fixed by |
|---|---|---|---|
| Restore adds an edited item a second time and does not say so (only adding is by design) | M1 | M7 | P3, wording |
| Esc in the Panel quits the app when there is no tray icon | M2 | - | P10 |
| "New item" pressed twice drops the first text | M3 | M9 | P11 |
| Enter on the "Sensitive" switch saves the item unprotected | M4 | - | P11 |
| "Ask each time" then Save drops the question | M5 | - | roam C |
| A damaged library is explained by a short toast without a button | M6 | M3 | package 5 |
| "Open Settings" in Recent misses its switch | M7 | - | P11 |
| A drop on the first card of a group lands in the group above | M8 | - | UL |
| Undo offers a sensitive edit that it cannot undo; Ctrl+Z after deleting a Recent row undoes something else | M9, M12 | - | P10 |
| Search says nothing about hidden text | M10 | - | P11 |
| Edit on a second item shows the first one's open edit | M11 | - | roam B |
| Imported links are plain text | M13 | - | P3 |
| Folded or unfolded is not told to a screen reader | M15 | - | P9a |
| Focus on a switched-off field after setting the password; Help cannot be scrolled by keyboard; "Keep editing" loses the focus | M16, M20, M21 | - | P9b |
| A copy of a locked item is forgotten after unlocking | M17 | - | P10 |
| Tab indents after the first question, so text is overwritten | M19 | - | roam C |
| An edited saved colour keeps the old value as its title | - | M4 | P11 |
| "Make a template from these" names its questions "Blank" | - | M5 | P9a |
| Restore puts a deleted section at the end of the list | - | M6 | P3 |
| CSV import drops a tags column without a word | - | M8 | P3 |
| Searching from the Trash claims to search all boards | - | M10 | P11 |

The lows are in the four reports and go with the same packages.

## Not in 1.0

- Replace a word, or change a colour, in many items at once (blind A M14).
- Bring one list back from a backup, or choose what to import (blind A M23, DATA-34).
- The name "Recent": all five testers of blind B read it as "recently used". 1.0 keeps the name and says on the page what it holds; a new
  name is the owner's decision.

## Withdrawn

- Blind A: "a copied secret stays on the clipboard after a lock" was caused by the test build.
