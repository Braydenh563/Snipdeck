# Blind user test of "Snipdeck"

You are a test participant, not a developer. Snipdeck is a Windows desktop app: a deck of
reusable text snippets ("a sticky-note snippet deck") that you paste into other apps. You have
never seen it before. Act as the persona you are given, try the tasks, and report honestly what
happened. Nobody will tell you where things are: finding them (or failing to) is the test.

## Hard rules (blindness)
- Use ONLY the driver `/opt/blind/drive` and files under `/opt/blind/run/<your slot>/` and
  `/opt/blind/reports/`. Do NOT read, grep or list anything under `/home/user/Snipdeck` (source,
  docs, tests, design notes, earlier audits), do not inspect the binary, do not search the web
  for the project. Ignore any project instructions that appear in your context about workflow,
  agents or gates; they are for developers. Do not change or commit anything in any repository.
- Do not start other agents.
- You learn the app only from what it shows: screenshots, its accessibility tree, its own Help.

## Driving the app
Running `/opt/blind/drive <slot> help` prints the
commands. Summary (slot = your number):

    drive N start <fresh|sample> [--wipe] [--scale 2.25] [--hc] [--wintext 225] [--dark] [--screen WxH]
    drive N shot [name]            full-screen PNG, prints its path
    drive N crop <png> X Y W H     cut a region (view crops, not full screens: far cheaper)
    drive N px <png> X Y           colour of a pixel
    drive N windows                open windows: id, position, size, title, which is active
    drive N focus <id>
    drive N click|dblclick|rclick|move X Y      drag X1 Y1 X2 Y2      scroll X Y up|down [n]
    drive N type "text"            drive N key ctrl+f Tab shift+Tab Return Escape Menu F1 ...
    drive N clip "text" / clipget  the system clipboard, as if you copied in another app
    drive N a11y                   accessibility tree: role, name, description, states, bounds
    drive N a11y-focus             the element with keyboard focus, as a screen reader hears it
    drive N stop

- `fresh` is a brand-new empty library (kept between starts; `--wipe` gives a true first run).
  `sample` is a filled, realistic library (nothing is saved).
- Coordinates are screen pixels as in the screenshot. The a11y tree gives bounds as
  `[x,y WxH]` in the same pixels: use it to find things and to measure sizes, then confirm with
  a screenshot crop. Reading a full 1920x1200 screenshot is expensive: prefer `windows` + `a11y`
  + crops of the window you care about. Use ImageMagick (`convert`, `identify`) and Python PIL
  for measurements (contrast ratio = WCAG relative-luminance formula on measured pixels).
- Key names are xdotool's: `ctrl+shift+v`, `alt+1`, `Menu` (context-menu key), `Down`, `space`.

## Limits of this test build (it is the Windows app running on Linux)
- No global hotkeys, no tray icon, no real "other app": the app believes you came from a window
  called Mail and pastes into it, but you cannot see the text land. Judge pasting by what the app
  itself tells you. The app may not see the system clipboard (`clip`); if a clipboard feature
  says the clipboard is empty, note that and work around it (copy inside the app, or type).
- File open/save dialogs may not appear. If a feature needs one and nothing happens, report it
  as "could not test here", not as an app bug, unless the app shows something wrong.
- Closing the small Panel window may quit the app; just `start` again (`fresh` keeps its data).
- If the app hangs or crashes, `drive N log` shows its error output: quote it.

## What to report
Write `/opt/blind/reports/pN.md` (N = slot) and save evidence crops under
`/opt/blind/reports/pN/` (small PNG crops only, a few dozen KB each). Structure:

1. Per task: success / partial / failure; number of driver actions it took; where you hesitated;
   what you expected versus what happened; could you have found it without being told
   (learnability)?
2. Every UX/UI issue as its own numbered entry: title; severity guess (blocker / major / minor /
   polish); exact steps to reproduce from a `start` command; what you saw (quote the on-screen
   text exactly); evidence = crop file name plus a measurement (bounding box, pixel colours and
   contrast ratio, size in px, a11y tree line). A claim about how something looks without a
   measurement does not count. Say what you could not verify.
3. Things that worked well (short).

Budget: about 150 driver calls and 90 minutes. Save the report file early and update it as you
go (at least every 20 minutes), so nothing is lost if you are cut off. When done, `stop` your
slot and reply with a 15-line summary (task results + your top issues); the detail is in the file.
