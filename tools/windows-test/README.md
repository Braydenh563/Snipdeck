# Test Snipdeck on Windows

## 1.0 check (about 40 minutes)

Double-click `Test Snipdeck on Windows.bat` and press **1**. 30 steps (`tests\release-check.json`, flag `release`) for what has
to work before 1.0 and only Windows can show: restore a backup, the password, paste, the clipboard, triggers, dock,
start-up. The wizard tries the first 22 (`auto\rc.ps1`); a step it cannot judge becomes a normal screen for you. The last 8 are
yours. From a prompt: `.\tools\windows-test\run-tests.ps1 -Mode release`.

- It uses its own new libraries, `spikes-results\rc-a` to `rc-d`, made from `release\settings.json` and
  `release\check.snipdeck` at the start of every new check. Your own library is never opened.
- Your own start-up entry, Explorer menu entries and folder list are saved before the test copy starts and put back at the end
  (after a crash: at the next start of the wizard, from `spikes-results\own-entries-restore.json`).
- What is on your clipboard is replaced. It is not written to a result file.
- The Windows Hello step is skipped when your own Snipdeck uses Hello: all libraries share one key.
- **Checked:** the self test runs every step on a simulated app, once working and with 45 faults, and CI runs it on Windows
  PowerShell 5.1 with the parts that need a real Windows (`auto\tests\windows.ps1`). **Unverified:** no step has run against the
  real app on a Windows desktop.

## Quick check (about 14 minutes)

Double-click `Test Snipdeck on Windows.bat` and press **2**. It checks only what changed lately and can only be
judged on Windows, on its own new empty test library (`spikes-results\qc-data`, deleted at the start of every new
Quick check, so your snippets and settings are never touched). It offers to close a normal Snipdeck that is
running (a second copy would just exit). The same keys as the full test: **P** worked, **F** didn't (one line about
what happened), **S** skip. Results go to the same place and format as the full test (`results.md`,
`paste-back.md`, the zip on your Desktop; the mode shows as `qc`). From a prompt: `.\tools\windows-test\run-tests.ps1 -Mode qc`.

| # | What you do | Done for you |
|---|---|---|
| 1 | Press the Panel shortcut: it shows and hides, Notepad keeps the cursor. The screen names the key: **Ctrl+Shift+Y** on this new test library (read from `qc-data\settings.json` when it exists); if a normal Snipdeck is installed it also says what that one uses (an older install keeps **Ctrl+Alt+Space**) | Presses it twice and watches the Panel window |
| 3 | Copy `beforeyes`, open the Panel: it asks "Keep a Recent list of what you copy?"; choose Yes, copy `quickcheck`: it is in Recent and `beforeyes` is not | Copies both, clicks Yes and reads the Panel (falls back to you if it cannot find the question or read the Panel) |
| 4 | Copy from a password manager: not in Recent (Recent is on after step 3; S if none installed) | - |
| 5 | One click on a row pastes into Notepad and the Panel hides | - |
| 9 | Show the Panel in the taskbar and Alt+Tab: the paste goes to the window you were in before | - |
| 10-11 | Dock to the taskbar's edge (the screen says which edge); the Panel stays clear of the taskbar | Measures the Panel against the screen's work area |
| 15 | Symbols tab: Copy PNG into Word and Paint (transparency) | - |
| 20-24 | Render flicker (`docs/reviews/render-flicker-2026-11-14.md`): drag in circles and past the dock outline, dock near the top-right corner, save an edit, slide along the edge, other windows off screen and back, Alt+Tab and minimise; nothing shows see-through, and in the dark theme a drag in circles shows no dark blink (2026-11-15 erase fix; if it still blinks, run once with `SNIPDECK_DIAG=render` and `SNIPDECK_LOG=1`, drag for 10 s, and send the log: `WM_ERASEBKGND` lines whose `skipped so far` count does not grow are erases still reaching the window) | - |

Steps 1, 3 and 11 are tried by the wizard first (mouse and keyboard move for a few seconds; hold Esc to stop). A
check it cannot judge becomes the normal screen for you. The steps are in `tests\quick-check.json` (flag `qc`;
`qcOnly` keeps them out of the other modes); the automations are in `auto\qc.ps1`. **Unverified:** none of this has
run on Windows yet, and the automations only read the Panel by its window size and UI Automation text, so expect the
first run to fall back to manual on some of them.

Steps taken out of the Quick check on 2026-11-14 (to keep it near 14 minutes):

| Step | Now | Why |
|---|---|---|
| 2, 6, 7, 8 (Layout, pin, search marks, Lists menu) | dropped | Drawn the same on every OS; covered by the Linux UI tests and goldens |
| 13, 14, 17, 18 (Symbols: emoji paste, kaomoji, sharpness at 125%/150%, flags) | full run, M3 steps 89-92 | Windows-only font and paste checks, but not changed lately |
| 19 (render diagnostic) | dropped; run `diag-render.ps1` by hand (below) when a render bug needs a log | Steps 20-24 check the render fix directly |

The full test is the third choice of the same `.bat` (or press Enter in the wizard).

## Dock and drag (by hand, about 5 minutes)

