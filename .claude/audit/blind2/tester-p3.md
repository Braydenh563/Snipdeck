# P3 report: low vision, Windows high-contrast (black), 225 % scale, large text

Slot 3. About 185 driver calls. Evidence crops are in `/opt/blind/reports/p3/`.

**Units.** "px" = screen pixels of the screenshot. "CSS px" = px / 2.25 (so 54 px = 24 CSS px).
A11y lines are quoted as the driver printed them (`[x,y WxH]` in px). Contrast = WCAG relative-luminance
ratio between the two sampled colours given.

**Configurations run**
- A `start sample --hc --scale 2.25 --screen 3840x2160` (main)
- B A + `--wintext 225`
- C `start sample --scale 2.25 --screen 1920x1080` (light) and the same with `--dark`
- D inside A (and again inside E): Settings > Appearance > Text size > "225 %"
- E `start fresh --wipe --hc --scale 2.25 --screen 3840x2160`

**Not verified / limits**
- Nothing here was seen on real Windows; the HC colours are whatever the test build maps them to.
- "User guide" (Help menu and F1) produced no window and no message; probably an external viewer. Not tested.
- I did not test the Wheel colour picker, tags, import, the picker window, or the Commands palette.
- Closing the Panel quit the app (brief says this can happen), so "hide and re-show the Panel" was not testable;
  I restarted instead.
- Whether the dialog shrink in issues 1 and 2 also happens without `--scale 2.25` was not checked.
- Each shrink (issues 1, 2) was seen once; I did not repeat them.

---

## 1. Tasks

| # | Task | Result | Calls | Notes |
|---|------|--------|-------|-------|
| 1 | Find and read the Panel (A) | partial | 4 | It is the window that opens. Titles are readable (white on black 21:1). Body lines are cut to 1 line ("Thanks for...", "I'm away until Monday with li..."), pinned chips to "Thanks...", "Home ...", second tab to "Ad". Footer shows "Pastes into Mail" though the a11y name is "Pastes into Mail · New message". |
| 2 | Paste a snippet through the Panel | success | 3 | Click on a row: Panel goes away and a toast "Pasted into Mail" appears (black on white, 21:1). Toast was gone when I looked again about 2 s later; I could not time it more exactly. |
| 3 | Search; is the match readable | partial | 5 | Ctrl+F works, "1 match in all boards". The highlighted match is garbled (issue 3) and the suggestion popup covers the count and the top of the result (issue 4). |
| 4 | Main window: row, toolbar, sidebar | success | 6 | Found by the last icon in the Panel footer (a11y "Open Main window"); the icon alone did not tell me that. Rows, sidebar and Details read well. Five toolbar buttons are icon-only; tooltip "Commands (Ctrl+K)" is readable. |
| 5 | Open an item's editor | partial | 6 | Pencil on the selected row. Readable. Clicking "More options" made the window smaller and pushed the options off-screen (issue 2). |
| 6 | Template with fields | partial | 5 | Enter on "Invoice reminder" opens "Fill in template"; live preview is good. After Ctrl+Enter with a field empty the dialog shrinks and the error text is cut off (issue 1). Completed the paste after typing the second field. |
| 7 | Symbols and Colours tabs | partial | 4 | Both found (smiley and palette icons, no text). Symbols: last category tab clipped, emoji look blocky, one tofu. Colours: "HEX" box and hint line cut (issues 9, 10). |
| 8 | Settings: text size / theme | success, with a catch | 8 | Sidebar "Settings" > Appearance > "Text size" (Windows, 100 % ... 225 %). Main, Settings and editor change at once; the Panel does not until restart (issue 5). Theme shows "Light" selected while everything is high-contrast black (issue 12). |
| 9 | Help | partial | 6 | Help button opens a menu; "Keyboard shortcuts" (Ctrl+/) opens a readable Help window with Troubleshoot / About / Shortcuts / Tips. "User guide" and F1 did nothing visible here. |
| E | First run | success | 8 | "Welcome to Snipdeck", "Step 1 of 5" ... "Step 5 of 5", all readable at 21:1, window 1260x1373 px fits. Keyboard focus starts in the Panel behind it, not in the Welcome window (issue 15). |

