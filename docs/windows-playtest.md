# Snipdeck Windows play test

## Start here: the 1.0 check (about 40 minutes)

1. Quit your normal Snipdeck from its tray icon.
2. Double-click **Test Snipdeck on Windows.bat** in the Snipdeck folder and press **1** for **1.0 check**.
3. At the end, drag the zip file from your Desktop into the Claude chat.

- **30 steps.** The wizard tries the first 22 and judges them; one it cannot judge comes to you. The ones that need you come last, together.
- Nobody has timed it. The first start also builds the app, which is slow; you can walk away while it does.
- It uses new, empty test libraries. It never opens your own library.
- It puts back what it changes in Windows: your start-up entry, your Explorer entries and Caps Lock.
- To stop the mouse and keyboard at once, hold **Esc**.

**That is all 1.0 needs from you.**

---

## The rest, only if you want

Report back by step number: "Step 52: the window came up, but the path was cut off".
Skip a step you cannot do and say which. Take a screenshot when something looks wrong.

## How long, and in what order

**144 steps. About 8 hours in all.** Nobody has timed it, so treat the times as estimates.
Use as many sittings as you like. Go from the top. Stop whenever you want: the most important parts come first.

- **Part 1: your data (backup, restore, password, lock)**: 28 steps, about 2 hours 10 minutes, and one wait of 40 minutes.
- **Part 2: typed triggers**: 4 steps, about 20 minutes.
- **Part 3: pasting**: 18 steps, about 55 minutes.
- **Part 4: other fixes for things you reported**: 14 steps, about 45 minutes.
- **Part 5: new or never run on Windows**: 62 steps, about 3 hours 35 minutes.
- **Part 6: the rest of the first checklist**: 9 steps, about 20 minutes.
- **More checks, only if you have time**, at the end: short, not counted above.

Steps marked **DONE** are not counted.

**Before you start**

- **Get the newest version.** There is no published release yet.
- Download this zip: `https://github.com/braydenh563/snipdeck/archive/refs/heads/claude/compassionate-pascal-pod8ux.zip`
- Unzip it and open Command Prompt in that folder.
- Run `Snipdeck.bat build`. The first build is slow. It opens your real library.
- A plain double-click on `Snipdeck.bat` does not work yet, because it looks for a published release.
- If something in a step is not there at all, tell me. It may not have reached your copy yet.
- Where a step says `snipdeck.exe`, use `dist\snipdeck-app.exe` in that folder. With a version you built yourself, skip the
  steps that need the installer, the Store or a release: 41, 42, 43 and 51.
- **Back up first.** Do step 48 before anything else.
- Keep Notepad open beside Snipdeck.
- The Panel hotkey is **Ctrl+Shift+Y** on a new install (older installs keep **Ctrl+Alt+Space**). Settings > Shortcuts shows yours.
  The Picker is **Ctrl+Shift+Space**.
- Some steps use a **test library** so your real one is never touched. To make one, quit Snipdeck from the tray
  (right-click > Quit). Open Command Prompt in the folder that holds `snipdeck.exe`. Run
  `snipdeck.exe --data-dir C:\SnipA`. That starts Snipdeck on a separate, empty library in `C:\SnipA`. Quit it from its
  tray icon when the step says so. Delete the folder when you are done. Any empty folder name works.
  Quit the normal Snipdeck first, or the two compete for the same shortcuts.
- Steps that use your own library say so.

**Numbers.** Each step has one number, used once. The number is its name, not its place, so they are not in order.
Steps 1 to 42 keep the numbers you already used, with two swaps (see the table near the end).
There are no steps 67 to 69, and step 87 was removed.

---

# Part 1: your data (backup, restore, password, lock)

Do these first. They protect what you keep. Steps that name a test library do not touch your real one.

### Step 48 · Back up and restore on your own library (never run)
- Use your normal Snipdeck.
- Settings > Backups and your data: press **Back up now**.
- Expect: the line above the list shows the time, and a new row appears.
- Press **Open backups folder** and copy that file somewhere safe.
- Add a test item "delete me". Press **Back up now** again.
- Delete the item.
- Press **Restore** on the newest row, then **Restore** in the preview.
- Expect: "delete me" comes back and nothing is removed. The Trash is not in a backup.

### Step 53 · Restore a password-protected backup (#228, #262)
- Quit your normal Snipdeck from the tray.
- Run `snipdeck.exe --data-dir C:\SnipA` (a test library).
- Add an ordinary item "plain one".
- Add an item "secret one" and mark it **Sensitive** in its editor.
- Settings > Privacy > **Set password…**. Set `test-password-1`.
- Settings > Backups and your data > **Back up now**. Expect: a new row, and the line above shows the time.
- Press **Open backups folder** and keep that window open.
- Quit this Snipdeck from its tray.
- Run `snipdeck.exe --data-dir C:\SnipB` (a new, empty library).
- Settings > Backups and your data > **Open backups folder**.
- Copy the backup file from the first folder window into this one.
- Close Settings and open it again, so the row shows.
- Press **Restore** on that row. Expect: a preview that says "1 sensitive item needs this backup’s master password. Restore asks for it."
- Press **Restore** in the preview.
- Expect: a window titled "Unlock this backup’s sensitive items".
- Expect: a message that starts "1 sensitive item needs this backup’s master password. Enter it, then restore or rebuild again."
- Type a wrong password. Expect: an error, and nothing is restored.
- Type `test-password-1`. Expect: "Password accepted. Restore or rebuild again to bring back the sensitive items."
- Press **Restore** on the row again, then **Restore** in the preview.
- Expect: "plain one" and "secret one" are both in the library.
- Reveal "secret one". Expect: it opens.
- Quit from the tray.

### Step 54 · Close the backup’s password window without a password (#228, #262)
- Needs the backup file made in step 53.
- Run `snipdeck.exe --data-dir C:\SnipC` (a new, empty library).
- Settings > Backups and your data > **Open backups folder**.
- Copy the step 53 backup file into it. Close Settings and open it again.
- Press **Restore** on that row, then **Restore** in the preview. The unlock window opens.
- Press **Cancel** without typing anything.
- Expect: "Nothing was restored. Restore or rebuild again to go on without the sensitive items."
- Press **Restore** on the row again, then **Restore** in the preview.
- Expect: "plain one" comes back.
- Expect: the message says "Restored N items from the backup" and "1 sensitive item was left out: this backup’s master password wasn’t entered. Restore this backup again to enter it."
- N also counts the starter items, so it is more than 1.
- Restore a third time. Expect: it asks for the password again.
- Quit from the tray.

