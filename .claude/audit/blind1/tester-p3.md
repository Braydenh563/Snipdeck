# P3 blind test: low-vision user, Windows high contrast (black), 225% scale, large text

Participant slot 3. Evidence crops are in `/opt/blind/reports/p3/`. All coordinates and sizes are
physical screen pixels unless "CSS px" is stated (CSS px = physical / 2.25). Contrast ratios use the
WCAG relative-luminance formula on sampled pixels (text core colour = the most extreme colour in the
glyph, versus the most common colour of the region).

Configurations run:

| | start command | visited |
|---|---|---|
| A | `start sample --hc --scale 2.25 --screen 3840x2160` | Panel, search, Panel menu, Settings, Main, editor (+Preview), template fill, Symbols, Colours, Help menu, Help window |
| D | (inside A) Settings > Appearance > Text size = 225 % | Panel, Main, Settings, editor, template fill |
| B | `start sample --hc --scale 2.25 --wintext 225 --screen 3840x2160` | Panel, Main, Settings |
| C light | `start sample --scale 2.25 --screen 1920x1080` | Panel, Main, template fill |
| C dark | same + `--dark` | Main, search, Settings |
| E | `start fresh --wipe --hc --scale 2.25 --screen 3840x2160` | 5 welcome steps; and once `start fresh --wipe --scale 2.25 --screen 1920x1080` |

Driver use: about 200 calls (over the 150 budget; five configurations). Not visited in every
configuration: pickers, Help and the editor were only done in A (and the editor in D); Settings was
not opened in light.

## 1. Tasks

| Task | Result | Driver actions | Notes |
|---|---|---|---|
| Find and read the Panel (A) | success | 3 | Readable; the second list tab is cut to "Ad" and the fifth row is overdrawn (issues 6, 8). |
| Search for "invoice" (A, C dark) | partial | 3 | Found at once (Tab to the magnifier, Enter, type). The matched letters in the title are unreadable in high contrast (issue 1); the preview shows "…minder t..." and the location line runs under the row buttons (issue 9). |
| Open a menu and reach Settings (A) | success | 4 | "More" (…) > "Settings…" with Down/Enter. The selection ring in the menu is clear. |
| Change a setting: Text size to 225 % (A/D) | partial | 5 | Typed "size" in "Search settings" and found "Text size" at once: good. The result is broken in the Panel, Main list and fill dialog (issues 3, 4, 5, 7). |
| Open the Main window, open an item (A) | success | 3 | Footer button "Open Main window" is icon only; I found it from its a11y name. |
| Edit an item (A) | success | 5 | Row > pencil. I typed " Thanks." and pressed Save; Details then showed "Changed: 2026-11-29 15:36". I could not find a title field in the "Edit item" window of a Template item (issue 16). |
| Fill a template and paste (A, C) | partial | 6 | The dialog opens but shows one cut-off field at a time (issue 2). After Ctrl+Enter it closed with no visible confirmation; Details still said "Used: Never". I could not verify that anything was pasted. |
| Symbols and Colours pickers (A) | partial | 4 | Usable, but tab labels are "E…", "Kao…", "Ic…", "Charac…" (issue 6) and a stray emoji sits over the footer line (issue 10). |
| Help (A) | partial | 4 | F1 and "User guide" gave the toast "Couldn't open the link" (could not test here: external link). Help > "Keyboard shortcuts" opened an in-app Help window that reads well. |
| First run (E) | success | 8 | Five steps; Skip/Back/Next stay in the same place; Tab reaches the toggles. |

Learnability: everything was findable without help except the editor's title field. Ctrl+, did
nothing in the Main window in config B although Help lists "Settings Ctrl ,".

## 2. Issues

