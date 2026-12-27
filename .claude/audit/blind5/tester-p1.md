# P1 (keyboard-only, sighted, RSI) - Snipdeck blind test

Session 21:52-22:27 UTC (time box cut to 22:50 by the coordinator). No mouse command was used at any point
(`drive focus <id>` was used as an Alt+Tab stand-in). About 150 shell calls. Runs: `start fresh --wipe`, `start sample` (x5,
three of them because a second Escape closed the Panel and the whole app), `start fresh`.
Evidence crops: /opt/blind/reports/p1/. Measurements were taken from full screenshots under /opt/blind/run/1/shots/.

## 1. Tasks

| # | Task | Result | Notes |
|---|------|--------|-------|
| 1 | First run by keyboard | Success | 5 steps, all controls reachable. Shortcuts taught on step 2 (recorder + Test), step 5 ("Press Ctrl+N in the Main window"), Help > Shortcuts (searchable, also Ctrl+/ and Panel More menu), menu rows show keys. No tour is offered after "Get started"; "See the tips" on step 5 and "Welcome tour" in Ctrl+K exist. Shortcuts I tried all worked as named: Ctrl+N, Ctrl+K, Ctrl+F, Ctrl+E, F2, Ctrl+P, Del, Ctrl+Z, Ctrl+Tab, Ctrl+S (Colours), Ctrl+comma, Ctrl+/, Alt+N, Menu. Global ones not testable here. |
| 2 | Save snippets, paste | Success | Enter saves one line; after Shift+Enter the box says "Enter adds a line. Ctrl+Enter saves."; Kind by arrows, Enter on the radio saves. Enter on focused Cancel cancels (issue 9). Toasts 'Pasted “git status --short” into Mail', 'Pasted “Line one” into Mail' (Alt+7). |
| 3 | Long list, edit near end, delete 4th | Success | 13 items; End, Up, Ctrl+E, Ctrl+Enter: list stays at the end, edited row still selected, focus on Item list. Home+Down x3+Delete removed card 4 ("Try a template"), selection moved to the next card, toast "Moved 1 item to the Trash", Ctrl+Z restored and reselected it. |
| 4 | Menus | Partial | See issues 2, 3, 12. |
| 5 | Paste stack | Partial | Found through the Panel hint "open an item’s menu and choose Add to paste stack". All steps done by keyboard, but only with Keep Panel open and with focus losses (issues 4, 5, 6). |
| 6 | Styled text | Success | Symbols tab > kind "Styles" (reached with End on the kinds row, scrolls into view). Text survives leaving the tab. "Format: underline / strike" found at the end of the list. Used "Format: bold": toast "Pasted into Mail". Issue 10. |
| 7 | Colours | Partial | Typing does not replace (issue 1). Ctrl+S: "Saved to Colours". Nothing is called "palette"; a list "Colours" plays that role; "Export as text" gave no feedback (issue 11). |
| 8 | Panel tabs by Tab/arrows | Success | Tab reaches the selected tab; Left/Right/Home/End move through list tabs and wrap through Colours and Symbols. Kind rows (Symbols kinds, new-item Kind, Picker style) are arrow groups. Issues 7, 8. |
| 9 | Main window, boards | Partial | Boards: create, rename, delete, find in Trash, restore all done by keyboard (issues 4, 13, 14). All lists chooser: chosen tab "Code" came into view ([198,424 46x32], left of the scroll buttons). No pane-jump key (issue 6b). |
| 10 | Settings | Partial | Date format, search, jump, backups all reachable. Focus lost after delete/cancel (issue 4), Escape inconsistency (issue 15). Real restore of lost data not exercised (preview said "Nothing new to import"). |
| 11 | 31,734-character text | Success | Paste, Shift+arrows selection, undo/redo, save all fine; about 0.3 s per key including driver overhead, so not a clean latency figure. Details pane says "Only the start is shown." with "Show all" / "Open in viewer"; viewer scrolls with PageDown/End/Ctrl+Home. Issue 16. |

Learnability: everything except "palette" and "paste stack back/restart" was findable from the UI itself; Ctrl+K was the rescue each time.

## 2. Issues