Learnability: Panel, paste, search, Settings and text size I could find alone. The Main window button and the
Symbols/Colours tabs are unlabeled icons I only identified through the a11y names. A low-vision user gets no
visible text for them unless a tooltip appears (I only checked the tooltip on the Main toolbar).

---

## 2. Issues

### 1. Fill-in dialog shrinks after a failed Ctrl+Enter; the required-field message is cut off
Severity: major.
Steps: `start sample --hc --scale 2.25 --screen 3840x2160`; press Down, Return (opens "Fill in template" for
"Invoice reminder"); type `Dana`; press Ctrl+Return.
Saw: before, `windows` reported `w=990 h=801 title="Fill in template"`; after, `w=720 h=518` (320x230 CSS px).
The "Name" field scrolled out of view. The "Number" field is cut in half by the "Preview" heading. The a11y
tree says `entry "Number, Required" desc="This field is required" [321,841 621x108]` but "Preview" starts at
`[321,895 648x36]`, so the lower 54 px of the field, where the message would be, is hidden. No text
"This field is required" is visible anywhere in the crop.
Evidence: `A03-fill-dialog.png` (before), `A04-fill-required.png`, `A05-fill-typed.png` (after).

### 2. Editor window shrinks when "More options" is opened; the options land below the fold
Severity: major.
Steps: A; click "Open Main window" (Panel footer, 2104,1583); click row "Out of office"; click its pencil
("Edit"); click "More options  Title, colour, tags, trigger, privacy".
Saw: `windows` went from `w=1260 h=1103 title="Edit item"` to `w=945 h=855` (420x380 CSS px). "List" and
"More options" disappeared from the a11y tree and from view; "Text tools" description is now cut to
"Find and replace, change the text, font, line num...". I had to scroll 15 notches to reach "Privacy",
"Pasting", "Trigger". The screen is 3840x2160, so there was room.
Evidence: `A15-editor.png`, `A16-editor-more.png`, `A17-editor-more-scrolled.png`.
Also noted, not verified further: Escape did not close the editor afterwards (focus was on the window frame).

### 3. Search match highlight is drawn offset from the text ("MMeetng follow-up")
Severity: major (the match is the thing I am trying to read).
Steps: A; Ctrl+F; type `meet`; Escape once (closes the suggestion popup).
Saw: the title "Meeting follow-up" has a cyan block with black "Meet" that starts about 10 px (4.4 CSS px) to
the right of the white text: title label `[1735,864 243x45]`, cyan block from x=1745 to x=1812. The white "M"
sticks out on the left and the "i" is covered, so it reads "MMeetng follow-up".
Colours inside the block are fine: #000000 on #1aebff = 14.37:1.
Evidence: `A09-search-highlight.png` (3x zoom), `A10-search-after-esc.png`.

### 4. Search suggestions popup covers the match count and the top of the first result
Severity: minor.
Steps: A; Ctrl+F; type `meet`.
Saw: `list box "Search suggestions" [1578,787 285x94]` (one item "meeting") lies over
`label "1 match in all boards" [1578,792 549x45]` (hidden on the left) and over the first result that
starts at y=855. The search box is only 285 px (127 CSS px) wide while "Close Esc" takes 249 px.
In the result row, body and breadcrumb are cut to "Following ..." and "Work · E..." (label width 153 px).
Evidence: `A08-search.png`.

