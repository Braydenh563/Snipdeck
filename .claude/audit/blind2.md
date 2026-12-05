# Blind user test 2 (2026-11-30)

Base: `claude/compassionate-pascal-pod8ux` at 75660b8 (all blind-1 and audit-3 fixes merged). Not in
this build and not reported: PR #60 (sort-button label, "snippet"/"item" wording, main 9, panel 8,
ux lows) and PR #75 (collapsed rail shows only one gear). Seven blind testers (no source, docs or
earlier audits; only a driver and the running app) each took one persona. The coordinator then
checked the top findings against the running app. No code was changed.

P1 to P4 repeat blind test 1. P5 to P7 are everyday users at default settings, added while the test
ran on an owner request relayed by the hub session.

## How it was run

- Same method as blind test 1: the dev build on Linux under Xvfb + openbox, driven with xdotool,
  screenshots with ImageMagick, the accessibility tree read over AT-SPI. Driver, tree dumper and
  brief are the unchanged `blind1/harness-*` files.
- Libraries: `--demo` (sample, in memory) and a fresh `--data-dir`. P6 ("back after a week") started
  on a copy of the library P5 left behind.
- High contrast and Windows "Text size": the same uncommitted local `FakeSystemLook` patch as in
  test 1 (two environment variables); it was not committed. 225 % scale was `SLINT_SCALE_FACTOR=2.25`.
- Raw tester reports: `blind2/tester-p1.md` (first-time), `-p2` (keyboard + screen reader), `-p3`
  (low vision), `-p4` (power user), `-p5` (office worker, one working day), `-p6` (casual user
  returning), `-p7` (university student). Evidence crops: `blind2/<tester>-<name>.png`;
  `blind2/coord-*.png` are the coordinator's own. Crop names quoted in a tester report without the
  `pN-` prefix were not all copied; the ones cited below were.

### Out of scope / not verifiable here (Windows only)