1. **Colour field: typing appends instead of replacing** - major.
   Steps: `start sample`; focus Panel; Ctrl+Tab until Colours (focus lands in entry "Colour" [108,504 248x28]); type `#ff8800`.
   Saw: field shows "#ff8800#2870d4", label stays "near royalblue". Caret is at the start, old value not selected. Ctrl+A first works (Hue 215 -> 32 degrees after Enter).
   Evidence: 50-51.png.

2. **Escape from Panel menus does not return focus to the button that opened them** - major.
   Steps: `start sample`; focus Panel; Tab x7 to "More" [294,388 32x32]; Enter; Escape. a11y-focus: `list box "Item list" [44,532 320x276] {focusable,focused}`. Same for "Board: Work" menu (Enter, Escape -> Item list) and after cancelling the "New list" dialog opened from "All lists".
   Consequence: one more Escape (meant to "go back") closes the Panel, and in this build the whole app quit with the Main window open (happened three times; quitting itself is a known limit).

3. **Two submenu models; in the overflow menu Escape is not one level** - minor.
   Steps: as 2, open More, Down x8 to "Window", Right: rows expand inline, focus stays on "Window" [73,707 249x28]; Down -> "Dock to the left edge"; Escape closes the whole menu (a11y: 0 rows left). In the item context menu (Menu key) "Paste as…" + Right replaces the menu, focus goes to "Plain text", and Escape/Left return to "Paste as…".
   Evidence: 41-submenu.png, 42-ctx.png.

4. **Focus is lost after several actions ("no focused element exposed"); arrows do nothing, Tab restarts from the top** - major.
   a) `start sample`, three items in the paste stack, Tab to "Clear", Enter: stack bar gone, no toast, a11y-focus "no focused element exposed"; Down does nothing; Tab -> "Board: Work".
   b) `start fresh`, Ctrl+comma, Jump to "Backups and your data", "Delete the backup of 2026-12-12", Enter ("Press again to delete the backup of 2026-12-12 for good"), Enter: focus lost; next Tab = "Search settings"; 11 Shift+Tabs to return.
   c) Same place, "Restore…", then Cancel in the preview: focus lost, and Escape then does not close Settings.
   d) Manage boards: on open, after "Edit board" closes, and after deleting a board.
   Not verified: whether a ring is drawn anywhere in these states (judged from a11y and key behaviour only).

5. **Paste stack is awkward without the global keys** - major for in-app keyboard use.
   Steps: `start sample`, add 3 items (Menu, Up x4 = "Add to paste stack", Enter). Bar: "1 of 3 · next: Thanks, received · into Mail / Ctrl+Shift+U pastes next". "Paste next" + Enter pastes and closes the Panel unless "Keep Panel open" is on. Ctrl+K has only "Paste next item"; there is no command for previous, start over or clear, and the buttons say "no shortcut: Settings > Shortcuts". The template item opened "Fill in template" at [0,844 440x356], the bottom-left corner of the screen, far from both windows. After Restart focus stays on the now disabled "Restart: You are at the first item".
   Evidence: 45-stack.png, 48-cleared.png. Not verified: what "Back" pasted (it says "Paste the previous item again"; counter went 3 -> 2).

6. **Tab order problems** - minor each.
   a) Wizard: focus starts on Next, then Skip, then the page content, then Back; visual order is content, Skip, Back, Next.
   b) Main window: no key to jump between sidebar, list and details (F6 and Shift+F6 do nothing; Help search "focus" = "No shortcut matches"); from the Item list it took more than 14 Shift+Tabs to reach the sidebar lists.
   c) Panel: "New item in <list>" [52,776 304x28] is never a Tab stop (Ctrl+N covers it). "Clear search" in Settings and "Clear the shortcut" in the recorder likewise (Delete is documented for the latter).
   d) Stack bar: "Clear" comes before "Paste next".

7. **Invisible Tab stops** - minor.
   Steps: `start sample`, Panel, Symbols tab, Tab from "Dismiss this hint": a11y-focus `list box "Symbols" [204,652 0x0] {focusable,focused}`; Colours tab has `list box "Colours" [204,652 0x0]` and one stop reporting "no focused element exposed" between combo "Values as" and entry "HEX". Main window has one between Item list and "Sort by".
   Evidence: 34-invisible-stop.png (saved, not inspected for a ring).

