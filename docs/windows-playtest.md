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

Done. Send me anything odd with its number.
