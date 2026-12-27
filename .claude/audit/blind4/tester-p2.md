# P2 - keyboard-only, sighted (RSI) - Snipdeck blind test

Build: Windows app on Linux test driver, slot 2, scale 1, light theme, 1920x1200.
Runs: `drive 2 start fresh --wipe` (task 1-2), then `drive 2 start sample` (twice; the app quit once, see issue 9).
Mouse used once only: one `click 159 732` on a "?" help button to compare with the keyboard (issue 1).
About 60 shell calls / roughly 330 single driver commands, 75 minutes. Crops are in `reports/p2/`.

Focus ring measured everywhere it appears: 2 px, #2870d4. Contrast 4.62:1 on the list surface #fbfaf7,
4.35:1 on the window background #f5f3f1, 3.98:1 against the selected-row grey #ebe9e7 (crops 09, 11, 27, 33).
Thick enough and above 3:1 in every place I measured.

## 1. Task results

| # | Task | Result | Notes |
|---|------|--------|-------|
| 1 | First run by keyboard | success | 5 steps, Enter on "Next" each time. Hesitated: Escape goes a step back; "?" buttons do nothing. Learnable without help. |
| 2 | Panel: save snippet, multi-line, code; paste by Enter and number | success | ctrl+n, shift+Enter = newline, arrows on Kind, Enter. alt+2 pasted item 2. All guessable (button desc "Add (Enter)", "Alt+1" labels). After a paste the Panel hides; I got it back through ctrl+k "Show Panel". |
| 3 | Search, leave, arrow to end, PageDown/End | success | ctrl+f, Down moves the selection while typing, Escape returns to the list; view follows; Home/End/PgUp/PgDn work. |
| 4 | Edit last item and save | partial | Last item of the sample list is the Sensitive one: save fails with "Couldn’t open the encryption key. Nothing was saved." (probably this build). Item 5 saved fine: focus back in the list, same row, scroll kept, but no ring. |
| 5 | Menus | partial | Panel "More" menu and item menus work with Down/Up/Home/End/letters/Escape. Problems: no row marked on open in the Panel, Right does not open "Window >", focus does not return to the "More" button. Main window toolbar menus (View, Filter, Sort, Board) NOT tested (time). |
| 6 | Main window | partial | shift+Up multi-select, ctrl+a, Delete, ctrl+z, ctrl+y, ctrl+shift+z, command palette all work. Bulk move/tag/pin, sidebar walking, Manage lists/boards NOT tested (time). |
| 7 | Panel tabs | partial | All reachable only with ctrl+Tab and ctrl+Right, which I found by guessing. Invisible Tab stop, lost focus, see issues 4-6. Recent tab is not present in the sample start (only after fresh start); not tested. |
| 8 | Settings | partial | Search, Language combo, Escape close work. Language -> Deutsch and back done. Number field and walking all sections NOT tested (time). |
| 9 | Trash | partial | Delete, restore (Menu > Restore), "Empty Trash" dialog reached via ctrl+k; I pressed Enter on Cancel by my own mistake, so the final emptying was not completed. |

## 2. Issues

### 1. "?" help buttons in the wizard take focus but show nothing (major for me)
Steps: `start fresh --wipe`; Tab, Tab, Return (Next) ... to step 4 "Start-up"; Tab to `push button "Help: Start with Windows" [147,720 24x24]`; press space, then Return.
Saw: nothing changes (07-help-space.png, 05-helptip.png for "Help: Short tips" on step 5). The a11y tree holds a description
"Snipdeck waits in the tray so the shortcuts work after you sign in." that is never drawn on screen.
One mouse click on the button, screenshot 0.6 s later: also nothing (08-help-click.png).
Not verified: whether a pure hover shows a tooltip after a longer delay. If it is hover-only, the text is unreachable by keyboard.

### 2. Escape in the Welcome wizard goes one step back (minor)
Steps: as above to step 5 "Your first item", press Escape. Saw: "Step 4 of 5"; Escape again: "Step 3 of 5" (06-after-esc.png).
Expected Escape to do nothing or act as "Skip". Nothing on screen says so. First step not tried.

### 3. Wizard Tab order starts with "Skip" (polish)
Step 2 order measured with a11y-focus: Next -> Skip [25,1143] -> shortcut fields (y 718..973) -> Back -> Next.
Skip sits at the bottom-left, below the fields, but comes before them. The "x" clear buttons (24x24) are not Tab stops; Delete clears, which the description says ("Press Delete to clear it."), but only the a11y description says it, not the screen.

