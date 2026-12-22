# Colours and lists: one name for one thing

Owner playtest 2026-12-20: "having the permanent Colours tab and then saving colours you pick or
find to a new list also called Colours which you can also make colour palette lists is a bit
confusing learnability wise", and "I feel like colours should be a permanent separate tab or
section separate from general lists as that is where you store all your colours ... could the user
sort by palettes and lists etc??"

## How it works today

| Thing | What it is | Where it lives |
|---|---|---|
| **Colours tab** | The tool: picker, formats, contrast, schemes. Permanent, after Symbols. | The Panel (not a list) |
| **Recently used** | The last 24 colours used. | Settings |
| **Saved** (strip in the tab) | The colour items of one ordinary list, the "home" list. | The library |
| Home list | An ordinary list the first Save makes. Until now it was named "Colours". | The library |
| **Palette** | Any list shown as swatches (list view: Palette). | The library |
| Colour item | A Text item whose text is a colour. Can sit in any list. | The library |

A colour is saved as an ordinary item so that it gets everything an item has for free: search,
labels, favourites, hotkeys, Trash and Undo, sync, export. No second store, no schema change.

## What confuses

1. **Two things named "Colours".** The tab row shows the permanent **Colours** tab and, after the
   first save, a list tab also named **Colours**. One is a tool, one is a list; nothing says which.
2. **Three words for the saved set.** The strip is titled "Saved", the command is "Saved colours",
   the list and its buttons said "Colours".
3. **Palettes are found elsewhere.** A palette is a list, so it is reached from the list tabs, not
   from the Colours tab where the colours were picked.

## Options

**1. One name (wording only).** The home list is made as **Saved colours**; every control that
points at it says so ("Save to Saved colours", "Open the Saved colours list"). "Colours" then only
ever means the tab. A list an older version made as "Colours" is renamed once to "Saved colours"
(see the decision below). Cost: small, no data change.

**2. The Colours tab is where colours are browsed.** Keep colours as items, but give the tab a
"Saved" section with a chooser: Saved colours, each palette, each list that holds colours ("sort by
palettes and lists"). Lists that hold only colours could be hidden from the list tabs by choice.
Cost: medium: a new section, a setting, and rules for a list that mixes colours and text.

**3. A separate colour store.** Colours leave the lists for a store of their own inside the tab.
Cost: high: a schema change and migration, and search, labels, hotkeys, Trash, sync and export all
built a second time or lost. Colours could no longer sit beside the snippets they belong to.

## Recommendation

Ship **1** now: it removes the name clash the owner reported, and nothing is lost if 2 follows.
Plan **2** as the next step if the owner still wants one place for every colour: it gives the
"separate section" feel without a second store. Reject **3**: it costs most and takes features away.

## What ships now

- The first save makes the list **Saved colours** (translated in every language).
- Controls name it: **Save to the Saved colours list (Ctrl+S)**, **Save to Saved colours** (swatch
  menus), **Open the Saved colours list**, **Remove all (N)** ("Move every colour saved here to the Trash": it names no list, the label names the count; short so the Saved title stays readable in a 260px Panel).
- An existing "Colours" list that is the home list is renamed once to "Saved colours" when the
  library is opened (owner decision 2026-12-21, after the first design kept the name): only the exact
  old default ("Colours", in English or in the language shown), only the home list, only a list
  that holds a colour, never onto a name another list has, never a list the user renamed, never
  twice (the `colours_list_renamed` setting, per settings file), no undo step. It is still found
  by id, or by its new name when the setting is lost.
- The chooser of option 2 (2026-12-22): once a palette or another list holds colours, "Saved" has a
  list field (the home list first, then every palette and list with a colour). The strip, **Save**
  (Ctrl+S), **View list** and **Remove all** act on the list shown; a swatch menu's **Save to Saved
  colours** still goes to the home list. The choice is kept (`colour_shown_list`); a deleted list gives
  way to the home list. Not done: hiding colour-only lists from the list tabs.
