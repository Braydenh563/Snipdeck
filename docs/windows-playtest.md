# Snipdeck Windows play test (about 15 minutes)

Start: double-click `Snipdeck.bat` (or the Start-menu shortcut if you installed it). Keep Notepad open beside it.
The Panel hotkey is **Ctrl+Shift+Y** on a new install (older installs keep **Ctrl+Alt+Space**; Settings > Shortcuts shows yours).
If anything looks wrong: take a screenshot and send it with the item number. Skip anything you can't do.

## Windows and stacking
1. [ ] Press the Panel hotkey. Click your list items, then open the Main window (tray icon double-click). → The Panel appears and stays in front of Main.
2. [ ] Pin the Panel. Click around in Main, maximise it, minimise and restore it, Alt+Tab to Notepad and back. → The Panel is never hidden behind Main.
3. [ ] Open Settings or an item editor from Main. → It may cover the Panel; close it and the Panel is over Main again.
4. [ ] Open the Panel menu, then open any drop-down (for example Settings > Theme). → The list is solid, not see-through, and drawn fully, even past the window edge.
5. [ ] With a drop-down open, click away, press Esc, or Alt+Tab. → It closes each time and nothing else moves.

## Hotkey
6. [ ] Click into Notepad, then press the Panel hotkey as fast as you can for 2 seconds. → The Panel settles at once, with no flicker or extra windows. One more press flips it.
7. [ ] Hold the hotkey down for 2 seconds, then let go. → Same: it settles, and the next press works.
8. [ ] Open the Panel, then type. → Letters go in the Panel's search box. Hide it and type: they go to Notepad.

## Paste and Recent
9. [ ] In Notepad put the cursor on an empty line. Open the Panel, click an item once. → The text is typed into Notepad and the Panel hides.
10. [ ] Hold Shift and click an item, then paste in Notepad with Ctrl+V. → It was copied only, and Ctrl+V pastes it.
11. [ ] Paste an item into Word, VS Code, and a Chrome or Edge text box (and any app built on a web view). → It pastes in each. Ctrl+V after about half a second gives back what you had copied before.
12. [ ] Panel > Recent (the clock tab). If asked "Keep a Recent list of what you copy?", choose Yes. Copy some text in Notepad. → The copy appears in Recent.
13. [ ] Copy a password from a password manager (optional). → It does NOT show in Recent.

## Symbols and Colours
14. [ ] Panel > Symbols > **Styles**. Type `Snipdeck` in the box. → Every style row shows readable letters, no empty boxes. Tell me which rows show boxes.
15. [ ] Click one style, then paste in Notepad. → The fancy text pastes.
16. [ ] Symbols > Icons, click an icon, paste into Paint (optional). → It pastes as a picture.
17. [ ] Panel > Colours, press **Ctrl+I** (pick a colour from the screen). → The screen freezes, you click a pixel, and the colour is picked. Try again and press Esc: the Panel comes back normally.

## Tray and Help
18. [ ] Rest the mouse on the tray icon for a second. → A tooltip appears.
19. [ ] Left-click the tray icon, then double-click it. → One click shows or hides the Panel; double-click opens Main.
20. [ ] Right-click the tray icon. → The menu shows Open Panel, Open Main window, Pause shortcuts, Quit.
21. [ ] Press **F1** for Help. Rest the pointer on a few buttons and help icons. → Tooltips show fully, in front, not cut off.
22. [ ] In Main rest the pointer on the sidebar collapse button. → The tooltip is whole and in front of the toolbar.

## Typing in other languages (optional)
23. [ ] (optional) Add a Japanese or Chinese keyboard: Windows Settings > Time & language > Language & region > Add a language. Press Win+Space to switch.
24. [ ] (optional) Type in the Panel's search box and in an item editor. → The candidate window shows beside the cursor and your chosen text arrives.

## Security and startup
25. [ ] (optional) Settings > Privacy: set a master password, then turn on **Unlock with Windows Hello**. Quit and restart Snipdeck. → Hello (face, fingerprint or PIN) unlocks the library.
26. [ ] (optional) Settings > Opening the Panel > turn on **Start with Windows**. Sign out and in. → Snipdeck starts hidden in the tray. Turn it off afterwards if you don't want it.

## Size and Narrator
27. [ ] Settings > Appearance > **Text size** > 225 %. Open Main, Settings and an item editor. → Nothing is cut off, and buttons and text stay readable. Set it back after.
28. [ ] (optional) Press Win+Ctrl+Enter to start Narrator. Tab through the Panel. → It reads each button and item as you move. Press the same keys to stop it.

## Paint after a show (unverified, claude/fix-panel-blank-open)
29. [ ] Open the Main window and pick an item that is a colour; use **Open in Colours** (item menu). Try it with the Panel hidden, docked and tucked, and on a second monitor with another display scale. → The Panel appears with the Colours tab drawn at once, with no click. Failure: a dark rectangle with only a blinking text caret until you click it.
30. [ ] Main > Trash with several items, one selected; click, scroll and hover over rows. → Each row shows its title above its preview, nothing drawn over anything. Tell me the Windows display scale, and whether a bad frame fixes itself on hover or scroll.