### 4. Symbols tab has an invisible Tab stop (major)
Steps: `start sample`; focus the Panel; ctrl+Tab until the Symbols tab; Tab from "Add list".
a11y-focus: `list box "Symbols" [204,632 0x0] {focusable,focused,vertical}`. Size 0x0, no ring anywhere (40-invisible-stop.png); Right twice changes nothing (41-after-right.png is identical).
One extra Tab press with no idea where I am.

### 5. Symbol kinds (All / Emoji / Kaomoji / Icons / Characters / Styles) are not Tab stops and have no key hint (major)
Same place. Tab order goes "Search symbols" -> grid -> "Open Main window". The kind tabs `page tab "Emoji" [86,496 49x32]` ... `"Styles" [336,496 52x32]` never get focus.
ctrl+Right switches them (found by trying alt+Right, ctrl+Right, ctrl+PageDown). No text on screen mentions it. "Styles" is drawn cut to "Sty" at the right edge (x 336+52 = 388 > window right edge 364) so I did not even know styled text was there.
Side effect: ctrl+Right in the search box no longer moves the caret by a word.

### 6. Focus is lost after ctrl+Right from a sub-category button (major)
Steps: Symbols tab, focus in "Search symbols", ctrl+Right (Emoji), Tab (focus `push button "Smileys & Emotion" [52,528 32x28]`), ctrl+Right.
Saw: Kaomoji selected, a11y-focus "no focused element exposed", no ring (42-styles.png). Further ctrl+Right, Down: no effect. Tab recovers, but starts again at "Board: Work" (12 more Tabs to get back).

### 7. Panel menus open with no row marked; main window menu marks the first row (minor, inconsistent)
Panel: End, Menu key -> a11y-focus `list box "Item actions" [68,368 225x416]`, no row has focused/selected, no highlight (26-ctxmenu-panel.png). Same for the "More" menu, `list box "Panel menu"` (34-more-menu.png).
Main window: End, Menu -> `list item "Use" ... {focused,selected}` with a grey row (45-main-ctx.png).
The two item menus also differ in content: the Panel one has Rename F2, Colour, Sensitive, "Add to paste stack" and no icons; the main one has icons, Move up/down and lacks those rows.

### 8. Right arrow does not open rows drawn with ">" in the Panel "More" menu (minor)
Steps: Panel, Tab to "More" [294,388 32x32], Return, w (row "Window"), Right.
Saw: nothing; Down then moves to "Help" in the same menu (35-submenu.png). Return expands "Window" in place and the chevron turns down (36-submenu-enter.png: "Dock to the left edge", "Move panel (arrow keys)"). Left does not collapse it.
A ">" chevron promises a submenu that Right opens.
Also in this menu: "Undo edit (Ctrl+Z)" has the key in the label while "Commands…" and "Settings…" use key chips.

### 9. Escape from the "More" menu puts focus on the item list, not on the "More" button (major)
Steps: as in 8, then Escape. a11y-focus: `list box "Item list" [44,492 320x316]` (tried twice, two sessions).
A second Escape, meant to "go back once more", then closed the Panel and the whole app ended ("no accessible applications on the bus", no windows) although the Main window was open.
The brief says closing the Panel may quit in this build, so the quit itself is unverified; the wrong focus target is what led me there.

### 10. Toast covers the row I just added (minor)
Steps: `start fresh --wipe`, finish wizard, focus Panel, ctrl+n, type "Kind regards, Dana", Return.
Saw: toast "Saved to Getting started  Undo  Edit  x" about [56,400 296x60] on top of the new row `list item "Kind regards, Dana" [52,398 304x56]` (13-panel-added.png, 14, 16). Gone on a screenshot 8 s later (17).
"Undo" is reachable by Tab, but only after "Open Main window", which is below it on screen.

### 11. Selected list tab is cut off after arrowing to it (minor)
Steps: `start sample`, Panel, focus tab "Email replies", Left x3 (wraps to Code, then Addresses).
Saw: tab `"Addresses" [215,424 78x32]` selected and focused, but "Scroll left" [248,428 24x24] overlaps it: 33 of 78 px visible, text reads "Add", ring has no right edge (37-tab-first.png).
Also: the first two Left presses moved focus to `page tab list "Lists"` with no visible change before wrapping. Symbols and Colours tabs are not reachable with Left/Right or Tab, only ctrl+Tab.

