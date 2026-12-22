# Blind test, persona 2 (blind, screen reader, keyboard only), slot 2

Method: keys only; "heard" = `a11y-focus` and `a11y`; screenshots only as evidence. One non-keyboard step: `drive focus`
to reach the Welcome window (stand-in for Alt+Tab). About 16 minutes of work.

Limit on everything below: the driver shows focus and the tree, not speech. It cannot show whether toasts, banners or
state changes are announced, and it shows no text value for edit fields or combo boxes.

## 1. Tasks

| Task | Result | Driver calls (approx) | Where I hesitated | Expected | Happened |
|---|---|---|---|---|---|
| 1 First launch | done with trouble | 75 | Focus was in an item list; no welcome heard | Focus in the welcome, step text read | Main window active (P1); focus on "Next" stays put when the step changes (P3) |
| 2 Save and send | done | 20 | Did it save / send? | Spoken confirmation | Toasts "Saved to Getting started", "Pasted “Thanks Dana” into Mail" exist in the tree, never focused |
| 3 Name + day, reuse | done | 45 | Finding "Ask each time" | A way to mark the changing part | Works well; "Use last answers" sits before the first field (P7) |
| 4 Three replies into one | done with trouble | 35 | Selection bar has no merge action | A merge action among the selection buttons | Found "Make a template from these…" in the Menu-key menu; fields named "Thanks" and "Blank" (P4). Originals are kept |
| 5 Delete, restore, recent | done with trouble | 90 | "Recent" said "No recent items" after I had used four | Recently used items there | Found under Sort by > "Recently used" (P6). Trash restore fine |
| 6 Second board, delete, restore | done | 60 | - | - | Clear names, confirm dialog with focus on Cancel, restore says "Restored board “Work”" |
| 7 Colour | done | 30 | Item does not say it is a colour | "colour" in its description | Edit (Ctrl+E) and "Paste as…" RGB work (P8) |
| 8 Date format, backup, restore | done (date value unverified) | 60 | Could not hear the current date format | Value on the combo box | Changed to "Day first: 22/12/2026"; Back up now and restore worked (P10) |
| 9 Damaged / in use | done | 25 | Damaged start looked like a new library | Warning spoken or focused | Banner not focused (P2); restore returned 7 items, 12 again. In use: clear dialog |

## 2. Problems

Bugs first, then confusion. P2 and P3 depend on announcements I could not observe.

### P1. First launch: the Welcome window is open but the Main window is active (major, bug)
Steps: `drive 2 start fresh --wipe`, then `windows` and `a11y-focus`. Seen twice.
`title="All items - Default - Snipdeck" ACTIVE`, focus `list box "Item list" [233,104 508x604]`, while
`Welcome to Snipdeck x=681 y=328 w=560 h=599` is open and not active. Tabbing goes through the Main window behind it
(Details, Open in viewer, resize slider, Board...). A blind user does not learn there is a welcome, including the
"Also keep what I copy?" choice. Not verified on real Windows (window activation may differ).

### P2. Damaged library: the warning is not where focus is (major for a screen reader; announcement unverified)
Steps: save items, `drive 2 start fresh --damaged`. Focus: `list box "Item list"`. The list holds 5 starter items, so it
sounds like my things are gone. The text "Your library couldn’t be opened, so it was moved aside to
snipdeck.damaged-20261222-1145 ... Settings > Backups and your data > Restore brings back a backup." is a label with
desc="Warning" at the bottom. The first Tab lands on a button named only "Dismiss", which does not say what it dismisses.
There is no restore button on the banner. Crop: p2/damaged.png.

### P3. Changes on screen with no focus change (major if not announced; unverified)
- Welcome: Tab to Next, Return: "Step 1 of 5" becomes "Step 2 of 5" and focus is still `push button "Next"`. Same for 2 to 3, 3 to 4.
  When first reached, the focus is "Next", not the heading or step text.
- Welcome step 2 "Test": "Press the shortcut now" is only a label.
- Add question (Ask each time): Kind silently becomes Template; the note "Snipdeck asks for “Name” each time..." is not focused.
- Save, paste, move to Trash, restore, back up: toasts are plain labels (desc="Done"). "3 selected" likewise.
- Search: "1 match in all boards" is a label at the bottom of the list.
The command palette does expose a "Back up now, 1 of 2" label, so the same may be intended elsewhere; please check with Narrator/NVDA.

