# blind1-boards worker: remaining

Branch claude/blind1-boards (base claude/compassionate-pascal-pod8ux).

## Done
- M6, M4 checked row, L17 part 1 (previous worker).
- Merged base (pot: took base side, re-extracted).
- H4: import/restore is one undo step. Duplicate board not reproduced (name match works, test with Back up now).

- H9: system views scoped to the open board; All boards view (covers boards-manage 1b).
- H14: Panel item menu "Tags…" (shared row, toggles, New tag… opens the editor). Main's bulk popup already had New tag (4b95c9c). Tags on the Panel card itself: not built.
- M18: an item/list trashed before its parent keeps its own Trash entry (store ENTRIES rule).

- M17: test guards that Ctrl+K Symbols/Colours show the Panel and ask the host to activate it. Off Windows the host's activate and raise do nothing (placement.rs NoHost, native_window raise_window), which is what the Linux tester saw. Windows-unverified: owner to check that the Panel comes in front of Main.
- L4: the Panel's + tab opens the list editor with a numbered name (the Main path's); Save adds the list and shows it in the Panel.
- L17 rest: palette gets Move selected item to a list…, Tag selected item… (Main rows only), Manage boards…, Manage tags…; Help's "Commands (every action)" is now "Commands".

- Tags "+": the Tags heading's + opens the tag manager on its New tag field.
- Merged base twice (and the hub's a2b8bad); fixed merge gaps (ChooseLabel::Tag arm, run_command split, budget Context main_item). Pushed, gate --changed green.

- Manage lists window, Lists gear (heading + rail), "Manage lists…" palette command; reviewed; 7 review fixes incl. the delete dialog's ignored move-to choice (also in Manage boards). Goldens re-blessed: library-chips-{light,dark,high-contrast,225}, main-rail-light, main-scale-light.

## Next
Nothing: every blind-1 boards item is done (M17 Windows-unverified).

## Blocked