### 12. Colours: typed value is inserted before the old one (minor)
Steps: Panel, ctrl+Tab to Colours (focus `entry "Colour" [108,464 248x28]`), type "#ff8800".
Saw: field "#ff8800#2870d4", swatch still blue, label "near royalblue" (44-colours.png). The old text is not selected on entry.
Same crop: the ring of the focused "HEX" combo [52,748 120x28] is cut by the bottom of the scroll area.

### 13. Settings search only knows the current language; Language row vanishes under you (major)
Steps: `start sample`, ctrl+comma, type "language", Tab x3 to `combo box "Language"`, Return, Down, Down, Return (Deutsch).
Saw: "Keine Einstellung passt" and focus falls to "Hilfe" / "Benutzerhandbuch öffnen (F1)" (53-settings-de.png).
Reverse: search "Sprache", switch to English: "No settings match" (54-settings-back.png).
Someone who lands in a language they cannot read and types "language" finds nothing.

### 14. Left in English with Deutsch selected (minor)
From the a11y tree right after switching: "Nothing to redo", "Undo restore (Ctrl+Z)" (Undo/Redo button descriptions), "near royalblue" (colour name).
Key names stay "Ctrl", "Shift", "Esc" ("Befehle (Ctrl+K)", "Shift+Klick kopiert es"); German keyboards say Strg/Umschalt.
Not checked: menus, Settings sections, editor in German (only the tree of the open windows).

### 15. No ring on the row after the editor closes (polish)
Steps: Panel, item 5 "Design spec", ctrl+e, edit, ctrl+Return. Focus is `list box "Item list"`, row 5 has grey fill and the 2 px left bar but no ring (32-after-edit-ok.png); before the editor it had the ring (24).
Same at Panel start: row 1 selected without ring until the first arrow key (10-panel.png).

### 16. Two blue rings at once in Symbols/Styles (polish)
Styles: focus in `entry "Text to restyle"`, ring around it, and row "Bold" has the same blue ring (43-styles.png). Symbols: search field ring plus blue-bordered first emoji (38-symbols.png).
I could not tell from the picture which one has the keyboard. Colours not measured separately.

### 17. Trash: first Down lands on row 2; kinds shown as Text (minor)
Steps: main window, select 3 rows (End, shift+Up x2), Delete, ctrl+k "trash" Return. No row marked. Down, Menu, Return on "Restore".
Saw: "Restored 1 item"; "Retry helper" (2nd row) went back, "Office" (1st) stayed (49-trash-after-restore.png).
In the Trash the two Code items read `desc="Text"` and show the "T" icon (outside the Trash: `desc="Code, Work · Code"`).

### 18. Small ones
- Error for the failed Sensitive save appears twice: toast in the Panel "Couldn’t open the encryption key. Nothing was saved." (30) and in the editor "Snipdeck couldn’t open the encryption key, so nothing was saved." (31). Cause not verifiable here.
- "Empty the Trash?" dialog: Tab cycle is Cancel -> Empty Trash -> the dialog panel itself (no ring) -> Cancel.
- Panel came back at y=360 after "Show Panel"; it started at y=48.
- Settings "Help" button, Return: no window opened (may need a browser; could not test).

## 3. Worked well
- Focus ring is consistent, 2 px, clearly visible. In the main list focused (ring), selected (blue fill + bar) and hovered (grey) are three different looks (46-multi.png).
- Command palette ctrl+k: found "Show Panel", "Go to Trash", "Empty Trash" at once, shows keys, announces "Show Panel, 1 of 4".
- Menus: Up/Down wrap, Home/End, first letters cycle (c: Copy, Colour).
- Shortcut recorder: Return starts ("Press the new shortcut"), Escape cancels without leaving the wizard.
- Dialogs put focus on the safe button ("Keep editing", "Cancel"); focus returns to the list after dialogs, editor and Settings.
- Undo/redo of a bulk delete with ctrl+z, ctrl+y and ctrl+shift+z; counts update (All items 10 -> 7 -> 10).
- Paste feedback is clear: 'Pasted “git log --oneline -5” into Mail'.

# Session 2 (`drive 2 start sample`, keyboard only, no mouse command used)

About 45 shell calls, 42 minutes. Crops 60-84. Several of my own scripted key runs went into the wrong control
(noted where it matters); those are my errors, not the app's.

## Results per part