### 1. Search-match highlight is white text on cyan in high contrast (1.44:1), and the box is shifted
Severity: major (HC, 1.4.3).
Steps: `start sample --hc --scale 2.25 --screen 3840x2160`; Tab, Tab, Enter; type `invoice`.
Saw: title "Invoice reminder" with a cyan block over "nvoice " (the block starts after the "I" and
covers the following space instead of covering "Invoice").
Evidence: `A05_search_highlight.png`. Region [1750,870 90x40]: #1aebff 2700 px, #ffffff 345 px (glyphs).
White on #1aebff = 1.44:1 (needs 4.5:1).
The same offset shows in dark theme (`C05_dark_highlight_offset.png`: box covers "nvoice ").
In dark theme the highlighted body text is #a09e9a on #0c448f = 3.51:1 (needs 4.5:1); the highlighted
title text #ebe9e7 on #0c448f = 7.74:1 passes.

### 2. "Fill in template" dialog shows one clipped field at a time
Severity: major (1.4.10 / 1.4.4 spirit; not HC-specific).
Steps: A start; "Open Main window"; click "Invoice reminder"; click "Use (Enter)" (or press Enter).
Saw: window "Fill in template" is 720x518 (320x230 CSS px) on a 3840x2160 screen. The fields area
is a strip from y=92 to y=216 (about 124 px, 55 CSS px). The "Name Required" entry is
[2886,162 621x63] but the "Preview" label starts at y=216, so the bottom 9 px of the entry and its
bottom border are cut. The second field "Number Required" is not visible until you Tab; then "Name"
scrolls away (its bounds become y=27, under the header). You never see both answers together.
Evidence: `A23_fill.png`, `A24_fill2.png`; same in light at 1080p: `C03_fill_light.png`.
A11y: `panel "Fields" [2850,81 693x315]` (315 px of content in a 124 px strip).
Not verified: whether the window can be resized by dragging.

### 3. With Text size 225 % the fill dialog opens partly below the screen; Cancel and Paste are cut off
Severity: major (buttons unreachable by mouse; Ctrl+Enter still works).
Steps: A start; "More" > "Settings…"; type `size`; "Text size" > "225 %"; in the Panel click
"Invoice reminder".
Saw: `x=2432 y=1558 w=1367 h=707 title="Fill in template"`: bottom edge at y=2265 on a 2160-high
screen. `push button "Cancel" [3261,2127 258x119]` and `push button "Paste" [3538,2127 225x119]`
end at y=2246, so 86 of their 119 px are off-screen.
Evidence: `D05_fill_offscreen.png` (the screen ends where the buttons start).
Caveat: window placement may differ under real Windows; the 707 px height would fit if placed higher.

### 4. Large text breaks the Panel (app Text size 225 % or Windows text size 225 %)
Severity: major (1.4.4).
Steps: `start sample --hc --scale 2.25 --wintext 225 --screen 3840x2160` (or issue 3 steps).
Saw (`B01_panel.png`, `D05_panel.png`):
- The Panel is 703x1080 (B) or 703x875 (D) on a 3840x2160 screen and shows 2 rows (B) or 1 row (D)
  instead of 5. In D: `list box "Items" [1569,940 685x238]`.
- Pinned chips are cut: `push button "Thanks, received" [1578,846 189x108]` sits in
  `list box "Pinned items" [1560,859 703x81]`: 108 px chips in an 81 px strip. The text reads "Tha…"
  and "Ho…" and the chip bottoms are covered by the first item row.
- "Keep Panel open" is gone: the toggle [1920,603 72x72] of config A is absent from the a11y tree
  and from the picture; a short "|" stub remains between "New" and "More".
- Titles truncate with no way to read them: "Thanks, receiv…", "Invoice remin…"; previews show
  5 characters ("Thank…"); the list tab "Email replies" is cut by the scroll button.
- Icon buttons do not grow with the text: "Search", "New", "More", "Close panel" stay 72x72 beside
  a 349x119 "Work" button.
- Not tested with large text in light or dark.

### 5. Text size 225 %: the Main list location line overflows its row and is cut by the next row
Severity: major (1.4.4, text clipped and overlapping).
Steps: as issue 3, then look at the Main window (also config B).
Saw: `list item … [262,398 2151x236]` ends at y=634 but its `label "Work · Email replies" [413,598 497x81]`
ends at y=679: 45 px outside the row. The text is drawn across the row border and the next row; on
the selected (cyan) row its lower half is hidden.
Evidence: `D02_main_row_overlap.png`, `D01_main.png`, `B03_full.png`.
Also in this state the toolbar loses "Nothing to undo", "Nothing to redo" and
"Hide Panel (Ctrl+Shift+Y)" (absent from the a11y tree), "New item" becomes a bare "+", the sidebar
collapses to icons without names and the Details pane is gone. I did not check whether the removed
actions are still reachable from "Commands".

