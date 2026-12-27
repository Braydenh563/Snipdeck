# P3 (low vision) blind test of Snipdeck - slot 3

Persona: low vision; Windows high contrast (HC), 225 % display scale, Windows "Text size", the app's
dark theme and its own text-size setting. About 105 driver calls. Screen 1920x1200. All contrast figures are
WCAG ratios computed from pixels measured in my screenshots; boxes are `[x,y WxH]` from the a11y tree.
Evidence crops are in `/opt/blind/reports/p3/`.

Sessions: A `start sample --hc` | B `start sample --hc --wintext 225` | C `start sample --scale 2.25`
(and `--dark`) | D `start fresh --wipe --scale 2.25` | E `start fresh` + app Text size 225 % + restart.

## 1. Tasks

| Task | Result | Calls | Notes |
|---|---|---|---|
| First run (D, 225 %) | success | 5 | 5 steps, readable, Skip/Back/Next always visible. Hesitated on step 1: the Yes/No question was below the fold (issue 12). |
| Small window, list tab (A, B, C, dark, E) | partial | 12 | Fine at scale 1 and at 225 % scale. At 225 % text the tab name can never be read whole and the pin button is gone (issues 2, 4). |
| Symbols tab | partial | 5 | Works in HC and at 225 % scale. At 225 % text only two emoji rows fit; "Characters" kind not reachable by sight (issue 3, 6). |
| Colours tab | partial / failure at 225 % text | 5 | Fine at scale 1 and 225 % scale. At 225 % text the picker square shows 5 px (issue 3). |
| Paste an item and read the message after it | failure | 8 | There is no message. A tick 9x7 px for under a second, or the window just vanishes (issue 1). "Copied" has a real message. |
| Search + highlighting | success | 3 | Highlight sits exactly on the matched letters in HC and at 225 %. Highlight colour is faint in light theme (issue 15). |
| Snippet with blanks, one left empty | success | 5 | Clear error "This field is required" with icon and red outline, focus moves to the field, dialog keeps its size (440x356; 990x801 at 225 %). No message after the paste (issue 1). |
| Edit a snippet + "More options" | partial | 9 | At 225 % scale the window shrinks when I press "More options" (issue 5); at 225 % text the last line is cut off (issue 7). I never saw a Title field without opening More options. |
| Right-click menu | partial | 4 | All 13 rows fit at scale 1 (menu [887,394 225x390]) and at 225 % scale ([714,136 506x877]). At 225 % text only 8 of 13 rows show (issue 8). |
| Main window: toolbar, sidebar, disabled, multi-select | partial | 10 | Clear in HC. Light theme selection is very faint (issue 10); in HC I cannot tell the focused row among selected ones (issue 9). |
| Settings | success | 4 | Fits: 640x760, 765x760 at 225 % text, 1440x1175 at 225 % scale. Long labels wrap. |
| App text size: all windows follow, restart | success | 5 | Panel 320x480 -> 337x500, Main 1100x720 -> 1100x810, Settings 640x760 -> 765x760 at once; kept after `start fresh` again. Settings page jumps to the top after choosing (issue 14). |

Learnability: Settings is found from the Panel "More" menu ("Settings…  Ctrl+,") and the Main sidebar;
"Text size" is under Appearance and is labelled plainly. I would not have found "Keep Panel open" at
225 % text because it is not there at all.

## 2. Issues