### 5. The app's Text size setting does not reach the Panel until restart
Severity: major.
Steps: `start fresh --wipe --hc --scale 2.25 --screen 3840x2160`; Next x4, "Get started"; Panel "More" (...)
> "Settings…"; Appearance > Text size > "225 %".
Saw: Settings resized at once (`w=1440 h=1710` to `w=1721 h=1215`) and its text grew. The Panel did not:
before and after, `label "Click me to paste" [459,774 231x45]` and the frame stays `585x1080`.
After `start fresh --hc --scale 2.25 --screen 3840x2160` (no wipe) the Panel is large:
`label "Click me to paste" [175,337 517x101]`, frame `720x1125`.
Same in A with the Main window open: Main relaid out, Panel title stayed `[1735,864 227x45]`.
"Changes apply at once." is the text at the top of Settings.
Evidence: `D03-panel-225.png` (unchanged Panel), `D06-panel-app-textsize225-after-restart.png`.
Not verified: whether closing and re-showing the Panel (without quitting) is enough.

### 6. At 225 % text the Panel shows about two items and drops controls without a hint
Severity: major.
Steps: B (`... --wintext 225`), or D after restart.
Saw: Panel is `703x1125` px (312x500 CSS px) on a 3840x2160 screen. Visible: 2 full rows, a sliver of a
third. Titles cut: "Thanks, receiv...", "Invoice remin..."; pinned chips cut to "Tha...", "Ho..."; tab
"Email replie" is clipped by the scroll button. The toggle `"Keep Panel open"` is no longer in the a11y tree
or on screen (present in A at `[1920,603 72x72]`). In D the second list tab ("Snippets") is gone from view
too; only the 54x54 px "Scroll right" button leads to it. Toolbar buttons stay 72x72 px with unchanged
glyphs next to text whose title label is now 101 px tall. In D after restart the Panel opened at
`x=0 y=0` (top-left corner) and was not the active window.
Evidence: `B01-panel-wintext225.png`, `D06-panel-app-textsize225-after-restart.png` (both shown at 50 %).

### 7. At 225 % text the Main window sidebar collapses to look-alike icons
Severity: major.
Steps: B, then "Open Main window"; or A + Text size 225 %.
Saw: sidebar width goes from 522 px to 243 px and shows icons only, although the window (2475 px) leaves
about 1360 px of the screen unused. The three lists "Email replies", "Addresses", "Code" are three identical
folder icons; "Manage lists" and "Settings" are two identical gears. The third folder is cut off by the
Settings button (`list item "Code" [19,1462 207x119]`, `push button "Settings" [51,1541 141x141]`).
"Hide Panel", "Undo", "Redo" leave the toolbar and the Details panel disappears. "New item" becomes a bare
"+" (`label "" [2415,54 15x119]`).
Row kind icons do not grow: box 72x72 px with a glyph about 22 px tall beside a title about 57 px tall.
Evidence: `B02-main-wintext225.png`, `D04-main-225.png`, `D05-main-225-sidebar-icons.png`, `B03-kind-icon-small.png`.

### 8. Squashed outlines drawn across the last visible row of every list
Severity: minor (looks broken; strikes through text in the Main window).
Steps: A (Panel as it opens); also Main window, B, C light and dark.
Saw: under the last partly visible row there are two flat, nested white outlines about 20 px high in total
(Panel y=1455 to 1475). In the Main window they run through the title "Retry helper" like a strike-through.
In the Panel the fifth row is cut: `list item "Design spec..." [1578,1404 549x126]` but the list ends at
y=1476 where `push button "New item in Email replies" [1578,1476 549x63]` begins.
Evidence: `A02-row5-clip.png`, `A13-main-list-bottom.png`, `C01-panel-light.png`.

### 9. Symbols tab: clipped category tab, clipped Icons row, blocky emoji
Severity: minor.
Steps: A; click the smiley tab ("Symbols").
Saw: `page tab "Characters" [2032,846 180x72]` ends at x=2212 but the Panel ends at x=2145; on screen it
reads "Charac" with no scroll arrow. Placeholder is cut: "Search emoji, kaomoji, icons, cha...".
"ICONS" row starts at y=1422 and the list ends at y=1440, so no icon is visible; a large preview of the
selected emoji is drawn across the divider line at the bottom left instead. Emoji are low-resolution
bitmaps scaled up (visible pixel steps at 54x54 px), and "cracking face" renders as a box with "01FAE8"
(may be a font missing only in this build).
Evidence: `A22-symbols.png`, `A23-symbols-preview-overlap.png`, `A24-symbols-pixelated.png`.