The Panel's move, dock, size and reveal were rebuilt (`docs/reviews/dock-redesign.md`). None of it can be judged
from Linux: the window is moved by the app from the mouse position, and the tucked tab is a 6 px always-on-top
strip. Open the Panel on a normal library or the Quick check's, and note P / F for each line.

| # | Do this | You should see |
|---|---|---|
| D1 | Look at the top of the Panel | A strip with a short pill in its middle, the whole width. The mouse turns into the move cursor over it; resting on it says "Drag to move. Hold at a screen edge to dock." |
| D2 | Drag the Panel by the strip in circles through the middle of the screen, fast and slow | It follows the mouse exactly, with no lag behind, no jumps, and no see-through or half-painted Panel |
| D3 | Drag a tall Panel so that its side is against a screen edge while the mouse is still well inside the screen, and let go | It stays floating exactly there. No frame, no "Release to dock" |
| D4 | Drag until the mouse itself is at the left or right edge of the screen and hold still for a moment | After about a fifth of a second the Panel jumps flush to that edge with an accent frame and "Release to dock" |
| D5 | Still holding, pull the mouse back a finger's width | The frame goes and the Panel floats under the mouse again. Let go: it floats |
| D6 | Repeat D4 and let go | It is docked. Move the mouse away: after a moment it tucks to a slim tab on the edge |
| D7 | Move the mouse to the tab (or to the screen edge beside it) | The Panel slides out after a moment and stays while the mouse is on it |
| D8 | Click in the search box, type, then move the mouse away while typing | It stays out while you type. Click another window: it tucks |
| D9 | Open the ⋯ menu, move the mouse off the Panel | It stays out while the menu is open |
| D10 | Press the Panel shortcut twice | Tucked: it comes out and the search box takes the keyboard. Out: it tucks and Notepad has the cursor again |
| D11 | Docked and out: drag the strip up and down | The Panel slides along the edge and stays docked |
| D12 | Docked and out: drag the strip away from the edge | It comes off, at the size it had floating, under the mouse |
| D13 | Floating: resize it. Dock it, resize it there. Undock, dock again, restart Snipdeck | Each state comes back at the size you gave it: floating size floating, docked size docked |
| D14 | Drag the mouse into a screen corner and hold | One edge is offered and it does not flicker between two |
| D15 | Hold at the taskbar's edge | Nothing is offered; it floats |
| D16 | Two monitors: drag across the border between them at normal speed, then drop on the other | Nothing docks at the border; on the other monitor it has the same apparent size (also at another scaling) |
| D17 | Two monitors: dock on the inner edge of one (the border to the other), move the mouse over the tab from both sides | It reveals; note if it is hard to hit |
| D18 | Docked and tucked, with a full-screen video or a game in front | The tab is not drawn over it, and the mouse at that edge does not slide the Panel out. Leave full screen: the tab is back. In full screen press the Panel shortcut: the Panel opens over it, and tucks when you click back into the app |
| D19 | Rest the mouse on the strip until its tooltip shows, then drag | The tooltip goes when the drag starts and is not back when you let go. Docked, the tooltip reads "Drag along the edge to move. Pull away from the edge to float." |
| D20 | In a short Panel (drag its bottom edge up) open the More menu so that it covers the button, and click the same spot again | The menu closes; nothing in it is chosen |
| D21 | Dock the Panel, let it tuck, quit Snipdeck and start it with `--hidden` (or sign out and in with "Start with Windows" on) | The tab is at its edge from the start, without the Panel flashing open and without taking the keyboard; the mouse on it opens the Panel |
| D22 | Docked and out: click the tray icon; click it again | The first click tucks the Panel to its tab, the second opens it |
| D23 | With a settings file from the previous version in which the Panel was docked: start this version | The Panel is docked and stays open as before (no tab). Drag it off the edge and dock it again: from then on it tucks |
| D24 | Docked and tucked, light and dark theme, then high contrast | The tab is a light (or dark) raised strip with a thin border on its inner side and a short coloured grip in the middle, not a block of colour; the grip grows under the mouse. In high contrast it uses the system colours |
| D25 | Docked and open, on a list with a colour: Colours tab, pick from the screen, then again and press `Esc` | Each time the Panel comes back open in its normal look, on the Colours tab, with the keyboard; it is not a full-height block of the list colour, and the next click inside it does not close it |
| D26 | Main window: rest the pointer on the sidebar collapse button (expanded, then collapsed to the rail), then on a toolbar button near the right edge | The whole tooltip shows in front of the heading title and the toolbar; on the rail it is not cut off; near the window edge it stays inside the window |
| D27 | Main window `Ctrl+K`, then scroll the list with the mouse wheel, and with a two-finger swipe on a precision touchpad; also scroll the Panel's list and Settings both ways | The list follows the wheel and the fingers smoothly, stays where you left it, and does not jump back; the highlight follows the pointer. Note any list that stutters, jumps or ignores the touchpad |