### 1. No readable confirmation after a paste (major)
Steps: `start sample --hc`; click the pin "Keep Panel open" (1032,404); click the row "Meeting follow-up" (940,712).
Seen: the row number "4" turns into a tick for one frame set. Tick ink box x 820..828, y 705..711 = 9x7 px,
colour #13b0c0 on #000000 (8.0:1). Present in the screenshot taken straight after the click, gone in the
next one 0.86 s later; the following 12 frames (7 s) are identical. No text message, nothing in the a11y tree.
Unpinned (`start sample --hc`, Ctrl+F, type `office`, Down, Return): the Panel disappears; every screenshot
from 0.11 s to 5.3 s after is completely black (ImageMagick `-trim` gives 1x1). After a template paste
(session C, fill both fields, Ctrl+Return) the Panel stays and shows nothing new.
By contrast Copy shows "Copied" with a tick and a close X: label [812,796 296x40], #0f0f0f on #ffffff
(19.2:1), visible in frames at 0, about 0.7 and about 1.3 s, gone by about 2.0 s. That is also short for me.
Evidence: a12_paste_pair.png, a11_copied.png, a10_afterpaste.png, g2_after_template_paste.png.
Could not verify: whether real Windows shows something in the target app or the tray; the exact time (my
frames are 0.5 to 0.9 s apart).

### 2. "Keep Panel open" disappears at 225 % text (major)
Steps: `start sample --hc --wintext 225` (same with `start fresh` and app Text size 225 %).
Seen: toolbar holds Board, Search, New, More new options, More, Close only. At scale 1 the a11y tree has
`toggle button "Keep Panel open" [1016,388 32x32]`; here there is no such line, and the "More" menu
(15 rows: "Nothing to undo" … "Window", "Help", "Quit") has no row with that name.
Evidence: b1_panel.png, b2_more.png.
Could not verify: whether it hides inside the "Window" submenu (not opened).

### 3. Small window does not grow with text size, so the pickers become unusable (major)
Steps: `start fresh`, Panel "Open Main window", Ctrl+, , Text size -> "225 %"; in the Panel click the Colours tab (849,463).
Seen: Panel is 337x500 (was 320x480) on a 1920x1200 screen. Colours: the slider "Saturation and brightness"
is [799,682 309x270] but the fixed hint "Click makes a swatch current · Shift+click copies it" takes
[799,688 321x114] in three lines; measured visible picker pixels are rows 683..687 = 5 px. "near royalblue"
label is 24 px high for text whose ink runs 555..580, so it touches the row below.
Symbols tab (815,463): list box "Symbols" is [791,589 337x123], two rows of emoji; the "Selected symbol"
strip takes [791,712 337x90]; emoji images stay 24x24 px beside 27 px text; section label "EMOJI"
[799,584 224x33] starts 5 px above the list top (589) and "KAOMOJI" shows only its top 2 px rows (688..689).
List tab: 2 items visible (B) instead of 5.
Evidence: f56_tabs_225.png, b1_panel.png.

### 4. The selected list tab cannot be read whole; it is cut with no ellipsis (major at 225 % text, minor otherwise)
Steps: `start fresh` with app Text size 225 % (or `start sample --hc --wintext 225`).
Seen: tab "Getting started" is [876,445 217x57] but the strip leaves about 141 px before the "Scroll left"
button at x 1021: on screen "Getting sta". After a restart the same tab is reported at [791,435 217x57], i.e.
starting at the window edge under the Symbols/Colours tabs, and reads "ng started". Session B: "Email repl".
Scale 1 HC: "Addresses" [971,424 78x32] is overlapped by "Scroll left" [1004,428 24x24] and reads "Add".
Session C after one click on "Scroll right" (1050,240): "ies" then "Addresse".
Evidence: f4_restart_tabs.png, f2_panel_225.png, b1_panel.png, a2_tabs_zoom.png, g2_after_template_paste.png.

### 5. Editor window shrinks when "More options" is pressed at 225 % scale (major)
Steps: `start sample --scale 2.25`; select the first item; Ctrl+E; click "More options" (1270,989).
Seen: "Edit item" opens at [659,80 1260x1103]. After the click it is [659,80 945x855]; "List" and
"More options" [695,953 1161x72] are no longer in the a11y tree (scrolled out), so the thing I pressed
vanished and I had to scroll to find what it opened (Privacy, Pasting, Trigger).
Evidence: c7_edit_more.png, c8_edit_more2.png.
Could not verify: whether 1260x1103 or 945x855 is the intended size; bottom edge 1183 of 1200 would sit
under a Windows taskbar (none here).

