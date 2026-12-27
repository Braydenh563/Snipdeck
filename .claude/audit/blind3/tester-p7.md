# P7 blind test report (slot 7): university student, default settings, new to the app

Session: `drive 7 start fresh --wipe`, one later `drive 7 start fresh`. About 95 driver shell calls (many chained).
Evidence crops are in `/opt/blind/reports/p7/`. Coordinates are screen pixels at scale 1, 1920x1200.
Not verifiable in this build: text actually landing in the other app, global shortcuts (picker, show panel),
the tray, typed triggers, anything Windows-only. Pasting is judged by the app's own toast only.

## 1. Tasks

| # | Task | Result | Actions | Notes |
|---|------|--------|---------|-------|
| 1 | First run, what is it for | success | 6 | 5-step wizard. First line "Snipdeck keeps the text you paste again and again, one shortcut away." told me enough. Getting started list with 5 self-explaining cards is good. |
| 2 | Save ten snippets | success, with gaps | 3 per plain item (Ctrl+N, type, Enter); 4 for pasted code (Ctrl+N, Ctrl+V, Ctrl+Enter); ~20 for the template | Links became "Link" and pasted code became "Code" by themselves. Code is kept exactly (indentation intact, monospace in list body, details and editor). No quick way to give a short title: the Title field is at the bottom of the full editor under "More options". Long citations therefore show only their first ~60 characters as title. |
| 3 | Paste by eye / search / number | partial | click = 1; Alt+5 = 1; search = Ctrl+F, type, Enter = 3 | By eye and Alt+number work (toast "Pasted “Shannon, C. E. (1948). A mathem…” into Mail"). Search by part of a code line is unreliable (issues 1, 2). Highlight boxes sit pixel-exactly on the letters they mark, but they mark odd single letters (issue 3). |
| 4 | Symbols | partial | 2 per symbol (word, Enter) once the Symbols tab and "Characters" filter are set | With the default "All" filter the first hit for plain maths words is an emoji or icon (issue 4). With "Characters" selected all six (∑ ≤ ≠ → ° α) were first. Emoji "book" -> "books" first. "Keep Panel open" lets you insert several in a row. |
| 5 | Template with placeholder buttons | success, clumsy | ~20 | Buttons exist for everything incl. `{pickdate:Date}` ("Asks for a date, today if left empty") and `{date}`. Fill-in dialog is clear, live preview correct: "Dear Dr Okafor, / I am writing about course PHYS2041. Could we meet on 2026-12-10? / Kind regards, Alex (s2187345), sent 2026-12-01." Calendar shows the whole month (Mon-Sun, 5 rows, 1-31, `16b-cal.png`). Building it was fiddly (issues 5, 6, 7). |
| 6 | Lists per course, tags, move | success in Main window, partial in Panel | add list 3; move 4 (select, Menu, "Move to list…", pick); tag 5 | Toast "Moved 2 items to PHYS2041 Mechanics". Sidebar ellipsises the long name cleanly ("Advanced Thermodynami…"). Panel tabs become unreadable with 5 lists (issue 8). |
| 7 | 150-line lab report | partial | paste+save 3; tools ~25 | Paste of 150 lines / 15,238 characters and every tool felt instant (under 1 s incl. my wait). Find counted "142 matches", Replace all, Sort A to Z, "Undo last change" all correct. But line numbers paint over the rest of the editor (issue 9), the text box is 288 px tall for 150 lines, and the tools are below it so you cannot see text and tools together (issue 10). Ctrl+Z did not undo a tool change (issue 11). |
| 8 | Edit a citation | success | 6 | Ctrl+E opens the editor with the cursor in **Title** (a11y: `entry "Title" ... focused`, y=703, below the text), not in the text. After save the list kept its place: item at y=643 before and after, still selected, title now "Feynman Lectures vol 1". |

Learnability: adding, pasting, lists, tags, symbols were all found without help. I would not have found that
quoting is needed for code search, nor the "Characters" filter trick, without trial and error.

## 2. Issues

### 1. Search for a literal code fragment says "No matches" although the text is there (major)
Steps: `start fresh --wipe`, finish wizard, add a Code item containing `    sum += f(x) * h;` and `    if (x > limit) {`
and another containing `        total += f(a + i * h)`. In the Panel press Ctrl+F and type each query.
Seen: `sum +=` -> "No matches in all boards" / "Nothing matches “sum +=”."; same for `x > limit`, `+=`, `total +=`.
With quotes (`"sum +="`, `"x > limit"`) -> "1 match in all boards". `total` alone -> 1 match.
Also the footer then reads "Enter creates “total +=” in Snippets", so a reflex Enter after a failed search would
create a junk item (I did not press it; unverified).
Evidence: a11y lines `label "No matches in all boards" [177,472 304x20]`, `label "Nothing matches “sum +=”." [239,588 179x19]`.
The search box description says "Words match anywhere in a title or body"; a student copying half a line of code expects it to match.

