# Audit round 6, 2026-12-22: three suites compared

Three suites of four auditors read the same snapshot (commit e370ee29) with the same brief, without seeing each other's reports.
Each auditor had two passes, the second for files it had left unread. **Everything is from reading the code. Nobody ran Snipdeck.**
The twelve reports are in `docs/reviews/audit-round-6/`; the brief is `docs/plans/fable-audit-round-6.md`.

## Result

| | Suite A | Suite B | Suite C |
|---|---|---|---|
| Reported: high / medium / low | 0 / 11 / 11 | 3 / 25 / 31 | 1 / 14 / 18 |
| Reported in all | 22 | 59 | 33 |
| Different problems | 22 | 59 | 31 |
| Found by this suite alone | 10 | 37 | 11 |
| of those, high / medium | 0 / 5 | 3 / 12 | 0 / 1 |
| Output tokens | 220k | 300k | 229k |
| Cache reads | 58.9M | 29.4M | 49.3M |
| Cache writes | 1.6M | 4.1M | 2.0M |
| Tool calls | 388 | 556 | 468 |

- 83 different problems from 114 reports. 4 were found by all three suites; 21 by two; 58 by one.
- The hub read the code for 40 and agrees; 7 are confirmed in part; 36 are not checked. No checked finding turned out to be wrong.
- Severities below are the highest any suite gave. Suites disagreed often: B called the rebuild that undoes a lock low, C called it high; A read that flow and passed it.
- One round per suite is a small sample. A second run could rank them differently.

## All findings

"Checked" is the hub reading the code, not a test. P1 to P6 are the packages in `docs/plans/finish-2026-12-22.md`.
P7 backup safety, P8 templates and importers, P9 keyboard and screen reader, UL undo and lock, KD keys, typing and dock.

