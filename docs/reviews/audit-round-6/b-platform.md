# Platform audit (suite B), snapshot e370ee2

Everything here was only read: no build, no test, no Windows. Every finding is marked **needs Windows** for the
live behaviour; the code path itself is read end to end. API contracts were checked on Microsoft Learn where a
link or quote is given. Paths are under `crates/`.

Count: critical 0, high 0, medium 5, low 6. F1 to F8 are from the first pass; F9 (medium), F10 and F11 (low) from the
second, which read everything the first had left open. Section 2b settles monitor unplug, DPI change and Explorer restart.

## 1. Coverage

| File or flow | Read | Not read, why |
|---|---|---|
| `snipdeck-platform/src/windows/`: clipboard, keyboard, typing_hook, target, hidden_window, hotkey, tray, single_instance, eyedrop (non-test), exception, data_record, shell_open, message_box | whole (the `use` heads skipped) | |
| `windows/`: window_style, system_look, file_dialog, autostart, dpapi, erase, edge_reset, clipboard_history, app_description, update_region, regional | whole, non-test | |
| `pipeline.rs`, `keys.rs`, `typing.rs`, `win_formats.rs`, `clipboard_watch.rs`, `hotkey_table.rs`, `tray_timing.rs`, `explorer_menu.rs` | code, few tests | |
| `win_logic.rs` | whole, non-test (second pass) | |
| `snipdeck-shell/src/*` | whole | |
| app: typing_worker, usecase (60-560), selection (1-330), trigger_ctl (130-492), use_ctl (1050-1470, 1700-1740), session_end, screen_clip, host, platform (Windows half), repaint, key_provider, main (90-1500) | as given | other parts of use_ctl belong to other areas |
| `native_window.rs` | whole, non-test; z-order compared with winit 0.30.13 source (second pass) | the live order needs Windows |
| portable `eyedrop.rs`, `chord.rs`, portable `tray.rs`, `handover.rs` | whole, non-test (second pass) | |
| `windows/`: dpi, dwm, strip_region, package, hello, explorer_menu, screen, console, dll_search; `route.rs`; app `frame.rs` | whole, non-test (second pass) | |
| app `diag.rs`, `windows/paint_diag.rs` | whole, non-test (second pass) | only runs with `SNIPDECK_DIAG=render` |
| `packaging/inno/snipdeck.iss` | whole, `[Code]` included (second pass) | never compiled or run |
| app: `controller/dock_ctl.rs` 60-670, `controller/panel.rs` 840-1175, `controller.rs` 1310-1400, `main.rs` 1128-1400, `placement/platform.rs` (`monitor_under`) | for the window-placement question (second pass) | the rest belongs to other areas |
| winit 0.30.13 `event_loop.rs`: `WM_DPICHANGED`, `WM_WINDOWPOSCHANGED`, `TaskbarCreated`; `set_skip_taskbar` | those parts (second pass) | |

Flows followed across crates: typed code -> expansion -> paste -> restore; hotkey paste; template with key stops and
caret move; capture selection; copy seen by Recent; screen clip; sleep/resume/lock; second start; log-off and quit;
Explorer verb; monitor unplugged, resolution change, scale change, Explorer restart (second pass).

## 2. Findings

### F1. [medium: grave result, narrow window] The last "is the right window in front?" check comes before a wait of up to 1 s, not after it
- **Where:** `snipdeck-platform/src/pipeline.rs:331` (`proceed`), `:347` (`held_after_release`, body `:368`, cap `:26`),
  `:349` (`send`). Same shape in `snipdeck-app/src/selection.rs:125-134` (`Stage::Releasing`, no foreground check at all).
- **Steps (paste):** set a paste hotkey with Alt (or type a trigger in Notepad and press Alt+Tab at once, before the
  keys go out). `proceed` passes because the foreground has not changed yet; for uses that were not typed it is always
  true (`use_ctl.rs:1427`). `held_after_release` now waits because Alt is down. Tap Tab, release Alt.
- **Happens:** the wait ends on exactly the event that brings the other window forward. The Backspaces of the trigger
  and Ctrl+V go to that window: up to a trigger's length of the user's text is deleted there and the item, which may be
  sensitive, is pasted there. For capture (default `Ctrl+Alt+C`, so the wait is always entered) Ctrl+C goes to the new
  window; in a console that interrupts the running program.
