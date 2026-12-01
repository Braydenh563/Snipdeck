# P3 (low vision) report. ~100 driver calls. Crops in /opt/blind/reports/p3/

## 1. Tasks
- First run at 225% (D, `start fresh --wipe --scale 2.25`): success. 5-step "Welcome to Snipdeck" (Step 1..5 of 5, Skip/Back/Next, "Get started"), all text readable. Window is 1260x1175 at y=40 -> bottom 1215 on a 1200-high screen (15 px off-screen); list in step 1 scrolls. Evidence o1.png, steps.png.
- Small window, all tabs (A, C): success. Symbols tab (All/Emoji/Kaomoji/Icons/Characters), Colours tab (picker). See issues 5, 6.
- Paste a snippet + message: success (1 click). Toast `Pasted “Thanks, received” into Mail` (a11y: label [812,796 296x40], Dismiss button 28x28). Gone ~3 s after the click (poll-measured, upper bound) -> short for low vision (issue 7). Without "Keep Panel open" the panel simply closes after paste.
- Search + highlight: success. Query "re": highlight sits exactly on matched letters (also inside "WHERE", "received"); black on cyan (26,235,255) = 14.4:1 in HC. Good. Issue 8 (suggestion popup).
- Template with blanks: success. Empty paste -> each empty field gets `This field is required` (a11y desc) under it, both at once, focus stays on first; dialog does not resize (440x356 at 1x; preview shrinks 62->42 px). Light: red (169,29,36) on (251,250,247) = 6.97:1 plus warning icon. Ctrl+Enter pastes. Issue 3 (position).
- Edit incl. More options: success. Title is hidden behind "More options" (issue 9). Window grows 560x490 -> 560x700 when expanded.
- Right-click menu: all rows fit at 1x main and 2.25 panel (issue 10 on placement).
- Main window, sidebar, multi-select: works; issue 11 (details pane), 12 (disabled = colour only).
- Settings: found via panel "..." > Settings... ; search box "size" finds "Text size" (Windows/100..225 %). Success.
- E (text size 225 % via Settings): both Panel and Settings window follow immediately; persisted after restart (`start fresh` again: panel still 757x1125). But issue 1/2.

