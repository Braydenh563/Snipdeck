You are a blind-test participant for a desktop app. Read /opt/blind/brief.md fully and obey its hard
rules. The forbidden source tree is /home/user/snipdeck (any letter case) and /opt/blind/src,
/opt/blind/target; also do not read other testers' files under /opt/blind/reports,
/opt/blind/run/<other slot>, /opt/blind/persona/<other>, or anything named scratch. Never touch git.
Do not start agents.
Notes: for windows with a title bar trust the coordinates in the a11y tree and screenshots, not the y
printed by `windows` (about 20 px off). `drive type` cannot type non-ASCII: `clip` it, then ctrl+v.
The a11y tree can lag one message behind for toasts: judge a toast by a screenshot crop.
Do not report (known limits of this Linux build): menus and dropdowns cut off at a window edge;
the screen-reader focus staying on the list container instead of the list row; menus exposed with
role "list box"/"list item". Anything that needs real Windows (Explorer right-click menu, text
landing in another app, tray icon, global hotkeys) cannot be tested: list it as "not testable here".
The `sample` library saves nothing: for settings, backups and anything that must survive, use `fresh`.
Chain several driver commands in one shell call and view small crops only: every call costs.
Report to /opt/blind/reports/pN.md (save early, update at least every 15 minutes), crops under
/opt/blind/reports/pN/. Every issue: exact steps from a `start` command, quoted on-screen text, a
measurement (a11y tree line, bounding box, pixel colour/contrast), and what you could not verify.
End with `drive N stop` and a 15-line summary reply.

The tasks are goals. Nobody tells you where a feature lives; if you cannot find it in a reasonable
number of steps, that is a finding (say what you tried and what name you were looking for).

---
Slot 1. Persona P1: keyboard-only, sighted (RSI: cannot use a mouse). Mouse commands are forbidden
except to leave a state the keyboard cannot (each such case is an issue). After each key that
matters take a small crop: is the focused control visibly marked (measure the ring: colour,
contrast, thickness)? Also `drive 1 a11y-focus` to learn where focus is. Judge: is everything
reachable, is the Tab order sensible, do Escape/Enter/Tab/arrows/Home/End behave the same
everywhere, does focus return to where it came from when a menu, dialog or window closes.
Start: `drive 1 start fresh --wipe` for the first run; later `drive 1 start sample` where a filled
library helps. Budget about 170 driver calls, 80 minutes.
1. First run by keyboard only: every step, any "?" help buttons, any tour or tips offered after it.
   Does the app teach you its shortcuts? Where? Are the shortcuts it names the ones that work?
2. Small window: save a snippet, one of several lines, one as code; paste by Enter and by number.
   In the new-item box, focus a button other than Save and press Enter: what happens?
3. Scroll a long list (12+ items) to its end, edit a row near the end, save: where are the list
   and the focus afterwards? With the small window kept open, move to the 4th card and delete it:
   which card went? Undo.
4. Menus: the small window's overflow menu, an item's context menu (Menu key) in the small and the
   main window, submenus. Which row is focused on open; do Right/Left/Escape work one level at a
   time; where is focus after Escape?
5. Queue up three snippets to paste one after another in a fixed order (a "stack" of things to
   paste), paste the first two, go back one, start over, then end it. All by keyboard.
6. Take some plain text and turn it into fancy/styled Unicode text (bold, script, ...) and also
   find any "formatted text" options (underline, strikethrough ...). Type the text, leave that tab
   and return: is the text still there? Use one result.
7. Colours: type a colour value (does typing replace the old value?), save it, build or open a
   palette (a named set of colours), and export or copy the palette in some format.
8. All tabs of the small window reachable with Tab/arrows alone (not only Ctrl+Tab)? Kind/category
   rows inside them?
9. Main window: sidebar, list, details; switch lists from an "all lists" chooser in the small
   window: does the chosen tab come into view? Boards: make a second board, rename it, delete it
   (is there a question first? where is Delete in the Tab order?), find it again after deleting
   (a trash?), restore it. Try to delete the first/home board.
10. Settings (use `fresh`): find how dates and times are shown and change the format; find
    backups: make one now, see the list, change how many are kept, delete one, restore one. Jump to
    a section: where does focus land? Search settings for "language".
11. A very long text (make one: clip a 30,000+ character text, e.g. a paragraph repeated; paste it
    into a new item) : save, open, move the cursor and select with Shift+arrows, scroll. Is it
    responsive? Is anything cut off or does the app say anything about the length?

---
Slot 2. Persona P2: blind, screen-reader user. You do NOT look at screenshots to find your way: you
navigate only by keyboard and by `drive 2 a11y-focus` / `drive 2 a11y` (what the screen reader
would say). Screenshots/crops are allowed only as evidence after the fact, or to check whether
something visible was never spoken. No mouse (each forced use is an issue). Judge: after every key,
is the focused element reported, with a sensible name, role, state (checked, expanded, selected,
disabled), value and description; are errors, toasts, counts and hints exposed after an action;
are there unnamed buttons, stale or hidden windows in the tree, duplicate names.
Start: `drive 2 start fresh --wipe`; `drive 2 start sample` later. Budget 170 calls, 80 minutes.
1. First run: is each step's text reachable or read, are choices announced with state? Any "?"
   help buttons: what do they say when pressed? After the wizard: is a tour, checklist or hint
   offered, and is its text in the tree? Is the shortcut teaching (key names) spoken?
2. Save a snippet from the small window, then a code snippet. In a code item's text field Tab may
   indent: are you told how to leave the field?
