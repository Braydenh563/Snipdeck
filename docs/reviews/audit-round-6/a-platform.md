# Audit: Windows platform layer (snapshot e370ee29)

Everything below is read from code only. Nothing was run; no cargo, no Windows. Every finding is **needs Windows**.
API contracts checked on Microsoft Learn where stated; where Learn had no page, it says "general knowledge".

## 1. Coverage

| File / flow | Lines read | Not read, and why |
|---|---|---|
| platform `windows/clipboard.rs` | 1-1560 (all non-test) | tests |
| platform `win_formats.rs` | 1-55, 720-782 | middle (pure parsing of HTML/RTF/DIB headers): time |
| platform `pipeline.rs` | all non-test | tests |
| platform `windows/keyboard.rs`, `keys.rs` | all non-test | - |
| platform `win_logic.rs` | 44-142, 150-300, 400-560 | rest: time |
| platform `windows/target.rs` | 1-961 (all) | - |
| platform `windows/typing_hook.rs` | all | - |
| platform `windows/hotkey.rs` | 1-330 | tail (tests) |
| platform `windows/hidden_window.rs` | all | - |
| platform `windows/tray.rs` | 1-120, 225-345, 555-715 | menu building, icon drawing: time |
| platform `windows/system_look.rs` | header + message handler | colour/theme reads: low risk |
| app `typing_worker.rs` | outline, 335-446 | matching logic (pure, tested) |
| app `screen_clip.rs` | all non-test | - |
| app `session_end.rs` | all non-test | - |
| app `main.rs` | 296-335, 755-910 | start-up 1-296, 335-755, 910-end: see table rows added below |
| app `use_ctl.rs`, `trigger_ctl.rs`, `usecase.rs` | only the `proceed` guards (use_ctl 1415-1440, 1700-1740; trigger_ctl 436-462) | rest belongs to another area |
| app `host.rs` | outline only | traits and fakes; Windows glue is `platform.rs` |

| shell `lib.rs`, `server.rs`, `command.rs` | all (336 lines) | - |
| platform `explorer_menu.rs` | 52-92 (`invocation`) | registry value building, `Live` counter (unit-tested) |
| platform `windows/eyedrop.rs` | outline of every GDI/hook/capture call, 276-360 (surface lifetime), 837-955 (run loop) | overlay painting, HDR detection, press logic: all handles are RAII guards; time |
| platform `windows/single_instance.rs` | outline of every kernel-object call only | bodies: earlier audit read 150-170, 318-356, 565-644; time |
| app `main.rs` resume hook | 331 (`on_session_resume` only retries hotkeys) | - |
| platform `windows/dpi.rs`, `windows/screen.rs` | all (123 + 144) | - |
| platform `windows/window_style.rs` | 1-330 of 403 | tail of `work_area_near_cursor`/`work_area_of` (same `GetMonitorInfoW` pattern as `screen.rs`) |
| platform `windows/dpapi.rs`, `windows/autostart.rs` | all non-test | tests |
| app `platform.rs` | 176-487 (Windows `connect`, `WinTyping`, hotkey wrapper) | 24-175 (small adapters), 488-945 (non-Windows stub, thin wrappers, tests): time |
| app `native_window.rs` | 110-200, 580-650 (monitor lookup, work-area memory, place restore) | focus/activation tracking, title theme, erase colour: not part of the questions asked |
| app `frame.rs` | outline of 1-783; it is pure geometry with no OS calls (784-1742 are tests) | bodies of the geometry functions: unit-tested, portable |
| app `main.rs` | 143-220, 278-560, 748-1000, 1047-1075, 1289-1425, 1602-1690 | 560-748 (window bindings), 1075-1289 (effect handler body, eyedropper hide/show): UI wiring |
| app `controller/panel.rs`, `dock_ctl.rs` | panel 940-1135 (`remember_frame`, `placement`, `restore_anchor`), dock_ctl 283-320 | rest: another area |
| app `editor_binding.rs`, `session_end.rs`, `tray.rs` session end | editor 296-314, session_end 60-110, tray 596-628 | - |
| Still NOT read | `strip_region.rs`, `dwm.rs`, `erase.rs`, `exception.rs`, `file_dialog.rs`, `windows/explorer_menu.rs`, `clipboard_history.rs`, `package.rs`, `hello.rs`, portable `eyedrop.rs`, `chord.rs`, `hotkey_table.rs` | not in the second request; time |

