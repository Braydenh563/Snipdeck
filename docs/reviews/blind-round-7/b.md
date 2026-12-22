# Blind user test B, round 7

| Who | Build |
|---|---|
| Testers 1 to 4 | `claude/hub3-train-all` 2375fcc1 |
| Tester 5 | 2375fcc1; after its damaged-library start, the restore and second import/export try on `claude/p6-interface` 6abc63cc |
| Repeats ("p6" below) | `claude/p6-interface` 6abc63cc and a966f04e (they differ only in docs and one test image) |

Method: Linux dev build, Xvfb + openbox, AT-SPI, xdotool, ImageMagick (as
`.claude/audit/blind5.md`). Uncommitted test-only patches: high contrast and text size from the
environment; a zenity window stands in for the Windows file dialogs. The dialogs on the Settings
page were enabled only after tester 5 had finished, so import and export were run by the
coordinator. Five testers, at most two at once, each with its own data folder and display.

Count: 3 high, 10 medium, 15 low. No crash. No saved item was lost for good; M9 loses an unsaved
draft, M8 drops tags on import.

## Task results

| Tester | Done | Done with trouble | Not done |
|---|---|---|---|
| 1 keyboard only | 1, 2, 7 | 3, 4, 5, 6, 8 | - |
| 2 screen reader (tree only, no speech) | 2, 3, 6, 7, 8, 9 | 1, 4, 5 | - |
| 3 low vision | 3, 5, 7 | 1, 2, 4, 6, 8 | - |
| 4 first-time, mouse | 1, 2, 3, 4, 8, 10, 11 | 5, 6, 7, 9 | - |
| 5 power user | 2, 3, 4, 9 | 6, 8 | 1, 5 (test build, no dialog); 7 (no encryption key on Linux) |

Each finding below starts from a fresh instance. UI paths are under `crates/snipdeck-ui/`, `app`
and `portable` paths under `crates/snipdeck-app/` and `crates/snipdeck-portable/`.

## High

### H1. The highlighted row is not the item that Details, Delete and Enter act on
- Steps (p6): `start fresh`; double-click "Shift+click to copy"; sort "Recently used"; New item,
  type, Ctrl+Return. Tab into the list, Delete.
- Measured: the tree has one row `selected` while Details reads `Title: Repro two`; Delete moved the
  new, unhighlighted item to the Trash (read from the database). On 2375fcc1 the same happens in
  Manual order too, and Enter pasted another row than the highlighted one.
- p6: fixed in Manual order, **still there in sorted order** (retried on a966f04e: highlight
  "Shift+click to copy", Details `Title: Retry three`, Delete trashed "Retry three"). With the first
  row selected instead of the second, highlight and Details agreed. Recoverable (undo, Trash).
- Tester 1's way in, after a re-sort (2375fcc1): some items already used; Sort by > Recently used;
  arrow down to the 4th row; Enter; Enter again. The list re-sorted, row 1 had the selected fill,
  row 4 the focus ring and Details; Delete removed the ring row. Seen twice by the tester. My p6 try
  on a fresh library did not re-sort after Enter, so this path is not confirmed on p6.
- Known family: round 6 #13. File: `crates/snipdeck-app/src/controller/main_ctl*`. Effort M.
- ![](img/cursor-sorted-p6.png)

### H2. "Ask each time" sends the last customer's value, or nothing, without warning
- Steps: new item "Hi Priya, your order has shipped"; select "Priya"; Ask each time..., name it;
  use it. Press Enter; or empty the box and press Enter.
- Measured: the description says `suggests "Priya"`; the form opens filled with "Priya", so one
  Enter sends it. Emptied: preview label `Order shipped for ` [514,1001 380x17], no gap mark, no
  "Required"; toast `Pasted "Order shipped for ..." into Mail`. Removing the suggestion needs
  hand-editing `{field:Customer|Priya}`.
- p6: still there. Files: `crates/snipdeck-app/src/fill.rs` (`preview()` marks gaps only for
  required fields), the editor's Ask-each-time code. Effort M.

### H3. At Windows text size 225 % the Panel shows no items
- Steps: `start sample --wintext 225`.
- Measured: `list box "Items" [24,728 361x17]`, 17 px high; pinned row and tip fill the Panel.
- p6: still there. Known: blind5 H2. File: `crates/snipdeck-ui/ui/panel.slint`. Effort M.
- ![](img/text-225-panel.png)

