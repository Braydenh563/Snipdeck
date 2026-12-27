# P7: bookkeeper with private notes and prices (slot 7)
Tested 14:33 to 15:05 on 2026-12-22, `start fresh --wipe`, scale 1. Invented data and passwords only.

## Top: lost text, private text, sums
- **Lost text: yes, 2 ways** (issues 1 and 2), both repeated. Plus undo that reverts the wrong thing (issue 3).
- **Private text readable while locked: none found.** Checked list, detail pane, viewer, eye button, copy, edit, search, open editors, and an editor where I had just switched "Sensitive item" off without saving. The library folder did not hold the private text in plain form. But a private item can be pasted by mistake while unlocked (issue 4), and my password became a visible item (issue 5).
- **Wrong sums: none.** Every result I checked matched my own sum, half-up to 2 decimals. One trap: numbers that can be read two ways (issue 6).

## Tasks
| # | Task | Result | Hesitated / expected / happened | Found without help? |
|---|---|---|---|---|
| 1 | Save six items | Done with trouble | "Sensitive item" sits under "More options", below the visible part. Link got `https://` added by itself, good. Highlight went to the wrong card after saving (issue 4). | Yes |
| 2 | Set a password | Done | Settings, search "password". Clear warning about forgetting it, good errors ("Use at least 8 characters.", "The two passwords are not the same."). It covers only the private items, not the library. | Yes |
| 3 | Type, do not save, lock | Done with trouble | Ordinary editors stay open and readable. Private editors close, with a message that the text is kept. In two cases it was not kept (1, 2). | Lock: only through Settings, Ctrl+K or a small icon in the small window |
| 4 | Unlock, find the text | Done with trouble | Normal case works: editor reopens with "Restored the changes you had not saved." Wrong password: "That password is not right. Try again." No way to simply unlock (issue 5). | No, I had to use a private item to get the password window |
| 5 | Search | Done with trouble | Ordinary word found, locked and unlocked. Private word never found, even unlocked, no reason given (issue 9). | Partly |
| 6 | Two items into templates | Done | "Ask each time…" worked by keyboard only. Editing the template again by keyboard did not (issue 7). | Yes |
| 7 | Calculating template | Done with trouble | Found `{calc:Qty*Price\|2}` in the Placeholders list. Every name needs its own `{number:Name}` first. The user guide did not open here. | Yes, after one error message |
| 8 | Use twice, edit, use again | Done | quarterly / twice a year / weekly + "Mrs Test", all right. My first edit went into the title by mistake (issue 7). | Yes |

### Sums checked (`landed` against my own)
Fixed price 12.50, tax 0.19: `net`, `tax`, `total`.

| Typed pieces | Pasted | Right? |
|---|---|---|
| 3 | 37.50, 7.13, 44.63 | yes |
| 2.5 and 2,5 | 31.25, 5.94, 37.19 | yes |
| 7 | 87.50, 16.63, 104.13 | yes |
| 1,234.50 / 1.234,5 / 1 234,50 / 1'234.50 | 15431.25, 2931.94, 18363.19 | yes |
| 1,234,567.89 | 15432098.63, 2932098.74, 18364197.36 | yes, but net + tax as shown gives .37 (each part rounded alone) |
| 9999999999.99 | 124999999999.88, 23749999999.98, 148749999999.85 | yes |
| 1,234 | 15425.00 (read as 1234) | see issue 6 |
| 1.234 | 15.43 (read as 1.234) | see issue 6 |
| empty | refused, "This field is required" | good |
| twelve, 3 pcs, 1e3 | refused, "Enter a number, such as 12 or 3.5." | good |
| 12,34,5 | refused, "This number can be read two ways. …" | good |

With price and tax also asked for: 3 x 12,50 at 0,19 = 7.13 / 44.63; 12 x 1.250,00 at 0,07 = 1050.00 / 16050.00; 2 x 0.335 at 0.19 = 0.13 / 0.80. All right. "19%" is refused.

## Issues

**1. HIGH. A new private text is thrown away if I lock while the library is already locked.** (2 of 2)
1. `start fresh`, set a master password, Ctrl+K, "Lock Snipdeck".
2. Ctrl+N, type a text, More options, switch on "Sensitive item". Do not save.
3. Main window, Ctrl+K, "Lock Snipdeck" again.

Seen: the editor closes: "Your library locked after a while. The sensitive item you were editing was closed without saving." After unlocking, no editor and no item. It was not "after a while" either, I had just pressed Lock. The main window does not show that it is locked, so locking twice is easy. When unlocked before step 2, the same text is kept and comes back. Evidence: `p7/n4.png`, `p7/r1.png`, `p7/r4.png` (unlocked, text gone).

**2. HIGH. Private text that the app promised to keep is lost when the app is closed.** (2 of 2: once by restarting with the driver, once with Ctrl+K "Quit Snipdeck")
1. Unlocked: Ctrl+N, text, "Sensitive item" on, do not save. Ctrl+K, "Lock Snipdeck".
2. Message: "Your library locked. What you were typing in the sensitive item is kept, and comes back when you unlock."
3. Ctrl+K, "Quit Snipdeck". No warning. Start again, unlock.

Seen: nothing comes back, Ctrl+N opens an empty editor. An ordinary unsaved text does survive a restart ("Restored the changes you had not saved." on the next Ctrl+N). Tested with new items, not with an edited saved item. Evidence: `p7/jl.png`, `p7/q2.png`.

**3. HIGH. Ctrl+Z after adding an item from the small window undoes something else.** (seen twice)
1. In the small window type a word that matches nothing, press Enter: item is created, "Saved to Getting started".
2. Press Ctrl+Z.