## 2. Findings, worst first

### P1 (medium) Every paste renders and re-owns all OLE clipboard formats of the source app
- Where: `crates/snipdeck-platform/src/windows/clipboard.rs` `snapshot_job` (:1090 on), `restore_job` (:1163), `put_back` (:1235); filter `crates/snipdeck-platform/src/win_formats.rs:15-20` (`is_memory_format`: every registered format >= 0xC000 counts as an HGLOBAL to save).
- Steps: copy a range in Excel or a paragraph in Word (clipboard now offers "DataObject", "Ole Private Data", "Object Descriptor", "Link Source", "Link Source Descriptor", "ObjectLink", "Embed Source", plus text/HTML/RTF, most of them delayed-rendered). Paste any Snipdeck item anywhere.
- What happens: `snapshot_job` calls `GetClipboardData` on every one of those formats, so the Office app has to render each (WM_RENDERFORMAT) on its UI thread inside Snipdeck's 5 s budget. Rendering "Link Source"/"ObjectLink" is what makes Word insert a hidden `OLE_LINKn` bookmark in the open document and mark it modified (general knowledge, widely reported with clipboard managers; Learn has no page on it, only the OLE format list). Excel renders of big ranges are slow, so the paste lags or the snapshot times out. Then the restore writes the copied bytes of "DataObject"/"Ole Private Data" back under Snipdeck's ownership: those hold a window handle and state of the OLE clipboard owner's data object, which is no longer current (`OleGetClipboard`/`OleIsCurrentClipboard` in the source app now see a foreign owner with a stale "DataObject"; Excel drops its marching-ants copy mode, so "Paste Special" options such as formulas/column widths are gone after one Snipdeck paste).
- Should: snapshot the data formats a restore can honestly give back (text, HTML, RTF, images, file lists, app-private memory formats), not OLE link/embedding plumbing; never trigger link rendering.
- Why no test: `is_memory_format` is tested by number range only; the fake clipboard has no delayed formats and no format names. Windows-only behaviour.
- Smallest fix: in `snapshot_job`, resolve registered names once (`GetClipboardFormatNameW`) and skip a deny list: `DataObject`, `Ole Private Data`, `Link Source`, `Link Source Descriptor`, `ObjectLink`, `OwnerLink`, `Embed Source`, `Embedded Object`, `Object Descriptor`, `Native`. Put the predicate in `win_formats.rs` so it is testable.
- Failing test today: `win_formats::tests::ole_plumbing_is_not_snapshotted` asserting `is_snapshot_format(0xC00B, Some("Link Source")) == false`. Windows check: Word open with a saved document, copy a paragraph, paste a Snipdeck item into Notepad, look at Insert > Bookmark with "Hidden bookmarks" ticked and at the title-bar dirty state.
- Effort S. Severity medium (silent change to a user's other documents, lost Excel paste options, slow pastes). Not in any earlier audit (grep for `OLE_LINK`, `Link Source`, `Ole Private`, `DataObject`: nothing).
- Tried to disprove: the hung-owner check (`IsHungAppWindow`) does not help, Office is not hung; the size cap skips big payloads only after they were rendered.

### P2 (medium) The typing hook can be removed by Windows without notice; typed triggers then stay dead until restart
- Where: `crates/snipdeck-platform/src/windows/typing_hook.rs` `install()` :264-281, called once from `run()` :195; `crates/snipdeck-app/src/typing_worker.rs:335-446` (no health check); `crates/snipdeck-app/src/main.rs:331`: `on_session_resume` only calls `retry_hotkeys(true)`.
- Steps: turn typed triggers on. Put the PC under load so the hook thread misses the low-level hook timeout a few times (resume from sleep/hibernate, a debugger break in any process sharing the hook chain, heavy swap), then type a trigger.
- What happens: Learn, LowLevelKeyboardProc remarks: if the hook procedure times out, "on Windows 7 and later, the hook is silently removed without being called. There is no way for the application to know whether the hook is removed" (max timeout 1000 ms since Windows 10 1709). Snipdeck's thread keeps pumping messages, the setting still reads "on", the Doctor (not read) presumably still reports the hook as installed, and no trigger ever fires again.
- Should: notice and recover.
- Why no test: the hook is Windows-only; the worker tests feed events directly.
- Smallest fix: re-install (unhook + `SetWindowsHookExW`) on session resume/unlock (the look watcher already sees `PBT_APMRESUME*` and `WTS_SESSION_UNLOCK`), and from a slow timer (for example every 60 s when no key event arrived since the last tick). Re-installing is idempotent and cheap.
- Failing test today: a portable `HookHealth` unit (injected clock): "no event for 60 s and a resume seen -> asks for re-install"; today no such type exists. Windows check: suspend the hook thread for 12 s with Process Explorer while typing, resume, type a trigger.
- Effort S-M. Severity medium for a feature whose whole value is "always there"; low if the owner sees it never on real machines.
- Tried to disprove: the callback itself is short (`GetAsyncKeyState`, `ToUnicodeEx`, `try_send`), so timeouts need the thread to be descheduled; that is exactly what resume and memory pressure do. Not in earlier audits (grep `silently removed`, `LowLevelHooksTimeout`, `hook.*removed`: nothing).

### P3 (low) `proceed()` is asked before the up-to-1 s wait for Alt/Win release, not after it
- Where: `crates/snipdeck-platform/src/pipeline.rs` `paste_begin` 304-350: `proceed()` asked once at :331; `held_after_release` at :347 (defined :368-380, `RELEASE_WAIT_CAP` 1 s at :26) runs after it; then the keys are sent.
- Steps: typed trigger whose last key leaves Alt or Win down (a trigger ending in an AltGr character on a layout where the user rolls off slowly, or any paste started by an Alt+digit hotkey), keep the modifier down ~0.8 s and in that time click another window or type on.
- What happens: the guard (`still_aimed`: no key since, same window) already said yes; the Backspaces and Ctrl+V go to whatever is in front 1 s later, erasing `erase` characters there.
- Should: ask `proceed()` again when `held_after_release` actually waited.
- Known neighbours: final5.md:109 lists the 1 s wait only as a blocked thread; plan row `audits-a2-14` lists "a window that comes forward inside one piece" as owner-only residue. This is the cheap part of that residue and has a two-line fix, so the "residue, owner-only" label is too wide.
- Why no test: fakes return "nothing held" at once, so the wait has zero length in tests.
- Fix: `let waited = ...; if waited && !proceed() { restore; return Err(Cancelled) }`. Test: fake keyboard holding Alt for 3 polls and a `proceed` that flips to false after the first call; today the keys are sent.
- Effort S. Severity low.

### P4 (low) A typed trigger's Backspaces go out before held modifiers are released
- Where: `pipeline.rs:346-348`: `events = backspaces(erase)`, then `events.extend(paste_sequence(held, key))`; the releases of `held` are inside `paste_sequence`, after the Backspaces. The test at :443 pins this order.
- Steps: trigger typed while Ctrl is physically down (Ctrl is not waited for by `held_after_release`, only Alt/Win), for example the last character came from a Ctrl+Alt (AltGr emulation) combination and Ctrl is still down.
- What happens: Ctrl+Backspace deletes whole words in most editors; more than the trigger is erased.
- Should: release strays first, then Backspace, then chord.
- Why no test: tests assert the event list for `held = none`.
- Fix: emit the stray key-ups before the Backspaces. Test: `paste_sequence_releases_before_erase` with `held = ctrl`, asserting index of Ctrl-up < first Backspace.
- Effort S. Severity low (narrow path).

### P5 (low) The Recent listener reads a hung owner's clipboard without the hung-window check the snapshot has
- Where: `clipboard.rs:943` `observe_change` calls `GetClipboardData` for text/HTML/RTF/files/PNG; `snapshot_job` checks `IsHungAppWindow(GetClipboardOwner())` first (:1096-1097, the only use in the file), `observe_change` does not.
- Steps: an app puts delayed-rendered data on the clipboard and then hangs (common: a big Excel copy). Then try to paste a Snipdeck item.
- What happens: the clipboard thread sits in `GetClipboardData` until the system gives up on the owner (up to about 30 s per format); every Snipdeck clipboard call in that time waits its full 5 s `REPLY_TIMEOUT` on the caller (UI thread for a paste) and fails.
- Should: same hung-owner skip as the snapshot.
- Why no test: Windows-only.
- Fix: share the check. Effort S. Severity low.

### P6 (low) No end-of-session flush when the tray window could not be created
- Where: `tray.rs` session-end handler is the only sender of `SessionEnding`; `main.rs` `flush_for_session_end` hangs off it. If the tray thread fails to start (icon add fails for good, hidden window creation fails), nothing handles `WM_QUERYENDSESSION`/`WM_ENDSESSION`.
- Steps: start with the tray unavailable (hardened shell replacement, Explorer not running), edit an item, log off.
- What happens: the editor draft, pending settings and the pending sensitive-clipboard clear are not flushed.
- Should: the session-end listener should live on a window that always exists (the look watcher's hidden window already does).
- Effort S. Severity low (rare set-up).

## 2b. Second pass: the app's windows, start-up and shutdown (no new finding)

Read for the questions asked; each answer is from code only and **needs Windows** to confirm.

- **Monitor unplug.** Settled, no defect found. Windows moving or resizing the Panel reaches `main.rs:1317-1338` (`Moved`/`Resized` with the window's current monitor) and `panel.rs:1003-1110` `remember_frame`: a tucked dock tab on a changed or different monitor is re-docked (`dock_on_monitor`, `dock_ctl.rs:289`); a floating Panel's new place is remembered and fitted at the next show (`placement`, `restore_anchor` asks the monitor at show time, `panel.rs:1119`); Main-type windows are fitted to the monitor they land on (`native_window.rs:588-615`). The eyedropper ends on `WM_DISPLAYCHANGE`. One cosmetic gap: an open docked Panel that the system moves is left where Windows put it until the next hide/show or the dock timer (`remember_frame` returns on "a move" for a docked frame).
- **Work area / resolution change with no window move.** Covered by polling: `dock_area_refresh` (`dock_ctl.rs:303-320`) re-reads the monitor under the dock from the dock's timer. No app code listens for `WM_DISPLAYCHANGE`, so everything depends on that timer running while the tab is tucked; not verified.
- **DPI change.** winit's `ScaleFactorChanged` is followed by `Resized`, which goes through `frame_changed` and re-docks with the new scale; the process is per-monitor-v2 before any window (`platform.rs` `connect`, `dpi.rs`), and each hidden-window thread sets its own context. The tray icon size is read once from the system DPI (`dpi.rs` `small_icon_size`): a blurry icon after a DPI change, cosmetic.
- **Explorer restart.** The tray re-adds its icon on `TaskbarCreated` (`tray.rs:590-598`) and reports `IconPresent`, which is what makes closing the Panel hide instead of quit (`main.rs:528-531`). Hotkeys, hooks and the clipboard listener do not depend on Explorer. Nothing else found.
- **Sleep/resume, lock, user switch.** Suspend and lock both call `session_locked`, which drains a pending paste restore and clears a pending sensitive clipboard (`lock_ctl.rs:857-868`). Resume only retries hotkeys (`main.rs:331`): see P2 for the typing hook. The renderer is Slint's software renderer (`main.rs:1605`), so there is no device loss to recover from.
- **Logoff order and the last edit.** `WM_QUERYENDSESSION` is agreed to at once; `WM_ENDSESSION(true)` on the tray thread posts the flush to the UI thread and waits up to 3 s, retrying every 50 ms while the controller is borrowed (`tray.rs:609-620`, `main.rs:897-905`, `session_end.rs:75-108`). The flush writes the open item editor's draft, restores/clears the clipboard and writes pending settings (`main.rs:765-781`). The same job runs after the event loop on Quit, `--quit`, and `WM_CLOSE` to the tray window (`main.rs:871`). The editor also autosaves a draft every 2 s, settings after 500 ms. Locals drop so that the library closes before the single-instance guard is released. The only gap found is P6 (no tray window, no session-end flush).
- **Unsafe blocks in these files.** `dpapi.rs` (output wiped, freed once with `LocalFree`, lengths checked to `u32`), `autostart.rs` (two-call `RegQueryValueExW` with truncate to the second size, keys closed by guard), `window_style.rs` (subclass removed on `WM_NCDESTROY`, `STYLESTRUCT` null-checked, style index sign-extended correctly), `screen.rs`/`dpi.rs` (struct sizes set, no pointers kept): no defect found.

## 3. Dropped candidates
- RDP disconnect does not lock the store: the session is unreachable without credentials.
- AltGr release race in `held_modifiers`: sub-millisecond.
- `drain_clipboard_updates` can drop a foreign update that lands inside the restore: known (final5 "copy made during a restore never reaches Recent").
- Tray click clears the Target because the taskbar is Shell: documented design.
- HWND reuse for a remembered Target: needs a window to die and its handle to be reused in the same process within one use.
- `GlobalSize` slack in `read_global`: text stops at NUL; binary formats carry slack back unchanged, harmless.
- `SendInput` blocked by UIPI is not reported (Learn confirms): already prevented up front by the integrity check and routed to copy.
- Ownership after `SetClipboardData`: `Global` is forgotten only on success, freed (zeroed) otherwise. Correct.
- Hotkey thread, `hidden_window` handler lifetime (`GWLP_USERDATA` box freed after the loop ends), `screen_clip` flow: no defect found.
- Restore after another app wrote in between: owner + sequence + generation ledger looks sound.
- Shell DLL: every method is panic-guarded, names are freed once, `take(21)` bounds the work, 21 paths fit a command line, `DllCanUnloadNow` counts factories, commands and locks. A file name with an unpaired surrogate is skipped silently (`to_string().ok()`): cosmetic.
- Eyedropper GDI: `Surface` restores the old bitmap in `Drop` before its fields delete the bitmap and DC; screen DC, hotkeys, timers, class all guarded. No leak path found in what was read.
- Last edit at logoff/quit: the flush job covers editor draft, pending clipboard restore/clear (`clear_pending_clipboard_now` drains the paste) and settings within 3 s. Only P6 remains.
- Monitor unplug while a window is open: see 2b; handled through `Moved`/`Resized` and the dock timer.
- Restart Manager (`ENDSESSION_CLOSEAPP`): the app flushes but does not exit. The installer does not use it (`packaging/inno/snipdeck.iss:67-70`, `CloseApplications=no`, Setup quits the app itself), so no user path.
- Session end while the UI thread sits in a native modal loop opened from inside a controller borrow (file dialog): the flush would be skipped for 3 s. Could not name such a call site in what was read; dropped.
- Autostart `enable` deletes the user's Task Manager "disabled" approval: only on an explicit switch-on, intended.
- Second launch racing the first's exit after the instance guard is released: the library is flushed before, SQLite arbitrates; no loss path.

## 4. Weakest part
The weakest part is the clipboard snapshot/restore: it treats the clipboard as a bag of bytes and so touches every format another app offers on every paste (P1, P5), which is where Snipdeck can damage or stall other programs. I would cut the snapshot down to a named allow/deny list with one hung-owner gate shared by every reader, and have the owner run a fixed Office/Excel/browser/password-manager matrix on Windows once. Second is liveness of long-lived hooks and windows (P2, P6): nothing re-checks them after start-up, so one resume-time "re-arm everything" routine (hotkeys, typing hook, tray, listeners) should replace the hotkey-only retry.
