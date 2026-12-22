# Snipdeck Windows play test

Report back by step number: "Step 52: the window came up, but the path was cut off". Every step has one number and
uses it once. Skip a step you cannot do and say which. Take a screenshot when something looks wrong.

How long: about 90 minutes in one sitting. Parts 1 and 2 matter most (about an hour). Part 3 is the rest of the old
checklist and can wait.

**Before you start**

- **Get the right version.** There is no published release yet, and `main` does not hold these fixes until you merge PR #5.
  Until then, download the work branch as a zip:
  `https://github.com/braydenh563/snipdeck/archive/refs/heads/claude/compassionate-pascal-pod8ux.zip`. Unzip it, open
  Command Prompt in that folder and run `Snipdeck.bat build`. The first build is slow. It opens your real library.
  A plain double-click on `Snipdeck.bat` does not work yet, because it looks for a published release.
- Where a step says `snipdeck.exe`, use `dist\snipdeck-app.exe` in that folder. With a version you built yourself, skip the
  steps that need the installer, the Store or a release: 41, 42, 43 and 51.
- Keep Notepad open beside Snipdeck.
- The Panel hotkey is **Ctrl+Shift+Y** on a new install (older installs keep **Ctrl+Alt+Space**). Settings > Shortcuts shows yours.
  The Picker is **Ctrl+Shift+Space**.
- Some steps use a **test library** so your real one is never touched. To make one, quit Snipdeck from the tray
  (right-click > Quit). Open Command Prompt in the folder that holds `snipdeck.exe`. Run
  `snipdeck.exe --data-dir C:\SnipA`. That starts Snipdeck on a separate, empty library in `C:\SnipA`. Quit it from its
  tray icon when the step says so. Delete the folder when you are done. Any empty folder name works.
  Quit the normal Snipdeck first, or the two compete for the same shortcuts.
- Steps that use your own library say so.

**Numbers.** Steps 1 to 42 keep the numbers you already used, with two swaps (see the table at the end). The two lists
that both used 43 to 48 are now one list: 43 to 45 are the Explorer steps, and 46 to 51 are capture, paste stack,
backups, date format, crash report and portable update. New steps are 52 and up. Steps 3 and 4 you already passed; they
are marked **DONE** and you can skip them.

---

# Part 1: fixes for things you reported (run these first)

Each says which report it answers. A merged fix is not a fix that works on your PC until you run its step.

### Step 5 · Alt+Tab closes a Panel drop-down (your report: Alt+Tab did not close it; fixed in #224)
- Open the Panel, then open its **⋯** menu.
- Press Alt+Tab to Notepad.
- Expect: the drop-down closes. Nothing else moves.
- Repeat with a click away and with Esc. Expect: it closes each time.

### Step 8.1 · Typing after opening the Panel (your report: typing did nothing; fixed in #230)
- Click into Notepad.
- Press the Panel hotkey.
- Type a few letters without clicking anything.
- Expect: the letters go into the Panel's search box, and the first letter is not lost.
- Press Esc to hide the Panel, then type. Expect: the letters go to Notepad.
- Open the Panel, collapse it, open it again and type. Expect: the letters go into the search box again.

### Step 8.2 · Finding the shortcuts, and the Picker (your report: you did not know Ctrl+Shift+Space existed; fixed in #229 and #238)
- Rest the mouse on the tray icon. Expect: the hover text has a line like "Open Panel: Ctrl+Shift+Y" and one for the Picker.
- Right-click the tray icon. Expect: Open Panel and Open Picker show their shortcut at the right of the entry.
- Expect: **Take screenshot** shows no shortcut (it has none).
- In Settings > Shortcuts change the Panel shortcut. Expect: the tray menu and hover text show the new one at once.
- Click into Notepad and press Ctrl+Shift+Space. Expect: the Picker opens beside your text cursor.
- Click each filter chip under the search box in turn. Then type a search with no results. Expect: the Picker window keeps the same height every time (room for 9 rows).

### Step 10 · Shift+click copies, plain click pastes (your report: Shift+click pasted, then plain clicks only copied; fixed in #221)
- Put the cursor on an empty line in Notepad.
- Open the Panel with the hotkey and Shift+click an item. Expect: nothing is typed. The text is only copied.
- Press Ctrl+V in Notepad. Expect: it pastes.
- Open the Panel again and plain-click a different item. Expect: it is typed into Notepad and the Panel hides.
- Repeat the plain click three times in a row, with a Shift+click between them. Expect: every plain click pastes and every Shift+click only copies. You never have to close and reopen the Panel to fix it.

### Step 11 · Paste into VS Code, Word, Chrome and Edge (your report: it worked only after the workaround; fixed in #221)
- Paste an item by plain click into Word, VS Code, a Chrome or Edge text box, and Notepad, one after the other.
- Expect: it pastes in each. After about half a second Ctrl+V gives back what you had copied before.
- Undock the Panel, dock it again, then paste into VS Code. Expect: it pastes.