- **Should:** nothing is sent, the clipboard goes back, `Superseded` is reported.
- **Why the planned fixes do not cover it:** `pr-leftovers-template-foreground-failopen` and
  `critic-queued-use-wrong-window-or-skipped` tighten the check that runs *before* this wait. A stricter check at the
  same place still passes.
- **Why no test catches it:** the pipeline tests keep `proceed` constant, or flip it before the call; none flips it
  while `FakeKeyboard` still reports Alt.
- **Tried to disprove:** the typed-key guard does not help (a bare Alt makes no `TypedEvent`, and with Alt+Tab the
  change is seen only by the foreground check). With the switcher *visible* before line 331 the check does fail, so the
  exposed interval is only from line 331 to the release of Alt. That is why this is not rated high.
- **Fix (S):** move `held_after_release` above the `proceed` check (it needs nothing from the clipboard state), and
  give `proceed` for untyped uses the "same window as at the start" test. In `selection.rs` remember the window at the
  start and compare it before `send`.
- **Test that fails today:** `FakeKeyboard` holds Alt for three polls; `proceed` answers true until Alt is released,
  then false; expect `Err(Superseded)`, no events sent, clipboard restored.
- Needs Windows: how long the interval is in practice.

### F2. [medium] Backspace, Left, Tab and Enter are sent without looking at held Ctrl, Shift or Alt
- **Where:** `pipeline.rs:346-348`: `backspaces(erase)` is put in front of `paste_sequence(held, ..)`, which is the
  part that masks and releases held modifiers. `snipdeck-app/src/usecase.rs:411-423`: `Left` x n for the `{cursor}`
  position. `usecase.rs:523-526`: Backspaces plus Tab/Enter stops of a template. `win_logic::expand` only maps a
  modifier to its left/right key, it does not neutralise anything.
- **Steps:** (a) a trigger that ends in a character typed with Shift (`;SIG`, `:mail!`): the user still holds Shift
  when the expansion runs. (b) A paste hotkey `Ctrl+Shift+..` on a template with `{cursor}`: Ctrl and Shift are
  often still down 50 ms later. `held_after_release` waits only for Alt and Win.
- **Happens:** `SendInput` events combine with the physical modifiers. Ctrl+Backspace deletes whole words per press (a
  5-character code can delete five words); Ctrl+Shift+Left x n selects the text just pasted, so the next key typed
  replaces it; Ctrl+Enter sends the message in many chat and mail programs, Ctrl+Tab or Alt+Tab changes tab or window
  between two pieces of a template. Shift+Backspace alone is harmless in most editors.
- **Should:** the same keys whatever the user still holds, as `paste_sequence` already ensures for Ctrl+V.
- **Why no test catches it:** the sequences are asserted with `Modifiers::default()`; the held-modifier tests cover
  `paste_sequence` and `copy_sequence` only.
- **Tried to disprove:** looked for a release in `keyboard.rs` and `win_logic.rs`: none. For typed codes with a Ctrl
  chord the matcher resets, so (a) is mostly Shift; the harmful cases are hotkey templates and a user who presses
  Ctrl for the next shortcut.
- **Fix (S):** one function `neutral(held, events)` in `keys.rs` that wraps any injected keys in the mask/release that
  `paste_sequence` has today; use it for the four places (undo of an expansion included).
- **Test that fails today:** `FakeKeyboard` holding Ctrl+Shift, a template with `{cursor}` and one with an Enter stop:
  assert a Ctrl-up and Shift-up come before the first Left, Enter and Backspace.
- Needs Windows: timing with real key releases.

### F3. [medium] Windows can drop the typing hook without telling, and nothing puts it back
- **Where:** `windows/typing_hook.rs` installs `WH_KEYBOARD_LL` once at start; `snipdeck-app/src/platform.rs`
  `WinTyping::set_enabled` returns early while `running` is set; `snipdeck-app/src/main.rs:331` on wake or unlock only
  retries failed hotkeys. No other place restarts the hook.
