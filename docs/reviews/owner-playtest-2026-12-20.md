# Owner playtest, 2026-12-20 (Windows laptop)

Owner's notes on `docs/windows-playtest.md`, near-verbatim, by the numbers the page had on 2026-12-20. Status: **ok** (works, no change), **later** (not tested yet), **fixed #N** (merged; not confirmed on Windows until the owner runs the step again). The page was renumbered on 2026-12-22: these notes keep their old numbers, and the step that retests each fix is named on the page (steps 5, 8.1, 8.2, 10, 11, 13, 14, 15, 16, 17, 19, 22, 25, 27, 62 and 64 for these rows; 56 and 57 for Main's height and the + button; 58 and 59 for the Colours list). The old tray tooltip (#19) and F1 (#22) notes are steps 19 and 22 on the page now, as the owner numbered them.

| Item | Owner note | Status |
|---|---|---|
| #3 | Settings and item editor opened from Main covered the smaller Panel (checklist says allowed). | ok |
| #4 | No lists go beyond the window edge; drop-downs aren't transparent. | ok |
| #5 | Click away and Esc work, but Alt+Tab doesn't close a Panel drop-down because Alt+Tab doesn't affect the Panel. | fixed #224 |
| #8.1 | Opened the Panel with Ctrl+Shift+Y, typing did nothing. "should it auto open the search bar if I start typing and I'm focused on the panel and don't have a new note form or other text box up??" | fixed #230 |
| #8.2 | Picker via Ctrl+Shift+Space worked, but "I had to ask you (claude) to figure out what the hotkeys were and didn't even know ctrl shift space existed soo I feel it needs to be made more obvious". | fixed #229 (tray menu and hover text show the shortcuts) |
| #10 | Shift+click copy-only: might have worked once but it just pastes straight in; then regular clicking only copies and doesn't paste; then "notepad.exe cant take text rn?? it was before tho??"; refused VS Code too; after undocking, closing the Panel and reopening with Ctrl+Shift+Y, single click worked in both. | fixed #221 |
| #11 | Worked after the workaround above. | fixed #221 |
| #13 | An Edge password-manager copy (copy button and Ctrl+C) showed in Recent; it should not. | fixed #216 |
| #14 | Styles: no rows show boxes; no button to undo/reset changes to the whole text or the highlighted selection; formatting options at the bottom of the list show no difference; "I cant copy and paste into the find and replace text boxes and it just pastes into whatever program I have open behind the panel". | fixed #225 (find/replace paste: fixed #230) |
| #15 | Fancy text pastes fine, but the formatting options make no difference. | fixed #225 |
| #16 | Icons: clicking an icon copies instead of pasting at once, and Ctrl+V pastes a picture; when scrolling, hover tooltips get in the way of the options below. | fixed #240 |
| #17 | Colours: Ctrl+I only works after visiting another tab and coming back; after the Panel collapses and reopens (even when clicked to focus) Ctrl+I doesn't work; "no easy way to clear recent colours or saved etc." | fixed #230 (Ctrl+I focus), #244 (clear), #247 (Remove all names the count) |
| #19 | Tray shows a plain "Snipdeck" tooltip. | fixed #229 |
| #22 | F1 opened the user guide in the browser, but only when the Panel was properly focused; tooltips do show. | fixed #230 |
| #23-24 | IME. | later |
| #25 | Hello: "when I have to unlock the app I'm not initially presented with the windows hello button. I have to first put in my password, then windows hello will appear ... I thought it would be one or the other??" | fixed #226 |
| #27 | 225 % text size: "Settings tooltip buttons", then: "also the settings and text in them and stuff sometimes get squished horizontally and sometimes overlap especially at 225% text size. on the panel with the text size, the main window button at the bottom corner gets cut off, the text in the top left enlarges but the buttons stay the same height and are pushed to the top and not the same height." Screenshots: Settings labels wrap word by word (label column too narrow), "?" help button clipped behind segmented controls, a 5-line label runs off the bottom; Panel header icon buttons stay small and top-aligned beside the enlarged title, footer Main-window toggle cut off at the right edge, item row 3 clipped by the "+ New item" bar. Start with Windows not tested yet. | fixed #248 (Start with Windows still untested: step 26) |
| #29-42 | Not tested yet. | later |

## Notes outside the checklist

| Note | Status |
|---|---|
| "The agent that tried to fix the black rectangular box behind the collapsed strip when docked to a screen edge just made the corners square instead of rounded, can you try to put it back to the rounded corners but fix the black box from behind??" (PR #212) | fixed #222 |
| "I pressed ctrl shift space and the picker showed but it changes height based off the amount of contents in it so it is really trippy every time I try to switch the filters under the search bar" | fixed #238 |
| "I used ctrl alt c to quick add text but no notification showed on my actual screen, just the panel which I had collapsed and docked on the side so I had to cheque if it worked or not. also there is no undo button on said notification." | fixed #215 |
| "After unlocking the app for private snippets and to view recent, the panel remained hidden and didn't reshow after unlocking it so I had to physically show it again" | fixed #224 |
| Explorer: "Save file path to snipdeck" seemed to do nothing but had saved, with no visible notification; it saved to the top of My Snippets (last list in Main) while the Panel was on the Colours picker tab. | fixed #215 |
| "having the permanent Colours tab and then saving colours you pick or find to a new list also called Colours which you can also make colour palette lists is a bit confusing learnability wise." / "I feel like colours should be a permanent separate tab or section separate from general lists ... could the user sort by palettes and lists etc?? idk." | fixed #247 ("Saved colours" list name) |
| "I cleared my clipboard on windows through windows v and it cleared my recent but I deleted a single item on them and it still showed on the snipdeck recent. should it stay or should it also be deleted??" | decided: Recent stays (.claude/now.md Decisions) |
| "also the + button at the top of the main window is extended??" (screenshot: the new-item + is wider than tall and shorter than the square view-mode buttons beside it) | fixed #248 |
| "I cant resize the height of the main window??" (screenshot at 225 %: Main window taller than the work area, bottom under the taskbar; sidebar drawn over the list, item titles cut at the left) | fixed #248 (the sidebar drawn over the list was not reproduced and is left as designed) |
| "When saving a file to snipdeck, like through file explorer or uploading it, it isn't obvious that it only saves the file's text contents. like I tried saving an html file and it saved the text instead of the file itself" | fixed #217 |

The hub updates the Status column as fix PRs merge. Rows #23-24 and #29-42 are still untested: run steps 23, 24 and 29 to 42.