### Step 13 · Edge password copies stay out of Recent (your report: an Edge password copy showed in Recent; fixed in #216)
- Panel > Recent (the clock tab). If asked "Keep what you copy in Recent?", choose Yes.
- In Edge open `edge://wallet/passwords` (in Chrome `chrome://password-manager/passwords` if you have it) and reveal a saved password.
- Press its Copy button. Expect: nothing new in Recent.
- Select the revealed text and press Ctrl+C. Expect: nothing new in Recent.
- Copy text in an InPrivate window. Expect: nothing new in Recent.
- If any of these shows in Recent, send me the address bar text of that page.
- Optional: copy a password from a password manager. Expect: it does not show in Recent.

### Step 14 · Styles: readable letters and Reset (your reports: no way to reset a style; fixed in #225)
- Panel > Symbols > **Styles**. Type `Snipdeck` in the box (it says **Type text to restyle**).
- Expect: every style row shows readable letters, no empty boxes. Tell me which rows show boxes.
- Click one style. Expect: the text changes.
- Press **Reset**. Expect: the text goes back to plain letters.
- Press **Undo**. Expect: the style comes back.

### Step 15 · Format rows show and paste their look (your report: the formatting options make no difference; fixed in #225)
- In Styles, look at the rows that start with **Format:** (bold, italic, bold italic, underline, strike).
- Expect: each row shows its own look, so they are visibly different from each other.
- Click **Format: bold** with Notepad as the target. Expect: look-alike bold letters are typed (Notepad cannot hold formatting).
- Do the same with Word as the target. Expect: real bold text in Word's own font.
- Shift+click one. Expect: it is copied only.

### Step 16 · Icons paste at once (your report: an icon only copied, and tooltips got in the way when scrolling; fixed in #240)
- Open Paint (or Word) and make it the target.
- Panel > Symbols > **Icons**. Click an icon. Expect: it pastes as a picture at once, with no Ctrl+V.
- Shift+click an icon. Expect: it is copied only.
- Scroll the grid with the pointer resting on it. Expect: no tooltip shows or stays while it scrolls.

### Step 17 · Colours: the eyedropper, and clearing (your report: Ctrl+I only worked after visiting another tab; no way to clear; fixed in #230, #244 and #247)
- Panel > Colours. Press **Ctrl+I**. Expect: the screen freezes, you click a pixel, and that colour is picked.
- Do it again and press Esc. Expect: the Panel comes back normally.
- Collapse the Panel, open it again with the hotkey and press Ctrl+I without clicking anywhere first. Expect: the picker starts.
- Press **Clear** beside **Recently used**. Expect: that section empties and a message offers **Undo**. Press Undo. Expect: the colours come back.
- Press **Remove all (N)** beside **Saved**. Expect: the saved colours go to the Trash and a message offers **Undo**. Press Undo. Expect: they come back.

### Step 19 · Tray tooltip (your report: the tooltip was a plain "Snipdeck"; fixed in #229)
- Rest the mouse on the tray icon for a second.
- Expect: a tooltip with "Snipdeck" and a line each for the Panel and Picker shortcuts. No line is cut short.
- Choose Pause shortcuts in the tray menu. Expect: the tooltip says "Snipdeck (shortcuts paused)". Turn them back on.

### Step 22 · F1 opens the user guide (your report: F1 only worked when the Panel was properly focused; fixed in #230)
- Open the Panel with the hotkey and press **F1** straight away, without clicking.
- Expect: the user guide opens in the browser.
- Collapse the Panel, open it again and press F1. Expect: the same.
- Rest the pointer on a few buttons and help icons. Expect: tooltips show fully and in front, not cut off. (You already saw tooltips show.)

### Step 25 · Windows Hello is offered at the first unlock after a restart (your report: Hello only appeared after typing the password; fixed in #226)
- Settings > Privacy: set a master password, then turn on **Unlock with Windows Hello**.
- Quit Snipdeck from the tray and start it again.
- Use a sensitive item.
- Expect: the unlock window offers Windows Hello straight away, with the password as the other choice. Hello (face, fingerprint or PIN) unlocks it.

### Step 27 · 225 % text size: Settings and Panel (your report: squished and overlapping Settings rows, a cut-off Panel footer; fixed in #248)
- Settings > Appearance > **Text size** > 225 %.
- Open Settings and go through every section. Expect: no label wraps word by word, the "?" help button is never behind a control, and the shortcut and Theme rows put their control under the title.
- Open the Panel. Expect: the header icon buttons are centred beside the board name and bigger, and the tab buttons are bigger.
- Expect: the **Open Main window** button at the bottom is whole, not cut off at the right edge.
- Open an item editor. Expect: nothing is cut off.
- Make the Panel as narrow as it goes. Expect: it stops at a width where everything still fits (about 370 px was measured in tests).
- Leave 225 % on for steps 56 and 57, then set it back.

### Step 36 · Save a file from Explorer, with a toast you can see (your report: no notification, and not clear that only the text is saved; fixed in #215 and #217)
- Make a text file with a few lines. Right-click it in Explorer. (Windows 11 Setup build: choose **Show more options**, or press `Shift+F10`.)
- Collapse the Panel to its dock handle at a screen edge. Choose **Save contents to Snipdeck**.
- Expect: no window opens. A toast shows on the screen with "Added to {list} as text. The file itself is not kept.", plus **Undo** and **Edit**.
- Expect: the file's text is at the top of an ordinary list (the list the Panel last showed, never a palette) with the file's name as its title.
- Press **Undo**. Expect: it is removed.
- Show the Panel on the Colours tab and save a file again. Expect: the item still goes to an ordinary list, and the toast names the list.

