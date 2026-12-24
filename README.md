<div align="center">

<picture><source media="(prefers-color-scheme: dark)" srcset="assets/logo/snipdeck-logo-dark.svg"><img src="assets/logo/snipdeck-logo-light.svg" alt="Snipdeck" height="88"></picture>

<i>Your snippets, one click from any app</i>

**Keep the text, links, templates, images and files you paste every day on a small panel at the edge of your screen. Click one and it lands where you were typing.**

[Download](https://github.com/Braydenh563/Snipdeck/releases/latest) ·
[Install](#install) ·
[Tour](#a-quick-tour) ·
[Hotkeys](#hotkeys) ·
[User guide](https://github.com/Braydenh563/Snipdeck/blob/main/docs/user-guide.md) ·
[Known limits](#known-limits)

[![CI](https://github.com/Braydenh563/Snipdeck/actions/workflows/ci.yml/badge.svg)](https://github.com/Braydenh563/Snipdeck/actions/workflows/ci.yml)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-2870D4)

<!-- screenshot: hero -->
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.png"><img src="docs/images/hero-light.png" alt="The Main window, with the Panel beside it and the Picker open in front" width="900"></picture>

<br><br>
<img src="docs/promo/video/snipdeck-promo.gif" alt="An animated tour of Snipdeck" width="720">

[Watch the full 97-second tour (MP4)](https://github.com/Braydenh563/Snipdeck/blob/main/docs/promo/video/snipdeck-promo.mp4)

</div>

---

> [!NOTE]
> Snipdeck 1.0.0 is the first release. The Setup file is not code-signed, so Windows SmartScreen asks you to
> confirm it the first time (More info, then Run anyway). Most Windows behaviour was built and tested on Linux
> and checked on a real PC only in part: see [Known limits](#known-limits).

## What it is

Snipdeck is a snippet deck for Windows. The Panel sits at the edge of your screen and never takes the focus
from the app you are typing in, so a click pastes straight into it. The Picker opens a search box at your
caret when your hands are on the keyboard.

You arrange the deck yourself: boards hold lists, lists hold items. It is not a clipboard history.

## Quick start

1. Start Snipdeck. The Panel opens at the edge of the screen, and a short welcome tour offers to show you around.
2. Add an item: press <kbd>Ctrl</kbd>+<kbd>N</kbd> in the Panel, or use **New item**. Type or paste the text and save.
3. Click into the app where you want the text, then click the item in the Panel. It pastes there.
4. Prefer the keyboard? Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Space</kbd>, type a few letters and press <kbd>Enter</kbd>.
5. Hide or show the Panel with <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Y</kbd>. Settings is in the Panel menu and in the
   tray icon's menu.

The [user guide](https://github.com/Braydenh563/Snipdeck/blob/main/docs/user-guide.md) goes through each part of the app.

<!-- screenshot: quick-start -->

## Install

1. Download `Snipdeck-Setup-<version>.exe` from [Releases](https://github.com/Braydenh563/Snipdeck/releases/latest).
2. Run it. It installs for your Windows account only, so it does not ask for an administrator password.
3. Start Snipdeck from the Start menu. Setup offers to start it for you when it finishes.

To update, run the newer Setup file: it closes Snipdeck, replaces it and keeps your library. To uninstall, use
Settings > Apps > Installed apps > Snipdeck. Your library stays unless you choose to erase it there.

Setup is not code-signed yet. If Windows says it protected your PC, choose More info, then Run anyway. Check
the download against the `.sha256` file on the release page.

You need Windows 10 (1903 or newer) or Windows 11, 64-bit.

<details>
<summary>Microsoft Store (MSIX) build</summary>

The release workflow can also build a Store package (`Snipdeck-<version>-x64.msix`, [`packaging/msix`](https://github.com/Braydenh563/Snipdeck/blob/main/packaging/msix/README.md);
steps in [`docs/packaging.md`](https://github.com/Braydenh563/Snipdeck/blob/main/docs/packaging.md)). It works like Setup, with a few differences listed in `docs/packaging.md` (unverified until a Store build is run), mainly: the
packaged app keeps its library inside the package, so uninstalling it removes the library (export first: use the
Export library button in Settings and save the file outside the Snipdeck folder, for example in Documents), and Setup and the Store build do not share a library. There is no
Store listing link yet; this page will carry it once the listing is live.
</details>

<details>
<summary>Portable zip (no install)</summary>

Download `snipdeck-v<version>-windows-x64.zip` instead, unzip it anywhere and double-click `Snipdeck.bat`. You do
not need Rust, Visual Studio or git. Use one copy only: the installed app and the zip share the same library in
`%LOCALAPPDATA%\Snipdeck`.
</details>

<details>
<summary>Portable zip: launcher commands, and how to uninstall it</summary>

Type these as `Snipdeck.bat <command>`, or double-click the matching file in `tools\launcher\commands`.

| Command | What it does |
|---|---|
| `update` | Downloads the newest release. Your library is kept. |
| `reinstall` | Installs the app again. The old copy stays if the download fails. |
| `backup`, `restore` | Zip your library to `Documents\Snipdeck-backups`, or put a backup back. |
| `doctor` | Checks this PC and your data and writes a report you can send. |
| `logs` | Shows the newest launcher log. |
| `uninstall` | Removes the app and keeps your library. Add `--data` to erase the library too. |
| `help` | Lists every command and option. |

More in [`tools/launcher/README.md`](https://github.com/Braydenh563/Snipdeck/blob/main/tools/launcher/README.md).
</details>

## Features

- **Panel.** A small always-on-top window with your current board. It can dock to a screen edge and fold
  into a thin strip. Lists show as tabs, and pinned items sit in a strip under them.
- **Colours tab.** A colour tool in the Panel: pick on a gradient square or hue wheel, type HEX, RGB, HSL, HSB
  or CMYK, keep Recent and Saved colours, paste any format with one click, check contrast, and pick a colour
  from anywhere on the screen with the eyedropper (Windows).
- **Picker.** A search box at your text caret. It searches every board. Type, press <kbd>Enter</kbd>, done.
- **Main window.** Boards, lists, tags, Pinned and Trash. Compact, comfortable and tile views, search,
  multi-select, drag to reorder, and keyboard reordering. The sidebar folds with the button in its header
  (<kbd>Ctrl</kbd>+<kbd>B</kbd>). A command palette (<kbd>Ctrl</kbd>+<kbd>K</kbd> or
  <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd>) lists every action.
- **Quick add and preview.** Press <kbd>Ctrl</kbd>+<kbd>N</kbd> for a one-box quick add in the Panel or an open
  list, and **Preview** in the editor shows the item as the Panel and the list draw it.
- **Six kinds of item.** Text, code, link, template, image and file.
- **Long text and text tools.** The editor opens a text over 16 KB a part at a time (up to 5 MB) with find and
  replace, case changes, trim, remove repeated lines and sort lines that work on the whole text, and Undo last change.
- **Symbols tab.** Emoji, about 650 kaomoji, icons and characters (arrows, maths, accented letters, Cyrillic,
  Braille, runes, games, zodiac, music) and a **Styles** tab that turns your text into bold, script, fraktur,
  circled and other fancy text. Click one to paste it; search finds them by name.
- **Templates.** Insert `{date}`, `{time}` or your own date format. Fields and choices ask you
  for a value each time.
- **Quick capture.** Press `Ctrl+Alt+C` (change it in Settings) to save the text you have selected, or else the clipboard text, as a new item.
- **Explorer right-click menu.** **Save contents to Snipdeck** and **Save path to Snipdeck** on a file in File Explorer, on by default (Settings turns it off).
- **Recent copies.** Asks first: nothing is kept until you say Yes (one switch in Settings changes it). Keeps what you copy for 7 days (last 200 copies), skips password managers and
  Sensitive items, and lets you save a copy to a list.
- **Import.** Bring in a `.snipdeck` file or data from other expanders (Ditto, CopyQ, Espanso, Beeftext,
  TextExpander, PhraseExpress, Windows clipboard history, or a folder of `.txt` and `.md` files), after a
  preview of what it adds.
- **Master password.** Optionally lock your encrypted items behind a password, with Windows Hello to unlock.
- **Colour labels and list icons.** Eight label colours with a filter, and an icon for each list, tinted in the list's colour.
- **Sensitive items.** Hidden in lists, kept out of Windows clipboard history, and encrypted on disk.
- **Safe to change.** Deleted things stay in the Trash for 30 days, with Undo. Daily backups are automatic.
- **Your way.** Light, dark or Windows theme, an accent colour, seven languages, and hotkeys you can change.

## A quick tour

Rendered from the app's own interface, in light or dark to match your GitHub theme.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/panel-dark.png"><img src="docs/images/panel-light.png" alt="The Panel docked at the screen edge, with list tabs, pinned items and a list of snippets" width="380"></picture>
  <br><sub><b>The Panel</b>: your board on the edge of the screen. Click an item and it pastes where you were typing.</sub>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/picker-dark.png"><img src="docs/images/picker-light.png" alt="The Picker search box with results from every board" width="620"></picture>
  <br><sub><b>The Picker</b>: a search box at your caret. Type a few letters and press <kbd>Enter</kbd>.</sub>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/main-dark.png"><img src="docs/images/main-light.png" alt="The Main window with the sidebar and a list of items" width="900"></picture>
  <br><sub><b>The Main window</b>: boards, lists and tags, with search, multi-select and keyboard reordering.</sub>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/fill-dark.png"><img src="docs/images/fill-light.png" alt="The template fill form with a live preview" width="480"></picture>
  <br><sub><b>Template fill</b>: a template asks for its fields and shows the result as you type.</sub>
</p>

<details>
<summary><b>More screenshots</b>: tile view, item editor and Settings</summary>

<br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/main-tile-dark.png"><img src="docs/images/main-tile-light.png" alt="The Main window in tile view" width="900"></picture>
  <br><sub><b>Tile view</b>: the same items as cards, easier to scan at a glance.</sub>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/editor-dark.png"><img src="docs/images/editor-light.png" alt="The item editor on a text item" width="620"></picture>
  <br><sub><b>Item editor</b>: text, code, links and templates (a new item also takes images and files). Title, colour, tags, trigger and the sensitive switch sit under More options.</sub>
</p>

<p align="center">
  <img src="docs/images/editor-tools-light.png" alt="The item editor with Text tools open: monospace font, line numbers, find and replace, undo last change" width="380">
  <br><sub><b>Text tools</b>: find and replace, case changes, trim and sort, on texts of any length.</sub>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.png"><img src="docs/images/settings-light.png" alt="The Settings window" width="700"></picture>
  <br><sub><b>Settings</b>: one scrolling page for shortcuts, appearance, language, dock edge, backups and privacy (the top is shown).</sub>
</p>

</details>

## Hotkeys

| Hotkey | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Y</kbd> | Show or hide the Panel |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Space</kbd> | Open the Picker |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | Save the selected text, or else the clipboard text, as a new item (Settings > Shortcuts) |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>U</kbd> | Paste the next pinned item or list item |

Change any of them in Settings. If another program owns a hotkey, Snipdeck says so and the rest keep working.

<details>
<summary>More keys</summary>

| Where | Keys | Action |
|---|---|---|
| Panel, Main window | <kbd>Enter</kbd>, <kbd>Shift</kbd>+<kbd>Enter</kbd> | Paste, or copy only |
| Panel, Picker | <kbd>Alt</kbd>+<kbd>1</kbd> to <kbd>Alt</kbd>+<kbd>9</kbd> | Use that row (digits without <kbd>Alt</kbd> are search text) |
| Panel, Main window | <kbd>Ctrl</kbd>+<kbd>E</kbd> or <kbd>F2</kbd> | Edit the selected item |
| Panel, Main window | <kbd>Ctrl</kbd>+<kbd>F</kbd> | Search |
| Picker | <kbd>Tab</kbd> | Switch between All, This board and Pinned |
| Main window | <kbd>Ctrl</kbd>+<kbd>N</kbd> | New item |
| Panel, Main window | <kbd>Ctrl</kbd>+<kbd>D</kbd> | Duplicate the selected item |
| Main window | <kbd>Ctrl</kbd>+<kbd>P</kbd> | Pin or unpin |
| Main window | <kbd>Alt</kbd>+<kbd>Up</kbd>, <kbd>Alt</kbd>+<kbd>Down</kbd> | Move an item or list |
| Editor, fill form | <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Save, or insert |

The full list is in the [user guide](https://github.com/Braydenh563/Snipdeck/blob/main/docs/user-guide.md#keyboard-reference).
</details>

<details>
<summary>If the Panel is hidden</summary>

Closing the Panel hides it to the tray and Snipdeck keeps running. Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Y</kbd> (or the hotkey you chose in Settings),
left-click the tray icon, or right-click it and choose **Open Panel**. Starting Snipdeck a second time also
brings the running copy forward.
</details>

## Privacy

Snipdeck works fully offline. It has no account, no server and no telemetry, and it opens no network port.
Settings > Privacy can clear the Recent list and the recently used emoji and colours.
Icons and fonts are packaged with the app. Your library stays on your PC in `%LOCALAPPDATA%\Snipdeck`.

<details>
<summary>What is stored, and how to export or remove it</summary>

- The library, large content, settings, backups and crash logs are all in that one folder.
- Crash logs are never sent anywhere and do not quote your snippets.
- The Recent inbox keeps nothing until you answer its first-run question with Yes. Its entries stay on this PC and are encrypted on disk like Sensitive items. Backups and exports leave it out.
- **Export:** Settings, Backups and your data, Export library saves one `.snipdeck` file (a zip with JSON).
- **Remove everything:** quit Snipdeck, then delete the folder.

Details: [`docs/privacy.md`](https://github.com/Braydenh563/Snipdeck/blob/main/docs/privacy.md).
</details>

## Free, with an optional coffee

Snipdeck is free software under [GPL-3.0-only](LICENSE). Every feature is on for everyone, on every build:
unlimited boards, templates that ask for values, paste next, paste stack and a master password for your
encrypted items. There are no tiers and no licence keys. If you like it, **Support Snipdeck** (Settings, Help >
About, or the command palette) opens [buymeacoffee.com/braydenh563](https://buymeacoffee.com/braydenh563) in
your browser. That is optional, keeps the app free and unlocks nothing, and Snipdeck handles no payment data.

## Coming next

Snipdeck is built in the open and these are planned, in no promised order.

- Snipdeck in the Microsoft Store (the release workflow can build the package; the listing is not live yet).
- Rules per app, such as a default list or paste style for each program.
- Sync a library folder between your PCs.
- Share a board with someone else.
- A command line to get or paste a snippet from scripts.
- An optional paste action that rewrites text with a local AI model, off by default and never online.

Have an idea? Open an issue.

## Known limits

Snipdeck 1.0.0 is honest about what it does not do yet.

- **Start with Windows and the right-click menu always open your usual library.** A copy started with `--data-dir`
  shows both switches off until you switch them in its own Settings, even if an earlier version added the entries for
  it: switch one on, then off, to remove its entry.
- **Menus are clipped at the window edge.** A menu or popup cannot draw outside its own window (Slint 1.18.1),
  so one opened near the edge of the Panel or a dialog can be cut off. Move the window away from the screen edge or scroll the menu.
- **Dropdown lists are clipped at the window edge, except on Windows.** Slint 1.18.1 draws a list inside its own
  window. On Windows every dropdown opens its list in a window of its own, so it can pass the edge; that is
  unverified on a real PC. Elsewhere, and in the menus above, move or enlarge the window.
- **A screen reader lands on a list but not on its current row.** In the Panel and Main lists the reader's
  focus stays on the list, which reads the current row's title as its value; the row gets no reader focus, so its
  other details are not read (Slint 1.18.1 cannot hand focus to a virtualised row). A dropdown's list is a second
  window that a reader may not tie to its field, and Narrator is unverified there.
- **Dialogs read as windows.** Slint has no dialog role, so editors and managers are announced as windows, and
  tooltips are announced only when you open the help popup by click or key.
- **Windows is partly checked.** Paste into other programs, hotkeys, the tray, IME input, scaling, high contrast
  and Windows Hello were built to Microsoft's documentation and tested on Linux and in part on Windows 11.
  Windows 10 is untested.
- **Not code-signed.** SmartScreen asks you to confirm Setup and the portable launcher.
- **Locking the PC loses an unsaved Sensitive draft.** No plain text is kept anywhere, so Win+L or sleep drops
  a draft open in a Sensitive editor.
- **No recovery without your key.** If Windows loses the key that protects your Sensitive items, or you forget the
  master password, they cannot be read. Titles, tags and search text are not encrypted.
- **Edits wait while a large import or restore is written.** The window stays responsive and shows the library as it was; an edit made meanwhile is refused with "Not saved" and stays in its editor.

More in the [user guide](https://github.com/Braydenh563/Snipdeck/blob/main/docs/user-guide.md#known-limits) and [`docs/troubleshooting.md`](https://github.com/Braydenh563/Snipdeck/blob/main/docs/troubleshooting.md).

## Building from source

You need the stable Rust toolchain (`rust-toolchain.toml` selects stable) and, on Windows, Visual Studio
Build Tools. Then:

```
cargo run -p snipdeck-app -- --demo      # try the app with sample data
cargo build --release -p snipdeck-app
cargo test --workspace --locked
```

`scripts/gate.sh` runs the same fast checks as CI. [`CONTRIBUTING.md`](https://github.com/Braydenh563/Snipdeck/blob/main/CONTRIBUTING.md) and
[`docs/development.md`](https://github.com/Braydenh563/Snipdeck/blob/main/docs/development.md) have the full steps.

## Help and contributing

- Something wrong? Start with [Troubleshooting](https://github.com/Braydenh563/Snipdeck/blob/main/docs/troubleshooting.md), or run `Snipdeck.bat doctor`.
- Build from source, run the tests and send a change: [`CONTRIBUTING.md`](https://github.com/Braydenh563/Snipdeck/blob/main/CONTRIBUTING.md).
- What changed: [`CHANGELOG.md`](CHANGELOG.md). Report a vulnerability as [`SECURITY.md`](https://github.com/Braydenh563/Snipdeck/blob/main/SECURITY.md) describes.
- Everyone taking part follows the [Code of Conduct](https://github.com/Braydenh563/Snipdeck/blob/main/CODE_OF_CONDUCT.md).