### 6. Panel is 639 px wide at 225 % scale, not 720, and content is sized for 720 (minor)
Steps: `start sample --scale 2.25`; click Symbols (654,240).
Seen: frame [600,60 639x1080] (320x480 x 2.25 = 720x1080). Kind tab "Characters" is [1072,366 180x72], right
edge 1252, window right edge 1239: 13 px cut. "Addresses" tab is not in the tree; "Open Main window" has lost
its text (button 63x63, was 141x28 with label at scale 1); "Close panel" [1167,123 72x72] ends on the window edge.
Evidence: c5_symbols.png, c1_panel.png. Could not verify: whether the test display caused the 639.

### 7. Editor at 225 % text: last help line cut off at full scroll (minor)
Steps: `start sample --hc --wintext 225`; select first item; Ctrl+E; scroll down; click "More options"; scroll to the end.
Seen: window stays 608x700. Under "Trigger" the text "Type this in any app to insert the item. Turn it on in
Settings, under Typing." shows its first line and the top half of the second; further scroll, End and Page
Down change no pixel (compare AE = 0). "More options" itself starts below the fold ([1153,922] after scrolling).
Evidence: b7_clipped_hint.png, b6_edit_more.png, b4_edit.png.

### 8. Menus at 225 % text: rows cut in half, labels truncated (minor)
Steps: `start sample --hc --wintext 225`; right-click the second item (950,690).
Seen: menu [800,358 320x436] shows "Use" … "Colour" and the top half of "Sensitive"; 5 more rows
("Pin", "Add to paste stack", "Tags…", "Group…", "Move to Trash") are only hinted by a chevron about 10 px wide.
"More" menu: "Paste stack (mark i…", "Command…" next to "Ctrl+K" (the cut reads like the menu's own "…").
Evidence: b3_ctx.png, b2_more.png.

### 9. High contrast: focused row cannot be told from selected rows (minor)
Steps: `start sample --hc`; "Open Main window"; click "Thanks, received" (500,140); Shift+Down twice.
Seen: three rows filled #1aebff. Pixel counts per row are the same within noise (white 241 / 233 / 244,
black 4616 / 4595 / 4592): no ring on the row that has keyboard focus. In the light theme the focused row
does get a blue outline (c10_multi.png). Also in HC the menu row under the pointer is "focused, selected"
in the a11y tree ("Pin" [891,631 217x28]) but has no highlight: 5770 black, 122 white pixels, like its
neighbours; a ring appears only after an arrow key.
Evidence: h1_hc_multi.png, a13_menu.png, a14_menu_focus.png.

### 10. Light theme: selection is almost invisible, and equals hover in the Panel (major for me)
Steps: `start sample --scale 2.25`.
Seen, Panel: selected row background #ebe9e7, hovered row background #ebe9e7 (identical), page #fbfaf7
(1.16:1). The only difference is a bar 5 px wide (2 px at 100 %), #048484, 3.74:1 on the row.
Main window, two selected: background #ebf2fe on #fbfaf7 = 1.08:1 plus a 5 px bar #2870d4.
Sidebar "All items": #ebf2fe on #f5f3f1.
Evidence: c1_panel.png, c10_multi.png. Dark theme row #201e1b on #171613 is similar but keyboard
selection adds a clear ring (d1_dark_panel.png).

### 11. Hover tooltip covers the next row and stays (minor)
Steps: `start sample --hc`, do nothing (pointer rests at screen centre).
Seen: label "Invoice reminder / Hi {field:Name}, a gentle reminder that invoice {field:Number} is due on
{date}." [808,618 304x55] lies over row 3 ("Out of office" [808,620 304x56]) completely; it was still there
7 s later and while the Fill in template dialog was open. Main window: the tooltip of "Out of office" covers
the title of "Meeting follow-up".
Evidence: a1_panel.png, a16_multi.png, g1_fill_225.png.