## Medium

| # | Finding, steps | Measured | p6 / known | File | Effort |
|---|---|---|---|---|---|
| M1 | Keyboard focus lost after saving in Manage boards or Manage lists; Escape is dead. Commands > Manage boards, Tab to Edit, Enter, rename, Enter, Esc, Esc | `no focused element exposed`; window stays open. Tab brings focus back at the top | still / family of blind5 H1 | `ui/board_manager.slint`, `controller/main_ctl/boards.rs` | M |
| M2 | A Tab stop with nothing focused: New item, Tab to Save, Tab (also in the fill form) | `no focused element exposed`, no ring; next Tab reaches Preview | still / - | editor and fill `.slint` | S |
| M3 | Damaged library looks like total loss. `start fresh --damaged` after saving | starter items only; toast [658,864 476x63], gone by 47 s; no lasting notice, no Restore button | still / - | `app/src/paths.rs`, `toast.rs` | M |
| M4 | An edited saved colour keeps the old value as its title. Save #0f6e56, edit to #1D4ED8 | `list item "#0f6e56 ≈ darkolivegreen, #1D4ED8"` | still / - | `snipdeck-colour/src/saved.rs`, editor save | S |
| M5 | "Make a template from these" names the questions "Blank" or "Thanks" and "Blank"; renaming needs raw syntax; the original values are not offered | `Thanks {field:Thanks}, see you {field:Blank}` | still / - | template-from-items code | M |
| M6 | Restore puts a deleted section at the end of the list. Sections Alpha (top) and Charlie; back up; delete Alpha's items; restore | order before: Alpha, loose, Charlie; after: loose, Charlie, Alpha | same code / - | `snipdeck-portable` restore | M |
| M7 | Restore adds the old version of an edited item as a second item with the same title; the preview does not name it | edit after backup, restore: both "CHANGED Today is..." and "Today is..." titled "Try a template"; preview only "3 items will be added. 0 lists are affected." | same code / merge is by design, the silence is not | same, restore preview | M |
| M8 | CSV import drops a `tags` column and says nothing; there is no plain CSV choice | 320 rows, header `name,text,tags`, via TextExpander: 320 items, 0 tags; preview "320 items will be added. 1 list is affected." | same code / finish plan: name every loss | `portable/src/importers/textexpander.rs`, `csvtable` | S |
| M9 | Pressing "New item" again in an empty list selects the whole quick-add draft; typing replaces it and Ctrl+Z does not bring it back | draft "Buy milk and bread" -> "X" -> Ctrl+Z x4: empty | still / - | `main_window.slint` quick add | S |
| M10 | Searching while Trash is selected searches only the Trash but claims all boards. Click Trash, search an item that exists | "Nothing matches" and footer "No matches in all boards" | still / - | `controller/main_ctl*` | S |

![](img/colour-old-title.png) ![](img/trash-search.png)

## Low

| # | Finding | p6 / known | Effort | Likely file |
|---|---|---|---|---|
| L1 | Main search: Ctrl+F, "thank", Down, Enter do nothing; the result is 6 Tabs away | still / - | S | ui/main_window.slint |
| L2 | First start: Welcome not the active window (3 of 5 starts, 2 of 3 on p6) under openbox; Windows not checked | blind5 first-run | S | app/src/main.rs (window order) |
| L3 | A library exported with two boards imports as one board named after the file, lists "Board / List", plus an empty "Default / Snippets" | by design (SPEC DATA-20) | M | portable/src/import.rs |
| L4 | A deleted board in the Trash offers "Copy"; it says "Nothing to save. Copy some text first." | still | S | ui/main_window.slint (Trash rows) |
| L5 | Details keeps "Used: Never" right after a paste | still, blind5 L17 | S | controller/main_ctl/detail.rs |
| L6 | After restoring a backup by keyboard, focus jumps to "Open data folder" | still | S | ui/settings.slint |
| L7 | A data file that cannot be opened (folder in its place) says "Another program is using your library"; contrived | still | S | app/src/open_failure.rs |
| L8 | The "in use" start window has only Open data folder and Quit, no Try again | - | S | ui/startup_failure.slint |
| L9 | "Already saved as Thanks for your message, we will reply w in ..." cuts mid-word, no quotes or ellipsis | still | S | ui/editors.slint |
| L10 | Template items are titled with raw `{field:Name\|Sam}` code in list, Details and fill form | still | M | title derivation; ui/template_fill.slint |
| L11 | A colour item's description says "Text"; its value is read twice | still | S | ui/main_window.slint card |
| L12 | Help > Shortcuts: the Undo note is cut ("...forgotten when it closes o") | still | S | ui/help.slint |
| L13 | Colour values in Main's colour panel are cut with "..." (HSL, HSB, CMYK, OKLCH) | still | S | ui/main_window.slint colour panel |
| L14 | The damaged-library toast's button is named just "Dismiss"; Commands > "Import items" opens Settings at Shortcuts, not Import | still | S | app/src/toast.rs, commands.rs |
| L15 | "Recent" reads as recently used; it is copied text. All five testers stumbled | wording | S | ui wording |