Seen: the new item stays. An older, unrelated change is undone. First time, 4 presses took back my edit of "Reminder text" and removed Zebra, Stapler and Tax office, with only "Undid add" on screen; nothing in Trash. Second time: count stayed at 17, "qqsecond" stayed, and "EDIT-ONE added cinnamon." vanished from "Reminder text". Before the press the Undo button already said "Undo edit (Ctrl+Z)". Redo brought all back. The "Undo" button inside the message removes the right item. Evidence: `p7/undorep.png`, `p7/ptype2.png`.

**4. HIGH. After saving a new item the highlighted card is not the one Enter pastes; it pasted a private item.** (mismatch 3 times, pasted twice)
1. Click "Reminder text". Ctrl+N, type, Ctrl+Enter.
2. Press Enter in the list.

Seen: "Reminder text" is still the blue, selected card (a11y `{selectable,selected}`), but the thin outline and the detail pane moved to its neighbour "Weber private". Enter gave "Pasted “Weber private” into Mail"; `landed`: `Client Weber phone 030 555 0101, …`. Repeat with "Folder price" selected: detail pane and paste were "Tax office". Evidence: `p7/m7.png`, `p7/m8.png`, `p7/selrep.png`.

**5. HIGH. No visible way to unlock, and my password ended up as a readable item.** (dead button and missing command each seen twice; the password mishap happened once, with two entries)
- The small window has a lock button. When locked, clicking it does nothing (a11y: push button, `actions=click`, tooltip "Sensitive items are locked."). When unlocked the same button locks.
- Ctrl+K has "Lock Snipdeck" but "unlock" finds nothing.
- I clicked the lock and typed my password. The letters went into search, Enter created the text item "Paper lamp 42 river" in plain view, and Ctrl+Z did not remove it (issue 3).
- The only way I found was to use, copy, reveal or edit a private item.

Evidence: `p7/plock2.png`, `p7/undorep.png` (small window, lower right).

**6. MEDIUM. Numbers that can be read two ways are accepted without a word.** (repeated in two templates)
"1,234" is 1234 but "2,5" is 2.5; "1.250" is 1.25 but "1.250,00" is 1250. With a price of 1.250 and 3 pieces I got a sum of 4.46; with 1,250 it was 4462.50. The app already has "This number can be read two ways", but shows it only for things like 12,34,5. The preview shows the result, if you look.

**7. MEDIUM. Editing a template opens at the title; the template text is out of sight and Shift+Tab does not reach it.** (3 times opened, Shift+Tab repeated twice)
Click a template with a title, Edit. The cursor is in "Title", below the long Placeholders list. I pressed Ctrl+End and typed, and the words went into the title ("Closing line Thank you, {field:Name}"). Shift+Tab goes More options, List, Text changes, nothing visible, then "Move to Trash", "Save". It skips the text, all placeholders and all Insert buttons. Forward it takes 14 Tabs. Evidence: `p7/t5.png`.

**8. MEDIUM. "Lock Snipdeck" sounds like everything is locked, and the main window never says so.** Ordinary items stay readable and usable. With no private editor open I saw no message about the lock and no lock sign in the main window; only the small icon in the small window changes. The unlock window does say "Your other items are always available." Evidence: `p7/lock1.png`, `p7/n3.png`.

**9. MEDIUM. Search does not say that private text is left out.** Unlocked, "marzipan" (in "Payroll private") gives "Nothing matches “marzipan”.", the same as when locked. The box's own description says "Words match anywhere in a title or body." The title "Payroll" is found in both states. Evidence: `p7/s2.png`.

**10. MEDIUM. After unlocking, what I was doing is dropped.** Enter on a private item, password: "Library unlocked", but nothing is pasted. Save of a private item while locked, password: not saved, still "Unlock your library to save this item." in red, no focus in the editor (a11y: "no focused element exposed"), and Ctrl+Enter did nothing until I pressed Tab. Evidence: `p7/r4.png`.

**11. LOW. Calculation errors are hard to act on.** The offered `{calc:Qty*Price|2}` cannot be saved alone; the message is clear about the missing `{number:…}`, but the list does not say it first. A comma in the formula (12,50) gives "“{calc:…}” is a sum of numbers and number names; …" with no hint to use a point. Results have no thousands separators although the typed number gets them ("1,250.00 … 16050.00"). Evidence: `p7/ns3.png`.

**12. LOW. Example with a wrong date.** `{date+1d} → 2026-10-18` on 2026-12-22. Evidence: `p7/t5.png`. The calc description next to it is cut off at the bottom.

**13. LOW. One Tab stop with nothing visible** in the item editor, between the last button and "Preview" (a11y: no focused element). Seen in new and edit.

**14. LOW. Unlock window is 440x1144** for about 200 pixels of content. May be this test build only.

**15. LOW. Tooltip of "Ask each time…" covers the top of the text field** when reached by keyboard. Evidence: `p7/ed1.png`.

## Three worst moments
1. My password standing in the list as an ordinary item, and Ctrl+Z removing other things.
2. "Closed without saving" for a private note I had just typed.
3. Seeing a client's private phone number pasted while another card was highlighted.

## What worked well
- The normal lock case: private editor closes at once, says the text is kept, brings it back.
- Private text hidden everywhere I looked while locked; a template may not pull in a private item.
- "Ask each time…" with a suggested answer, live preview, all by keyboard.
- Correct sums, and empty or word answers are refused with a clear message.
- Password setup texts.

## Could not verify / not testable here
- Automatic lock after 15 minutes, Windows Hello, locking with Windows, clipboard clearing.
- User guide: "Couldn't open the link" (probably no browser here). F1 in the new-item window did nothing (tried once).
- Whether an edited, already saved private item is also lost in issues 1 and 2.
- The app was slow to react at times, so I judged results only after waiting. Some of my own quick key presses went to the wrong place; I left those out.