### 2. Unquoted query returns fewer results than the same query quoted (major)
Steps: as above; query `i * h` -> "1 match in all boards" (only the C loop); query `"i * h"` -> "2 matches in all boards"
(C loop and `def trapezoid`). Query `a + i` -> "3 matches": the C loop, the formula line "v = u + a*t ; …" and the
card "Shift+click to copy", but not `def trapezoid`, whose body contains `f(a + i * h)`.
Evidence: `19-aplus.png`, `17b-hl.png`; a11y list items quoted above. Not verified: the matching rule itself.

### 3. Highlight marks single stray letters, not what I typed (minor)
Steps: query `i * h` in the Panel. Title "for (int i = 0; i < n; i++) {" has one highlight, on the "i" inside "int"
(highlight x 272-275, glyph column x 273), none on the three standalone "i". Body shows "…ble x = a + i *…" with only
"i" marked; "* h" is cut off by the row buttons. For `a + i` the formula row marks only "+" (highlight x 279-286, glyph 280-284).
Query `double x`: "double" marked, "x" not.
Placement itself is exact (within 1-2 px of the glyph, colour rgb(171,205,254)). Evidence: `17b-hl.png`, `19b-zoom.png`, `20-doublex.png`.

### 4. Symbol search puts emoji before maths characters for plain maths words (major for this persona)
Steps: Panel, Symbols tab (smiley), filter "All", type the word.
First result: `sum` -> "mage" (Emoji); `less` -> "smiling face with halo"; `arrow` -> "heart with arrow";
`degree` -> "certificate" (Icon); `alpha` -> "lion" (Emoji; "greek small letter alpha" is in a second group at y=616);
`not equal` -> "not equals" (Icon), the character second.
With the "Characters" filter the first results are "n-ary summation", "less-than or equal", "right-pointing arrow",
"degree", "greek small letter alpha", "not equal". The filter and the Symbols tab are remembered when the panel reopens (good).
Evidence: a11y list items (first item at [189,552 40x40] / [189,528 40x40]). Not verified: which glyph "mage" matched on.

### 5. Kind chosen in quick add is lost when opening the full editor (minor)
Steps: Main window, Ctrl+N, click "Template", click "More options". The "New item" editor opens with
`radio button "Text" ... {checkable,checked}`; Template has to be chosen again.

### 6. Placeholder buttons scroll away after every insert; text and buttons never fit together (major for template building)
Steps: New item, Template, editor window is 560x490. The placeholder list has 25+ buttons below the text box; only 2.5 rows
are visible (`07-editor-template.png`). Scroll down to `{date}`, click it: the pane jumps back so the text box moves from
y=31 to y=287 and the buttons are gone again. Each further placeholder needs a new scroll (3-4 notches).
A second `{field:Name}` inserts the same name "Name" again; I typed `{field:Course code}` by hand.
Not verified: whether the window can be resized.

### 7. Title field is hidden at the bottom under "More options"; quick add has no title (minor)
Steps: Ctrl+N shows only text, Kind, Sensitive. In the editor, Title is reached by scrolling to the bottom and expanding
`push button "More options" desc="Title, colour, tags, trigger, privacy"`. For 150-200 character citations the list title is
the whole citation cut at "…Bell S…" (`13-list10.png`), so three citations look alike until edited one by one.

### 8. Panel list tabs unreadable with five lists (major)
Steps: add lists "PHYS2041 Mechanics", "CS1101", "Advanced Thermodynamics and Statistical Mechanics Laboratory"
(plus the two default ones). Panel tab strip: visible strip is x 245-373 = 128 px of the 320 px panel; the rest is
Symbols, Colours, "Scroll left", "Scroll right", "All lists", "Add list". The first tab is drawn as "started" (tab bounds
[194,424 105x32] start 51 px left of the strip). After "Scroll right" the long tab shows "lvanced Thermod…"
(bounds [225,424 144x32], 20 px cut on the left, ellipsis on the right). At most one and a half names are readable.
The "All lists" drop-down is fine ("Advanced Thermodynamics and S…"). Evidence: `27.png`, `29.png`, `44-panel-restart.png`.

