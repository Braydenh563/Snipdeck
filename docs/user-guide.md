# User guide

How to use Snipdeck 1.0 on Windows. To install it, see the [README](../README.md#install). If
something goes wrong, see [`troubleshooting.md`](troubleshooting.md).

Windows behaviour (paste, hotkeys, the tray icon) was built on Linux and checked on a real Windows PC only in
part. This guide says what the app is built to do; [Known limits](#known-limits) lists what is not covered.

**Contents.** [The idea](#the-idea-in-one-minute) · [Add a snippet](#add-a-snippet) ·
[Paste an item](#paste-an-item) (Panel, Picker) · [Organise](#organise) (Main window, boards, lists) ·
[Recent](#recent) · [Symbols](#symbols) · [Settings](#settings) (including the dock) ·
[Master password](#master-password) · [Import and export](#import-and-export) ·
[Accessibility](#accessibility) · [Keyboard reference](#keyboard-reference) · [Colours](#colours) ·
[Known limits](#known-limits)

## The idea in one minute

- A **board** is a workspace, such as "Work" or "Personal". There is no limit on boards.
- A **list** is a group of items in a board, such as "Email replies". Lists show as tabs in the Panel. A new
  library starts with a board called "Default", a list called "Snippets" and a short **Getting started**
  list. Its four cards show how to paste, copy, try a template and open the menu. Delete the list when you
  no longer need it.
- An **item** is one thing to paste: text, code, a link, a template, an image or a file.
- The **Panel** is the small window on your board. It can dock to a screen edge (see [Settings](#settings)).
  The **Picker** searches every board at your caret. The **Main window** is where you organise everything.
- The **tray icon** keeps Snipdeck running. A left click shows or hides the Panel. A double-click opens the
  Main window. The right-click menu has Open Panel, Open Main window, Pause shortcuts and Quit.
- The **target** is the app you were typing in. When you click an item, Snipdeck pastes into the target. A
  click on an item never takes the focus away from it. When you open the Panel with its hotkey, the tray icon or
  by starting Snipdeck again, it takes the keyboard so you can type to search, and gives it back to the target
  when it closes. Resting the pointer on a docked Panel's edge opens it without taking the keyboard.

## Add a snippet

Press `Ctrl+N` in the Panel, or in the Main window with no list open, or use the **New item** button. With a list open in the Main window, `Ctrl+N` jumps to the quick-add box above its items: type or paste, then press `Enter` to save it at the end of that list (`More options` opens the full editor). You can also choose **New
snippet** in the Panel menu (the three dots). Pick a **Kind**, fill in the fields and press `Ctrl+Enter`, `Ctrl+S` or **Save**. The item
goes into the list you were looking at.

| Kind | What to enter |
|---|---|
| **Text** | The text. The title is optional: the first line is used. |
| **Code** | Code, pasted as plain text. |
| **Link** | The address, such as `https://example.com`. |
| **Template** | Text with placeholders (see below). |
| **Image** | A PNG, JPEG, WebP, GIF or BMP picture. Press **Browse** and choose the file. Snipdeck keeps it as a PNG (of an animated GIF or WebP, the first frame only). Up to 50 megapixels. An animated one that you copy or drop in stays a File item, so that it keeps moving. |
| **File** | Any file. Press **Browse** and choose it. Snipdeck keeps its own copy. |

To change the picture or file of an item you already have, open it in the editor, type a path under **Replace picture** or **Replace file** (or press **Browse**) and save. Leave it empty to keep the file the item has. **Undo** brings the old one back.

The editor shows a banner if it restored changes you had not saved. A text over 16 KB opens in full and you can edit it, one part at a time: **Previous part** and **Next part** move between parts ("Part 2 of 5"). Parts break at line ends. Tags, template chips, Save and the Text tools work on the whole text. A text over 16 KB keeps no draft. The limit is 5 MB.

**Text tools.** The **Text tools** row has find and replace (match count, **Match case**, **Replace all**, **Previous match** and **Next match**), UPPERCASE, lowercase, Title Case, trim, remove repeated lines and sort lines A to Z. A **Monospace font** switch (on for Code items) and **Line numbers** are there too. Each change is one step: **Undo last change** brings the text back until your next keystroke. On a long text the tools work on every part, not only the one on screen, and matches in other parts are found.

**Preview.** Press **Preview** (or `Alt+P`) to see the item as the Panel and the Main list will draw it, with the colour, the
kind and your layout. A template also shows its result with sample values (dates are today's; a field you fill in when you use
the item shows its name or default), and a link shows the address it opens. A sensitive item shows neither its text nor its
address. Nothing is saved and nothing you typed is lost; press **Preview** again to go back to editing. If Save is refused, you
are taken back to the field to fix.

**Save text from the clipboard.** Copy something, then use **Save from clipboard** in an empty Panel. The text
becomes a new item at the top of the current list. Text over 5 MB is refused. The Capture shortcut works
from anywhere: it saves the text you have selected (no need to copy it first), or else the text on the clipboard, and a
toast says "Saved to <list>" with Undo, or "Nothing to capture: select or copy text first". New installs start with `Ctrl+Alt+C`; an
install that had no Capture shortcut keeps none until you set one (or press **Reset** in Settings, **Shortcuts**).

**Formatting.** Pasting into the Panel or the Main window (`Ctrl+V`), **Save from clipboard** and the Capture
shortcut keep the formatting (HTML and RTF) beside the text. Such an item pastes formatted into Word or Outlook and as
plain text into Notepad, and its row shows a **Formatted** mark. In the editor, changing the text removes the
formatting when you save, and the editor says so first; **Remove formatting** drops it and keeps the text.

**Paste as plain text.** `Alt+Enter` or `Alt`+click pastes one item without its formatting. To do this every time for an
item, turn on **Always paste as plain text** under **Pasting** in the editor (it also applies to items imported with
that setting). A copy (`Shift+Enter`, or no target window) keeps the formatting either way.

### Templates

A template is an item whose text has placeholders. Snipdeck fills them in when you use the item. In the
editor, the **Placeholders** list inserts one for you.

**The short way.** You do not have to type a placeholder to have Snipdeck ask for something. In a Text, Code or Template item, select the part of the text that
changes, such as a customer's name, press **Ask each time…** above the text and name the question. The item becomes a
template that asks for it at each use. The blank starts empty, so last time's customer is never sent by mistake; if the words
you selected are the usual answer, tick **Fill in “…” to start with**. When the same words are elsewhere in the text,
one tick puts the answer there as well. **Save** with the question still open adds it first; if it has no name or no words yet, or the selection changed after you named it, the editor stays open and says which. **Undo**, or Ctrl+Z straight after, brings the text and the kind back. (Texts over 16 KB open in parts and do not offer it.)

To turn something you have already written into a blank, select it and choose a placeholder. For `{field:…}`, `{number:…}` and `{multiline:…}` the selected words are replaced and the name is selected, so you can type what the fill form should call it. `{choice:…}` keeps them as the first option, with nothing chosen (it becomes `{choose:…}`), and `{optional:…}` wraps them. Where a placeholder cannot take the words (a paragraph for a one-line blank, or a sum or value of another blank), it goes in after them. `Ctrl+Z` right after takes it back.

| Placeholder | What you get |
|---|---|
| `{date}`, `{time}`, `{datetime}` | Today's date, the time, or both, written the way you choose in Settings > Typing (your computer's regional format until you change it). Add `:FORMAT` for your own, such as `{datetime:%d %B %Y}` |
| `{uuid}` | A new random ID (version 4), different for each `{uuid}` and each use |
| `{clipboard}` | The clipboard text. `{clipboard:2}` is the copy before it, up to `{clipboard:25}` (needs clipboard history). |
| `{selection}` | The text you had selected in the app you paste into (not in a terminal or console, where it is empty) |
| `{cursor}` | Nothing. It marks where the text cursor ends up after pasting. |
| `{key:tab}`, `{key:enter}` | Presses Tab or Enter at that point, to fill a form: the text before it is pasted, the key is pressed, then the text after it. A copy keeps the text whole and presses nothing. |
| `{field:Name}` or `{field:Name\|default}` | Asks you for a value each time. `{field:Name\|}` may be left empty. |
| `{choice:Name\|a\|b}` | Asks you to pick one of the options. Put `*` before the option to start on, such as `{choice:Size\|S\|*M\|L}`; an empty option (`{choice:Size\|\|S\|M}`) is "(none)". |
| `{choose:Name\|a\|b}` | The same, with nothing chosen: you pick one before it is sent. With an empty option (`{choose:Title\|\|Dr}`) you may send it with nothing picked. |
| `{multiline:Name}` or `{multiline:Name\|default}` | Asks for text over several lines |
| `{number:Name}` or `{number:Name\|default}` | Asks for a number, read the way your PC writes numbers: `1,000` is a thousand on an English PC and `1,5` is one and a half. A number that could be read two ways is refused |
| `{calc:Qty*Price\|2}` | A sum with `+ - * /` and parentheses over your `{number}` prompts, rounded to 2 decimals (the part after the bar is optional). A half is rounded up as on an invoice: 0.125 becomes 0.13, and -0.125 becomes -0.13. Only the result is rounded, not the steps before it |
| `{pickdate:Name}` or `{pickdate:Name\|FORMAT}` | Asks for a date, typed in your computer's order (the box shows it, such as `DD.MM.YYYY`; `YYYY-MM-DD` always works) or picked in a month grid: press the calendar button, then use the arrow keys, `PageUp` / `PageDown` for the month, `Enter` to pick and `Esc` to close. Left empty it is today. |
| `{optional:Name}...{/optional}` | A tick box. The text inside is inserted only when it is ticked, and fields inside are off while it is not. Sections do not nest. |
| `{value:Name\|upper}` | An answer again, shaped by a transform |
| `{snippet:Title}` | The text of another item, found by its title (or trigger); a template item brings its own placeholders. Nesting stops at 4 levels; an item that contains itself, or a Sensitive item, is refused. |

A placeholder can shape its text by a transform after a bar, such as `{clipboard\|upper}`: plain, upper, lower, title, trim, slug,
sentence, camel, snake, urlencode, firstword, lastword. The same choices are in **Paste as...**.

`{date}`, `{time}` and `{datetime}` can move in time: add an offset such as `{date+3d}`,
`{date-1w:%Y-%m-%d}`, `{time+90min}` or `{datetime+1mo:%d %B %Y %H:%M}`. The units are `d` (days), `w` (weeks),
`mo` (months), `y` (years), `h` (hours) and `min` (minutes); you can chain up to 16 offsets, as in `{date+1mo-1d}`. A month
that is too short gives its last day (`{date+1mo}` on 31 January is 28 or 29 February). In a format, `%-d` drops the
zero (7, not 07), `%_d` pads with a space, `%V` is the ISO week, `%q` the quarter and `%Z` the time zone name; a wrong
specifier is an error that lists the right ones. Month and weekday names follow the language of Snipdeck.

`{date}` and `{time}` use your computer's time zone. A template can ask for up to 64 different answers. The editor lists the limits under the placeholder chips.
To write a literal brace in the text, type `{{` or `}}`. Inside a placeholder, put a backslash before a bar or brace that is
part of a name, default or option: `{field:Test\|a \| b}` (the default is `a | b`). Any other braces are an error, and the editor says
how to fix it when you save. Names are compared without regard to case: `{field:Name}` and `{field:name}` are one prompt.

In the Fill in template window, each `{uuid}` shows as "(new ID)" in the preview: the real ID is made when you insert. A blank left empty shows there as `‹name›`, also one whose suggested answer you deleted; it is never pasted like that. If you delete a suggested answer, Snipdeck marks the box first; press `Ctrl+Enter` again to use it empty.

You do not have to write a template by hand: **Make a template from these…** (see [Organise](#organise)) works one out
from a few texts you already have.

When you use a template with `{field}`, `{choice}`, `{multiline}`, `{number}`, `{pickdate}` or `{optional}`, a **Fill in template** window
opens. Fill the fields, check the preview and press `Ctrl+Enter` to insert. `Esc` cancels. In a multi-line box `Enter`
adds a line; `Ctrl+Enter` still inserts. A date that is not a real day (such as 2026-02-30) is marked on its box and
nothing is inserted until you fix it or clear it. `Enter` moves to the next box, and on the last box it inserts.
The tick box is switched with `Space`. The form opens for any template that asks something, even when every
question has a default: the defaults are already filled in.

**Use last answers.** Two templates often ask the same thing: the customer's name in the greeting, and again in the
follow-up. When a question with the same name was answered before, in this or another template, the form offers
**Use last answers** at the top and shows what it would fill in (point at the button to see all of it). What it offers always comes from one form, never
pieced together from several. Nothing is filled in until you press it, and it leaves alone what
you have typed. If you go to another app to look something up and the form closes, what you had typed is offered when
you open it again. The answers are kept in memory only: they are gone when Snipdeck closes or the library locks, and
answers to a sensitive template are never kept.

### Sensitive items

Turn on **Sensitive item** under **Privacy** in the editor. Only text, code, link and template items can be
sensitive. A sensitive item:

- Shows as a lock with a hidden preview in lists. In the Main window, hold `Space` on the row (in the Panel too) to reveal it.
- Is put on the clipboard marked private, so Windows clipboard history and cloud clipboard skip it. If you only
  copied it, Snipdeck clears it from the clipboard after 30 seconds, if nothing else has been copied since.
  Change the time, or turn this off, under **Privacy** in Settings.
- Is masked in the fill form.
- Is also encrypted on disk, with a key protected by Windows. You can add a master
  password (see [Master password](#master-password)). The title, tags and search text are not
  encrypted. See [`crypto.md`](crypto.md).

## Paste an item

| Do this | Result |
|---|---|
| Click an item in the Panel | Pastes it into the target |
| `Shift`+click, or `Shift+Enter` | Copies only, and does not paste |
| `Alt`+click, or `Alt+Enter` | Pastes as plain text: the formatting is left out for this one paste (Panel, Picker, Main window, and the Panel's Recent rows) |
| `Enter` on the selected row | Same as a click |
| Press `Alt+1` to `Alt+9` | Uses the row with that number (digits without `Alt` are search text) |
| Click a pinned chip | Uses that item |
| Picker: type, then `Enter` | Pastes the first match |
| Main window: click a row | Selects it (`Ctrl`+click and `Shift`+click extend the selection) |
| Main window: double-click, `Enter`, or the row's **Use** button | Uses the selected item |

After a paste, Snipdeck puts your earlier clipboard back. If it cannot paste into the target (a password
box, a program running as administrator, a program in your "never paste into" list), it copies instead and
a message tells you why. The Panel footer always says where a click will go: "Pastes into Outlook" or
"Copies to clipboard". A "Copied" or "Pasted" message confirms every use, in the Panel and in the Main window.

### The Picker

Press your Picker chord (default for new installs `Ctrl+Shift+Space`). A small search window opens at your caret. Type to filter. It searches the way every
search box does (see [Searching](#searching)). It opens one line below your caret, so it covers neither the
line you are typing nor the next one. **Settings, Panel, Picker position** moves it above, to the right or to the left of the caret;
it switches to the opposite side when there is no room. Where an app shows no caret it opens at the mouse.

With nothing typed, the Picker lists what you last used **in the program you are typing in** first, then
everything else, used last first. So the reply you use in your mail program is at the top there, and the command
you use in your terminal at the top there. Snipdeck remembers program file names and which items you used there,
never their text, only on this computer. Switch it off
under **Settings, Panel, Picker: what you last used in each program comes first**; that forgets them too.

- `Up`, `Down`, `PageUp`, `PageDown` move. `Enter` pastes. `Shift+Enter` copies. `Alt+Enter` pastes as plain text.
- `Tab` and `Shift+Tab` change where it searches: **All**, **This board** or **Pinned**.
- `Alt+1` to `Alt+9` use that row, whatever the box holds. Digits without `Alt` are typed into the search.
- `Ctrl+E` edits the selected item. `Esc` closes the Picker.

### Searching

The Panel, the Picker and the Main window search the same way, so a search finds the same items in each.
Every word you type must match somewhere: in the title, a tag, the list name, the trigger or the content.
`invoice work` finds an item titled "Invoice" that is tagged "work". Case, accents and full-width letters
do not matter: `resume` finds "Résumé". A word can be part of a longer word (`ature` finds "Signature"), and
in Japanese, Chinese, Korean or Thai text one character is enough. The best matches come first: an exact
trigger or title before a word found deep in the content, and among equals the items you use most.

| Type | To find |
|---|---|
| `"kind regards"` | the words together, in that order |
| `-draft` | items without "draft" (also `-tag:old`, `-is:pinned`) |
| `tag:billing` | items with a tag that starts with "billing" |
| `list:"Email replies"` | items in that list (quotes for a name with spaces) |
| `kind:link` | one kind: `text`, `template`, `code`, `link`, `image` or `file` |
| `is:pinned` | pinned items |

In a very long text only the first 256 KiB (about a quarter of a million characters in English) is
searched. A word further on is not found, and `-word` does not leave out an item that has it only there.
The text itself is stored and pasted whole. A text saved before this limit came in is still searched
to its end until you save it again, unless an upgrade from a much older version or a rebuild from a
backup indexes it again.

Only the first 32 words (256 characters) of a search count. The matched part of each row is highlighted;
when only a tag matched, the row shows that tag.

### Paste next

Paste next (default for new installs `Ctrl+Shift+U`; yours may differ, see Help > Keyboard shortcuts or Settings > Shortcuts) pastes the next item of the pinned strip (or, with nothing pinned, of the list you are looking
at), one per press. After the last one, a message says so and the next press starts again.

### Paste stack

A paste stack is a queue you choose yourself.

1. In the Panel, open an item's menu and choose **Add to paste stack**. Do this for each item, in the order
   you want them pasted; with several rows selected it adds them all, in the order of the list. A strip shows how many are marked. Choose **Remove from paste stack** to take one out.
2. Switch to the app you want to paste into and press your Paste next chord (`Ctrl+Shift+U` on a new install) once for each item, or press the
   strip's **Paste next** button. The strip shows "2 of 5 · next: Title" and, on its second line, the chord to
   press (yours, if you changed it in Settings; with none set, or one another app already uses, the line
   offers to open Settings). The first mark of a session also says so in a message.

The strip's second row has **Back** (the next press pastes the item you pasted last once more) and **Restart**
(start again from the first item, and mark more items), both off at the first item. In **Settings > Shortcuts**
you can give them shortcuts too (**Paste previous** and **Paste from the first**); they have none until you do.

`Esc` in the Panel, the **End stack** button, or pasting the last item ends the stack. **Clear** (before
anything is pasted) drops the marks.

## Organise

Use the Main window. The sidebar lists **All items**, **Pinned**, your lists, your tags and the **Trash**. The
toolbar searches (`Ctrl+F` or `/`) and switches between the compact, comfortable and tile views. The button at
the right of the sidebar header (or `Ctrl+B`) folds the sidebar to a narrow rail and opens it again.

- **Boards.** Open the board name at the top of the sidebar or the Panel. The menu lists your boards. In the
  Panel it has **New board**, **Rename board** and **Delete board** for the board you are on, so you can manage
  boards without opening the Main window. The Main window can also move a board up or down. Your first board is the default
  board (Manage boards writes "(default)" after its name) and cannot be deleted; make other boards to group things. Deleting another board moves it, its lists and
  its items to the Trash, and **Undo** or **Restore** brings them all back. In the Trash a board and a list have
  their own icon and a note, so they do not look like snippets.
- **Lists.** Add a list with **Add list** in the sidebar, or the **+** tab in the Panel. **Edit list** sets the name, a colour (see *Colour labels and list icons*), an icon and the sort (see *Sort and filter* below). Move a list with `Alt+Up` or `Alt+Down` while it is selected in the sidebar.
- **Sort and filter.** The toolbar of the Main window has **Sort by** and **Filter** buttons. Sort by is one menu for
  every view (a list, All items, Pinned and a tag): Manual, Name, Created, Modified, Most used or Recently used,
  and **Reverse order**. Each view keeps its own choice; items never used come last. Filter combines kind (Text,
  Template, Code, Link, Image, File), **Has a trigger**, **Sensitive**, **Untagged** and **Tags…** (several tags,
  matching any of them, or every one with **Items need every chosen tag**). The choices show as chips under the
  toolbar; a chip's button removes it and **Clear filter** removes all. The colour label chips work with them.
- **Order of items.** Select a row and press `Alt+Up` or `Alt+Down`, in the Main window or the Panel, or choose **Move up** / **Move down** in the snippet's menu.
- **Groups.** A list sorted by hand (Manual) can hold named groups of items, in the Panel and in the Main window.
  - **Make one.** Select two or more rows and press `Ctrl+G`, or choose **Group…** from the item menu (the row
    at the cursor when nothing is selected). The rows gather under a header and its name opens for typing: type a
    name and press `Enter` (the default is "Group"). In a list that sorts itself, **Group…** offers to switch to
    Manual first.
  - **Read the header.** It shows the name, how many items the group holds and an arrow. A screen reader reads it
    as "group, 3 items" and says whether it is expanded or collapsed.
  - **Fold or unfold a group.** Click the header, or press `Left` to fold and `Right` to unfold. `Enter` toggles it
    (in the Panel `Space` does too). A folded group hides its items and stays folded.
  - **Rename.** Press `F2` on the header, press `Ctrl+G` on it with nothing selected, or choose **Rename group**.
  - **Colour (Main window).** Choose **Group colour…** from the header's menu and pick a colour, or none.
    The colour shows as a dot before the name and is read out with it; `Ctrl+Z` takes it back.
  - **Ungroup or delete.** **Ungroup** dissolves the group and keeps its items. **Delete group** (or `Delete`
    on the header) moves the group and its items to the Trash, and `Ctrl+Z` brings them all back in one step. It
    deletes at once, with an Undo button in the toast, and does not ask first.
  - **Drag onto a group.** Drop a card, or several marked ones, on the lower half of a header to put them first in that
    group, or on the upper half to put them above the group. On the first card of a group, the upper half puts them
    before it and the lower half after it, in the group both times. A line shows where they land.
  - **Move to another list.** **Move group to list…** in the header's menu takes the header and all its items.
  - **Other sorts.** Under any sort except Manual the headers stay and the items sort inside each group.
  - **Groups inside groups (Main window).** Select rows that are all in one group and press `Ctrl+G` to make a
    group inside it, or choose **Nest under…** from a header's menu (or **Nest under…** in the command
    palette, `Ctrl+K`) and pick the group it goes under; pick **Top level** to take it out again. A group can
    sit three levels deep. Inner headers are indented, folding a group folds the groups inside it, and
    **Ungroup** moves what was inside up to the group above. **Delete group** on a group with groups inside deletes
    the whole branch at once (Undo brings it back), **Move group to list…** takes them all, and each step is one `Ctrl+Z`. The Panel
    shows inner groups without the indent.
  - **Move.** Drag a header to move the whole group, or press `Alt+Up` or `Alt+Down` on it. Dropping an item on a
    header adds it to that group.
  - **Search.** Searching lists every match, even inside a folded group, under the group's header in the Panel;
    the Main window shows a flat list of matches with no headers.
  - **Layout.** A list that holds groups is drawn as rows, so a header spans the width; the Tile view button
    rests (greyed out) until the list has no groups. `Alt+1` to `Alt+9` count items only, never headers.
  - **Main window.** The command palette (`Ctrl+K`) has the same actions, and the header's menu has Rename group,
    Ungroup and Delete group.
  - **Undo.** `Ctrl+Z` takes back a grouping, a rename, an ungroup, a delete and a drag of a header or of an
    item onto one.
- **Move.** Choose **Move to list…** from the item menu to move one or more selected items.
- **Paste as…** Choose **Paste as…** from the item menu (text items, one at a time) to paste the text changed: **Plain
  text**, **UPPERCASE**, **lowercase**, **Title Case**, **Trimmed** (no space at the ends) or **slug-like-this** (`my-title`).
  A template is filled in first. The result is always plain text, with the cursor at the end.
- **Duplicate.** Choose **Duplicate** from the item menu in the Main window to make a copy of the item right
  after it.
- **Make a template from these…** Select two or more text items that are versions of one text, such as the last
  few replies you sent about an order, right-click and choose **Make a template from these…**. Snipdeck keeps
  the words they share and turns what differs into blanks: a name, an order number, a date to pick, a choice, or a
  tick box for a line only some of them have. The template opens in the editor with a title from the words they share. Above the text is a
  list of its questions, each with what your items have there. Type a name you will recognise for each one (the
  template changes as you type; Enter goes to the next one), check the text and save. A question Snipdeck cannot name is called **Blank 1**,
  **Blank 2** and so on. Spaces and empty lines follow the first item. The items you selected stay as they are. Items that are too different, or that hold no plain
  text (pictures, files, templates), are refused with the reason.
- **Export a list as text.** Right-click a list in the sidebar and choose **Export as text**. Snipdeck writes
  a `.txt` file in your Documents folder, such as `Code-20261019.txt`, and a message gives its name. The file
  starts with the list name. Each item follows, with its title when it has one, and a line of dashes between
  items. Images, files and sensitive items are left out, because the file is plain text.
- **Tags.** Choose **Tags…** to tick the tags of the selected items. Delete a tag from the sidebar; its items
  stay. New tags are made in the item editor. In **Manage tags** each tag has a colour button (any colour,
  shown as a dot in the sidebar and here). Renaming a tag to a name that exists offers **Merge**:
  every item gets the other tag and the renamed one is deleted; `Ctrl+Z` undoes it.
  **Nest tags.** The arrow button on a tag in **Manage tags** opens "Nest tag under": pick another tag (or the
  top level) and the tag, with the tags already under it, moves there. The sidebar shows nested tags indented
  under their parent. A tag stands for the tags under it: opening **work** or filtering by it lists the items
  tagged `work/invoices` too, and `tag:work` in the search box finds them while `tag:work/inv` follows the path.
  A tag cannot go under itself or under one of its own nested tags. Deleting a tag moves the tags under it up
  one level; merging one into another moves them under the other; `Ctrl+Z` undoes either.
- **Pin.** Press `Ctrl+P` on a row, or choose **Pin** from its menu. Pinned items show in a strip under the
  Panel's tabs, and under **Pinned** in the sidebar.
- **Rename.** The item's title is in the editor (`Ctrl+E` or `F2`). Lists and boards have their own rename
  entries.
- **Select many.** `Ctrl`+click or `Ctrl+Space` adds a row, `Shift`+click or `Shift+Arrow` extends, and
  `Ctrl+A` selects all. `Esc` clears the selection.
- **Open the item menu** with a right-click, the `Menu` key or `Shift+F10`. Or point at a row or card, or
  focus it, and press the **More** (⋯) button that appears. It opens the same menu, for a mouse or touch
  screen. In the Main window the menu offers Use or Paste, Copy, Paste as…, Edit, Duplicate, Pin or Unpin, Move to list,
  Tags and Move to Trash, and Make a template from these… with several items selected. In the Panel it offers Use, Copy, Paste as…, Edit, Pin or Unpin, Add to paste stack and Move
  to Trash. With several rows selected, Copy, Pin, Add to paste stack and Move to Trash act on all of them.
- **Edit or delete a list in the Panel.** Right-click its tab, or press `Menu`, `Shift+F10` or `F2` on it.
  Double-click a tab to edit it.

### Colour labels and list icons

- **Any colour.** Lists, boards, groups, tags and items take any colour. The swatches are the quick picks: nine
  named colours, then up to eight custom colours you already use. **More colours…** opens a small picker (square,
  hue slider, hex field, preview); **Enter** is OK, **Esc** is Cancel. A thin mark is made a little lighter or
  darker where needed, so that it can always be seen.
- **Colour label.** In the item editor, choose a colour under *Colour label* (or *No label*).
  The card gets a thin bar on its left edge, and screen readers hear the colour's name. In the Main window a
  row of chips above the items filters the view by label: choose a chip to show only those items, choose it
  again or *Clear filter* to show everything.
- **List icon.** In the list editor, pick an icon under *Icon* (or *No icon*). It shows beside the list's name
  on its tab and in the sidebar, tinted in the list's colour. Use the arrow keys to move through the icons.

### Trash and undo

The search box also searches the Trash by title and preview, with the same marks as everywhere else.

Deleting an item, list or board moves it to the **Trash**. A message with an **Undo** button stays for about
5 seconds, and longer while the pointer is on it. `Ctrl+Z` does the same as the button. In a search box
`Ctrl+Z` undoes your typing instead. Later, open **Trash** to restore items (`Enter` or **Restore**) or delete them for good. Deleted
things are removed from the Trash after 30 days, and **Empty Trash** removes them at once. A board comes back
like anything else.

- **A list deleted without its items.** **Undo** brings its groups back. Restoring the list from the Trash later brings
  its items back without the groups.
- **Restoring an item from a deleted board or list** brings that board or list back too, and the message names it.
  **Undo** puts everything back into the Trash.
- **Delete for good on a board or list** removes it with every list and item inside it, and the confirmation says how
  many. It cannot be undone.
- **A trigger code** an item had when it was deleted can be given to another item meanwhile. Undoing the delete then
  brings the item back without that code.

## Commands and shortcuts

- **Commands.** Press `Ctrl+K` (or `Ctrl+Shift+P`) in the Main window or the Panel, or choose **Commands…** in
  the Panel menu. Type a few letters, such as "new" or "hotkeys", and press `Enter`. The palette lists the
  actions of the app, so you never need to remember where one lives.
- **Keyboard shortcuts.** Press `Ctrl+/` to see every shortcut. It is also a tab in the Help window.
  Menus and tooltips show the shortcut beside an action.

## Recent

The Recent inbox keeps the text you copy in other programs, so you can find it again. The first time you open the Panel, Snipdeck **asks whether to keep a Recent list**; nothing is kept until you say Yes (a new install, or an upgrade where you never answered). Passwords from password managers and Sensitive items are never kept.

- **Turn it off (or on).** Settings ▸ **Recent** ▸ **Keep a Recent inbox of what you copy**, or the **Clipboard
  history** step of the welcome tour. Nothing is collected while it is off.
- **Where it shows.** A **Recent** entry in the Main window's sidebar (or `Ctrl+Shift+R`, or "Go to Recent" in the commands), and a clock tab in the Panel. The newest
  copy is first, with the program it came from. Click a row to copy it. The menu (right-click, `Menu` or
  `Shift+F10`) has **Copy**, **Save to…** (put it in a list as a normal item) and **Remove from Recent**.
- **How much it keeps.** The last 200 copies, for 7 days at most. Older ones are removed. A copy of the same
  text moves to the top instead of making a second row. Text only, up to 64 KB per copy.
- **What it never keeps.** Sensitive items, text copied by Snipdeck itself, copies from password managers
  (programs that ask Windows to keep a copy out of clipboard history or cloud clipboard), anything copied in a
  browser's private window or on its saved-passwords page (Chrome, Edge, Brave, Vivaldi, Opera), and copies from
  programs on your own exclude list. A password copied with `Ctrl+C` from an ordinary web page is not marked by
  the browser, so it is kept like any other text: remove it from Recent, or exclude the program. Add a program under **Never keep copies from these programs** by its file name, for example
  `keepass.exe`.
- **Pause and clear.** The tray menu has **Pause history** while the inbox is on. **Clear recent history** in
  Settings, or at the top of the Recent view, removes everything now. You confirm with **Clear history**.
- **Separate from Windows clipboard history (`Win+V`).** Recent is Snipdeck's own list. Removing one entry in
  `Win+V`, or **Clear all** there, does not remove anything from Recent, and removing from Recent does not
  touch `Win+V`: Windows does not tell other programs which entry you deleted. Use **Remove from Recent** or
  **Clear recent history** here.
- **Encrypted.** Copies are encrypted on disk with the same key as Sensitive items (Windows protects the key
  for your account). Without a master password the inbox works as usual; with one, the library locked means
  the inbox shows **Recent copies are locked** and collects nothing until you unlock.

## Symbols

The Panel's **Symbols** tab (the smiley next to Recent) holds emoji, kaomoji, icons, characters and fancy text. Type in **Search emoji,
kaomoji, icons, characters** or pick **Emoji**, **Kaomoji**, **Icons** or **Characters** and a group. Characters has punctuation, arrows,
maths, currency, letters and numbers, super and subscripts, technical and box-drawing signs, shapes, runes, accented
Latin letters, Cyrillic, Braille, games (chess, cards, dice), zodiac and music. Kaomoji has about 650 faces and the classic text
emoticons. **Styles** turns your words into fancy text: type a word or line in the box (it says **Type text to restyle**) and the tab shows it in 13 styles and five formats, such as bold, italic, script, fraktur, double-struck, monospace, circled, fullwidth and small caps. Click a style to rewrite the selected part of the text (or all of it); **Copy all** and **Paste all** use the whole text. These are Unicode characters, not formatting, so they paste into any app, but a screen reader or a search may not read them as normal letters, and Word or OneNote do not see them as bold or italic. A text that is already in bold, italic, script, fraktur, double-struck, sans-serif or monospace is turned back into plain letters first, so every row shows the same words; circled, fullwidth and small caps are ordinary characters too, so use the **Plain** row on them before choosing another style, and your own characters (such as `２０２４年`, `①`, `ℝ`) are never rewritten. The rows that start with **Format:** (bold, italic, bold italic, underline, strike) are real formatting: click pastes the selected part (or all of the text) with that format and without a font, so Word, OneNote and Outlook keep the font they are in; `Shift`+click copies it. A plain-text app such as Notepad cannot hold formatting, so it gets look-alike Unicode letters instead (bold and italic letters, or a line drawn through or under each letter). **Reset** takes every style off the selected part (or off all of the text), and **Undo** brings it back. Click a symbol to paste it into the app you were typing in, the same as an item; `Shift`+click copies it instead. **Recently used** keeps the ones you use. To hide
the tab and its `Ctrl+K` command, turn off **Show Symbols tab** in Settings.

## Help and the welcome tour

Press `F1` or open **Help** in the Main window to see the Help window. **Troubleshoot** is a checklist that finds
common problems, and **About** shows the version. A row that finds a problem has a button that fixes it or
shows you where:

- **Back up now** makes a backup at once (for a missing or old backup).
- **Open Settings** opens Settings at the page that holds the setting (for example a hotkey Windows refused).
- **Open logs folder** opens the folder with the crash reports.
- **Rebuild from backup…** appears when the database is damaged. After you confirm, Snipdeck sets the old file
  aside (it is kept, not deleted) and recovers the items it can read into a new one. Check your items
  afterwards.
- **Open data folder** opens `%LOCALAPPDATA%\Snipdeck` in Explorer.

The welcome tour runs on the first start. To see it again,
use **Show the welcome tour again** in Help or the link in About.

When the Panel hides for the first time, a message tells you Snipdeck is still running and how to bring it
back.

### One-time hints

The first time a feature's surface appears, a one-line hint shows above the list, with a close button: boards
and tags, marking items for the paste stack, groups, Sensitive items, template placeholders and colour palettes. Each shows
once, never two at a time, and not while the welcome tour is open. Snipdeck remembers which you have seen.

### Tips

The **Tips** tab of the Help window has eleven short cards on what Snipdeck can do. Each has a title, two lines, a
picture and a **Try it** button that runs the action for you (for example, showing the Panel). Open it from the
tray icon's menu (**Tips**), from Help, from the last page of the welcome tour, or from the **More tips** card in
the **Getting started** list. Snipdeck never shows a badge or a reminder about tips; they wait until you look.
Press `Tab` to move from card to card.

## Settings

Open Settings from the Panel menu or the Main window. Changes apply at once and are saved.

- **Shortcuts.** The four hotkeys. Click a field and press the new combination. The clear button turns one
  off. Snipdeck refuses a combination another action uses, or one that Windows or another program owns, and
  says which.
- **Appearance.** **Theme** is Windows, Light or Dark. **Language** offers English, Español, Deutsch,
  Français, Português (Brasil), 日本語 and 简体中文, and takes effect the next time Snipdeck starts.
  **Accent colour** is Blue (the default), Teal, Green, Amber, Rose, Violet or Windows accent, which follows your
  Windows colour and is adjusted so text stays readable. **Text size** is Windows (the default, it follows
  Settings > Accessibility > Text size in Windows) or a fixed 100, 125, 150, 175, 200 or 225 %. **Reduce motion** turns off
  sliding and fading. It is also off when Windows has **Animation effects** off. **Panel width** is 284 to 480
  pixels. You can also drag the Panel's edges.
- **Panel layout.** **Layout** is List, Cards (two per row) or Compact. **Search field** is Appears when you type
  or Always shown. **Lists** are Tabs or a Menu in the board picker. **Quick-use numbers** numbers the first nine
  rows for `Alt+1` to `Alt+9`. **Show Symbols tab** shows or hides the Symbols tab and its `Ctrl+K` command.
- **Opening the Panel.** **Tray icon click opens** the Panel or the Main window. **Panel opens** where you left it,
  at the mouse or at the text cursor. **After a paste or copy** hides the Panel or keeps it open.
  **Hide the Panel when I click away** hides an unpinned Panel when you switch to another app (on by
  default). The Panel stays, also after a paste, when it is the last window and nothing in the tray could bring it back. **Show the Panel in the taskbar and Alt+Tab** gives the Panel a taskbar button and an Alt+Tab entry
  while it is on screen (off by default); a paste from a Panel reached with Alt+Tab still goes to the app you
  were in before. **Keep Panel visible during screenshots** leaves it on screen for Take screenshot.
  **Picker position** is the side of your text cursor the Picker opens on. **Start with Windows** starts Snipdeck
  hidden in the tray when you sign in, and **When Windows starts** can open the Panel as well. **Keep running in
  the tray when the window closes** is on by default. Turn it off and closing the last of the Panel and the Main window quits
  Snipdeck.
- **Docking** is also in Opening the Panel. **Dock to** puts the Panel at the Left edge, Right edge, Top edge or
  Bottom edge of the monitor it is on, or leaves it Floating. The edge the taskbar is on is never used. You can
  also drag the Panel by the strip across its top: it floats wherever you drop it, and docks only when you push
  the pointer itself against a screen edge and hold it there for a moment. A frame and "Release to dock" show
  that it will; pull back and it floats again. Dragging a docked Panel slides it along its edge, and pulling it
  away from the edge floats it at the size it had floating. The Panel's menu names the edge it would dock to
  ("Dock to the right edge"). **Open a docked panel by** is Off, Hover, Click or Hover and click (the default).
  With Off a docked Panel does not tuck: it shows and hides like a floating one. The other choices tuck it into a thin tab at its edge, and the Panel shortcut
  opens it too. **Hover delay** (0 to 2000 ms, default 150) is how long the pointer rests on the tab. **Leave
  delay** (0 to 5000 ms, default 400) is how long it stays off the Panel before it tucks. While a full-screen
  app covers the monitor the Panel is on, the tab stays out of its way; the Panel shortcut still opens the Panel. Started hidden, a
  docked Panel that tucks is there as its tab.
- **Typing.** **Expand triggers as I type** and **Suggest snippets as I type**, both off by default. See
  [Triggers and typing](#triggers-and-typing-windows).
- **Privacy.** **Keep a Recent inbox of what you copy** and the programs it never keeps copies from. **Clear the
  clipboard after copying a sensitive item** sets the seconds (30 by default, `0`
  never clears it). **Clear recent emoji and colours…** forgets the recently used emoji and colours you have
  picked (it asks first). **Master password** sets, changes or removes the password. With a password set,
  **Unlock with Windows Hello** appears under it (see [Windows Hello](#windows-hello-windows)). Below them is a
  short summary of what is stored and where.
- **Programs.** One row per program, by file name, such as `windowsterminal.exe`, with the key Snipdeck presses to
  paste there: **Ctrl+V**, **Ctrl+Shift+V**, **Shift+Insert**, or **Never paste** (Snipdeck copies instead).
  Programs not listed get Ctrl+V. The list starts with the terminals known to need another key (PuTTY, mintty,
  KiTTY, Alacritty, WezTerm, Windows Terminal); type a file name and press **Add** to add a program, and the cross removes it.
- **Pasting into a terminal.** In Command Prompt, PowerShell, Windows Terminal and the programs set above to
  Ctrl+Shift+V or Shift+Insert, the line breaks at the very end of the text are left off, so the last line waits
  for you to press Enter. Line breaks inside the text stay: a command of several lines can still run line by line.
  To run a command on purpose, end a template with `{key:enter}`. **Copy** keeps the text as saved.
- **Backups and your data.** Snipdeck keeps one backup file a day and brings today's up to date when your library changed (every six
  hours; about half an hour after the first one in a new library). It keeps the newest ones: set **Daily backups to keep** from
  1 to 60 (default 7). The buttons and arrow keys step by one; a number you type takes effect when you press Enter,
  leave the field, press **Back up now** or close Settings, and Esc drops it; a number under the lowest one is not taken. The same holds for
  **Days in the Trash** and the two Recent limits. Older daily copies are removed as soon as the number is set. The line above the list says when the last backup was made. **Restore** adds back what is
  missing and never removes anything. **Back up now** makes one on demand. **Open data folder** and **Open backups
  folder** open them. **Export library** asks for a folder and saves one `.snipdeck` file there, named like
  `Snipdeck-library-20261018.snipdeck`. **Erase library** deletes every board, list, item and backup after
  you type `DELETE`. Your settings stay. Tick **Also forget the encryption key** only if you do not
  need encrypted items in old exports.
- **Support.** **Support Snipdeck** opens a donation page in your browser. It is optional
  and unlocks nothing; Snipdeck handles no payment data. The same link is in Help ▸ About and the command
  palette. See [Free, with an optional coffee](#free-with-an-optional-coffee).

The page lists its groups in this order: Shortcuts, Appearance, Panel layout, Opening the Panel, Privacy,
Programs, Typing, Backups and your data, Support. Press `F1` or choose **Help** at the bottom of the page to open this guide.

## Triggers and typing (Windows)

A **trigger** is a short code you give an item, such as `;sig`. It is 1 to 32 characters with no spaces, and
no two items share one. Set it in the item editor, in the **Trigger** box. A Sensitive item shows "Sensitive items can't be typed in, so they have no trigger." there instead. Items
imported from Espanso or similar tools keep their abbreviations as triggers.

Two options under **Typing** in Settings use triggers while you type in other programs. Both are off by
default, and both work only on Windows (not yet tested on a real PC). On other systems Settings says "Typing triggers work on Windows only."

- **Expand triggers as I type.** When you type a trigger in another program, Snipdeck deletes it and
  pastes the item. A trigger must begin after a space or punctuation (or at the start of a line) and fires on
  its last character: no extra key is needed. If the item has fill-in fields, the form opens first.
- **Suggest snippets as I type.** After you type the first two characters of a trigger, a small hint at the
  text cursor shows the item's title and "Tab to insert". Press `Tab` to insert it. Snipdeck takes `Tab` only while the hint shows; any other key carries on as
  usual, and `Esc` (like the arrow keys, `Enter` and `Delete`) clears what you typed so the hint goes away. The hint also goes if you stop typing for about 5 seconds. If several triggers match, the most used item is offered. No text cursor, no hint.

The hint shows only while what you typed is the start of a trigger. It needs at least two characters, and it
waits for a space, punctuation or the start of a line, like a trigger does. When you have typed the whole
trigger, the item is pasted instead of hinted. Only trigger codes count, never titles.

In the item editor, the **Trigger** box has the same rules: 1 to 32 characters with no spaces, and no two
items share one. A one-character trigger shows a warning, because it fires every time you type it, even inside words; two or more characters are safer. If you save a code that another trigger starts with, or that starts another trigger, a message says "Saved. This trigger overlaps the trigger of “Title”, so one of them may never fire." with the other item's title (without a title it says "another trigger"). The item is still saved.

If Snipdeck cannot start the typing watcher, a message says "Couldn't start typing triggers. Nothing will be expanded or suggested."

Nothing expands in password boxes, in programs set to **Never paste**, in programs running as administrator,
while Snipdeck is in front, or for sensitive items. Sensitive items are never suggested either. Snipdeck keeps only the last 32 characters you typed, in
memory, and never writes them to disk or the log. The typing watcher runs only while one of the options is on.

> **Limit: password prompts in a terminal.** Typed triggers are skipped in password boxes that Windows can
> identify (UI Automation password fields). A password typed at a terminal prompt (ssh, sudo) is not such a
> box, so a trigger that happens to occur in it would expand. Set your terminal programs to **Never paste**
> in Settings (the paste rules list; nothing expands in them either), or turn **Expand triggers as I type**
> off, if you type passwords there.

## Master password

Sensitive items are encrypted with a key that Windows protects. A master password adds a password on top.
Set it under **Privacy** in Settings with **Set password…**. It needs at least 8 characters, and Snipdeck
shows how strong it looks.

- **What you see.** While sensitive items are unlocked, a small open lock sits in the Panel's footer and the
  Privacy row says so. Click the lock, choose **Lock now** in the Panel's menu or the tray menu, or press Win+L, to
  lock them at once. A closed lock means they are locked; click it, or run **Unlock Snipdeck** from the command palette, to unlock. Unlocked does not mean shown: a sensitive item's text
  stays hidden as `••••` everywhere (lists, tiles, Recent, search) until you press and hold on it; in Trash it is never shown. The
  Picker's preview only says it is hidden. Editing works while unlocked.
- **Unlock when needed.** With a password set, the library starts locked, but Snipdeck does not ask at
  start-up. It asks the first time you need a sensitive item. Other items always work.
- **Lock after 15 minutes.** After 15 minutes without use the library locks again. What you were
  typing in a sensitive item goes off the screen and comes back when you unlock, as long as Snipdeck stays open.
- **While locked,** Snipdeck will not export or restore, because it needs the key to your sensitive items. It
  asks you to unlock first. Backups are still made: the sensitive items go in encrypted, as they are stored.
- **Backups and the password.** A backup made before you set, changed or removed the password still restores
  afterwards. If the library itself is lost, a backup restores into a new one on the same PC and Windows
  account: Snipdeck asks for the password the backup was made under. A backup made before you set a
  password is not protected by it: delete those backups if they must not be readable without the password.
- **No recovery.** If you forget the password, your sensitive items can never be opened again. Snipdeck
  cannot reset it and keeps no recovery key. Your other items are not affected. Write the password down
  somewhere safe.
- **Change or remove it** with **Change…** and **Remove…**. Both ask for the current password. After you
  remove it, Windows alone protects the key.

If Windows cannot protect a key on your PC, the master password is not available. See
[`troubleshooting.md`](troubleshooting.md) and [`crypto.md`](crypto.md).

## Windows Hello (Windows)

With a master password set, Windows Hello can unlock the library with your face, fingerprint or PIN instead of
typing the password. It needs a PC where Windows Hello is set up. The option is hidden
otherwise. If you do not see it, check those two things (a master password, Hello set up in
Windows). The Master password row mentions Hello too, and searching Settings for "Hello" finds that row.

- **Turn it on.** Settings, under **Privacy**, below **Master password**: switch on **Unlock with Windows
  Hello**. Windows asks for Hello twice, one after the other: once to make the key and once to use it (the row's description says so). Unlocking later asks once. If you cancel or it fails,
  the switch goes back off and a message says "Windows Hello was not turned on." (or "didn't work, so it was
  not turned on."). The same happens if the library locks, or the plan changes, before it finishes. You can
  turn it off the same way. Settings search finds it too.
- **Unlock.** When the library is locked and Snipdeck asks for the password, press **Unlock with Windows
  Hello** and use your face, fingerprint or PIN. The password box stays there: the password always works.
- **When the password is needed.** 7 days after the last time you typed the password. After a restart the
  unlock window offers Hello and the password, whichever you prefer. After a password unlock, Windows asks for Hello once so the next unlock can use it.
- **When Hello is cancelled.** If you cancel the prompt, the unlock window says "Windows Hello was cancelled.
  Use your master password." The button stays, so you can try again.
- **When Hello fails.** If it fails or the PIN was removed, the unlock window says "Windows Hello did not
  unlock Snipdeck. Use your master password." The button goes away and the password box stays. **Unlock with
  Windows Hello** stays switched on, and the next password unlock sets Hello up again. If it fails twice in a
  row after password unlocks, or Hello gives different answers each time, Snipdeck turns it off and says so
  (a message, and a line in the unlock window). Turn it on again in Settings.
- **A changed Hello.** If you reset your PIN or change your face or fingerprint, Windows makes a new
  credential and the old copy no longer opens. The unlock window says "Your Windows Hello PIN, face or fingerprint changed. Unlock with your
  password once to set Windows Hello up again." Type your password. Snipdeck then asks Hello twice to check it repeats,
  and the next unlock can use Hello. Snipdeck asks only right after a password unlock. Opening Settings or
  the unlock window never puts up a Hello prompt. If you cancel that prompt, Hello stays on and it asks again
  after your next password unlock.
- **Lock.** The library still locks after 15 minutes without use, as described above. Hello is another way
  back in; locking does not turn it off. Closing the unlock window stops a Hello prompt under way.
- **Change, remove or erase.** Changing the master password re-seals the Hello copy with one prompt. Setting or
  removing the password, or erasing the library, turns Hello off.

Hello never stores your password. Snipdeck keeps an encrypted copy of the key in its settings file so Hello
still works after a restart; that copy opens only with your Hello on this PC, and a copy of the file alone
opens nothing. The details are in [`crypto.md`](crypto.md). This part works only on Windows and has
not yet been tested on a real PC.

## Free, with an optional coffee

Snipdeck is free software, and every feature is on for everyone, on every build: unlimited boards, templates that
ask for a value or a choice, a master password, paste stack and Paste next. There are no tiers, no licence keys
and no limits, and nothing nags you.

If you like it, **Support Snipdeck** (Settings ▸ Support, Help ▸ About, or the command palette) opens
buymeacoffee.com/braydenh563 in your browser. That is optional and unlocks nothing.
Snipdeck sends nothing and handles no payment data; the page does.

## Import and export

Export is in Settings, as above. The file is a zip with JSON ([`format.md`](format.md)), so other tools can
read it. To export one list as text, see [Organise](#organise).

**Import.** Choose **Settings ▸ Your data ▸ Import…**, then what you are importing:

- **.snipdeck file:** an export of your own, or one from another PC.
- **Ditto database:** the database file Ditto keeps.
- **CopyQ export:** the JSON file CopyQ saves.
- **Folder of .txt and .md files:** every text and Markdown file in the folder becomes one item.
- **Espanso (folder)** or **Espanso (single .yml file):** Espanso's configuration folder (its `match` files) or
  one match file. Each file becomes a list. Files whose name starts with `_` (Espanso treats them as switched off),
  matches with only a `regex` trigger, and matches with no text are left out, and the preview says why.
- **Beeftext export:** the JSON file Beeftext exports.
- **TextExpander export (CSV)** and **PhraseExpress export (CSV):** the CSV file each program exports.

From Espanso, Beeftext, TextExpander and PhraseExpress, each snippet's abbreviation is kept as its trigger.

Snipdeck reads the source first and shows a preview before it changes anything: how many items and lists will
be added, how many new boards will be made, how many items you already have (these are skipped), and a **Will
not be imported** list with the reason for each item left out, such as a file over 5 MB, an empty file, a
picture or file that CopyQ or Ditto holds, or a sensitive item that this PC has no key for. Choose **Import**
to go ahead or **Cancel** to leave your library as it was. Everything arrives under one new board named after the
file or folder.
Notes in the preview, such as which item they belong to ("entry 3", "Ditto clip 7" or a file name with the
match number), are shown in your language like the rest of Snipdeck.

**Open a .snipdeck file from Explorer.** Double-click a `.snipdeck` file (or choose **Open with Snipdeck**).
Snipdeck comes to the front on **Settings** with the same preview as **Import…**, and changes nothing until you
choose **Import**. The installer registers the file type; a copy that is only unzipped does not have it. The
address `snipdeck://open`, `snipdeck://panel` or `snipdeck://settings` opens the Main window, the Panel or
Settings; any other address, and any other kind of file, is refused.

**Restore.** Restoring a backup in Settings shows the same preview. A restore puts each board back under its
own name, and a missing item goes back into its group when a group of that name is still there. A backup does not hold the Trash, so nothing comes back into the Trash.

**Windows clipboard history.** On Windows, **Windows clipboard history** is a fifth choice. It brings in the
text that Windows still holds in its Win+V history for this sign-in (Windows clears it at sign-out), newest
first, as one new board, after the same preview. Pictures are not imported. Entries that look like a password or
key are left out and counted. Otherwise the import takes every text Win+V still holds: Windows does not say
which app an entry came from, so your excluded apps cannot be applied, and a password that does not look like
one comes in as an ordinary item. Check the board after importing. If clipboard history is off in
Windows, or holds no text, or Windows refuses access, the preview says so and offers nothing to import; turn
the history on under Windows Settings ▸ System ▸ Clipboard. For what you copy from now on, turn on the
[Recent inbox](#recent).

## Uninstalling and what is left behind

- **Setup installer.** Uninstall removes the program, its shortcuts, the "Start with Windows" entry and the
  temporary copies made when you paste a Files item (`%USERPROFILE%\Snipdeck paste files`). It then asks
  whether to delete your library too. The default answer is **No**, and a silent uninstall (`/VERYSILENT`)
  never asks and never deletes it. If you keep it, these stay in `%LOCALAPPDATA%\Snipdeck`: your library
  (`snipdeck.db` and its attachments), the daily backups, the settings file, drafts and the crash and
  diagnostic logs. To remove them by hand, quit Snipdeck and delete that folder (export your library first
  if you may want it back).
- **Portable zip.** There is no uninstaller. Delete the folder you unzipped. Your data stays in
  `%LOCALAPPDATA%\Snipdeck` (or the folder you gave with `--data-dir`) until you delete it too, unless
  you put an empty file named `portable` beside `snipdeck.exe`: then the data lives in a `data` folder
  next to it and nothing is written to the machine. Turn off
  **Start with Windows** in Settings first, or the Run entry stays behind.
- **Microsoft Store build.** Uninstalling the app deletes its data, as the Store does for any packaged app.
  Export your library first if you want to keep it.

## Keyboard reference

| Where | Keys | Action |
|---|---|---|
| Anywhere | `Ctrl+Shift+Y` (default for new installs) | Show or hide the Panel |
| Anywhere | `Ctrl+Shift+Space` (default for new installs) | Open the Picker |
| Anywhere | `Ctrl+Alt+C` (default for new installs and Reset; none on an install that never had one) | Save the selected text, or the clipboard text, as a new item (Capture) |
| Anywhere | `Ctrl+Shift+U` (default for new installs) | Paste next, or the next item of a paste stack |
| Panel | `Up`, `Down`, `PageUp`, `PageDown` | Move the selection |
| Panel | `Enter`, `Shift+Enter` | Use, or copy only |
| Panel | `Alt+Enter` | Paste as plain text (an item, or a Recent row) |
| Panel | `Alt+1` to `Alt+9` | Use that row (digits without `Alt` are search text) |
| Panel | `Ctrl+Tab`, `Ctrl+Shift+Tab` | Next or previous list |
| Panel | `Ctrl+F` | Focus the search box |
| Panel | `Ctrl+D` | Duplicate |
| Panel | `Ctrl+K`, `Ctrl+Shift+P` | Commands (opens them in the Main window) |
| Panel | `Ctrl+N`, `Ctrl+Shift+N` | New item (the quick-add box; its **More options** opens the full editor), new list |
| Panel | `Ctrl+,` | Settings |
| Panel | `Ctrl+/` | Show the keyboard shortcuts |
| Panel | `Ctrl+W` | Hide the Panel |
| Panel | `Ctrl+Z` | Undo the last delete, grouping, group rename, ungroup or group drag (search box empty) |
| Panel | `Ctrl+E`, `F2` | Edit the selected item |
| Panel | `Ctrl+P` | Pin or unpin the selected item |
| Panel | `Ctrl+G` | Group the selected rows |
| Panel | `Left`, `Right`, `Enter` or `Space` (on a group header) | Fold or unfold the group |
| Panel | `Alt+Up`, `Alt+Down` (on a group header) | Move the whole group |
| Panel | `Menu`, `Shift+F10` (on a group header) | Open its menu: Rename group, Ungroup, Delete group |
| Panel | `F2`, or `Ctrl+G` with nothing selected (on a group header) | Rename the group |
| Panel | `Delete` | Move the selected item to the Trash (not while searching) |
| Panel, Main window | `Menu`, `Shift+F10` | Open the item menu |
| Panel | `Esc` | Clear the search; with nothing to clear, hide the Panel |
| Panel | `A` to `Z` | Type to filter the list |
| Panel | `Ctrl+A` | Select every item |
| Panel | `Shift+Up`, `Shift+Down` | Extend the selection |
| Panel, Main window | `Ctrl+C`, `Ctrl+V` | Copy the item; paste the clipboard as a new item |
| Panel, Main window | `Ctrl+Y`, `Ctrl+Shift+Z` | Redo what `Ctrl+Z` undid |
| Panel, Main window | `F6` | Reach the notification’s buttons |
| Panel | `Ctrl+S`, `Ctrl+Shift+S`, `Ctrl+I` | Colours and Symbols tabs: save the symbol or colour, save the colour to a list, pick a colour from the screen |
| Picker | `Up`, `Down` | Move through the results |
| Picker | `Tab`, `Shift+Tab` | Change scope |
| Picker | `Ctrl+O` | Open the colour in the Colours tab |
| Picker | `Alt+Enter` | Paste as plain text |
| Picker | `Alt+1` to `Alt+9` | Use that row |
| Picker | `Ctrl+E`, `Esc` | Edit, close |
| Picker | `Ctrl+P` | Pin or unpin the result |
| Picker | `Ctrl+D` | Duplicate the result |
| Picker | `Ctrl+Z` | Undo a change made since the Picker opened, such as a delete (search box empty) |
| Main window | `Alt+Enter` | Paste the selected item as plain text |
| Main window | `Ctrl+K`, `Ctrl+Shift+P` | Commands |
| Main window | `Ctrl+/` | Show the keyboard shortcuts |
| Main window | `Ctrl+N`, `Ctrl+Shift+N` | New item (the quick-add box in an open list), new list |
| Main window | `Ctrl+,` | Settings |
| Main window | `Ctrl+W` | Close the window |
| Main window | `Ctrl+B` | Show or hide the sidebar |
| Main window | `Ctrl+Shift+B` | Show or hide the Detail pane (also the toolbar button and View > Detail pane) |
| Main window | `Ctrl+Shift+R` | Go to Recent (what you copied; also the sidebar and the command palette) |
| Main window | `Ctrl+Z` | Undo the delete (not while typing in the search box) |
| Main window | `Ctrl+F`, `/` | Search |
| Main window | `Enter`, `Shift+Enter` | Use, or copy only |
| Main window | `Ctrl+E`, `F2` | Edit |
| Main window | `Ctrl+D` | Duplicate |
| Main window | `Ctrl+P` | Pin or unpin |
| Main window | `Delete` | Move to the Trash (in the Trash: delete for good) |
| Main window | `Ctrl+A`, `Ctrl+Space` | Select all, toggle a row |
| Main window | `Alt+Up`, `Alt+Down` | Move an item or list |
| Main window | `Ctrl+G` | Group the selected rows (the row at the cursor when none is selected) |
| Main window | `Left`, `Right`, `Enter` (on a group header) | Fold or unfold the group |
| Main window | `F2` (on a group header) | Rename the group |
| Main window | `Alt+Up`, `Alt+Down` (on a group header) | Move the whole group |
| Main window | `Delete` (on a group header) | Move the group and its items to the Trash |
| Panel | `Alt+Up`, `Alt+Down` | Move the selected item |
| Panel, Main window | `Space` (hold) | Reveal a sensitive item |
| Main window, Panel | `F1` | Open the Help window |
| Any program (Typing on) | the item's trigger | Replace the trigger with the item |
| Any program (Suggest on) | `Tab` while the hint shows | Insert the suggested item |
| Unlock window | **Unlock with Windows Hello** | Unlock with face, fingerprint or PIN |
| Item editor | `Ctrl+Enter`, `Ctrl+S` | Save |
| Item editor | `Alt+P` | Preview on or off |
| Item editor | `Ctrl+F` | Find and replace in the text |
| Item editor | `Esc`, `Ctrl+W` | Close |
| Item editor | `Del` | Remove the focused tag |
| Item editor | `Ctrl+Shift+Enter` | In quick add: open the full editor with the text so far |
| Item editor | `Ctrl+Z` | Undo (in **Manage tags**: the last change to the tags) |
| Item editor | `Ctrl+Y` | Redo |
| Fill form | `Ctrl+Enter`, `Esc` | Insert, cancel |

## Colours

The Panel's **Colours** tab (after Symbols) is a colour picker. Pick on the gradient square or the hue wheel (the
switch above it), set hue and transparency on the sliders, or type a value in any format (HEX, RGB, HSL, HSB or
CMYK); the others follow as you type.

- **Use a colour.** Each format has a row: click it to paste that text into the app you were typing in, or
  `Shift`+click to copy it. The default format is marked.
- **Recently used and Saved.** Click a swatch to make it the current colour (`Shift`+click copies it). **Save**
  keeps the colour as an item in a list named **Saved colours** (a list an older version named **Colours** is renamed to **Saved colours** once, the first time this version opens the library, and keeps being used; a list you renamed yourself is left alone), or any list with **Save to…**. A colour item's menu has
  **Open in Colours** and **Paste as…**; a list that holds colours has **Copy as CSS variables**. **Clear** beside
  Recently used forgets every recent colour, and **Remove all (37)** (the button says how many; a screen reader hears "Remove all 37 saved colours") beside Saved moves every colour of the Saved colours list
  to the Trash; each shows a message with **Undo**. Once a palette or another list holds colours, **Show colours
  from** under Saved picks which one you see; **Save**, **View list** and **Remove all** then act on that list.
- **Contrast and schemes.** Contrast shows the ratio against white, black or any colour, with WCAG AA and AAA
  marks. Schemes suggest matching colours.
- **Pick a colour from the screen** (Windows): the screen freezes and the Panel steps aside; click any pixel.
  Turn on **Copy a colour picked from the screen** in Settings ▸ **Panel layout** to copy it as well. It is also a `Ctrl+K` command.

To hide the tab and its commands, turn off **Show Colours tab** in Settings ▸ **Panel layout**.

## Drag and drop

Every drag has a keyboard or menu way to do the same thing. A line shows where the snippet lands, also while the list
scrolls at its edge; below the last snippet means "at the end". `Esc` cancels a drag and nothing moves.

- **Reorder snippets:** drag a snippet onto another one, in the Panel or in the Main window (list or tile
  view), in a list that is in manual order and with no search running. Drop it in the gap above the first
  item to make it the first. Keyboard: `Alt+Up` or `Alt+Down`, or
  **Move up** / **Move down** in the snippet's menu.
- **Move to another list:** drag a snippet onto a list in the Main window's sidebar, or onto a list tab in the
  Panel. Keyboard: **Move to list** in the snippet's menu, or the list field in the editor.
- **Reorder lists:** drag a list onto another in the sidebar. Keyboard: `Alt+Up` or `Alt+Down` on the list.
- **Save text:** drop text from another app on the Panel to save it as a new snippet at the top of the list the
  Panel shows. An address becomes a link. Keyboard: **+ From clipboard**.

A drag inside Snipdeck never offers anything to other apps.

## Right-click a file in Explorer

With **Show Snipdeck in the Explorer right-click menu** on (Settings ▸ **Opening the Panel**, on by
default), right-clicking a file in File Explorer offers two entries, whether or not Snipdeck is already
running (it starts if it is not):

- **Save contents to Snipdeck** saves what is inside the file as a new item at the top of the list the Panel shows: a text
  file (`.txt`, `.html`, `.csv`, source code and so on) becomes a Text item holding its text, a PNG, JPEG, WebP, GIF or BMP picture an Image item, and an
  animated GIF or WebP a File item holding the file. Of a text file only the text is kept, and the toast says so ("Added to … as text. The file itself is not kept."). To keep
  a whole file that pastes as a file, make a **File** item instead (New item ▸ **File** ▸ **Browse**). Anything else (a folder, a program, a damaged picture, a file
  that is empty, not text or over **2 MB**, a file whose content is only in the cloud such as a OneDrive
  "online only" file, or one that does not answer within two seconds) is skipped and the toast says so. Text that
  looks like a secret is saved as Sensitive; if the library is locked behind a master password, or this PC
  cannot protect a key, those files are skipped and counted instead of being saved in the clear.
- **Save path to Snipdeck** saves the file's full path as a Text item, for any kind of file.

A toast with **Undo** and **Edit** confirms. Select several files to save one item each, up to **20** at a
time. The Microsoft Store version puts both in Windows 11's main right-click menu; the Setup and portable
versions put them under **Show more options** (`Shift+F10` opens that menu at once). Windows 10 has a single
menu. There, and with Setup or the portable zip, the entries are hidden when more than 15 files are
selected. Files on a network share are saved only through a mapped drive letter; a path written `\\server\share`, a WSL path or one over 1024 characters is counted as not added and the toast says so. Turn the setting off to remove them.

A copy started with `--data-dir` on another library leaves these entries and **Start with Windows** as they are. Both
are shared by every copy and always open your usual library; that copy changes them only when you switch one in its
own Settings, and its switches show only what was set there.

## Command line

`Snipdeck.bat` passes extra options to the app: `--hidden` starts with the Panel hidden, `--dark` forces the
dark theme for this run, and `--data-dir <folder>` uses another library folder. `--save-files <file>...` and
`--save-paths <file>...` are what the Explorer entries run: they save the files like **Save contents to Snipdeck** and
**Save path to Snipdeck**, in the running Snipdeck or in a new one. `Snipdeck.bat demo` opens a
sample library that is kept in memory and saves nothing.

Two options print a report and exit, without opening a window. Close Snipdeck first. Run them from a
Command Prompt, with `app\snipdeck.exe` in the folder that holds `Snipdeck.bat`:

- `--check-db` checks the library for damage. It prints the result and exits with 0 (healthy), 1 (problems
  found) or 2 (the check could not run).
- `--troubleshoot` prints the same report as **Troubleshoot** in the Help window.

Add `--data-dir <folder>` to check a library somewhere else.

Snipdeck is a Windows program without a console of its own, so a Command Prompt does not wait for it: the
text can appear after the prompt is back, and `%ERRORLEVEL%` is not set. Start it with `start /wait` to wait
and read the exit code: `start /wait app\snipdeck.exe --check-db`, then `echo %ERRORLEVEL%`. In PowerShell use
`(Start-Process -Wait -PassThru -NoNewWindow app\snipdeck.exe --check-db).ExitCode`. With the output sent to a
file (`app\snipdeck.exe --check-db > result.txt`) nothing special is needed. The same text is in `--help`.

**Starting Snipdeck twice.** One Snipdeck runs per Windows user and library folder. Starting it again (from the
Start menu, a shortcut or a file) brings the running one to the front and exits. If the running Snipdeck does
not answer within a few seconds, you get a message saying so; end it in Task Manager and start it again. A
Snipdeck started with `--data-dir <other folder>` is a separate instance, so you can run two libraries side
by side. Snipdeck run as administrator cannot be reached from a normal one: close it from its tray icon first.

**Signing out and shutting down.** When Windows ends your session, Snipdeck saves what it is holding (an open
editor's draft, a pending setting, the clipboard clear for a sensitive item) in the second or so Windows allows.
This needs the tray icon's window, so it applies while Snipdeck is running with the tray.

## Accessibility

- **Keyboard.** Everything has a key. Tab and Shift+Tab move between controls, the arrow keys move in a list,
  `Enter` pastes or opens, `Esc` closes, and `Ctrl+K` lists every action. `Ctrl+/` shows all shortcuts
  (see the [Keyboard reference](#keyboard-reference)).
- **Text size.** Settings > Appearance > **Text size** follows Windows or fixes 100 to 225 %. Dialogs, buttons and rows
  grow with it.
- **Reduce motion** in Settings turns off sliding and fading, and so does Windows with **Animation effects** off.
- **Colour.** Theme is Windows, Light or Dark and the accent colour keeps text readable. Colour labels also
  appear as a bar and are named by screen readers, so colour is never the only cue. The Windows high contrast
  setting is followed; this has been checked only in part on a real PC.
- **Screen readers.** Lists, rows, buttons and fields have names, toasts announce their messages and warnings
  are announced as warnings. Narrator and other screen readers on Windows are unverified: see
  [Known limits](#known-limits) for what is missing.

## Known limits

- **Menus are clipped at the window edge.** A menu cannot draw outside its window (Slint 1.18.1). Near the edge of
  the Panel or a dialog it can be cut off: move the window away from the edge or scroll the menu.
- **Dropdown lists are clipped at the window edge, except on Windows.** Slint 1.18.1 draws a list inside its own
  window. On Windows every dropdown opens its list in a window of its own, so it can pass the edge (unverified on a
  real PC). Elsewhere, move or enlarge the window.
- **A screen reader lands on the list, not on its current row.** The reader's focus stays on the list, which reads the current row's title as its value; the row itself
  does not get reader focus, so its other details are not read (Slint 1.18.1 cannot hand focus to a row of a long list).
  A dropdown's list is a second window that a reader may not tie to its field.
- **No dialog role, and tooltips.** Editors, managers and the welcome tour are announced as windows, not dialogs.
  A tooltip is announced only when its help popup was opened by click or key.
- **Windows 10 is untested**, and on Windows 11 only parts were run: paste into other programs, hotkeys, the tray, IME
  input, DPI scaling, high contrast and Windows Hello may behave differently on your PC. Report what you see.
- **Not code-signed.** SmartScreen asks you to confirm Setup (More info, then Run anyway).
- **An unsaved Sensitive draft lasts only while Snipdeck is open.** Any lock (also Win+L and sleep) takes what you
  were typing off the screen, and it comes back when you unlock. It is never written to disk. Quit asks first while
  such a text waits or is open unsaved; when Windows shuts down, it is lost.
- **No recovery without your key.** If Windows loses the key for your Sensitive items, or you forget the master
  password, they cannot be read. Titles, tags and search text are not encrypted.
- **Files added in an editor and then abandoned** use disk space until the next restart.
- **While a large import or restore is written**, the window shows the library as it was and edits are refused ("Not saved"). Try again when the Import button stops showing its progress.
- **Store build:** uninstalling it removes its library. Export first, and save the file outside the Snipdeck folder.