## 2. Issues
1. MAJOR - Windows text size 225% breaks the panel layout. `start sample --hc --wintext 225`: panel only grows 320x480 -> 337x500. Text x2.25 but window/controls not. Result: "+ New" label gone, "Keep Panel open" (pin) toggle absent from the a11y tree (present at 1x: [1016,388 32x32]), board button "Work" 155x53, chips truncated "Tha..." / "Hom...", tab "Email repl", only ~1 item row visible ([799,548 321x93]) with the hover tooltip covering the rest, "Open Main window" is icon-only 28x28. Evidence j1.png. Same with the app's own setting 225% (`start fresh --scale 2.25`, Settings > search "size" > Text size > 225 %): panel 757x1125, only one row visible, pin button missing again, board name "Default" ("De..." in o1/q1), tab "Getting sta" (t3.png, a11y: Search [1539,63 72x72], More [1771,63], Close [1847,63]; no Keep Panel open).
2. MAJOR - Settings and big windows are taller than the screen. After Text size 225%: Settings frame 1721x1215 at y=40 => bottom 1255 (screen 1200), 55 px off-screen. At scale 2.25: Settings 1440x1175 at y=40 (bottom 1215), Welcome 1260x1175 (1215), Fill in template 990x801 at y=0 (title bar sits above the screen: frame y=0). Cannot verify whether bottom controls can be reached on a longer Settings page.
3. MINOR - "Fill in template" opens at the top-left of the screen, far from the panel: 1x: x=180,y=2 (panel at 800,360); 2.25: x=930,y=0 w=990, overlapping the panel at x=600..1239. Low-vision users with magnification may lose it. Evidence f1.png, m2.png.
4. MINOR - At 225% display scale the panel is 639x1080 (284 logical px) vs 320 logical at 1x, so the "+ New" label and board title shrink/disappear ("Work" shown, "New" gone; k1.png). Previews truncate: "Thanks for sen...", "Hi {field:Name}...". Full text only via a tooltip.
5. MINOR - Symbols tab at 2.25: tab "Characters" [1072,366 180x72] runs to x=1252 but window ends at x=1239 -> clipped 13 px (k2.png).
6. MINOR - Colours tab at 2.25: hint `Click makes a swatch current · Shift+click copies it` ([618,978 603x90], wraps to 2 lines) overlaps the HEX field below the picker (field half hidden; k3.png). The "Picker" disclosure is a tiny chevron.
7. MINOR - Toast is short (~3 s) and covers the "New item" row and the bottom of the list (c2.png).
8. MINOR - Hover tooltips with full text stay after clicking/typing (mouse not moved) and hide the neighbouring item (c2.png row 2, k1/n1 row 3, t3 whole list); in search the suggestions popup (Email replies, received, recent, reminder, retry) overlays the first results, with a stale tooltip over it (d1.png).
9. MINOR - Item title is not shown in the edit window until "More options" (collapsed by default) is opened and scrolled to (i2/i3.png: "More options Title, colour, tags, trigger, privacy"). Colour swatches 28x28, but have names Blue... in a11y. Placeholder buttons 24 px high (Insert {field:Name} [1125,388 86x24]); list-level small targets: "Add list"/"Manage lists" 24x24, "Scroll left/right" 24x24 at 1x.
10. POLISH - Item context menu in the 2.25 panel opens at the top of the window (y~137) not at the click (y=700), covering the toolbar; has a scrollbar thumb visible. All rows (Use ... Move to Trash) are visible (l2.png). Red "Move to Trash" (169,29,36) on (251,250,247) 6.97:1.
11. MINOR - Main window, `ctrl+a` selects all: bottom bar `10 selected` with icon-only buttons (folder, tag, pin, trash, X); right Details pane still shows only the first item ("Thanks, received") - no summary of the selection (g2.png). Also "Used: Never" and Recent 0 after I pasted a template in the same run (could not verify; paste may not count in this build).
12. MINOR - HC: disabled items are indicated only by colour (green (63,242,63) on black vs white for enabled): Undo/Redo in toolbar ("Nothing to undo"), "Move up", "Move down", "Group...", the "Add" tag button (h1.png, g1.png). Contrast 13.98:1 so visible, but no non-colour cue and green also used for Scroll-left/right and Add - not clearly "disabled".
13. MINOR - Selected vs hover (light/dark, 2.25): selected row bg (32,30,27) is identical to hover row bg (32,30,27) in dark; the only difference is a 5 px (2 logical) teal bar (89,189,189) at x=618..623. Selected vs plain row bg contrast 1.09:1 (n1.png). In HC selected row = solid cyan fill, clear; focus ring around a button (cyan) is clear (g4.png). After multi-select, focused vs selected rows cannot be told apart (all cyan).
14. POLISH - Collapsed sidebar (HC + text 225%, main 1100x810 at x=820): three list folders are identical folder glyphs, no labels visible; the details pane is hidden (j2 viewed, not kept).
15. POLISH - Small text: HC 1x fill dialog labels/Required hint ~12-13 px glyphs; keycaps and "Required" grey (92,89,86) on (251,250,247) 6.67:1 (ok). Light panel preview text (92,89,86) on (235,233,231) 5.75:1; dark (160,158,154) on (32,30,27) 6.22:1: all pass AA.

## 3. Worked well
- HC is solid: white/black 21:1, cyan highlight/selection, visible cyan focus ring.
- Search highlight accurate and readable; search settings box finds "Text size".
- Text size setting applies to every window instantly and persists after restart.
- Required-field errors have icon + text, not colour only; dialog stays the same size.
- Contrast in light and dark themes passes AA for all measured text. Context menu fits all rows at 2.25.
- Tab/button targets at 2.25 are 72x72 px.
Not verified: Windows-only high-contrast system colours, real taskbar/monitor edges.
