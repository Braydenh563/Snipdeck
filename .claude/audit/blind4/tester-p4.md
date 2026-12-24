# P4 (low vision) blind test of Snipdeck

Persona: Windows high contrast (HC), 225 % display scale, Windows "Text size", sometimes the app's
dark theme and its own text-size setting. Everything below is from the running app (driver slot 4):
a11y bounds `[x,y WxH]`, measured pixels, WCAG contrast computed from those pixels.
About 115 driver calls. Crops are in `/opt/blind/reports/p4/`.

Sessions run
- A `start sample --hc`
- B `start sample --hc --wintext 225`
- C `start sample --scale 2.25`, then `--dark`, then `--hc --scale 2.25`
- D `start fresh --wipe --scale 2.25` (first run)
- E `start fresh --wintext 150`, then Settings > Text size = 200 %
- H `start sample` (light, 100 %) for focus ring, tags

## 1. Tasks

| Task | Result | Actions | Notes |
|---|---|---|---|
| First run at 225 % (D) | partial | 7 | Welcome window opened *behind* the Main window; step 1's only question is below the fold (issues 1, 2). Steps 2-5 fit. |
| Read panel header / tab strip | partial | 6 | Board name whole at 225 % scale ("Work"), but "Def…" at text 150 %; list tab cut ("Email repl", "ng started") at larger text (issue 6). |
| Symbols tab | partial | 2 | Works; "Characters" tab runs 13 px past the panel edge; preview strip draws over content (issue 13). |
| Colours tab | partial | 2 | Hint text covers the "Values as" drop-down (issue 8). |
| Styled-text picker | found as "Paste as…" in the right-click menu | 2 | 15 entries (UPPERCASE, slug-like-this, …). In HC the hovered entry has no highlight (issue 4). I found no "styled text" tab in the panel; not verified whether one exists elsewhere. |
| Recent | not verified | - | Stayed "0" after pastes; the test build may not see the clipboard. |
| Quick-add box + kind buttons | success with defects | 3 | Labels whole at 225 % scale; buttons shift 3-4 px; in the full editor at text 225 % they shift 65 px and lose labels (issue 7). |
| Paste + message | success | 4 | Toast readable (15:1) but lasts 3.0 s and, at text 225 %, covers 61 % of the list (issue 9). |
| Search + highlight | success | 4 | Highlight sits on the right letters (measured). Only first query word highlighted per text; match hidden behind row buttons (issue 14). |
| Template with a blank left empty | success | 5 | "This field is required", focus moves to the empty field, dialog stays on screen. Good. Position at text 225 % is far from the panel (issue 15). |
| Edit + "More options" | failure at 225 % | 6 | Window *shrinks* 1260x1121 -> 945x855 when More options is opened (issue 3); at text 225 % window stays 608x700 and last line is clipped (issue 10). |
| Right-click menu | success | 2 | Fits, keyboard focus outlined in HC, shortcuts legible (7.2:1). |
| Pinned items | partial | 2 | 2 of 3 shown, both truncated; third behind "+1 more" (issue 12). |
| Main window: toolbar, sidebar, multi-select, Trash | partial | 9 | HC: focused row not distinguishable inside a multi-selection (issue 5); detail-pane toggle shows "on" with no pane (issue 11); Trash shows a Link as Text (issue 17). |
| Settings | partial | 8 | HC: Theme control and drop-down list defects (issues 4, 16). App text size applies at once. |
| Manage lists / boards / tags | partial | 6 | Windows are always 1175 px tall (full screen), row buttons stay 28 px (issue 18). |

Learnability: everything was findable without help except (a) the first-run question, which I only
saw because I scrolled on purpose, and (b) the Welcome window itself, which I only found through
the window list.

## 2. Issues

### 1. First run at 225 %: Welcome window opens behind the Main window - major
- Steps: `start fresh --wipe --scale 2.25`.
- Saw: Main window `[1,20 1918x1175]` is active and covers the whole screen; `frame "Welcome to
  Snipdeck" [1,20 1260x1175]` is entirely underneath it, and the Panel too.
- Evidence: `e_firstrun_full.png` (no Welcome visible); `windows` lists "Welcome to Snipdeck"
  while the Main window is ACTIVE.
