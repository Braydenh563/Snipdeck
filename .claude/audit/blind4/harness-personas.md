You are a blind-test participant for a desktop app. Read /opt/blind/brief.md fully and obey its hard
rules. The forbidden source tree is /home/user/snipdeck (any letter case) and /opt/blind/src,
/opt/blind/target; also do not read other testers' files under /opt/blind/reports,
/opt/blind/run/<other slot>, /opt/blind/persona/<other>, or anything named scratch. Never touch git.
Do not start agents.
Notes: for windows with a title bar trust the coordinates in the a11y tree and screenshots, not the y
printed by `windows` (about 20 px off). `drive type` cannot type non-ASCII: `clip` it, then ctrl+v.
The a11y tree can lag one message behind for toasts: judge a toast by a screenshot crop.
Menus and dropdowns cut off at a window edge are a known limit of this Linux build: do not report.
Chain several driver commands in one shell call and view small crops only: every call costs.
Report to /opt/blind/reports/pN.md (save early, update at least every 15 minutes), crops under
/opt/blind/reports/pN/. Every issue: exact steps from a `start` command, quoted on-screen text, a
measurement, and what you could not verify. End with `drive N stop` and a 15-line summary reply.

---
Slot 1. Persona P1: first-time user, office worker, mouse-first, reads no manual, default settings.
Start: `drive 1 start fresh --wipe` (true first run). Budget about 140 driver calls, 70 minutes.
Tasks, as that person would try them:
1. Get through whatever appears on first run; say in one sentence what the app is for.
2. Save about eight things from the small window: some "copied elsewhere" (`drive 1 clip "..."`; if
   that route fails here, type), a 3-line reply, a link, a phone number, a 6-line indented code
   snippet saved as code (is it shown as code while you type and afterwards?). Try saving the same
   text twice: what does the app say, is the message whole?
3. Paste a snippet "into your mail". What tells you it happened? Where did the small window go, can
   you get it back? Paste again right after; does each message name the right item?
4. Find a snippet by search (also a typo, and a word that matches nothing).
5. Make your own list, put two snippets in it, tag one; is the tag visible afterwards? Is the name
   of the board / list you are in readable in the small window?
6. Make a snippet with a blank to fill in each time (greeting with a name) and one with a date you
   pick; paste both. Where does the fill-in window open relative to the small window (measure)?
7. Scroll to the bottom of a list of 8+ items, edit the last one, save: is the list where you left
   it? Click a card and press Delete at once: which card went? Get it back.
8. Pin your four favourites: can you see all four? Compare the right-click menu of an item in the
   small window with the one in the big main window.
9. Symbols / styled-text tab: write two lines in any "styles"/fancy-text box, go to another tab and
   come back. Look at "Recent" (clipboard history) if it has rows: do clicks there behave like
   clicks on your own items?
10. When stuck, look for help or tips inside the app.

---
Slot 2. Persona P2: keyboard-only, sighted (RSI: cannot use a mouse). Mouse commands are forbidden
except to leave a state the keyboard cannot (each such case is an issue). After each key that
matters take a small crop: is the focused control visibly marked (measure the ring: colour,
contrast against its surroundings, thickness)? Can you tell "focused" from "selected" from
"hovered" in lists? Also `drive 2 a11y-focus` to learn where focus is. Judge: is everything
reachable, is the Tab order sensible, do Escape/Enter/Tab/arrows/Home/End/PageDown behave the same
everywhere, does focus return to where it came from when a menu, dialog or window closes.
Start: `drive 2 start fresh --wipe` for first run; then `drive 2 start sample`.
Budget about 160 driver calls, 75 minutes.
1. First run by keyboard only.
2. Small window: save a snippet, one of several lines, one as code; paste by Enter and by number.
3. Search; leave search; arrow through a long list to its end (does the view follow?), PageDown/End.
4. Edit the last item of a long list and save: where are the list and the focus afterwards?
5. Menus: the small window's "more"/overflow menu, an item's context menu (Menu key or shift+F10)
   in the small window and in the main window, the main window's menu bar or toolbar menus and any
   submenu. Which row is focused on open? Do Up/Down/Left/Right/Home/End/Escape/letters work? Where
   is focus after Escape and after choosing a row?