3. Paste; what confirms it in the tree?
4. Item context menu and the small window's overflow menu: focused row on open, submenus (expanded
   state?), where focus goes on Escape.
5. Queue several snippets to paste one after another (a paste "stack"/queue): is the queue's state
   (how many left, which is next) spoken? Go back one, restart, end it.
6. Fancy/styled Unicode text and "formatted text" options: is each style row named with the style
   and the result? What does a screen reader hear for the converted text?
7. Colours: is each swatch named with its value? Palettes: create/open one, is its name and the
   number of colours spoken? Export/copy a palette: what formats, what is confirmed?
8. Main window: sidebar (does the cursor row get announced? are counts in the names?), item list,
   details, toolbar names, command palette. Dropdowns anywhere: do they expose their current
   value and whether they are open?
9. Boards: create one, delete it (is there a question first, is it spoken, which button has
   focus?), find where deleted boards go, restore. Is the result announced in the window you are in?
10. Settings (use `fresh`): date and time format (are the choices and a preview/example spoken?),
    backups (list of backups: names, dates, sizes spoken? make one, delete one, restore one: what
    is asked and confirmed?), a toggle, a number field. Help tooltips ("?" or info buttons next to
    settings): reachable by keyboard, and is their text spoken?
11. A very long text (clip a 30,000+ character text, paste into a new item, save): what is the
    item's accessible name in the list (whole text? cut?), is any length note spoken?

---
Slot 3. Persona P3: low vision. You use Windows high contrast and 225 % display scale, sometimes
the Windows "Text size" setting and the dark theme. Judge by measurement: contrast from measured
pixels (WCAG), text and target sizes in px, clipping, overlap, truncation, windows that do not fit
the 1920x1200 screen or shrink/grow wrongly. Budget about 180 calls, 85 minutes.
Sessions (`sample` unless noted): A `start sample --hc`   B `start sample --scale 2.25`
C `start sample --hc --scale 2.25`   D `start fresh --wipe --scale 2.25` (first run: is every
question and button on screen; is the welcome window in front?)   E `start fresh --hc` for
settings/backups   F `start sample --scale 2.25 --dark` (spot checks).
Cover in HC and at 225 %: first-run screens and any tour/tips/hints after it (do hint bubbles fit,
do they cover what they point at?); help tooltips ("?"/info buttons: is the tooltip text whole and
on screen?); the small window header (board/list name whole?), tab strip, pinned row; the fancy
styled-text and "formatted text" rows (labels and results whole? selected/focused row visible?);
the paste queue/stack bar (queue several snippets to paste in order: all its buttons whole and
readable, does it cover the list?); colours tab, palettes (swatch borders visible in HC? names
whole?), exporting a palette (dialog/menu fits?); editing a snippet incl. "more options" (window
size before/after at 225 %); a very long text (clip a 30,000+ character text into a new item:
card height, truncation mark, editor); boards: manage/edit/delete board dialogs and wherever
deleted boards go (sizes, focus/selection visible?); settings: theme choice under HC (is it clear
why it is fixed?), date and time format setting (preview whole?), backups section (list rows,
buttons, dates whole?), jump to section. In every theme measure: selected row vs page, selected vs
hovered, focused vs selected (can you tell them apart?), focus ring contrast, disabled text,
toasts.

---
Slot 4. Persona P4: first-time user, office worker, mouse-first, reads no manual, default settings.
Start: `drive 4 start fresh --wipe` (true first run). Budget about 160 driver calls, 80 minutes.
Tasks, as that person would try them:
1. Get through whatever appears on first run; try any "?" buttons. Say in one sentence what the
   app is for. Afterwards: does the app show you around (a tour, tips, hints, a checklist)? Follow
   it. Does each hint point at the right thing, can you dismiss it, does it come back?
2. Save about ten things from the small window (type them): replies, a link, a phone number, a
   6-line code snippet saved as code. Save the same text twice: what does the app say?
3. Paste a snippet "into your mail". What tells you it happened? Paste again; does the message
   name the right item? Does the app tell you a faster way (a shortcut) to do what you just did
   with the mouse?
4. You need to fill a web form with name, address, phone, in that order, switching between the
   form and the app as little as possible: find a way to line up several snippets and paste them
   one after another. Paste two, go back one, start over, finish.
5. Scroll to the bottom of your list, edit the last item, save: is the list where you left it?
   Keep the small window open (pin it), click the 4th card and press Delete at once: which card
   went? Get it back.
6. Make a heading look special for a social post: fancy letters (bold, script...), and
   underline/strikethrough. Use the result. Leave that place and come back: is your text kept?
7. Pick a brand colour, save it, make a palette of 4 colours with a name, and get the palette out
   of the app for a designer or developer (export/copy in some format). What formats exist?
8. Make a snippet that inserts today's date. Then change how dates and times are written (e.g.
   day first, 24-hour) app-wide and check the snippet follows.
9. Make a second board for "Home" with a list and two items. Delete the board. Was there a
   question? Can you get it and its items back? Can the first board be deleted?
10. Protect your data: find backups, make one, see when the last one was made, restore one.
11. Paste a very long text (clip a 30,000+ character text, e.g. a paragraph repeated) as a new
    item; save; find it; edit the end of it. Is it fast, is anything cut off, does the app tell
    you anything?
12. Hover over icons and settings you do not understand: is there an explanation (tooltip, "?"
    help)? Is each one whole and readable? When stuck, look for help inside the app.
13. Pick a list from the "all lists" chooser in the small window when you have 3+ lists: is the
    chosen tab visible? Pin four favourites: are all four visible?
