# Blind user test 1 (2026-11-29)

Base: `claude/compassionate-pascal-pod8ux` at 9168f07. Four blind testers (no source, docs or earlier
audits; only a driver and the running app) each took one persona. The coordinator then checked the
top findings against the running app. No code was changed.

## How it was run

- The dev build ran on Linux under Xvfb + openbox, driven with xdotool (click, type, key chords),
  screenshots with ImageMagick, and the accessibility tree read over AT-SPI (AccessKit's Unix
  adapter). Driver, tree dumper and the brief the testers got: `blind1/harness-*` (the two scripts are stored as .txt)
- Libraries: `--demo` (filled sample, in memory) and a fresh `--data-dir` (first run, kept on disk).
- High contrast and Windows "Text size" do not exist off Windows. For this test only, an
  uncommitted local patch made the Linux `FakeSystemLook` read two environment variables
  (high contrast black; text scale percent). 225 % display scale was `SLINT_SCALE_FACTOR=2.25`.
- Raw tester reports: `blind1/tester-p1.md` (first-time), `-p2` (keyboard + screen reader),
  `-p3` (low vision), `-p4` (power user). Evidence crops: `blind1/<tester>-<name>.png`;
  `blind1/coord-*.png` are the coordinator's own.

### Out of scope / not verifiable here (Windows only)

