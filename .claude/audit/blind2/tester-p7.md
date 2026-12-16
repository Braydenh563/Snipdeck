# P7 (university student, default settings) - blind test of Snipdeck

Slot 7. Session 1: `drive 7 start fresh --wipe` (first-run wizard, then one forced restart, see issue 1).
Session 2: `drive 7 start fresh` (no wipe). Scale 1, light theme, 1920x1200.
Driver calls used: about 300 in total, counting every `a11y`, `shot` and `crop` (over the 200 target; the
template task and its detours cost most). "Actions" below means clicks, keys and typing only, not looking.
Evidence crops are in `/opt/blind/reports/p7/`. Coordinates are screen pixels.

Driver limits that are NOT app issues: `drive type` cannot type non-ASCII ("Invalid multi-byte sequence
encountered"), so I put symbols in with `drive clip` + Ctrl+V; `drive clipget` never saw what the app copied
("Error: target STRING not available"), so I judged pasting only by what the app showed.

## 1. Tasks

### First run (5 actions) - success
Next x4, "Get started". Clear and short. Step 5 tells you the two things you need ("A board is a set of
lists, one for each part of your work. A list holds your snippets." / "Tag a snippet to find it from any
list."). I left "Also keep what I copy?" on "No". Hesitation: step 2 (shortcuts) means nothing to a student
yet; I just pressed Next. After "Get started" only the small Panel is on screen, and my first click on
"Click me to paste" made the whole app vanish (issue 1).

### Task 1, save things (about 50 actions for 11 items) - success, with friction
- Citations (4): quick add is 3 actions each (Ctrl+N, type, Enter) and shows "Saved to BIOL101" with Undo
  and Edit. But there is no title box, so the whole 180-character reference becomes the title (issue 2).
  Giving one citation a short title and a tag took 11 actions.
- Formulas and symbols (2): the item editor has no way to insert a symbol (issue 3). Pasted text with
  ≤ α β √ σ ² ∑ ᵢ − μ was stored and shown correctly (`09-symbols-pasted-in-editor.png`).
- Links (1): quick add, "Link", type URL, Enter = 4 actions. No place to give the link a name without the
  full editor.
- Code (2): pasting a 6-line C loop into quick add kept line breaks and indentation, but it is saved as kind
  "Text" in a proportional font, because quick add only offers Text / Link / Template (issue 4). Python
  with `{name}` and `{s:.1f}` saved as kind Code through the full editor (7 actions); braces were left
  alone, and the viewer shows it in monospace with the 4- and 8-space indents intact (`13-code-viewer.png`).
- Email text: done as the template in task 3.
Learnability: quick add is found at once. The title, tags and Code kind are not.

### Task 2, organise by course (9 actions) - success
I chose **lists**, one per course (BIOL101, MATH204, COMP150), inside the one "Default" board: "+" next to
"Lists", type, Enter. Why: the wizard says a list is "one for each part of your work", lists are in the
sidebar and are the tabs in the Panel, and new items go into the open list. I used one **tag** ("citation")
for the kind of thing. I did not use boards: nothing on screen said when a second board is better than a
list, and the board switcher is just the word "Default". "Group…" in the right-click menu was a fourth
choice I did not understand and left alone.
Confusing: (a) lists vs boards vs tags vs groups: four ways to sort, one sentence of explanation each for
two of them; (b) where does something shared by all courses go (the lecturer email)? I put it in the
ready-made "Snippets" list; (c) with five lists the Panel can show only two tab names at a time (issue 9).

### Task 3, template with fields (about 60 actions; 8 per use once it worked) - success after two detours
The Template kind in the full editor lists the placeholders with one-line explanations, which is how I
learned `{field:Name}`; that part is good. Detours:
- Choosing "Template" in quick add and then "More options" opened the full editor on "Text" (issue 5).
- The `{pickdate:Name|FORMAT}` button inserts exactly that text; I left FORMAT because nothing says what
  to write there, and the filled email read "due on FORMAT" (issue 6).
- Opening Edit to fix it put me at the bottom of the form in the Title box, and my select-all + paste
  replaced the title, not the text (issue 7).
After the fix I used it three times (Dr Okafor / BIOL101 / 2026-12-04, Prof. Lindqvist / MATH204 /
2026-12-11, Dr Mbeki / COMP150 / 2026-12-18): select, Enter, type, Tab, type, Tab, type, Ctrl+Enter. The
live preview in "Fill in template" is very good. The fields start empty every time (fine). The calendar
button is close to unusable in that window (issue 8), so I typed the dates. After pasting from the Main
window I saw no confirmation (issue 12).

### Task 4, paste into the essay (about 20 actions) - success
- By eye: Panel, ">" on the tab strip, "BIOL101", click the Darwin card = 3 clicks. Cards show about 28
  characters of a citation, enough to tell authors apart.
- By search: Ctrl+F, "for int", Enter = 3 actions, toast "Pasted into Mail". Search looks in "all boards"
  and shows the list name under each hit. The highlight on the hits is drawn in the wrong place (issue 10).
- Symbol: Panel "Symbols" tab, type "sigma", click "Characters", click σ = 4 actions, "Pasted into Mail".
  Finding maths symbols by everyday words is poor (issue 11).
- Code: pasted from search. The Panel card shows only the first line and "sum += a[i];…", so from the Panel
  I cannot check line breaks; the Main window preview and viewer show them kept
  (`11-code-saved-as-text.png`, `13-code-viewer.png`). Whether they reach Mail: could not verify here.

### Task 5, fix, move, delete, recover - success
- Fix a citation: hover, pencil, click the text, type, Ctrl+Enter = 5 actions. Double-clicking the card did
  nothing I could see (issue 13).
- Move to another course: right-click, "Move to list…", "MATH204" = 3 actions; toast "Moved 1 item to
  MATH204". Easy.
- Delete: select, Del = 2 actions; toast "Moved 1 item to the Trash" with "Undo".
- Recover: "Trash" in the sidebar, select the item, the round-arrow button = 3 actions; "Restored 1 item",
  and it went back to BIOL101. Easy.

### Restart
After `drive 7 start fresh` everything was still there: 5 lists, all items, the tag, and "Keep Panel open"
still on.

## 2. Issues

### 1. First click on a card hides the whole app, with nothing left on screen - major (may be a limit of this build)
Steps: `drive 7 start fresh --wipe`; Next x4; "Get started"; click the card "Click me to paste" in the Panel.
Saw: the Panel closed; `drive 7 windows` printed no windows; the screenshot was all black
(first version of `04-panel-after-paste.png`). No message beforehand. I had to `start fresh` again and
turn on the pin button ("Keep Panel open", toast "Panel stays open"), after which a paste shows
"Pasted into Mail" (`05-panel-paste-feedback.png`).
Not verified: on Windows the tray icon and shortcut would bring it back; here neither exists. Still, as a
first-time user my first action made the app disappear and the wizard had not said the Panel hides after a
paste.

### 2. Quick add has no title; a long citation becomes its own title, and Title is two "More options" deep - major
Steps: `start fresh`; "Open Main window"; open a list; Ctrl+N; type a long reference; Enter.
Saw: a11y `label "Title: Watson, J. D., & Crick, F. H. C. (1953). Molecular structure of nucleic acids: ...
https://doi.org/10.1038/171737a0" [758,36 327x136]`; the same text is repeated under "Preview". In the
Details pane the heading runs out of room and stops mid-word at "https://do" (`35-details-title-cut.png`,
Hodgkin item). In the Panel the card title is cut after about 28 characters and the second line is empty
(`30-panel-biol101-cards.png`, card 304 px wide), while the one item I titled ("Mendel 1866 peas") uses
both lines.
To set a title: Ctrl+N, "More options" (opens a separate "New item" window), then a second "More options"
(desc "Title, colour, tags, trigger, privacy"), then "Title" (placeholder "Optional: the first line of the
text is used") - `07-full-editor-more-options.png`. 11 actions for one titled, tagged citation against 3.
Expected: an optional short-name line in quick add.

### 3. No symbol help where you write a snippet - major for this persona
Steps: Main window; hover an item; pencil; open "Text tools".
Saw: "Monospace font", "Line numbers", "Change the text", "Find", "Replace with", "Match case",
"Replace all", "Undo last change" (`08-editor-text-tools.png`). No symbol or character inserter. The
symbol picker exists only as the smiley tab in the Panel (a11y `page tab "Symbols" [808,424 32x32]`) and it
pastes into Mail, not into the snippet I am editing. I expected to be able to build "0 ≤ α ≤ β" inside
the app. Not verified: whether the Panel's symbols can be sent into the editor some other way.

### 4. Quick add cannot make a Code item; pasted code is saved as plain Text - minor
Steps: Main window; list COMP150; Ctrl+N; paste a 6-line C loop; Enter.
Saw: Kind choices are only `radio button "Text"`, `"Link"`, `"Template"` (quick add, [253,234 189x28]); the
full editor has six ("Text", "Code", "Link", "Template", "Image", "File"). The saved item has
`image "Text"` and "Formats: Text"; the preview is in a proportional font (`10-quickadd-multiline-paste.png`,
`11-code-saved-as-text.png`). Line breaks and indentation are kept. Also "Add an item... (Enter to save)"
does not say how to start a new line by hand; I did not test it.

### 5. "More options" from quick add forgets the kind I picked - minor
Steps: Main window; list Snippets; Ctrl+N; click "Template"; click "More options".
Saw: the "New item" window opened with `radio button "Text" ... {checkable,checked}` and
`radio button "Template" ... {checkable}`; focus was in "Title", not in the text box
(`16-template-editor.png`). Also, with "Template" chosen in quick add nothing at all explains the field
syntax (`15-quickadd-template.png`); the placeholder list only appears in the full editor.

### 6. The date placeholder button inserts "{pickdate:Name|FORMAT}" and the email then says "due on FORMAT" - major
Steps: full editor, kind Template; type some text; click the button "{pickdate:Name|FORMAT}"
("Asks for a date, today if left empty"); Ctrl+Enter; select the item; Enter; fill the fields.
Saw: in "Fill in template" the date field is labelled "Name" and the Preview reads "...extension for the
assignment due on FORMAT. Best regards, Sam" even with 2026-12-04 typed in (`19-fill-template-FORMAT.png`,
a11y label under `panel "Preview" [196,1052 408x84]`). Nothing in the list says what FORMAT may be. Writing
`{pickdate:Deadline}` by hand worked and gave "2026-12-04". Expected: the button to insert something that
works as it is, or a warning when saving.
Smaller, same screen: the example line reads "{date+1d} → 2026-10-18" on 2026-11-30
(`20-edit-template-opens-scrolled.png`); the description of {date} says "Today's date, in your regional
format" while the pick-date field wants "YYYY-MM-DD, empty for today".

### 7. Editing a template opens at the bottom of the form, with the cursor in Title - major
Steps: Main window; list Snippets; hover the template; pencil.
Saw: the "Edit item" window shows the end of the placeholder help, "Rules", "List", "More options" and
"Title"; the text box is off-screen above. `a11y-focus`: `entry "Title" desc="166 of 200 characters"
[1125,638 516x28] {focused}` (`20-edit-template-opens-scrolled.png`). The first time, my click where the
text box normally is ([1125,164 516x128]) hit help text, and Ctrl+A, Ctrl+V put the whole email into the
title (heading in the fill window became "Dear {field:Lecturer},  I am a student in ..."), while the body
stayed unchanged. For Text items the editor also opens with focus in "Title" ("0 of 200 characters",
[1125,476]) but at least the text box is visible. Expected: Edit opens at the text, with the cursor in it.

### 8. Calendar in "Fill in template" shows one week row - minor
Steps: use a template with `{pickdate:Deadline}`; click the calendar button next to the date field.
Saw: window stays 440x459; "November 2026", the weekday names and only the row with "1"; the next row is
cut in half and "Preview" shrinks from 135 px to 56 px (a11y `panel "Preview" [1316,709 408x56]`,
`21-fill-datepicker.png`). Reaching 4 December needs scrolling inside the form and "Next month". Typing the
date is quicker; the field hint "YYYY-MM-DD, empty for today" is clear.

### 9. Panel tab strip shows two course names at a time; names are cut by the arrows - minor
Steps: create three lists (five in total with the two ready-made ones); `start fresh`; look at the Panel.
Saw: tab strip is 240 px wide (`page tab list "Lists" [876,424 240x32]`). Visible: "Getting started",
"Snippets", then ">" and "+" (`23-panel-tabs-overflow.png`); a11y puts "BIOL101" at [1053,424 69x32] under
"Scroll right" [1056,428 24x24] and "Add list" [1088,424 28x32]. After one ">" the strip reads
"‹ 3IOL101  MATH204 ›" with the B half covered and COMP150 hidden (`29-panel-tabs-after-scroll.png`).
My course lists are never on the first screen of the Panel. Expected: a list menu, or my own lists first.

### 10. Search highlight is drawn in the wrong place in card titles - minor (looks broken)
Steps: Panel; Ctrl+F; type `for int`.
Saw: "3 matches in all boards". The first title, which is "for (int i = 0; i < n; i++) {", is drawn as
"ffor(int i = 0; i < n; i++) {" with a blue box over x 882-898 (`32-search-highlight-misaligned.png`,
4x zoom). The third title "Extension request email" has a 4 px blue sliver at x 919-922 on the "i" of
"Extension", where nothing matches (`33-search-highlight-stray.png`). Body lines are highlighted correctly
(`31-panel-search.png`).

### 11. Symbol search: everyday words do not find maths symbols; unrelated emoji and icons come first - major for this persona
Steps: Panel; smiley tab; type in "Search emoji, kaomoji, icons, characters".
Saw (a11y list items, in order):
- "sum": "mage", "man mage", "woman mage", "beer mug", "speedboat", then icons "calculator",
  "math operations", "plus"... No ∑. ("summation" does find "n-ary summation".)
- "less": "smiling face with halo", "neutral face", "expressionless face", "face without mouth",
  "folded hands", "leafless tree", "church", "wireless"... No ≤. ("less-than" finds "less-than or equal".)
- "alpha": "lion", "input latin letters", "llama", then CHARACTERS "greek small letter alpha"
  (`25-symbol-search-alpha.png`).
- "sigma": 4 emoji ("horizontal traffic light", "vertical traffic light", "lighthouse", "antenna bars"),
  then 23 icons ("sigma", "cell signal full", ... "figma logo", "pen", "pencil", ... "traffic signal");
  the heading "CHARACTERS" starts at y=740 of a list that ends at y=760, so no Greek letter is visible
  without scrolling or clicking the "Characters" filter.
- Clicking the "sigma" **icon** shows "Copied" (`26-symbol-pasted.png`); clicking the σ **character** shows
  "Pasted into Mail" (`27-symbol-sigma-pasted.png`). Nothing says why they differ or what an icon copies.
There is no Greek or Maths group to browse: the kinds are "All", "Emoji", "Kaomoji", "Icons", "Characters".
Also one emoji ("cracking face") is drawn as a box with "01F AE8" in it (`24-panel-symbols.png`); probably
a missing font in this build - not verified on Windows.

### 12. No confirmation after pasting a template from the Main window - minor
Steps: Main window; list Snippets; select the template; Enter; fill three fields; Ctrl+Enter.
Saw: the fill window closed; about 0.3 s later the Main window had no toast
(`22-no-toast-after-template-paste.png`, bottom strip shows only "1 item") and the Panel showed none either.
Only "Used: 2 times / Last used 2026-11-30 14:04" in Details changed. In the Panel the same kind of action
shows "Pasted into Mail". Not verified: a toast shorter than 0.3 s.

### 13. Double-click on a card in the Main window does nothing visible - polish
Steps: Main window; list BIOL101; double-click the first card.
Saw: no editor window (`windows` still listed only Panel and Main), focus on `list box "Item list"`,
Details still "Used: Never". I expected the editor. Edit is the pencil that appears on hover, "Edit… Ctrl+E"
in the right-click menu.

### 14. Welcome step 3: the two choices are very different sizes - polish
Steps: `start fresh --wipe`; Next x2.
Saw: `radio button "Floating" [704,434 119x188]` against `radio button "Docked to the right"
[835,434 368x188]`; "A small window you can drag anywhere." wraps to three lines in the narrow card
(`02-welcome-step3.png`). It reads as if "Docked" were the important choice although "Floating" is ticked.

### 15. Small wording points - polish
- A template shows "Formats: Text" in Details although its kind icon is "Template".
- "Recent 0" stayed at 0 after a dozen pastes; I expected recently used items. (The wizard does say Recent
  is "the text you copy" and I chose "No".)
- The "Moved 1 item to MATH204" toast has no "Undo" (`36-moved-toast.png`) while "Moved 1 item to the Trash"
  has one (`37-trash-toast.png`); the toolbar Undo was not tried.
- "Restore" in the Trash is an icon-only round arrow at [633,132 32x32] (`38-trash-view.png`); it worked.

## 3. What worked well
- Quick add: Ctrl+N, type, Enter, with "Saved to BIOL101 - Undo - Edit".
- Creating lists (3 actions each) and "Move to list…" (3 actions).
- The placeholder list in the Template editor and the live Preview in "Fill in template".
- Search across everything from the Panel in 3 actions, with the list name under each hit.
- Braces in C and Python code were not mistaken for template fields; indentation and line breaks kept;
  the viewer is monospace.
- Unicode maths (≤ ∑ √ α β σ ² ᵢ μ) stored and displayed correctly.
- Trash and restore; data and settings survived the restart.
- "Pasted into Mail" and "Pastes into Mail" at the foot of the Panel make the target clear.