### P4. "Make a template from these" names the questions "Thanks" and "Blank" (major, usability bug)
Steps: save "Thanks Anna, see you Monday", "Thanks Ben, see you Friday", "Thanks Cara, see you Tuesday"; select all three
(Home, shift+Down, shift+Down), Menu, "Make a template from these…", Ctrl+Return, Return on it.
Result: `Thanks {field:Thanks}, see you {field:Blank}`; the form reads `entry "Thanks, Required"`, `entry "Blank, Required"`.
I expected something like Name and Day, or a prompt to name them. "Thanks" is the word before the blank, so by ear it is
meaningless. Crop: p2/merged-names.png.

### P5. A Tab stop with nothing focused (major, bug)
Steps: any start, Ctrl+N, Tab to "Save", Tab once more: `no focused element exposed`, and no focus ring anywhere
(p2/silent-focus-compare.png, left = Save focused, right = next stop). The following Tab reaches "Preview".
Also in "Fill in template": between "Paste" and "Close". Affects sighted keyboard users too.

### P6. "Recent" is not my recently used items (minor, confusion)
With "keep what I copy" = No, after using items: sidebar "Recent 0", view "No recent items. Turn on “Keep what you copy in
Recent” in Settings." Recently used is a sort order. The sort button is named only `push button "Sort by"`; the current
value "Recently used" is a child label and was not part of the focused name.

### P7. "Use last answers" is easy to miss (minor, confusion)
Second use of the template: focus starts in "Name"; the button is before it, so only Shift+Tab (or a full Tab loop)
finds it. Once found it is excellent (its description lists the answers).

### P8. Colour item does not say it is a colour (minor)
`list item "#1a73e8, #1a73e8" desc="Text, ..."`: the value is read twice and the kind is "Text". Only the child
`image "Text, colour #1a73e8"` mentions colour. After pasting as RGB the toast says just "Pasted into Mail", not the format.

### P9. Search box: Enter and Down do nothing (minor)
Steps: `start sample`, Ctrl+F, type "thank" (1 match), Down, Return: focus stays in "Search items", nothing is pasted and
nothing is said. Reaching the result takes 6 Tabs (Commands, View, Detail pane, New item, Filter, Item list).

### P10. After restoring a backup, focus lands on "Open data folder" (minor, bug)
Settings, search "backup", Restore, Tab, Return (confirm "Restore"): focus jumps to `push button "Open data folder"`.

### P11. Templates are read as raw code (polish)
`list item "Hi {field:Name|NAME}, see you on {field:Day|DAY}."`, and the same string heads the Fill in window.

## Could not try / could not verify
- Actual speech, Narrator/NVDA, UIA; global hotkeys, tray, real pasting into another app.
- Current values of combo boxes ("Date format", "List") and text of edit fields: not shown by the driver, so no claim.
- Date format effect on an actual paste (only chose the option).
- User guide (F1 and Help > User guide): nothing opened; Help > Recent messages says "Couldn’t open the link" (taken to be
  this Linux build). That failure had no visible focus change after F1.
- "Start with Windows", `--unreadable`, image/file items.

## 3. Three worst moments
1. Damaged start: a normal-sounding list of starter items, my snippets gone, nothing at the focus to say why.
2. First launch: I was in an item list and never heard there was a welcome.
3. The merged template asking me for "Thanks" and "Blank".

## 4. What worked well
- Nearly every control has a full name ("Delete board Work", "Restore the backup of 2026-12-22 11:44:41").
- Confirm dialogs focus the safe button and explain consequences (delete board, discard changes, restore preview with counts).
- Errors sit on the field's description ("This field is required", "Add some text, or cancel.").
- Menu key gives a full action menu; Delete / Trash / Restore and board restore are solid.
- "Ask each time…" and "Use last answers" descriptions are clear.
- In-use dialog: title, reason, what to do, focus on Quit; data intact afterwards. Backups recovered the damaged library.