- **Contract:** Microsoft Learn, `LowLevelKeyboardProc`, Remarks: if the hook procedure times out, "on Windows 7 and
  later, the hook is silently removed without being called. There is no way for the application to know whether the
  hook is removed"; the largest time-out is 1000 ms since Windows 10 1709.
- **Steps:** typed triggers on; the PC wakes from sleep or pages heavily, and the hook thread is not scheduled in time
  for a few keys. Type a trigger.
- **Happens:** nothing expands any more, in every program, until Snipdeck restarts or the setting is switched off and on.
  Settings still shows it as on. The mouse hook of the same thread can go the same way, after which a click no longer
  resets the typed text.
- **Should:** expansion works again by itself after a wake or unlock.
- **Why no test catches it:** the hook sits behind Windows-only code, and the resume callback is not tested beyond hotkeys.
- **Tried to disprove:** the hook procedure itself is short and only does `try_send`, so its own work will not time out;
  the risk is scheduling and paging, which it cannot control. How often that happens is not known from reading.
- **Fix (S):** on `on_session_resume` stop and start the hook when it is running (this also resets the worker's
  generation, which is wanted). Optional (M): compare `GetLastInputInfo` with the last event seen, every minute.
- **Test that fails today:** a fake `TypingControl` with a restart counter; send "session resumed" to the binding with
  typing on; expect one restart, and none with typing off.
- Needs Windows: set `LowLevelHooksTimeout` very low and suspend the hook thread in a debugger to see the removal.

### F4. [medium] Caps Lock is counted, never read again, so it can stay inverted
- **Where:** `typing.rs:215-218` flips `caps` on **every** `VK_CAPITAL` key-down; the true state is read once, at hook
  start (`windows/typing_hook.rs:215-216`); `caps` decides the letter case at `:340-341` and `:416-417`.
- **Steps:** (a) hold Caps Lock for a second: Windows repeats the key-down but toggles the lock once; an even number of
  key-downs leaves Snipdeck's idea wrong. (b) Press Caps Lock on the lock screen or while an elevated window is in
  front: the hook does not see the press (secure desktop, UIPI).
- **Happens:** from then on `;sig` is read as `;SIG`. With the default `CaseMode::Exact` no trigger fires; with
  `Adapt` the text comes out in capitals. It stays so until the next unseen press or a restart.
- **Should:** the case the user sees on screen.
- **Why no test catches it:** `typing.rs:569` `caps_lock_is_counted_from_the_presses_the_hook_sees` pins the counting.
- **Tried to disprove:** the reason for counting is sound (`GetKeyState` on the hook thread lags), but there is no
  repeat filter before `classify` and no later re-read.