- Not verified: whether Windows stacks them the same way (this is the Linux build).

### 2. First run at 225 %: the only question on step 1 is off screen - major
- Steps: as above, bring Welcome to front (step 1 of 5).
- Saw: the page ends inside the paragraph under "Also keep what I copy?"; the Yes/No control is
  not visible. It only appears after scrolling about 173 px (radios "Yes" / "No", "No" checked,
  at y~979). "Next" is reachable without scrolling, so the question is skipped unseen.
- Evidence: `e_welcome1.png` (before), `e_welcome1b.png` (after scrolling).
- Steps 2-5 ("Your shortcuts", "Where the panel sits", "Start-up", "Your first item") fit
  without scrolling: `e_welcome2.png` .. `e_welcome5.png`.

### 3. 225 % scale: Edit item window shrinks when "More options" is opened - major
- Steps: `start sample --hc --scale 2.25`, open an item for editing, click "More options".
- Saw: before `frame "Edit item" [1,74 1260x1121]` (List and More options visible); after
  `945x855`: 315 px narrower, 266 px shorter, the List drop-down and all the new options pushed
  below the fold. The size stayed 945x855 on a second reading.
- Evidence: `g_edit_full_hc.png`, `g_edit_more_hc.png`, `g_edit_more2_hc.png`.
- Not verified: light/dark at 225 %, 100 % scale.

### 4. HC: drop-down lists and the "Paste as" menu show no highlight for the current row - major
- Steps (a): `start sample --hc`, Settings, click "Text size", press Down.
  a11y-focus: `list item "125 %" {focused,selected}`; its row `[1695,775 192x32]` is #000000
  with #f8f8f8 text, identical to its neighbours. Hovering another entry changes nothing either.
  Only the checked entry has a cyan tick.