## Import and export (coordinator, p6 build)

- 320-row CSV: preview, "Imported 320 items" toast, line breaks kept; the same file again: "320
  already in your library, skipped. Nothing new to import."
- Export library wrote one `.snipdeck` file with a toast; importing it into an empty library added
  320, skipped the 5 starter items (see L3).

## Worked well

"Ask each time" from a selection, by keyboard or mouse; "Use last answers"; live preview; "Already
saved"; "Make a template from these"; board delete dialog (focus on Cancel) and restore; restore
preview; Trash restore; undo and redo exact over long runs; duplicate handling on re-import; colour
formats; high-contrast focus and disabled text (disabled "New item" 14:1); in-use screen; damaged
file set aside, not overwritten; control names.

## Seen by a tester, not repeated

| Report | Result |
|---|---|
| Section header has no menu (5) | not so: right-click gives rename, colour, ungroup, nest, move, delete |
| Trash titles clipped (5) | titles complete in my run |
| Escape did not close "Edit item" (3) | closed when opened by the card's pencil |
| "Use last answers" skips an empty answer (3) | field came back as "DATE" (the H2 default); no such button seen |
| "Set password..." does nothing (5) | Linux has no key store; not a finding |

Not re-run (one tester's observation only): welcome Yes/No focus ring shows only its top edge (1,
matches the finish plan's first-run note); two focus rings in the fill form (1); tooltip covers the
selected word (1); Colours opened from Main takes no typing (1, maybe Linux); Panel over-scrolled
after saves (4); Trash card buttons on the card border (3); Trash details say "Click one item" with
one clicked (4); a renamed new list is not preselected (3); 225 % scale Panel header clipped (3).

## Not tested

Clipboard contents, pasting into another app, global hotkeys, tray, UIA and a real screen reader,
DPI and high contrast on Windows: none can be tested here. Also: password, lock and private items
(no key store), speed with 320 items, offline, images and files.

Raw reports: `b-p1.md` to `b-p5.md`.

## Tasks given

```
Persona 1 (slot 1): you use only the keyboard (RSI: no mouse; mouse commands are forbidden unless the
keyboard truly cannot get you out, and each such case is a problem). Sighted. After keys that matter, check
that you can SEE where you are. Start: `drive 1 start fresh --wipe`; `start sample` when a filled library helps.
1. First launch: get through it. Did it teach you how to work it from the keyboard, and was what it said true?
2. You send booking confirmations where the guest name, date and room change every time. Save it so the app
   asks you for those three each time; use it. Then send a second one to the same guest without retyping all.
3. You already have a saved reply that contains a customer's name ("Hi Priya, your order has shipped"). Make
   the app ask for the name each time instead.
4. While filling in one of these, leave something empty. Can you tell, before it goes out, what will happen?
5. Delete a snippet by mistake and get it back; then find what you used most recently and use it again.
6. Put your snippets into a second board of your own, rename it, delete it, and get it back.
7. Change a brand colour: you saved #1f6feb, it is now #0a5cc2. Replace it, and hand a developer the value in
   another colour format.
8. Without the mouse, get from the small window to the big one and back, and into settings and out.
```

```
Persona 2 (slot 2): you are blind and use a screen reader. Navigate only by keyboard and by
`drive 2 a11y-focus` / `drive 2 a11y` (that is what you would hear). No screenshots to find your way (only as
evidence afterwards). No mouse. After every key: is what has focus said, with a sensible name, kind, state
and value; are results of actions, errors and counts said? Start `drive 2 start fresh --wipe`; `sample` later.
1. First launch: get through it, hearing every step and choice.
2. Save a short reply; use it (send it). What tells you it happened?
3. Make a snippet that asks you for a name and a day each time; fill it in; do it again reusing your earlier answers.
4. You have three almost identical replies ("Thanks Anna, see you Monday", "Thanks Ben, see you Friday",
   "Thanks Cara, see you Tuesday"). Save them, then turn them into a single one that asks for what differs.
5. Delete one, find it where deleted things go, bring it back. Find your recently used ones.
6. Make a second board, delete it, restore it.
7. Save a colour, then change it to another value; give it to someone as a different format.
8. Change how dates are written, and make a backup, see the list of backups, and restore one.
9. Your computer crashed: `drive 2 start fresh --damaged` (after you have saved things). What is said? Are your
   things still reachable? Also try `drive 2 start fresh --inuse`, then `release`.
```

```
Persona 3 (slot 3): low vision. You use Windows high contrast and 225 % scale, sometimes large text
(`--wintext 225`) and dark theme. Judge by measured contrast (WCAG formula on measured pixels), sizes in px,
clipping, overlap, truncation, windows that do not fit 1920x1200 or jump in size.
Sessions: `start sample --hc --scale 2.25` (main), `start fresh --wipe --scale 2.25` (first launch),
`start sample --wintext 225`, `start sample --scale 2.25` and `--dark` (spot checks).
1. First launch at your settings: can you read and reach everything?
2. Make a snippet that asks for a name and a date each time; fill it in, leaving one empty: can you see what
   will go out? Then use it again with your earlier answers.
3. Turn a word of a saved reply into something asked each time, by selecting it while editing.
4. Delete things and get them back from where deleted things go; find your recently used ones.
5. Boards: make one, look at managing and deleting it, restore it.
6. Colours: save one, replace it with another, make a named set, export it.
7. Make a backup and restore from it; read the backup list and the preview of what will be restored.
8. `start fresh --damaged` and `start fresh --unreadable` after saving things (both with `--hc --scale 2.25`):
   is the message and every button readable and reachable?
Everywhere: can you tell selected from hovered from focused; is disabled text readable; do toasts fit?
```

```
Persona 4 (slot 4): first-time user, office worker, mouse-first, reads no manual, default settings.
Start: `drive 4 start fresh --wipe` (true first launch).
1. Get through whatever appears; follow any tips it offers. Say in one sentence what the app is for.
2. Save six things (replies, a link, a phone number, a few lines of code). Save one twice: what happens?
3. You write "Dear <name>, your appointment is on <day> at <time>" all day. Make it quick to send; send two,
   the second for the same person on another day without retyping the rest.
4. You saved "Hi Sam, thanks for your order #4471". Make the name and number be asked for each time.
5. Leave one of them blank when sending: did you know what would happen before it went?
6. You have three near-identical replies that differ only in a city name. Save them, then merge into one that
   asks for the city.
7. Delete a few things, get them back. Find the thing you used a few minutes ago.
8. A second board "Home" with a list and two items; delete the board; get it and its items back.
9. Pick a brand colour, save it, change your mind and replace it with another; send it to a designer and a developer.
10. Back up your things, delete a few, then get them back from the backup without losing what you added after.
11. Quit and reopen; then `start fresh --inuse` (another program has your files), then `release`; then
    `start fresh --damaged`. What would you do at each?
```

```
Persona 5 (slot 5): daily power user who knows apps like this well but has never seen this one.
Start: `drive 5 start fresh --wipe`. In your files folder is `old_snippets.csv` (320 snippets from your old tool).
1. Get past the start and bring your 320 snippets in. Check nothing got lost or mangled (count them).
2. Organise: make at least three sections inside a list and move items into them (several at once); make a
   second board and move some things there.
3. Do many edits, moves and deletes in a row, then take them all back step by step, then redo some. After
   each undo check that the thing is really back where it was (place, section, text).
4. Search for things; use several in a row.
5. Export your library to a file, then bring that file back in: what happens to duplicates?
6. Back up. Then delete a section with its items and change some others. Restore that list from the backup:
   are the sections and order right, are newer items kept, are there doubles?
7. Protect the private stuff: set a password, mark some items private, lock, try to see them (in search,
   exports, undo), unlock. Does anything private show while locked?
8. Delete a lot, find it in the bin, restore some, remove some for good. Find your recently used.
9. Restart the app (`start fresh`): is everything as you left it? Then `start fresh --inuse` and `release`;
   then `start fresh --damaged`: can you get your work back?
Note anything slow with this many items.
```
