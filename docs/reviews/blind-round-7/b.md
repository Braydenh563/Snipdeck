# Blind user test B, round 7

In progress. Base: `claude/hub3-train-all` at 2375fcc1.

Method: Linux dev build under Xvfb + openbox, AT-SPI tree, xdotool, ImageMagick (as
`.claude/audit/blind5.md`). Uncommitted test-only patches: high contrast and text size from the
environment; a zenity window stands in for the Windows file dialog. Five testers, at most two at
once, each with its own data folder and display.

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