Global hotkeys, tray, real clipboard capture ("Save from clipboard" answers "Nothing to save. Copy
some text first." because the clipboard is a fake off Windows), the paste landing in the target app,
file dialogs, Explorer ("Couldn't open the folder"), window placement next to the target, UIA /
Narrator (the tree is AccessKit's on both systems, but only AT-SPI was read), Windows' own
high-contrast palette. Window sizes larger than the screen (Welcome and Tags 1175 px on a 1200 px
screen) and the "Fill in template" size at 225 % may be X11 effects: check on Windows.

"Verified" below means the coordinator reproduced it in the running app (or the evidence crop shows
it beyond doubt). "Tester only" means measured by the tester and not re-run.

## Task results

| Task | P1 first-time | P2 keyboard + SR | P3 low vision | P4 power user |
|---|---|---|---|---|
| First run | ok, 6 actions | ok; Welcome not active, nothing focused | ok | - |
| Save from clipboard | partial (fake clipboard; Ctrl+V into New item worked) | partial (same) | - | - |
| Paste via Panel | ok; no confirmation when the Panel is not kept open | ok on 2nd try | no confirmation | - |
| Search | ok, 2 actions | ok | match unreadable in high contrast | - |
| Own list + tag | ok; tag hard to find | ok, about 45 actions | - | - |
| Template with a field | ok on 2nd attempt; not learnable from the Panel | ok | fill dialog clipped at 225 % | - |
| Boards | - | - | - | partial: works and undoes; duplicate names |
| Bulk actions | - | - | - | partial: all work; Ctrl+Space toggle did nothing |
| Symbols / colours | - | - | truncated tabs at 225 % | partial: no favourites |
| Settings | - | walkable | text size found in 1 step, breaks layouts | 5 settings persisted; no reset |
| Backup / restore | - | - | - | partial: duplicate board after restore |
| Undo / redo | - | - | - | exact except duplicate and new item |

Learnability: the Welcome text, tutorial cards, "+ New" menu, search and the Fill dialog were found
without help. Not found without trial and error: how to add a tag, how to write a field
(`{field:Name}`), that Ctrl+Tab reaches Symbols/Colours, that "Add list" can be renamed by
double-click, where an export went.

## Findings

Counts: **High 14, Medium 22, Low 18** (54). No crash and no data loss that undo did not reverse.

### High

**H1. Tooltips stay after a click, cover neighbours and take their clicks.** P1, P3. Verified.
Steps: fresh run; click "Keep Panel open"; move the pointer away; click the "Snippets" list tab.
Evidence: 2 s after the pointer left, tip label `[1266,428 93x16]` still over tab `[1264,424 68x32]`;
two clicks on the tab did not select it; only Escape removed the tip (`coord-tooltip-stuck.png`,
`p1-14-tooltip-stuck.png`). Same for "Search (Ctrl+F)" over the search field
(`coord-hc-search-highlight.png`) and "Create (Enter)" over a toast.
Fix direction: a click gives the control focus and the tip shows for focus. Show the focus tip only
for keyboard focus, close it on any pointer press, and do not let the tip's hover area
(`tip-host.slint`, the `TouchArea` under `if root.shown`) take presses.

**H2. The Panel's item list never has accessibility focus, and shows no focus ring.** P2. Verified
(AT-SPI; Windows unverified). Steps: sample; focus the Panel; Down, Down; read the focused element:
"no focused element exposed", while the tree marks a row `selected`. Arrowing the Panel's main
content is silent. The selected row is a tint of 1.16:1 plus a 2 px bar; the Main list does draw a
ring (`p2-06-panel-lostfocus.png`, `p2-21-main-list-focus.png`).
Fix direction: give the list (or the current row) a focusable accessible node that follows the
selection, as the Main list does; draw the focus ring on the current row.

**H3. Focus drops to the window root after most Panel menus and dialogs; shortcuts then do
nothing.** P2, P4. Verified for the Panel menu (Escape, then no focused element). Tester only: same
after New menu, Add item, search Escape, Edit list/Edit item Save, Move to list, Fill in template,
Help; in Main, after Escape from the board menu Ctrl+Z / Ctrl+Y do nothing until Tab, and Ctrl+, does
nothing in a freshly opened Main window.
Fix direction: return focus to the opener (or the list) when a popup or dialog closes; give each
window an initial focus; handle window shortcuts at the window root so they work with no focus.

**H4. Restoring a backup makes a second board with the same name; not undoable.** P4. Tester only.
Steps: fresh; add an item; Settings > Back up now; trash all items, delete list "Getting started",
Empty Trash; Restore. Before: one board "My snippets" (Getting started 6, Snippets 0). After: two
boards "My snippets"; the items are in the new one with a second empty "Snippets"; "Nothing to
undo" (`p4-18-restore-preview.png`; the preview did say "1 new board will be made").
Fix direction: match boards and lists by id (then by name) on restore and fill the existing ones;
make restore one undo step.

**H5. Large text (app Text size or Windows text size 225 %) breaks the Panel.** P3. Verified at
Windows text 225 %, scale 1: 2 rows visible instead of 5, "Keep Panel open" and the "New" label gone,
pinned chips cut to "Tha…" / "Ho…", list tab cut by the scroll button (`coord-panel-wintext225.png`,
`p3-B01_panel.png`). Tester: chips 108 px in an 81 px strip; a text-size change reached the Panel
only after it was re-activated.
Fix direction: let the Panel grow with the text scale (width and height, within the work area),
scale the chip strip height, keep the toggle (overflow menu at worst), wrap or scroll the tabs.

**H6. High contrast: search-match highlight is white on cyan (1.44:1) and sits one letter off.**
P3. Verified (`coord-hc-search-highlight.png`: the block covers "nvoice " of "Invoice"). Dark theme
body highlight #a09e9a on #0c448f = 3.51:1. Same 1.44:1 fault, tester only: selected "Kind" in the
editor (`p3-A19_kind_selected.png`), button outlines on a selected row (`p3-A17_selrow_buttons.png`);
the toggled "Hide Panel" button is cyan with a cyan icon, 1.01:1 (`p3-A14_main_toolbar.png`).
Fix direction: on the highlight colour use highlight-text for glyphs, icons and outlines everywhere;
fix the match offset (looks like the range is shifted by one character after the first capital).

**H7. A template with a bad placeholder: the Panel quick box saves it, the editor refuses it out of
view, and nothing teaches `{field:Name}`.** P1. Quick box verified: "Dear {name}, thanks." with Kind
Template gives "Saved to Getting started"; using it: "This template can’t be read. Open it to fix
it." In the editor Save does nothing visible because the message is scrolled out above
(`p1-36-save-error.png`, `p1-39-use-name.png`). The placeholder help lists 18 codes with raw
backticks, `{field:Name}` eleventh (`p1-34-placeholders-backticks.png`).
Fix direction: validate in the quick box with the same parser; on a failed Save scroll to and focus
the error; suggest "{field:name}" for an unknown `{name}`; lead the help with "Ask for a value";
render or drop the backticks.

**H8. "Keep what you copy?" is asked again after the wizard, and eats the first click.** P1, P4.
Verified: wizard finished with "No" checked; first click on "+ New" opens "Keep what you copy in
Recent?" with "Yes" as the emphasised button; after "No" the New menu does not open
(`coord-recent-asked-again.png`).
Fix direction: record the wizard's answer (also on Skip, or ask only once in one place); never
emphasise "Yes"; continue with the action that was clicked.

**H9. "All items" and "Pinned" are global but sit under the board; Ctrl+A, Del trashes other
boards' items without a question.** P4. Count verified (sample, board Work: All items 11, its lists
hold 10). Tester: a new empty board shows All items 11; in Work, Ctrl+A, Del took All items 11 to 0
and Trash 4 to 15 including the Personal board's item; undo restored it.
Fix direction: scope the two views and their counts to the current board (or move them above the
board switcher and name them "All boards"); confirm a delete that crosses boards.

**H10. Segmented choices take focus as a plain `panel`; menus are `list box` with no state.** P2.
Menu roles verified (`list box "Panel menu"` focused, rows `list item`; disabled rows only lack
`selectable`). Tester: Kind, Colour, Icon, Theme, density, Yes/No focus as
`panel "<name>" {focused}` and arrow changes are not spoken; menus expose no disabled, checked,
submenu or expanded state; the "Move to list…" submenu is again named "Item actions".
Fix direction: focus the checked radio (as Welcome step 3 does); use menu / menu-item roles with
enabled, checked and expanded; name submenus after their parent row.

**H11. "Help" is drawn over "Erase everything".** P4. Verified by crop
(`p4-19-erase-confirm-help-overlap.png`): `[1669,563 52x28]` over `[1573,569 148x28]`.
Fix direction: the Settings Help button must not float over the page content; anchor it to the
header or reserve its space.

**H12. "More options" from the quick box resets Kind to Text and leaves the quick box open.** P1,
P2. Verified: quick box `Template {checked}`, editor `Text {checked}`. Tester: editor opens scrolled
to its last position; after Save the quick box still holds the draft with "Add" (easy duplicate).
Fix direction: pass the kind and Sensitive along; close the quick box when the editor takes the
draft; open the editor at the top with focus in the content.

**H13. Shortcut values are not in the accessibility tree; "Clear the shortcut" has no keyboard
route.** P2. Tester only. `push button "Show or hide the panel"` shows "Ctrl Shift Y" on screen only
(`p2-03-welcome-shortcuts.png`); "Not set" likewise; the 24x24 clear buttons are never reached by Tab.
Fix direction: put the chord in the accessible value or description; put the clear button in the Tab
order (or Delete/Backspace on the recorder).

**H14. Tags are promised in the item menu and are not there; tags are hard to add and invisible in
the Panel.** P1, P2. Tester only (menu text quoted by both). Card: "Right-click a card… to edit it,
pin it… move it, tag it or delete it." The 14-entry menu has no tag row (`p1-21-card-menu.png`).
Adding one: Edit > More options > scroll; "New tag" opens cut by the footer (`p1-25-editor-more.png`).
Bulk "Tag" with no tags shows only "No tags yet" (`p4-05-tags-popup.png`).
Fix direction: add "Tags…" to the item menu and a "New tag" field to the bulk popup; show tags on
the card or in its accessible name; fix the card text until then.

### Medium

| # | Finding | Persona | Evidence / steps | Status | Fix direction |
|---|---|---|---|---|---|
| M1 | Enter does not press "More options" or "Cancel" in the Panel quick box; Space does | P2 | Ctrl+N, Tab x3, Enter x2: no window; Space: "New item" opens | Verified | Let Enter activate a focused button there (the box's Enter-to-save handler takes it) |
| M2 | Panel Tab order: "Open Main window" before the item list; Symbols and Colours tabs not tabbable (Ctrl+Tab only, documented only in Help) | P2 | focus order in `tester-p2.md` | Tester only | List before the footer; include the two tabs in the tab row's arrow navigation |
| M3 | "Fill in template" at 225 % scale is 320x230 logical px: one field visible, its bottom cut; with text 225 % Cancel/Paste are 86 px off-screen | P3 | `p3-A23_fill.png`, `p3-D05_fill_offscreen.png`; `panel "Fields"` 315 px in a 124 px strip | Not reproduced at scale 1 (440x356, both fields visible); check on Windows | Size the dialog from its content in logical px, clamp to the work area, scroll inside |
| M4 | Restore cannot bring back an edited item; the button stays enabled with "Nothing new to import" and pressing it says nothing | P4 | item changed to "CHANGED BODY"; preview "6 already in your library, skipped" | Tester only | Offer "replace changed items" (or say plainly that restore only adds); disable the button when nothing would change |
| M5 | Export library: no location shown; the only message is the warning "Couldn't open the folder" though the file was written to Documents | P4 | `~/Documents/Snipdeck-library-20261129.snipdeck`, 3804 bytes | Tester only (folder opening is Windows) | Toast "Exported to <path>" first; failure to open the folder is a second, quieter line |
| M6 | Duplicate board names accepted; empty name silently becomes "New board 1"; board menu does not mark the current board | P4 | `p4-01-boards-two-work.png`; no `selected` on board rows | Tester only | Refuse a duplicate as tags do; mark and expose the current board |
| M7 | Save with a template error looks like nothing happened (message out of view) | P1 | `p1-36-save-error.png` | Tester only | Part of H7: scroll to the error and focus it |
| M8 | Paste with the Panel not kept open gives no confirmation at all (nothing spoken either) | P1, P2, P3 | Panel hides; "Pasted into Mail" only with Keep open | Tester only; on Windows the pasted text is the cue | Announce the paste (live region) before hiding |
| M9 | Escape levels are uneven; the last Escape closes the Panel | P2 | search: Escape, Escape closed search then the Panel | Tester only (quitting is the dev build) | One level per press, and never close the Panel from a field that still has text |
| M10 | Text size 225 %: Main row location line overflows by 45 px and is cut by the next row; Undo, Redo, Hide Panel drop out of the toolbar | P3 | `p3-D02_main_row_overlap.png` | Tester only | Row height from the text scale; toolbar overflow menu |
| M11 | Panel at 225 % scale on 1080p (260 px wide): tab labels cut to "Ad", "E…", "Kao…", "Ic…"; the colour hint overlaps the "Values as" combo by 8 px | P3, P4 | `p3-A28_colours.png`; combo `[808,756 120x28]` vs label `[808,776 304x32]` | Tester only | Icon-only tabs with names when narrow; lay the hint below the combo |
| M12 | Number settings cannot be typed into; arrow keys do nothing | P4 | `p4-13-spin-typing.png`: "Days in the Trash" stays after typing | Tester only | Accept typed digits with clamping; Up/Down step |
| M13 | "Panel width" applies only after a restart although the page says "Changes apply at once." | P4 | 320 to 350: window still w=320 until restart | Tester only | Resize the Panel on change |
| M14 | Undo of Duplicate leaves the copies in the Trash; a new item cannot be undone with Ctrl+Z (only from its toast) | P4 | Ctrl+D x5, Ctrl+Z x5: Trash 0 to 5; "Nothing to undo" after Ctrl+N | Tester only | Undo of a create removes the item outright; put creates on the undo stack |
| M15 | Over-long group names and tags are dropped with no message | P4 | 315-character group name stays "Group"; 210-character tag clears the field | Tester only | Show the same message the Tags dialog shows ("at most 100 characters") |
| M16 | Closed windows stay in the accessibility tree and can report focus | P1, P2, P4 | `frame "Welcome to Snipdeck"`, `frame "Edit list" {active}` after closing | Tester only (AT-SPI) | Drop a hidden window's tree; check with Narrator |
| M17 | Ctrl+K > Symbols / Colours from the Main window changes the Panel tab behind it; nothing visible | P4 | Panel tab `selected`, Main stays in front | Tester only; may differ with an always-on-top Panel | Bring the Panel forward and focus it |
| M18 | Deleting a list hides its already-trashed items from the Trash (6 to 1) until the list is restored | P4 | steps in `tester-p4.md` #11 | Tester only | Show them under the trashed list, or say "with 6 items" |
| M19 | Quick-box draft is discarded silently when another list tab is clicked | P1 | text gone, nothing added | Tester only | Keep the draft per list or ask |
| M20 | High contrast uses colours outside the theme: #048484, #9a6704, #727272; disabled is grey in the toolbar and green in menus; the scrollbar thumb and drag handle use the disabled colour | P3 | `p3-A01_panel.png`, `p3-A14_main_toolbar.png` | Tester only | Map every colour to the five system colours; one disabled colour |
| M21 | Welcome: not the active window on first run, nothing focused; the Panel overlaps its right edge on 1080p at 225 %; the window is 1175 px tall with 580 px blank | P2, P3, P1 | `p1-01-welcome.png`; Welcome `[2,40 1260x1055]`, Panel `[1200,0 585x1080]` | Tester only; sizes may be X11 | Activate Welcome and focus its first control; size it to its content; keep the Panel clear of it |
| M22 | Light theme: the selected sidebar item is 1.02:1 against the sidebar (#ebf2fe on #f5f3f1); disabled Undo/Redo 2.00:1 | P3 | `p3-C02_main_light.png` | Tester only | Add a bar or stronger fill for the selected state |

### Low

| # | Finding | Persona | Fix direction |
|---|---|---|---|
| L1 | Two outlined bars are drawn over the last visible Panel row (verified, `p1-46-sample-glitch.png`) | P1, P3 | Remove or redraw the "more below" cue |
| L2 | Untitled items show the same line twice; accessible name repeats it ("Kind regards…, Kind regards…") | P1, P2 | Show the body once when there is no title |
| L3 | Board button truncated to "My sni…" with free space beside it (`label [1097,388 60x32]`) | P1, P4 | Let it take the free width |
| L4 | "Add list" creates "New list" with no name prompt; the rename hint exists only as an accessible description | P1, P2 | Start the rename inline |
| L5 | Bulk-bar labels overflow their buttons by 3 px (`p4-04-bulkbar.png`); bulk popups open 170 px above their button | P4 | Fix padding; anchor popups to the button |
| L6 | Details preview buttons "Show all" / "Open in viewer" sit below the card and touch "Formats" with 0 px gap (`p4-17-preview-buttons-overflow.png`) | P4 | Keep them inside the card |
| L7 | "Fill in template" opens at (180,2), far from the Panel; 356 px reported, 237 painted until the first key | P1 | Check placement on Windows |
| L8 | No reset to defaults in Settings | P4 | Add per-page "Reset" |
| L9 | Single-line fields report `multi line` until focused; many unnamed `unknown` icon nodes; "Nothing to redo" used as a button name; dialogs are `frame`s; disclosure has no expanded state | P2 | Role and state clean-up |
| L10 | Shortcut hints uneven: Ctrl+Enter (Save), Ctrl+, (Panel menu), Ctrl+Tab not shown; F1 does nothing in Main; Home/End do not move in the Panel list | P2 | Add the hints; wire the keys |
| L11 | Welcome "Test" loses focus and leaves a pending test | P2 | Keep focus on the replaced button |
| L12 | Small targets: Symbols "Show all" 42.7x14.7 CSS px; hue track 12 CSS px high; smallest text 7.6 CSS px tall (Panel digits, sidebar counts) | P3 | Raise to 24 px targets; check the smallest sizes |
| L13 | Unnamed 3 px focusable button in Symbols (`push button "" [1109,532 3x15]`); kaomoji names repeat; a stray emoji over the Panel footer | P3, P4 | Remove or name; clip the grid |
| L14 | Wording: quick box "Add" / "Add item" / "Create (Enter)"; "Restored 1 item" after undoing a board delete; "group Group, 3 items"; Help > Shortcuts lists three rows twice; Welcome says "New item in the Panel menu" | P1, P4 | One word per action |
| L15 | After a restart the Panel opens on "Getting started", not the last list | P1 | Remember the list |
| L16 | Template editor showed no title field and an empty header for an existing template | P3 | Unverified; P2 found "Show title, colour, tags…" in the same editor, so it may be the collapsed section only |
| L17 | Greyed "Copy as CSS variables" in every list menu; the palette lacks tag / move / board commands though Help says "every action" | P1, P4 | Hide where it cannot apply; add the commands or change the words |
| L18 | Search result location line runs under the row buttons in the Panel | P3 | Reserve the buttons' width |

## What worked well

Welcome text and tutorial cards; "+ New" menu; plain toasts with Undo; instant search with match
count; the Fill dialog's preview and required marks; high-contrast body text 21:1; a 2 px focus ring
at 4.35 to 4.62:1 on buttons, fields and Main rows; nearly all icon buttons named; undo exact through
ten rapid steps for bulk and board actions; five changed settings kept across a restart.