### Step 46 · Quick capture, and its toast (your report: no notice on screen and no Undo while the Panel was docked; fixed in #215)
- Settings > Shortcuts: note the **Quick capture** shortcut (`Ctrl+Alt+C` on a new install).
- Collapse and dock the Panel at a screen edge.
- Select a few words in Notepad and press the chord.
- Expect: a toast shows on the screen saying "Saved to <list>" with **Undo**. The words are a new item at the top of that list.
- Press Undo. Expect: the item is gone.
- Press the chord with nothing selected and some text copied. Expect: the clipboard text is saved.
- Press it with nothing selected and nothing copied. Expect: a toast says "Nothing to capture: select or copy text first".
- Switch to a **German or Polish keyboard layout** (AltGr is Ctrl+Alt there). Type a word with `ł`, `ę` or `@` in another app. Expect: nothing is captured while you type. Tell me if a toast appears.

### Step 62 · The collapsed dock strip has round corners and no black box (your report: square corners, then a black box; fixed in #222)
- Settings > Opening the Panel: set **Dock to** the Right edge. Set **Open a docked Panel by** to Hover and click.
- Let the Panel tuck into its thin tab. Look at its corners.
- Expect: the two corners away from the screen edge are round, and there is no black or dark rectangle behind the tab.
- Do it on the other edges, in light and dark theme. Tell me which edge or theme shows a box.
- Expand the Panel again. Expect: it is whole, with no clipped corners.

### Step 63 · The Panel comes back after unlocking (your report: it stayed hidden after unlock; fixed in #224)
- Set a master password (Settings > Privacy). Choose **Lock now** in the tray menu.
- Open the Panel and use a sensitive item (or open Recent), so it asks you to unlock.
- Unlock with the password. Expect: the Panel is on screen again by itself and takes the keyboard.
- Repeat, but press Esc to hide the Panel while the unlock window is open. Expect: after you unlock, the Panel stays hidden.

### Step 64 · Paste into the Styles Find and Replace boxes (your report: Ctrl+V pasted into the app behind the Panel; fixed in #230)
- Copy a word in Notepad.
- Panel > Symbols > Styles. Press **Find** (beside Copy all and Paste all). Find and Replace boxes show.
- Click into the Find box and press Ctrl+V. Expect: the word goes into the box, not into Notepad.
- Do the same in the Replace box. Expect: the same.

---

# Part 2: features never run on Windows

Anything that differs from "Expect" is a real finding. Steps 52 to 55 use test libraries (see the top).

### Step 52 · The start-up failure window (#243)
- Make `C:\SnipD`: run `snipdeck.exe --data-dir C:\SnipD`, then quit it from its tray icon.
- Open PowerShell and run `$f = [IO.File]::Open('C:\SnipD\snipdeck.db','Open','ReadWrite','None')`. Leave the window open. This holds the library file the way another program would.
- In Command Prompt run `snipdeck.exe --data-dir C:\SnipD`.
- Expect: a window headed "Snipdeck couldn’t open your library" with a sentence that another program is using the library. It shows "Your Snipdeck folder" with `C:\SnipD`, and a "Details" line.
- Expect: the buttons are **Open data folder** and **Quit**. There is no "Start a new library…" button (it only shows for a failed update or a failed read).
- Press **Open data folder**. Expect: Explorer opens `C:\SnipD`, and the window stays.
- Press **Quit**. Expect: Snipdeck exits and no tray icon remains. Run it again and press Esc in the window. Expect: the same.
- In PowerShell run `$f.Close()`, then start it again. Expect: Snipdeck starts normally.
- If Snipdeck instead sets the library aside or shows no window, send me what happened.
- Not covered: the "Start a new library…" button. I found no safe way to make it appear on purpose.

### Step 53 · Restore a password-protected backup (#228)
- Quit your normal Snipdeck. Run `snipdeck.exe --data-dir C:\SnipA`.
- Add a normal item "plain one" and a **Sensitive** item "secret one" (item editor).
- Settings > Privacy > **Set password…** and set `test-password-1`.
- Settings > Backups and your data > **Back up now**. Expect: a new row, and the line above shows the time.
- Press **Open backups folder** and keep that window. Quit this Snipdeck from its tray.
- Run `snipdeck.exe --data-dir C:\SnipB` (a new, empty library). Settings > Backups and your data > **Open backups folder**.
- Copy the backup file from `C:\SnipA`'s backups folder into this one. Close and reopen Settings so the row shows.
- Press **Restore** on that row. A preview opens. Press **Restore** in the preview.
- Expect: the preview closes, the unlock window opens, and a message says "This backup is protected by a master password. Enter it, then restore again. Or close the window and restore again without its sensitive items."
- Type a wrong password. Expect: an error, and nothing is restored.
- Type `test-password-1`. Then restore again: **Restore** on the row, **Restore** in the preview.
- Expect: "plain one" and "secret one" are both in the library, and "secret one" can be revealed after you unlock.
- Quit from the tray.