### Step 55 · Restore a backup made under another Windows account (#228, #262)
- Needs a second Windows account on this PC (Windows Settings > Accounts > Other users > Add account; a local one is fine).
- In your own account run `snipdeck.exe --data-dir C:\SnipE`.
- Add an ordinary item.
- Add another item and mark it **Sensitive**. Do not set a password.
- Settings > Backups and your data > **Back up now**.
- Press **Open backups folder** and copy the backup file to `C:\Users\Public`.
- Quit Snipdeck.
- Switch user (do not sign out) to the other account.
- Run Snipdeck there with `--data-dir` and a new folder, for example `%USERPROFILE%\SnipE2`.
- If that account cannot open Snipdeck, copy the Snipdeck folder to `C:\Users\Public` and run it from there.
- Settings > Backups and your data > **Open backups folder**. Copy the file into it.
- Close Settings and open it again, so the row shows.
- Press **Restore** on that row.
- Expect: the preview says "1 sensitive item will be left out: this backup’s key belongs to another Windows account or PC, or a Windows password reset locked it. If you can, restore this backup in the Windows account that made it."
- Press **Restore** in the preview.
- Expect: the ordinary item comes back. The message says 1 sensitive item was left out, for the same reason.
- Expect: no crash and no password window.
- Switch back to your account and delete the copied files.

### Step 86 · A backup from another Windows account, the other way round: Preview and restore it (#262)
- Needs the second account from step 55. Skip it if you have none.
- In the **other** account, start Snipdeck on a new folder with `--data-dir`.
- Add an item and mark it **Sensitive**. Do not set a password.
- Press **Back up now** and copy that backup file to `C:\Users\Public`.
- Back in your own account run `snipdeck.exe --data-dir C:\SnipJ`.
- Copy the file into its backups folder (**Open backups folder**). Close Settings and open it again.
- Press **Restore** on that row.
- Expect: the preview says the key belongs to another Windows account or PC, and how many items.
- Press **Restore** in the preview. Expect: the message gives the same reason and number.
- Delete the copied file.

### Step 85 · A backup made with an older password (#262)
- Run `snipdeck.exe --data-dir C:\SnipH` (a test library).
- Add an item and mark it **Sensitive**.
- Settings > Privacy > **Set password…**. Set `old-password-1`.
- Settings > Backups and your data > **Back up now**.
- Press **Open backups folder**. Keep that window open. Quit from the tray.
- Run `snipdeck.exe --data-dir C:\SnipI` (a new, empty library).
- Set a different password there: `new-password-2`.
- Settings > Backups and your data > **Open backups folder**.
- Copy the backup file from the first folder window into this one. Close Settings and open it again.
- Press **Restore** on that row, then **Restore** in the preview.
- Expect: it asks for the **backup’s** password.
- Press **Cancel**. Restore again the same way.
- Expect: the message says 1 sensitive item was left out.
- Restore a third time and type `old-password-1`, then restore once more.
- Expect: the sensitive item is there.
- Quit, start it again, unlock with `new-password-2` and reveal the item. Expect: it opens.

### Step 108 · Windows Hello still works after a restore (#262)
- Run `snipdeck.exe --data-dir C:\SnipL` (a test library).
- Settings > Privacy > **Set password…**, then turn on **Unlock with Windows Hello**.
- Add an item and mark it **Sensitive**.
- Settings > Backups and your data > **Back up now**.
- Delete the item.
- Press **Restore** on the backup, then **Restore** in the preview.
- Expect: the item comes back.
- Tray menu > **Lock now**.
- Reveal the item. Expect: Windows Hello is offered and opens it.

### Step 102 · A number typed in Settings is not applied early (#266)
- Use a test library: `snipdeck.exe --data-dir C:\SnipK`.
- Settings > Backups and your data: press **Back up now**.
- Note the number in **Daily backups to keep**.
- Type `1` in that box, then press Esc.
- Expect: the old number comes back, and no backup row is gone.
- Type `30`, press Alt+Tab away and back. Expect: 30 is kept.
- Type `25` and close Settings without pressing Enter. Open Settings again. Expect: 25.

### Step 25 · Windows Hello is offered at the first unlock after a restart (your report: Hello only appeared after typing the password; fixed in #226)
- Settings > Privacy: **Set password…**, then turn on **Unlock with Windows Hello**.
- Quit Snipdeck from the tray and start it again.
- Use a sensitive item (make one first if you have none: tick **Sensitive** in its editor).
- Expect: the unlock window offers Windows Hello straight away, with the password as the other choice. Hello (face, fingerprint or PIN) unlocks it.

### Step 31 · Hello asks twice, not three times (never run)
- Needs a master password (set it as in step 25).
- Settings > Privacy: if **Unlock with Windows Hello** is on, turn it off. Then turn on **Unlock with Windows Hello**.
- Expect: Windows asks for Hello exactly twice (once to make the key, once to use it).

### Step 32 · Hello asks once after a restart (never run)
- Needs step 31 first (Hello on).
- Quit and restart Snipdeck, then reveal a sensitive item.
- Expect: Hello asks once and the item unlocks.

### Step 121 · Two libraries, each with its own Windows Hello (#279)
- Needs step 25 or 31 first: a master password, and Hello on in your normal library.
- Run `snipdeck.exe --data-dir D:\Other` (an empty folder). Set a master password there and turn on **Unlock with Windows Hello**.
- Turn Hello off again in that copy, then quit both.
- Start your normal Snipdeck and reveal a sensitive item. Expect: Hello still opens it.
- If Hello was already on before this version, the first unlock with your password may ask Hello twice, this once.