### 12. First run at 225 %: Welcome covers the Panel edge; the one question is below the fold (minor)
Steps: `start fresh --wipe --scale 2.25`.
Seen: "Welcome to Snipdeck" [1,20 1260x1175] and Panel [1200,0 639x1080] overlap by 61 px (board button
hidden). On "Step 1 of 5" the question "Also keep what I copy?" with Yes / No [55,979 1125x63] needs a
scroll; before scrolling only its first two text lines show.
Evidence: e1_firstrun.png, e2_firstrun_bottom.png.

### 13. Icons do not follow text size (minor)
Steps: session B or E.
Seen: Symbols/Colours tab icons have ink 12x12 px (x 809..820, y 457..468) beside tab text 25 px tall;
row kind tile 32x32 with a 10x10 px glyph beside a 27 px title; toolbar buttons 32x32; "Scroll left/right",
"All lists" 24x24; "Open Main window" 28x28 with no text.
Evidence: b1_panel.png, f1_row_icons.png, f2_panel_225.png.

### 14. Settings jumps to the top after choosing a text size; focus is lost (minor)
Steps: `start fresh`; Ctrl+, ; click "Text size" (1620,732); End; Return.
Seen: the page shows "Shortcuts" at the top again and the "Text size" row is gone from view; a11y shows the
Settings frame itself as focused.
Evidence: f1_textsize_applied.png.

### 15. Smaller findings (polish)
- Light theme search highlight #abcdfe: 1.56:1 against the page, 1.34:1 on a selected row (c2_search.png). In HC it is black on #1aebff, clear.
- HC: selected kind tab ("All", "Characters") differs by one extra pixel row of underline (row 526, 34 px wide, above the full-width line at 527) (a3_kinds.png). Symbols tab underline is 2 px cyan.
- "Selected symbol" strip: the large emoji straddles a horizontal line, its name sits in the footer instead (a2_preview_zoom.png, c5_symbols.png).
- Emoji "cracking face" shows as a box with "01FAE8" (a2_symbols.png); probably a font gap of this build.
- Colours: typing in the "Colour" box inserts before the old value ("heart#2870d4"); no error, the label still says "near royalblue" (c3_colours_or_symbols.png).
- HC Settings: Theme shows Windows / Light / Dark with none checked; the description "High contrast (from Windows)" exists only in the a11y tree (a19_settings.png).
- Editor: after clicking "More options" and scrolling, Escape did nothing twice (`no focused element exposed`); Tab then Escape closed it (session C). Seen in B too. Not re-tested.
- 225 % text Main window: the sidebar turns into icons only, three identical folder icons for the lists; Undo, Redo, Hide Panel and the Details pane are not shown; window stays 1100 px wide on a 1920 screen (b8_main_half.png). Expanding it works as an overlay (b9_main_expanded.png).
- "Fill in template" opens far from the Panel: [180,2 440x356] with the Panel at [800,360] (a8_fill.png).

## 3. Worked well
- High contrast is genuinely followed: text #ffffff on #000000 (21:1), accent #1aebff (14.4:1), disabled #3ff23f (14:1), selected rows black on cyan (14.4:1).
- Light and dark themes: body text 15:1 to 17:1, secondary text 5.75:1 to 7.2:1, links 6.1:1 (light) and 11:1 (dark), error text #a91d24 6.97:1, "Move to Trash" white on #ca3134 5.03:1.
- Template dialog: required-field error has icon + text + outline, focus goes to the field, live preview.
- 225 % display scale: targets 63 to 72 px, Main window and Settings fit the screen exactly, context menu shows all 13 rows.
- App text size applies to every open window at once and survives a restart; Settings wraps long labels instead of cutting them.
- Search highlighting is on the right letters; result count "2 matches in all boards" is plain.
- Switches show a tick when on, not colour alone.

## Not verified
Real Windows behaviour (taskbar work area, tray, toast in other apps, global shortcuts); exact timings below
0.5 s; dark theme beyond the Panel; file dialogs; the "Window" submenu; Paste stack.