8. **Focus ring on the wizard's Yes/No group is only a top line** - minor.
   Steps: `start fresh --wipe`, Tab, Tab (radio "No" [958,813 244x24] focused).
   Measured (shot w3, column x=830): ring colour (40,112,212) at y=807-808 only; nothing left, right or below the group (group border at y=811 and y=838). Buttons get a full ring: 2 px, (40,112,212), 2 px gap, 4.35:1 against (245,243,241).
   Evidence: 03-radio-focus.png, 03b-radio-ring-zoom.png.

9. **Cancel in the Panel's new-item box discards a multi-line draft without a word** - minor.
   Steps: `start fresh`, Panel, Ctrl+N, type three lines with Shift+Enter, Tab to Cancel, Enter. Box closes, no toast; Ctrl+N again shows the empty placeholder. The placeholder itself is cut: "Add an item... (Enter to save, Shift+Enter for a ..." in a 296 px entry.
   Evidence: 16-17.png, 18-19.png.

10. **"Format:" style rows all preview as the same plain text** - minor.
    Steps: `start sample`, Panel, Symbols > Styles, type "Thank you all", list End. Rows "Format: bold / italic / bold italic / underline / strike" each show plain "Thank you all", as does the large preview; toast is "Pasted into Mail" with no hint of what was sent.
    Evidence: 36-37.png. Not verified: what actually reaches the target app.

11. **No "palette" by that name; "Export as text" gives no feedback** - minor / could not test.
    Steps: `start sample`, save a colour (Ctrl+S), Ctrl+K "palette" = no command. Go to list "Colours", sidebar, Menu key, "Export as text", Enter: no toast, no dialog; clipboard not readable here. The Colours tab hint "Click makes a swatch current · Shift+click copies it" names the mouse only.
    Evidence: 54-colours-list.png, 55-list-menu.png.

12. **Main-window menus mark the focused row far more weakly than Panel menus** - minor.
    Sidebar list menu, row "Edit list…": fill (235,233,231) on menu (251,250,247) = about 1.16:1, no ring (shot c6, row y=570). Panel menus draw the 2 px blue ring (40-more-menu.png).
    Evidence: 55-list-menu.png.

13. **Default board's Delete gives its reason only where the keyboard cannot go** - minor.
    Manage boards: `push button "Delete board Default" desc="Snipdeck always keeps the default board"` is skipped by Tab, so the explanation is never shown. With one board the text is "The only board can’t be deleted".

14. **Board delete: no question, Undo in the toast not reachable, wording** - minor.
    Deleting the empty board "Clients" is immediate; toast 'Deleted board “Clients”' with Undo is not in the Tab order (Ctrl+Z works). Undo and Trash > Restore both say "Restored 1 item" for a board. The Manage boards window is [1499,20 420x1175] for two rows. Not verified: whether a board with items asks first.

15. **Escape is inconsistent between Help and Settings** - minor.
    Help > Shortcuts with a search typed: Escape clears the search, second Escape closes. Settings with "date format" typed: Escape closes Settings at once. "Backed up" toast after "Back up now" is drawn at [829,887], over the Main window, not in Settings [1279,247 640x760].

16. **Long item presentation** - polish.
    Details title is cut mid-word, "...jumps over the lazy dog near the riv", no ellipsis; the list card shows an empty second line. The editor says nothing about length (no count).
    Evidence: 64-long-saved.png.

17. **Help shortcut search matches names only** - polish. "stack" -> "No shortcut matches" although "Paste next" is the paste-stack key and Settings describes it so.

Not testable here: global hotkeys (Ctrl+Shift+Y/Space/U, Ctrl+Alt+C) and their Test buttons, tray, text landing in Mail, Explorer menu, file dialogs (Export library, Choose folder, Import).
Not done for time: board delete with items, a restore that actually brings data back, palette schemes ("Scheme" combo) and "More formats…".

## 3. Worked well
- Whole first run, Settings, boards, backups reachable without a mouse; "?" help opens on Enter and closes on Escape with focus kept.
- Help > Shortcuts: searchable, grouped by window, Ctrl+/ opens it; every in-app shortcut I tried matched.
- Ctrl+K finds nearly everything (Show Panel, Keep Panel open, New board, Go to Trash).
- Edit/delete/undo in a long list keep position and selection; context menu opens on the first row, Home/End/wrap work.
- Two-step "Press again to delete … for good" and the restore preview with focus on Cancel.
- Long text handled without errors; "Only the start is shown." is clear.