### Step 33 · The lock icon and Lock now (never run)
- Needs a master password (set it as in step 25).
- While unlocked: the Panel footer shows an open lock and the Privacy row says "Sensitive items are unlocked now…".
- Right-click the tray icon and choose **Lock now**. Expect: it locks and the footer lock closes.
- Unlock again. Try the footer lock, the Panel's ⋯ menu > **Lock now** and Settings > **Lock now**. Expect: each locks.
- While locked, point at the footer lock: its tip says "Unlock". Click it. Expect: the password or Windows Hello is asked for, and it unlocks.
- Lock again and press Ctrl+K in the Main window. Expect: **Unlock Snipdeck** is in the list, **Lock Snipdeck** is not.

### Step 34 · Win+L locks (never run)
- Needs a master password (set it as in step 25).
- Unlock, then press Win+L and sign back in.
- Expect: the footer lock is closed and using a sensitive item asks again.

### Step 63 · The Panel comes back after unlocking (your report: it stayed hidden after unlock; fixed in #224)
- Set a master password (Settings > Privacy > **Set password…**) if you have none.
- Choose **Lock now** in the tray menu.
- Open the Panel and use a sensitive item (or open Recent), so it asks you to unlock.
- Unlock with the password.
- Expect: the Panel is on screen again by itself and takes the keyboard.
- Repeat, but press Esc to hide the Panel while the unlock window is open.
- Expect: after you unlock, the Panel stays hidden.

### Step 94 · A sensitive copy still clears after a paste (#260)
- Settings > Privacy, "Clear the clipboard after copying a sensitive item": 30 seconds.
- Make one item **Sensitive** and keep one ordinary item.
- Shift+click the sensitive item (copy only).
- Within 30 seconds, click the ordinary item to paste it into Notepad.
- Wait 40 seconds, then press Ctrl+V in Notepad.
- Expect: the sensitive text is not pasted.

### Step 103 · A sensitive copy still clears after Quick capture (#271)
- Settings > Privacy, "Clear the clipboard after copying a sensitive item": 30 seconds.
- Shift+click a **Sensitive** item (copy only).
- Within 30 seconds, select a few words in Notepad and press the Quick capture shortcut (Settings > Shortcuts shows it; set one if there is none).
- Wait 40 seconds, then press Ctrl+V in Notepad.
- Expect: the sensitive text is not pasted.

### Step 13 · Edge password copies stay out of Recent (your report: an Edge password copy showed in Recent; fixed in #216)
- Panel > Recent (the clock tab). If asked "Keep what you copy in Recent?", choose Yes.
- In Edge open `edge://wallet/passwords` (in Chrome `chrome://password-manager/passwords` if you have it) and reveal a saved password.
- Press its Copy button. Expect: nothing new in Recent.
- Select the revealed text and press Ctrl+C. Expect: nothing new in Recent.
- Copy text in an InPrivate window. Expect: nothing new in Recent.
- If any of these shows in Recent, send me the address bar text of that page.
- Optional: copy a password from a password manager. Expect: it does not show in Recent.

### Step 110 · Unsaved text and Undo are kept safely (#270)
- Use a test library with a master password: `snipdeck.exe --data-dir C:\SnipM`, then **Set password…**.
- Make a **Sensitive** item and open its editor.
- Type some new text. Do not save.
- Press Win+L, then sign back in.
- Unlock Snipdeck. Expect: your typed text is still there.
- If a message says it comes back when you close this editor, close it and look.
- Now copy a large table in Word.
- Paste it into a new item and save.
- Open that item, change some words and save.
- In Main press Ctrl+Z.
- Paste the item into Word. Expect: the table is back with its formatting.

### Step 52 · The start-up failure window (#243)
- Make `C:\SnipD`: run `snipdeck.exe --data-dir C:\SnipD`, then quit it from its tray icon.
- Open PowerShell and run `$f = [IO.File]::Open('C:\SnipD\snipdeck.db','Open','ReadWrite','None')`. Leave the window open. This holds the library file the way another program would.
- In Command Prompt run `snipdeck.exe --data-dir C:\SnipD`.
- Expect: a window headed "Snipdeck couldn’t open your library" with a sentence that another program is using the library. It shows "Your data folder" with `C:\SnipD`, and a "Details" line.
- Expect: the buttons are **Open data folder** and **Quit**. There is no "Start a new library…" button (it only shows for a failed update or a failed read).
- Press **Open data folder**. Expect: Explorer opens `C:\SnipD`, and the window stays.
- Press **Quit**. Expect: Snipdeck exits and no tray icon remains. Run it again and press Esc in the window. Expect: the same.
- In PowerShell run `$f.Close()`, then start it again. Expect: Snipdeck starts normally.
- If Snipdeck instead sets the library aside or shows no window, send me what happened.
- Not covered: the "Start a new library…" button. I found no safe way to make it appear on purpose.

### Step 65 · The start-up failure window's text can be copied (never run)

Needs the failure window from step 52 (do it before you close the PowerShell window there):
- Press Tab. Expect: the folder path gets a focus ring and is selected. Ctrl+C, then paste into Notepad: the path.
- Drag over the line under **Details**, Ctrl+C, paste: the error text.
- Drag the window as narrow and short as it goes. Expect: the buttons stay visible.

### Step 115 · A password change when a file is missing (#279)
- Use a test library with a master password. Make a sensitive item with more than 64 KB of text, for example a long web page pasted twice.
- Quit Snipdeck. In the data folder rename `blobs` to `blobs-away`. Start Snipdeck and change the master password.
- Expect: the change is refused. The message names the item and its list and asks you to bring its files back.
- Quit. Delete the new empty `blobs` folder if there is one, and rename `blobs-away` back to `blobs`.
- Start and change the password again. Expect: it works, and the item opens with all its text.

### Step 116 · Text you were typing survives a lock (#270)
- Open a sensitive item in the editor and type a word, without saving. Lock Snipdeck.
- Unlock. Expect: the editor comes back with your word in it.
- Do it again, but unlock while another item's editor is open, then close that editor. Expect: the first one comes back with your word.

### Step 122 · A lock takes what you typed in the quick-add box too (#270)
- Use a library with a master password. In the Main window type a word in the quick-add box and turn on its **Sensitive** switch.
- Lock with the lock icon. Expect: the box is empty, and Ctrl+Z brings nothing back.
- Unlock. Expect: an editor opens with your word in it.
- Do the same in the Panel, and lock it with Win+L.