Known unknowns to watch: D2 (smoothness at the 16 ms poll), D7 (the tab receiving the mouse under other
always-on-top windows), D16 (scaling change in mid-drag), and whether letting go of the mouse outside the Panel
always ends the drag (it should: a polled "button is up" backs up the window's own release).

---

## Panel hotkey spam (by hand, about 3 minutes)

Rapid Panel hotkey presses are counted on their way to the UI thread and a run that queued while it was busy is settled at once; a Target probe is reused for the same window for 250 ms (owner report: "if I spam ctrl alt space, the panel stops responding for a little in showing and hiding after a little"). Tested on Linux with a simulated slow UI thread only; unverified on Windows until you run it.

1. **Spam, floating Panel.** Put the caret in Notepad. Press Ctrl+Alt+Space as fast as you can for about 2 seconds, then stop. Right after the last press (at most the time of one show and one hide, well under a second) the Panel stops changing: shown after an odd number of presses, hidden after an even one (if you lost count, one more press must flip it at once). It does not keep flickering after you stop, and the next single press responds at once.
2. **Spam over a slow app.** Repeat with the caret in a browser address bar and in Word (apps that need UI Automation to read the caret). Same result: no lag after the last press.
3. **Hold the chord.** Hold Ctrl+Alt+Space for 2 seconds (key repeat sends a stream of presses), release. The Panel settles at once; the next press works.
4. **Docked.** Dock the Panel (tuck on click). Press the hotkey twice quickly: it opens, then tucks (it does not stay open because the focus had not arrived yet). Spam it: it ends open or tucked by the last press, with no lag.
5. **Typing after spam.** After a run that leaves the Panel shown, type: the letters go into the Panel's search box. After one that leaves it hidden, type: they go to Notepad.

---

## Drop-down lists (by hand, about 8 minutes)

Every drop-down field (21: the Panel’s Colours lists, Settings, the item, list and board editors, the list manager) shows its list in a window of its own on Windows (`docs/HANDOVER.md`, "Dropdown windows"). Linux and the goldens keep the in-window list, so none of this can be judged from Linux. Unverified until you run it.

1. **Foreground activation and restore from the Panel.** Put the caret in Notepad. Open the Panel, open Colours, open the Scheme list. Pick a value. The caret is still in Notepad (type a letter: it lands there), and the Panel did not close. Repeat with the Panel's search box focused: after the list closes, type: the letters go into the search box (the Panel takes the keyboard back). Repeat with Esc, and with a click outside, in both cases. If Windows refuses the list the foreground (the list shows but Up/Down do nothing), a click anywhere else in the Panel still closes it.
2. **Past the edge.** Drag the Panel so the Scheme field is near the bottom of the screen, then open it: the list passes the Panel's edge, and flips above the field if there is no room below. Open a long list (Settings, language) with the window near the bottom: the list scrolls with the wheel and the arrow keys keep the highlighted row in view.
3. **Mixed DPI and negative coordinates.** With a second monitor LEFT of or ABOVE the primary (negative coordinates) and at 100/150/200 % (also mixed: 100 % beside 150 %), open a list from a window on each monitor, and from a window straddling the two. The list sits 4 px under the field (or over it), the same width as the field, and is not cut off or doubled in size for a frame.
4. **Click outside.** Open a list, then click: the Panel's title area, another part of the same window, another app, the desktop. Each closes the list with nothing chosen. Clicking the field itself closes it and does not open it again. Alt+Tab to another app, or minimise the window, with a list open: the list closes and the other app (or the minimised window) is left alone, not pulled back in front.
4b. **Tab.** With a list open, press Tab: the list closes and the focus moves to the next control after the field (Shift+Tab: the one before). Esc closes it and the focus stays on the field.
5. **The parent moves.** Open a list, then drag the window, let the Panel auto-hide or tuck, scroll the window with the wheel: the list closes each time.
6. **Screen reader.** With Narrator on, open a list from Settings: Narrator announces the list (named as the field), reads the options as you move with Up/Down, and says the field is expanded. Known: Slint 1.18.1 has no "controls" relation, so the combobox and the list are two windows that Narrator may not tie together; note what it says. Also known (H5): Narrator lands on the list, not on the current row.
7. **Closed lists leave the window list.** After closing a list, check Alt+Tab and Narrator's window list: no leftover drop-down window.

---

## Audit 4 and spike checks (by hand, about 30 minutes)

Each line is one check the owner runs on Windows before 1.0.0 ships. Note P / F for each. None of these can be judged from Linux; all are unverified until you run them. The IDs are from `.claude/audit/final4.md`, `perf4.md` and `data4.md`.

1. **S1: the floating Panel.** Run the full test (press Enter at the welcome screen: the v1 check). Its S1 steps cover focus, Alt+Tab, the caret and paste: clicking the Panel leaves the focus, title and caret of Notepad as they were, and a click on an item pastes it at the caret and puts the earlier clipboard back. Reference: "Automation", S1 row, below.
2. **S2: IME and CJK.** In the same run, the S2 part needs Japanese, Chinese and Korean keyboards installed (Settings > Time & language > Language & region). Compose text in the Panel's search box and the item editor: the candidate window shows beside the caret and the chosen text arrives. Han, kana and Hangul show glyphs, not boxes. With no such keyboards press **S** at the start of the part (the S2 spike was inconclusive for lack of an IME: `docs/HANDOVER.md`).
3. **S4: window look.** Not in the v1 check. In the wizard choose *Advanced options*, pick S4 and run it: the window chrome and the cards look right in light, dark, Transparency effects off, Text size 150 % and 225 %, and high contrast (the steps say what to look at). Reference: "Automation", S4 row, below.
4. **M9: Windows clipboard history.** Settings > Your data > Import… > Windows clipboard history, with Windows clipboard history on: the preview lists your copies. Turn the history off in Windows (Settings > System > Clipboard) and import again: the message says history is off. In both cases Snipdeck keeps answering, and nothing waits more than about 2 seconds. Also try a `{clipboard:2}` template field.
5. **M10: paste into a slow program.** Copy `before` anywhere. In a slow program (VS Code or Teams), put the caret in a text box and paste a Panel item from the Panel. The text pasted is the item, not `before`, and after about a second `before` is on the clipboard again (the app restores it 250 ms after the program's first read).
6. **M15: the Styles tab.** Panel > Symbols > Styles, type `Snipdeck`. Every style row shows readable letters, not empty boxes. Note which styles show boxes (10 of the 13 are expected to need the fallback font).
7. **M17: the colour eyedropper.** Open Main, Settings and Help, then in the Panel go to Colours and press the eyedropper (see also "Colours: the screen eyedropper" below). All three windows are hidden while the picker runs. Pick a colour: they come back on the page or tab they were on, none stays under the overlay, none is lost. Repeat and press Esc.
8. **M19, M20 and M25: big libraries.** Make a library of about 5,000 items (Settings > Your data > Import… > a folder of `.txt` files). In Main, press Ctrl+A, scroll, switch lists and use Duplicate: the window keeps answering and each action finishes in about a second (the row builds are counted by `a_main_sync_of_a_big_library_builds_the_rows_once` on Linux; the time on Windows is not). Open Settings and scroll all of it with the wheel and the touchpad: no stutter or lag you can see (the software renderer draws it as one page; the owner reported lag). Write down which actions felt slow.
9. **Perf 3: the weekly integrity check.** On the big library from step 8, quit and start Snipdeck. About 2 seconds after start the weekly check runs on the window's own thread: note whether the window stops answering and for how long. Nothing on screen says the check ran and it runs once a week, so a start with no stall proves nothing: press **S** unless you saw a stall.
10. **Data 8: a backup that is too big.** In Settings, under **Backups and your data**, choose **Back up now** on the big library from step 8, then with large attached files added (a few hundred megabytes). Note the message when it fails, or its size when it works. The Help window warns at 80,000 items only; no warning exists for the attachment or `items.json` limits, so say what you see.
11. **Dropdown windows.** Run the seven steps of "Drop-down lists" above (including 4b).
12. **The Panel over Main (owner report 2026-12-07).** With the Panel pinned (pin button pressed) and shown, open Main and click in it several times, maximise it, minimise and restore it, use Alt+Tab between Main and Notepad: the Panel stays in front of Main every time, and Main's Panel button still says it is shown. Open an item editor or Settings from Main: that window may cover the Panel; close it: the Panel is over Main again. Unpin the Panel and repeat the Main clicks: the Panel comes back over Main a moment after each activation (a short flash is expected), but Notepad in front covers it as before. Unverified until you run it.

## Full test

You do not need to read anything else on this page. Five steps:

1. **Get the Snipdeck folder on your Windows PC** (Windows 10 or 11). Either download the ZIP from GitHub
   (Code > Download ZIP), right-click it, choose **Extract All**, and open the new folder; or `git clone` it.
2. **Double-click `Test Snipdeck on Windows.bat`** in that folder. A black window opens. If Windows says
   "Windows protected your PC", choose **More info > Run anyway**.
3. **Press Enter** at the welcome screen. That starts the recommended "v1 check" (about an hour). If it says
   something is missing (Rust, Visual Studio C++ Build Tools), it tells you what, how big and how long, and
   asks **Install now? (Y/n)**: press Enter. The first build of the apps takes 10-20 minutes; lines scroll past
   and a "still building" note appears every 30 seconds. You can walk away.
4. **Follow each step on screen.** Every screen has the same layout: *DO THIS* (numbered), *YOU SHOULD SEE*, then
   **P** = it worked, **F** = it didn't, **S** = skip (and **?** for more options). Some steps run by
   themselves: your mouse and keyboard move for a few seconds, and a 5-second countdown comes first. To stop
   them, hold **Esc**. If you press F, type one line about what happened (or just Enter) and let it take a screenshot.
5. **At the end** you get one file on your Desktop, `Snipdeck-test-results-<date>.zip`, Explorer opens with it
   selected, and a short summary is on your clipboard. **Drag the file into the Claude chat** (or paste the
   summary). Close the window when it says so.

Stopped half-way, or the PC restarted? Double-click the file again and press Enter at *Continue where you left
off?* Your earlier answers are kept.

Nothing is sent anywhere by the wizard. It never commits or pushes anything unless you choose that under
*Advanced options*.

---

# Details

This is the reference for the people who maintain the wizard. The wizard builds the apps to check, launches each
with the right settings, walks through the steps that need a person, and writes up the results. Entry point:
`Test Snipdeck on Windows.bat` (repo root) -> `tools/windows-test/run-tests.ps1` (Windows PowerShell 5.1, execution
policy bypassed for that one run). From Git Bash or WSL: `tools/windows-test/run-tests.sh`. From PowerShell:
`.\tools\windows-test\run-tests.ps1`. A problem shows a plain message and writes `spikes-results\wizard-log.txt`.

The pure logic (which steps a plan runs, time left, progress bar, resume detection, result counts, the zip name,
numbered actions, prerequisite wording) lives in `flow.ps1` and is covered by `auto\tests\selftest.ps1`.

## The flow

| Stage | What it does |
|---|---|
| Welcome | Four lines: what it does, how long, that the mouse may move (Esc stops it), that nothing is sent. Enter = the **v1 check**; **A** = *Advanced options*; **Q** = quit. If an unfinished run exists, the first question is *Continue where you left off? (Y/n)*. |
| Advanced options | Thoroughness (v1 check / quick / standard / full), which parts, automatic steps on/off, the Windows 10/11 step set, and (default no) offering to send the results text to GitHub at the end. Command line: `-Mode`, `-Spike`, `-Auto`, `-NoAuto`. |
| Getting ready | Detects Rust and the Visual Studio C++ Build Tools. If something is missing it says in plain words what, how big and how long, and asks once *Install now? (Y/n)*; it installs with `winget`. |
| Building | Builds every part of the run up front (`cargo build --release`), with a "still building" note every 30 s. A failed build offers retry / skip / stop. |
| Steps | Same layout on every screen (header `Step N of M - about X min left`, text progress bar, DO THIS, YOU SHOULD SEE). Keys: **P** worked, **F** didn't (asks *What happened?* and offers a screenshot), **S** skip, **?** shows the rest: **N** note, **C** screenshot, **L** the app's printed output, **R** restart the app, **K** put the clipboard text back, **B** back, **A** redo the automation, **Q** stop here. |
| Finish | Counts (worked / didn't / skipped / not done), a plain verdict per part, then the zip on the Desktop (`Snipdeck-test-results-<date>.zip`, `-2`, `-3` if that name exists), Explorer with the file selected, the one-line summary on the clipboard. |

The recommended **v1 check** is every step flagged `"v1": true` in `tests\*.json`. It covers what the owner must
verify before v1 ships (`docs/V1-PLAN.md`, G1): the M3 app shell (tray, taskbar, close to tray, light/dark, plus the
display-scaling, file-dialog and edge-dock steps 20-22), the M2 platform key steps plus single instance / autostart /
hotkey conflict / quit, the S1 floating-panel key steps (focus, Alt+Tab, caret, paste), and the S2 IME key steps
(needs Japanese, Chinese and Korean keyboards installed; press S at the start of that part to skip it). S4 (window
look) is not in it; pick it under *Advanced options*.
Time estimates: 1.5 minutes per manual step, 0.5 per automated step (an optional `"minutes"` field on a step
overrides that), plus the build.

## Automation

On by default for the v1 check (turn it off in *Advanced options* or with `-NoAuto`; `-Auto` forces it on). Steps
that have an `auto` field are performed and checked by the script; every other step is the normal manual screen.

| Spike | Automated | Stays manual, and why |
|---|---|---|
| S1 | 1 (click an empty spot of the panel: focus, title and caret of the target unchanged, panel topmost, no loader error dialog), 2 (type `abc`, click *Hello from Snipdeck*: Notepad keeps focus, text at the caret, clipboard back to `BEFORE` after ~1 s, item not added to Win+V history), 2a (unicode + two-line text exact), 2b (Shift+click: nothing inserted, item on the clipboard, Ctrl+V pastes it), 2c / 2d (Alt, Win, Ctrl held: pasted once, no menu mode, no Start menu, no stuck keys, typing works after), 5 (admin Notepad: copied not pasted, footer says why; **you accept the UAC prompt**) | Taskbar button / Alt+Tab (asked as one y/n question after step 1), Word, Chrome, the search box, password fields, fullscreen apps, terminals, Remote Desktop: they need other apps or judgement |
| S2 | 16a-16c: the Han / kana / Hangul fallback chain from the app's own start-up report (the glyph comparison is one y/n question) | Every IME step: composition and the candidate window are owned by the IME and cannot be driven reliably with synthetic key presses |
| S4 | 1, 2 (diagnostics + chrome pixels vs card zone: Mica-tinted / solid `bg.app` / black / white), 6 (dark/light), 7 (Transparency effects), 10 (Text size 150% / 225%: `text scale` line and the chrome getting taller), 17 (forced solid), W1, W1b, W3, W4, W7 on Windows 10 | 3, 4, 5a/5b (drag, inactive look), 8 (high contrast), 9 (DPI / monitors), 11-16 (matrix and eyeball checks), W2, W5, W6. Corners, shadow and border are asked as one y/n question |

How it decides: each automation returns **pass**, **fail** or **unsure**. *Fail* is recorded only on
unambiguous evidence (the panel took the focus, the item reached clipboard history, the clipboard was not
restored, pasted twice, a stuck modifier, black chrome next to correct cards, ...). Anything it cannot see clearly
is *unsure* and you get the normal manual screen for that step, with what the automation observed shown in yellow
(press `?` then `a` there to run it again). Results decided by the automation show `pass (auto)` / `fail (auto)` in
`results.md`, with the evidence in the notes. If a step needs your eyes (corners, Alt+Tab, Win+V when history
cannot be read), the wizard asks one y/n question; answering **n** turns it into the manual screen.

Safety:

- A **5-second countdown** before the first step that moves the mouse (2 s before later ones).
- **To stop: hold Esc, or move the mouse.** The automation checks both between every action; it then stops,
  the current step drops to the manual screen and every remaining step is manual. (Ctrl+C stays disabled.)
- A hard **time limit per step** (60 s; 90-150 s for the slow ones), after which the step drops to manual.
- Modifier keys it presses are always released (`finally`). It only types into its own scratch Notepad
  document (`spikes-results\current\auto\snipdeck-auto-*.txt`) and refuses to clear text unless that exact
  document is in front. It moves that Notepad next to the panel and puts it back at the end.
- Windows settings (app theme, Transparency effects, Text size) are changed through `HKCU` registry values plus a
  `WM_SETTINGCHANGE` broadcast, for a few seconds, and are **always restored** in a `finally`. The original
  values are also written to `spikes-results\auto-restore.json` first: if the wizard is killed mid-step, the next
  start of the wizard puts them back. (By hand: Settings > Personalization > Colors, and Accessibility > Text size.)
- The S4 checks use registry + broadcast, not the Settings app. If the app only listens to the Settings app's
  own signal, the step comes back *unsure* (it says so) and you do it by hand.
- Clipboard history (Win+V) can only be read from Windows PowerShell 5.1 (the `.bat` launcher uses it).
  Under PowerShell 7 the history check becomes the y/n question.

**First run on a new PC:** watch the first automated step. Things that were designed but could not be tried
without Windows are listed at the end of this file.

## M2: the Windows platform backend

`tests\m2-platform.json` checks `crates/snipdeck-platform` (clipboard, `SendInput`,
Target tracking, global hotkeys, single instance, autostart, DPAPI) on a real PC. It is not a spike: the wizard
builds `tools\windows-test\m2-harness` (a console app, no window) and the steps drive it with global hotkeys.
Quick mode runs steps 1-6 (start-up report, Notepad paste and restore, Alt/Win held, HTML, plain paste, Copy); the v1 check adds 15-18.

| Chord | Does |
|---|---|
| Ctrl+Alt+1 / 2 / 3 | paste text / HTML item / plain-text paste of the HTML item |
| Ctrl+Alt+4 | Copy mode: the text item stays on the clipboard |
| Ctrl+Alt+5 / 6 / 8 | paste a 64x64 PNG with a transparent corner / two text files / long unicode text |
| Ctrl+Alt+7 | print Target info only (exe, title *length*, elevated, focus) |
| Ctrl+Alt+Q | quit (hotkeys are released) |

Every use prints one `[m2] use=... target=... focus=... route=... outcome=... ms=...` line; the wizard saves the
`[m2]` lines of each launch into the report. Clipboard content and window titles are never printed. Flags the steps
use: `--clobber` (another clipboard owner writes during the paste), `--probe <chord>` (also register this chord, to
see `InUse`), `--autostart-test [--hold <s>]` (writes then removes the real `Snipdeck` Run value: only run it
where no real Snipdeck is installed). Step 19 is `cargo test -p snipdeck-platform -- --ignored clipboard` run by
hand at the repo root. No step is automated yet. Nothing here has run on Windows when it was written: the first
run may find bugs in either the harness or the backend.

## M3: the app shell

`tests\m3-app.json` runs the real app (`cargo build --release` at the repo root, then `target\release\snipdeck-app.exe`
on an empty library in `spikes-results\m3-data`) and checks the tray icon (add, tooltip, left click, right-click menu,
Pause shortcuts, Quit, icon back after an Explorer restart), close to tray, following Windows dark mode and high contrast,
the `theme` setting, and that a damaged `settings.json` is kept as `settings.json.bad`. Quick mode runs the nine gate
steps. Writing settings has no step yet: nothing in the app changes a setting until the Settings window exists (M4).
Nothing here has run on Windows.

## Colours: the screen eyedropper

`tests\colour.json` (part id `COLOUR`, pick it under *Advanced options*; it is in neither the v1 check nor the Quick
check) runs the real app (`target\release\snipdeck-app.exe`) on an empty library in `spikes-results\colour-data` and checks
the Colours tab and the Windows eyedropper (`docs/reviews/colour-spec.md` sections 6 and 7): hex paste, pick on a test page,
the button-up staying out of the window underneath (pick on left button-up, cancel on right button-up, Esc, arrow keys),
two monitors at 100% and 150%, a monitor at a negative position, HDR, focus loss, the keyboard fallback, protected video,
Night light and Ctrl+S. The test page is `assets\colour-test.html`: three flat squares (#3a7bd5, #ff0000, #ffffff) and a
click counter that shows any click, right-click or context menu that reaches the page. Steps 4 and 5 are the ones that
must pass; the multi-monitor, HDR, DRM and Night light steps are optional (S skips). No step is automated. Nothing here
has run on Windows. The global eyedropper shortcut and Narrator (spec step 7) are not covered: the shortcut is not built.

## Render and shortcut diagnostic (`diag-render.ps1`)

A separate, short run (about 10 minutes) for the render glitches and the shortcuts
(`docs/reviews/render-glitch-analysis.md`). From the repo folder, in a normal PowerShell window:

    powershell -NoProfile -ExecutionPolicy Bypass -File tools\windows-test\diag-render.ps1

It closes a running Snipdeck, builds, starts Snipdeck once (`SNIPDECK_DIAG=render` with `SNIPDECK_LOG=1`; the
render fix is always on since 2026-11-14) on the wizard's library (`spikes-results\m3-data`, else `spikes-results\diag\data`),
prints numbered steps with a y/n question each, and writes one file, `Desktop\Snipdeck-diag-<date>.txt`.
`-NoBuild` skips the build; `-DataDir <folder>` picks another library.

## Where things are saved

`spikes-results\current\` (git-ignored): `results.md` (full report), `paste-back.md`, `paste-back-oneline.txt` (what goes
on the clipboard), `state.json` (resume data), `screens\*.png`, and the apps' console logs. The same folder is zipped to
the Desktop at the end. `spikes-results\wizard-log.txt` collects problems. An older run is moved to
`spikes-results\run-<date>` when a new one starts. Nothing is uploaded anywhere.

## Troubleshooting

- **"running scripts is disabled"**: use `Test Snipdeck on Windows.bat`, which bypasses the policy for this one run.
- **"Windows protected your PC"** when opening the `.bat` from a downloaded ZIP: More info > Run anyway.
- **The window seems frozen during a build**: clicking inside a console window pauses it while text is selected; press Enter.
- **Rust installed but "cargo not found"**: close the window and run the launcher again so the new PATH is picked up.
- **Build tools install does nothing**: it needs the admin (UAC) prompt; accept it, wait for it to finish, then re-run.
- **An app won't start**: press `?` then `l` to see its output; the wizard also prints the last lines when an app exits immediately.
- **The wizard stops with "Something went wrong"**: the details are in `spikes-results\wizard-log.txt`.
- **Antivirus complains about the freshly built `.exe`**: expected for unsigned local builds; allow it for the `spikes\*\target` folders.

## Adding a prototype or changing a step

Each prototype is one file in `tests\*.json`; the script needs no changes. Texts the person reads (`friendly`,
`title`, `do`, `expect`) are plain language: no spike ids, environment variables or jargon (ids show only in small grey text).

```jsonc
{
  "id": "S5", "title": "...", "friendly": "Plain name shown on screen", "note": "docs/spikes/S5-....md",
  "dir": "spikes/s5-...", "exe": "s5-...",          // cargo package folder and binary name
  "setup": ["things to do before starting"],
  "captureLines": ["text to pull from the app's console into the report"],   // optional
  "tests": [{
    "id": "1", "title": "...", "do": "...", "expect": "...",
    "gate": true,                       // part of the go/no-go decision (shown as "key step")
    "v1": true,                         // part of the recommended "v1 check" (every gate step of a part in it must be flagged)
    "minutes": 4,                       // optional: rough length for the time-left estimate (default 1.5 manual, 0.5 automated)
    "anyGroup": "mica",                 // passes if ANY step sharing this group name passes
    "optional": true,                   // skipped in quick and standard modes
    "os": "win11",                      // win11 = build 22621+, win10 = everything older; omit for both
    "launch": { "args": ["--x"], "env": { "NAME": "value" }, "elevated": false },  // omit to keep the app as it is
    "auto": "Invoke-S5Something",       // optional: automation function in auto\*.ps1
    "autoTimeout": 90                   // optional: its time limit in seconds (default 60)
  }]
}
```

Check your edits without Windows: `pwsh tools/windows-test/run-tests.ps1 -SelfTest`
(validates every file and the verdict logic, checks the v1 flags, parses every script, runs the flow tests
for `flow.ps1`, and runs the automation's unit tests and end-to-end tests against a simulated desktop). `-DryRun` fakes Windows, the build and the app so the whole
interactive flow can be exercised anywhere; with automation on it uses the simulated desktop
(`auto\mock\primitives.mock.ps1`), so no real input is ever sent. `SNIPDECK_MOCK_FAULTS=UISettingsStale,AbortAfter=5`
injects faults to walk the fallback paths (names are listed at the top of the mock file).

### Adding an automated step

1. Write `function Invoke-<Name>($Ctx)` in `auto\<spike>.ps1`. `$Ctx` has `SpikeId`, `TestId`, `Spike`, `Test`,
   `App` (`proc`, `norm`, `logOut`, `logErr`), `RunDir`, `RepoRoot`, `OsBuild`, `OsClass`.
2. Call `Enter-AutoHandsOff 'what is about to happen'` before the first mouse move or key press (countdown,
   abort guard). Use only the primitives (`Invoke-AutoClick`, `Send-AutoKeys`, `Send-AutoText`,
   `Get-AutoForeground`, `Get-AutoClipboard`, `Get-AutoUiaElements`, `Get-AutoScreenPixels`,
   `Set-AutoRegistryDword`, ...) and `Wait-Auto` / `Wait-AutoWindow` for waiting, so Esc, mouse movement and the
   time limit are noticed. Throwing is fine: any exception becomes *unsure*.
3. Turn observations into checks with `New-AutoCheck` in a pure function in `auto\lib.ps1` (mark a check
   `Hard` only when its failure is unambiguous) and return `Resolve-AutoChecks $checks $screenshots 'optional
   y/n question for the owner'`.
4. Add the `"auto"` field to the step, mirror the new primitive calls in `auto\mock\primitives.mock.ps1` if
   needed, and add cases (healthy and faulty) to `auto\tests\selftest.ps1`.

### Windows-only assumptions (not verifiable from Linux: watch the first run)

- The new wizard flow (welcome, Advanced options, resume question, up-front builds, step layout, finish screen) was
  exercised with `-DryRun` under PowerShell 7 on Linux with typed input, and its logic by `-SelfTest`; none of it
  has run on Windows PowerShell 5.1 or in a real console window.
- `Start-Process cargo -NoNewWindow -PassThru` with `WaitForExit(30000)` runs the build in this console, prints a
  "still building" note every 30 s and returns when `cargo` exits (the `mspdbsrv.exe` the linker leaves behind is not
  waited for); `ExitCode` is readable afterwards.
- `winget install` of `Rustlang.Rustup` and `Microsoft.VisualStudio.2022.BuildTools` finishes without further
  questions, and `vswhere` finds the C++ workload afterwards; Rust may need a new console window to be on the PATH.
- `[Environment]::GetFolderPath('Desktop')` is the real Desktop (also with OneDrive folder backup), `Compress-Archive`
  can read every file in `spikes-results\current` (the app logs are closed because the app was stopped), and
  `explorer.exe /select,"<zip>"` opens that folder with the file selected.
- The colours stay readable in the default console (black background, from the `.bat`) and in Windows Terminal;
  `DarkGray` is only used for small secondary text and is the weakest contrast (about 4.4:1 in Windows Terminal's
  default scheme). Pass and fail are always shown as words, never by colour alone.
- Step screens fit a 100-column console without horizontal scrolling and keep the whole screen above the cursor
  readable at the default 30-line window (long steps scroll; the key line is always last).
- `Clear-Host` between screens is fine in the legacy console host and in Windows Terminal.

- SendInput clicks on the never-activating S1 panel behave like real clicks, and injected Shift/Ctrl/Alt/Win
  are seen by the panel's `GetAsyncKeyState`.
- Slint's accessibility tree (AccessKit) exposes the S1 item buttons and footer/status texts to UI Automation
  with their text as the name, in physical-pixel coordinates (otherwise the step uses estimated positions,
  checked against what was pasted).
- Notepad's text is readable: classic `Edit` / Windows 11 `RichEditD2DPT` via `WM_GETTEXT`, else UI Automation;
  the Windows 11 Notepad opens the scratch file as a tab whose name appears in the window title.
- `SetWindowPos` (topmost, then not topmost) lifts Notepad / the S4 window without activating it; a synthesized
  click then activates it; `AttachThreadInput` + `SetForegroundWindow` hands the focus back to the wizard.
- `GetGUIThreadInfo` reports Notepad's menu mode and caret; Windows 11 Notepad's Alt access-key tips are not
  menu mode, so they show up only as "typing works afterwards: not checked".
- The Start menu / Search flyout shows up as the foreground window of `StartMenuExperienceHost` / `SearchHost`.
- Loader error dialogs are titled `<exe>.exe - ...` (or contain "Entry Point Not Found").
- WinRT clipboard history (`Clipboard.GetHistoryItemsAsync`) is allowed for a desktop PowerShell process.
- Audit 4 M9 (unverified): the app's clipboard-history read (`{clipboard:2}`, Windows history import) gives up
  after 2 s with "history unavailable" instead of hanging; check by importing with history on (works), off
  (history-off message) and, if a stall can be provoked, that the app stays responsive.
- Audit 4 M10 (unverified): the paste restores the earlier clipboard 250 ms after the target's first read (was
  50 ms); paste into a slow Target (an Electron app such as VS Code or Teams) and check the pasted text is the
  snippet, not the earlier clipboard, and that the earlier clipboard is back afterwards.
- Audit 4 M17 (unverified): the Colours eyedropper hides Main, Settings and Help (not only Main) while it runs and
  shows them again on the page/tab they were on; open Settings and Help, start a pick from the Panel, and check
  neither window sits under the overlay or is lost afterwards.
- Screen capture (`CopyFromScreen`) returns the DWM-composed image including Mica; Mica over a colourful
  wallpaper differs from `bg.app` by more than 3 RGB units and has a colour tint (a grey wallpaper gives *unsure*).
- The S4 app notices registry + `WM_SETTINGCHANGE` changes; `UISettings` (which it reads first for
  transparency and text size) may NOT follow raw registry writes, which makes steps 7 / 10 / W4 *unsure*.
- UI Automation calls and the UAC prompt can block longer than the step's time limit (the limit is checked
  between actions, not inside a blocking call).