### 10. Colours tab: value-format box and hint line are cut off
Severity: minor.
Steps: A; click the palette tab ("Colours").
Saw: `combo box "Values as" [1578,1431 270x63]` overlaps `label "Click makes a swatch current · Shift+click
copies it" [1578,1476 549x72]` by 18 px; the bottom edge of the "HEX" box is missing. The hint reads
"Click makes a swatch current · Shift+click c...". The alpha slider thumb hangs past the right end of its track.
Evidence: `A25-colours.png`, `A26-colours-clipped.png`.

### 11. Selected option in segmented controls is only a hairline outline plus bold
Severity: minor (major for my persona in Settings and first run).
Steps: A; Main window > Settings; look at "Theme" (Windows / Light / Dark). Also E step 1 "Yes / No",
Colours "Square / Wheel", Help "Troubleshoot / About / Shortcuts / Tips".
Saw: the chosen segment has the same black fill and white text as the others; the only marks are bold text
and an outline that measures 1 to 3 px (about 1 CSS px) on a pixel row through the control. Elsewhere the
selected state is a solid cyan fill (editor "Kind: Text", sidebar "All items", Main list row), so the
weak one reads as "not selected".
Evidence: `A19-theme-segment.png`, `A18-settings.png`, `E01-welcome-step1.png`.

### 12. Theme shows "Light" while the app is in high-contrast black; no word about high contrast
Severity: minor.
Steps: A; Settings > Appearance.
Saw: `radio button "Light" ... {checkable,checked}` while every surface is #000000. The description is
"Windows follows your Windows light or dark setting." Nothing says the Windows contrast theme is in charge.
"Accent colour" shows "Blue" while the accent on screen is cyan #1aebff.
Evidence: `A18-settings.png`.

### 13. Selected row looks different in the Panel and the Main window; two cyan rings at once in search
Severity: polish.
Steps: A; compare the Panel's first row with a clicked row in the Main window; then Ctrl+F, type `meet`, Escape.
Saw: Panel selection = 4 px cyan outline on black; Main selection = solid #1aebff fill with black text
(14.37:1). Both are easy to see. In search, the search box and the first result both carry a cyan ring, so
I could not tell which one had the keyboard (`a11y-focus` says the entry).
Before any click in the Main window no row is marked, yet Details already shows "Thanks, received".
Evidence: `A01-panel.png`, `A14-main-row-selected-tooltip.png`, `A10-search-after-esc.png`.

