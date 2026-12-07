# leftovers-h (worker: Main-window Recent)
Finding: the Main window already has Recent (sidebar entry, "Go to Recent" palette command, copy / save to / delete / clear / locked / off / empty states, same entries as the Panel via recent_shared). Missing: a keyboard shortcut.
## Done
- Ctrl+Shift+R = Go to Recent (Command::shortcut, key handler in main_window.slint, shortcuts catalogue row 104, user guide).
## Next
- test for the key in the Slint key handler; goldens if the palette shows the chord; gate; PR into claude/compassionate-pascal-pod8ux.
## Blocked
- none