| Part | Result | Notes |
|------|--------|-------|
| (a) Sidebar | success | Tab reaches `list box "Navigation"`; Up/Down/Home/End move a ring only (60-sidebar.png: ring on "Recent", "All items" still selected), Return opens the view (window title changes to "Email replies - Work - Snipdeck"). Menu key on a list opens "Edit list…, Move to board…, Export as text, Delete list" with the first row focused; Escape returns to the sidebar. Menu key on "All items": nothing (no menu). |
| (a) Toolbar menus | success with inconsistencies | Board, View, Filter, Sort all open with Return, arrows/Home/End work, Escape returns focus to the button that opened them. See S2-1. No submenu exists in any of them. |
| (b) Bulk move / tag / pin | success | Home, shift+Down, Menu key, "Move to list…" -> popup, Down, Return: Email replies 6->4, Addresses 2->4; ctrl+z restores. "Tags…" -> "New tag…" -> type "urgent", Return: tag urgent=2. ctrl+p: Pinned 3->4, ctrl+z 4->3. See S2-2, S2-3. |
| (c) Manage boards / lists | partial | Reached through ctrl+k "manage". Rename list with Enter works. Reorder works. Focus is lost several times, a board was deleted without a question. See S2-4 to S2-7. |
| (d) Settings | partial | "Jump to a section" works for Appearance and Typing (focus lands on "Reset Appearance" / "Reset Typing"); the other seven entries were NOT verified (my script pressed keys into the wrong controls). Number field cannot be changed by keyboard (S2-9). Switch: not reached in this session (toggles worked with space in the wizard, session 1). Segmented choice: arrows work (Edit board Colour/Icon, quick-add Kind). Walk of every section by Tab NOT done. |
| (e) Empty Trash | success | Down, Delete (Trash 0->1), ctrl+k "empty", Return, dialog focus on "Cancel", Tab, Return: Trash=0, toast "The Trash is empty" (83-emptied.png). Main window switched to the Trash view by itself. ctrl+z afterwards does nothing, as the dialog said. |
| (f) Quick-add box | success | ctrl+n; Tab -> "Title (optional)" -> Kind radios (Right changes Text->Link) -> "Sensitive" (space: pressed) -> More options -> Cancel -> Add (84-quickadd.png). In an empty list the big "New item" button [74,623 260x36] is a Tab stop; in a filled list the bottom "New item in <list>" row was not a Tab stop (session 1), ctrl+n is the only way. |

Main window Tab order (measured): item list -> "Open in viewer" (detail pane) -> "Resize detail pane" slider -> Board -> Collapse sidebar -> Navigation -> Add list -> Manage lists -> New tag -> Manage tags -> Settings -> Help -> "Sidebar width" slider -> Search -> Commands -> View -> Detail pane -> New item -> Filter -> Sort -> list. Undo/Redo are skipped while disabled. Sensible, though the list comes last after the toolbar and the detail pane comes before the sidebar.

## Issues, session 2

### S2-1. Which row is marked when a menu opens differs from menu to menu (minor)
All opened with Return or the Menu key, a11y-focus right after:
- Board menu: `list box "Boards" [418,287 180x209]`, no row marked (63-board-menu.png).
- View menu: `list item "Theme: Light"` = the checked row, second in the list (64-view-menu.png).
- Sort menu: `list item "Manual"` = the checked row. Filter menu: `list item "Text"` = first row after the "Kind" heading (65-filter-menu.png).
- Sidebar list menu: first row "Edit list…". Item menu, one item: first row "Use".
- Item menu with 2 selected: focus on `list item "Use" {focusable,focused}`, which is disabled and has no highlight (66-bulk-menu.png); first Down goes to "Duplicate".
- Panel menus (session 1): no row.
Rows chosen with the keyboard show a grey fill in View/Filter but a blue ring in the Board and item menus (63 vs 64).

### S2-2. A new tag needs two undos with the same name (polish)
Steps: select 2 items, Menu, t, Return, Return on "New tag…", type "urgent", Return.
Undo button reads "Undo tag change (Ctrl+Z)". First ctrl+z: urgent=2 -> urgent=0, tag still in the sidebar, button still "Undo tag change (Ctrl+Z)". Second ctrl+z removes the tag.
The Tags popup stays open after Return (focus `list box "Tags"`), Escape closes it; fine, but "Move to list" closes at once.

### S2-3. Selection is not restored by undo of a move (polish)
After ctrl+z of the move both items are back (Email replies=6) but "2 selected" is gone; the ring sits on row 2 (69-after-undo-move.png).
After undo of tag and pin the selection stays. Also in a list view Tab after "Sort by" lands on the inline "+ New item" row: ring visible, but a11y-focus says "no focused element exposed".