- Steps (b): `start sample --hc --scale 2.25`, right-click a panel item, "Paste as…": the entry
  under the pointer ("lowercase", a11y `focused,selected`) is pure #000000/#ffffff. After Down,
  "Title Case" gets a cyan (#1aebff) outline - so keyboard focus is shown in menus but hover is
  not, and in combo lists neither is.
- Evidence: `a_dd_focus_hc.png`, `a_textsize_dd_hc.png`, `g_pasteas_hc.png`.

### 5. HC: inside a multi-selection the focused row cannot be told from the other selected rows - major
- Steps: `start sample --hc`, click the second row in Main, Down, Shift+Down twice ("3 selected").
- Saw: three rows filled #1aebff; left-edge and top-edge pixels of the three rows are identical.
  The current row has no ring. In light and dark the focused row does get a ring (#2870d4
  4.62:1 on page; dark #74acff 7.83:1 on page, 5.70:1 on the selected fill).
- Evidence: `a_multisel_hc.png`, compare `c_sel_light.png`, `d_sel_dark.png`.
- Related: with 3 selected the detail pane still shows one item ("Design spec"), not the
  selection; the bulk bar buttons are icon-only at 100 % in HC.

### 6. Larger text: board name and list tab are cut in the Panel header - major
- Steps: `start fresh --wintext 150`. Board button 103 px wide, label 61 px: shows "Def…" for
  "Default". Tab "Getting started" runs under the tab scroll button: shows "Getting starte".
  Panel stays 320x480, Main 1100x720.
- Then Settings > Text size > 200 %: tab is `[49,440 195x52]` while the tab strip starts at
  x=120, so the first 71 px are scrolled away: shows "ng started". Panel still 320x480.
- `start sample --hc --wintext 225`: tab shows "Email repl"; panel 337x500, 2 items visible.
- Evidence: `f_panel_wt150.png`, `f_panel_app200.png`, `b_panel_hc225.png`.

### 7. Text 225 %: icons and row buttons do not scale; editor kind buttons lose labels and jump - major
- Steps: `start sample --hc --wintext 225`.
- Panel header buttons stay `32x32` next to a ~53 px board button; Symbols/Colours tab glyphs
  ~14 px; tab scroll buttons `24x24`; row action buttons `36x36` and kind icons `32x32` while
  Main toolbar buttons are `72x72`; "Open Main window" loses its label (`28x28`); "Keep Panel
  open" disappears. Main: the "New item" label is 7 px wide (button shows only "+").
- New item window `608x700`: unselected kinds are icon-only `42x44` with ~14 px icons. Selecting
  Template moves Code from x=509 to 444 (-65 px), Link 555 -> 490, Image 647 -> 710,
  File 693 -> 756.
- Quick-add in the panel (225 % scale, light) is much better: all four labels whole, shift only
  3-4 px, but the text box jumps up 54 px (y 504 -> 450) when Template adds its hint line
  "Use {field:Name} for a blank to fill in each time."
- Evidence: `b_panel_hc225.png`, `b_main_hc225.png`, `b_newitem_hc225.png`,
  `b_newitem_tpl_hc225.png`, `c_quickadd_light.png`, `c_quickadd_tpl_light.png`.

### 8. 225 % scale: Colours tab hint covers the "Values as" drop-down - major
- Steps: `start sample --scale 2.25`, focus Panel, click the Colours tab.
- Saw: `combo box "Values as" [18,891 270x63]` and
  `label "Click makes a swatch current · Shift+click copies it" [18,918 603x90]` overlap by
  36 px; only the top 27 px of the drop-down is clear.
- Evidence: `c_colours_overlap_light.png`, `c_colours_light.png`.

### 9. Paste message: about 3 s, and at text 225 % it covers most of the Panel list - major (low vision)
- Duration: `start sample --scale 2.25`, click pinned "Thanks, received", screenshot pixel
  polling: toast present from 0.17 s, gone by 3.0-3.2 s -> about 3 s for
  "Pasted “Thanks, received” into Mail". Measured once. I found no setting for it.
- Contrast is good: dark theme #171613 on #ebe9e7 15.1:1; HC white on black.
- Cover: at `--hc --wintext 225` the toast is `[48,619 313x122]`, three lines, over a list area
  of 201 px (61 %): item 2 fully hidden. Its close "x" is ~12 px.
  At 225 % scale the toast is a strip `[0,0 603x90]` at the top-left screen corner, over the Main
  window's board switcher.
- Evidence: `b_paste_toast_hc225.png`, `c_paste_toast_light.png`, `d_toast_dark.png`.

### 10. Text 225 %: editor does not grow, More options opens out of sight, last line clipped - major
- Steps: `start sample --hc --wintext 225`, hover row 1, click Edit.
- Saw: `frame "Edit item" [1311,202 608x700]` on a 1920x1200 screen; no Title field in view (it
  is under More options) and "List" is cut by the footer. Clicking "More options" changes only
  the chevron; window still 608x700. Scrolled to the end, the hint ending "…Turn it on in
  Settings, under Typing." is clipped by the footer. "Text tools Find and replace, change the …"
  is truncated. Escape did not close the editor; I had to click Cancel.
- Evidence: `b_edit_hc225.png`, `b_edit_more_hc225.png`, `b_edit_more2_hc225.png`.

### 11. Detail-pane toggle shows "on" while no pane is shown; sidebar collapses to look-alike icons - minor
- Steps: `start sample --hc --wintext 225` (also `--scale 2.25`, `--wintext 150`).
- Saw: `toggle button "Detail pane" {pressed}` drawn filled, but there is no detail pane.
  Main stays 1100x810 at text 225 % although the screen is 1920x1200. Sidebar becomes a 108 px
  icon rail: three identical folder icons for the three lists; Undo/Redo leave the toolbar.
- Expanded sidebar (overlay with scrim): "Add list"/"Manage lists" are `54x54` in a 44 px header
  and overlap the neighbouring rows by ~3 px.
- Evidence: `b_main_hc225.png`, `b_main_expanded_hc225.png`, `c_full_225_half.png`.

### 12. Pinned strip: names cut, third item hidden - minor
- 225 % scale: chips 222 px show "Thanks, r…", "Home ad…"; the Panel is 639 px = 284 logical
  px wide, narrower than the 320 px it has at 100 %.
- Text 225 %: chips 96 px show "Tha…", "Hom…" while "+1 more" takes 120 px.
- "+1 more" opens a popup with "Retry helper"; in dark the popup (#201e1b) is 1.09:1 against the
  page (#171613), so its edge is nearly invisible.
- Evidence: `c_panel_light.png`, `b_panel_hc225.png`, `d_pinned_more_dark.png`.

### 13. Symbols tab at 225 %: tab past the edge, preview drawn over the content - minor
- Steps: `start sample --scale 2.25`, focus Panel, click Symbols.
- Saw: `page tab "Characters" [472,306 180x72]` ends at x=652, panel is 639 wide. Placeholder
  "Search emoji, kaomoji, icons, charact…" truncated. The "Selected symbol" strip
  `[0,900 639x108]` draws the large emoji across the divider line and hides the ICONS row.
  (One emoji renders as a "01F AEB" box: probably a font of this Linux build, not counted.)
- Evidence: `c_symbols_light.png`, `c_symbols_bottom_light.png`.

### 14. Search highlighting gaps - minor
- Steps: `start sample --scale 2.25`, Main, search `the off`.
  Title "Out of **off**ice" highlighted; body "…please call **the** office." highlights "the" but
  not the "off" in "office". The suggestion drop-down covers the "Search results" heading.
- Panel search `ice`: highlight measured at x 236-276 ("ice" of Invoice) and 218-256 (Office):
  correct letters. But on the selected/hovered row the body is cut to 184 px by the row buttons
  ("…er that invo…"), so the match is hidden exactly on the row you are on.
- Highlight colours fine: #171613 on #74acff; HC black on #1aebff.
- Evidence: `c_search_light.png`, `c_panel_search_light.png`, `c_panel_hl_light.png`,
  `g_panel_hl_hc.png`.

### 15. Text 225 %: "Fill in template" opens in the far corner - minor
- Steps: `start sample --hc --wintext 225`, click "Invoice reminder" in the Panel.
- Saw: Panel at `[36,350 337x500]`, dialog at `[1312,603 608x597]`: about 940 px to the right,
  bottom edge exactly at y=1200. At 225 % scale it opens beside the panel (`[639,0 990x801]`),
  which is right. The dialog's Close is `28x28`; the warning icon is ~14 px.
- Evidence: `b_fill_hc225.png`, `b_fill_err_hc225.png`, `g_fill_full_hc.png`.

### 16. HC: Settings > Theme shows nothing selected, looks enabled, and confirms a change that does not happen - minor
- Steps: `start sample --hc`, Settings.
- Saw: "Windows | Light | Dark" all white on black, none marked; a11y: three radio buttons
  `{checkable}`, none checked. The reason ("High contrast (from Windows)") exists only as an
  a11y description. Clicking "Light" shows the toast "Theme: Light"; nothing changes.
- Evidence: `a_settings_hc.png`, `a_theme_click_hc.png`.

### 17. Trash shows a Link item as Text - minor
- Steps: `start sample --hc`, select three rows including "Design spec", Delete (toast "Moved 3
  items to the Trash  Undo"), open Trash.
- Saw: "Design spec" is a Link in its list (link icon, monospace URL); in Trash it has the "T"
  icon, a11y description "Text", and the URL is no longer monospace.
- Evidence: `a_trash_hc.png`, `a_delete_toast_hc.png`.

### 18. Manage boards / Manage lists / Tags windows are always full screen height - minor
- Steps: `start sample`, open Tags: `frame "Tags" [1518,20 360x1175]` at 100 % with one tag;
  "Close" at y~1151, about 1000 px below the content.
- Steps: `start fresh --wintext 150`, Text size 200 %, board menu > "Manage boards…":
  `[373,20 424x1175]`; "Manage lists": `[373,20 420x1175]`. Six icon-only row buttons stay
  `28x28`; the subtitle is cut ("2 lists · 5…"). Disabled "move up" arrow #8e8b88 on #ebe9e7 =
  2.8:1 vs enabled 5.1:1.
- "Edit list" `[373,310 460x854]` fits; its colour swatches (56x56) have no visible names.
- Evidence: `h_tags_window_light.png`, `f_manage_boards_top.png`, `f_manage_lists_top.png`,
  `f_edit_list_app200.png`.

### 19. Panel: selected row and hovered row have the same fill - minor
- Light: selected #ebe9e7, hovered #ebe9e7 (1.16:1 vs page #fbfaf7); only a 6 px bar #048484
  marks the selection. Dark: both #201e1b on #171613 (1.09:1), bar #59bdbd.
- Main is different and better: selected #d0e3fe + 4 px bar #2870d4 (light, 1.25:1 fill);
  #05306a (dark, 1.37:1). Teal in the Panel, blue in Main for the same state.
- HC: Panel selected = 5 px cyan border; Main selected = full cyan fill.
- Evidence: `c_panel_light.png`, `d_full_dark_half.png`, `g_panel_hl_hc.png`.

### 20. Tooltips repeat fully visible text and cover the next row or the bulk-action bar - minor
- Steps: `start sample --scale 2.25`, select several rows, rest the pointer on a row.
- Saw: tooltip `[953,1028 535x90]` with the same title and body, on top of the bulk bar's
  "Move to list…", "Tag", "Pin". In every session a row tooltip hid the next row's title.
- Evidence: `c_sel_light.png`, `a_main_hc.png`, `b_main_hc225.png`.

### 21. Smaller items - polish
- HC placeholder is #ffffff, same as typed text ("For example ;sig"): `b_edit_more2_hc225.png`.
- Quick-add placeholder "Add an item… (Enter to save, Shift+Ente…" loses its hint at 225 %:
  `c_quickadd_light.png`.
- "Home address" preview shows "12 Harbour Street…" with free width left (cut at the line
  break): `a_main_hc.png`.
- Board-menu tick ~10 px at text 200 %: `f_boardmenu_app200.png`.
- Settings (dark): "Docked Panel uses the full edge" and "Open a docked Panel by" look enabled
  while "Dock to" is "Floating": `i_settings_dark225.png`.
- At 225 % scale the Panel starts completely hidden behind the Main window: `c_full_225_half.png`.

## 3. Measured contrast summary

| Element | Light | Dark | HC |
|---|---|---|---|
| Body text on page | #171613/#fbfaf7 17.5 | #ebe9e7/#171613 13.7-15.8 | 21 |
| Secondary / placeholder | #5d5a57 6.2-6.7 | #a09e9a 6.2-7.2 | 21 (same as text) |
| Disabled icon (Undo) | #898784 3.2 | #74726e 4.0 | #3ff23f 14.0 |
| Focus ring | #2870d4 4.35 (2 px) | #74acff 7.8 | #1aebff 14.4 |
| Selected row vs page (Main) | 1.25 + bar 4.6 | 1.37 | cyan fill 14.4 |
| Selected row vs page (Panel) | 1.16 (= hover) | 1.09 (= hover) | cyan border |
| Hover row vs page | 1.16 | 1.09 | no change |
| Selected segment / pressed toggle | 4.62 | 4.62 | 14.4 |
| Menu hover | not measured | 1.18 | none (issue 4) |
| Off toggle | not measured | #7c7a76 4.5 | not measured |
| Tag chip | #5d5a57/#ebe9e7 5.7; chip vs selected row 1.08 | not measured | not measured |
| Toast | not measured | 15.1 | 21 |

Text at 100 %: title cap height 9 px (~13 px font); meta line and tag chip ~11 px font.

## 4. Worked well
- HC palette is consistent: black/white, cyan for selection and focus, green for disabled.
- Text contrast is 6:1 or better everywhere I measured in light and dark.
- Template dialog: "This field is required" under the right field, focus moves there, the
  preview shrinks (147 -> 107 px) so the window stays on screen.
- Search highlight sits on the right letters; Settings search ("text size") works.
- Context menu fits at 225 %, shortcuts readable (7.2:1), keyboard focus outlined in HC.
- App text size applies at once; Settings fits at 225 % (`[1,20 1440x1175]`).
- Welcome steps 2-5 fit at 225 %.

## 5. Not verified
- Anything on real Windows (stacking order of Welcome, real HC colours, tray, global hotkeys).
- Recent (clipboard), image/file kinds, file dialogs.
- Tag chips and toggles in dark/HC; app text size above 200 %.
- Toast duration measured once (pixel polling); the container clock looked unreliable.
