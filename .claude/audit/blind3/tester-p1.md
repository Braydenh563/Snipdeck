# P1 report — first-time office worker, mouse-first, default settings (slot 1)

Build under test: `drive 1 start fresh --wipe`, scale 1, light theme, 1920x1200. About 68 driver shell calls
(each chaining several driver commands), about 45 minutes. All crops are in `/opt/blind/reports/p1/`.
Coordinates below are screen pixels. After the first restart the Panel sat at x=800 (first run: x=179).

One-sentence answer for task 1: "Snipdeck keeps bits of text I use again and again in a small window and
pastes one into the program I am working in when I click it."

## 1. Tasks

| # | Task | Result | Driver actions | Learnable without help? |
|---|------|--------|----------------|-------------------------|
| 1 | First run | Success | 6 clicks (Next x4, one Test, Get started) | Yes |
| 2 | Save copied text | Partial | 5 | "Save from clipboard" was found at once but said the clipboard was empty; New + Ctrl+V worked |
| 3 | Paste into mail, find the Panel again | Partial | 9 | Paste: yes. Confirmation and getting the Panel back: no (default settings) |
| 4 | Search, typo, no match | Partial | 4 | Yes; typo finds nothing |
| 5 | Own list, two snippets, tag | Partial | 10 | List and items yes; tag is saved but not shown on the card |
| 6 | Template with a blank | Success (one unexplained miss) | 7 | Yes, thanks to the hint line |
| 7 | Delete and get back | Success | 5 | Yes |
| 8 | Help / tips | Partial | 6 | Tips good; "User guide" did not open; one tip contradicts set-up |

Details:

1. **First run.** A 5-step "Welcome to Snipdeck" window ("Step 1 of 5" ... "Get started") beside the small
   Panel. Clear and short. Hesitation at step 2 ("Your shortcuts"): I pressed "Test", it said "Press the
   shortcut now", and I had no idea whether I was supposed to wait; Next still worked. Step 5 says "choose
   New item in the Panel menu" but the Panel has a "+ New" button, not a menu entry I could see.
2. **Save copied text.** `clip "Kind regards, Anna Berg - Accounts, ext. 4412"`, then the arrow beside
   "+ New" > "Save from clipboard": toast "Nothing to save. Copy some text first." (expected limit of this
   build). But "+ New", then Ctrl+V in the Content box pasted the same text, so the two routes disagree
   (issue 3). Save gave "Saved to Getting started". The new card went in at position 2, under the selected
   card, not top or bottom: I had to look for it.
3. **Paste.** Unpinned (default): one click on the card and the Panel is gone; `windows` printed nothing and
   the screenshot was all black (0 non-background pixels). Nothing told me the paste happened, and nothing
   on screen offered a way back (no hotkey or tray here, so I had to restart). With "Keep Panel open" on,
   a toast reads "Pasted “Kind regards, Anna Berg - Accou…” into Mail" for about 3 s, and the footer always
   says "Pastes into Mail". Later I found the way back: Main window toolbar icon "Show Panel (Ctrl+Shift+Y)".
4. **Search.** Magnifier, "regards": "1 match in all boards", the word highlighted, list name under the
   card. "regrads": "Nothing matches “regrads”." / "Searched every board and list." "zebra": same, with a
   big "Create “zebra”" button and footer "Enter creates “zebra” in Getting started".
5. **List and tag.** "+" at the end of the tab row > "New list" window, typed "Customer replies", Save:
   "List saved". Empty list offers "New item"; this opens an inline box (not the window "+ New" opens).
   Two items added. Right-click > "Tags…" > "New tag…" opens the full "Edit item" window with the cursor in
   "New tag"; I typed "billing" and clicked Save without "Add": the tag was kept (good). On the card,
   nothing shows it. It is visible only in the Main window (sidebar "billing 1", Details "Tags billing")
   and in search results ("tag: billing"). After a restart the tag was still there.
6. **Template.** Main window "New item" > "Template" shows "Use {field:Name} for a blank to fill in each
   time." Typed "Hello {field:Name}, thank you for getting in touch." Using it opens "Fill in template"
   with a "Name Required" box and a live preview "Hello Maria, thank you for getting in touch." Paste works.
7. **Delete / restore.** Right-click > "Move to Trash": toast "Moved 1 item to the Trash  Undo". I let it
   pass, opened Trash in the sidebar (count 1), clicked the item, clicked the arrow icon: "Restored 1 item",
   list count back to 3.
8. **Help.** Main window "Help" menu: User guide, Keyboard shortcuts, Tips, Troubleshoot…, About Snipdeck,
   Recent messages, Hide Panel. Tips has 11 short cards with pictures and "Try it". No tip covers tags or
   "where did the Panel go". "User guide" gave "Couldn't open the link".

## 2. Issues