### S2-4. "Delete board" in the Edit board dialog deletes at once, and it is the next Tab stop after the icon row (major)
Steps: ctrl+k "manage" Return (Manage boards); Tab to "Edit board Work", Return; type a new name; Tab (Colour), Right, Tab (Icon), Right, Return (nothing happens: Enter does not save from a radio), Tab, Return.
The Tab landed on `push button "Delete board" [1475,564 125x28]`, before Cancel/Save. Return deleted board "Work" (3 lists, 10 items) with no question; main window title became "All items - Personal - Snipdeck" (75-board-deleted.png).
The window text says "Deleting a board asks what happens to its lists; you can undo it." Nothing was asked. Deleting a list from Manage lists does ask ("Delete list Chores?" with "Also delete its items", focus on Cancel).
The Undo toast appeared in the small Panel window (`push button "Undo" [264,770 48x28]`), not in the window I was in, and was gone on the next screenshot (76).
ctrl+z did bring the board back, but only after issue S2-5. My typed name was lost.

### S2-5. Focus is lost in Manage boards / Manage lists; then Escape and ctrl+z do nothing (major)
a11y-focus "no focused element exposed", frame itself `{active,focusable,focused}`, in these cases:
- right after the window opens (both windows);
- after Return on "Move board Personal up" (the button becomes disabled);
- after the board delete; after ctrl+z; after Escape in the "Delete list Chores?" dialog; after Edit list opened with F2 and saved.
In that state Escape did not close the window and ctrl+z did not undo (Undo stayed "Undo delete (Ctrl+Z)"). After one Tab, ctrl+z worked ("Undo reorder" next) and Escape closed the window; focus then returned to the main item list.
Edit list opened with Return on the button and saved: focus did come back to "Edit list Chores".

### S2-6. Manage windows: every row button is a Tab stop, rows are not arrow keys (minor)
Manage boards: 5 stops per board (Start board, Edit, Move up/down, Clear, Delete), Down does nothing (73-manage-boards.png). Ten boards = 50 Tabs to "Close".
F2 on a row button opens Edit; alt+Up/alt+Down for reorder not tested on a row.
Both windows are 420x1175 px on a 1200 px high screen for 1-2 rows.

### S2-7. Moving a board up also moved the "start board" mark (unverified)
Before: `toggle button "Start board: Work" {pressed}`, "Make Personal the start board". After Return on "Move board Personal up": "Start board: Personal" {pressed}, "Make Work the start board" (74-boards-after-move.png).
I pressed nothing else in between (one Tab, which only moved focus). Could be that the first board is always the start board; nothing on screen says so.

### S2-8. Settings: after a jump the focused "Reset" button is the first thing Enter hits, and it resets without asking (major)
Steps: ctrl+comma, Tab, Return, Down, Return (Appearance). Focus: `push button "Reset Appearance" [1843,247 48x24]`, drawn at the very top edge with its ring cut (78-jump-appearance.png). Search box and "Jump to a section" have scrolled away (they are not fixed), so the next jump needs shift+Tab back through everything above.
Return there reset Appearance at once: Theme went to "Windows" (I had another value before) with no question and no toast that I saw. I did this by accident several times.

### S2-9. Number field cannot be changed from the keyboard (blocker for that setting)
Steps: Settings, jump to Typing, Tab x4 to `spin button "Daily backups to keep" desc="From 1 to 60" [1791,553 100x28] value=7.0 {editable,focusable,focused}`.
ctrl+a then "99999", "0", "-1"; Up, Down, Home, End, PageDown, plus, minus, Right; Return then "12" then Return: value stays 7.0 in the tree and "7" on screen every time (81-num-all.png, 82-num-edit.png). No caret, no error text, no clamp message.
The "-" and "+" inside the field are not Tab stops. Not verified: whether the sample library makes settings read-only (Language did change in session 1).

### S2-10. Small ones
- Settings, Backups and your data: Tab stops are only "Help: Export library", "Help: Import", "Help: Erase library"; no button for Export, Import or Erase took focus and none is in the tree as a push button. Could be disabled in this build; unverified.
- Quick-add: Kind = Link, text "pw123", Sensitive on, Return on the Sensitive switch opened the full "Edit item" window (focus `entry "Link"`) with no message why; Escape closed it with no "Discard?" question.
- Filter stays open while toggling rows with Return or space (good); count updates behind it ("4 items").
- Move-to-list popup offers the current list first ("Email replies"), ringed.
