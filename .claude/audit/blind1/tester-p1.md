# P1 — first-time user (office worker, mouse-first), slot 1

Runs: `start fresh --wipe` (scale 1, 1920x1200), then `start sample`, then `start fresh --wipe --screen 1366x768` (welcome size only).
About 95 driver calls. Evidence crops are in `p1/`. Coordinates are screen pixels.
Caveat on my own driving: four mis-clicks were mine (wrong coordinates), noted where they matter.

## 1. Tasks

| # | Task | Result | Driver actions | Learnable without help? |
|---|------|--------|----------------|-------------------------|
| 1 | First run, understand the app | Success | 6 | Yes |
| 2 | Save snippet from clipboard | Partial (worked around) | ~12 | The menu item yes; it did not work here |
| 3 | Paste via the Panel | Success, after a detour | ~10 | Yes (one click), but feedback only seen once the Panel was pinned |
| 4 | Find by search | Success | 2 | Yes |
| 5 | Own list + tag | Success, tag was hard to find | ~16 | List: yes. Tag: only by exploring Edit > More options > scrolling |
| 6 | Template with a field, use once | Success on the second attempt | ~20 | No, not from the Panel alone |

**T1.** Five steps: "Welcome to Snipdeck", "Your shortcuts", "Where the panel sits", "Start-up", "Your first snippet". The first line, "Snipdeck keeps the text you paste again and again, one shortcut away.", told me what it is for. "The panel: A strip of your snippets beside the app you are working in. Click one to paste it there." was the sentence that made it click. Hesitations: step 2 shows "Quick capture: Not set" while step 1 promised a shortcut to "save the clipboard" (I did not know those were the same thing); step 5 says "choose New item in the Panel menu" but the Panel has a "+ New" button, not something I would call a menu. The Getting started cards in the Panel ("Click me to paste", "Try a template") are a good second lesson.

**T2.** Panel > "+ New" > "Save from clipboard" is the first item: exactly where I looked. Result both times: toast "Nothing to save. Copy some text first." although `clipget` returned my text. Workaround: "New item", Ctrl+V into the box (this did read the clipboard), "Add" -> toast "Saved to Snippets  Undo  Edit". The brief warned the build may not see the clipboard, so I count the feature as "could not test here", but note that Ctrl+V in the same window did see it. Before any of this, my first click on "+ New" was answered with a "Keep what you copy in Recent?" dialog (issue 2).

**T3.** Clicking the card with the Panel unpinned: the Panel just disappeared; no window, no message (and in this build no way to bring it back; I had to `start fresh` again). Expected: some sign that it pasted. With "Keep Panel open" on: toast "Pasted into Mail". The footer "Pastes into Mail" is reassuring before the click. The detour was the stuck tooltip (issue 1), which cost 5 clicks.

**T4.** Magnifier, typed "carter": "1 match in all boards", the word highlighted, and "My snippets · Snippets" under the card. Later, typing the tag name "email" also found it, with "tag: email" on the card. Very good.

**T5.** "+" at the right of the tabs made a list at once, named "New list", toast "List added"; I expected to be asked for a name. Double-click on the tab opened "Edit list" (name, colour, icon); renamed to "Signatures". Right-click the card > "Move to list…" > "Signatures" -> toast "Moved 1 item to Signatures". Tag: the tutorial card says right-click lets you "tag it", but the right-click menu has no tag entry (issue 5). Found it under pencil > "More options  Title, colour, tags, trigger, privacy" > scroll down > "New tag, then Enter". After saving, nothing on the Panel card shows that it has a tag.

**T6.** In the Panel's quick box I picked "Template" and typed "Dear {name}, thank you for your order." because the tutorial card says "Placeholders in braces fill in when you use the card." Nothing in the quick box says how to ask for a value. "More options" opened the big editor, scrolled to the bottom and with Kind back on "Text" (issues 6, 7). After switching to Template, a Placeholders list appeared; "{field:Name}  Asks for a value each time" is what I needed, 11th in a list that starts with {date}, {time}, {datetime:FORMAT}, {uuid}. Save with `{name}` appeared to do nothing (error was off-screen, issue 8). With "Dear {field:Name}, thank you for your order." it saved. Using it: a "Fill in template" window with a "Name  Required" box and a live Preview "Dear Priya, thank you for your order."; "Paste" -> "Pasted into Mail" (seen on the second use). That dialog is excellent. A first-timer would not reach `{field:Name}` without opening the full editor and scrolling.

