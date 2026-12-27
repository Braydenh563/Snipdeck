# Blind test report, slot 4: first-time office worker, mouse-first, default settings

"What the app is for" (after welcome): it keeps text I paste again and again, so I can drop it into mail etc. with one click.
Evidence crops are in /opt/blind/reports/p4/. All runs started with `drive 4 start fresh --wipe`; data kept after that.

## Tasks (driver calls are approximate)

| Task | Result | Calls | Hesitated | Expected / happened |
|---|---|---|---|---|
| 1 welcome + tips | done | 15 | nowhere | 5 steps, then "See the tips" opened Help > Tips. Clear. |
| 2 save six, one twice | done | 14 | my items went into "Getting started" among the tutorial cards | Second save showed "Already saved" with Keep editing / Open it / Save anyway. Very good (title cut mid-word, #9). A pasted link stayed kind "Text". |
| 3 appointment template, send two | done | 30 | double-click on 10:00 took only "10"; had to drag | "Ask each time..." + select word + name it worked first time. "Use last answers" brought the name back for the second send. |
| 4 name + number asked | done | 12 | none | Same flow. Old values Sam/4471 stay pre-filled (#3). |
| 5 leave one blank | done with trouble | 4 | no | I did NOT know. No warning; pasted "order #" (#2). |
| 6 merge three cities | done with trouble | 16 | no merge button in the "3 selected" bar; found only by right-click. Multi-select done with Shift+Down (driver has no Ctrl+click) | "Make a template from these..." is great, but the question is called "Blank" and renaming it produced a syntax error (#5). |
| 7 delete, get back, find recent | done with trouble | 14 | "Recent" in the sidebar | Undo and Trash work. "Recent" is not recently used items (#7); found via sort menu "Recently used". Delete key removed a different row than the highlighted one (#1). |
| 8 Home board, delete, restore | done | 14 | none | Delete dialog and Trash entry say exactly what happens. Best part. |
| 9 brand colour | done with trouble | 16 | where to edit the saved colour; toast "Edit" was gone by the time I clicked | Save worked; formats for designer (HEX/CMYK) and developer (RGB/HSL) with "click pastes, Shift+click copies". After editing, the name still shows the old colour (#4). Actual sending not testable here. |
| 10 backup, delete, restore | done | 9 | none | "Back up now"; restore preview "3 items will be added... 15 already in your library, skipped". The later-added item was kept. Excellent. Trash still holds 3 duplicates (the app says so). |
| 11 reopen / in use / damaged | done | 9 | damaged | Reopen: all kept. In use: clear dialog, but see #8. Damaged: see #6. |

What I would do: reopen = carry on. In use = close the other program, press Quit, start again. Damaged = panic first, because my things are gone; only if I caught the short message would I go to Settings > Backups > Restore.

## Bugs

### 1. MAJOR: highlighted row and the item that Details / Delete act on are different
Steps: in the main list click a row (I had "Hi Sam..." selected), then New item > type > Save, three times; press Delete.
Saw: "Hi {field:Name|Sam}..." filled blue (selected), "Our York office..." with an outline, Details showing York. Delete removed York, not the blue row ("Moved 1 item to the Trash").
Measurement: a11y `list item "Hi {field:Name|Sam}, ..." [241,396 484x68] {focusable,selectable,selected}` while `label "Title: Our York office is open Monday to Friday." [758,36 327x21]`.
Looks like the highlight follows the item while the cursor stays at the old position. Seen once; not reproduced a second time.
Crop: two-selected.png

### 2. MAJOR: a question made with "Ask each time..." can be left blank and pastes silently
Steps: make template "Hi {field:Name|Sam}, thanks for your order #{field:Order number|4471}" > Use > empty "Order number" > Paste.
Saw: no warning or mark; Preview "Hi Sam, thanks for your order #"; pasted at once, toast 'Pasted "Hi ..., thanks for your order #..." into Mail' (the "..." hides whether values went in).
Inconsistent: a field without a suggested value shows "Required" and blocks with "This field is required". Everything made through "Ask each time..." gets a suggestion, so never gets that protection.
Crop: blank-field.png

### 3. MAJOR (risk): last customer's details are one click from going to the wrong person
Same template: Name and number come pre-filled with the original "Sam" / "4471", so "asked each time" can be answered by just pressing Paste. Also, on the order template the dialog offered "Name: John [Use last answers]", where John came from the appointment template, a different item. I would have expected answers to be per item. Visible in blank-field.png.

### 4. MAJOR: edited colour keeps the old colour's name
Steps: Panel > palette icon > type #0F6E56 > Save; main window > Saved colours > pencil > replace with #1D4ED8 > Save.
Saw: blue swatch and "#1D4ED8" under the title "#0f6e56 ≈ darkolivegreen" (list and Details heading). A colleague would be told the wrong value.
Crop: stale-colour-title.png

### 5. MINOR/MAJOR: merged template asks for "Blank", and renaming it is a trap
Steps: select the three city items > right-click > "Make a template from these...".
Saw: "Our {field:Blank} office...". I double-clicked "Blank" and typed City; double-click took "field:Blank" whole, giving "{City}", then a red wall of placeholder syntax ("This template can't be read: unknown placeholder..."). There is no plain "name this question" box as in "Ask each time...". The three city names are not offered as choices, and the originals stay (the dialog says so).
Crop: template-error.png

### 6. MAJOR: damaged library looks like total loss; the only explanation vanishes
Steps: `drive 4 start fresh --damaged`.
Saw: normal window with only the 5 tutorial cards, plus a toast "Your library couldn't be opened, so it was moved aside to snipdeck.damaged-20261222-1132 ... Settings > Backups and your data > Restore brings back a backup." 30 seconds later the toast was gone and nothing on screen mentioned it. Expected a dialog that stays, with a Restore button. Backups were still listed in Settings (8 KB/18 items manual, 3 KB daily). I did not perform the restore after damage.
Crop: damaged-start.png

### 7. MINOR (confusion): "Recent" is not what I used recently
After several pastes, sidebar "Recent 0", "No recent items. Turn on 'Keep what you copy in Recent' in Settings." It means clipboard history. Recently used items are only in the sort menu.

### 8. MINOR: "in use" screen has no Try again
`start fresh --inuse`, then `release`: the dialog stays ("Open data folder", "Quit" only). Details line is developer-like: "another Snipdeck is already using the data folder `/opt/blind/run/4/data`; close it and try again", while the text above says "Another program". Crop: inuse.png

### 9. POLISH: "Already saved" cuts the title mid-word
"This text is already saved as Thanks for your message, we will reply w in Getting started." No ellipsis or quotes. Crop: already-saved.png

### 10. MINOR: raw template code is the item's name everywhere
List, Panel, Details heading, tooltips and fill dialog show "Dear {field:Name|Maria}, your appointment is on {field:Day|Monday} at {field:Time|10:00}." I never typed any of that.

### 11. MINOR: Panel over-scrolled after saving items
After saving several items from the main window, the Panel showed one card ("More tips") and blank space below; scrolling up showed the other 10. Seen once. Crop: panel-blank.png

### 12. POLISH
- Trash: clicking the single item highlights it but Details says "Click one item to see its details." (trash-details.png)
- Inline "New item" editor (empty list): pressing "New item" again selects the whole draft, so the next typing overwrites it. I lost "Buy milk and bread" this way.
- Item tooltip covered the "Moved 3 items to the Trash / Undo" toast.
- Single-line items show an empty second line in the main list.

## Three worst moments
1. Delete removed a row I had not highlighted (#1).
2. Sent "order #" with no number and was not stopped (#2).
3. Damaged start: everything gone, explanation disappeared on its own (#6).

## What worked well
Welcome and Tips; "Ask each time..." (select a word, name it, Undo); "Use last answers" for a second send; live Preview; "Already saved"; "Make a template from these"; board delete/restore wording; manual backup and restore preview; colour formats with contrast results; reopen kept everything.

## Not tested / not testable here
Global hotkeys, tray, the text actually landing in another app, system clipboard features, file dialogs (none needed), Ctrl+click multi-select, keyboard-only use, long text, offline. Restore after the damaged start was not run. Double-click-to-use in the main list: one early attempt only selected the row; not re-checked, so not reported as a bug.
No crashes seen; app log not needed.
