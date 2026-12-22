# P2: blind, screen-reader user (keyboard + accessibility tree only)
Run 2026-12-22, 12:09-12:41. No mouse used, no crash, no lost data. All 12 tasks and the last task were finished.

Limits of the evidence: "spoken" means "present in the a11y tree"; no real screen reader was run. The driver does not print the text inside edit fields or say if a toast is announced as an alert. Not testable here: global shortcuts, tray, Windows Hello.

## 1. Tasks
| # | Result | Where I hesitated / what happened | Findable unaided? |
|---|---|---|---|
| 1 First start | done | 5 steps, all text in the tree, choices with state ("No" checked, Floating checked). Focus starts on Next, so the step text is only met by browsing. | yes |
| 2 Save three items | done | Toast "Saved to Getting started" / "Saved to Snippets", gone after about 2 s. The List field does not tell which list it will be (issue 9). | yes |
| 3 Form with 3 questions | done | Very good. Second use: "Use last answers: Name: Ms Lee · Day: Monday · Time: 9:30" is one Shift+Tab before the first field; not met going forward. Pasted "... on Monday at 10:00". | yes |
| 4 Ask for the name | done | Edit, select, "Ask each time…": "Ask for “Mr Brown” each time you use this item". "Mr Brown" stays as prefilled answer (issue 11). | yes |
| 5 Skip an answer | done | Required field: focus goes to it, "This field is required"; preview "... on Friday at ‹Time›". A field with a suggestion can be emptied: "Hello , your car is ready." is pasted without a word (issue 11). | yes |
| 6 Named section | done with trouble | It is called "Group…" and is unavailable in All items. Ctrl+K "section": "No commands match “section”". Fold state not exposed (issue 3). | partly |
| 7 Delete / restore | done with trouble | "Moved 1 item to the Trash", Ctrl+Z "Restored 1 item", Trash > Menu > Restore. My second Delete hit another item (issue 2). | yes |
| 8 Remember copies | done with trouble | "Open Settings" landed on the wrong control (issue 4). Found the second-last copy, Menu > "Save to…". | with luck |
| 9 Safety copy | done | Best part. "9 items will be added. 1 list is affected." "9 of them are also in the Trash", then "Restored 9 items from the backup; 9 of them are also in the Trash". | yes |
| 10 Password | done with trouble | Wrong password: "That password is not right. Try again." Focus lost after setting it (issue 1b), Enter on the Sensitive switch (issue 5), locking is silent (issue 7). Only sensitive items are protected, and the app says so. | yes |
| 11 Colour | done | HEX, RGB, HSL, HSB, CMYK, OKLCH and name as copy buttons; clipboard got "hsl(159.5, 50.3%, 33.1%)". | yes |
| 12 damaged / inuse | done | damaged: one toast, 8-10 s (issue 6); restored 7 items. inuse: clear dialog, focus on Quit, all text reachable. | yes, if the toast is heard |
| Last: failed | done | "Your library was left as it was", "Nothing is deleted." I dared to press "Start a new library…" because of that. Restored 7 items. The text says "restore from a backup" but no button is called that (issue 12). | yes |

## 2. Issues
### 1. HIGH: keyboard goes dead; no element has focus and shortcuts do nothing until Tab
a) Main window. `start fresh`; sidebar > Snippets, Enter; Ctrl+N (inline form); type text, Enter (or just Escape); Ctrl+F; type `zzz`; Escape. Now "no focused element exposed". Ctrl+F, Ctrl+N, Ctrl+comma and typed letters do nothing. Tab brings focus back to "Board: Default".
 - Reproduced from two new starts with Enter and one with Escape. Without the inline form first, the same search + Escape is fine (4 tries). Once the form has been used, it lasted for the rest of the session.
 - Same dead state on Recent > list Snippets > Enter (4 times; also only after the inline form had been used), and on emptying the search field with BackSpace (seen once).
 - Evidence: p2/dead_focus.png (no focus ring; "good" typed and lost).