**Sample library.** Yes, it changes the impression: cards with a real title and a preview line ("Thanks, received / Thanks for sending this over…"), a pinned strip, three meaningful lists. In my own library every card showed the same sentence twice (issue 12), which made the deck look broken rather than tidy. The sample also shows a `{field:Name}` template, which would have taught me T6 at once; the fresh "Try a template" card only shows {date} and {time}.

## 2. Issues

### 1. Tooltips stick after a click, cover neighbouring controls and swallow clicks — major
Steps: `start fresh` (after first run) > click the pin "Keep Panel open" (1032,404) > click the "Snippets" tab (1017,440).
Saw: the black tooltip "Keep Panel open" stays after the click; it stayed while I moved the pointer to (940,700), waited 1.5 s and clicked the tab three more times and "Getting started" once. The tab never switched. Only `key Escape` removed it.
Evidence: `13-tab-after-tooltip.png`, `14-tooltip-stuck.png`. Tooltip box about x 978–1086, y 424–447 (pixel (1010,428) = srgb(23,22,19) in three successive screenshots; after Escape srgb(245,243,241)). The tab is `page tab "Snippets" [983,424 68x32]`: covered across its full width and 24 of its 32 px height.
Same fault, other buttons:
- "Search (Ctrl+F)" tooltip, box x 874–973, y 424–447, still shown many actions later over the list tabs, hiding "Getting started"/"Snippets" (`30-template-quick.png`, `37-template-saved.png`), and overlapping the top of the search field (`17-search.png`, a11y `label "Search (Ctrl+F)" [882,428 84x16]` vs `entry "Search items" [808,432 187x36]`).
- "Create (Enter)" tooltip of the quick box's Add button stays after the box has closed, x 1019–1111, y 748–771, and covers the toast text "This template can’t be read. Open it to fix it." (`39-use-name.png`; toast label `[848,752 220x48]`), and is still there with the Main window open (`43-stale-tooltip-create.png`).
- "Edit", "Add list" tooltips likewise (`28-tagged.png`, `18-addlist.png`).
Not verified: whether this is the same with a real mouse on Windows (the driver's pointer does not move unless told to); but the pointer was moved well away in the first case and the tooltip stayed.

### 2. The "keep what I copy" question is asked twice, and steals the first click — major
Steps: `start fresh --wipe` > Next x4 (leaving "Also keep what I copy?" on "No", which is preselected) > "Get started" > click "+ New" in the Panel.
Saw: instead of the New menu, a dialog "Keep what you copy in Recent?" / "Nothing is kept unless you say Yes, and you can change this any time in Settings. Recent keeps the text you copy, on this computer only, for the last 200 copies or 7 days, whichever comes first. Passwords from password managers and Sensitive items are never kept." with "No" and a dark, emphasised "Yes". After "No" the New menu did not open; I had to click "+ New" again.
Evidence: `01-welcome.png` (radio "No" `{checkable,checked}` [279,536 244x24]), `06-recent-asked-again.png` (dialog `panel "Keep what you copy in Recent?" [1081,360 320x480]`, buttons No [1275,668 41x28], Yes [1324,668 45x28]). In the wizard the safe answer is the default; in the dialog the emphasised button is the opposite one.

### 3. "Save from clipboard" says "Nothing to save. Copy some text first." with text on the clipboard — could not test here / possibly major
Steps: `clip "Kind regards, Sam Carter — 020 7946 0123"` > Panel "+ New" > "Save from clipboard". Repeated once after a second `clip`.
Saw: toast "Nothing to save. Copy some text first." (`09-after-save-clip.png`, a11y `label "Nothing to save. Copy some text first." [1093,760 296x40]`). `clipget` printed the text, and Ctrl+V into "New item" inserted it (`10-quick-add.png`). Known limit of this build per the brief; flagged because paste into the field did see the clipboard. The empty list's main button is also "Save from clipboard" ("This list is empty / Copy something, then save it here."), so on a machine where it fails the first thing a new user tries fails.

### 4. Clicking a card with the Panel unpinned gives no confirmation — minor (could not fully verify)
Steps: `start fresh` > Snippets tab > click the card.
Saw: the Panel closed; `windows` listed nothing; no toast was visible anywhere. With the pin on, the same click shows "Pasted into Mail" (`16-paste-feedback.png`, `label "Pasted into Mail" [848,760 220x40]`). On Windows the pasted text itself is the confirmation, which I cannot see here.

### 5. Tutorial says right-click lets you "tag it"; the menu has no tag entry — major for the tagging task
Steps: `start fresh` > right-click any card.
Saw, card text: "Right-click a card, or press the Menu key, to edit it, pin it to the strip above the list, move it, tag it or delete it." Menu items (a11y, 15 of them): Use, Copy, Paste as…, Edit…, Duplicate, Move to list…, Colour, Sensitive, Pin, Add to paste stack, Move up, Move down, Group…, Move to Trash. No tag item. Evidence: `21-card-menu.png`.
Tagging needs: Edit > "More options" > scroll (the "New tag" field opens cut off by the footer: `entry "New tag" [1145,1016 516x28]` against `push button "Move to Trash" [1145,1039 131x28]`, `25-editor-more.png`) > type > Enter > Save. Welcome step 5 says "Manage tags in the Main window", which is not where you add one to a snippet either.

### 6. "More options" from the Panel's quick box forgets the chosen kind — major
Steps: Panel > "New item" > choose "Template" > type "Dear {name}, thank you for your order." > "More options".
Saw: "New item" window with Kind "Text" selected (a11y `radio button "Text" … {checkable,checked}`, `radio button "Template" … {checkable}`); the text was carried over, the kind was not. Evidence: `30-template-quick.png` (Template selected), `32-template-editor.png` (Text selected).
Also: the quick box stays open in the Panel behind the editor with the same draft; after saving in the editor the Panel still showed "Dear {name}, thank you for your order." with an "Add" button (`37-template-saved.png`), an easy way to make a duplicate.

### 7. The full editor opens scrolled to the bottom with "More options" expanded — minor
Steps: edit an item, expand "More options", scroll down, Save; then Panel > New item > "More options".
Saw: the new editor opens at its previous scroll position; first visible control is "List", focus is in "Title"; the Content box is off-screen above (a11y first entries: `combo box "List" [1145,414 …]`, `entry "Title" … {focused} [1145,526 …]`). Evidence: `31-neweditor-scrolled.png`.

### 8. Save with a template error looks like nothing happened — major
Steps: full editor, Kind "Template", text containing `{name}`, scroll down to read the placeholder list, click "Save".
Saw: window stays, no toast, nothing changes in view (`35-save-name.png`). The message is above, out of view, under the text box: "This template can’t be read: unknown placeholder `{name}`. Placeholders are {uuid}, {date}, {time}, {datetime:FORMAT}, … To write a literal brace, double it: `{{` or `}}`." (`36-save-error.png`). The message itself is readable: text srgb(169,29,36) on srgb(245,243,241), contrast 6.6:1. It lists 18 placeholder codes and does not say which one I probably wanted ("{field:Name} asks for a value").

### 9. The Panel's quick box saves a template the editor rejects — major
Steps: Panel > "New item" > "Template" > type "Dear {name}, thank you for your order." > "Add".
Saw: "Saved to Signatures"; the card has the template icon (`38-quickadd-name.png`). Clicking it: "This template can’t be read. Open it to fix it." (`39-use-name.png`). The same text is refused by the full editor (issue 8). The quick box gives no hint about fields at all; its placeholder stays "Add an item... (Enter to save)".

### 10. Help text shows raw backticks — polish
Steps: full editor > Kind "Template" > scroll to below the placeholder list.
Saw: "In a choice, put `*` before the option to start on", "In the text, write `{{` `}}` for a literal brace. Inside a placeholder, write `\|` `\{` `\}`", "for example `{clipboard|upper}` `." with the backtick characters printed, the last one orphaned on its own line. Same in the error message of issue 8. Evidence: `34-placeholders-backticks.png`. For an office worker this whole block ("slug, urlencode, json", "{uuid}", "{datetime:FORMAT}", "{calc:Qty*Price|2}") reads as programmer text; the one plain-language need, "ask me for a name", is item 11.

### 11. A draft in the quick box is thrown away without a word when you click another list tab — minor
Steps: Panel > "New item" > Ctrl+V the text > click the "Snippets" tab.
Saw: the box closed, the text was gone, nothing was added to either list (a11y after: no `entry`, 5 items in Getting started, "This list is empty" in Snippets). I did this by accident with a mis-click. Evidence: `10-quick-add.png` before; a11y dump after.

### 12. Untitled snippets show the same sentence twice; long titles and the board name are cut — minor
Steps: save a one-line snippet without a title; look at its card.
Saw: `label "Kind regards, Sam Carter — 020 7946 0123" [1159,464 230x20]` and the same text again at `[1159,492 128x16]`; on screen "Kind regards, Sam Carter — 020 794…" over "Kind regards, Sam Ca…" (`11-added.png`). The second line is only 128 px wide whenever the card is selected or hovered because the three buttons take the rest. The board button shows "My sni…": `push button "Board: My snippets" [1089,388 96x32]` with `label "My snippets" [1097,388 60x32]` (`02-panel-first.png`).

### 13. New list is created unnamed — minor
Steps: Panel > "+" (Add list).
Saw: a tab "New list" and toast "List added"; no name box. The Main window sidebar still listed "New list" in the a11y tree after I renamed it to "Signatures" until it was reopened (stale tree, see 16). Rename is by double-click or right-click > "Edit list…"; the hint "Right-click or press Menu for list actions" exists only as an accessibility description. Evidence: `18-addlist.png`, `19-list-menu.png`, `20-edit-list.png`. The list's right-click menu also offers a greyed "Copy as CSS variables", meaningless to me.

### 14. "Fill in template" opens far from the Panel — minor
Steps: click a `{field:Name}` template card in the Panel (Panel at x=800,y=360).
Saw: `id=… x=180 y=2 w=440 h=356 title="Fill in template"`, i.e. top-left of the screen, about 620 px left and 360 px above the Panel. The window is reported 356 px high but only about 237 px are painted until the first keystroke, after which `windows` reports h=237 (`41-fill-dialog.png`). Position may be a window-manager effect here; not verified for Windows.

### 15. Welcome window: taller than its content and than the screen — polish (not verified for Windows)
Steps: `start fresh --wipe`; and `start fresh --wipe --screen 1366x768`.
Saw: 1920x1200: `x=2 y=40 w=560 h=1175` (bottom edge at 1215 > 1200); content ends at row 561, then about 580 px of blank before "Skip"/"Next" at y≈1163 (`01-welcome.png`). 1366x768: `h=743` at y=40 (bottom 783 > 768), "Next" at screen y≈731–759, 9 px above the edge. At first run the Panel, not the Welcome window, is the active window.

### 16. Closed windows stay in the accessibility tree — minor (a11y; not verified with a real screen reader)
Steps: finish the wizard; open and close "Edit list"; run `a11y`.
Saw: `frame "Welcome to Snipdeck" [0,0 560x1175] {active,focusable,focused}` (reset to "Step 1 of 5") still listed after "Get started" when `windows` shows only the Panel; `frame "Edit list" [1128,360 460x358] {active}` with `entry "List name" … {focused}` long after it was saved and closed; `a11y-focus` then reports that hidden "List name" field as focused while I am typing in the Edit item window. The toggles in the wizard ("Start with Windows", "Keep running in the tray…") and "Sensitive" in the quick box have no `focusable` state in the tree.

### 17. Stray outlined bars over the last card in the Panel — polish
Steps: `start sample`; look at the bottom of the list.
Saw: two thin outlined horizontal bars across the "Design spec" card, at about y 766–769 and 772–775, x 814–1106, cutting through its icon (`46-sample-glitch.png`, 3x enlargement; also visible under item 3 in `10-quick-add.png`). If it is meant as a "more below" hint, it reads as a drawing fault.

### 18. Small wording mismatches — polish
- The quick box button reads "Add", its accessible name is "Add item", its tooltip "Create (Enter)" (`38-quickadd-name.png`).
- Welcome step 5: "choose New item in the Panel menu"; the Panel has "+ New" and a "+ New item" link.
- After a restart the Panel opens on "Getting started", not the list I last used.

## 3. What worked well
- The one-sentence purpose and the five plain panels on the first Welcome page.
- Tutorial cards that are themselves snippets ("Click me to paste").
- "+ New" menu order: "Save from clipboard", "New item", "New list".
- Toasts in plain words with Undo/Edit: "Saved to Snippets", "Moved 1 item to Signatures", "Pasted into Mail".
- Footer "Pastes into Mail".
- Search: instant, highlights the match, counts "1 match in all boards", shows board · list, and finds tag names typed plainly.
- Double-click a list tab to edit it; the Edit list dialog.
- "Fill in template": required marker, live preview, clear "Paste".
- The Main window layout (lists, tags with counts, details pane) was readable at a glance.
