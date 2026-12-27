# Privacy: what Snipdeck stores, where, and how to remove it

Snipdeck is local-only. It has no account, no server, no telemetry and opens no network port. No setting
makes a network request; every icon and font it shows is packaged with it.

## What is stored

| What | Where | Notes |
|---|---|---|
| Your library (boards, lists, items, tags, use counts) | `%LOCALAPPDATA%\Snipdeck\snipdeck.db` | SQLite, write-ahead log, `secure_delete` on so deleted rows are overwritten |
| Large item content (images, files, long text) | `%LOCALAPPDATA%\Snipdeck\blobs\` | Content-addressed files, written atomically |
| Recent inbox (only after you say Yes; off if you turn it off) | inside `snipdeck.db` | Up to 200 copies and 7 days of copied text, encrypted like Sensitive items (needs Windows key protection). Backups and exports leave it out |
| Settings | `%LOCALAPPDATA%\Snipdeck\settings.json` | Plain JSON you can read and edit. It also remembers which items you last used in which program (program file names and item ids, no text), so the Picker can list them first. On by default; Settings, Panel switches it off and forgets them, and so does erasing all data. Like every setting, it is not in backups or exports |
| Nothing else | | Snipdeck has no licence key and no account. A `licence.key` file left by an older build is ignored; you can delete it |
| Daily backups | `%LOCALAPPDATA%\Snipdeck\backups\` | Zipped `.snipdeck` exports. The newest 7 are kept; you can choose 1 to 60 |
| Exports and list text files (only when you ask) | Your Documents folder | A `.snipdeck` library export, or a `.txt` file from **Export as text** (no sensitive items) |
| Trash | inside `snipdeck.db` | 30 days, then purged |
| Crash log | `%LOCALAPPDATA%\Snipdeck\logs\` | Only written when the app crashes; never sent anywhere |
| Launcher logs and doctor reports (`Snipdeck.bat`) | `%LOCALAPPDATA%\Snipdeck\logs\` | Launcher output with your user name hidden; the newest 10 are kept |

The data folder never roams between PCs. Nothing is written outside it except the Windows autostart
entry (if you turn it on), the two Explorer right-click entries (`HKCU\Software\Classes\*\shell\Snipdeck.SaveFile`
and `Snipdeck.SavePath`, on by default, plus `HKCU\Software\Snipdeck` that remembers it), the clipboard when you
use an item, the temporary paste folder (`%USERPROFILE%\Snipdeck paste files`) and the files you ask for in Documents.

**Microsoft Store build.** The same files, but Windows keeps them inside the app's own package folder
(`%LOCALAPPDATA%\Packages\<Snipdeck package>\LocalCache\Local\Snipdeck`) and deletes them when you uninstall
the app. Start with Windows is a Windows startup task you turn on in Settings, not a registry entry.

## Sensitive items

Items marked sensitive are masked in the UI, excluded from Windows clipboard history and cloud
clipboard, and encrypted at rest on every plan with a key protected by Windows DPAPI. Titles, tags and search
text are not encrypted ([`crypto.md`](crypto.md)).

**Master password.** You can add a password on top of Windows' protection. Snipdeck asks for it
the first time you need a sensitive item, and again after 15 minutes without use. Snipdeck never stores the
password. If you forget it, your sensitive items can never be opened again: there is no recovery key.
While the library is locked, backups, exports and restores wait, so a copy never lacks your sensitive items.

**Clipboard clear.** When you copy a sensitive item instead of pasting it, Snipdeck clears it from the
clipboard after 30 seconds, if nothing else has been copied since. Change the time, or turn it off with `0`,
under **Privacy** in Settings. Pasting restores your own clipboard instead. A text file made by **Export as
text** leaves sensitive items out, because it is plain text.

**Recent inbox.** Snipdeck asks the first time you open the Panel (a new install, or an upgrade where you never chose)
whether to keep the text you copy. Nothing is kept until you say Yes, and you can change it any time in
Settings; an install where you already chose keeps that choice. When it is on, Snipdeck
keeps the text you copy in other programs, up to the last 200 copies and 7 days, in your library
(`snipdeck.db`, on this computer only). Text from a Sensitive item, text Snipdeck copied itself, copies
from programs that ask Windows to keep them out of clipboard history or cloud clipboard (password managers do,
and so do a browser's private windows and its password Copy button), copies made on a browser's own saved-passwords
page, and copies from programs on your exclude list are never kept. A password you select and copy on an ordinary
web page looks like any other text to Snipdeck: add the program to the exclude list if that matters to you.
The inbox is separate from Windows clipboard history (Win+V): removing an entry there does not remove it here. Like Sensitive items, the entries are encrypted in the
database with the library key, which Windows protects for your account (DPAPI); the first copy it keeps sets
that key up, and if Windows cannot protect a key nothing is kept. Entries a version before this one kept as plain
text are encrypted the first time the library opens with its key. While you are signed in to Windows
the key is open, so the inbox is as private as your account, not more. With a master password set, the library
being locked hides the entries, collects nothing, and the key is not available until you unlock. Copies of the
database made by earlier upgrades (`snipdeck.db.pre-v1.bak` to `snipdeck.db.pre-v4.bak`) held that plain text;
the first start of this version empties the Recent entries in them, or deletes a copy it cannot clean. **Clear recent
history** in Settings deletes every entry now, **Pause history** in the tray stops collecting for a while, and
turning the setting off stops it for good. Nothing in the inbox leaves your computer, and imports (Settings ▸ Your data ▸ Import…) read only the file or
folder you choose.

**Windows Hello (optional, with a master password).** If you turn it on, Snipdeck asks Windows Hello (your
face, fingerprint or PIN) to unlock instead of typing the master password. Windows does the check; Snipdeck
never sees your face, fingerprint or PIN. It keeps a sealed copy of the library's key in `settings.json`, which only
a signature from a Hello key that Windows holds for this library on this PC can open, for at most 7 days after you last
typed the master password. Turning the option off removes the copy ([`crypto.md`](crypto.md)).

## Typing features (off unless you turn them on)

**Expand triggers as I type** and **Suggest snippets as I type** are off for a new install. Only while one
of them is on, Snipdeck installs a Windows keyboard hook (and a mouse hook, to notice when you click elsewhere)
so it can see the characters you type in other programs and match them against your triggers. Typed text is
never written to disk, logged or sent anywhere; Snipdeck only keeps the last few characters in memory to compare
them, and ignores keys other programs simulate. A password typed at a terminal prompt (ssh, sudo) is not a password
box Windows can identify, so a trigger could expand there: set that program to Never paste in Settings. Turn both off and the hooks are removed.

## What Microsoft collects (Store build)

Snipdeck itself sends nothing. When you get it from the Microsoft Store, the Store and Windows handle the
download, install and updates, and Windows may send crash and reliability reports. Microsoft shares
counts and crash summaries with the developer in Partner Center (installs, crashes, ratings), not your
snippets or your clipboard. That data is covered by the
[Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement) and your Windows diagnostic
settings (Settings ▸ Privacy & security ▸ Diagnostics & feedback).

## Removing everything

1. Optional: export your library first (Settings ▸ Your data ▸ Export library).
2. Quit Snipdeck from the tray icon. Portable zip: first turn off **Show Snipdeck in the Explorer right-click
   menu** and **Start with Windows** in Settings (or run `Snipdeck.bat uninstall`), because deleting the folder
   leaves those registry entries behind. Setup removes them itself.
3. Delete `%LOCALAPPDATA%\Snipdeck`: the library, daily backups, settings, drafts and logs. Uninstalling with
   Setup removes the program and the temporary paste folder (`%USERPROFILE%\Snipdeck paste files`) and asks
   whether to delete that folder too (default No; a silent uninstall never does); the portable zip has no
   uninstaller: before you delete the folder, turn off **Show Snipdeck in the Explorer right-click menu** and
   **Start with Windows** in Settings, or run `Snipdeck.bat uninstall`, so the registry entries above go too. See
   "Uninstalling" in [`user-guide.md`](user-guide.md). (Store build: uninstall the app; Windows deletes its
   data.)

Snipdeck has no payment data. **Support Snipdeck** opens a donation page (buymeacoffee.com) in your browser only when you press it; that page, not Snipdeck, handles any payment, and nothing changes in the app either way. Vulnerabilities: see
[`../SECURITY.md`](../SECURITY.md).
