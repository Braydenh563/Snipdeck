# P1 report (first-time office worker, mouse-first, default settings)
~75 driver calls. Crops in /opt/blind/reports/p1/.

## Tasks
1. Welcome wizard: SUCCESS (5 Next clicks, 6 actions). Step 1 of 5 -> Get started. I read it as "a stack of reusable text snippets you paste into other apps with one click". Learnable.
2. Save copied text: PARTIAL. `clip` then Panel "New > Save from clipboard" gave toast "Nothing to save. Copy some text first." (c1.png), though `clipget` returned my text. Workaround: New text item, Ctrl+V inside editor worked (e1.png), Ctrl+Enter saved. ~7 actions. New item landed at position 2, under the selected card, not at the end.
3. Paste via panel: SUCCESS (1 click on card) but panel vanishes at once; toast "Pasted “Hello {field:Name}, thanks for…” into Mail" is only visible briefly (d1.png). Could not see text land (test limit).
4. Search: SUCCESS. "quarterly" -> "1 match in all boards" with highlight (s1.png). Typo "quarterley" -> "Nothing matches “quarterley”. Searched every board and list." (s2.png): no fuzzy matching or "did you mean". "zebra" -> same plus "Create “zebra”" button, "Clear search" (s3.png). Good empty states.
5. List + tag: SUCCESS. "Add list" (+) -> "New list" dialog, name Holiday, Save. Two items via "New item". Tag via right-click > Tags… > "New tag…" opens full Edit item window; typed travel, Enter, Ctrl+Enter. Tag survived: search "travel" shows "tag: travel" (t5.png). ~25 actions. Tag is NOT visible on the card in the Panel list (t4.png) only in search results/Main sidebar ("travel 1").
6. Template: SUCCESS. Kind > Template shows Placeholders help "{field:Name}  Asks for a value each time" (tp1.png). Clicking the card opens "Fill in template" with Name (Required) and live Preview "Hello Priya, thanks for your email." (f1.png). Paste -> toast.
7. Delete/restore: SUCCESS but with trap. Clicking a card to select it PASTES it and hides the panel (my first Delete attempt pasted instead). Right-click > Move to Trash gives toast "Moved 1 item to the Trash  Undo" (d4.png). Restore via Panel "…" > Open Main window > Trash > Restore (r1.png, r3.png "The Trash is empty"). ~10 actions. Trash is not reachable from the Panel at all.
8. Help: SUCCESS. Panel "…" > Help > Tips / Keyboard shortcuts; Help window has Troubleshoot / About / Shortcuts / Tips with "Try it" buttons (h1.png).

## Issues
1. Clipboard save says nothing to save (major here, maybe test-env). Steps: start fresh --wipe; drive 1 clip "Hi team..."; Panel New (arrow at [358,388]) > Save from clipboard. Text: "Nothing to save. Copy some text first." clipget returns the text. Could not verify on real Windows.
2. Single click on a card pastes and hides the Panel (major for mouse-first). Steps: start fresh; click card at [940,550]; windows lists no window; screenshot black at panel area (p2.png). A user who clicks to select/delete pastes by accident, and then has no panel to get back (no tray here). Onboarding does say "Click one to paste it there".
3. Paste confirmation is a short toast and shows raw template text "Hello {field:Name}, thanks for…" rather than the filled "Hello Priya..." (d1.png; toast row ~ 40px high). minor.
4. Tags not visible on cards in the Panel list (minor). Steps: tag an item, view list: card shows only title (t4.png); a11y desc "Text, tags: travel" exists but only search shows "tag: travel" visually (t5.png).
5. "New tag…" in context menu opens the whole Edit item window (560x700) with More options expanded rather than a small tag picker (minor, t2). Window opened at [1129,380], layout otherwise clear.
6. Right-click menu on card is 15 entries, 398..780 px tall in a 480px panel (a11y bounds [891,398 217x28]...[891,752]); tall and overlaps the card (minor/polish).
7. Fill in template window opens at [180,2 440x356] top-left of screen, far from the Panel at [800,360] (minor; may be a Linux/test window-manager artefact).
8. Tips illustration shows keys "Ctrl Alt V" (h1.png) while wizard step 2 assigns "Ctrl+Shift+Y" for the Panel (a11y: "Ctrl+Shift+Y. Press Delete to clear it."). Inconsistent; minor (may be only an illustration).
9. Typo search has no tolerance (minor/polish). "quarterley" finds nothing.
10. New list preview shows a folder icon next to "Holiday" while "No icon" is selected (l3 crop of New list dialog, polish).
11. After restart, Panel opens on the last list tab (Snippets, empty) and tab strip scrolls so "Getting started" shows truncated "started" (d2.png); the Holiday tab hidden behind arrows. minor.
12. Wizard: "Also keep what I copy?" No is default but Main window sidebar shows "Recent 0" (fine). Wizard window bottom edge appears cut at y=907 vs screen (w1.png). Unverified, polish.

## Worked well
Wizard is short and skippable; Panel search with live match count and good empty states with Create button; template editor explains placeholders; fill-in dialog with live preview; Undo toast after delete; Trash with Restore; Help has Try it buttons.