### 14. Settings opens partly off-screen and gets shorter when text gets bigger
Severity: minor.
Steps: E, finish the welcome, Panel "More" > "Settings…".
Saw: `x=879 y=465 w=1440 h=1710`; bottom edge at y=2175 on a 2160 px screen (15 px off; no taskbar in this
build, so on Windows more would be covered). After Text size 225 % the window is `w=1721 h=1215`
(540 CSS px high) and shows 2 to 3 settings per screen; labels wrap to three lines ("Show or / hide the /
panel"). In C the Main window is `y=40 h=1055` on a 1080 px screen (15 px off) and the Panel is exactly 1080 px high.
Evidence: `D01-settings-225.png`, `C03-main-dark-1080.png`.

### 15. First run: keyboard focus starts in the Panel, not in the Welcome window
Severity: minor.
Steps: E.
Saw: `windows` lists `title="Welcome to Snipdeck"` without ACTIVE and `title="Snipdeck" ACTIVE`; the a11y
tree has `frame "Snipdeck" ... {active}` with `list box "Item list" {focusable,focused}`. Typing would go to
the Panel behind the welcome.
Step 3 "Where the panel sits": the two choices are very unequal, `radio button "Floating" [1344,698 268x423]`
and `radio button "Docked to the right" [1639,698 829x423]`; the "Floating" text wraps to three lines and
the docked picture shows a large square rather than a thin strip.
Evidence: `E02-welcome-step3.png`.

### 16. Dark theme: disabled Undo/Redo at 2.31:1; selected sidebar row fill at about 1.4:1
Severity: polish.
Steps: `start sample --scale 2.25 --screen 1920x1080 --dark`; open the Main window.
Saw: Undo icon #504e4b on #110f0d = 2.31:1 (disabled, so exempt, but close to invisible for me).
Selected "All items" fill #05306a against sidebar #110f0d is about 1.4:1; the left bar and the text
(#ebe9e7 on #05306a = 10.59:1) carry the state.
Light theme Panel: selected and hovered rows share fill #ebe9e7 (1.17:1 against #fbfaf7); the selected one
adds a teal bar #048484.
Evidence: `C03-main-dark-1080.png`, `C01-panel-light.png`.

### 17. Help: "User guide" and F1 give no feedback; odd separator in the Help tabs
Severity: polish (could not test the guide itself here).
Steps: A; open Main window; click "Help"; press Return on "User guide" (also F1).
Saw: the menu closed and nothing else changed: `windows` still lists only "Snipdeck" and
"All items - Work - Snipdeck", `log` is empty, no toast. In the Help window (Ctrl+/) a "|" separator is
drawn only between "Troubleshoot" and "About".
Evidence: `A27-help-menu.png`, `A29-help-window.png`.

---

## 3. Measurements that passed

High contrast (A):
- Text: #ffffff on #000000 = 21:1 for titles, body, breadcrumbs, counts, footer, Details, Settings, Help,
  Welcome. Links/actions "+1 more", "New item": #1aebff on #000000 = 14.37:1. Selected rows and the toggled
  toolbar button: #000000 on #1aebff = 14.37:1. Disabled "Undo"/"Redo" and disabled menu items
  ("Nothing to undo", "Paste stack (mark items)"): #3ff23f on #000000 = 13.98:1, clearly a different colour
  (`E04-panel-more-menu.png`, `A12-main-toolbar.png`).
- Focus ring: #1aebff on #000000 = 14.37:1, about 4 px wide plus an inner line (search box, editor
  "Content", fill-in fields, menu item after pressing Down, `A28-help-menu-down.png`).
- No grey or low-contrast surfaces found; every button and card has a white outline. Placeholder text is
  also #ffffff, so a placeholder ("For example ;sig") looks the same as a typed value.
- Targets: nothing below 24 CSS px. Smallest are 54x54 px = 24x24 CSS px ("Scroll right", "Add list",
  "Manage lists", the "?" help buttons, "Clear the shortcut"); typical buttons are 72x72 px (32 CSS px);
  row buttons 72x72 px, 81x81 px at 225 % text.
- Toggles: off = white outline with knob left; on = cyan fill with a check (`E03-welcome-step4.png`).

Light (C): body #5d5a57 on #fbfaf7 = 6.56:1; on selected #ebe9e7 = 5.66:1; links #195ab3 = 6.0 to 6.4:1;
kind glyph #7e5403 on #f8ddb8 = 5.08:1.
Dark (C): title #ebe9e7 on #171613 = 14.94:1; body #a09e9a = 6.77:1; links #abcdfe = 11.1 to 11.7:1;
count on selected row #a09e9a on #05306a = 4.80:1.

## 4. Worked well
- The high-contrast rendering is consistent: pure black, white, one cyan accent, green for disabled.
- "Fill in template" before the shrink: big fields, "Required" beside each label, live "Preview", "Ctrl Enter Paste" hint.
- Toast "Pasted into Mail" is plain and high contrast.
- Text size has its own setting with seven steps up to 225 % and Settings, Main and editor reflow without overlap.
- With Windows text size (B) the Panel does follow it at start.
- Help > Shortcuts is a clean two-column list with a search box; key caps are outlined and readable.
- Welcome screens fit, wrap properly and use 21:1 text.