### 9. Line numbers are drawn outside the text box, over the rest of the editor (major, visual bug)
Steps: add a 150-line Text item, Ctrl+E, expand "Text tools", turn on "Line numbers".
Numbers 1-17 sit in the Content box ([107,391 516x288], ends y=679); 18-28 continue below it at x about 124-140 over
"Text tools", "Monospace font", "Line numbers", "Change the text", "Find" (`33-gutter.png`); after scrolling the pane,
37-53 run over "Previous match", "Replace all", "List", "More options", "Title" (`34-find.png`). Also visible behind the open
"Change the text" list (`32-change.png`).

### 10. Find/replace controls and the text cannot be seen together; buttons jump away (minor to major for long text)
Steps: same item, scroll to Find, type "pendulum" -> "142 matches". "Next match" selects the hit and scrolls the pane up,
which pushes "Next match" / "Replace all" out of view (Find moves from y=394 to y=771; the buttons are no longer in the
a11y tree), so every next hit needs a scroll back (3 notches). "Replace all" gives no "replaced N" message, only
"No matches" afterwards. There is no single "Replace". Ctrl+F inside the editor does nothing (focus stays in Content).
The first hit for "Line 075" landed on the last visible row of the box with its wrapped half below the edge.

### 11. Ctrl+Z does not undo a text-tool change (minor)
Steps: Change the text -> "Sort lines A to Z" (applies at once to all 150 lines, no confirmation), click in the text,
Ctrl+Z: the text stays sorted ("== Abstract ==", "== Apparatus ==", "== Conclusion =="…). The button "Undo last change"
does restore it. Not verified: whether Ctrl+Z undid my earlier typing instead.

### 12. Quick-add box shows code in a proportional font (minor)
Steps: Ctrl+N, paste the C loop; Kind switches to Code, but the box renders the text in the UI font
(`04-codeadd.png`), while the full editor and details use monospace (`43-code-edit.png`, `05c.png`).
Also the add button's description stays "Add (Enter)" while the hint says "Enter adds a line. Ctrl+Enter saves."

### 13. Quick-add buttons move under the pointer when Kind changes (polish)
Steps: Ctrl+N; "More options" is at y=455. Click "Template": a hint line "Use {field:Name} for a blank to fill in each
time." appears and "More options"/"Cancel"/"Add" move to y=479 (24 px). With multi-line text they are at y=538.
I mis-clicked twice.

### 14. Item saved from the full editor lands after the selected item, quick-add items go to the end (polish)
Steps: with "Knuth…" selected, create the template through the full editor: it appears as item 2
(`13-list10.png`, y=390 of the scrolled list), while the nine quick-add items were appended in order.

### 15. Row tooltip loses the first indent and uses a proportional font (polish)
Steps: hover a Code row. Tooltip label text: "def trapezoid(f, a, b, n=100):\nh = (b - a) / n\n    total = …"
(a11y `label` at [1058,741 173x102]): the 4 spaces of line 2 are gone. `05c.png`.

### 16. Symbol toast hides the selected symbol's name and does not say which symbol (polish)
Toast "Pasted into Mail" [181,796 296x40] overlaps "Selected symbol" [169,760 320x48] (`23-panel.png`); item pastes name the item.

### 17. Fill-in dialog keeps its tall size after the calendar closes; dates are ISO only (polish)
After picking a date the dialog stays 440x682 with a 238 px preview panel for 5 lines of text. Both `{pickdate:Date}` and
`{date}` gave "2026-12-10" / "2026-12-01"; the button offers no format choice (the editor has `{datetime:FORMAT}` for today only).
Not verified: what "in your regional format" gives on a real Windows locale.

### 18. Other small things
- Board button in the Panel shows "Def…" although the label is 40 px wide in a 76 px button (`01-welcome.png`).
- Template row repeats its first line as body ("Dear {field:Name}," / "Dear {field:Name},…") instead of the next line.
- Preview of the template wraps inside the date: "2026-12-0" / "1?" (`12-preview.png`).
- Panel x position was 179, then 169 after hide/show, then 800 after restart (may be the test build).

## 3. Worked well
- Wizard wording, the Getting started cards, empty-list state ("This list is empty", Ctrl+N hint).
- Ctrl+N, type, Enter: three actions per snippet; kind auto-detected for links and pasted code.
- Code editor: monospace, Tab indents, hint "Tab indents. Press Esc, then Tab, to leave the field."
- Template fill-in dialog with live preview, Required marks, calendar with the whole month.
- Alt+1..9 numbers on Panel cards; one click pastes and names the item in the toast.
- Multi-select bar and "Move to list…" with counts; tags created in place; "Discard your changes?" guard.
- Text tools are fast and correct on 150 lines; "Undo last change" works.
- Data survived a restart; the edited list kept its scroll position and selection.