### 6. Panel at 225 % scale: tab labels cut to one or two letters
Severity: major for this persona (truncation with no way to read).
Steps: A start. Then click the Symbols (smiley) tab, then the Colours tab.
Saw: list tabs "Email replies" and "Ad" (`page tab "Addresses" [1944,684 175x72]` is covered from
x=2001 by `push button "Scroll right" [2001,693 54x54]`). In Symbols the kind tabs read
"All  E…  Kao…  Ic…  Charac…" (Emoji 88 px, Kaomoji 122 px, Icons 88 px, Characters 158 px wide);
the search placeholder reads "Search emoji, kaomoji, icons, cha…". In Colours the hint reads
"Click makes a swatch current · Shift+click c…" and overlaps the "HEX" combo
(`combo box "Values as" [1578,1431 270x63]` vs `label … [1578,1476 549x72]`: 18 px overlap, the
combo's bottom border is hidden).
Evidence: `A01_panel.png`, `A26_symbols.png`, `A28_colours.png`.
The Panel is 585x1080 (260x480 CSS px); the same truncations appear in light (`C01_panel_light.png`).
Not verified: whether the Panel can be widened by dragging its edge.

### 7. An app Text size change does not reach the Panel at once
Severity: minor.
Steps: issue 3 steps up to choosing "225 %"; then focus the Panel.
Saw: Settings and Main resized at once (Settings 1440x1710 -> 1721x1215, Main 2475x1620 -> 2430x1823).
The Panel kept every bound from before (`push button "Board: Work" [1578,603 155x72]`, title label
[1735,855 227x45], digit height still 17 px) after I focused it and clicked its list tab
(`D03_panel.png`). Only after I opened and closed the editor from it did it change to 703x875 with
large text. Settings says "Changes apply at once."

### 8. The last visible row is overdrawn by two horizontal bars
Severity: minor (looks like a rendering fault; hides the row's icon and preview).
Steps: A start; look at the bottom of the Panel list (also the Main list, every theme).
Saw: over the cut-off fifth row "Design spec" two long rounded bars are drawn across the icon box
and preview at about y=1445-1480.
Evidence: `A02_clip_lastrow.png` (HC), `C01_panel_light.png` (light: #dedcd8 on #fbfaf7 = 1.31:1),
`A13_main.png` bottom row "Retry helper" (title struck through).
If it is meant as a "more below" hint it does not read as one.

### 9. Search result in the Panel: the location line runs under the row buttons
Severity: minor.
Steps: issue 1 steps.
Saw: `label "Work · Email replies" [1758,963 222x36]` and `push button "Copy" [1902,909 72x72]`
overlap (x 1902-1980, y 963-981): "replies" is crossed by the Copy button's outline. The preview is
"…minder t..." so the matched word is not shown.
Evidence: `A06_search_overlap.png`.

### 10. Stray emoji drawn over the Panel footer line in Symbols
Severity: minor (rendering).
Steps: A start; click the Symbols tab; scroll the list.
Saw: a second "grinning face" about 65x65 px at roughly [1580,1460], on top of the divider above
the footer; it stays put while the list scrolls. The footer text says "grinning face".
Evidence: `A26_symbols.png`, `A27_icons.png`.

### 11. High contrast: the toggled toolbar button is a solid cyan block with an invisible icon
Severity: major (1.4.11).
Steps: A start; "Open Main window"; look at the first button right of the search box.
Saw: `push button "Hide Panel (Ctrl+Shift+Y)" [934,33 72x72]`: #1aebff 4254 px, icon #19eaff
218 px. Icon vs fill = 1.01:1. In light theme the same button has a blue icon (#195ab3 on #ebf2fe,
5.92:1).
Evidence: `A14_main_toolbar.png`. With large text the same solid block is the top-left button
[41,33 162x162] (`B05_sidebar_top.png`: #1aebff 21761 px, #19eaff 441 px).

### 12. High contrast: the selected "Kind" in the editor is white text on cyan (1.44:1)
Severity: major (1.4.3).
Steps: A start; Main; select "Invoice reminder"; click the pencil.
Saw: `radio button "Template" [3001,191 211x72] {checked}`: fill #1aebff 10967 px, text #ffffff
574 px = 1.44:1. (The selected sidebar item and list rows correctly use black on cyan.)
Evidence: `A19_kind_selected.png`.

### 13. High contrast: button outlines on a selected row are white on cyan (1.44:1)
Severity: minor (1.4.11; the icons are black, 14.4:1).
Steps: A start; Main; click a row.
Saw: "Use (Enter)", "Copy", "Edit", "More" [1351..1639,434 72x72]: outline #ffffff on #1aebff.
The list colour square #048484 on the cyan row is 3.10:1.
Evidence: `A17_selrow_buttons.png`.

### 14. High contrast: colours outside the theme's set; disabled state shown two ways
Severity: minor.
Theme colours seen: #000000, #ffffff, #1aebff (selection, focus, links), #3ff23f (disabled text).
Others:
- #048484 selected list-tab underline and list colour square (4.64:1 on black) (`A01_panel.png`).
- #9a6704 list colour square for "Addresses" (4.32:1) (`A13_main.png`).
- #727272 disabled Undo/Redo icons and outlines in the Main toolbar (4.37:1), while the disabled
  menu rows "Nothing to undo" / "Nothing to redo" use #3ff23f (`A14_main_toolbar.png`, `A07_menu.png`).
- The scrollbar thumb and the Panel drag handle use the disabled colour #3ff23f although active.
- Some buttons have outlines and some do not: in the Panel "New" (+), Symbols, Colours and
  "Add list" have none while their neighbours do (`A03_focus.png`).

### 15. Settings and Welcome windows end 15 px below the screen
Severity: polish (may be this build's window frame).
Steps: A start; "More" > "Settings…". `x=2155 y=465 w=1440 h=1710`: bottom at 2175 on a 2160
screen. Same for "Welcome to Snipdeck" (y=40 h=2135) and Main at 1080p (y=40 h=1055 -> 1095).
Evidence: `A10_fullscreen_settings.png`. The content scrolls, so nothing is lost.

### 16. "Edit item" (Template) shows no title field; the header is empty
Severity: minor (learnability); cause unverified.
Steps: issue 12 steps. The window has "Preview", "Kind", "Template text", "Text tools",
"Placeholders", "List", "Move to Trash", "Cancel", "Save". Scrolled top to bottom: no control for the
title "Invoice reminder". The header left of "Preview" is empty (region [2485,40 1000x100]: only
#000000 and the divider line).
Evidence: `A18_editor.png`, `A20_editor_bottom.png`, `A21_editor_header.png`.
With Text size 225 % the editor opens with the "Kind" row half hidden under the header
(`radio button "Text" [2190,634 240x99]` under `toggle button "Preview" [3125,578 360x99]`),
`D04_editor.png`; "Text tools Find and replace, change the …" is ellipsised.

### 17. Small targets
Severity: minor (2.5.8).
- Symbols "Show all": [2030,928 96x33] = 42.7x14.7 CSS px. It passes only by the spacing exception
  (the 24 CSS px circle reaches y=971.5; the first emoji cell starts at y=972).
- "Scroll right" in the list tabs: 54x54 = 24x24 CSS px, exactly the minimum, and it lies inside
  the "Addresses" tab's bounds.
- Settings "Test" 90x54 (40x24), "Clear the shortcut" 54x54 (24x24), Help section tabs 54 px high
  (24): at the minimum, pass.
- The hue slider track in Colours is drawn about 27 px (12 CSS px) high inside a 54 px slider.
Everything else measured is 28 CSS px or more (Panel buttons 72x72 = 32x32).

### 18. Light theme: the selected sidebar item differs from the sidebar by 1.02:1
Severity: minor (1.4.11 state; light only).
Steps: `start sample --scale 2.25 --screen 1920x1080`; "Open Main window".
Saw: "All items" fill #ebf2fe on sidebar #f5f3f1 = 1.02:1; the only other cue is a blue icon.
In the Panel the selected row has a #048484 bar (4.34:1), which is fine.
Disabled Undo/Redo: #b0aeab on #f5f3f1 = 2.00:1 light, #504e4b on #110f0d = 2.31:1 dark (disabled
controls are exempt, but these are hard to see at all).
Evidence: `C02_main_light.png`, `C04_main_dark.png`.

### 19. First run on a 1080p screen at 225 %: the Panel opens on top of the Welcome window
Severity: minor.
Steps: `start fresh --wipe --scale 2.25 --screen 1920x1080`.
Saw: Welcome [2,40 1260x1055], Panel [1200,0 585x1080] active and in front: a 62 px overlap that
covers the Welcome scrollbar and the right edge of "Next" [1090,958 117x63]. The fifth point
"Also keep what I copy?" with its Yes/No choice is below the fold. The board button reads "My…".
Evidence: `E07_welcome_1080.png`.

### 20. Polish
- The focus ring on the welcome toggles is cut on its right side (`E06_step4_focus.png`).
- Help section tabs: a divider is drawn only between "Troubleshoot" and "About" (`A30_help_shortcuts.png`).
- The Panel menu is drawn at x=1548 while the window starts at x=1560: its left border is not
  visible (`A07_menu.png`).
- The editor preview wraps the sample date as "2026-1" / "1-29" (`A22_editor_preview.png`).
- Settings shows Theme "Light" as selected while Windows high contrast is active (`A09_settings.png`).
- Text size dropdown: the current option is marked by a tick only (`A12_textsize_combo.png`); I did
  not test the arrow-key highlight there.
- Ctrl+, in the Main window (config B) did not open Settings; the gear button did.

## 3. Text sizes measured (config A, 225 % scale, physical px)

| Text | Ink height | About CSS px |
|---|---|---|
| Panel shortcut digits "1"…"5" | 17 (digit height) | 7.6 |
| Main sidebar counts "11", "3" | 17 (digit height) | 7.6 |
| Help keycap "Ctrl" | 18 (cap height) | 8 |
| Details labels "Formats", "List" | 19 | 8.4 |
| Panel preview line | 20 (ascender to baseline) | 8.9 |
| "Work · Email replies" location line | 23 incl. descender | 10.2 |
| Panel item title | 26 incl. comma descender | 11.6 |
| Welcome "Step 1 of 5" | 26 incl. descender | 11.6 |

With Windows text size 225 % (B) the Panel digits become 39 px and titles 57 px, so text scales
about 2.3x in the Panel, Main, Settings, editor and fill dialog. What does not scale: icon buttons
(72x72), the Panel width (585 -> 703 only) and the fill dialog's field strip.
Not measured with large text: Help window, pickers, menus, welcome screens.

## 4. What worked well
- High contrast uses a black / white / cyan / green set almost everywhere: body text #ffffff on
  #000000 (21:1), links and "New item" #1aebff (14.4:1), disabled menu rows #3ff23f (14.0:1).
- Focus is always visible in HC: a double cyan outline on buttons, fields, menu rows and toggles
  (`A03_focus.png`, `A08_menu_sel.png`); the dark theme focus ring #2870d4 on #171613 = 3.76:1.
- Selected sidebar item and selected Main row in HC are black on cyan (`A15_nav_selected.png`).
- Light and dark themes: all text sampled is 5.1:1 or better (secondary text #5d5a57 on #fbfaf7 =
  6.56:1; dark #a09e9a on #171613 = 6.77:1); field borders #7c7a76 = 4.10:1.
- "Search settings" found "Text size" in one step; it offers Windows and 100-225 %.
- Settings reflows to a narrow label column at large text and stays usable (`B04_settings.png`);
  the Welcome window shrinks and scrolls on a 1080p screen.
- Segmented choices (Yes/No, Light/Dark, Square/Wheel) mark the selection with an outline plus bold,
  not colour alone; toggles show on/off by knob position, tick and colour.
- Help > Keyboard shortcuts is clear and searchable.