### Step 54 · Close the backup's password window without a password (#228)
- Start a new empty library with `snipdeck.exe --data-dir C:\SnipC`. Copy the backup file from step 53 into its backups folder (**Open backups folder** in Settings).
- Press **Restore** on that row, then **Restore** in the preview. The unlock window opens.
- Close the window without typing anything.
- Restore again (row, then preview). Expect: "plain one" comes back, and the message reads "Restored N items from the backup. 1 sensitive item was left out: it could not be unlocked." N also counts the starter items, so it is more than 1.
- Restore a third time (row, then preview). Expect: it asks for the password again.

### Step 55 · Restore a backup made under another Windows account (#228, user guide)
Needs a second Windows account on this PC (Windows Settings > Accounts > Other users > Add account; a local account is fine).
- In your own account run `snipdeck.exe --data-dir C:\SnipE`. Add a normal item and a **Sensitive** item. Do not set a password.
- Settings > Backups and your data > **Back up now**. Copy the backup file to `C:\Users\Public`. Quit Snipdeck.
- Switch user (do not sign out) to the other account. Run Snipdeck there on a new library.
- Settings > Backups and your data > **Open backups folder**. Copy the file into it. Close and reopen Settings so the row shows.
- If that account cannot open Snipdeck, copy the Snipdeck folder to `C:\Users\Public` and run it from there.
- Press **Restore** on that row. Expect: a preview that says 1 sensitive item was skipped. Press **Restore** in the preview.
- Expect: the normal item comes back, and the message reads "Restored N items from the backup. 1 sensitive item was left out: it could not be unlocked." No crash, and no password window.
- Switch back to your account and delete the copied files.

### Step 56 · Main window height at 225 %, and on a second monitor (#248)
Run it with 225 % text size on (step 27). A second monitor, ideally with another display scale, is the best test.
- Put the mouse on the second monitor. Open Main by double-clicking the tray icon.
- Expect: Main opens inside that monitor's work area. Its bottom edge is not under the taskbar.
- Drag Main's bottom edge upward. Expect: it gets shorter, and you can resize it. It does not refuse at a minimum taller than the screen.
- Drag Main to the other monitor, close it and reopen it with the mouse on that monitor. Expect: it fits there too.
- Known gap: dragging an open Main onto a smaller monitor may not shrink its limit. Tell me what you see.
- Tell me your screen sizes and scales.

### Step 57 · The "New item" button in Main (your report: the + was extended; fixed in #248)
- In Main look at the toolbar at 100 % and at 225 %.
- Expect: **New item** is as tall as the Detail-pane button next to it. With only the icon showing it is a square, not wider than tall.
- Rest the pointer on it. Expect: its tooltip shows over the button.

### Step 58 · "Saved colours" list name (#247)
Best on a library that already has the old list called "Colours".
- Open Main and look at the list that holds your saved colours.
- Expect: it is called **Saved colours**. A list that was exactly "Colours" and held a colour was renamed once.
- Rename a list yourself to "Colours" and restart Snipdeck. Expect: it is not renamed again.
- Save a colour in the Panel's Colours tab. Expect: the toast reads "Saved to Saved colours".
- Tell me if the old "Colours" list is still there, or if two lists exist.

### Step 59 · "Remove all (N)" counts (#247)
- Save 5 or more colours. Open Panel > Colours.
- Expect: the button reads **Remove all (5)**, the number of saved colours (also when there are more than the 24 shown).
- Narrow the Panel and set the text size to 150 %. Expect: the button drops under the **Saved** title if they do not fit, and the title stays readable.
- Press the button. Expect: a message "Moved 5 saved colours to the Trash" with **Undo**. Undo brings them back.

### Step 60 · Undo after a move and a delete (#246)
Use a test list with three items named P, D and X, in that order.
- In Main, move D to the Trash. Expect: a message with **Undo**.
- Choose **Move to list…** on X and move it to another list. Expect: a message "Moved 1 item to …" with **Undo**.
- Press `Ctrl+Z`. Expect: X is back in the first list, right after P.
- Press `Ctrl+Z` again. Expect: D is back too, and the order is P, D, X.
- Press `Ctrl+Y` twice. Expect: D deleted and X moved again, no item lost or doubled.
- Repeat, but press `Ctrl+Z` on a sensitive item you duplicated. Expect: the copy goes to the Trash.

### Step 65 · The start-up failure window's text can be copied (never run)

After Step 52, on the failure window:
- Press Tab. Expect: the folder path gets a focus ring and is selected. Ctrl+C, then paste into Notepad: the path.
- Drag over the line under **Details**, Ctrl+C, paste: the error text.
- Drag the window as narrow and short as it goes. Expect: the buttons stay visible.

### Step 66 · "Updating your library…" (never run; needs a repository checkout)

Quit Snipdeck (tray > Quit). In PowerShell, in the checkout:

```powershell
$env:SNIPDECK_OLD_LIBRARY = "$env:TEMP\snipdeck-old"
cargo test -p snipdeck-store --lib write_a_version_10_library -- --ignored
snipdeck.exe --data-dir $env:SNIPDECK_OLD_LIBRARY
```

