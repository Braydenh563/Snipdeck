# Blind usability round 5

Base `claude/compassionate-pascal-pod8ux` at dfa50fd. Report only; no code changed.

## Method

- Same harness as rounds 1 to 4 (`blind1/harness-brief.md`, `blind1/harness-drive.txt`): the dev
  build on Linux under Xvfb + openbox, driven with xdotool, measured with ImageMagick and the
  AT-SPI tree. One local test-only patch (not committed) lets the non-Windows build take high
  contrast and the Windows text size from the environment. Screen 1920x1200.
- Four testers, each a subagent that saw only the app, the brief and its goal-based task list
  (`blind5/harness-personas.md`): P1 keyboard-only sighted, P2 screen reader (keyboard, AT-SPI
  tree only), P3 low vision (high contrast, 225 % scale, text size), P4 first-time mouse user.
  At most two ran at once. The testers ran on Fable, as the owner asked. Their raw reports are
  `blind5/tester-p1.md` to `tester-p4.md`.
- The coordinator repeated every finding below in its own instance and gives its own
  measurement. Tester findings that were not repeated, or did not reproduce, are left out
  (listed at the end).
- Limits: Linux AT-SPI, not Windows UIA; unoptimised build. Not reported, as instructed: menus
  and dropdowns clipped at the window edge on Linux; reader focus staying on the list container
  instead of the row (H5); menus exposed as `list box` / `list item` (Slint 1.18.1 has no menu
  role).

## Status of blind 4's findings

| Blind 4 | Result | Measurement |
|---|---|---|
| H1 Panel list jumps to top after edit | Fixed | Panel scrolled to the end, hover-Edit "Design spec" [52,648], save: rows unchanged, edited row `selected`, focus on Item list. |
| H2 Delete removes another card in a pinned Panel | **Still open, re-verified**, narrower (M14 below) | Click row 4 right after pressing "Keep Panel open", Delete: row 1 goes. |
| H3 list tab not brought into view | Fixed | All lists > Code: `page tab "Code" [198,424 46x32] {selected}`, ends before "Scroll left" (x=248). |
| H4 Delete board | Mostly fixed (M9 below) | Tab order is name, colour, icon, Cancel, Save, Delete board. A board with items asks "Delete board Personal?" with focus on Cancel; the board goes to Trash; toast with Undo. Left: focus is lost afterwards, an empty board is deleted without a question. |
| M1 menus | Partly fixed; **rest still open, re-verified** (M1 below) | Item menu: Menu key focuses row 1 "Use"; Right opens "Paste as" on "Plain text"; Escape goes back one level, then to the Item list. Still open: Escape from the More and Board menus; More > Help / Window. |
| M2 selected, hovered, focused rows | High contrast fixed; **light theme still open, re-verified** (M2 below) | HC Panel: selected row has a 2 px (26,235,255) border, others 1 px white. HC Main: the cursor row is filled white. Light: selected = hovered = (235,233,231). |
| M3 Enter on a quick-box button | Fixed | Enter on Cancel cancels. |
| M4 Welcome "?" buttons | Fixed | The buttons are gone. |
| M5 Styles text lost on tab switch | Fixed | "Hello world" is kept. |
| M6 parts of the Panel not reachable | Partly fixed; **rest still open, re-verified** (M3 below) | Symbols kind row is now a Tab stop. Tab strip ends and the Symbols / Colours tabs are not. |
| M7 sidebar cursor invisible to a reader | **Still open, re-verified** (M4 below) | Ring on "Recent", tree focus on `list box "Navigation"`, `selected` stays on "All items". |
| M8 Code Tab trap | Fixed | `entry "Content" desc="Tab indents. Press Esc, then Tab, to leave the field."` |
| M9 Welcome at 225 % | Mostly fixed (L15, M7 below) | The step scrolls: radio "No" [626,983 549x54] comes into view on Tab. |
| M10 Settings search and language | Fixed | Search "language", switch to Español: the "Idioma" row stays, focus stays on the dropdown. |
| M11 dropdowns expose no value | **Still open, re-verified** (M5 below) | `combo box "Language" [1691,380 200x28] {focusable}`, no value, no expanded state. |
| M12 Edit window shrinks at 225 % | **Still open, re-verified** (M6 below) | 1260x1121 before "More options", 945x855 after. |
| L1 board button "Def…" | Fixed | `push button "Board: Default" [1428,388 83x32]`, label whole. |
| L2 "+N more" pins | Mostly fixed | Three pins: three chips [52 / 156 / 261,460 98x28]. Four pins: two chips and "+2 more" [298,460 62x28]. |
| L3 Panel and Main item menus differ | **Still open, re-verified** (L1 below) | See L1. |
| L4 German leftovers | Fixed | "Nichts zum Rückgängigmachen". |
| L5 key names half translated | **Still open, re-verified** (L2 below) | "Seitenleiste einklappen (Ctrl+B)", "Befehle (Ctrl+K)" next to "Leertaste". |
| L6 Welcome Escape | Fixed | Escape on step 3 stays on step 3. |
| L7 Trash first Down | Fixed | First Down marks row 1. |
| L8 Code reads as Text in Trash | Fixed | "Retry helper" `desc="Code"`. |
| L9 Colours: typing does not replace | **Still open, re-verified** (M8 below) | "#ff8800#2870d4". |
| L10 toast covers the new row | Fixed | Toast [56,724 296x48], new row [52,650 304x56]. |
| L11 Jump to a section | Fixed | Focus on `radio button "Panel"`, the section's first setting. |
| L12 Symbols kind row past the edge | **Still open, re-verified** (L3 below) | `page tab "Styles" [336,536 52x32]`, Panel edge at 364. |
| L13 selection after Undo | Fixed | Delete row 1, Ctrl+Z: restored row 1 is `selected`. |
| L14 no way back to the Panel from Main | **Still open, re-verified** (L4 below) | Main toolbar: Board, Collapse sidebar, Undo, Redo, Commands, View, Detail pane, New item. |
| L15 high contrast Theme radios | Fixed | Panel desc "High contrast (from Windows)", radios read only. |
| L16 Colours hint overlap at 225 % | Fixed | The tab scrolls: `combo box "Values as" [18,855 270x63]` ends at y=918, where the hint [18,918 603x90] starts. |