| # | Severity | Problem | A | B | C | Checked | Package |
|---|---|---|---|---|---|---|---|
| 1 | high | Rebuild from backup ending after a lock reopens the library unlocked | - | flows F7 (low) | flows F1 | read | P1 |
| 2 | high | One very compressible file over 5 MiB makes every backup fail and be deleted, and an export unreadable | - | interface F1 | - | read | P7 |
| 3 | high | Typing "10" in "Daily backups to keep" applies "1" first and deletes backups | - | interface F2 | - | read | P7 |
| 4 | high | The Picker gives a screen reader no selected row and no result count (needs Windows) | - | interface F3 | - | partly | P9 |
| 5 | medium | "Delete for good?" keeps a row number, so another Trash entry can be purged | flows F4 | flows F1 | flows F5, interface F3 | read | P6 |
| 6 | medium | Text typed in a Sensitive editor is lost if another editor is open at unlock | flows F1 | data F2 | flows F3 | read | UL |
| 7 | medium | The window in front is checked before the wait for Alt/Win, not after | platform P3 (low) | platform F1 | platform P-1 (low) | read | P2 (fixed on its branch) |
| 8 | medium | Undo history keeps plain text after an item becomes Sensitive, and through a lock | data D6-1 | data F4 (low) | - | no | UL |
| 9 | medium | The typing hook is never put back after Windows drops it (needs Windows) | platform P2 | platform F3 | - | read | KD |
| 10 | medium | Injected Backspace, Left, Tab and Enter combine with a held Ctrl, Shift or Alt (needs Windows) | platform P4 (low) | platform F2 | - | read | KD |
| 11 | medium | "Clear Recent" and two sisters destroy the focused button | interface F4 (low) | interface F15 | - | read | P9 |
| 12 | medium | Undo of a move or list delete loses the group for good | data D6-5 | - | data D1 | read | UL |
| 13 | medium | Main's keyboard cursor stays at a row number when rows move | flows F5 (low) | - | flows F2 | read | P6 |
| 14 | medium | Import drops items whose text repeats within the same file | interface F1 | - | interface A1 | read | P3 |
| 15 | medium | Caps Lock state in the typing hook can stay inverted (needs Windows) | - | platform F4 | platform P-0 | read | KD |
| 16 | medium | Save after an Undo behind an open editor shows one text and pastes another | - | flows F3 | data D2, flows F4 | read | UL |
| 17 | medium | A kept draft is lost when Sensitive, pin, tag or colour changes first | - | flows F4 | flows F7 | read | UL |
| 18 | medium | Undo of a settings reset outside Settings never re-applies shortcuts | - | flows F11 (low) | flows F6 | read | UL |
| 19 | medium | Tags window rows past the first screen cannot be reached by keyboard | - | interface F4 | interface F1 | no | P6 |
| 20 | medium | Choosers, All lists, calendar and Colours grids are silent while arrowing | - | interface F6 | interface F9 (low, calendar only) | no | P9 |
| 21 | medium | The lists menu highlight leaves the view and nothing scrolls | - | interface F7 | interface F7 | read | P9 |
| 22 | medium | Manage lists promises an undo it does not offer | - | interface F12 | interface F8 (low) | read | P9 |
| 23 | medium | Beeftext import brings switched-off combos in with live triggers | - | interface L10 (low) | interface A2 | read | P8 |
| 24 | medium | Undo of a text edit loses HTML/RTF over 64 KiB at once | data D6-2 | - | - | read | UL |
| 25 | medium | Quick add, capture, drop, colour save and Recent promote record no Undo step | flows F2 | - | - | read | UL |
| 26 | medium | Every paste re-owns the source program's OLE formats (needs Windows) | platform P1 | - | - | no | KD |
| 27 | medium | Espanso import rewrites unquoted numbers (+49... loses the +) | interface F2 | - | - | read | P3 |
| 28 | medium | Main's own keys win while a group name is typed | interface F3 | - | - | read | P6 |
| 29 | medium | Undo of an Add erases an item in the Trash for good | - | data F1 | - | read | UL |
| 30 | medium | Clearing old content during a backup freezes the window about 5 s and leaves deleted text on disk | - | data F6 | - | read | P4 |
| 31 | medium | A resolution change loses the dock and strands a tucked tab (needs Windows) | - | platform F9 | - | read | KD |
| 32 | medium | A Sensitive copy can return to the clipboard and stay there (needs Windows) | - | flows F2 | - | read | KD |
| 33 | medium | Fill form: Enter past a switched-off last field lands on Cancel | - | interface F5 | - | read | P8 |
| 34 | medium | {number} and {calc} read "1,000" as 1 | - | interface F8 | - | read | P8 |
| 35 | medium | Espanso import ignores a date's offset, with no note | - | interface F9 | - | read | P8 |
| 36 | medium | Restore makes a second group of the same name | - | interface F10 | - | read | P7 |
| 37 | medium | Recording a shortcut already in use runs it (needs Windows) | - | interface F11 | - | no | P9 |
| 38 | medium | A copied table range is saved without its table (needs Windows) | - | interface F13 | - | partly | P8 |
| 39 | medium | Ditto import turns picture and file clips into text such as "CF_DIB" | - | interface F14 | - | partly | P8 |
| 40 | medium | Help, Shortcuts cannot be scrolled by keyboard | - | interface F16 | - | partly | P9 |
| 41 | medium | Tag and group colour dialogs commit on the first arrow key | - | - | interface F2 | partly | P6 |
| 42 | low | One unreadable Sensitive item blocks every master password change | data D6-3 | data F5 | data D8 | no | P1 |
| 43 | low | The Recent listener reads a hung program's clipboard (needs Windows) | platform P5 | platform F7 | - | no | KD |
| 44 | low | Second restore of a list from the Trash brings it back empty | - | data F3 | data D4 | no | UL |
| 45 | low | Espanso options Snipdeck supports are dropped on import | - | interface L1 | interface A3 | no | P8 |
| 46 | low | A crafted .snipdeck file can keep the import busy | - | interface L2 | interface A5 | no | P8 |
| 47 | low | One drag of 17 rows renumbers the list inside an Undo step | data D6-4 | - | - | no | UL |
| 48 | low | Two capture paths save secret-looking text in the clear | flows F3 | - | - | no | UL |
| 49 | low | No flush at sign-out when the tray window could not be made (needs Windows) | platform P6 | - | - | no | KD |
| 50 | low | Picker: Undo of a delete cannot be reached by keyboard | interface F5 | - | - | no | P9 |
| 51 | low | A saved colour's menu says "Delete" for Move to Trash | interface F6 | - | - | no | P6 |
| 52 | low | The sweep of orphaned files is skipped when due with the backup | - | data F7 | - | no | UL |
| 53 | low | A bitmap-only copy may be read as fully transparent (needs Windows) | - | platform F5 | - | no | KD |
| 54 | low | Pictures are converted while the clipboard is open | - | platform F6 | - | no | KD |
| 55 | low | The tray icon keeps its first size after a scale change (needs Windows) | - | platform F8 | - | no | KD |
| 56 | low | A Panel moved off a removed monitor overwrites the other monitor's place (needs Windows) | - | platform F10 | - | no | KD |
| 57 | low | Panel sizes are stored without their scale | - | platform F11 | - | no | KD |
| 58 | low | A shorter "Lock after" waits for the old timer, up to 4 hours | - | flows F5 | - | read | UL |
| 59 | low | The Undo on "Settings reset" is dead after an error message | - | flows F6 | - | read | UL |
| 60 | low | A clipboard clear refused at a lock is never retried | - | flows F8 | - | read | UL |
| 61 | low | A parked list editor keeps the board's position, not its id | - | flows F9 | - | partly | P9 |
| 62 | low | Ctrl+E or F2 with several rows selected edits the first one | - | flows F10 | - | read | P9 |
| 63 | low | A refresh during a Panel search unmarks rows of other lists | - | flows F12 | - | partly | P9 |
| 64 | low | Manage tags loses the keyboard after a rename | - | interface L3 | - | no | P9 |
| 65 | low | "Keep editing" in the item editor gives the focus to nothing | - | interface L4 | - | no | P9 |
| 66 | low | docs/format.md gives the wrong limit for items.json | - | interface L5 | - | no | P8 |
| 67 | low | Import into one board cuts long made-up names without a note | - | interface L6 | - | no | P8 |
| 68 | low | Import with "skip duplicates" leaves empty lists | - | interface L7 | - | no | P8 |
| 69 | low | Folder import counts one link twice as skipped | - | interface L8 | - | no | P8 |
| 70 | low | Symbols: the text group strip is not spoken | - | interface L9 | - | no | P9 |
| 71 | low | "lower case" changes the inside of placeholders | - | interface L11 | - | read | P8 |
| 72 | low | Settings, Privacy leaves out the temporary copies of pasted files | - | interface L12 | - | read | P8 |
| 73 | low | Help: Ctrl+F does nothing when the Shortcuts tab is already open | - | interface L13 | - | read | P9 |
| 74 | low | Panel "Delete list" skips what Main's delete does | - | - | data D3 | no | UL |
| 75 | low | A parked draft outlives a delete for good | - | - | data D5 | no | UL |
| 76 | low | Undo does not give a code back to the trashed item it was taken from | - | - | data D6 | no | UL |
| 77 | low | After a password change, a repeat copy makes a second Recent entry | - | - | data D7 | no | UL |
| 78 | low | A second copy on another data folder deletes the first one's pasted files (needs Windows) | - | - | platform P-2 | read | KD |
| 79 | low | Copying several items leaves some out and says only "Copied" | - | - | flows F8 | read | UL |
| 80 | low | Holding Delete to clear a search goes on to delete items | - | - | interface F4 | no | P9 |
| 81 | low | Deleting the last saved colour loses the keyboard focus | - | - | interface F5 | no | P9 |
| 82 | low | Tags window says "You can undo it" but offers no way there | - | - | interface F6 | no | P9 |
| 83 | low | Import and Restore refuse one-character triggers the editor allows | - | - | interface A4 | no | P8 |