### Step 123 · Quit asks before it loses such a text (#270)
- Lock with a word typed as in step 122, then choose **Quit** from the tray icon. Expect: Snipdeck asks whether to unlock or to quit and lose the text.
- Lock with a word typed again, then shut Windows down (only if you were going to anyway). Expect: Windows does not wait for Snipdeck.

### Step 124 · A shorter "Lock after" counts at once (#279)
- Settings > Privacy: set **Lock after** to 4 hours, unlock, then set it to 1 minute. Touch nothing for a little over a minute.
- Expect: Snipdeck is locked. Try it once more with the PC asleep for that minute.

### Step 125 · Restore keeps what you marked Sensitive
- In a test library make a normal item, then a backup. Now mark the item Sensitive and change its text.
- Restore that backup. Expect: the old text comes back as a Sensitive item too, and is shown nowhere in plain view.

### Step 146 · What you add on the first day is in a backup that day (#294)
- Start a new test library: `snipdeck.exe --data-dir C:\SnipFirst`. Add three items at once. Leave it running for 40 minutes.
- Settings > Backups and your data > **Open backups folder**. Expect: one file with today's date, changed after you added the items.
- Quit from the tray. In Command Prompt run `echo broken> C:\SnipFirst\snipdeck.db`. This damages the test library only.
- Start it again with the same command. Expect: a notice that the library was moved aside and a new one was started.
- Settings > Backups and your data > **Rebuild from backup**. Expect: it names a backup with your three items, and brings all three back.

---

# Part 2: typed triggers

These watch your keyboard. A mistake here can change text in other programs.

### Step 79 · Trigger hint and Tab (#260)
- Settings > Typing: turn **Expand triggers as I type** on.
- Turn **Suggest items as I type** on.
- Give an item the trigger `;hello`.
- In Notepad type the first two characters, `;h`.
- Expect: a hint shows.
- Press Tab while the hint shows. Expect: the item is inserted.
- Type `;h` again, wait until the hint goes away, then press Tab. Expect: an ordinary Tab.

### Step 88 · Typed triggers after sleep or a busy PC
- Settings > Typing: turn **Expand triggers as I type** on.
- Give an item the trigger `;a`.
- Put the PC to sleep, wake it, type `;a` in Notepad. Expect: it expands.
- Try again after a spell of heavy load (a large build or a game). Expect: the same, with no restart of Snipdeck.

### Step 89 · Held keys and Caps Lock with a trigger
- Settings > Typing: turn **Expand triggers as I type** on.
- Give an item the trigger `;a`.
- In Notepad type `;a` and hold Ctrl down straight after.
- Expect: only `;a` is erased, not a whole word. No menu or shortcut fires.
- Repeat with Shift, then with Alt. Expect: the same.
- Turn Caps Lock on at the lock screen, sign in, type `;a`. Expect: it expands, or nothing happens. No garbled text.

### Step 107 · Caps Lock held, and on the lock screen (#271)
- Settings > Typing: turn **Expand triggers as I type** on and give an item the trigger `;a`.
- Hold Caps Lock for 2 seconds, let go, then type `;a` in Notepad.
- Expect: it expands, and the Caps Lock light matches what you type.
- Press Win+L, press Caps Lock once, sign in, type `;a`. Expect: the same.

---

# Part 3: pasting

The thing you do all day.

### Step 9 · A click pastes into Notepad
- In Notepad put the cursor on an empty line. Open the Panel and click an item once.
- Expect: the text is typed into Notepad and the Panel hides.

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
- Make a stack: on three items open the item menu and choose **Add to paste stack**.
- Click into Notepad and press **Paste next** (`Ctrl+Shift+U`) three times. Expect: each once, in order.
- After "Copied. The window you were using went away." the next **Paste next** offers the same item.
- Run Notepad as administrator and paste next. Expect: "Copied. Notepad runs as administrator, so Snipdeck can't paste into it." and the stack moves on.

### Step 76 · A half-filled template form (#260)
- Start a template with a field from **Paste next**, type half an answer, click Notepad over the form, press **Paste next** again. Expect: the form comes forward with your half answer kept.

### Step 77 · Quick capture gives your clipboard back (#260)
- Copy ORIGINAL, select other text in a browser, press the Quick capture shortcut, then Ctrl+V in Notepad. Expect: ORIGINAL.
- Repeat with nothing selected, with an image copied first, and with Ditto running if you use it.
- If "Couldn't put back what you had copied: another program kept the clipboard busy" shows, the copied text must be in the library as an item.

### Step 113 · Capture and paste with other clipboard tools (#277)
- Give Quick capture a shortcut with Alt. Copy OLD, select a word, press the shortcut and keep **Alt** held.
- Within a second, copy NEWER with the mouse in another program (right-click > Copy). Let go of Alt, then Ctrl+V in Notepad. Expect: NEWER.
- Only if you use a password manager: copy OLD, select a password there and capture it. Expect: "Nothing to capture", no new item, and OLD still pastes.
- Only if you use a clipboard manager (Ditto, for example): use **Paste next** on three items in a row. Expect: each is pasted once.

### Step 114 · Files you copied survive other file pastes (#277)
- Make three Files items A, B and C, each with a small test file. Give B and C a shortcut.
- Copy A in Snipdeck. In an Explorer folder paste B, then C, with their shortcuts.
- Open an empty Explorer folder and press Ctrl+V. Expect: A's file arrives.

### Step 47 · Paste stack (never run)
- In the Panel open the menu of three items and choose **Add to paste stack** on each, in a chosen order.
- In Notepad press the Paste next chord (`Ctrl+Shift+U`) three times. Expect: the items arrive in that order, the strip counts them, and the Panel stays shown.
- Press it once more. Expect: a message says the stack is finished.
- Try the strip's **Back** and **Restart** buttons, and give them shortcuts in Settings > Shortcuts.
- Do it in Notepad and in a browser with three pinned items. Expect: each press pastes the next item, and the clipboard you had before comes back afterwards.