### 1. With default settings a paste gives no confirmation, and the Panel vanishes with no visible way back — major
- Steps: `drive 1 start fresh --wipe`; Next x4, Get started; "+ New", type text, Save; click the new card.
- Saw: Panel hidden at once. `drive 1 windows` printed no window; full-screen shot had 0 pixels different
  from the background. No toast anywhere. With the Main window open the same paste leaves the Main window
  showing no "Pasted" message either (a11y had no label containing "Pasted"; crop
  `39-main-toolbar-panel-hidden.png`). The "Pasted … into Mail" toast exists only inside the Panel and is
  only seen when "Keep Panel open" is on (`11-paste-toast.png`, label at [812,788 296x48]).
- The welcome names the shortcut once (step 2) and never says "the Panel hides after a paste; press
  Ctrl+Shift+Y to bring it back".
- Could not verify: the tray icon and the global hotkey (not in this build); whether Windows shows the text
  landing in the mail, which would itself be the confirmation.

### 2. First click on a card sometimes does not paste (pinned Panel) — major if it reproduces on Windows
- Steps: `start fresh` with the items above; turn on "Keep Panel open"; open and close another Snipdeck
  window (editor Save, or click the Main window), then click a card once.
- Saw, three times: the card showed its tooltip, no "Pasted" toast (a11y checked 0.4 s and about 1 s after
  the click), and the Main window Details still said "Used: Never" for that item. The second click on the
  same card gave "Pasted “Thank you for your message. We…” into Mail" (`37-pinned-click.png`,
  `38-pinned-click2.png`).
- Could not verify: whether this is the Linux window manager eating the click that activates the window.
  It also happened once when the Panel was already the active window (right after pressing the pin).
- Related single miss: "Fill in template" opened from the Main window, typed "Maria", clicked "Paste"
  [546,1110 58x28]: dialog closed, no toast, "Used: Never" (`29-after-template-paste.png`). The same steps
  a minute later worked ("Used: 2 times"). Not reproduced.

### 3. "Save from clipboard" says the clipboard is empty while Ctrl+V in the editor pastes it — minor here
- Steps: `start fresh --wipe`; finish welcome; `clip "Kind regards, ..."`; arrow beside "+ New" >
  "Save from clipboard".
- Saw: "Nothing to save. Copy some text first." (`07-after-save-clip.png`). Then "+ New", Ctrl+V: text
  appears (`08-newitem.png`). `clipget` returned the text both times.
- Probably the known limit of this build; reported because the two routes disagree inside one app. The
  empty-list screen also says "Copy something, then save it here.", which leads straight into this.

### 4. A tag is not shown on the item's card — major for task 5
- Steps: as task 5; then move the pointer off the card.
- Saw: card "Your invoice is attached. Payment is …" with an empty second line in the Panel
  (`23-tag-not-visible.png`) and in the Main list (`24-main.png`). The a11y line does carry it:
  `list item "Your invoice is attached. Payment is due within 30 days." desc="Text, tags: billing"`.
  Visible only in Details ("Tags  billing", label at [758,248 327x16], `25-main-tag.png`), the sidebar, and
  search results ("tag: billing", `43-search-billing.png`).
- Not checked: a view setting that might turn tag chips on.

### 5. Panel list tabs: with three lists only one tab fits, and the strip can show the wrong list name — major
- Steps: `start fresh --wipe`; welcome; "+" (Add list), name "Customer replies", Save.
- Saw: tab list is [876,424 240x32]; "Scroll left", "Scroll right" and "All lists" (24 px each) take the
  right part, leaving about 125 px. Only "Customer replies" is visible (`17-list-created.png`). After a
  restart the strip shows "Getting started" and a clipped "Sr" (`44-tabs-after-restart.png`); a11y puts
  tab "Snippets" at [983,424 68x32], overlapping "Scroll left" [1004,428 24x24] and "Scroll right"
  [1032,428 24x24]. Earlier a11y put "Snippets" at [813,424 68x32], on top of "Symbols" [808,424 32x32].
- Wrong name: with "Customer replies" showing, "All lists" > "Getting started". The cards change to Getting
  started, but the strip still reads "Customer replies" with no underline, and the a11y tree has no
  "Getting started" tab (`42-getting-started-hover.png`).

### 6. A typo finds nothing, and the main action offered is to create a junk item — minor
- Steps: Panel magnifier, type "regrads" (item contains "regards").
- Saw: "No matches in all boards", "Nothing matches “regrads”." (`13-search-typo.png`). No near match, no
  "did you mean". The primary button is "Create “zebra”" and "Enter creates “zebra” in Getting started"
  (`14-search-none.png`), so Enter after a mistyped search adds an item. Not pressed; result not verified.

### 7. Tips picture shows a different Panel shortcut from the one set up — minor
- Steps: Main window > Help > Tips, first card "Open the Panel from anywhere".
- Saw: the picture shows keys "Ctrl" "Alt" "V" (`35-help-tips.png`); welcome step 2 and the toolbar say
  Ctrl+Shift+Y (`02-welcome2.png`, button "Show Panel (Ctrl+Shift+Y)").