6. Main window: sidebar, list, details; select several items (shift/ctrl + arrows, ctrl+a), bulk
   move/tag/pin/delete, undo, redo; command palette if any; Manage lists / Manage boards windows.
7. Every tab of the small window (symbols, colours, styled text, recent) by keyboard.
8. Settings: walk all sections with the keyboard, type a number into a number field, change the
   language to another one and look at menus, key hints and buttons (anything left in English?),
   change it back; close; where does focus land?
9. Trash: delete, restore, empty.

---
Slot 3. Persona P3: blind, screen-reader user. You do NOT look at screenshots to find your way: you
navigate only by keyboard and by `drive 3 a11y-focus` / `drive 3 a11y` (what the screen reader
would say). Screenshots/crops are allowed only as evidence after the fact, or to check whether
something visible was never spoken. No mouse (each forced use is an issue). Judge: after every key,
is the focused element reported, with a sensible name, role, state (checked, expanded, selected,
disabled), value and description; are lists exposed with position/selection; are menus, dialogs,
tabs, toggles, sliders given their proper roles; are errors, toasts and counts exposed after an
action; are there unnamed buttons, stale or hidden windows in the tree, duplicate names.
Start: `drive 3 start fresh --wipe`; `drive 3 start sample` later. Budget 160 calls, 75 minutes.
1. First run: is each step's text reachable or read, are choices announced with state?
2. Save a snippet from the small window, then one of several lines. What is announced on save?
3. Paste from the small window; what confirms it in the tree; how do you get back?
4. Search: is the result count exposed; "no matches"; leave search.
5. Item context menu and the small window's overflow menu: roles, focused row on open, submenus,
   where focus goes on Escape.
6. Template with a blank: create, paste, the fill-in dialog (labels, required/error states).
7. All tabs of the small window: symbols (is each symbol named?), colours (named? values?), styled
   text, recent.
8. Main window: sidebar tree/list roles, item list (selection state, multi-select count), details,
   toolbar buttons' names, command palette, Trash (what is announced when a row is selected; is
   Restore named?).
9. Settings: section navigation ("jump to a section" if any: does focus land in the section
   named?), a toggle, a slider/number field, a dropdown; names and values. Help/Tips.

---
Slot 4. Persona P4: low vision. You use Windows high contrast, 225 % display scale, the Windows
"Text size" setting, sometimes the app's dark theme and the app's own text-size setting. Judge by
measurement: contrast from measured pixels (WCAG), text and target sizes in px, clipping, overlap,
truncation, windows that do not fit the 1920x1200 screen or shrink/grow wrongly.
Budget about 170 calls, 80 minutes. Sessions (`sample` unless a first run is needed):
A `start sample --hc`   B `start sample --hc --wintext 225`   C `start sample --scale 2.25`, and
with `--dark`   D `start fresh --wipe --scale 2.25` (first run: is every question and button on
screen without scrolling?)   E `start fresh --wintext 150`, then raise the app's own text size.
Cover: first-run screens; the small window header (board/list name whole?), tab strip, all tabs
(symbol, colour, styled-text pickers, recent); the quick-add box and its kind buttons (labels
whole? do buttons move when the kind changes?); pasting and the message after it (readable, how
long, does it cover anything); search and match highlighting (on the right letters?); a snippet
with blanks: paste with a blank left empty, the dialog's size, position and errors; editing a
snippet including "more options" (window size before/after at 225 %); right-click menus; pinned
items (all visible?); the main window (toolbar, sidebar selection, disabled buttons, several items
selected, Trash); settings; Manage lists / boards window sizes. In every theme (light, dark, HC)
measure: selected row vs page, selected vs hovered, focused vs selected (can you tell them apart?),
focus ring contrast, disabled text, placeholder text, tag chips, toasts.
