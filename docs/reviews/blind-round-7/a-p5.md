# Slot 5: daily power user (about 400 snippets), 2026-12-22, from 11:36

**Top: loss and leaks, each seen at least twice**
- A. "Delete list" with its default choice loses the sections and the hand-made order for good. Undo, Trash and backup do not bring them back.
- B. "Restore" of a backup only adds missing items. It does not take the library back.
- C. A copied secret stays on the clipboard if the library is locked before the clear time is over.

## 1. Tasks
| # | Task | Result | Where I hesitated / what happened | Findable alone? |
|---|---|---|---|---|
| 1 | Import 400 + notes | done | No plain "CSV" choice; I guessed "PhraseExpress export (CSV)". 400 of 400 title, text, folder identical to the file, order kept, odd characters intact | yes, after a guess |
| 2 | Boards, lists, sections, order | done | 30 items moved at once. A section is called "Group…". Alt+Up/Down works; mouse drag did nothing in 2 tries (may be the driver) | yes |
| 3 | Search, filter, tags | done with trouble | Kind Link and Code find nothing in 60 links and 60 code items. Tagging 20, rename, delete, undo fine | yes |
| 4 | Template from similar items | done | Very good result. Last answers need a click each time | yes |
| 5 | 10 edits, undo and redo | done | 0 differences at each of 10 undo and 10 redo steps (compared with saved states) | yes |
| 6 | Half-done edit | done | Nothing lost; second "Edit" is a trap (issue 9) | yes |
| 7 | Replace a word in many items | not done | No such function found; only one item at a time | no |
| 8 | Paste stack | done | Four in the right order | yes |
| 9 | Delete a board/list, get back, backup | done with trouble | Issues 1, 2, 5 | restore yes, its limits no |
| 10 | Export one list, import with choices | not done as asked | Only plain text per list; no choice for doubles | no |
| 11 | Password and secrets | done with trouble | Issues 3, 4, 6, 8, 10, 11 | yes |
| 12 | Trash and Recent | done | Issues 12, 13. Single restore, delete for good, Empty Trash clear | yes |
| 13 | Restart, damaged, in use | done | Restart: 425 of 425, 0 differences. Damaged: 418 of 418 of the backup came back | yes |
| 14 | Speed | done | See section 4 | - |
| 15 | Failed update | done | All 418 items of the backup came back; messages clear | yes |

## 2. Issues
Every case begins with `start fresh` (my library kept), unless said.

1. **Delete list (default) destroys sections and order. HIGH, data loss, repeated.**
   Steps: list with items alpha, beta, gamma; put beta in a section "Sec" (Ctrl+G); list menu > Delete list; leave "Also delete its items" off; confirm; Ctrl+Z.
   Saw: "Its items move to Clients on this board. You can undo it." After undo the 3 items are back, the section is not. In the large list (Stock, 30 items) January/February were gone from more than 20 items, and the order 3,1,2,4,5 became 3,1,14,14 copy,2,15,16,4. Trash says "Restoring it brings back its items." but gives no sections back either; nor does Restore of a backup.
   With "Also delete its items" ON, undo and Trash both keep the sections. Crops: delL, rst, imb, sec2.
2. **Restore of a backup only adds. HIGH.** Steps: Back up now; edit an item, move another to a different list; Settings > Backups > Restore.
   Saw: "15 items will be added. 3 lists are affected", "403 already in your library, skipped". Moved items stay moved. An edited item stays edited and its old text is added as a second item (Order 1, Function 2). With no item missing: "418 already in your library, skipped", 0 differences. No choice "go back to this state", none for one list. The word Restore promises more. Crops: rst, rst2.
3. **A copied secret stays on the clipboard when the library locks. HIGH for passwords.** Steps: clear time 30 s; copy something plain; Ctrl+C on sensitive item Door; click the lock button.
   Saw: without locking, after 46 s the earlier clipboard text was back (good). With locking right after the copy: secret still there after 85 s (12:17:43 to 12:19:08). Repeated: 12:20:51 to 12:22:16, again 85 s. (A third try did not count, the library was not unlocked.)
   Not verified: Windows clipboard.
