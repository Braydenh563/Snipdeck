# Changelog

All notable changes to Snipdeck are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows
[Semantic Versioning](https://semver.org/) from 1.0.0.

"Unverified" marks Windows behaviour that no one has run on a real Windows PC.

## [Unreleased] (1.0.0)

First release. Windows 10 (1903 or newer) and 11, 64-bit. Not code-signed, so Windows SmartScreen asks you to confirm the
first start.

**In short.** A snippet deck for Windows: a Panel at the screen edge that pastes without taking focus, a Picker
search box at your caret, and a Main window for boards, lists, tags and the Trash. Six kinds of item, templates
with fields, Sensitive items encrypted on disk, Recent copies (opt in), emoji, kaomoji, fancy text and symbols, a
colour tool, imports from other tools, daily backups, seven languages and no network use. See
[Known limits](README.md#known-limits).

### Fixed
- **Tab stops on every tag in the item editor.** With the tags row scrolled out of view it went past all of them; now each comes into view, also in a row with more tags than fit. Deleting the last tag of several no longer loses the keyboard. And the tags an item does not have leave no gap before those it has.
- **A mouse button let go of over Snipdeck is no click.** Pressed in another window and released over an item, a colour or a symbol, it no longer uses it.
- **Letting go of a shortcut's Alt opens no menu** or key tips in the program in front, so what is copied or pasted there arrives. Holding Alt or Win a little longer before a paste opens none either.
- **Pastes arrive in Windows 11's Notepad and Terminal.** A typed trigger often left a "v" in Notepad in place of the item's text, or kept the first character of the code in front of it, and a paste into Command Prompt left a `^V` now and then. Backspace right after an expansion now brings the code back there too.
- **Snipdeck no longer gets in the way of another program's copy.** With Recent on, it read a new copy the moment it was announced, and a program that was still finishing it could report that the clipboard is busy. It now waits a tenth of a second.
- **Pastes reach Windows Terminal when its Ctrl+V is switched off.** It showed `^V` in place of the text. Snipdeck now presses Ctrl+Shift+V there, which Windows Terminal always has; Settings > Programs can change it.
- **Letting go of a shortcut's Ctrl last types no stray letter.** Quick capture could replace the selected text with a "c", and a paste could leave a "v", when Ctrl came up just after Alt.
- **Changing the screen's scale no longer freezes Snipdeck.** With the Panel and an editor open, the app could
  stop answering for good.
- **Down goes on from the last search suggestion to the results.** It went back to the first suggestion, and with only one it did nothing.
- **Closing the question for a backup's password says at once that nothing was restored**, with Cancel and with the title bar's close button.
- **A list restored a second time brings its items back again.** After deleting a list but keeping its items, then restoring it, then Undo, the next restore from the Trash gave an empty list.
- **Delete list in the Panel does what the Main window does.** It never leaves a board without a list: deleting the last one makes a new one in its place.
- **Undo gives a shortcut back to an item in the Trash.** Giving a deleted item's shortcut to another item and undoing it left the deleted item without one, also after it was restored.
- **Deleting an item for good also deletes its half-typed edit** from the disk. One whose item is missing for another reason goes once it has been missing for as many days as the Trash keeps things.
- **A key aimed at a control that is gone does nothing else.** Delete, Backspace, Enter or Space pressed just after the focused control went away only gives the keyboard back. A field that was scrolled out of view is scrolled back before the key reaches it.
  A group name being typed comes back with what was typed, although the list had dropped its row; a held Enter after it does not fold the group. Unverified on Windows.
- **One empty list per press.** Holding Delete in Manage lists no longer deletes empty lists one after another.
- **The Panel's strip buttons take nothing from other programs.** Clicking Select items, Done, Move to Trash or Clear selection while you type elsewhere no longer brings the Panel to the foreground. Unverified on Windows.
- **A merging import accepts a board colour or icon from a newer version** and uses the default instead of refusing the file.
- **A held Delete deletes once.** Holding Delete to clear a search no longer goes on to delete items once the box is empty, in the Panel, the Picker and the Main window; a held Delete on a Recent entry or a saved colour removes one. Unverified on Windows.
- **Shortcuts no longer go dead.** When a list, a strip or a button that had the keyboard is made anew or goes away, the Main window, the Panel and the Picker give the keyboard back, so their shortcuts keep working without pressing Tab first. The same holds after Clear filter, removing a filter, the selection bar's buttons, the Panel's Done, and Edit in Manage boards and Manage lists. Tab no longer stops on nothing in the editors, the fill-in form and Help. Unverified on Windows.
- **A list that comes back no longer takes the keyboard out of sight.** Once Ctrl+N had been used, clearing a search or going back to a list from the sidebar left the keyboard in the folded New item box, so no shortcut worked until Tab.
- **Master password.** After the password is set the keyboard is on **Change…**, so Esc closes Settings; a refused password puts the keyboard in the field that carries the message.
- **The Ask each time bar stays closed** after the kind changes to one without it, so it no longer takes the keyboard when the kind changes back. Ctrl+Z also takes a tool back with Caps Lock on.
- **The keyboard stays where it was.** It is no longer lost after Clear Recent and its questions, after a tag rename, after "Keep editing" in the item editor, after a row button in Manage lists, or after the last saved colour goes. The **All lists** menu scrolls to the highlighted list.
- **Undo where it is promised.** Ctrl+Z and Ctrl+Y work in the Manage lists and Tags windows.
- **Help by keyboard.** The Shortcuts list scrolls with the arrow and Page keys (also from its search box) and with Home and End, and Ctrl+F reaches the search box when the tab is already open.
- **Edit, parked editors and marks.** F2 and Ctrl+E with several rows selected edit the row under the cursor. A list editor that was set aside comes back on the board it was on, even after the boards were reordered. A refresh during a Panel search keeps the marked rows of every list.
- **Merged boards keep their colour and icon.** Importing into one board gives it the colour and icon of a single imported board; with several, their lists take them.
- **Small repairs from the last round of testing.** At 225 % text the smallest Panel keeps three rows (the tip and the pinned strip give way). An edited saved colour's automatic name follows its value. New item pressed again no longer selects the quick-add draft. A search in the Trash says so and offers to search everything. Enter on a suggested word goes on into the results. A restore leaves the keyboard in the backup list, **Import items** opens Settings at Import, Details counts a paste at once, and the Picker, Colours, Settings and Help no longer cut their words at large text sizes. Also: Enter on the inline form's **Sensitive** switch no longer saves the item unprotected; a search that finds nothing says Sensitive text is not searched; **Recent** says it holds what you copied and counts its rows; **Open Settings** there shows the switch; the Panel's add box fits at 225 %; the **Detail pane** button is not shown as on when there is no room; example text is grey in high contrast.
- **Every way of adding a card is one Undo step.** The quick add box, the capture shortcut, **Save from clipboard**, text dropped on the Panel, a saved colour and **Save to…** in Recent were not in the Undo history, so Ctrl+Z right after an add took back something older, such as the new list with its cards. Now it takes back that one card; Redo brings it back. A Sensitive card, which Redo cannot keep, goes to the Trash instead of being erased. **Save to…** in Recent now offers **Undo** and **Edit**.
- **Undo of a delete puts the cards back into the paste stack**, where they were. A card already pasted is not pasted again, and none is skipped.
- **What you add on the first day is in a backup that day.** The daily backup was made once, seconds after the first start, so the rest of that day was in none until the next. Today's file is now renewed when your library changed: about half an hour after the first one in a new library, every six hours later on. It is still one file a day. The new copy takes the old one's place only once it has been read back, and when the old one has something the new one lacks (a deletion that day, a damaged library) it is kept beside it. **Rebuild from backup** no longer offers the backup of the empty library that was started after the damage. Backups now carry the id of their library, so two libraries that share a backup folder keep apart, and the "every six hours" backup and Trash clean-up no longer skip every other turn.
- **A copied password is sealed however you save it.** **Save from clipboard** in the Main window and text dropped on the Panel now treat text that looks like a password or a key as the capture shortcut does: it is saved Sensitive, or not at all when it cannot be encrypted. If that is because your library is locked, Snipdeck says so and asks you to unlock it. **Save to…** in Recent still saves a readable item, because **Save as Sensitive…** is right beside it.
- **Closing the Panel or the Main window no longer ends Snipdeck while the other is open.** Without a tray icon, or with **Keep running in the tray when the window closes** off, closing the Panel used to quit although the Main window was open. Now only closing the last of the two quits, and never while an item, list or board is open in its editor: the editor comes to the front instead. Settings and Help do not count. When the Panel is that last window, it no longer hides by itself after a paste or a click elsewhere, which left Snipdeck running with no window. (Windows: unverified.)
- **A copy or paste of a locked item is finished by its unlock.** You no longer have to ask for it again after typing the password. A paste goes only to the window it was meant for; if another one is in front by then, Snipdeck says so and pastes nothing. A template that uses the clipboard is not finished: the clipboard may hold the password you just pasted, so Snipdeck asks you to copy what the template needs and use it again. (Windows: unverified.)
- **Undo does not touch a change you did not see.** Ctrl+Z right after a delete in Recent, which cannot be undone, no longer undoes an older change elsewhere, and the Undo button no longer offers an edit of a Sensitive item that it cannot undo. It undoes the step it names and no other.
- **Copy of several items says what it left out.** Sensitive items are still copied one at a time only; the notice now says how many were left out, and whether they are sensitive, have no text or could not be read. Before, it said just "Copied".
- **A restore copes with what the library can no longer read.** A damaged item, or one whose attached file is gone,
  cut short or changed, no longer stops the restore preview. A plain item's file is written again from the backup;
  otherwise the backup's copy comes back beside the damaged item. The preview and the message say how many. A file
  that is there and cannot be read just now (in use, no permission) stops a restore, not an import, and says so, so
  nothing is added twice. Of two equal items, the restore brings back the one that is lost, with its trigger, tags
  and label, and a copy it brought back before is not added again after it was renamed or moved. For a damaged item
  in the Trash, the advice now says to restore it first.
- **What you marked Sensitive stays Sensitive.** A backup taken before you marked an item brought it back in plain
  view, with its trigger. The copy is now Sensitive, without a trigger. "Rebuild from backup" keeps the mark too.
- **Undo of an add no longer erases what is in the Trash.** When what a step added has been deleted since, Undo leaves it in the Trash and says so; adding to a list that has deleted items in it is undone by moving the list to the Trash.
- **Undo of a text edit brings large formatting back.** Formatting over 64 KiB (a web page, a Word table) used to be lost at once. It counts towards the 64 MiB the Undo history may hold; past that the notice says that only the plain text came back.
- **Undo of a move brings the group back** with its name, colour and nesting, when a drag, Alt+Up or Alt+Down, or a deleted list had emptied it.
- **The line of a drag tells the truth.** While the list scrolls under a dragged card, by itself at an edge or by the wheel, the line now moves on with it and the card lands there, in the Main window and in the Panel. `Esc` cancels a drag and nothing moves. A drop below the last card puts the card at the end, and a message at the foot of the Panel no longer takes a drag from or onto the cards under it. Unverified on Windows.
- **A drag moves the card under the pointer.** After cards had changed places (a group made or folded, a reorder), a drag in the Main window or the Panel could move the card that was there before.
- After an item is deleted for good, Undo of an older pin or edit no longer moves another item back to
  its old list. After an edit of a Sensitive item, Undo of a deleted tag brings it back for the others.
- **A drop or Alt+Up and Alt+Down with several marked cards moves them all.** Beside a group's header only one of them joined or left the group.
- **A card dropped on the first card of a group goes into that group.** It used to go to the end of the group above. The half of the card under the pointer says whether it lands before or after.
- **Delete takes the highlighted item.** In the Main window the highlight, Details and Delete could name different items after a sort, a new item, a drag, a folded group or an Undo. With nothing highlighted, Delete now does nothing.
- **Undo never splits a group after a deletion for good.** When the step that moved a group is gone from the history, the older moves that counted on it go too, so Undo no longer puts a row inside the moved group or takes one out of its new list.
- A group with groups three levels deep can be moved to another list, and the Panel's command palette no longer offers **Group**, which acted on the Main window's rows.
- **Sensitive items and Undo.** When an item becomes Sensitive, the text its earlier Undo steps held is wiped from memory. Undo then passes those steps and says why.
- **A lost or damaged file no longer splits an item in two.** When a Sensitive item's file goes missing, is damaged or is in use while the library is locked, what you were typing comes back for that same item, and Save writes it there. Before, it became a second item or was held back without a word.
- Opening an item whose file is missing says so, instead of "This item was deleted".
- A tag deleted while an editor has it ticked is left out of the save, and named; the item stays itself.
- When the text you were typing could not be brought back, the message about it no longer hides that your master password was changed or removed.
- **A shorter "Lock after" counts at once.** It used to wait for the timer of the longer time, up to 4 hours.
- Copying something that is already in Recent moves it to the top after a master password change too, instead of adding a second entry. Entries from before a password change made with an earlier build, and pictures copied with one, can still show twice once.
- **Nothing typed is lost by a lock.** A Sensitive item you were editing when the library locked now waits when another editor is open at the unlock, and comes back when you close that one. If the item was deleted meanwhile, your text comes back as a new item. Text in a quick-add box with **Sensitive** on is taken off the screen by every lock too, and comes back in the editor. Locking a second time keeps it all.
- **Quit asks before it loses a Sensitive text that waits for the unlock.** Such a text is only in memory, so it is gone when Snipdeck closes. The message at the lock says so now. Quit also stops at an editor with unsaved Sensitive text, which no draft keeps.
- **A lock is complete right away.** It also takes an editor whose Sensitive switch was turned on a moment before, and wipes the master passwords typed in the form in Settings.
- **Unsaved text outlives other changes.** Text kept from a closed editor is no longer dropped when the item is pinned, tagged, coloured or renamed first, and marking the item Sensitive shows it instead of throwing it away, also when an Undo or Redo makes it Sensitive. No plain copy of it stays on disk. If an Undo removed the item you were editing, saving makes a new item with your text.
- Saving in an editor after an Undo in another window no longer shows one text on the card and pastes another.
- **Undo of a settings reset works from any window.** Undo on "Settings reset" in the Panel, Main or the small message window puts the shortcuts, text size, taskbar button, tray click and start-up entry back as well, and a reset made just after an error keeps its Undo.
- **A change to Start with Windows made while Windows is still asking is kept.** The switch, "When Windows starts", Reset and Undo are written one after the other, the last choice stands, and Undo of anything else no longer waits. "Try again" shows the "Updating your library…" window for an older library, and a data folder that cannot be opened says so.
- **Start-up and file opening are stricter.** A `.snipdeck` file on a network share now asks before anything reads it. A copy started "as administrator" no longer opens files or Explorer saves handed to it by a later, normal launch, and the diagnostic report says it is elevated. A second launch does not write its request into a hand-over box that another account, or a low-integrity program, made first. A copy started on another library (`--data-dir`) now leaves the Explorer right-click entries and Start with Windows alone unless you switch them on in that copy's Settings; a portable copy registers as before. (Windows: unverified.)
- **Start-up.** A library from an older version now shows **Updating your library…** while its search index is rebuilt, instead of nothing on screen. The start-up failure window's folder path and details can be selected and copied. A damaged `settings.json` no longer replaces the one set aside before it: the three earlier ones are kept as `settings.json.bad.1` (newest) to `.bad.3`. Settings written by a newer version keep their unknown fields inside nested settings too. The Doctor's skipped-trigger, data-folder and library-size notes are now in your language. The tray entry **Take screenshot** no longer shows the Quick capture shortcut. The failure window also says how to get the library back from a backup, calls its folder the data folder, and blames another program for a library file that will not open only when Windows says one holds it. (Windows: unverified.)
- **Screen readers follow the arrow keys.** The Picker says which result is selected, its place and how many there are, or that nothing was found. Menus of choices, All lists, the calendar, the colour grids, the format list and the group strip of Symbols speak each entry as you arrow to it. In a template, the placeholder buttons say what they do. Unverified with Narrator and NVDA.
- **Recording a shortcut that is in use** names the shortcut that has it instead of running it: Snipdeck's shortcuts rest while a field listens. Unverified on Windows.
- **Undo in the Picker.** With an empty search box, `Ctrl+Z` takes back what you did since the Picker opened, such as a delete.
- **Copy with several items selected** is in the right-click menu again and joins their texts, as `Ctrl+C` does. Tab into a long text no longer selects all of it, where the next key replaced everything.
- **A new blank no longer remembers the last person.** *Ask each time…* and a placeholder chosen over selected words made a blank already filled with those words, so one Enter sent the last customer's name. The blank now starts empty; in the *Ask each time* bar, tick **Fill in “…” to start with** to keep the words as the suggestion, and a choice made from words has nothing chosen (written `{choose:Name|a|b}`). Templates you already have are unchanged.
- **Save no longer drops a question you have typed.** With the *Ask each time* bar open, Save adds the question first. If it has no name, no words are selected, or the selection changed after you named it, the editor stays open and says so; before, the item was saved as plain text.
- **The *Ask each time…* tip no longer covers your text.** It shows above the button.
- **Esc no longer goes to a hidden "Ask each time" bar.** After a change of the item's kind hid the bar, the first Esc closed it unseen instead of the editor.
- **The command palette keeps its first row under a resting pointer.** Opened with the mouse pointer lying over the list, the palette highlighted the row under it, and Enter ran that command instead of the first one. The highlight now follows the pointer only once it really moves.
- **Large text: the item editor scrolls to its end.** At large text sizes a form with long, wrapped hints stopped scrolling a few lines early, and Tab to its last control lost the keyboard.
- **A deleted suggestion is no longer sent unnoticed.** Delete the suggested answer in the fill-in form and press **Ctrl+Enter**: the box is marked and nothing is pasted. Press it again to send the box empty on purpose.
- **The fill-in preview shows what is still missing.** A blank left empty, also an optional one or one whose suggested answer you deleted, reads as `‹name›` in the preview, instead of leaving a silent hole in the sentence. Only the preview: what is pasted is unchanged.
- **Turning words into a blank.** In a template, select some text and choose a placeholder: the text becomes that blank, its name ready to type over (a choice keeps the words as its first option, an optional section wraps them). Before, the placeholder was added beside the selected words. A placeholder that cannot stand for the words goes in after them, and none is put inside another one. **Ctrl+Z** right after takes it back.
- **A library moved aside stays said.** When a library that cannot be read is moved aside and a new one started, Main now shows a notice until you dismiss it, naming the folder, with **Restore from a backup…** and **Open folder**. The start-up window shown while another program holds the library has **Try again**. A Settings search for "restore" or "damaged" finds the backups. (Windows: unverified.)
- **No restore leaves sensitive items out silently.** Restore and Rebuild from backup now ask for the password of a backup made under another master password also when your library already has a key of its own (before, its sensitive items were left out). The restore preview counts what the restore will really bring back, Restore can be chosen for a backup that holds only sensitive items, and the preview, the restore message and the rebuild message say how many sensitive items are left out and why (password not entered, made by another Windows account or PC, damaged...). A backup sealed by another Windows account or PC still cannot be opened. (Windows: unverified.)
- **Keys.** One damaged entry in the list of earlier keys no longer costs the others. A key that is not your library's own is refused before it can seal anything. Pictures of sensitive items are no longer kept in memory by the viewer, and locking drops the other ones too. The messages for a key Windows will not open now say what happened at the start, for a blocked copy and in the unlock window.
- **Each library has its own Windows Hello key.** Turning Windows Hello off in one library no longer takes it from another. A library that already uses Hello goes on working and moves to its own key the next time you type its master password (Windows asks for Hello once more then). Unverified on Windows.
- **One lost file no longer keeps your library locked.** A sensitive item from before your library had a key, whose attachment file has since gone missing, stopped the first master password, and could stop an unlock with the right password. Now the library opens, everything that can be encrypted is, and Snipdeck names the item that is not. It is left as it was and tried again at the next opening.
- **A damaged sensitive item no longer blocks a password change without a word about it.** When the master password cannot be set, changed or removed because sensitive items cannot be opened, Snipdeck names them and the list each is in, those in the Trash too, and says how to get past them. A file that is only missing (a sync that has not finished, a drive that is away) is not called damage. As before, nothing is changed and none is deleted or skipped for you.
- Japanese and Chinese messages made of several sentences no longer have a space after "。", and the Portuguese rebuild message has the right gender.
- **A lock holds during a rebuild.** Locking Snipdeck while Rebuild from backup runs no longer ends with the library unlocked: the rebuild stops before it changes anything, or finishes locked if it was already writing.
- **Held keys no longer change what Snipdeck types.** The Backspaces that erase a typed trigger, a template's Tab, Enter and cursor keys and a Tab given back after a suggestion go out bare: a Ctrl, Shift, Alt or Windows key you still hold is let go first. Unverified on Windows.
- **A copied Sensitive item is cleared at its time**, also when a paste or a capture borrowed the clipboard just then and put the copy back, when a template was cut off part-way, or when the clipboard was busy as the library locked. Something you copy yourself meanwhile is left alone.
- **Typed triggers keep working all day.** Windows can remove the typing hook without a word, for example after sleep; Snipdeck now notices and puts it back, and reads Caps Lock again, so a held Caps Lock or one pressed on the lock screen no longer turns your triggers to capitals. Unverified on Windows.
- **The dock and the Panel survive a change of screen.** At a new resolution a docked Panel, tucked or open, goes to the new edge and keeps its size; at a new scale it keeps the size you see. When a screen is unplugged, the Panel goes to its own place on the other one, which is no longer overwritten. Unverified on Windows.
- **A capture leaves a newer copy alone.** Something you copy while the selection is being read stays on the clipboard, and is no longer replaced by what was there before. A paste whose keys Windows took only in part, but with the paste key down, counts as a paste, so a paste stack does not offer the item again. A capture never takes a text whose "keep me out" mark could not be read. Unverified on Windows.
- **Copied files and the clipboard last.** Files you copied from Snipdeck still paste after two later file pastes, and a second copy of a sensitive Files item keeps its files until its own clear time. A template that ends in a key no longer empties the clipboard when that key cannot be sent. Unverified on Windows.
- A paste no longer asks Word and Excel for their link and embedding data, which could put a hidden bookmark in your document. Those formats are not put back after a paste; text, formatting, pictures and files are. Unverified on Windows.
- A program that does not respond no longer holds up Snipdeck's clipboard, a big picture no longer keeps the clipboard from other programs while it is converted, and a bitmap with an empty transparency channel is kept as a visible picture. Unverified on Windows.
- A second Snipdeck on another data folder no longer deletes the files the first one pasted. Unverified on Windows.
- The tray icon is drawn again at the new size after a change of scale. Unverified on Windows.
- **Tab no longer deletes the word you selected.** In Code and Template text, Tab with a word selected replaced it with spaces, and
  Undo could not bring it back. It now indents the line and keeps the word selected, and `Ctrl+Z` takes the indent back.
- In the item editor, Esc in the text closes the find bar first; it asked to discard your changes.
- An untitled template is named without its placeholder syntax: "Your order … ships …", not "Your order {field:Order|42} ships {date}".
- **A new item that opened with text is kept too.** Quick add's **More options** and a template made from examples lost everything you
  had typed when the window they came from closed. **New item** now brings it back, and an older half-typed item is kept beside it.
- Asking for another item while one is being edited now says so in the editor, with both names. Before, the open one just came to the front.
- An unsaved item comes back with its trigger, the trigger's options and "Always paste as plain text"; they were left out before.
- A placeholder you choose right after naming a blank goes in after that blank, not inside it.
- `Ctrl+Z` takes back a placeholder chosen from the suggestions.
- Changing a sensitive picture or file that came from an imported archive, even only its title, no longer removes its Sensitive mark and its encryption. The editor says that it stays sensitive, and its preview is masked.
- After "Ask each time…" turns a text into a template, the line that says how Tab leaves the field shows right under it, before the first Tab.
- **Replace changes the match you found.** In the item editor, find a word, type the replacement and press **Replace**: it skipped
  the match that was selected and changed the next one. The selected match now stays highlighted while you type, and is the one replaced.
- In the Fill in template form, a day picked in the month grid after you had typed a date went into the pasted text, but the box went on showing the date you typed. The box now shows the day you picked. With a short date format that writes the year in two digits, picking a day of 1985 pasted 2085; such a day is now written as 1985-03-04 (the format is read from Windows: unverified there).
- **A template no longer pastes a wrong number without a word.** `{number}` and `{calc}` read what you
  type by your number format, Windows regional settings included: "1,000" is no longer 1. A number that
  can be read two ways keeps the form open and asks for it without thousands separators, and a sum over an
  unreadable number pastes `#NUM!`. (Windows regional settings: unverified.)
- **Imports say more about what other apps had.** Espanso date offsets and trigger options are kept or
  named; switched-off Beeftext combos come in without a trigger,
  case-insensitive ones stay so and loose matching is named; Ditto picture and file clips are counted,
  not imported as their description; a folder import says how many files were not text; "skip duplicates"
  leaves no empty lists; a cut list name is said.
- In the fill form, Enter no longer lands on Cancel when the last field is switched off; it pastes.
- UPPER, lower and Title case leave a template's placeholders as written.
- Cells copied from a spreadsheet keep their table (unverified on Windows).
- A crafted `.snipdeck` file with long chains of tags or groups, or thousands of groups, no longer keeps the
  import busy.
- Settings, Privacy now says that pasting a file writes temporary copies.
- Deleting for good, marking an item Sensitive or removing a Recent entry no longer freezes the window for 5 seconds while a backup or the weekly check is reading the library. The database's log file is emptied when that job finishes, or the next time Snipdeck starts. **Erase everything** is refused while a check is running, and says so; the check does not start while an import or a rebuild is running.
- Recent: after the computer's clock is set back, a new copy stays at the top and is no longer the first one dropped when the list is full.
- Recent: deleting, clearing or pruning entries saved before the library had a key also removes them from the database's log file.
- The weekly library check no longer freezes the windows on a large library: it runs on a worker with its own read connection. A rebuild from a backup is refused until it is done, and saving carries on as usual meanwhile.
- **Undo keeps the place.** Undoing a move puts the item back next to the item that was above it, even after the list was renumbered. Undoing a new group leaves its items in their exact places too, so a deleted neighbour is restored on the right side of them; undoing a tag delete finds the tag by the same name rule the library uses.
- When Undo of a text edit can no longer bring back the dropped formatting, the notice says that only the plain text came back.
- Changing the encryption key no longer removes a Recent entry because of a passing disk or database error; the change stops and nothing is altered. If it fails every time, clearing Recent gets past a picture there that cannot be read, and the message says so; when the disk is full it says that instead.
- A failed **Delete forever** or **Empty Trash** says that nothing was removed, and why where it is known; a failed automatic Trash clear-out says that nothing was removed.
- Saving a very long text no longer stalls the window: search reads the first 256 KiB of a text (words further on are not found; the text is stored whole). A text saved before this change stays searchable in full until it is saved again, unless an upgrade from an older library (below schema 11) rebuilds the search index or the library is rebuilt from a backup.
- Undo history is held in memory up to 64 MiB; past that the oldest of the large steps are forgotten. The latest step is always kept, however large, and forgetting a large step can take earlier, related steps with it.
- **A very compressible file no longer stops backups.** A file or picture over 5 MiB that shrinks more than 500 times (a blank bitmap, an empty disk image) made every new backup fail its read-back check and be removed, and made an export that Import refused. Snipdeck now packs such a file less tightly, so it takes more room in a backup or export: about a hundredth of its size for a blank bitmap (80 KB for 8 MB), and its full size in the worst case. An export written that way by an earlier build is still refused.
- **Typing a number of backups to keep no longer deletes backups early.** Typing "10" into **Daily backups to keep** applied the "1" first and removed the older daily copies at once. A typed number now takes effect on Enter, when you leave the field or when you close Settings; Esc drops it, and a number under the minimum is refused instead of being raised to it. **Days in the Trash** and the two Recent limits work the same way.
- The toast's **Undo** of a move is withdrawn once a group has since been moved or made in the list the item came from (the group may cover the place where the item was), or once a group that Undo would make again has been ungrouped (the group the item left, or one around it). Ungrouping leaves the Undo of a move by dragging onto a list or a panel tab (making or moving a group in the list it left still withdraws it).
- The daily clean-up of unused attachment files is no longer noted as done when the backup running beside it kept it from deleting anything; it runs as soon as that backup is done.
- **Restore puts items back into their group.** Restoring a backup into a list that still has a group made a second group of the same name at the end of the list. The items now join the group they came from (also when it was renamed or moved since), or else the one of the same name inside the same parent group, and a group that is gone is made again inside its parent. Where several groups share that name, none is joined by name: a second group is made rather than a wrong one filled. Import is unchanged.
- **A paste goes to the window you aimed at, or nowhere.** When Windows will not bring that window forward, or another one comes to the front, Snipdeck sends no keys: it copies the item and says so. This now covers templates from their first piece, symbols, colours and recent copies, and a paste that waited for the one before it. Unverified on Windows.
- The paste stack stays on an item whose paste did not happen, and **Paste next** with a template's form open brings the form forward with your answers in it. When a busy clipboard cuts a template off part-way, a message says only part was pasted.
- A quick capture keeps what you had copied until it is back on the clipboard: when another program holds the clipboard it tries again for two seconds, and says so if it never could. Unverified on Windows.
- An edit or a permanent delete made while an import or a restore is being written says that, and no longer blames another program or suggests a restart; the automatic Trash clear-out waits until the write is over.
- Import: items that share their text (two Espanso triggers, one colour in two palettes) are all
  brought in; only what the library already has is skipped.
- Espanso import: unquoted numbers and true/false keep the text as written (`+49…`, `1.50`,
  `0xFF8800`), and `.inf` no longer makes the whole file unreadable.
- **Imports keep more, and name what they could not keep.** A CSV or text file saved by Excel or old Notepad in
  Windows Western encoding keeps its accents instead of showing �, and the preview says how it was read. CSV
  headings in any of the app's languages are recognised. The preview now says when the first row was imported as an
  item, when a quotation mark is never closed, when groups were folded into one list, when a sensitive item lost
  its trigger, and when Ditto rows could not be read; notices about a cut-off source come first. A Ditto database
  that is in use is no longer called "not a Ditto file", and clips with no date are dated today.
- **The clipboard history import leaves out entries that look like passwords or keys**, and says how many.
- Saving text files from Explorer still says they were saved as text when some files were skipped.
- A board, list or tag name made only of invisible characters is refused.
- **The saved colours list has one name.** The list the Colours tab saves to is called **Saved colours**; a library whose list is still called **Colours** has it renamed once, automatically, the first time this version opens it (a list you renamed is left alone). **Remove all** beside Saved now says how many it removes ("Remove all (37)") and so does the message that offers Undo.
- When your library cannot be opened at the start, Snipdeck now says why in plain words and in your language (another program is using it, it is from a newer version, an update of the library failed, the disk is full, the folder is read-only, a rebuild was interrupted, or it could not be read), shows where your data is, and offers Open data folder and Quit. For a failed update or a failed read it also offers Start a new library: your library is moved into a new folder (nothing is deleted), Snipdeck starts with an empty one and points you to Settings > Backups and your data > Restore. If the move fails, the window says your library could not be moved. Before, it showed the raw error in English and quit (Windows: unverified).
- **A backup whose password is forgotten still restores.** Close the password window, restore again, and everything but the sensitive items comes back; the notice says how many sensitive items were left out. Any restore that leaves sensitive items out now says so.
- **Backups and the master password.** A backup made before the master password was set, changed or removed keeps its sensitive items restorable afterwards (the earlier data keys are kept, sealed under the current one). Each backup now carries the key record of its time (archive format 1.4), so it restores into a new library on the same PC and Windows account after the database is lost; a backup made under a master password asks for that password first, and a wrong one changes nothing. Backups made by earlier builds carry no key record, and a password change made by an earlier build already left older backups unreadable. A locked library is now backed up (daily and "Back up now") with its sensitive items encrypted as stored, instead of the daily backup silently waiting for an unlock. The text typed in a sensitive item when the library locked comes back after the password is changed or removed from the locked library. The Restore preview and the Rebuild confirmation say that a backup does not hold the Trash. (Windows: unverified.)
- A large import or restore no longer freezes the window: it is written in the background, all of it or none, and edits wait until it is done.
- **225 % text size.** Settings rows put the control under the title when it would leave the title less than a word's room (the shortcut and Theme rows), so the labels no longer wrap word by word and the "?" is never behind a control. In the Panel the header's icon buttons are centred on the board name and grow with the text (to 40 px), the tab strip's buttons grow with it, and the "Open Main window" button at the foot is whole inside the window (the Panel's narrowest width is about 370 px at 225 %, was about 337). The Main window's minimum size never exceeds the screen's work area, so it can be resized on a 1366 x 768 screen. The Main toolbar's **New item** button is as tall as the Detail-pane toggle beside it (32 px, was 28 at 100 %) and a square of that side when only the icon shows (was 48 px wide). Measured in the test frames; unverified on Windows.
- The Picker keeps one height: it no longer grows and shrinks with the number of results as you type or switch the filters under the search box. Only the F3 preview adds height.
- **The global shortcuts are easier to find.** The tray menu now shows the shortcut beside Open Panel, Open Picker and Take screenshot, and hovering the tray icon names the Panel and Picker shortcuts. They follow what you set in Settings.
- **Windows Hello is offered as soon as Snipdeck starts.** With "Unlock with Windows Hello" on, the unlock window used to show only the password after a start, and Hello appeared once the password had been typed. The Hello copy of the key is now kept between runs (it opens nothing without your Hello), so the unlock window offers Hello or the password from the first unlock. The password is still asked every 7 days.
- The Panel takes the keyboard whenever it should: after the hotkey shows it you can type straight away (a printable key opens search with that character), F1 and the other Panel shortcuts work after any show or expand, Colours Ctrl+I works after a collapse and reopen, and clicking back into a Panel text field from another app gives that field the keyboard, so Ctrl+V and Ctrl+C in Find, Replace with, search and the quick-add box act on the field.
- A Panel drop-down closes when you go to another app (Alt+Tab, the taskbar), also when it never had the keyboard; and the Panel that asked for the unlock window comes back, with the keyboard, once the library is unlocked (Windows: unverified).
- Panel clicks go where the user is now: a click reads the Target at the click, not at the last change of window, so it no longer copies ("can't take text") into an app that can take text, and Shift+click (copy only) and Ctrl+click are heard while another app has the keyboard (Windows: unverified).
- **Paste, capture and the paste stack.** A deleted, trashed or erased item no longer blocks the paste stack. The capture hotkey no longer freezes the app for up to 1.8 s when nothing is selected, does not send Ctrl+C into Snipdeck itself, honours "exclude from history" marks and saves a secret-looking selection as Sensitive. Restoring the clipboard after a paste no longer stamps Snipdeck's privacy markers on your own copy (unverified on Windows). A paste that comes while the previous one is still restoring your clipboard is queued and starts when that one ends, so the window no longer freezes for up to half a second (one deep; Picker, trigger, symbol, colour, Recent and fill uses still wait for the previous paste). The Panel redraws once when a paste ends instead of 50 times, its search waits 120 ms for the next key on one- and two-character CJK or Thai words, and the stack bar's Back, Paste next and Restart buttons fit at large text sizes and in French. Ctrl+K and the Main item menu can add an item to the paste stack, and Ctrl+K can step back, restart or end it; ending it says "Paste stack cleared" with Undo, and Help finds the stack shortcuts by the word "stack". Long-text find and replace on a very long text reads it fewer times per keystroke. A master-password step that fails says nothing was changed, and Settings reset applies row density and the tray double-click.
- German and French now use one register: German "du" and French "vous" in every string (22 strings said "Sie" or "tu"), and `scripts/i18n.py check` fails a string that breaks it.
- Symbols › Styles: a style no longer rewrites characters you typed. `２０２４年，東京！`, `x ∈ ℝ`, `①` and `ɪ` stay as typed when you apply a style or a Format row; only the maths alphabets (bold, italic, script, fraktur, double-struck, sans-serif, monospace) and the underline and strike marks are folded back first. A circled, fullwidth or small-caps text goes through the **Plain** row before another style.
- Windows crash handler: a native crash (access violation and the like) now writes its `crash-` report from a handler that allocates nothing and takes no lock, with the folder, version and time prepared in advance (Windows: unverified). The report no longer includes a backtrace.
- Portable launcher: `Snipdeck.bat update` no longer deletes a portable library left in `app.old` by an earlier update that could not move it. It stops and says where the library is. The library moves before the `portable` marker, so a failure never leaves an empty app folder that looks portable (unverified on Windows).
- **Trash and boards.** "Delete for good" on a board or list now also purges what was deleted inside it, and its confirm names the board or list with the counts. Restoring one item from a deleted board brings back only that item and says which board it is in; Undo puts it back. Restoring a backup into a younger library no longer makes a restored board the default board, so Undo works. Manage boards asks before deleting an empty board too, keeps keyboard focus on the list, reaches the toast's Undo with F6, and says "Restored board “X”" on Undo. The Help window says when a rebuild file is from another library, and the library check warns when attachments near the backup size limit. Unverified on Windows at 225% scaling.
- Explorer right-click menu: a bug in the Store build's handler can no longer end File Explorer (every handler method answers an error instead), and with the setting off, start-up removes entries an earlier install left behind. Unverified on Windows.
- **Boards in the Trash.** A deleted board and a deleted list now show their own icon and a note ("Board. Restoring it brings back its lists and items."), so they no longer look like snippets. The default board (your first one, marked "(default)" in Manage boards) can no longer be deleted, in the app or the store, and deleting any other board no longer moves its lists to another board first: the board goes to the Trash with its lists and items, and Restore or Undo brings them all back (before, restoring a board whose lists had been moved left it empty).
- Pasting into VS Code, Chrome, Edge and other apps built on Chromium or a web view gave nothing. Snipdeck now puts every format on the clipboard at once and restores your previous clipboard half a second after the paste. Unverified on Windows.
- **Keyboard, contrast and wording.** Esc on a one-time hint dismisses it, and dismissing it no longer leaves the keyboard focus nowhere. In a contrast theme the current row in Manage lists and Manage boards is outlined. The segmented choices have a stronger outline. "Set a Paste next shortcut…" is a button you can Tab to. The lock mark is read as a button only when it does something. Page Up and Page Down in Recent move one screen. An open Colours drop-down keeps the focus when the Panel takes the keyboard. A closed Main window no longer uses up a one-time hint. A one-item paste stack no longer reads "All 1 pasted".
- **Dates, names and translations.** The Long date and 12-hour time choices are laid out the way each language writes them, their examples use 31 January so day and month cannot be confused, and a custom pattern shows an example as you type it. German, Portuguese, Chinese and French use one word each for tag and paste stack. An exported palette is never named after a Windows device (CON, NUL, COM1) or given an over-long name.
- The Main window's smallest size follows the screen it is on when you move it to another one. (Windows: unverified.)
- **Keys and questions act on what you see.** "Delete for good" removes the entry the question named, even if something lands in the Trash while it is open, and the command palette now asks before it. Delete and Enter stay on the same entry when Main or Recent re-sorts. Typing "/" in a group's name no longer jumps to search. In the tag and group colour dialogs the arrows move and Enter applies. Tab reaches every tag in Manage tags. A saved colour's menu says "Move to Trash".
- **Fits at large text sizes.** In longer languages the New tag field in Manage tags keeps its width (its buttons move under it), dialogs grow with the text size, the lists of places to nest a tag stay inside the window, the first run shows "Also keep what I copy?" in every language, the Panel's shortcut button has a shorter label, and the choices in Settings no longer run off a narrow window. A toast too narrow for its Undo and Edit buttons puts them under the message instead of squeezing it, and the smallest Tags window keeps room to type a new tag. The import preview's list of warnings is headed "Left out or changed".

### Added
- **Any colour.** Lists, boards, groups, tags and items take any colour: the named ones as quick picks, and
  **More colours…** for your own. Items and tags gain Rose. A library with custom colours is schema 20, and its
  archives are format 1.5, which older builds refuse.
- **A locked library can be unlocked from the lock.** While locked, the lock in the Panel footer asks for the
  password or Windows Hello, and the command palette offers **Unlock Snipdeck** in place of **Lock Snipdeck**.
- **Saved colours, by palette or list.** The Colours tab's **Saved** section can show any palette or any list that holds colours; Save, View list and Remove all act on the one shown.
- **More picture formats, and Replace.** A JPEG, WebP, GIF (first frame) or BMP picture becomes an Image item,
  kept as PNG, from the editor, a copied or dropped file, the Explorer entry and Paste. The editor of an existing
  Image or File item can replace its picture or file, and Undo brings the old one back. A picture over 50
  megapixels, damaged or cut off is refused with the reason. An animated GIF or WebP that is copied, dropped or
  saved from Explorer stays a File item. Pictures are read and decoded away from the window, so a large or
  broken one does not freeze it.
- **The Picker puts what you use in this program first.** With nothing typed it lists what you last used in the program you are typing in, then everything else. Program file names only, kept on this computer; Settings > Panel switches it off and forgets them. Unverified on Windows.
- **No accidental Enter in a terminal.** Pasting into Command Prompt, PowerShell, Windows Terminal or another terminal leaves off the line breaks at the very end of the text, so a saved command waits for you to press Enter. `{key:enter}` still runs it on purpose. Unverified.
- **Use last answers.** When a template asks something you have already answered, in this or another template, the Fill in template
  window offers to fill it in again with one press and shows each question with the answer it would fill in. The answers stay in memory, are forgotten when Snipdeck
  closes or locks, and are never kept from a sensitive template.
- **Ask each time.** Select the words that change in a snippet, such as a customer's name, press **Ask each time…** in the
  editor and name the question. The item becomes a template that asks for them at each use, everywhere the words
  are, without any placeholder to type. One Undo brings the text and the kind back.
- **Make a template from these…** Select a few text items that are versions of one text (the last replies you sent about an order, say), right-click and choose it. Snipdeck keeps the words they share, turns what differs into blanks (a name, an order number, a date to pick, a choice, a tick box for a line only some have) and opens the template in the editor for you to check and save. The questions are listed there with a box to name each one and what your items have in that place. The items you selected stay as they are. Also in the command palette.
- **Date and time format.** Settings > Typing sets how `{date}`, `{time}` and `{datetime}` are written (your computer's regional format until you change it).
- **Explorer right-click menu.** Right-click a file in File Explorer: **Save contents to Snipdeck** saves the text inside a text file, or a picture, as an item (the toast says the file itself is not kept) (up to 2 MB each, 20 files at a time), **Save path to Snipdeck** saves the file's path. Works whether or not Snipdeck is running, with a toast and Undo. The Microsoft Store version shows them in Windows 11's main menu; Setup and portable show them under Show more options. Text that looks like a secret is saved Sensitive (and skipped, with a count, when the library has no key protection or is locked). Files on a network share, in WSL, over-long paths and online-only cloud files are counted as not added, with a toast. On by default; Settings ▸ Opening the Panel turns it off. Unverified on Windows.
- Symbols › Styles: a style now starts from the plain letters, so Bold on bold text stays bold and the other previews no longer change. New Format rows (bold, italic, bold italic, underline, strike) paste real formatting (HTML and RTF) that keeps the destination's font in Word, OneNote and Outlook. Unverified on Windows.
- On Windows the list of every drop-down field opens in a window of its own, so it passes the window's edge (menus still clip). Unverified on Windows.
- **Data-folder warning.** At start-up Snipdeck warns when the library is on a network drive (a share can copy it
  half-way or open it on two computers at once) or in a folder synced by a service (a synced copy is still a copy).
- HSL and HSB copies keep one decimal (`hsl(214.8, 64.9%, 53.1%)`) so a copied colour pastes back unchanged. Copying the Name of a colour no CSS keyword equals now says why it copied nothing.
- **The Panel**: a strip at the screen edge that never takes the focus from the app you are typing in. List
  tabs, a pinned strip, search, a row menu (Use, Copy, Edit, Pin, Move, Colour, Sensitive, Delete), and a menu
  of its own (Open Snipdeck, New item, Settings, Pause hotkeys, Quit).
- A **New item** row in the Panel, multi-select with a bulk bar (move, colour, sensitive, delete), **Show
  numbers**, and **Reset size and position**. Resize by dragging its edges (284 to 480 pixels wide); size and
  place are remembered for each monitor. The keep-on-top button is a pin icon that looks pressed when on.
- **Edge docking**: the Panel floats wherever you drop it. Hold the pointer at a screen edge while dragging and a
  frame with "Release to dock" shows where it will go; pull back to cancel. A docked Panel tucks into a thin tab
  that opens on hover, click or both, with hover and leave delays, and stays open while you use it. Floating and
  docked sizes are remembered apart for each monitor. The top of the Panel is a full-width grab strip.
- **Paste as plain text**: `Alt+Enter` or `Alt`+click in the Panel and the Picker pastes one item without its
  formatting, and the editor has an **Always paste as plain text** switch per item (SPEC 5.1a). Items imported with
  that setting now honour it. Unverified: whether `Alt`+click shows the target's menu bar on Windows.
- **Preview** in the item editor (`Ctrl+P`): see the item as the Panel and the Main list draw it.
- **The Picker** (`Ctrl+Shift+Space`), the template fill form with a live preview, and quick capture
  (no shortcut until you set one in Settings). `Alt+1` to `Alt+9` use that row. **Paste next** and **paste stack**.
- **The Main window**: boards, lists, tags, Pinned, Recent and Trash in a sidebar; compact, comfortable and
  tile views; search; multi-select; move to list; tags; colour labels; list icons; drag and drop; keyboard
  reordering; a **Hide Panel / Show Panel** button; Duplicate (`Ctrl+D`); Export as text.
- **Undo and redo** for library changes: `Ctrl+Z`, `Ctrl+Y` and buttons in the header and toolbar. Deleting
  also shows an Undo button for at least 5 seconds.
- **The item editor** for text, code, link, template, image and file items. It opens at the height of its
  form, and unsaved changes are kept as a draft that survives a crash. Editors for boards, lists and tags.
- **The Trash** keeps deleted items, lists and boards for 30 days by default (Settings → **Days in the Trash**).
- **Settings**: hotkeys with conflict messages, theme, accent colour, language, window behaviour, start with
  Windows, tray, never-paste-into programs, support link, backups, export, import and erase. **Reduce motion** also
  follows Windows.
- **Import** from a `.snipdeck` file, Ditto, CopyQ, a folder of `.txt` and `.md` files, and Windows clipboard
  history, always after a preview. Export of the whole library, daily backups (1 to 60 kept) and restore.
- **Recent inbox**: Snipdeck asks the first time you open the Panel and keeps nothing until you say yes. The
  last 200 copies or 7 days, skipping password managers and your exclude list, with **Save to…**, **Pause
  history** and **Clear recent history**. Entries are encrypted on disk.
- **Sensitive items**: hidden in lists until you hold `Space`, kept out of Windows clipboard history, encrypted
  on disk, and cleared from the clipboard after 30 seconds.
- **Free, with an optional Buy Me a Coffee link**: every feature is on, on every build, with no licence key, no
  tiers and no board limit. **Support Snipdeck** in Settings, Help > About and the command palette opens the donation
  page in your browser; it is optional, keeps the app free and unlocks nothing, and the app handles no payment
  data. Unlimited boards, templates that ask for values, paste next, paste stack and a **master password** are
  there for everyone. Settings and libraries from builds that had a licence key still open; the old
  `licence.key` file is ignored.
- Templates with `{date}`, `{time}`, `{clipboard}`, `{cursor}`, and fields and choices.
- A command palette (`Ctrl+K`), a shortcuts sheet (`Ctrl+/`), a welcome tour, a Getting started list, Help
  (`F1`) with a Troubleshoot checklist and About, and **Take screenshot** in the Panel, tray and palette.
- A tray icon with a translated menu. Left click toggles the Panel and double-click opens the Main window.
- **Sidebar collapse**: a button in the sidebar header (and `Ctrl+B`) folds the Main window's sidebar to a
  rail. **List icons** are tinted in the list's colour. The command palette also opens with `Ctrl+Shift+P`.
  **Quick add**: `Ctrl+N` opens a one-box add in the Panel or an open list; its **More options** opens the editor.
- **Settings > Privacy > Clear recent emoji and colours** forgets the recently used emoji, symbols and colours.
- Overlay scrollbars on every scrolling surface.
- Spanish, German, French, Brazilian Portuguese, Japanese and Simplified Chinese.
- Screen-reader names on every icon button, status messages that are announced, a focus ring, and text that
  follows the Windows text size.
- `Snipdeck.bat`: double-click to download the latest release, check its SHA-256, unpack and start; later it
  starts offline. Also `update`, `reinstall`, `backup`, `restore`, `doctor`, `logs` and `uninstall`.
- `--check-db` and `--troubleshoot`. Crash reports (newest 10 kept) that never quote your snippets.
- Releases carry a SHA-256 file and build provenance (`gh attestation verify`).

- Help > Troubleshoot has **Rebuild from backup…** for a damaged database: it sets the old file aside and
  recovers the items it can read.
- The Main window toolbar is grouped by function, the Panel's board menu has New board, Rename board and
  Delete board, and the Help tools row is tidied.
- **Windows installer**: `Snipdeck-Setup-<version>.exe` installs Snipdeck for your account (no administrator
  prompt) with a Start-menu entry, an optional desktop icon and an Apps & features entry. Running a newer Setup
  closes Snipdeck, upgrades it and keeps your library; uninstalling keeps the library unless you choose to erase it.
  The portable zip stays available.
- **Microsoft Store package**: the release build can make an MSIX for Partner Center. The Store build is free
  with every feature unlocked; "Start
  with Windows" uses Windows' own startup list and "Check for updates" opens the Store.
- `snipdeck.exe --quit` asks a running Snipdeck to quit cleanly (Setup uses it to upgrade).
- **Groups in the Main window**: in a list sorted by hand, `Ctrl+G` groups the selected rows under a named,
  foldable header, as in the Panel. `Left`, `Right` and `Enter` fold a header, `F2` renames it, `Delete` moves the
  group and its items to the Trash, and `Alt+Up` / `Alt+Down` (or a drag) moves the whole group. The command
  palette and the shortcuts list have the group actions. Search shows a flat list, and a list that holds groups is drawn as
  rows, and the Tile view button rests until the list has no groups.
- **More importers** in Settings > Import...: Espanso, Beeftext, TextExpander (CSV) and PhraseExpress (CSV), beside
  Ditto and CopyQ, with the same preview, report and Undo. Their abbreviations are kept as triggers.
- **More placeholders**: `{uuid}`, and date maths after `date`, `time` and `datetime`, for example `{date+3d}`,
  `{date-1w:%Y-%m-%d}`, `{time+90min}`, `{datetime+1mo:%F %H:%M}` (units `d w mo y h min`, chainable).
- **Paste as...** in the item menu: Plain text, UPPERCASE, lowercase, Title Case, Trimmed, slug.
- **Richer fill-ins**: `{multiline:Name|default}` (a box of several lines; Enter adds a line,
  Ctrl+Enter pastes), `{pickdate:Name|FORMAT}` (a typed `YYYY-MM-DD` date, today when left empty; a date that does
  not exist is refused on its field), and `{optional:Name}...{/optional}` (a tick box; the text inside pastes only
  when ticked). The item editor offers all three as chips.
- **Tips**: a fourth Help tab with eleven cards (a title, two lines, a picture and a Try it button), reached from the
  tray, Help, the last page of the welcome tour and a Getting started card.
- **Rich paste**: pasting into the Panel or Main, and the capture hotkey, keep HTML and RTF beside the text, so the
  item pastes formatted in Word or Outlook and as text in Notepad. Rows show a "Formatted" mark; editing the text
  says the formatting will be removed, and "Remove formatting" drops it alone. Unverified on Windows.
- **Groups inside a list**: mark rows and press Ctrl+G (or use the item menu) to gather them under a named,
  collapsible header. Drag items into or out of a group, drag a whole group by its header, rename it in place, and
  undo any of it. Search keeps the matches under their group's header. From the keyboard, Alt+Up/Down moves a
  group, Space (like Enter) folds or opens it, and the header menu has Move up and Move down. Unverified with
  Narrator on Windows.
- **Typing triggers** (Settings > Typing, off by default): "Expand abbreviations as I type" replaces a trigger you
  type in another program with its item, after a space, punctuation or the start of a line. Not in password
  boxes, Never-paste programs, elevated programs or for Sensitive items; only the last 32 characters are kept, in
  memory. If the watcher cannot start, a message says nothing will be expanded or suggested. Unverified on Windows.
- **Suggest as you type** (Settings > Typing, off by default): after two characters of a trigger a small hint at the
  text cursor names the item; Tab inserts it, and Tab is taken only while the hint shows. Esc or any key that is
  not typing, or 5 seconds of quiet, drops the hint. Unverified on Windows.
- **Trigger field in the item editor**: 1 to 32 characters without spaces, unique; a one-character trigger gets a
  warning, saving an overlapping code shows a message naming the other item, and a Sensitive item shows that it
  has no trigger. Windows-only behaviour is unverified.
- **Windows Hello unlock**: with a master password set, Settings > Privacy > **Unlock with Windows Hello**
  lets your face, fingerprint or PIN unlock the library. Switching it on asks Hello twice to check it repeats.
  Nothing is written to disk: an encrypted copy of the key lives in memory, so after a restart, and every 7 days,
  the password is needed once (the next password unlock asks Hello once to set it up again). Cancelling an unlock
  keeps the button for another try; a failure falls back to the password. A switch-on that is cancelled or fails
  stays off ("Windows Hello was not turned on." or "...didn't work, so it was not turned on."). Changing the
  password re-seals the copy; erasing the library, or setting or removing the password, turns Hello off. Settings
  search finds it. Unverified on Windows.

- **Colours tab** in the Panel (Settings > Panel "Show Colours tab"): a colour picker (gradient square or hue
  wheel, hue and alpha sliders, typed HEX, RGB, HSL, HSB and CMYK values), Recently used and Saved swatches, a
  row per format that pastes into the target app (`Shift+click` copies), WCAG contrast checks and colour schemes.
  Saved colours are items in a "Colours" list; a list of colours has Copy as CSS variables. **Pick a colour from
  the screen** (Windows) freezes the screen so you can click any pixel; Settings can copy the picked
  colour.

- **Symbols tab** in the Panel: emoji, about 650 kaomoji with classic text emoticons, icons, and a **Characters** kind (punctuation, arrows, maths, currency, super and subscripts, technical, box drawing, shapes, runes, accented Latin letters, Cyrillic, Braille, games, zodiac, music). Search by name, **Recently used**, `Shift`+click to copy, a **Styles** tab that restyles the text you type in 13 Unicode styles (bold, italic, script, fraktur, double-struck, monospace, circled, fullwidth, small caps and more), and a **Show Symbols tab** setting.
- **Long text**: a text over 16 KB (up to 5 MB) opens whole and editable one part at a time (**Previous part** / **Next part**), instead of read-only.
- **Text tools** in the item editor: find and replace (match count, **Match case**, **Replace all**, **Previous match** / **Next match**), UPPER CASE, lower case, Title Case, trim, remove repeated lines, sort lines, **Monospace font**, **Line numbers** and **Undo last change**. On a long text they work on every part.
- **Boards and lists**: an **All boards** view, **Manage boards** and **Manage lists** (rename, recolour, icon, delete with Undo, drag to reorder), a live preview in the editors, and a **Tags** manager with colours.
- **Template help** in the editor: a placeholder list with examples, and the template fill form shows a live preview.
- **Click settings**: choose what a click, double-click and Alt+click do in the Panel, the Main window and Recent rows; double-click a Panel edge to reset its size.
- **Settings**: help tooltips, per-section **Reset** links, a list of backups with delete, and **Backups to keep** beside the list. Backups carry the library id, so two libraries can share a folder.
- A redesigned empty state with one centred set of actions, and an **All** tab in the Panel.

### Changed
- Easier to learn without the manual. Pinned and tag pages that are empty say how to fill them and offer **Show all items**. 
A one-line, dismissable hint shows once the first time boards, marking for a paste stack, groups, Sensitive items, 
placeholders or palettes appear. A button that is off says why, in its tooltip and its name (for example **Back**: "You are at the first item"). 
Help > Troubleshoot keeps a gap between **Open logs folder** and its caption. The launcher retries an out-of-memory build with one job and then names the Windows page-file setting (unverified on Windows).
- The docked Panel's tab looks like the rest of the app: a raised strip with a thin border and rounded inner corners (the window itself is cut to the rounded shape, so no dark box shows behind the corners), and a short grip in the list's colour that grows under the mouse, instead of a full-length block of accent colour.
- Long toasts wrap onto several lines instead of being cut off, and their icon grows with the text size; warnings
  are announced as warnings.
- Settings search leaves no gap where hidden sections were, and the shortcut list wraps long names onto more lines.
- Keys that are alternatives show "or" between them (Up or Down); keys pressed together sit side by side.
- The command palette grows with the text size, so long command names stay whole.
- A selected group header is shown by its fill alone, and a new group opens its name for typing (Enter keeps it).
- A template with any question in it now always opens the fill form, even when every question has a default or
  is a choice; the defaults fill the form in.
- In the fill form, Space ticks a tick box and Enter moves on (or pastes on the last field), like every other
  field.
- The item editor, Help, Settings and the fill form get wider at large text sizes (up to 225%), so buttons, tabs and
  setting rows no longer overlap or clip.
- Tips pictures end on a whole row, and the Main window's Show Panel button has its own icon.
- The Template editor's placeholder list lines its descriptions up in one column, and stacks each name above its description in a narrow window.
- The item editor's buttons move onto two rows when the window is narrow or the text is large, so none is cut off.
- Import notes (a skipped match, a cut title, an unsupported field) are shown in your language.
- The keyboard shortcuts list has an "Unlock window" group, and the guide's keyboard table gained the rows that were missing (Picker Shift+Tab, Main window Ctrl+Shift+P, F2, Ctrl+Space and Space, the group keys, typed triggers).
- Tab and Shift+Tab reach every field in the item editor, Settings and the fill form, including text fields inside scrolling areas, dropdowns and template choices, and the focus ring is no longer cut off.
- A saved `clipboard_clear_secs = 0` (never clear) is now raised to 30 seconds when settings load.
- Settings, Privacy: a switch "Keep copies from unidentified programs" for Recent, off by default.

### Fixed
- The Panel no longer disappears behind the Main window while Main says it is shown: a pinned Panel stays on top of Main, and an unpinned one comes back over Main whenever Main is brought forward. Settings, editors and Help can still cover it (unverified on Windows).
- **Undo and Trash (audit 4).** A section's **Reset** in Settings has an Undo toast and a stale reset no longer
  undoes newer changes. Undo works from any window. Undoing the creation of a Sensitive item goes to the Trash, undoing an import removes only
  what that import added, and a redone import stays an import. The Trash toast counts items, and Restore finds a list
  that moved.
- **Drafts and imports.** A kept draft survives **More options**. An import's own lists are named, so an empty list you made keeps its board.
- **Clipboard history.** Reading Windows clipboard history is bounded to 2 seconds, one helper runs at a time, and the
  earlier clipboard is restored shortly after the target first reads the paste. Unverified on Windows.
- **Tips and messages.** A row tip skips whitespace-only first lines, a template problem names its line, plural minutes
  and the German data-folder notice read correctly, and the ten English-only character groups are named in all six other languages.
- Keyboard and screen readers (blind test 1): the Panel list is a named list that says the current row and shows the focus ring on keyboard moves; Home/End move in it; Tab goes tabs, list, footer; the tab row's arrows reach Symbols and Colours; Escape takes one step per press; Enter on the quick box's More options and Cancel presses them; radio groups and menus report the chosen row; shortcut recorders say their chord and clear with Backspace; Undo/Redo keep their names; shortcut hints (Ctrl+Enter, Ctrl+Tab, Ctrl+,) are read out; a fresh Main window takes its shortcuts at once.
- Screen readers (blind test 1, round 2): a closed Welcome tour, editor, list or board editor, tag or board manager, Settings, Help or Unlock window leaves the accessibility tree (it is dropped and rebuilt on the next open); text fields report single or multi line before they take focus; icons, the quick box, tooltips and the calendar grid no longer add unnamed `unknown` nodes. Closing the Unlock prompt with the title bar's X no longer keeps the typed password. Unverified with Windows Narrator.
- **The command palette scrolls with the wheel and a two-finger touchpad swipe.** Each scroll used to snap back: the
  row it brought under the pointer became the highlight, and the list re-pinned the highlight to its bottom edge. The
  list now moves only when the highlight is out of view. Unverified on a Windows precision touchpad.
- **Tooltips draw above everything in their window.** A tooltip no longer hides behind a later element (the heading
  title, the toolbar) or gets cut off by a narrow container (the collapsed sidebar): each window has one tooltip layer
  drawn last, shifted to stay inside the window. Every tooltip in the app now uses it: it shows at once when moving
  from one control to the next, goes when a menu, dialog or the command palette opens, closes on `Esc` (that press
  does nothing else), and closes when its button is used. Unverified on Windows.
- **Paste as plain text** now also works on the Panel's Recent rows (`Alt+Enter`, `Alt`+click, and the row
  menu) and in the Main window (`Alt+Enter`, `Alt`+click). Unverified: whether `Alt`+click shows the target's
  menu bar on Windows.
- Locking the library, and quitting, now delete the decrypted files a pasted sensitive Files item left in the
  temp folder (a file the target still has open stays until the next start). Unverified on Windows.
- Pasting a Word or Excel selection no longer says the clipboard could not be put back when only a picture
  copy of it (a metafile) was skipped; and when a paste really cannot restore it, a plain toast says so.
  Unverified on Windows.
- Typing in the fill form of a sensitive item now counts as activity, so the master-password idle lock does
  not fire mid-form.
- A screenshot saved from the clipboard is titled in the language shown, not always in English.
- Pasting files into the Panel or Main window reads them in the background, like dropping them, so a big
  file no longer freezes the window.
- Items left in Recent past their days are removed at the next maintenance tick, not only at the next copy.
- Undo of an edit to a formatted item (HTML, RTF) brings small formatting back with the text; if any format of the item is over 64 KiB, none of its formats is restored.
- The "too big" message for one big file names the same size in the editor wherever it was refused.
- Quitting Snipdeck clears a sensitive copy that was still waiting for its timer, if the clipboard still holds it.
- The idle lock closes the fill form of a sensitive template, and says so.
- A paste whose previous clipboard could not be kept whole (a very large image, or a metafile) is reported as not restored, instead of quietly putting back only part of it. Unverified on Windows.
- Pasted files are zeroed before their temporary folder is deleted. Unverified on Windows.
- A backup or export that fails because an attachment is too big for the archive (64 MB a file) names the item in the toast and the log; the editor refuses such an attachment up front.
- A library with more than 1 GB of attachments can be backed up and exported: the total limit of an archive is now 8 GB (a backup is read back under the same limit). Going over it says so, instead of naming whichever item crossed it.
- A draft too big to be read back is no longer kept, and a stale one is zeroed on clear.
- Template errors in the item editor and the Recent labels are translatable.
- Picking a colour from the screen with the Panel docked brings it back open: it no longer tucks away while you
  pick and comes back as a full-height block of the list colour that closed on the next click.
- Dragging the Panel no longer blinks dark: Windows' background fill no longer paints over a frame that was just drawn.
- Quick add in the Panel takes `Ctrl+V` and closes once the item is created.
- Drag to reorder: an item can be dropped into the first slot of a list, and the gaps between rows and tiles
  take a drop.
- **Open data folder** in Settings and Help opens the library folder again.
- The first paste after a start pasted the previous clipboard content. The clipboard write is now confirmed
  before the paste key is sent.
- A window opened by the Panel or Main window no longer stays behind when you close it. A blur-hide of the
  Panel no longer closes windows it opened.
- Deleting a list or board shows one confirmation. Windows open without a white flash and beside the window
  that opened them.
- No see-through window after Alt+Tab or restore. Every window is drawn opaque and redraws in full after it is shown,
  focused, resized or moved to another screen, so dragging no longer flickers and a docked or saved window no
  longer stays partly see-through until clicked.
- "Dock to the nearest edge" never picks the taskbar's edge.
- Screen readers and keyboard (blind test 2, Main window and dialogs): the bulk bar never cuts a label short ("3 sele…", "Move to l…"): short of room the buttons show their icons alone, named by tooltip; after a new tag is made in the Tag popup the keys still reach it, and Esc closes it with the focus back on the Tag (or Move) button. The Welcome tour opens with the focus on Next (Skip is last in the Tab order) and asks the system to make it the active window on first run. A click on a Settings number takes the focus, so digits can be typed, and a screen reader can set the number outright. Settings opens with the focus in the search field, and a keyboard-opened "Help: …" popup is a tooltip in the accessibility tree. A Main window made only for the Panel's list editor, and the template fill form, leave the accessibility tree when closed. Unverified on Windows with Narrator.
- Screen readers (blind test 2, accessibility tree): the Panel list, the Main list and the Symbols grid hand the reader to the current row, named as the row names itself, so the arrows are spoken; the pinned chips are read one by one; the Colours tab opens with the focus in its hex field and its sliders carry their numbers; the tab row names Symbols or Colours when one is open; template help lines and the editor's tag chips no longer read as unnamed or as toggles; combo boxes say they expand. A toggled-on button and the chosen Theme or density option are filled with the accent, and the blue ring is left for keyboard focus; with Windows high contrast on, Theme says "High contrast (from Windows)" and picks no option. Menus and menu items keep their roles: Slint 1.18.1 has no menu role. Unverified on Windows with Narrator.
- Screen readers and keyboard (blind test 2, Welcome): the two picture cards of the Panel step are one radio group like the Yes / No choice on the first step: one Tab stop, the arrow keys move between the cards and choose, and each card says whether it is checked.
- The "Commands (Ctrl+K)" tooltip no longer covers the Filter and Sort buttons under the toolbar: it slides sideways along the toolbar instead (blind test 2).
- Screen readers (blind test 2): a Panel or Main row's description now starts with its kind ("Template", "Code") and ends with its tags ("tags: billing, sql"); the row's name is unchanged.
- **Blind test 4, Panel and Main.** The row you act on becomes the selected one: click a card in a pinned Panel, or edit
  or use a row, and Delete and the arrow keys then work on that row, not on an older one. After **Undo** of a delete the
  restored row is the selected one. In the Trash the first Down marks the first row.
- **Blind test 4, editors and tools.** In an editor **Delete** comes after Cancel and Save in the Tab order. In the Panel's new-item box, Enter on the **Make it a template** button presses it instead of saving the
  item. **Symbols > Styles** keeps the text you typed when you switch tabs and back. A Code item's way out of the Tab
  field (Esc, then Tab) is also given to screen readers. In **Colours**, the value field selects its old text when
  you enter it, so typing replaces it. The Undo and Redo tooltips follow the language you chose.
- **Settings search** also finds the Language setting by its English name, so typing "language" still shows it after you
  switch to another language.
- **The Recent list** scrolls to the row you reach with End and Page Down even if it was not drawn yet. F2 and Delete act
  on the Recent list only while it has the keyboard, so F2 in the group-name field no longer opens the editor.
- **Drop-down lists** (Windows): Tab or Shift+Tab with a list open closes it and moves to the next or previous control,
  like the in-window list does. Esc closes it and the focus stays on the field. Unverified on Windows.
- The library syncs every commit to disk, so a power cut cannot roll back an edit or a Trash purge.
- Polish pass 1 (Panel): three pinned items show as three chips when each keeps a readable width ("+1 more" hid one and took its room); the board name stays whole before the "New" button keeps its label; with Windows high contrast on, the keyboard row among marked rows shows its focus ring; moving the caret in the Styles field no longer rebuilds the style rows; the Styles clear button says "Clear text" and the Settings one "Clear search".

### Security
- No network access. The Support Snipdeck link only opens your browser when you press it.
- Imported archives are size-limited; the launcher checks the download's SHA-256 against the release and a
  pinned list, and starts the app without `cmd.exe`.

Windows behaviour (focus, tray, IME, DPAPI, scaling) was developed on Linux and checked on a real PC only in
part before this release.
- YAML import parsing moved from `serde_yaml_ng` to `serde-saphyr` (deserialize only), so `unsafe-libyaml`
  (RUSTSEC-2024-0449) is no longer in the build.

## Development history before 1.0.0

Internal milestones, kept for reference.

**M3: UI foundation, Panel and app shell**
- `snipdeck-ui`: design tokens generated from `design/tokens/palette.json`, light and dark themes (high
  contrast is read but only partly applied), IBM Plex fonts, Phosphor icons, and a component library (buttons, inputs, tabs, menus, dialogs,
  toasts, item cards, pinned strip, board switcher), with a headless test harness (software renderer, frozen
  clock, golden PNGs, accessibility-tree tests).
- Panel, Picker and template fill-form windows with golden images, behaviour tests and pixel measurements.
- Translation catalogues for en, es, de, fr, pt-BR, ja and zh-Hans, with `scripts/i18n.py extract|check`
  (completeness varies; missing strings show in English).
- `snipdeck-app`: use-case layer (resolve an item, render its template, run the paste pipeline, count the
  use), Panel view-model, toast messages, tolerant settings with atomic debounced saving, a Slint-free
  controller (hotkeys, Target changes, tray events, close to tray), the Slint binding, and the binary with
  single-instance, hotkeys and tray wiring.
- `--demo`, `--screenshot <png>`, `--dark`, `--hidden`, `--data-dir` options, and `run-snipdeck-demo.bat`.
- ADR-0008: OS caption buttons on the main window, own chrome on the Panel, Win32 tray in the platform crate.
- Not done: Picker, quick capture and paste-next are registered but do nothing; no Main window, no Settings
  window, no fill form wiring, no way to add or edit items in the app. Unverified on Windows.

**M2: Windows platform layer (`snipdeck-platform`)**
- Clipboard read/write with delayed rendering and multiple formats, keyboard injection, Target tracking
  with a UI Automation fallback, global hotkeys, paste pipeline with a per-app paste-key table, autostart,
  single instance, DPAPI key provider, non-activating panel style, tray icon, system light / dark /
  high-contrast detection, and fakes for all of them.
- `tools/windows-test/m2-harness` and 19 wizard steps; M3 wizard steps for the app shell.
- Unverified on Windows: all of it.

**M1: foundation (`snipdeck-core`, `snipdeck-store`, `snipdeck-portable`)**
- Cargo workspace, CI (Linux fmt, clippy, tests, docs, `cargo deny`; Windows `cargo check`).
- Core: boards, lists, items, formats, tags; template engine with `{date}`, `{time}`, `{datetime:FORMAT}`,
  `{clipboard}`, `{cursor}`, and prompts `{field:...}` and `{choice:...}`; in-memory fuzzy search.
- Store: SQLite with migrations and a pre-migration backup, FTS5 search, content-addressed blob store, ordering,
  30-day trash, transactions and batches, XChaCha20-Poly1305 encryption of sensitive items with an optional
  Argon2id master password and a `KeyProvider` trait.
- Portable: `.snipdeck` export and import, importers for folders of text files, Ditto and CopyQ JSON, daily
  local backups.

**M0: spikes and design**
- Product specification (`docs/SPEC.md`), ADRs 0001-0007, design language (`DESIGN.md`), OKLCH palette generator.
- Four spikes (non-activating panel and paste, IME and CJK, long text, Mica) with findings; Windows test
  wizard (`run-windows-tests.bat`). First Windows 11 run, 2026-10-17: S1 (focus-safe paste) GO, S2 (IME)
  inconclusive because no IME was installed, S4 (window chrome) partly measured.

**Project**
- README, contributing guide, security policy, code of conduct, issue and pull request templates, and the
  user guide, development guide and troubleshooting pages under `docs/`.
- `scripts/gate.sh` (fast checks, changed-file tests, full suite), `scripts/codemap.py`, `scripts/i18n.py`.

**Earlier, changed**
- The GPL licence is GPL-3.0-only (was AGPL in the first draft).
- Windows paste restores the previous clipboard when the target has asked for the data (delayed rendering)
  instead of after a fixed 300 ms wait.
- Inline text editing is capped at 16 KB and search matches title, tags and the first 64 characters, from
  the S3 measurements.

**Earlier, fixed**
- Findings of the independent reviews of M1 (29 in core and store), the M3 security review, the M3 component review
  and the Win32 tray review are fixed or tracked; see [`docs/reviews/`](docs/reviews/).
- `Cargo.toml` `repository` points at `github.com/Braydenh563/Snipdeck` (the project was renamed from Backpack).

**Earlier, security**
- Importers and the archive reader refuse decoy zip records, oversized values and views in Ditto databases,
  count memory while reading, keep imported sensitive payloads out of the blob folder and scrub them on
  rollback (second M3 security review).

[Unreleased]: https://github.com/Braydenh563/Snipdeck/commits/main