### Step 90 · Paste with Word or Excel content copied
- Copy a formatted table in Excel (then in Word). Paste a Snipdeck item into Notepad. Press Ctrl+V back in Excel or Word. Expect: your table, with its formatting.

### Step 106 · Awkward things on the clipboard (#271)
- Press PrtScn, then paste a Snipdeck item into Notepad.
- Then paste in Paint. Expect: your screenshot, and no "clipboard busy" message.
- Copy text in a second Notepad window, then suspend that program (Resource Monitor > CPU > right-click > Suspend Process).
- Paste a Snipdeck item into Word. Expect: no freeze.
- Resume the suspended program.

### Step 109 · A command waits for Enter in a terminal (#267)
- Make an item with the text `echo one` and an empty line after it.
- Paste it into Command Prompt. Expect: it waits for you to press Enter.
- Paste it into PowerShell. Expect: the same.
- Paste it into Windows Terminal. Expect: the same.
- Paste it into Notepad. Expect: the empty line is kept.
- With typed triggers on in that terminal: give the item a trigger, type it and end it with Enter. Expect: the text appears and waits; press Enter yourself to run it.

### Step 126 · An unlock finishes the paste you asked for (#277)
- Lock Snipdeck. Put the cursor in Notepad, open the Panel and paste a sensitive item. Type your master password.
- Expect: the text is pasted once. Do it again with Windows Hello. Expect: the same, with no message about another window.
- Do it again, but click another app before you unlock. Expect: nothing is pasted, and a message says why.
- Do it again, close the unlock window, then unlock from Settings. Expect: nothing is pasted.
- Make a sensitive template with `{clipboard}` in it. Lock, paste it, and unlock with a password copied from your password manager.
  Expect: nothing is pasted, and a message says the library is unlocked.

---

# Part 4: other fixes for things you reported

A fix is not proven on your PC until you run its step.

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

### Step 27 · 225 % text size: Settings and Panel (your report: squished and overlapping Settings rows, a cut-off Panel footer; fixed in #248)
- Settings > Appearance > **Text size** > 225 %.
- Open Settings and go through every section. Expect: no label wraps word by word, the "?" help button is never behind a control, and the shortcut and Theme rows put their control under the title.
- Open the Panel. Expect: the header icon buttons are centred beside the board name and bigger, and the tab buttons are bigger.
- Expect: the **Open Main window** button at the bottom is whole, not cut off at the right edge.
- Open an item editor. Expect: nothing is cut off.
- Make the Panel as narrow as it goes. Expect: it stops at a width where everything still fits (about 370 px was measured in tests).
- Set the text size back to 100 % when you are done.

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

### Step 64 · Paste into the Styles Find and Replace boxes (your report: Ctrl+V pasted into the app behind the Panel; fixed in #230)
- Copy a word in Notepad.
- Panel > Symbols > Styles. Press **Find** (beside Copy all and Paste all). Find and Replace boxes show.
- Click into the Find box and press Ctrl+V. Expect: the word goes into the box, not into Notepad.
- Do the same in the Replace box. Expect: the same.

---

# Part 5: new or never run on Windows

Anything that differs from "Expect" is a real finding.

### Step 56 · Main window height at 225 %, and on a second monitor (#248)
First set Settings > Appearance > **Text size** to 225 %. Do step 57 next, then set it back. A second monitor, ideally with another display scale, is the best test.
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

### Step 66 · "Updating your library…" (never run)

Needs the Rust tools that `Snipdeck.bat build` uses. Quit Snipdeck (tray > Quit). In PowerShell, in the folder you unzipped:

```powershell
$env:SNIPDECK_OLD_LIBRARY = "$env:TEMP\snipdeck-old"
cargo test -p snipdeck-store --lib write_a_version_10_library -- --ignored
.\dist\snipdeck-app.exe --data-dir $env:SNIPDECK_OLD_LIBRARY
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

### Step 29 · Paint after a show (never run on Windows)
- Open the Main window and pick an item that is a colour. Use **Open in Colours** (item menu).
- Try it with the Panel hidden, docked and tucked, and on a second monitor with another display scale.
- Expect: the Panel appears with the Colours tab drawn at once, with no click. Failure is a dark rectangle with only a blinking text caret until you click it.

### Step 30 · Trash rows draw cleanly (never run)
- Main > Trash with several items, one selected. Click, scroll and hover over rows.
- Expect: each row shows its title above its preview, nothing drawn over anything.
- Tell me the Windows display scale, and whether a bad frame fixes itself on hover or scroll.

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
- Right-click a JPEG photo under 2 MB and save its contents. Expect: an Image item.
- Try a program (`.exe`), an empty file and a file over 2 MB. Expect: each says "Nothing was added…" and saves nothing.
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

### Step 78 · Pin during a large import (#260)
- In a test library (`snipdeck.exe --data-dir C:\SnipN`) start a large import (**Import…**).
- While it runs, open an item’s menu in Main and choose to pin it.
- Expect: "Another job on your library is still running. Try again when it has finished."
- If the import finishes too fast to try this, skip it.

### Step 80 · Replace changes the match you found (#259)
- Main > **New item**, kind Text, content `cat one cat two cat three`. Press Ctrl+F, type `cat`, press Enter. Expect: the first `cat` is highlighted.
- Open Replace (the chevron, tooltip "Replace") and type `fox` in "Replace with". Expect: the first `cat` stays highlighted.
- Press **Replace** (the button next to the "Replace with" box). Expect: `fox one cat two cat three` with the second `cat` highlighted. Press it again: `fox one fox two cat three`.
- In a text of 30 or more lines, select a word near the top, scroll down, click the find box. Expect: the view does not jump back.

### Step 81 · The picked day in a template (#257)
- Use a template with `{pickdate:Due}`, type a date, open the month grid, pick another day. Expect: the box and the preview show the same day.

### Step 82 · Clipboard history leaves out passwords (#255)
- Windows clipboard history must be on (press Win+V and turn it on).
- Copy `password: hunter2`, then copy a normal sentence.
- Settings > Backups and your data > **Import…** > **Windows clipboard history**.
- Expect: the sentence is imported.
- Expect: "1 entry looks like a password or key and was not imported."

### Step 83 · Explorer: several files with an empty one (#255)
- In Explorer select a `.txt` file and an empty file and use **Save contents to Snipdeck**. Expect: a toast saying it was added as text only and some were skipped.

### Step 84 · Importing from a running Ditto (#255)
- With Ditto running and busy, import its database. Expect: the import works, or "in use by another program". Never "not a Ditto database".

### Step 91 · Screen changes with a docked Panel
- Dock the Panel to an edge, then change the resolution or scale in Windows Settings > Display. Expect: the Panel or its tab stays on screen, on that edge, and opens.

### Step 93 · A shortcut Snipdeck already uses
- In Settings > Shortcuts record, for one action, the shortcut another action has. Expect: "… is already used for “…”.", and both actions still work as before.

### Step 95 · Two libraries side by side
- With your normal Snipdeck running, run `snipdeck.exe --data-dir C:\SnipF`. Expect: a second Snipdeck starts on an empty library and your own stays as it was.
- The second copy may say that shortcuts are already taken. That is expected.
- Run the same command again. Expect: the second one comes to the front, and no third one starts.
- Quit the second from its tray icon. Expect: your own keeps running and its shortcuts work.

### Step 96 · A template from similar texts (#258)
- Make a Text item: `Hello Anna, your order 1001 is ready.`
- Make a second: `Hello Ben, your order 1002 is ready.`
- In Main, Ctrl+click both.
- Right-click and choose **Make a template from these…**.
- Expect: an editor opens with blanks where the texts differ.
- Save it and use it in Notepad. Expect: it asks for the blanks, then pastes the text.

### Step 97 · Use last answers (#265)
- Make two Template items, each with `{field:Customer}`.
- Use the first one and answer `Anna`.
- Use the second one.
- Press **Use last answers** at the top of the form. Expect: `Anna` is filled in.
- Tell me whether you could type in the form without clicking it first.

### Step 98 · Ask each time (#268)
- Make a Text item: `Hello Sam, your order is ready. Bye Sam`.
- Open it, select the first `Sam`, choose **Ask each time…**.
- Name it `Customer`.
- Expect: **Also in 1 other place** is ticked.
- Press **Add question** and save.
- Use the item. Expect: one question, already filled with `Sam`.
- Type `Kim`. Expect: `Kim` lands in both places.

### Step 99 · A blank from selected words (#274, #276)
- Open a Template item in the editor. Type `Hello Sam`.
- Select `Sam` and click `{field:Name}`. Type a name for the blank.
- Expect: the preview shows the name in angle marks, like `‹name›`.
- Press Ctrl+Z. Expect: `Sam` is back.
- Do it again using only the keyboard. Expect: you can reach the chip and use it.

### Step 100 · Numbers in a template (#272)
- Make a Template item: `{number:Qty} x 2 = {calc:Qty*2}`.
- With an English (United States) regional format, use it and type `1,000`.
- Expect: the result ends `= 2000`.
- Windows Settings > Time & language > Language & region > Regional format: **French (France)**.
- Quit Snipdeck and start it again.
- Use the item and type `1.000`.
- Expect: the form stays open and says "This number can be read two ways. Type it without thousands separators, such as …".
- Set the regional format back.

### Step 101 · Copied Excel cells keep their table (#272)
- Copy a few cells in Excel.
- Open the Panel on a list and press Ctrl+V. Expect: a new item.
- Paste that item into Excel. Expect: cells and rows.
- Paste it into an Outlook or Gmail message. Expect: a table.
- Settings > Privacy: read the text about pasted files. Expect: it is not cut off.

### Step 104 · An unplugged screen and the tray icon (#271)
- Needs a second monitor.
- Dock the Panel on the second monitor.
- Unplug the monitor, or change its scale.
- Expect: the Panel or its tab is on a screen you can see, and opens.
- Expect: the tray icon is still there and looks sharp.

### Step 105 · A second Snipdeck leaves pasted files alone (#271)
- Make a File item from any small file.
- In Notepad press Ctrl+O, then paste that item into the file name box.
- Do not press Open yet.
- Run `snipdeck.exe --data-dir C:\SnipG` in Command Prompt.
- Press **Open**. Expect: the file opens.
- Quit the second Snipdeck from its tray icon.

### Step 111 · Contrast themes, screens and dates (#263)
- Windows Settings > Accessibility > Contrast themes: turn one on.
- Open **Manage lists** and press Tab. Expect: you can always see which row you are on.
- Turn the contrast theme off.
- Move Main to a monitor with another scale, close it and open it. Expect: it fits.
- Settings > Typing > **Date and time format**: choose the custom pattern and type `%d %B`. Expect: an example shows as you type.

### Step 112 · The Picker puts what you use in this program first (#254)
- Settings > Opening the Panel: check that **Picker: what you last used in each program comes first** is on.
- Click into Notepad, open the Picker (Ctrl+Shift+Space) and paste item A.
- Click into another program (for example a text box in your browser), open the Picker and paste item B.
- Back in Notepad, open the Picker and type nothing. Expect: A is first.
- Switch the setting off. Open the Picker over Notepad. Expect: the last used item, B, is first.
- Shift+click copies and Microsoft Store apps are not remembered. That is expected.

### Step 117 · A file on a network share asks first (#283)
- You need a second PC or a NAS share with a `.snipdeck` file on it.
- In Explorer, open `\\server\share` (not a mapped drive letter) and double-click the file.
- Expect: Settings opens and asks "Open a file from server?" with **Cancel** focused. Enter cancels. **Open** shows the Import preview. Nothing is imported until you confirm there.
- With Snipdeck closed, double-click the same file. Expect: the same question.

### Step 118 · Snipdeck running as administrator (#283)
- Quit Snipdeck. Start it with a right-click, **Run as administrator**. Double-click a `.snipdeck` file on your own disk, and use Explorer's **Save to Snipdeck** on a text file.
- Expect: neither is opened, and a message says Snipdeck is running as administrator. Starting Snipdeck again still shows the Panel. Help, Troubleshoot, **Copy report** has a "Running as administrator" line.
- Quit it and start it normally. Expect: both work again. On a PC with UAC switched off nothing is refused.

### Step 119 · Double-click and Save still reach a running Snipdeck (#283)
- With Snipdeck running normally, start it again from the Start menu. Open a `.snipdeck` file, and use **Save to Snipdeck** in Explorer.
- Do it once more with a `--data-dir` copy running beside it.
- Expect: the running Snipdeck takes each one at once, with no "did not answer" message.

### Step 120 · A second library leaves Windows' entries alone (#283)
- In your normal Snipdeck turn on **Start with Windows** and the right-click menu in Settings.
- Run `snipdeck.exe --data-dir D:\Other` (any new folder). Expect: both switches read off there.
- Quit that copy. Expect: in your normal Snipdeck both are still on, and the right-click entry in Explorer still works.

### Step 92 · The Picker with Narrator (optional)
- Start Narrator (Win+Ctrl+Enter), open the Picker, type, arrow through the results. Expect: the search box and each result are read.

### Step 28 · Narrator (optional, never run)
- Press Win+Ctrl+Enter to start Narrator. Tab through the Panel.
- Expect: it reads each button and item as you move. Press the same keys to stop it.

### Step 23 · Add a Japanese or Chinese keyboard (optional, never run)
- Windows Settings > Time & language > Language & region > Add a language. Pick Japanese or Chinese.
- Press Win+Space to switch to it.

### Step 24 · Type with the IME (optional, never run)
- Type in the Panel's search box, then in an item editor.
- Expect: the candidate window shows beside the cursor, and the text you choose arrives. No letter is lost.
- Switch back to the English keyboard and press the Panel hotkey. Expect: it still works.

### Step 127 · Closing one window does not end the other (#277)
- Settings: turn off **Keep running in the tray when the window closes**. Open the Panel and the Main window.
- Press Esc in the Panel. Expect: the Main window stays. Open the Panel again and close the Main window. Expect: the Panel stays,
  also when you click elsewhere or paste. Close it. Expect: Snipdeck quits.
- Turn the setting on again afterwards.

### Step 128 · Undo after a delete in Recent, and a token dragged in (#277)
- Change an item, then delete an entry in **Recent** and press Ctrl+Z. Expect: a message, and the item keeps your change.
- In Notepad type `ghp_` and 36 random letters. Select it and drag it onto the Panel. Expect: it is saved as Sensitive.

### Step 139 · Undo takes back the card you just added (#277)
- Delete a card. Add a new card with **Ctrl+N** in the Panel. Press **Ctrl+Z**. Expect: the new card goes; the deleted card stays deleted.
- Press **Ctrl+Z** again. Expect: the deleted card comes back.
- Select two cards and add them to the paste stack. Delete both and press **Ctrl+Z**. Expect: both cards are back, and both are in the stack.

### Step 140 · Photos and other picture formats (picture formats)
- Drop a phone photo (JPEG), a WebP and a BMP on the Panel. Expect: three Image items, the photo upright.
- Paste one of them into Word. Expect: the picture.

### Step 141 · An animated picture stays animated (picture formats)
- Drop an animated GIF on the Panel. Expect: a File item. Paste it into a browser chat or a folder. Expect: it still moves.

### Step 142 · Replace a picture or a file (picture formats)
- Open an Image item, replace its picture and save. Press **Ctrl+Z**. Expect: the old picture is back. Do the same with a File item.

### Step 143 · A broken picture (picture formats)
- Copy a JPEG, open the copy in Notepad, delete the second half and save. Choose it for a new Image item and press Save. Expect: a plain reason, with the file field in view; nothing is saved.

### Step 144 · Paste a screenshot (picture formats)
- Press Windows+Shift+S, mark an area, then paste it into Snipdeck. Expect: an Image item. Tell me if the window stands still for more than a second.

### Step 145 · Ten photos from Explorer (picture formats)
- Select 10 photos under 2 MB and choose **Save contents to Snipdeck**. Expect: all ten arrive, and the window can be used meanwhile.

### Step 129 · Recent after a password change (#279)
- Copy a word in Notepad, change your master password, then copy the same word again. Expect: one entry in Recent, at the top.

### Step 130 · Another library leaves your Windows entries alone (#283)
- In your normal Snipdeck turn on **Start with Windows** and the Explorer right-click menu, then quit it.
- Run `snipdeck.exe --data-dir D:\Other`. Expect: both switches read off there. Quit it.
- Start your normal Snipdeck. Expect: both are still on, and the right-click menu still works.

### Step 131 · Drag cards into a group (#270)
- Make groups One and Two in a list, with two cards each. Drag a loose card onto the lower half of Two's first card.
  Expect: it goes into Two, after that card. On the upper half: into Two, before it. Try it with One folded too.
- Mark two cards and drop them on Two's header. Press Ctrl+Z once. Expect: both are back where they were.
- In a list longer than the window, drag a card to the lower edge and hold it there. Expect: the list scrolls and the line stays where the card would land. Let go: it lands there.
- Start a drag and press Esc. Expect: nothing moves, and the Panel stays open.
- In a short list, drop a card in the empty space below the last one. Expect: it goes to the end.
- Do all three in the Main window and in the Panel.

### Step 132 · Delete takes the highlighted card (#263)
- In the Main window open a list with four or more cards. Click one, then change the sort order. Press Delete.
- Expect: the highlighted card goes, the same one the Detail pane shows. Press Ctrl+Z. Expect: it is back and highlighted.
- Click an empty part of the list so that nothing is highlighted, then press Delete. Expect: nothing happens.

### Step 133 · Sizes and dates (#263)
- With two monitors, or by changing Windows' scale: make the Main window as small as it goes, move it to the other screen and try again.
  Expect: nothing is cut off, and it is never larger than the screen.
- Settings: look at the date and time choices, once with the language set to follow Windows. Expect: each reads naturally in your language.

### Step 134 · A contrast theme (#263)
- Press Left Alt+Left Shift+Print Screen to turn a contrast theme on. Press Tab through the Main window, Manage lists and Settings.
- Expect: you can always see where you are, and no text disappears. Press the same keys to turn it off.

### Step 135 · A shortcut that is already in use (#282)
- Settings > Shortcuts: record a new shortcut for the Picker, and press the Panel's shortcut. Hold it for two seconds.
- Expect: Settings says it is in use. The Panel does not open.

### Step 136 · Make a template from similar replies (#289)
- Make three replies that differ only in a name. Select all three, right-click and choose **Make a template from these…**.
- Expect: a question for each place where they differ, showing what your items have there.
- Rename each question with the keyboard alone. Give two the same name and save. Expect: a message, and the cursor in that field.
- Give them different names, save, and paste the template. Expect: it asks your questions.

### Step 137 · Turn words into a question (#284)
- In the item editor select a word and choose **Ask each time**. Expect: the tick that suggests the word is off.
- Type a name for the question and press **Save** straight away. Expect: the question is kept.
- Paste the item. Expect: the field starts empty.

### Step 138 · The Picker and groups with a screen reader (optional, #282)
- Press Win+Ctrl+Enter for Narrator. Open the Picker, type a word and press Down. Expect: it reads the number of results and the chosen row.
- In the Main window go to a group's header, press Left, then Right. Expect: it says that the group is closed, then open.

---

# Part 6: the rest of the first checklist

Old basics. Stop whenever you like.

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

# More checks, only if you have time

One line each. Say P (fine) or F (wrong) and what you saw. Use a test library where you can.

**Starting, closing and files**

- Type in an item editor and sign out within a second. Sign in. Expect: the draft is kept.
- Change a setting and sign out at once. Expect: the setting survived.
- With Snipdeck hidden in the tray, start it from the Start menu, the taskbar and Win+R. Expect: the Panel appears with focus.
- Quit and start again several times. Expect: only ever one Snipdeck.
- Suspend Snipdeck (Resource Monitor) and start it again. Expect: a message box after a wait.
- Run it as another user (`runas /user:NAME snipdeck.exe`). Expect: a separate Snipdeck.
- Run one as administrator, then start a normal one. Expect: a message box, no crash.
- With two libraries running, `snipdeck.exe --quit --data-dir C:\SnipF` ends only that one.
- Double-click a `.snipdeck` file, with Snipdeck running and closed. Expect: an import preview.
- Run `start snipdeck://settings`. Expect: Settings. `start snipdeck://x` is refused.
- Run `snipdeck.exe snipdeck://open --data-dir C:\x`. Expect: it says these cannot be combined.
- Run `start /wait snipdeck.exe --check-db`, then `echo %ERRORLEVEL%`. Expect: 0 for a healthy library.
- Use `--data-dir` with a folder like `C:\Übung`. Expect: the library opens and files paste.
- A debug build you make yourself opens no console window.