4. **Search does not find words inside a secret and does not say so. MEDIUM, repeated.** Unlocked, search "yakdoor" (word inside Door): "No matches", "Nothing matches “yakdoor”.", "No matches in all boards". The title "Door" is found. Locked: the same text, no word about locked items. I would think the item is gone. Crops: sl, su.
5. **Trigger lost after undo of a restore. MEDIUM, seen once in the data.** Order 12 with trigger ;o12 in Trash with its board; Restore backup (the trigger goes to the restored copy); Ctrl+Z; restore the board from Trash: no item has ;o12 any more.
6. **Undo offers an edit it cannot undo. MEDIUM, repeated.** Edit a sensitive item, save, press Undo ("Undo edit (Ctrl+Z)"): "That edit of a sensitive item cannot be undone: its text is not kept". No warning when saving, so the old password is gone.
7. **No replace across items, no colour for several. MEDIUM (missing).** Ctrl+K "replace": "No commands match “replace”". Settings search and the menu for several items: nothing. 60 links must be opened one by one.
8. **Use of a locked item is forgotten. MEDIUM.** Copy or paste a sensitive item while locked: the Unlock window comes, but after unlocking nothing is copied or pasted; I must do it again.
9. **Second Edit shows the wrong item. MEDIUM, repeated.** Leave a half edit open on Function 2, select another item, Ctrl+E: the window with Function 2 comes to the front, no message. Easy to type into the wrong item.
10. **Unlock promise not kept in one case. LOW.** Edit a sensitive item, lock, move the item to Trash, unlock: the lock message said the text "is kept, and comes back when you unlock"; then "The sensitive item you were editing was closed without saving."
11. **"Lock now" in Settings did nothing. Seen once, NOT reproduced (2 tries).** About 5 clicks in 1.5 min, text stayed "Sensitive items are unlocked now". Worked after Settings was closed and opened.
12. **Recent: Ctrl+Z after deleting a Recent row undoes something else. MEDIUM, repeated.** Trash "Try a template", open Recent, delete row "copied one", Ctrl+Z: the row stays gone, "Try a template" comes back from Trash (list 4 to 5). No message that the row cannot be undone. First time it was an earlier restore that was undone.
13. **Recent: footer says "0 items" with 3 rows. LOW, repeated.** Sidebar says 3. Crop: rec.
14. **Recent was off although I chose Yes on first start. LOW, not repeated.** Setting was off ("Turn on “Keep what you copy in Recent” in Settings."). I may have mis-clicked; please check.
15. **Kind filter useless after import. MEDIUM.** `kind:link` and Filter > Kind > Link: "No matches" with 60 web addresses; Code: 0 of 60. All imported items count as text.
16. **One list can leave only as plain text. MEDIUM.** "Export as text" saves without asking; "Saved Stock-20261222.txt" does not name the folder (it was Documents). Importing it gives one single item for the whole list. No choice for doubles on import; same items are "skipped".
17. **All boards: list names cannot be told apart. LOW.** Six lists read "Imported from PhraseE…"; the list name itself is cut off. Crop: all.
18. **Half-filled template spoils the last answers. LOW, repeated.** Fill in half, use the same template again: "Use last answers" now offers only "Order: 3001"; "For: Cara" is gone. After Escape they are kept.
19. **Small windows as high as the screen. LOW.** Tags 383x1175 for one tag, Manage lists 420x1175, Manage boards 560x1144, Unlock 440x1144 (screen 1920x1200). Crops: tagw, lu.
20. **Tooltip covers the message at the bottom. LOW.** Crop: stack.

## 3. Three worst moments
1. My sections and order in Stock were gone, and "You can undo it" was not true.
2. The backup did not take me back; it left the wrong text and added doubles.
3. The secret was still on the clipboard after I had locked the library.

## 4. What worked well
- Import exact; undo and redo exact for normal items; restart with 0 differences.
- "Make a template from these…" found fields and choices by itself.
- Start messages: "Another program is using your Snipdeck library…", "Your library was left as it was", "Set library aside and start … Nothing is deleted." Calm, with the way back named.
- Damaged and failed start: 413 items restored + 5 starter items = 418 of 418; text, sections, pin and trigger as in the backup, 0 differences in both cases (order in Stock checked for damaged only). Lost: only what came after the last backup, as expected.
- Secrets in a backup: `start damaged`, Restore: "2 sensitive items need this backup’s master password." Old password: "That password is not right. Try again."; new one: 425 of 425 back, Door readable. Small snag: after unlocking, nothing is restored yet; Restore must be pressed again (the message says so).
- No secret in readable form in the library files or in the locked window.
- Speed with 425 items: all to Trash and back, each under 0.1 s in the library file. Search: result was there at the first look (the look itself takes 1.5 s), so under about 1 s. Memory 174 MB.

## 5. Not testable here / not verified
Real Windows paste, tray, global keys, user guide in browser ("Couldn’t open the link"), drag with a real mouse, screen readers, message after a password change (I saw none; the new password works, the old is refused).
Tester mistake: before 11:38 I appended two helper lines to a shared scratch file that tester 4 also used; removed within a minute. Tester 4 may have had one odd click then.