Global hotkeys, tray, real clipboard capture ("Save from clipboard" answers "Nothing to save. Copy
some text first."), the paste landing in the target app, file dialogs, Explorer, opening links
("User guide" and F1 answer "Couldn't open the link"), window placement next to the target, UIA /
Narrator (only AT-SPI was read; whether toasts and wizard steps are spoken is unknown), Windows' own
high-contrast palette, `Ctrl+Shift+Y` from the Main window.

Check on Windows before acting:

- **The Panel disappears after the first paste and nothing says how to get it back** (P2, P5, P7:
  all three had to restart the app). Here there is no tray or hotkey, so it may be this build only;
  on Windows the tutorial card "Click me to paste" should still say where the Panel went.
- Window sizes: the editor and "Fill in template" shrinking at 225 % (H4), "Manage boards"
  420x1175 px (M13), Settings opening 15 px off-screen at 225 % (P3) may be X11 effects.
- "Fill in template" opens at (180,2), far from the Panel (L11).

"Verified" means the coordinator reproduced it in the running app (or read it in the accessibility
tree). "Tester only" means measured by the tester and not re-run. "Not reproduced" is said where the
coordinator tried and saw something else.

## Task results

| Task | P1 first-time | P2 keyboard + SR | P3 low vision | P4 power user |
|---|---|---|---|---|
| First run | ok, 6 actions | partial: Welcome not active, no focus; hit Skip once | ok, all 5 steps fit and read 21:1 | - |
| Save from clipboard | partial (fake clipboard) | not testable; typed instead | - | - |
| Paste via Panel | ok, 2 actions | ok; first paste hid the Panel | ok; toast 21:1, gone after 2 s | - |
| Search | ok, 3 actions, forgives a typo | ok, 6 actions | match highlight garbled | - |
| Own list + tag | list ok; tag failed once (lost on Save) | ok; 9 keys to reach the tag field | - | - |
| Template with a field | partial: two wrong tries, then the error message taught it | ok; `{name}` rejected with a useful hint | fill dialog shrinks, message clipped | - |
| Boards | - | - | - | ok; moving a list only via "Edit list…" |
| Bulk actions | - | - | - | partial: all work, one undo step each; bar labels cut, Tag popup dead end |
| Symbols / colours / palette | - | partial: tabs not tabbable, no focus exposed | clipped tab and HEX box | ok (palette 43 commands) |
| Settings | - | walkable; Escape does not close | text size found; does not reach the Panel | Dark and Compact persisted; number fields not typable |
| Backup / restore | - | - | - | partial: additive restore and "Undo restore" work; rows overlap |
| Undo / redo | - | - | - | exact through rapid repeats; copies stay in Trash |

| Task | P5 office worker | P6 returning user | P7 student |
|---|---|---|---|
| First run / re-orient | ok, 5 clicks; then the Panel vanished on the first paste | ok, 25 actions; only the footer says how to paste | ok, 5; Panel vanished on the first paste |
| Save (about a dozen) | one line 3 actions; clipboard 4 (Ctrl+N, Ctrl+V, Enter); multi-line failed first (Enter saved half) | - | ok, about 50 for 11 items; no title or Code kind in quick add |
| Paste repeatedly | ok, 1 action (click or Alt+N) | ok | ok, 3 by eye, 3 by search, 4 for a symbol |
| Find | search ok (3); by eye failed for replies ("Hi,", "Hello,") | ok, 18; "holiday" and "phone" found nothing | ok |
| Edit | ok, 4; list then jumps to the top | ok, 38 for two edits and two titles | ok, 5 |
| Organise | - | ok, 63: a list, four moves, reorder, pin; one wrong move undone | ok, 9: a list per course plus one tag |
| Template with fields | - | - | ok after two detours, about 60; 8 per use after that |
| Settings | - | partial, 27: Dark at once; text size only after restart | - |
| Delete + recover | ok; "Move to Trash" below the menu fold; Del works | ok, 20; Ctrl+Z restores | ok, 2 + 3 |
| Restart | ok, everything kept | ok, settings kept | ok |

Learnability: found without help: the Welcome text, "+ New", click-to-paste, search, Alt+number
(once seen), lists, drag to a tab, the Fill dialog, the board menu, Ctrl+K. Not found without trial
and error: how to add a tag (Enter, not Save), `{field:Name}` from the quick box, Shift+Enter for a
second line, where a title goes, "Help > Tips", that Ctrl+Tab reaches Symbols/Colours, moving a list
to another board, how to bring the Panel back.

## Findings

Counts: **High 13, Medium 20, Low 15** (48). No crash and no data loss that undo did not reverse.
Coordinator-verified: 9 High, 5 Medium, 2 Low.

### High

**H1. Pasting a template gives no confirmation; in a fresh library "Pasted into Mail" shows when
the fill form opens instead.** P1, P2, P7. Verified (second half tester only).
Steps: sample; "Keep Panel open"; click "Invoice reminder"; fill both fields; Ctrl+Enter. The dialog
closes; "Pasted into" polled five times over 1.5 s: 0. A plain item shows the toast. P1 and P2 (fresh
library, twice each) saw the toast at the moment the form opened, before anything was filled
(`p1-22-pasted-toast-while-fill-open.png`, `p1-26-no-toast-after-template-paste.png`). P7: no toast
from the Main window either.
Fix direction: raise the paste toast when the filled paste is sent, never when the form opens.

**H2. A tag typed in "New tag" is thrown away by Save; "Tags… > New tag…" opens the editor with
the tag field hidden.** P1, P2. Verified.
Steps: sample; Edit on the first item; "More options"; type `signoff` in "New tag"; click Save.
"Saved to Email replies"; reopened: `label "No tags"` (`coord-tag-typed.png`,
`p1-16-tag-lost-after-save.png`). Only Enter adds it; there is no Add button or hint. From the card
menu, "Tags… > New tag…" opens "Edit item" with focus in Content and the tag field under a collapsed
"More options" (9 keys for P2); the field `[1145,1016 516x28]` runs under the footer buttons at
y=1039 (`p1-13-…`, `p1-14-new-tag-field-cut-off.png`). A tag shows nowhere on the card.
Fix direction: commit a pending tag on Save; open "New tag…" expanded, scrolled to and focused on
the field; add an Add button or the hint "Enter adds the tag"; keep the field clear of the footer.

**H3. The app's Text size does not reach the Panel until restart, and at larger text the Panel
drops labels and controls.** P3, P6. First half verified: Settings > Appearance > Text size 225 %;
Settings grew from 640 to 765 px wide; the Panel title label stayed `[878,500 101x20]`, also after
the Panel was activated. P6 at 125 %: same title 109 px, 108 px, then 137 px after restart, under
"Changes apply at once". After restart at 125 % the 320 px Panel shows "Def…" for the board, a bare
"+" for New, "d" for the "Getting started" tab (`p6-25-panel-dark-125.png`); at 225 % about two rows
and no "Keep Panel open" (`p3-D03-panel-225.png`, `p3-D06-…-after-restart.png`).
Fix direction: apply the text scale to the Panel window when the setting changes; let the Panel grow
with it (blind-1 H5), with an overflow menu rather than silent drops.

**H4. Windows get smaller when they should grow: "Edit item" on "More options", "Fill in
template" after a failed paste.** P3. Verified at 225 % scale: "Edit item" 1260x1103 px, click "More
options", 945x855 px; the options are below the fold (`p3-A16-editor-more.png`). At scale 1 the
editor grows as it should (490 to 700 px). Fill dialog, verified at scale 1: Ctrl+Enter with both
fields empty; the window stays 440x297; the second field `[196,158 396x48]` runs under "Preview"
`[196,182]` and its "This field is required" is not visible (`coord-fill-required-overlap.png`);
the window then jumps 297, 317, 297 px while typing, moving "Paste". P3 at 225 %: 990x801 to 720x518.
Fix direction: size both windows from their content after each change, clamp to the work area,
scroll inside; grow the Fill dialog by the error rows. Check on Windows.

**H5. The search-match highlight in a card title is drawn one letter off.** P3, P7. Verified in high
contrast: "invoice" on "Invoice reminder" draws as "I" + highlighted "Invoice" + "reminder"
(`coord-hc-search.png`); the body-line highlight is in place. P7, default theme: "for (int…" reads
"ffor(int…", box at x 882-898, and a stray 4 px block in "Extension"
(`p7-32-search-highlight-misaligned.png`); P3: "MMeetng follow-up" (`p3-A09-…`). The colours are now
right (black on cyan).
Fix direction: the title draws the matched run a second time at a shifted x; lay the highlight out
with the same text run as the title.

**H6. Enter saves in the Panel's multi-line new-item box, so a several-line snippet is saved after
its first line.** P5. Verified in the tree: `entry "New item" {multi line}` with
`push button "Add item" desc="Add (Enter)"`; the full editor saves with Ctrl+Enter. P5 lost a
two-line sign-off and needed 7 actions to repair (`p5-03-enter-saved-half-signoff.png`); Shift+Enter
works and is shown nowhere.
Fix direction: show "Shift+Enter for a new line" in the box, or make Enter a new line once the box
holds one and save with Ctrl+Enter as the editor does.

**H7. Cards cannot be told apart: an untitled item shows only its first line, and a title is two
"More options" away.** P5, P6, P7. Tester only. Two canned replies show "Hi," and "Hello," with a
blank second line (`p5-07-hi-hello-…png`); search "address" finds neither address because nothing is
titled. The quick box has no title field; a 180-character citation becomes its own title; titling
and tagging one citation took P7 11 actions. Hovering a card cuts its preview from 230 to 128 px
(P6). There is no hover preview of the full text.
Fix direction: for an untitled item show the first non-greeting lines across both rows; offer an
optional title in the quick box (or "Rename" in the card menu); show the full text on hover or focus.

**H8. Item lists report focus on the container, never on the item; the Colours and Symbols tabs
expose no focus at all.** P2. Verified: Panel, Down, Down: `list box "Item list" {focused}`, the row
only `selected` (blind-1 H2: was "no focused element", now the container). Ctrl+Shift+Tab to
Colours: "no focused element exposed"; `slider "Hue"` and the two others carry no value. Symbols
grid: no focused element (`p2-11-symbols-focus.png`). Pinned chips: the strip `list box "Pinned
items"` reports focus, not the chip.
Fix direction: move accessibility focus to the current row (or expose it as the active descendant
and check that Narrator reads it); give the Colours tab an initial focus and its sliders values.

**H9. The bulk bar cuts its own labels, and its Tag popup is a keyboard dead end.** P4. Truncation
verified: three items selected in Main: "3 sele…", "Move to l…", a tag icon with "…", a pin icon
with "…", "Move to T…" in a 508 px bar (`coord-bulkbar-truncated.png`; `label "Tag" [475,674
11x28]`). Blind-1 L5 was a 3 px overflow: this is worse. Tester only: Tag > "New tag…" > type >
Enter leaves the popup open with no focus; Escape, Ctrl+Z, Delete are ignored until a mouse click
outside, and a click inside un-tagged all 7 (`p4-10-tag-popup-stuck-no-focus.png`).
Fix direction: size the buttons from their labels (the bar has room); after a tag is created keep
focus in the popup and let Escape close it.

**H10. Restoring a deleted list from the Trash brings it back empty; undoing a duplicate or a
restore leaves the copies in the Trash.** P4. Tester only. Delete list "Email replies" (6 items;
the dialog says "Its items move to another list on this board" without naming it); Trash > Restore:
"Restored 1 item", list count 0, the 6 items stay in "Errands". Ctrl+D x4 on 3 items, Ctrl+Z x4:
Trash 12 (`p4-08-…png`); backup restore then "Undo restore": Trash 10. Blind-1 M14 is still there.
Fix direction: restoring a list brings its items back (or the dialog and toast say they stay where
they went, by name); undo of a create removes the item outright.

**H11. The date button in the template editor inserts `{pickdate:Name|FORMAT}` and the pasted text
says "due on FORMAT".** P7. Tester only (`p7-19-fill-template-FORMAT.png`). The calendar in the fill
dialog shows one week row in a 440x459 window (`p7-21-fill-datepicker.png`).
Fix direction: insert a working default (`{pickdate:Date}`), treat the literal word FORMAT as "no
format", and size the dialog for the whole month.

**H12. Backup rows overlap: "Delete" of one backup sits on "Restore" of the next, and both rows are
named only by the date.** P4. Tester only: row 1 Delete `[1626,444 95x28]`, row 2 Restore
`[1626,452 95x28]`, 20 px shared; both "2026-11-30" ("Manual 3 KB", "Daily 3 KB"), same accessible
name (`p4-15-backup-list.png`).
Fix direction: row height from its content; add the time to the label and the accessible name.

**H13. "Move to Trash" is below the fold of the card menu, which is confined to the Panel.** P1,
P5, P6. Verified: right-click the first card: `list box "Item actions" [887,368 225x416]` holds 15
rows; "Move to Trash" is at y=782 to 810, the box ends at 784 (`p5-09-card-menu-delete-below-fold.png`).
The Help submenu is cut the same way (`p1-30-help-submenu-clipped.png`).
Fix direction: let menus leave the Panel window (a popup window), or shorten the menu (group the
copy and move rows) so the last row is in view.

### Medium

| # | Finding | Persona | Evidence / steps | Status | Fix direction |
|---|---|---|---|---|---|
| M1 | Symbols and Colours tabs are not in the Tab order; Left from the first list tab switches to them while focus is still reported on the list tab | P2 | `p2-10-panel-tabs.png`; only Ctrl+(Shift+)Tab reaches them | Tester only (Ctrl+Shift+Tab route verified) | One tab row for arrow keys and Tab (blind-1 M2) |
| M2 | Welcome is not the active window on first run and has no initial focus; "Skip" sits before Back/Next and ends the wizard without asking; a new "Test" button shifts the Tab order | P2, P3 | focus starts in the Panel behind it | Tester only | Activate Welcome, focus "Next"; Skip last in the order (blind-1 M21) |
| M3 | Search: Enter on "no matches" silently creates an item; an empty search says "6 matches in all boards"; the history dropdown covers the count and the first result; leaving search takes 1 to 3 Escapes | P1, P3, P5, P6 | sample, Ctrl+F, `zzqq`, Enter: `list item "zzqq"`, "Saved to Email replies" (`p5-12-search-nomatch-enter-creates.png`) | Create and count verified | Enter does nothing on no match (the "Create" button stays); no count for an empty query; dropdown below the count |
| M4 | Settings number fields cannot be typed into; a click gives no caret and Tab jumps to "Search settings" at the top | P4 | `spin button "Days in the Trash" value=30.0` after `99999` | Tester only | Blind-1 M12, still open |
| M5 | "Help > Tips" is promised by the Getting-started card and Welcome step 5, but no Help menu or palette has it; Tips is a tab of the window "Keyboard shortcuts" opens | P1 (P3 saw the tab) | Panel Help rows read: "Keyboard shortcuts", "Troubleshoot…", … | Menu rows partly verified | Add "Tips" to both Help menus and the palette |
| M6 | Template from the quick box: no hint of the field syntax; on a bad placeholder the editor opens scrolled to Title with the error above the fold; `{name}` in a plain Text item is saved and pasted literally with no hint | P1 | `p1-20-add-template-opens-editor-scrolled-to-title.png` | Tester only | Show `{field:Name}` under the box when Template is chosen; scroll to the error; offer "make this a template?" |
| M7 | The Panel tab strip holds two list names; with three lists "Scroll right" `[1056,428 24x24]` and "Add list" `[1088,424 28x32]` lie over the third tab `[1051,424 46x32]`, names are cut ("3IOL101") | P1, P6, P7 | sample tree; `p6-17-tabs-clipped.png`, `p1-11-new-list-tabs-overflow.png` | Boxes verified | Reserve the buttons' width; ellipsis inside the tab; a list menu when more than fit |
| M8 | Symbol search ranks unrelated emoji and icons first: "sum" gives mage, beer mug, speedboat, 14 icons, then ∑ as result 23; "less" finds no ≤; an icon says "Copied", a character "Pasted into Mail"; no symbol inserter in the item editor | P7 | sample, Symbols, Ctrl+F, `sum` | Ranking verified | Whole-word and prefix matches before fuzzy ones, characters first for maths words; add common names ("less than or equal") |
| M9 | The quick box offers Text / Link / Template only: pasted code is saved as proportional Text | P7 | `tester-p7.md` #4 | Tester only | Detect code or add the kind |
| M10 | Menus are `list box` / `list item` with no expanded, has-popup or disabled state; combo boxes expose no value and are silent while arrowing; radio groups behave three different ways | P2, P6 | `list box "Panel menu"`, rows `list item` | Roles verified | Blind-1 H10, still open in part |
| M11 | Settings ignores Escape and has no Close button or initial focus (Ctrl+W works); "Help: …" buttons do nothing when activated by keyboard; only the sections scrolled into view are in the tree | P2 | `tester-p2.md` #12, #13 | Tester only | Escape closes; focus the search field; open the help popup from the keyboard |
| M12 | Duplicate list names are allowed on one board ("Errands", "errands", "Errands"), boards refuse them; the delete-list dialog does not name the list that receives the items | P4 | `p4-06-duplicate-list-names.png` | Tester only | Same rule as boards; name the destination |
| M13 | "Manage boards": 420x1175 px for four rows, focus lost after every action, Ctrl+Z inert inside it, the start board's count cut off | P4 | `p4-03-manage-boards-1175px-tall.png` | Tester only; size may be X11 | Size to content; keep focus on the row; route undo |
| M14 | Toasts: "Saved to …" `[812,752 296x48]` covers the just-saved card and the Add/Cancel row; "Pasted into Mail" is gone after about 2 s and does not name the item; "Moved 1 item to Replies" has no Undo | P2, P5, P6, P7 | `p2-04-panel-saved-toast.png` | Tester only | Toast below the list or over the footer; name the item; Undo on move |
| M15 | Cards show "4" but the shortcut is Alt+4; pressing 4 starts a search | P5 | `p5-05-alt4-pasted-vs-digit-searches.png` | Tester only | Show "Alt+4" on hover or in the footer hint |
| M16 | Hidden and closed windows stay in the accessibility tree and disagree with themselves | P2 | `tester-p2.md` #17 | Tester only (AT-SPI) | Blind-1 M16, still open |
| M17 | A pressed toggle or selected segment uses the same blue outline as keyboard focus; in high contrast the selected segment is a 1 px outline plus bold; Theme shows "Light" while high contrast is on | P2, P3 | `p3-A19-theme-segment.png` | Tester only | Fill for selected, ring for focus; say "High contrast (from Windows)" |
| M18 | Editing a template opens at the bottom of the form with the cursor in Title: select-all and paste replaced the title; a plain item's editor also opened in Title for P6 | P6, P7 | `p7-20-edit-template-opens-scrolled.png` | Not reproduced on the sample template (focus in "Template text"); may need a titled item with options open | Always open at the top with focus in the text |
| M19 | After an edit is saved, or an item moved, the Panel list jumps back to the top | P5, P6 | caused P6's wrong move | Tester only | Keep the scroll position and the selection |
| M20 | Dark theme: disabled Undo/Redo 2.31:1; selected sidebar row about 1.4:1 against the sidebar | P3 | `tester-p3.md` #16 | Tester only | Blind-1 M22 was fixed for light only |

### Low

| # | Finding | Persona | Fix direction |
|---|---|---|---|
| L1 | Two outlined bars are drawn across the last visible row of every scrolled list (verified, `coord-last-row-bars.png`, `p6-31-strip-zoom.png`) | P3, P5, P6 | Blind-1 L1, still there |
| L2 | At 225 % scale: Symbols tab "Charac…" clipped, Colours "HEX" box and hint line cut (`p3-A26-colours-clipped.png`) | P3 | Blind-1 M11, still there |
| L3 | Welcome step 3: the two choice cards are 119 and 368 px wide (`p7-02-welcome-step3.png`) | P5, P7 | Equal widths |
| L4 | The "Create “…”" button is 93 px wider than the Panel (`p1-18-create-button-overflow.png`) | P1 | Elide the query |
| L5 | Getting-started tips are cut after about 30 characters with no tooltip | P1 | Wrap to two lines or add the tip |
| L6 | A long board name overlaps "Collapse sidebar" by 32 px; the error under "New tag…" wraps and is clipped; the Settings search field is clipped after Tab from a lower section | P4 | Elide; grow the popup; scroll into view |
| L7 | Palette: "board" lists non-matching commands above "Go to board" | P4 | Rank whole-word matches first |
| L8 | "New" opens a menu, not an item; the Main window opens on top of the Panel; double-click on a Main card does nothing visible | P5, P7 | Split button; place Main beside the Panel; open the editor |
| L9 | Welcome says import is "in Settings, under Import" (no such section); "Quick capture: Not set" and "Paste next" are not explained on step 2 | P1, P2, P5 | Name the real section; one line each |
| L10 | "Fill in template" opens at (180,2), far from the Panel (verified) | P1, P2 | Blind-1 L7; check on Windows |
| L11 | Two different "pins" (keep the Panel open; pin an item); a template's details say "Formats: Text" | P6, P7 | One word per thing |
| L12 | Accessibility small: placeholder help lines have role `unknown`; a tag chip is a toggle button with no pressed state; an item's name has no kind or tags; the focus tip "Commands (Ctrl+K)" covers "Filter" (`p2-12-main-focus.png`) | P2 | Role and state clean-up |
| L13 | "More options" from the quick box forgets the kind | P7 | Not reproduced: quick box Template, editor `Template {checked}` (blind-1 H12 fix holds); steps in `tester-p7.md` #5 |
| L14 | Moving a list to another board is only in "Edit list…" (Board combo), not in the list menu or the palette | P4 | Add "Move to board…" |
| L15 | First click on "+" after Escape showed only its tooltip (seen once) | P6 | Watch for a return of blind-1 H1 |

## Blind-1 findings: regressed or still present

Regressed:

- **L5** bulk-bar labels: was a 3 px overflow, now cut to "…" (H9).
- **M3** Fill dialog size: was too small at 225 %, now also shrinks after a failed paste, and the
  editor shrinks on "More options" at 225 % (H4).

Still present (whole or in part):

| Blind-1 | Now | Here |
|---|---|---|
| H2 Panel list has no accessibility focus | focus is on the list container, not the row | H8 |
| H3 focus lost after menus and dialogs | Panel menus fixed; bulk Tag popup and Manage boards still lose it | H9, M13 |
| H5 large text breaks the Panel | still; and the app setting needs a restart | H3 |
| H6 highlight contrast and offset | contrast fixed; offset still there, also in the default theme | H5 |
| H7 template errors | quick box now validates with a useful message; error still off-screen in the editor; no syntax hint | M6 |
| H10 segmented and menu roles | menus still list boxes without states; radio groups uneven | M10 |
| H14 tags | "Tags…" is in the card menu; adding a tag is still hard and loses the text on Save; no tag on the card | H2 |
| M2 Symbols/Colours not tabbable | same | M1 |
| M9 uneven Escape levels | 1 to 3 Escapes to leave search | M3 |
| M11 clipped tabs and colour hint at 225 % | same | L2 |
| M12 number settings not typable | same | M4 |
| M13 "Changes apply at once" not true | now for Text size and the Panel | H3 |
| M14 undo of duplicate leaves copies in Trash | same, also undo of restore | H10 |
| M16 closed windows in the tree | same | M16 |
| M21 Welcome not active, no focus | same; the window now fits | M2 |
| M22 selected sidebar / disabled contrast | light fixed; dark 1.4:1 and 2.31:1 | M20 |
| L1 bars over the last row | same | L1 |
| L7 Fill dialog far from the Panel | same | L10 |
| L9 role and state clean-up | part | L12, M10 |

Not seen again (taken as fixed; not all re-run step by step): H1 stuck tooltips (one doubtful
sighting, L15), H4 duplicate board on restore, H8 "Keep what you copy?" asked twice, H9 global
counts under a board, H11 Help over "Erase everything", H12 kind reset from the quick box (verified
fixed), H13 shortcut values and clear buttons (Delete clears), M1, M6 board names, M8 paste
confirmation for plain items, L2, L3, L8 (Reset buttons exist), L15 (the last list is remembered).
Not exercised this time: M4, M5, M15, M17, M18, M19, L16.

## What worked well

Welcome text ("keeps the text you paste again and again"); one-click paste and Alt+number; one-line
capture in 3 actions; a pasted URL becomes a Link by itself; search with highlighting, typo
tolerance and board/list location; `{name}` now answered with "use {field:name}"; the Fill dialog's
labels and live preview; drag to a tab and "Move to list…" across boards; undo exact through rapid
repeats; additive restore with a preview and "Undo restore"; high-contrast text 21:1, accent 14.4:1,
focus ring 14.4:1, no target under 24 CSS px; settings, pin and last list kept across restarts;
code line breaks, indentation and braces kept.