**Tray and Windows start-up**

- Restart `explorer.exe` 5 times. Expect: the tray icon comes back each time.
- Change display scale from 100 % to 200 %. Expect: the tray icon stays sharp.
- Press Win+B, then Enter on the icon. Expect: the Panel opens once.
- Turn off Settings > Opening the Panel > **Double-click opens the Main window**. Expect: one click acts at once.
- With Start with Windows on, sign in 10 times. Expect: Snipdeck is there every time.
- Move the portable folder and start it. Expect: Start with Windows still works after sign-in.

**Shortcuts**

- Start Snipdeck while another program holds one of its shortcuts, then close that program. Expect: the warning clears within about a minute.
- Try to record Ctrl+V, F5, Alt+F and Win+L. Expect: each is refused with a reason.
- Swap two shortcuts. Expect: both work.
- On a German layout record Ctrl+Alt+Ü. Expect: it shows as you typed it.
- Type with dead keys and Caps Lock while triggers are on. Expect: nothing garbled.

**Clipboard and privacy**

- Copy a sensitive item, then press Win+V. Expect: it is not in the history.
- Copy a sensitive item, then lock Snipdeck. Expect: Ctrl+V no longer gives it.
- Turn **Unlock with Windows Hello** off and on again. Expect: it asks and then works.
- Use `{selection}`, `{key:enter}` and an open-link item. Expect: each does what it says.
- Copy several lines, save and paste them. Expect: the line breaks are right.

