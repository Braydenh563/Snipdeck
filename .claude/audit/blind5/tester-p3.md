# P3 (low vision: high contrast, 225 %) - Snipdeck blind test
Started 22:15, time box 60 min. WORK IN PROGRESS (saved early).

## Issues (draft)
1. First run at 225 %: the only question on step 1 ("Also keep what I copy?" Yes/No) is below the fold.
   `start fresh --wipe --scale 2.25`. Welcome window [1,20 1260x1175] (full screen height). Radio "Yes" is at y=1156 before scrolling
   (after scrolling 173 px: [59,983 558x54]); the visible area ends at the Skip/Next row y=1078. Crops d1_welcome.png, d2_welcome_scrolled.png.
   Default is "No". A scrollbar is shown, the text of the question is cut mid-sentence ("...for the last 200 copies or 7").
2. Panel header at 225 %: board name "Default" shown as "De..." (label [1236,63 74x72]); tab "Getting started" clipped to "Getting starte" with no ellipsis
   (tab [1371,144 236x72] runs under "Scroll left" at x=1578). Crop d5_panel_hint.png.

(22:25 checkpoint - notes, to be rewritten)
- Paste stack bar (225 %, light): d6_stack.png. Bar [1200,936 639x144]; text "1 of 3 · next: Click me to paste · into ..." truncated; disabled Back/Restart #8f8f92 on #f1f4fa = 2.93:1.
- Hint strip: dismissing shows the next hint at once (3 hints in a row), 90-123 px of a 1080 px Panel.
- HC: copy icons in the Colour detail pane are #3ff23f, same as disabled Undo/Redo (c13).
- Palette: found only via right-click swatch > Save to… > New palette…; toast "Edit" does nothing visible; tab "New palet" clipped (c14); contrast grid title "New palette 1: …" (c16).
- Symbols: "Characters" tab [472,429 180x72] runs past the 639 px Panel (c2).
- Board delete -> Trash works (c18-c21).

## Final summary (hand-back; the tester ran out of driver calls before rewriting this file)
1. BLOCKER (Text size): `start sample --wintext 225` - Panel shows no items: `list box "Items" [40,728 329x17]` in a 337x500 Panel while the hint strip takes 184 px; dismissing a hint just shows the next one.
2. MAJOR: at 225 % "More options" in the item editor shrinks the window 1260x1121 -> 945x855 (dark and HC).
3. MAJOR: first run at 225 % - step 1's only question is below the fold of a 1260x1175 window; "Next" is focused.
4. MAJOR (may be a Linux resize race): Picker after typing narrows 1260 -> 720 px at 225 %, 250 px empty band under the search field, "All" chip collapses to 54 px, result bodies vanish; the empty band also appears at 100 %.
5. MAJOR: paste stack bar shows a blank name for an untitled item: "1 of 4 · next:  · into Mail".
6. MAJOR: Help > Tips > "Try it: Paste a stack in order" hid the Panel and started no stack; the tip says "End stack" but the button is "Clear".
7. Palettes: found only via right-click swatch > "Save to…" > "New palette…"; toast "Edit" did nothing; tab clipped to "New palet"; contrast-grid title cut and the single cell is empty; export toast gives no folder.
8. Styled / "formatted text" rows: not found after about 14 actions.
9. HC: Theme greyed with no option marked, reason only behind "?" (#727272, 4.37:1); copy icons in the Colour detail pane use the disabled green #3ff23f; focused entry in drop-downs has no visible mark (dark: 1.18:1).
10. Date/time format: "Custom pattern" has no preview; "Day first" and "Month first" identical today; setting sits under "Typing".
11. Backups: restore preview heading omits the time, so two same-day backups cannot be told apart.
12. Paste stack bar: status text truncated ("… into …"), it replaces the footer so "Open Main window" disappears; disabled buttons 2.93:1 in light.
13. Boards: Manage boards window always 1175 px tall; toast "Restored 1 item" for a board.
14. Long text: tooltip/a11y title cut at 200 chars without "…", editor box runs under the button bar.
15. Worked well: HC contrast 21:1 with clear cyan focus/selection, help tooltips whole and on screen, board-deletion wording, settings search and jump list.
