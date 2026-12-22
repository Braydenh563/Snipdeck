# Tester 5 (daily power user), slot 5

Builds: tasks 2-4, 6 (first restore), 7, 8 and task 9 restart/in-use/damaged start ran on the first build. The damaged-library restore and the second import/export attempt ran on snipdeck-p6b.

## 1. Tasks
| Task | Result | Driver calls (approx.) | Hesitated | Expected | Happened |
|---|---|---|---|---|---|
| 1 Start, import 320 CSV rows | NOT TESTED (test build) | 60 | which importer fits a name,text,tags CSV | file chooser, then preview | onboarding fine (5 steps). No file chooser appeared, in either build, so 0 of 320 imported; counts and mangling unverified |
| 2 Sections, second board | done | 40 | how to make a section ("Group..." is greyed in All items, works inside a list) | "New section" | 3 sections, board "Work board" + list, 2 items moved there |
| 3 Edit/move/delete, undo, redo | done | 30 | none | exact reversal | 7 undos checked, each put text/place/section back; 5 redos matched. Emptied section came back with its items |
| 4 Search | done | 15 | Trash view | finds it | accents (cafe/Zoe), quotes, list: worked; see P3 |
| 5 Export, re-import | NOT TESTED (test build) | 15 | - | Save chooser | no chooser; duplicate handling of files unverified |
| 6 Backup, delete section, restore | done with trouble | 25 | no per-list restore | section back in place, no doubles | section at end, one changed item doubled (P1, P2) |
| 7 Password, private items | not testable here | 10 | - | lock | "Snipdeck can't protect a key on this PC"; saving a Sensitive item: "Snipdeck couldn't open the encryption key, so nothing was saved." Lock/search/export leaks unverified |
| 8 Trash, restore, purge, recent | done with trouble | 30 | "Recent" | recently used items | purge asks first and undo does not bring it back; delete 13 then undo restored all; Recent is clipboard history (C1) |
| 9 Restart, --inuse, --damaged | done | 25 | - | - | restart: Getting started order identical; in-use: clear screen; damaged: restored from backup, later changes lost (P4) |

Slowness with 320 items: unverified (library never exceeded about 15 items).

## 2. Problems
P1. MAJOR - A deleted section comes back at the END of the list after restore.
Steps: `drive 5 start fresh`; in a list make sections Alpha, Bravo, Charlie (above the loose items); Settings > Back up now; select Charlie's 2 items, Delete; Settings > Restore that backup > Restore.
Seen: order was Alpha, Bravo, Charlie, loose items; after restore Alpha, Bravo, loose items, newer item, Charlie. Crop: p5/restore-section-moved-to-end.png.

P2. MAJOR - Restore creates doubles of changed/deleted items.
(a) Edit "Bravo two" to "Bravo CHANGED after backup", then restore: both "Bravo CHANGED after backup" and "Bravo two" sit in the section, nothing marks the old copy. Crop: p5/restore-duplicate-bravo.png.
(b) Preview said "3 items will be added. 0 lists are affected. 2 of them are also in the Trash ... 11 already in your library, skipped". It does not name the items or say one is an older version. After restoring, restoring "def handler_2" from the Trash as well gave 2 matches for "handler" (one Ctrl+Z undid the Trash restore).

P3. MAJOR - Search while Trash is selected searches only the Trash but says "No matches in all boards".
Steps: click Trash, type "handler" in Search. Seen: "Search results / Nothing matches "handler"." and footer "No matches in all boards", while the same search from All items found 2. A user would think the item is gone. Crop: p5/trash-search-claims-all-boards.png.

P4. MINOR - After a damaged library, the notice does not say how old the newest backup is or what is lost.
Steps: `drive 5 start fresh --damaged`. Seen: a starter library of 5 cards and a toast "Your library couldn't be opened, so it was moved aside to snipdeck.damaged-20261222-1200 ... Settings > Backups and your data > Restore brings back a backup." The toast was gone about a minute later (timeout or my Escape, not verified).
Restore (p6b) added 9 items + 1 board, skipped the 5 starter cards. LOST since the 11:56:24 backup: item "Newer item after backup", the edit "Bravo CHANGED after backup", the Trash. (The moved-aside file was the deliberately damaged one.) Order changed: the 5 starter cards now come BEFORE sections Alpha/Bravo/Charlie; in the backup they were after. Work board items not opened to verify.

P5. MINOR - Section headers have no menu. Right-click on "Charlie section" does nothing; Menu key did not open a menu (the section ended up collapsed, after my click plus Menu). I found no way to rename or delete a section as a unit.

P6. MINOR - Ctrl+K > "Import items" opens Settings at the top (Shortcuts), not at Import.

P7. POLISH - Trash rows: the title sits against the top edge of the card and is clipped ("def handler_2(...", "3 Harbour Street..."), no preview line. Crop: p5/trash-title-clipped.png.

P8. POLISH - "Set password..." looks enabled and does nothing when clicked (the description already says it is unavailable on this PC). May not occur on real Windows.

Confusion (not bugs)
C1. "Recent" reads as "recently used"; it is clipboard history and stayed 0 after I pasted an item. "Recently used" exists only as a sort choice.
C2. Import offers TextExpander and PhraseExpress CSV but no plain CSV; I could not tell which fits name,text,tags.
C3. No way to restore one list from a backup, only a whole-backup merge; "0 lists are affected" while items are added is odd wording.

## Could not test
- Import and export (tasks 1, 5): no file chooser in either build. On p6b, clicking TextExpander import, Export library and Choose folder opened no window; for Export no child process started, and for Choose folder a session D-Bus monitor showed no file-chooser call. Looks like the test build/harness, not reported as an app fault.
- Sensitive items and lock (no encryption key here), user guide ("Couldn't open the link"), global hotkeys, tray, real paste.

## 3. Three worst moments
1. Never getting my 320 snippets in.
2. Searching from the Trash and being told the item was in no board.
3. Restoring a backup to repair one deletion and getting the section at the bottom plus an old copy of an edited item.

## 4. What worked well
Undo/redo was exact, including sections; multi-select with Shift+Down and the Menu key; moving across boards from "Move to list..."; accent-insensitive search; permanent delete asks first; restart kept order; clear "in use" screen; damaged library set aside rather than overwritten.