**Looks**

- Switch light and dark in Snipdeck against the opposite Windows theme. Expect: title bars follow Snipdeck.
- Change the Windows accent colour and text size while Snipdeck runs. Expect: it follows.
- Open a month calendar in a template form. Expect: the form grows, and shrinks again on Esc.
- Fill a template from the Picker. Expect: the form opens beside your text, not in a screen corner.
- At 225 % text size, open the Panel menu and the Main menus near a window edge. Tell me what is cut off.
- Press Ctrl+K, choose Symbols while Main is in front. Expect: the Panel comes in front.
- Dock the Panel, pick a colour with the eyedropper on two monitors. Expect: the right pixel.
- Look at the Styles and Symbols tabs. Tell me which show empty boxes.

**Narrator (optional)**

- Move into the item list and a dialog. Expect: both are read by name.
- Open Help > **Recent messages**. Expect: each message is read.
- Close Settings and Help, then move with Narrator. Expect: closed windows are not read.

**Setup, Store and updates (only with those builds)**

- Turn start-up on, switch it off in Task Manager, uninstall. Expect: nothing of Snipdeck is left there.
- After Setup, open a `.snipdeck` file and a `snipdeck:` link. Uninstall. Expect: both no longer open Snipdeck.
- Run Setup in German, Spanish, French, Japanese or Portuguese. Expect: no English sentence.
- Uninstall and answer Yes to erasing data. Expect: Snipdeck’s own files go, and any file you added stays.
- Run an older Setup over a newer one. Expect: a warning.
- Run Setup while Snipdeck runs as administrator. Expect: it asks you to close it.
- Store build: the first Panel shows one notice about uninstalling, and **Back up now** also writes to `Documents\Snipdeck backups`.
- Portable: run `Snipdeck.bat update` and `uninstall` with Snipdeck running. Expect: it closes it cleanly.
- Put a dummy `version.dll` in the folder you start from. Expect: Snipdeck does not load it.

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
| 87 | Lock during Rebuild from backup | removed: Rebuild only shows when the library is damaged |

Any old note of yours that uses a number this table does not list kept its number.

Done. Send me anything odd with its number.