## Findings

No critical findings. 2 high, 14 medium, 17 low.

### High

**H1. Keyboard focus is dropped after several actions; arrows then do nothing and Tab starts again from the top.**
Each case ends with AT-SPI "no focused element exposed":
- Paste stack "Clear" (`start sample`, add an item to the stack, Tab to "Clear" [311,784 45x24],
  Enter): the bar goes, no toast, Down does nothing, next Tab = "Board: Work".
- Settings > Backups, "Delete the newest backup" (Enter, Enter on "Press again to delete … for
  good"): no toast, next Tab = "Search settings".
- Settings > Backups, "Restore…", then Cancel in the preview: Escape then does not close
  Settings; next Tab = "Search settings".
- Manage boards [1500,40 420x1175]: on open, after the Edit board dialog closes, and after a
  board is deleted.
Fix: after a control removes itself, move focus to the nearest surviving control (the list, the
next backup row, the row's Restore button, the next board row); give Manage boards an initial
focus.
Area: `panel.slint` (stack bar), `settings.slint` + `controller/settings_ctl.rs` (backups),
`board_manager.slint` + `controller/main_ctl/boards.rs`.

**H2. Windows Text size 225 %: the Panel shows no items until three hints are dismissed.**
Repro: `start sample --wintext 225`.
Measured: Panel 337x500; hint strip `panel "To paste several items in order…" [36,544 337x184]`;
`list box "Item list" [36,728 337x74]` of which `list box "Items" [40,728 329x17]` (17 px) and the
"New item" button [44,745 321x53]. "Dismiss this hint" [315,609 54x54] brings the next hint, same
size, twice more; after the third the list is [36,544 337x258]. Pinned chips read "Tha…",
"Hom…".
Fix: cap the hint strip (one line with "more", or at most a quarter of the Panel); show one hint
per session; let the Panel grow with the text size.
Area: `crates/snipdeck-ui/ui/panel.slint` (hint strip), `hint_texts.slint`, `controller/hint_ctl.rs`.
![no items](blind5/coord-textsize225-panel-no-items.png)

### Medium

**M1. Escape from the Panel's More and Board menus lands on the list, not on the button; the next Escape closes the Panel (rest of blind-4 M1, still open, re-verified).**
Repro: `start sample`, Panel, Tab to "More" [294,388 32x32], Enter, Escape.
Measured: focus = `list box "Item list" [44,532 320x276]`; same for "Board: Work". More > "Help"
and "Window" open in place (Right keeps focus on "Window" [73,707 249x28], rows are added below,
no expanded state), and Escape there closes the whole menu; the item menu's "Paste as…" replaces
the menu and Escape goes back one level.
Fix: return focus to the opener; one submenu model.
Area: `crates/snipdeck-ui/ui/components/menu.slint`, `panel.slint`.

**M2. Light theme: the selected row and a hovered row look the same (blind-4 M2, still open, re-verified).**
Measured: selected fill (235,233,231), hovered fill (235,233,231), page (251,250,247) = 1.16:1;
only the 2 px bar (4,132,132) differs. A menu in the Main window opened with the Menu key marks
its first row "Edit list…" [646,464 172x32] with the same fill and no ring; the 2 px (40,112,212)
ring appears only after the first arrow key.
Fix: a selected fill of at least 3:1 against the page, or a full outline; draw the ring on open.
Area: `crates/snipdeck-ui/ui/theme.slint`, row components in `components/`.

**M3. Panel tab strip: stops that show nothing, tabs no key reaches (rest of blind-4 M6, still open, re-verified).**
Measured: Left from the first list tab and Right from the last put focus on the container
`page tab list "Lists"` before wrapping. The Symbols and Colours tabs are in neither the Tab nor
the arrow order (Ctrl+Tab only). `list box "Symbols" [204,652 0x0]` and `list box "Colours"
[204,652 0x0]` take focus before the search field; the Colours tab has one more stop with no
focused element between "Values as" and "HEX".
Fix: wrap directly; put the two icon tabs in the arrow order; take zero-size boxes out of the
focus order.
Area: `panel.slint` (tab strip), `symbols.slint`, `colours.slint`.

**M4. The sidebar's keyboard cursor is invisible to a screen reader (blind-4 M7, still open, re-verified).**
Repro: Main window sidebar, Down twice.
Measured: ring drawn on "Recent"; tree focus = `list box "Navigation" [410,247 232x720]`;
`selected` stays on "All items". Counts are child labels, not part of the names.
Fix: move accessible focus (or `selected`) with the cursor.
Area: `crates/snipdeck-ui/ui/main_window.slint` (navigation rail).
![cursor](blind5/coord-m7-nav-cursor.png)

**M5. Dropdowns expose no value (blind-4 M11, still open, re-verified).**
Measured: `combo box "Language" [1691,380 200x28] {focusable}`; the same for "Date format",
"Values as" and "Jump to a section": no value, no expanded state.
Fix: set the accessible value to the current choice and expose expanded.
Area: `crates/snipdeck-ui/ui/components/` (combo box).

**M6. At 225 % scale the Edit window shrinks when "More options" is pressed (blind-4 M12, still open, re-verified).**
Repro: `start sample --scale 2.25`, Panel, Ctrl+E, "More options" [684,911 1161x72].
Measured: window 1260x1121 before, 945x855 after.
Fix: never size the window below its current size when a section opens.
Area: `crates/snipdeck-ui/ui/editors.slint`, `controller/editor_ctl/open.rs`.

**M7. First run: the Main window can open on top of the Welcome window and hold the focus.**
Repro: `start fresh --wipe` at 100 %.
Measured: in 3 of 4 runs (coordinator 1 of 2, P2 2 of 2) "All items - Default" was the active
window, drawn over Welcome [680,308 560x599], with focus in its Item list; in the fourth Welcome
was active. X11 stacking; unverified on Windows.
Fix: show the Main window and Panel only after the wizard closes, or raise and focus Welcome
last.
Area: `controller/onboarding_ctl.rs`, window start-up order.
![welcome behind](blind5/coord-firstrun-welcome-behind-main.png)

**M8. Colours: typing a value does not replace the old one (blind-4 L9, still open, re-verified; two testers hit it).**
Repro: Panel, Ctrl+Tab to Colours (focus lands in `entry "Colour" [108,504 248x28]`), type
`#ff8800`.
Measured: the field reads "#ff8800#2870d4"; the name stays "near royalblue". Ctrl+A first works.
Fix: select the whole value when the field takes focus.
Area: `crates/snipdeck-ui/ui/colours.slint`.
![appended](blind5/coord-l9-colour-typed-prepended.png)

**M9. Deleting a board: no question for an empty board, focus lost, Undo out of reach.**
Repro: `start sample`, Ctrl+K "New board", name "Clients"; Ctrl+K "Manage boards"; Tab to "Delete
board Clients" [1857,211 28x28], Enter.
Measured: deleted at once; "no focused element exposed"; toast "Deleted board “Clients”" with
`push button "Undo" [1739,1145 48x28]` is not reached in 16 Tabs (Ctrl+Z works); Undo answers
"Restored 1 item". The window is 420x1175 at y=40, so its bottom (1215) is below a 1200 px
screen. Tab skips the disabled "Delete board Work", so its reason ("Snipdeck always keeps the
default board") is never read out.
Fix: keep focus on the next board row; put the toast's Undo in the Tab order; say "Restored
board Clients"; size the window to its rows; state the reason as text in the row.
Area: `crates/snipdeck-ui/ui/board_manager.slint`, `controller/main_ctl/boards.rs`,
`toast_window.slint`.

**M10. Long text: the note that explains it is hidden under the button bar.**
Repro: New item, paste 36,000 characters.
Measured: `label "This text is 35 KB. It opens a part at a time, so typing stays fast; all the
parts are saved together." [1125,456 516x48]` lies under the button bar (Cancel at y=477) and is
not drawn.
Fix: lay the note out above the buttons.
Area: `crates/snipdeck-ui/ui/editors.slint`.
![hidden note](blind5/coord-longtext-note-hidden.png)

**M11. Paste stack: quiet and half reachable.**
Measured (`start sample`): "Add to paste stack" is in the Panel's item menu only, not in the
Main window's. Ctrl+K "stack" finds only "Paste next item"; there is no command for back, start
again or clear ("clear" = "No commands match"). "Clear" empties the stack with no toast and no
Undo. An item without a title leaves the name blank: `panel "Paste stack, item 1 of 1, next: ,
into Mail. …"` (the card reads "untitled body text"). "Back" and "Restart" are named "Back: You are at the first item" and "Restart: You are at
the first item" while unusable but stay focusable and look enabled to a reader. Help > Shortcuts
search "stack" finds nothing. After the last item the bar reads "All 1 pasted. Press
Ctrl+Shift+U in your app to paste the next item" and stays, while the tip says "Pasting the last
item ends it too".
Fix: add the stack commands to Ctrl+K and the Main menu; toast "Paste stack cleared" with Undo; use the first words of the body as the name;
mark the two buttons disabled.
![blank name](blind5/coord-stack-blank-name.png)
Area: `panel.slint` (stack bar), `controller/commands_ctl.rs`, `controller/item_menu.rs`,
`help.slint`.

**M12. Palettes: created without a name, and the result is hard to read.**
Measured: Colours > "Save to…" > "New palette…" makes "New palette 1" at once (toast "Saved to
New palette 1"); no name is asked. In the palette view the swatch strip is `unknown ""
[44,492 320x32]`: no name, no colour count. "Copy all as HEX" answers only "Copied".
Fix: ask for the name (or put the new tab into rename); name the strip "Palette, N colours";
toast "Copied 5 colours as HEX".
Area: `colours.slint`, `controller/palette_ctl.rs`, `toast_texts.slint`.
![strip](blind5/coord-palette-strip.png)

**M13. Picker: the window narrows after the first typed letters and leaves an empty band (225 %).**
Repro: `start sample --scale 2.25`, Ctrl+K "Open Picker", type `th`.
Measured: window "Snipdeck: search items" 1260x990 before typing, 720x990 after. Scope chip
`toggle button "All" [657,423 54x54]` (label cut to "A"); about 250 px empty between the
suggestion row and the chips at y=423; result bodies squeezed to a few letters. At 100 % the
window stays 560x440 but 108 px are empty between `list box "Search suggestions" [1368,798
544x42]` and the chips at y=948. May be an X11 resize effect; unverified on Windows.
Fix: keep the width; size the suggestions area to its rows.
Area: `crates/snipdeck-ui/ui/picker.slint`.
![picker](blind5/coord-picker-225-gap.png)

**M14. In a pinned Panel a click can paste a card without selecting it, so Delete removes a different card (blind-4 H2, still open, re-verified, narrower).**
Repro: `start sample`, Panel, press "Keep Panel open" [260,388 32x32], within about 0.3 s click
row 4 at (200,750), press Delete.
Measured: 3 of 3 runs: `selected` stays on row 1 "Thanks, received" and Delete removes it; row 4
"Meeting follow-up" stays. With 1 to 3 s between the two clicks (3 runs) the clicked row is
selected and Delete removes it; P4 also saw the right card go. So the first click that follows
another click closely is not taken as a selection.
Fix: every click on a card sets the selection before it pastes, whatever came before it.
Area: `crates/snipdeck-ui/ui/panel.slint` (card click), `controller/panel_select.rs`.
![wrong card](blind5/coord-h2-delete-wrong-card.png)

### Low

- **L1. Panel and Main item menus differ (blind-4 L3, still open, re-verified).** Panel: Use, Copy,
  Paste as…, Edit…, Rename, Duplicate, Move to list…, Colour, Sensitive, Pin, Add to paste stack,
  Tags…, Group…, Move to Trash. Main: Use, Copy, Paste as…, Edit…, Duplicate, Move to list…,
  Unpin, Move up, Move down, Tags…, Group…, Move to Trash. Area: `controller/item_menu.rs`.
- **L2. Key names in shortcuts are half translated (blind-4 L5, still open, re-verified).** German:
  "Seitenleiste einklappen (Ctrl+B)", "Befehle (Ctrl+K)" next to "Leertaste". Area:
  `shortcut_texts.slint`.
- **L3. Symbols kind row runs past the Panel edge (blind-4 L12, still open, re-verified).**
  `page tab "Styles" [336,536 52x32]` ends at x=388, Panel edge 364 (P3 never found Styles, P4
only by chance); at 225 % "Characters"
  [472,429 180x72] in a 639 px Panel. Area: `symbols.slint`.
- **L4. Nothing in the Main window shows how to get the Panel back (blind-4 L14, still open,
  re-verified).** Toolbar: Board, Collapse sidebar, Undo, Redo, Commands, View, Detail pane, New
  item. Only Ctrl+K "Show Panel". P4 lost the Panel after
  "Paste next" hid it. Unverified on Windows (tray, hotkey). Area: `main_window.slint`.
- **L5. Welcome: Tab starts on the buttons, and the Yes/No focus ring is cut.** Tab order on step
  1: Next, Skip, then the content. With radio "No" [958,813 244x24] focused the ring colour
  (40,112,212) is at y=807-808 only; nothing at the sides or below (group border at y=811 and
  838). Fix: content first; do not clip the ring. Area: `onboarding.slint`.
  ![ring](blind5/coord-wizard-radio-ring.png)
- **L6. Panel new-item box: Cancel drops a draft without a word, and the placeholder is cut.**
  Two lines typed, Tab to Cancel [231,772 65x28], Enter: box closes, no toast, the next Ctrl+N is
  empty. Placeholder reads "Add an item... (Enter to save, Shift+Enter for a ..." in the 296 px
  field. Fix: keep the draft until the Panel closes, or toast "Draft discarded" with Undo; shorten
  the placeholder. Area: `panel.slint`, `controller/create_ctl.rs`.
- **L7. Code kind in the new-item box: Enter saves a one-line text.** `push button "Add item"
  desc="Add (Enter)"`; the hint "Enter adds a line. Ctrl+Enter saves." appears only after the
  first line break. Fix: for Code, Enter always adds a line. Area: `panel.slint`.
- **L8. Styles: the "Format:" rows all look like plain text.** Rows "Format: italic / bold italic
  / underline / strike: Thank you all" and the preview draw the text unstyled; only the tooltip
  says "real formatting for Word, OneNote and Outlook". Fix: draw each row in its style. Area:
  `symbols.slint`.
  ![format rows](blind5/coord-format-rows-plain.png)
- **L9. Date format: the examples can match, and Custom has none.** Settings > Typing, on
  2026-12-12: "Day first: 12/12/2026" and "Month first: 12/12/2026". "Custom pattern" shows
  `entry "Pattern for Date format"` with "%Y-%m-%d", no example of the result, and focus stays on
  the dropdown. Fix: a fixed example date such as 31 January; a live preview under the pattern.
  Area: `settings.slint`.
  ![custom](blind5/coord-custom-date-no-preview.png)
- **L10. "Daily backups to keep": typing 99 gives 9.** The spin box takes the first digit; its
  description changes to "Highest: 60" only while focused. Fix: clamp to 60 and say so. Area:
  `settings.slint`, spin box component.
- **L11. Backups: answers appear in other windows or not at all.** "Back up now": toast "Backed
  up" in Main [420,660 133x40] and Panel [1432,732 296x40], none in Settings [1110,40 640x760].
  Deleting a backup gives no toast. Area: `toast_window.slint`, `controller/settings_ctl.rs`.
- **L12. Hidden windows stay in the accessibility tree.** After the Panel hides, its frame is
  still listed `{active}` with a toast frame [71,93 266x40]. Unverified on Windows UIA. Area:
  window hide path in `controller/panel.rs`.

- **L13. Help > Tips, "Paste a stack in order": "Try it" hides the Panel and says nothing.** With
  one item in the stack, "Try it" [1347,831 54x28] makes the Panel window disappear; nothing
  changes in Help. The tip says "Esc in the Panel, or End stack, stops it"; the button is named
  "Clear". Area: `tip_texts.slint`, `help.slint`.
- **L14. Restore preview does not say which backup.** For "Manual backup of 2026-12-12 22:26:39"
  the preview is headed "Restore the backup of 2026-12-12", the same as for the daily backup of
  that day. Area: `settings.slint`.
- **L15. First run at 225 %: the only question of step 1 starts below the fold.** Welcome
  [1,20 1260x1175]; "Also keep what I copy?" [55,940 1125x184], button row at y=1078, focus on
  "Next". It scrolls into view on Tab (rest of blind-4 M9). Area: `onboarding.slint`.

- **L16. The Symbols and Colours icon tabs have no tooltip.** Pointer on `page tab "Symbols"
  [52,424 32x32]` for 2.5 s: nothing drawn; "More" [294,388] shows "More" in the same time. Area:
  `panel.slint` (tab strip).
- **L17. Details say "Used: Never" right after a paste.** Main, row 1, Enter: toast "Pasted
  “Thanks, received” into Mail"; details still `label "Used: Never" [1167,422 327x16]`. Area:
  `controller/use_ctl.rs`, details pane in `main_window.slint`.

## Worked well

- The whole first run, Settings, boards and backups can be done without a mouse; "?" help opens
  on Enter and closes on Escape with focus kept.
- Help > Shortcuts is searchable and every in-app shortcut tried matched; Ctrl+K finds nearly
  every action.
- Edit, delete and Undo in a long list keep position and selection (blind-4 H1 and L13).
- Deleting a backup takes two presses and says which one; the restore preview opens with focus
  on Cancel; a board with items asks first and goes to Trash.
- 36,000 characters open and save without errors.
- High contrast: 21:1 text, a clear cyan focus and selection mark; help tooltips whole and on
  screen at 225 %.
- First-time user finished all 13 tasks: the five-step Welcome, the duplicate dialog ("Already
  saved … Keep editing / Open it / Save anyway"), toasts that name the item, a `{date}` template
  that follows the Date format setting and keeps it after a restart.

## Not testable here

Explorer context menu; pasting into other apps (including what the "Format:" rows and the paste
stack deliver); tray; global hotkeys and their Test buttons; file dialogs (export, import, choose
folder, palette PNG / .gpl / .txt); the F1 user guide link; clipboard capture into Recent; the eyedropper; Windows UIA and Narrator.

## Tester findings left out

- P1: Escape closes Settings at once while a search is typed: not reproduced (first Escape clears
  the search, second closes).
- P1: toast Undo not in the Tab order: true in Manage boards only (M9); in the Main window one
  Tab reaches it.
- P1: Fill in template window far from both windows: it is [0,844 440x356], directly under the
  Panel [44,360 320x480], as in round 4.
- P1: no F6 pane switching in the Main window: a wish, not repeated as a defect.
- P1: "Export as text" on the Colours list gives no feedback: repeated (no window, no toast,
  clipboard unchanged), but it most likely opens a file dialog, which cannot show here.
- P1: a long item's details title is cut mid-word without an ellipsis: not repeated for time.
- P2: Colours tab missing from the tree after a paste; focus lost after Ctrl+S in the Colour
  field: not reproduced.
- P3: palette toast "Edit" does nothing, tab cut to "New palet", contrast grid title cut; copy
  icons in the Colour detail pane in the disabled green; no mark on the focused dropdown entry;
  Theme reason only behind "?": not repeated for time.
- P3: Styles rows not found: P1 and P2 found them (Panel > Symbols > Styles); see L3 for why the
  tab is easy to miss.
- P4: a typed URL is saved as Text: not reproduced in the Panel's new-item box (`desc="Link"`).
- P4: toast `Pasted “…” into Mail` for a `{date}`-only item; example row "{date+1d} → 2026-10-18";
  hints vanish on a tab switch and never return; the Main list menu lacks the palette actions the
  tip names; a second pick in "All lists" did not switch; new Panel items land after the selected
  row: not repeated for time.
