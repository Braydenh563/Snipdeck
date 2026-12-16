# leftovers-h (worker: Main-window Recent)
Finding: the Main window already had Recent (sidebar entry, "Go to Recent" palette command, copy / save to / delete / clear / locked / off / empty states, same entries as the Panel). Missing: a keyboard shortcut.
## Done
- Ctrl+Shift+R = Go to Recent (Command::shortcut, key handler in main_window.slint, shortcuts catalogue row 104, user guide, stale comment fixed, test through the window). Gate --changed and --staged ok. No goldens changed (no visual change).
## Next
- Optional: tooltip chord hint on the sidebar Recent entry; test that the chord is ignored while the palette is open (reviewer nit, covered by the overlay-open guard in the source).
## Blocked
- none