- Expect: a small window **Updating your library…**, then it closes and Snipdeck starts. It may only flash on a fast PC.
- Expect: a notice that Snipdeck found a problem in the library. The test library has a search index with no items behind it.
- Note: whether it showed, stayed responsive (no "Not responding") and left no extra taskbar entry. Delete `%TEMP%\snipdeck-old` afterwards.

### Step 26 · Start with Windows (never run)
- Settings > Opening the Panel: turn on **Start with Windows**. The note says Snipdeck waits in the tray so the shortcuts work after you sign in.
- Open Windows Settings > Apps > Startup. Expect: Snipdeck is listed and On.
- Sign out and back in. Expect: Snipdeck is in the tray with no window, and the Panel hotkey works.
- Set **When Windows starts** to **Show the Panel**. Sign out and in. Expect: the Panel is shown.
- Turn **Start with Windows** off. Sign out and in. Expect: Snipdeck does not start.
- With 225 % text size look at this row too. Expect: it is not squished.

### Step 61 · Start with Windows when Windows has it switched off (never run)
- With Start with Windows on, open Windows Settings > Apps > Startup and switch Snipdeck Off.
- Open Snipdeck's Settings > Opening the Panel.
- Expect: the row says "Windows has Snipdeck switched off under Settings > Apps > Startup. Switch it on there."
- Switch it back On in Windows and reopen Settings. Expect: the usual note returns.

### Step 23 · Add a Japanese or Chinese keyboard (optional, never run)
- Windows Settings > Time & language > Language & region > Add a language. Pick Japanese or Chinese.
- Press Win+Space to switch to it.

### Step 24 · Type with the IME (optional, never run)
- Type in the Panel's search box, then in an item editor.
- Expect: the candidate window shows beside the cursor, and the text you choose arrives. No letter is lost.
- Switch back to the English keyboard and press the Panel hotkey. Expect: it still works.

### Step 29 · Paint after a show (never run on Windows)
- Open the Main window and pick an item that is a colour. Use **Open in Colours** (item menu).
- Try it with the Panel hidden, docked and tucked, and on a second monitor with another display scale.
- Expect: the Panel appears with the Colours tab drawn at once, with no click. Failure is a dark rectangle with only a blinking text caret until you click it.

### Step 30 · Trash rows draw cleanly (never run)
- Main > Trash with several items, one selected. Click, scroll and hover over rows.
- Expect: each row shows its title above its preview, nothing drawn over anything.
- Tell me the Windows display scale, and whether a bad frame fixes itself on hover or scroll.

### Step 31 · Hello asks twice, not three times (never run)
- Settings > Privacy with a master password set: turn on **Unlock with Windows Hello**.
- Expect: Windows asks for Hello exactly twice (once to make the key, once to use it).

### Step 32 · Hello asks once after a restart (never run)
- Quit and restart Snipdeck, then reveal a sensitive item.
- Expect: Hello asks once and the item unlocks.

### Step 33 · The lock icon and Lock now (never run)
- While unlocked: the Panel footer shows an open lock and the Privacy row says "Sensitive items are unlocked now…".
- Right-click the tray icon and choose **Lock now**. Expect: it locks and the footer lock closes.
- Unlock again. Try the footer lock, the Panel's ⋯ menu > **Lock now** and Settings > **Lock now**. Expect: each locks.

### Step 34 · Win+L locks (never run)
- Unlock, then press Win+L and sign back in.
- Expect: the footer lock is closed and using a sensitive item asks again.

### Step 35 · The Explorer right-click entries show up (never run)
- Install the **Setup** build, make a text file with a few lines and right-click it in Explorer.
- Expect on Windows 11: the entries are not in the first menu. **Show more options** (or `Shift+F10`) lists **Save contents to Snipdeck** and **Save path to Snipdeck** with the Snipdeck icon.
- Expect on Windows 10: they are in the one menu.
- Tell me which Windows you have.

### Step 37 · Save path, with Snipdeck closed or started by Windows (never run)
- Quit Snipdeck (tray > Quit) and choose **Save path to Snipdeck** on any file.
- Expect: Snipdeck starts (in the tray, no window) and the path is saved as a Text item.
- Do the same with Snipdeck started by Windows (hidden, step 26).
- Tell me if nothing happens, or if a second Snipdeck stays running.

### Step 38 · Pictures and files that must be refused (never run)
- Right-click a PNG picture and choose **Save contents to Snipdeck**. Expect: an Image item.
- Try a JPEG, a program (`.exe`), an empty file and a file over 2 MB. Expect: each says "Nothing was added…" and saves nothing.
- Right-click a folder. Expect: no Snipdeck entries only if Windows hides them. Tell me what you see.

### Step 39 · Several files at once (never run)
- Select 3 text files and choose **Save contents to Snipdeck**. Expect: three items in the order Explorer lists them, with one toast and one Undo for all three.
- Try it with Snipdeck running and with Snipdeck closed. Expect: with it closed there is no "did not answer" box.
- Setup and portable builds: tell me if you get one toast per file.
- Select 16 files. Expect: the Setup and portable builds hide both entries.
- Select 25 text files in the **Store** build. Expect: 20 items and "Some were skipped".