- **Fix (S):** count a press only when the key was up before (keep a `caps_down` flag, cleared on key-up) and read
  `GetKeyState(VK_CAPITAL)` again at a foreground change and on resume (F3's restart gives the second for free).
- **Test that fails today:** down, down, down, up -> `caps()` is toggled exactly once; the existing test of two separate
  presses gets key-ups between them.
- Needs Windows: whether the elevated-window case is as described.

### F9. [medium] A resolution change loses the dock, and a tucked tab stays where the edge used to be
- **Where:** `snipdeck-app/src/frame.rs:45-51` (`id_of` = device name + size, so another resolution is another monitor);
  `controller/dock_ctl.rs:307-339` (`dock_area_refresh` returns nothing when the monitor under the tab has another id than
  `self.monitor`); `dock_ctl.rs:289-302` (`dock_on_monitor`); `controller/panel.rs:1020-1029`, `:1096-1108`. Nothing in the
  Panel's code, nor in winit, handles `WM_DISPLAYCHANGE`; only the eyedropper does.
- **Steps:** dock the Panel right on 1920x1080 and let it tuck. Change the resolution in Settings > Display, rotate the
  screen, choose "Duplicate" with Win+P, or start a game that switches the display mode.
- **Happens, A (the tab is still on the screen, for example 1920x1080 -> 2560x1440, and Windows leaves it):** no `Moved`
  arrives, so `self.monitor` stays the old one. The dock's timer sees the new id and returns, every time. The 6 px topmost
  tab stands at x = 1914, inside the picture, and hovering it opens the Panel there. The hotkey brings the Panel back to a
  sane place, but floating.
- **Happens, B (Windows moves the tab, for example to a smaller resolution):** `Moved` names the new id, `dock_on_monitor`
  finds no dock under it, and the tucked tab unfolds into the full floating Panel unasked, over the game or presentation.
  It also stays floating when the old resolution returns, until the next hide and show.
- **Should:** same display, same edge: a tab stays a tab, on the new work area's edge.
- **Why no test catches it:** `controller/tests/dock.rs:1610` uses a *different* monitor, `:1652` keeps the id and changes
  only the work area; `frame.rs:1739` pins the id string. No test changes the size of the same display.
- **Tried to disprove:** the doc of `placement` says a changed resolution "gets the newest place stored anywhere, at its
  floating size". That is written about where a Panel opens, and explains why the size is in the id; it does not cover the
  stranded tab of A or the unasked unfolding of B, and neither the Decisions list, the plan nor the user guide says the
  dock is meant to be dropped. If the owner does mean that, A remains a defect. The user can repair it by docking again,
  once per resolution (each is then remembered), hence not high.
- **Fix (S/M):** in `dock_area_refresh`, when the monitor under the tab has the same device name but another size, call
  `dock_on_monitor(now)`. In `stored_geometry`, for an unknown id use the newest entry of the same device name, edge
  included; `docked_rect` already fits it to the work area.
- **Test that fails today:** dock Right and tuck on `display()`; `set_monitors` to one monitor of the same name at
  2560x1440; `dock_tick()` twice; expect the tab placed at the new right edge and `dock_edge() == Some(Right)`. Second
  test: `frame_moved(&smaller, tab)` keeps `dock_collapsed`.
- Needs Windows: which resolution changes move a 6 px window and which leave it.

### F5. [low] A bitmap-only copy may be read as a fully transparent picture
- **Where:** `windows/clipboard.rs:1326` asks for `CF_DIBV5` before `CF_DIB`; `win_formats.rs:620` trusts the alpha
  channel whenever the header names a mask.
- **Path:** a program puts only `CF_BITMAP` or `CF_DIB` on the clipboard (Alt+PrtScn, old programs). Windows makes the
  V5 form itself. If that header names an alpha mask while every alpha byte is 0, the PNG kept in Recent or saved as
  an item is invisible. Learn documents the conversion and that the original format is listed first, but **not**
  whether the made header has an alpha mask: only a Windows run can tell.
- **Fix (S):** take whichever of the two `EnumClipboardFormats` lists first; treat a picture whose alpha is 0
  everywhere as opaque. The second half is worth doing whatever Windows does: some programs write such V5 bitmaps.
- **Test that fails today:** a V5 DIB with an alpha mask, coloured pixels and alpha 0 throughout -> opaque PNG.

### F6. [low] Pictures are converted to and from PNG while the clipboard is open
- **Where:** read: `clipboard.rs:997`, `:1308-1328`; write: `png_to_dib` inside the write job, `:598`.
- **Happens:** a 4K picture keeps the clipboard open for the whole PNG encode (tens to hundreds of ms). Another program
  that copies or pastes at that moment gets "cannot open the clipboard", and many do not retry. With Recent on, this
  runs right after every picture copy, when the source program is often still adding formats.
- **Fix (S):** copy the bytes, close, convert. For writing, convert first, then open.
- **Test:** a fake "clipboard is open" flag asserted false in the converter, once the two steps are separate functions.

### F7. [low] The Recent listener asks a hung program for its data, and notes the source program too early
- **Where:** `clipboard.rs:943-946` reads the owner before `OpenClipboard`; `IsHungAppWindow` guards only the snapshot
  (`:1097`), not `observe_change`.
- **Happens:** (a) A copies, then B copies before Snipdeck opens the clipboard: B's text is filed under A, so an "ignore
  this program" rule for B does not apply to that one clip (the privacy markers still do). (b) A program that promised its
  data and then hung blocks the clipboard thread inside `GetClipboardData`; every paste waits until the program ends.
- **Fix (S):** read owner and sequence number after opening, and skip a hung owner as the snapshot does.
- **Test:** a fake whose owner changes between the two calls; needs the read order behind a small trait.

### F8. [low] The tray icon may keep its first size after a display scale change
- **Where:** `windows/tray.rs:641` loads the icon with `LR_SHARED`; `:395` `reload_icon` calls it again for the new DPI.
- **Contract:** Learn, `LoadImageW`, `LR_SHARED`: "Do not use LR_SHARED for images that have non-standard sizes" and
  "This function finds the first image in the cache with the requested resource name, regardless of the size requested."
  Taken at its word, the reload returns the old handle and the icon is blurry (or cut down) from 100 % to 200 % and
  after Explorer restarts on another display. Windows may in fact be kinder than its documentation.
- **Fix (S):** drop `LR_SHARED` for the own icon, keep the `HICON` and `DestroyIcon` the old one after `NIM_MODIFY`.
  Keep `LR_SHARED` for `IDI_APPLICATION`, where it is required.
- **Test:** Windows-only: load at 16 and 32 and compare `GetIconInfo` sizes.

### F10. [low] An open Panel that Windows moves off a removed monitor overwrites the place remembered for the one it lands on
- **Where:** `controller/panel.rs:1030-1051` and `:1056-1059`. The tucked case does it right through `dock_on_monitor` (`:1020-1029`).
- **Steps:** Panel open and docked, or floating at another size, on a second display; a different place and width
  remembered on the laptop screen. Pull the cable while the Panel is open.
- **Happens:** the report is taken for a move by the user. Not docked on the laptop screen: the system's position and the
  second display's size replace what was remembered there. Docked there: nothing is placed, so the Panel counts as docked
  but stands off the edge until it next tucks or is hidden and shown.
- **Should:** the Panel goes to what the laptop screen remembers, and that memory is untouched.
- **Why no test catches it:** `tests/menus_frame.rs:271` pins a move the user makes across an edge; none has the old monitor gone.
- **Tried to disprove:** Win+Shift+Arrow gives the same report and must keep being remembered, so "the monitor changed"
  alone is not enough; "the old monitor no longer exists" tells the two apart. On an unplug Windows 11 may minimise or
  move windows by its own memory; that changes how often this is seen, not what the code does.
- **Fix (S):** when no drag runs, the id changed, and no monitor with the old id is present any more, return
  `dock_on_monitor(monitor)`.
- **Test that fails today:** open on the second display, remove it from `set_monitors`, call `frame_moved(&display(), rect)`;
  expect `display()`'s remembered frame placed and its stored entry unchanged.
- Needs Windows.

### F11. [low] Panel sizes are stored in physical pixels without the scale they were made at
- **Where:** `settings.rs:66-107` (`PanelGeometry` has no scale), read by `frame::clamp` and `frame::docked_rect`; the
  monitor id does not change with the scale either.
- **Steps:** Panel 320x480 at 100 %. Quit (or leave the Panel tucked), set the display to 150 %, start again.
- **Happens:** 320 px are now 213 logical, so the minimum width applies (284 logical, 426 px) and the height is 320
  logical instead of 480. The other way, 150 % to 100 %, the Panel comes back 1.5 times as large. That size is then kept.
- **Should:** the same logical size, as when a Panel is dragged between displays (that path does convert).
- **Why no test catches it:** tests that store and restore use one scale.
- **Tried to disprove:** with the Panel's window alive and not tucked, winit resizes it on `WM_DPICHANGED` and the new size
  is stored correctly; only "app closed" and "tucked" remain. The result is always usable, so low.
- **Fix (S/M):** an optional `scale` in `PanelGeometry` (missing = as today), converted when read.
- **Test that fails today:** remember 320x480 on a monitor at 1.0, ask `placement` for the same id at 1.5, expect 480x720.
- Needs Windows only for the live look; the arithmetic is plain.

## 2b. Monitor unplug, DPI change, Explorer restart: what the code does
All from reading the app and winit 0.30.13; none of it seen on Windows.

| | Panel | Main, Settings, editors | Popups, tray, eyedropper |
|---|---|---|---|
| **Unplug** | hidden: fitted to the nearest monitor at the next show, tested. Tucked: follows `dock_on_monitor`, tested. Open: **F10**. If Windows moved nothing, the hotkey places it again | Main is fitted to the nearest work area by `restore_place` when it opens; secondary windows are placed over their owner and fitted. A window already open is left to Windows | eyedropper ends with `DisplayChanged` |
| **Resolution** | **F9** | as above | as above |
| **Scale** | winit applies the suggested rectangle; an open Panel's new size is stored right; a tucked tab is placed again since the monitor comparison includes the scale. Size after a tucked or closed change: **F11** | winit rescales | tray icon reloaded, but see **F8**; window icons keep the system DPI (cosmetic) |
| **Explorer restart** | winit removes its taskbar button again on `TaskbarCreated`; the Panel's own taskbar switch keeps winit's flag in step (`native_window.rs:51-60`). The work area going and coming back is followed by the timer | winit adds the buttons again | popups are made with `with_skip_taskbar(true)`; the tray icon is added again, with retries |

No defect found for Explorer restart. One thing to look at on Windows, not a finding: winit also calls `AddTab` for a regular
window that is hidden, so with Main closed to the tray, restarting Explorer may leave a taskbar button for it.

Z-order: `raise_without_activating`, `place_behind_foreground` and the 30 ms `settle_behind_active` agree with the order in
which winit applies its own level change; no defect found.

## 3. Dropped candidates
- `held_after_release` blocks the UI thread up to 1 s: known (recent 13). WinRT history read on the UI thread: known (M9).
- Restore fixed at 500 ms: Decision. Drained `WM_CLIPBOARDUPDATE`: known (platform4 3).
- `Refocus::None` fails open, queued uses, capture restore while busy: plan rows (F1 says what they leave open).
- `key_provider.rs` calls `NTE_BAD_KEY_STATE` (0x8009000B, the usual DPAPI answer for another account or PC) `Unavailable`
  instead of `Rejected`: true, but no app code tells the two apart today, so no user sees it. Add the code when touched.
- Explorer verb command line over 32,767 characters: needs 21 paths of over 1,500 characters each; no normal path.
- `HotkeyTable::register` forgets a chord when Windows refuses to unregister it: no path to that refusal on the own thread.
- "Switch user" does not lock a master-password library unless Windows also sends a session lock: which messages arrive is
  not known from reading; add it to the Windows run list.
- `data_record::read()` treats any read error as "no folders" and the next write loses the list: only the uninstaller's
  offer to delete data suffers; no error path named.
- `screen_clip` time-out may show the Panel again after the user closed it: not traced to the end.
- Two sessions of one Windows user (`Local\` names): only on multi-session servers.
- Log-off while a modal loop holds the UI thread: the flush times out, but drafts are saved on the way; no loss named.
- Sound on reading: ownership after `SetClipboardData`, global memory bounds, clipboard open guard, single `SendInput`
  with stuck-key release, tray retries, hidden-window lifetime, single-instance section and events, eyedropper GDI
  order, GDI brush swap, registry buffers and the watch thread, DPAPI buffers, COM balance in the dialogs, COM shell object counts.

Second pass:
- Start menu or Search (CoreWindow) becomes the Target: it is a real text field, and the Target changes again when it closes.
- `set_height_fitted` uses the monitor under the pointer, not the window's: content scrolls; next to the known stale-monitor row.
- Main reopens at its physical size on a display of another scale: cosmetic, still fitted to the screen.
- Shift+F10 and other Shift+F-keys are accepted as hotkeys: the user's own choice. Ctrl+Alt equals AltGr: known.
- The Explorer verb refuses network (UNC) paths: a deliberate check in `parse_save_path`.
- Eyedropper Cancel still returns the colours collected; a double click on the tray toggles twice: both documented.
- Installer: erase rules, `#0`-separated folder list, silent upgrade and downgrade question read without a defect; the
  empty registry keys it once wrote are known and fixed (`dontcreatekey`).

## 4. Closing
The weakest part is the last step before `SendInput`: whether the window is right and which modifiers are down is
settled in several places, each a little too early or not at all. I would make one "send to this window" function that
waits for the modifiers, then checks the window, then neutralises what is still held, and allow no other caller of
`Keyboard::send`. After that I would restart the typing hook on wake and unlock, and run F1 to F4 on a real Windows PC
first, since nothing in this area has ever been confirmed there by this audit; F9 can be checked in the same sitting by changing the resolution once.