## Lock state and Hello prompts (unverified, claude/security-clarity)
31. [ ] Settings > Privacy with a master password set: turn on **Unlock with Windows Hello**. → Windows asks for Hello exactly twice (once to make the key, once to use it), not three times.
32. [ ] Quit and restart Snipdeck, then reveal a sensitive item. → Hello asks once and the item unlocks.
33. [ ] While unlocked: the Panel footer shows an open lock and the Privacy row says "Sensitive items are unlocked now…". Right-click the tray icon. → **Lock now** is there; choosing it locks (the footer lock closes). Unlock again, then try the footer lock, the Panel's ⋯ menu > **Lock now** and Settings > **Lock now**. → Each locks.
34. [ ] Unlock, then press Win+L and sign back in. → The footer lock is closed and using a sensitive item asks again.

## Explorer right-click menu (unverified, claude/explorer-menu)
35. [ ] Install the **Setup** build, make a text file with a few lines, right-click it in Explorer. → On Windows 11 the entries are **not** in the first menu; **Show more options** (or `Shift+F10`) lists **Save to Snipdeck** and **Save path to Snipdeck** with the Snipdeck icon. On Windows 10 they are in the one menu. Tell me which Windows you have.
36. [ ] With Snipdeck running, choose **Save to Snipdeck** on that file. → No window opens; a toast says "Added to {list}" with Undo and Edit; the file is at the top of the list the Panel shows with the file's name as its title. Undo removes it.
37. [ ] Quit Snipdeck (tray ▸ Quit) and choose **Save path to Snipdeck** on any file. → Snipdeck starts (as in the tray, no window) and the path is saved as a Text item. Do the same with Snipdeck started by Windows (hidden). Tell me if nothing happens, or if a second Snipdeck stays running.
38. [ ] Right-click a PNG picture → **Save to Snipdeck**. → An Image item. Then a JPEG, a program (`.exe`), an empty file and a file over 2 MB. → Each says "Nothing was added…" and saves nothing. A folder shows no Snipdeck entries only if Windows hides them: tell me what you see.
39. [ ] Select 3 text files → **Save to Snipdeck**. → Three items, in the order Explorer lists them, with one toast and one Undo for all three (Setup and portable builds: tell me if you get one toast per file). Try it with Snipdeck running and with Snipdeck closed; with it closed there is no "did not answer" box. Select 16 files. → The Setup and portable builds hide both entries. Select 25 text files in the **Store** build. → 20 items and "Some were skipped".
40. [ ] Settings ▸ Opening the Panel: turn **Show Snipdeck in the Explorer right-click menu** off. → The entries are gone from the menu at once (Store build: after reopening the menu). Turn it on. → They return. Change the language (Settings ▸ Appearance) with it on. → The entry text follows the language. With it off, close Snipdeck, add the verbs back with `reg import` (or copy the keys under `HKCU\Software\Classes\*\shell\Snipdeck.SaveFile`) and start Snipdeck. → They are removed again (Setup/portable builds).
41. [ ] **Store build** only: right-click a file. → On Windows 11 **Save to Snipdeck** and **Save path to Snipdeck** are in the **first** menu (no Show more options). Tell me if they are missing, show the wrong text or no icon, or if choosing one does nothing.
42. [ ] Setup build: uninstall. → `reg query "HKCU\Software\Classes\*\shell\Snipdeck.SaveFile"` finds nothing, and the menu entries are gone.
43. [ ] Setup build, fresh install with the Explorer setting never touched: `reg query "HKCU\Software\Classes\*\shell\Snipdeck.SaveFile"` before the first start. → Not found (Setup writes it only when the app starts with the setting on). Uninstall after turning the setting off. → Nothing left under `HKCU\Software\Snipdeck`.
44. [ ] Right-click a file on a network share written as `\\server\share\a.txt` and a very long path (over 260 characters), then **Save to Snipdeck**. → No usage box; a toast says the files were not added. Do the same with Snipdeck closed. → The Panel does not open, only the toast shows.
45. [ ] Right-click a text file that contains a line like `password: hunter2-correct-horse` → **Save to Snipdeck**. → The item is Sensitive. Lock the library behind a master password first and save two files (one with that line). → The plain file is saved, the other is counted as skipped, Undo works.
46. [ ] Quick capture (`Ctrl+Alt+C`) with the German and the Polish keyboard layout (`Ctrl+Alt` is AltGr there). → Tell me whether it still saves the selected text or says nothing.
47. [ ] Paste stack (`Ctrl+Shift+U`) in Notepad and in a browser with three pinned items. → Each press pastes the next item; the clipboard you had before comes back afterwards.
48. [ ] Settings ▸ Your data: back up, then restore the backup. → The library is back and the daily backup list shows the new file. Settings > Typing: change the date format. → A `{date}` item pastes in the new format.

Done. Send me anything odd with its number.