### Step 40 · The Explorer setting and language (never run)
- Settings > Opening the Panel: turn **Show Snipdeck in the Explorer right-click menu** off. Expect: the entries are gone at once (Store build: after reopening the menu).
- Turn it on. Expect: they return.
- Change the language (Settings > Appearance) with it on. Expect: the entry text follows the language.
- With it off, close Snipdeck, add the entries back with `reg import` (or copy the keys under `HKCU\Software\Classes\*\shell\Snipdeck.SaveFile`) and start Snipdeck. Expect: they are removed again (Setup and portable builds).

### Step 41 · Store build: entries in the first menu (never run)
- **Store build** only: right-click a file.
- Expect on Windows 11: **Save contents to Snipdeck** and **Save path to Snipdeck** are in the **first** menu.
- Tell me if they are missing, show the wrong text or no icon, or if choosing one does nothing.

### Step 42 · Uninstall removes the entries (never run)
- Setup build: uninstall.
- Run `reg query "HKCU\Software\Classes\*\shell\Snipdeck.SaveFile"`. Expect: it finds nothing, and the menu entries are gone.

### Step 43 · Fresh install writes nothing until the app starts (never run)
- Setup build, fresh install with the Explorer setting never touched: run `reg query "HKCU\Software\Classes\*\shell\Snipdeck.SaveFile"` before the first start.
- Expect: not found (Setup writes it only when the app starts with the setting on).
- Turn the setting off, then uninstall. Expect: nothing left under `HKCU\Software\Snipdeck`.

### Step 44 · Network shares and very long paths (never run)
- Right-click a file on a network share written as `\\server\share\a.txt`, then one with a path over 260 characters. Choose **Save contents to Snipdeck**.
- Expect: no usage box. A toast says the files were not added.
- Do the same with Snipdeck closed. Expect: the Panel does not open, only the toast shows.

### Step 45 · A file with a password line becomes Sensitive (never run)
- Right-click a text file that contains a line like `password: hunter2-correct-horse` and choose **Save contents to Snipdeck**. Expect: the item is Sensitive.
- Lock the library behind a master password first and save two files (one with that line). Expect: the plain file is saved, the other is counted as skipped, and Undo works.

### Step 47 · Paste stack (never run)
- In the Panel open the menu of three items and choose **Add to paste stack** on each, in a chosen order.
- In Notepad press the Paste next chord (`Ctrl+Shift+U`) three times. Expect: the items arrive in that order, the strip counts them, and the Panel stays shown.
- Press it once more. Expect: a message says the stack is finished.
- Try the strip's **Back** and **Restart** buttons, and give them shortcuts in Settings > Shortcuts.
- Do it in Notepad and in a browser with three pinned items. Expect: each press pastes the next item, and the clipboard you had before comes back afterwards.

### Step 48 · Back up and restore on your own library (never run)
- Settings > Backups and your data: press **Back up now**. Expect: the line above the list shows the time of the new backup and a new row appears.
- Set **Daily backups to keep** to 1 and back up again. Expect: only the newest one is kept.
- Delete an item, then press **Restore** on that backup. Expect: the missing item comes back and nothing is removed. The Trash is not in a backup.

### Step 49 · Date and time format (never run)
- Settings > Typing > **Date and time format**: choose another format.
- In the Panel use an item with `{date}` and `{time}`. Expect: the pasted text uses the chosen format. `{date:%d %B %Y}` still uses its own.
- Switch the Windows region (Settings > Time & language > Region) and use it again with the format left on the regional one. Expect: the text follows the new region after a restart.

### Step 50 · Native crash report (never run; needs a debugger or test build)
- Run `snipdeck.exe` from a throwaway console and trigger an access violation. The crash handler runs only for a native fault, not a Rust panic.
- Expect: `%LOCALAPPDATA%\Snipdeck\logs\crash-<date>-<time>.txt` exists with the version, the Windows build, the code, the address and "backtrace: (not walked".
- Expect: on the next start the app offers the report.
- Tell me if the process hangs instead of closing, or if the file is empty.