### 8. Inline "New item" box in the Panel has clipped labels — minor
- Steps: Panel, empty list > "New item".
- Saw: kind buttons read "T…", "…", "Templ…", "C…" and the switch label reads "Sensit"
  (`18-inline-composer.png`). a11y: radio "Text" 42 px, "Link" 40 px, "Template" 71 px, "Code" 47 px wide;
  label "Sensitive" [1083,736 53x24] ends at x=1136, 16 px past the Panel edge (x=1120). The Main window
  version of the same box is fine (`26-main-newitem.png`).

### 9. Board name is cut to "Def…" in the Panel header — polish
- Any Panel crop, e.g. `06-panel-first.png`. Button "Board: Default" is [187,388 76x32]; its label gets 40 px.

### 10. Getting-started cards cannot be read in the Panel without hovering; the tooltip hides the next card — minor
- Saw: "This text was pasted …" (label 128 px wide while hovered, 230 px otherwise), "Help > Tips has short
  cards with a pictur…" (`06-panel-first.png`). Hovering shows the full text in a black tooltip that
  covers the whole next card (`37-pinned-click.png`: card 2 hidden; `42-getting-started-hover.png`: card 4
  hidden). Tooltips also appear when the title is not cut at all (`25-main-tag.png`).

### 11. Two ways to add an item behave differently — minor
- "+ New" in the Panel header opens a separate "New item" window (560x490) with Kind/List/More options;
  "New item" in an empty list and "+ New item" under the cards open an inline box; "New item" in the Main
  window is inline too. Welcome step 5 calls it "New item in the Panel menu".

### 12. "Fill in template" opens far from where I clicked, and the toast shows the raw template — minor
- Steps: click a template card (Panel at x=800,y=360 or the Main "Use" button at [601,284]).
- Saw: window at [180,794 440x356], bottom edge at y=1150 of 1200, about 500 px below and left of the
  click. Toast afterwards: "Pasted “Hello {field:Name}, thank you f…” into Mail", not the filled-in text
  (`30-template-paste-panel.png`).
- After a template paste `clipget` returned "Error: target STRING not available": what I had copied before
  was gone. Could not verify whether Windows keeps the user's clipboard.

### 13. Trash: details pane says nothing is selected while the footer says "1 selected"; Restore is an unlabelled icon — polish
- Steps: Main > Trash > click the item.
- Saw: Details "Select an item to see its details." with footer "1 selected" (`33-trash-selected.png`).
  Restore is an icon-only button [633,132 32x32] that looks like the toolbar Undo arrow, and shows only on
  hover/selection (`32-trash.png` has no visible restore control). "Restored 1 item" does not say where to.

### 14. "User guide" does nothing useful here — could not test
- Steps: Main > Help > "User guide".
- Saw: "Couldn't open the link" (`36-userguide-fail.png`), shown in the Help window [1312,604 194x40]
  although I clicked in the Main window. No address to copy. Probably needs a browser this build lacks.

### 15. Smaller observations — polish
- Troubleshoot opens with "2 checks need a look." on untouched defaults: "Shortcuts: Warning — Not set:
  Quick capture." (the welcome itself leaves it "Not set"). The tray warning is this build.
- Sidebar "Recent 0" after several pastes: it means copied text, not recently used items.
- a11y: the welcome sentence "Snipdeck keeps the text you paste again and again, one shortcut away. The
  basics:" is not in the tree; "Content" entry and "List" combo expose no value; switches on welcome step 4
  are not marked focusable; disabled entries ("Paste stack (mark items)", Trash "New item") carry no
  disabled state; an old "Pasted …" toast label stayed in the tree minutes after it left the screen.
- Card number on a hovered card: (118,115,112) on (235,233,231) = 3.89:1 (`06-panel-first.png`).
- Panel "…" menu writes one shortcut in the label ("Undo restore (Ctrl+Z)") and the others as key badges
  (`40-panel-more-menu.png`).

## 3. Worked well
- Welcome is five short pages with Back/Skip; clipboard history is off by default and explained.
- Template hint "Use {field:Name} for a blank to fill in each time." and the live preview in the fill dialog.
- Typing a tag and pressing Save without "Add" still keeps the tag.
- Trash with Undo toast, sidebar count, "Deleted items stay here for 30 days before they are removed."
- Search: instant, highlights the word, says "in all boards", shows board and list under each hit.
- Toasts for save/list/trash/restore are plain ("Saved to Customer replies" with Undo and Edit).
- Text contrast measured 5.1:1 to 6.4:1 for secondary text and links on the light theme.
- Tips: 11 short cards, each with a picture and "Try it".
- Data, list and tag survived a restart.