b) Settings > Master password. After "Master password set", and after Escape out of "Change…", nothing has focus. Escape pressed 3 or more times does not close Settings. One case each.
### 2. HIGH: Delete, Ctrl+Z, Delete removes a different item
List Getting started, select "Try a template", Delete, Ctrl+Z: the ring is on the next item "Right-click for more", and the next Delete trashed that one. Position after undo seen twice. The toasts "Moved 1 item to the Trash" / "Restored 1 item" do not name the item, and no row is `selected` in the tree after Delete, so I cannot hear which item is next. Evidence: p2/after_undo.png. Recoverable from the Trash.
### 3. MEDIUM: folded / unfolded state of a group is not exposed
Both states read `push button "group Appointments, 2 items" {focusable,selectable,selected}` (3 toggles, also with `--all`). Only the arrow image changes: p2/group.png. Left / Right / Enter do work.
### 4. MEDIUM: Recent > "Open Settings" lands on the wrong control
The page says: Turn on “Keep what you copy in Recent” in Settings. The button focuses "Reset Programs" [1673,1140 48x24]; the wanted switch is 20 Shift+Tab back and scrolled out of view (twice). Enter there would press Reset. After closing Settings, focus was on the window only. Evidence: p2/settings_recent.png.
### 5. MEDIUM: Enter on the "Sensitive" switch saves the secret as plain text
In a list: Ctrl+N, type, Tab x3 to "Sensitive" (toggle, off), Enter. The item is saved unprotected: `"PIN 4711" desc="Text"`, again `"Door code 5566" desc="Text"`. Space works. The toast "Saved to Snippets" does not say it is unprotected.
### 6. MEDIUM: a damaged library is reported only by a toast that disappears
`start damaged`: "Your library couldn’t be opened, so it was moved aside to snipdeck.damaged-… Settings > Backups and your data > Restore brings back a backup." Present at 8 s, gone at 10 s; focus stays in a list of 5 sample items. Afterwards I found no trace of it in the main window or in the backup section, and `start damaged --keep` shows nothing. Whoever misses it thinks everything is gone.
### 7. MEDIUM: locking is not confirmed, and its name promises more
Ctrl+K "Lock Snipdeck": no toast (twice); the only sign is a label in the other window (Panel), "Sensitive items are locked." Unlocking does say "Library unlocked". Other items stay open.
### 8. MEDIUM: password form errors are not where the focus is
Set or Change: new password `abc`, repeat `abd`, Enter. "Use at least 8 characters." is attached to "New password", but focus stays on "Repeat the new password", which has no error text (twice; on the first run I only saw the layout move). Enter in "New password" with the repeat empty does nothing and says nothing.
### 9. MEDIUM: the "List" field does not expose its value
New item: `combo box "List" {focusable}`, no value, while "Getting started" is shown. The same tree does give values for number fields and sliders. "Jump to a section" in Settings is the same. The driver may omit it: check with a real screen reader. Evidence: p2/mysteryfocus.png.
### 10. MEDIUM: a silent Tab stop
"New item" window after Save, and the form after Paste: one Tab stop has no element and no visible ring (p2/mysteryfocus.png). Seen in both windows.
### 11. LOW: optional answers
After "Ask each time…" the old text is prefilled, so a quick Enter would send "Mr Brown" to another customer (it is announced while editing). Emptied, it pastes "Hello , your car is ready."; only the preview, which is not a Tab stop, shows it. The field is not called optional.
### 12. LOW: smaller points
- "Save to…" shows 0 beside lists with 9 and 1 items (p2/saveto_counts.png). The Recent page says "0 items" with 3 copies in it (p2/recent0.png), and the sidebar says Recent 0 from other pages.
- "Open in Colours" changes the Panel, another window; focus stays and nothing is said (twice).
- Enter on a locked secret asks for the password but does not paste afterwards; a second Enter is needed (twice).
- Down from the search field does not enter the Recent list, as it does elsewhere.
- After Restore, focus is on "Open data folder". After "Back up now" from Ctrl+K, Settings opens with nothing focused (once).
- Two "Cancel" buttons in New item while a question is being added.
- Unlock window is 440x1144 for about 220 px of content (p2/unlock.png); may be this test setup.
- `failed` tells me to restore from a backup, but the way there is behind "Start a new library…".
- New items made in All items go into "Getting started", whose own tip says to delete that list. Mitigated: deleting offers to move the items.

## 3. Three worst moments
1. The keyboard went dead after a search and Escape: I typed on and nothing was heard or kept.
2. After Ctrl+Z I pressed Delete again and a different item was gone; nothing told me which.
3. A PIN I believed was protected was saved as plain text because I pressed Enter on the switch.

## 4. What worked well
- Form: "Name, Required", live preview with ‹gaps›, focus on the missing answer, last answers read in full.
- Backup buttons named with their date; restore says what will be added before and after.
- Delete list: the description changes with "Also delete its items"; focus starts on Cancel.
- Code field: "Tab indents. Press Esc, then Tab, to leave the field."
- Start-up errors: whole text in the dialog description, safe button focused, "Nothing is deleted."
- Colour copy buttons carry the value in their name.