### Step 51 · Portable update with a library in app.old (never run)
- In a portable launcher folder (an empty `portable` file beside `snipdeck.exe` in `app\`, one item saved), make `app.old\data` by hand (copy `app\data` there).
- Run `Snipdeck.bat update`. Expect: it stops with "an earlier update left a portable library in ...app.old" and deletes nothing.
- Delete `app.old` and run it again. Expect: the update finishes and the item is still there.

### Step 28 · Narrator (optional, never run)
- Press Win+Ctrl+Enter to start Narrator. Tab through the Panel.
- Expect: it reads each button and item as you move. Press the same keys to stop it.

---

## Added 2026-12-22 (never run)

Each step names the pull request it checks. Skip one whose pull request is not merged yet.

### Step 70 · Ordinary pastes still paste (#260)
- Paste an item from the Panel into Notepad, a browser text box, Word and a **Save As** name box. Expect: the text is typed there, with no "Copied" message.
- In Notepad, save the file under a new name, then paste again. Expect: the same.

### Step 71 · Pasting from the Main window (#260)
- Click into Notepad, open Main from the tray, paste an item. Expect: Notepad comes forward and gets the text.

### Step 72 · The target is gone (#260)
- Click into Notepad, open the Panel, close Notepad from the taskbar, click an item.
- Expect: nothing is typed, or the text goes to the window the Panel now names. If it was copied instead: "Copied. The window you were using went away." and Ctrl+V gives the item.

### Step 73 · Alt+Tab during a template (#260)
- Make a template `Ann{key:enter}{key:enter}Lee`. Paste it into Notepad and press Alt+Tab at once. Do this 5 times.
- Expect: no text or Enter lands in the other window. If it stopped part-way, a "Copied" message shows and Ctrl+V gives the rest.

### Step 74 · Two pastes close together (#260)
- Click two Panel items quickly over Notepad. Expect: both, in order.
- Click two quickly, then Alt+Tab. Do this 5 times. Expect: the second is not typed into the other window. "Nothing was pasted: another window came to the front. Go back to the first one and try again." may show.

### Step 75 · Paste stack over an awkward target (#260)
- Make a stack of three and use **Paste next** over Notepad. Expect: each once, in order.
- After "Copied. The window you were using went away." the next **Paste next** offers the same item.
- Run Notepad as administrator and paste next. Expect: "Copied. Notepad runs as administrator, so Snipdeck can't paste into it." and the stack moves on.

### Step 76 · A half-filled template form (#260)
- Start a template with a field from **Paste next**, type half an answer, click Notepad over the form, press **Paste next** again. Expect: the form comes forward with your half answer kept.

### Step 77 · Quick capture gives your clipboard back (#260)
- Copy ORIGINAL, select other text in a browser, press the Quick capture shortcut, then Ctrl+V in Notepad. Expect: ORIGINAL.
- Repeat with nothing selected, with an image copied first, and with Ditto running if you use it.
- If "Couldn't put back what you had copied: another program kept the clipboard busy" shows, the copied text must be in the library as an item.

### Step 78 · Pin during a large import (#260)
- Start a large import and pin an item in Main meanwhile. Expect: "An import, a backup or an export is still running. Try again when it has finished."

### Step 79 · Trigger hint and Tab (#260)
- With trigger suggestions on, type the start of a trigger in Notepad and press Tab while the hint shows. Expect: the item is inserted.
- Let the hint go away, then press Tab. Expect: an ordinary Tab.

### Step 80 · Replace changes the match you found (#259)
- Main > **New item**, kind Text, content `cat one cat two cat three`. Press Ctrl+F, type `cat`, press Enter. Expect: the first `cat` is highlighted.
- Open Replace (the chevron) and type `fox` in "Replace with". Expect: the first `cat` stays highlighted.
- Press **Replace this match**. Expect: `fox one cat two cat three` with the second `cat` highlighted. Press it again: `fox one fox two cat three`.
- In a text of 30 or more lines, select a word near the top, scroll down, click the find box. Expect: the view does not jump back.

### Step 81 · The picked day in a template (#257)
- Use a template with `{pickdate:Due}`, type a date, open the month grid, pick another day. Expect: the box and the preview show the same day.

### Step 82 · Clipboard history leaves out passwords (#255)
- Copy `password: hunter2` and then a normal sentence. In Settings, import the clipboard history. Expect: the sentence is imported, and one entry is reported as looking like a password or key.

### Step 83 · Explorer: several files with an empty one (#255)
- In Explorer select a `.txt` file and an empty file and use **Save contents to Snipdeck**. Expect: a toast saying it was added as text only and some were skipped.

### Step 84 · Importing from a running Ditto (#255)
- With Ditto running and busy, import its database. Expect: the import works, or "in use by another program". Never "not a Ditto database".

### Step 85 · A backup made with an older password (#262)
- In a test library set a master password and make a backup. In a new data folder set a different password and restore that backup. Expect: it asks for the **backup's** password, and the sensitive items open after a restart.
- Close that password window and restore again. Expect: the message says how many items were left out.

### Step 86 · A backup from another Windows account (#262)
- Copy a backup made under another Windows account. Preview, restore and **Rebuild from backup** it. Expect: each says the key belongs to another account or PC, with the number of items.

### Step 87 · Lock during Rebuild from backup (#262)
- On a large library start **Rebuild from backup** and at once press Win+L. Unlock Windows. Expect: Snipdeck is locked, and nothing is lost.
- Repeat with **Lock now** instead of Win+L. Expect: Snipdeck stays locked.

### Step 88 · Typed triggers after sleep or a busy PC
- Put the PC to sleep, wake it, type a trigger in Notepad. Expect: it expands.
- Try again after a spell of heavy load (a large build or a game). Expect: the same, with no restart of Snipdeck.

### Step 89 · Held keys and Caps Lock with a trigger
- Hold Shift while typing part of a trigger; then try releasing Ctrl or Alt late, just before the trigger ends. Expect: the right text, and no menu or shortcut fires in Notepad.
- Turn Caps Lock on at the lock screen, sign in, type a trigger. Expect: it expands, or nothing happens; no garbled text.

### Step 90 · Paste with Word or Excel content copied
- Copy a formatted table in Excel (then in Word). Paste a Snipdeck item into Notepad. Press Ctrl+V back in Excel or Word. Expect: your table, with its formatting.

### Step 91 · Screen changes with a docked Panel
- Dock the Panel to an edge, then change the resolution or scale in Windows Settings > Display. Expect: the Panel or its tab stays on screen, on that edge, and opens.

### Step 92 · The Picker with Narrator (optional)
- Start Narrator (Win+Ctrl+Enter), open the Picker, type, arrow through the results. Expect: the search box and each result are read.

### Step 93 · A shortcut Snipdeck already uses
- In Settings > Shortcuts record, for one action, the shortcut another action has. Expect: "… is already used for “…”.", and both actions still work as before.

### Step 94 · A sensitive copy still clears after a paste (#260)
- Settings > Privacy, "Clear the clipboard after copying a sensitive item": 30 seconds. Copy a sensitive item (Shift+click), then within 30 seconds click an ordinary item to paste it into Notepad.
- Wait 40 seconds, then press Ctrl+V in Notepad. Expect: the sensitive text is not pasted.

### Step 95 · Two libraries side by side
- With your normal Snipdeck running, run `snipdeck.exe --data-dir C:\SnipB`. Expect: a second Snipdeck starts on an empty library and your own stays as it was.
- Run the same command again. Expect: the second one comes to the front, and no third one starts.
- Quit the second from its tray icon. Expect: your own keeps running and its shortcuts work.

---

# Part 3: the rest of the original checklist

### Step 1 · Panel stays in front of Main
- Press the Panel hotkey. Click your list items, then open the Main window (tray icon double-click).
- Expect: the Panel appears and stays in front of Main.

### Step 2 · A pinned Panel is never hidden by Main
- Pin the Panel. Click around in Main, maximise it, minimise and restore it, Alt+Tab to Notepad and back.
- Expect: the Panel is never hidden behind Main.

### Step 3 · Settings over the Panel — DONE (you passed it)
- Settings or an item editor opened from Main may cover the smaller Panel. That is allowed.

### Step 4 · Drop-downs are solid — DONE (you passed it)
- Drop-down lists are solid, not see-through, and drawn fully, even past the window edge.

### Step 6 · Hotkey spam
- Click into Notepad, then press the Panel hotkey as fast as you can for 2 seconds.
- Expect: the Panel settles at once, with no flicker or extra windows. One more press flips it.

### Step 7 · Hold the hotkey
- Hold the hotkey down for 2 seconds, then let go.
- Expect: the same. It settles and the next press works.

### Step 9 · A click pastes into Notepad
- In Notepad put the cursor on an empty line. Open the Panel and click an item once.
- Expect: the text is typed into Notepad and the Panel hides.

### Step 12 · Recent keeps a copy
- Panel > Recent (the clock tab). If asked "Keep what you copy in Recent?", choose Yes.
- Copy some text in Notepad. Expect: the copy appears in Recent.

### Step 13a · Win+V is separate from Recent
- With a few copies in Recent, press Win+V, remove one entry (… > Delete), then press Clear all.
- Expect: Recent keeps all its rows both times. It is separate from Windows clipboard history, and the user guide says so.

### Step 18 · Tray icon click
- Left-click the tray icon, then double-click it.
- Expect: one click shows or hides the Panel. A double-click opens Main.

### Step 20 · Tray menu
- Right-click the tray icon.
- Expect: the menu shows Open Panel, Open Picker, Open Main window, Pause shortcuts and Quit, among others.

### Step 21 · Sidebar collapse button tooltip
- In Main rest the pointer on the sidebar collapse button.
- Expect: the tooltip is whole and in front of the toolbar.

---

# Old numbers that moved

| Old number | What it was | Now |
|---|---|---|
| 1 to 7, 9 to 17, 13a, 20, 23 to 45 | unchanged | same number |
| 8 | Open the Panel, then type | **8.1** (the Picker and shortcut hints are **8.2**) |
| 18 | Tray tooltip | **19** (your notes called it 19) |
| 19 | Left-click and double-click the tray | **18** |
| 21 | F1 for Help and tooltips | **22** (your notes called it 22) |
| 22 | Sidebar collapse button tooltip | **21** |
| 46 (Explorer list) | Quick capture on German or Polish layout | **46**, joined with the capture step (the second list's 43) |
| 47 (Explorer list) | Paste stack | **47**, joined with the paste stack step (the second list's 44) |
| 48 (Explorer list) | Back up, restore and date format | **48** (backup, restore) and **49** (date format) |
| 43 (second list) | Capture | **46** |
| 44 (second list) | Paste stack | **47** |
| 45 (second list) | Backups | **48** |
| 46 (second list) | Date and time format | **49** |
| 47 (second list) | Native crash report | **50** |
| 48 (second list) | Portable update with app.old | **51** |
| 27 | 225 % text size | **27** (Settings and Panel); Main's height is **56**, the New item button **57** |
| 26 | Start with Windows | **26**; Windows' own Startup switch is **61** |

Any old note of yours that uses a number this table does not list kept its number.

Done. Send me anything odd with its number.
