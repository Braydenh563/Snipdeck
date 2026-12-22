# Platform layer audit (round 6, commit e370ee2)

Read only: no build, no test run, nothing on Windows, Microsoft Learn checked for the low-level hook and desktop contracts (second pass). Every finding needs Windows.

Result: 0 critical, 0 high, 1 medium, 2 low.

## 1. Coverage

"Full" means the non-comment code, tests mostly skipped.

| File / flow | Read | Not read, why |
|---|---|---|
| windows/{hidden_window,hotkey,keyboard,typing_hook,autostart,erase,clipboard,target,single_instance,tray,system_look,eyedrop,window_style,hello,dpi,screen,exception,file_dialog}.rs | full | tests |
| chord.rs, tray.rs, pipeline.rs, typing.rs, win_logic.rs; keys.rs (chord sequences) | full (keys.rs part) | tests |
| snipdeck-shell lib.rs, command.rs, server.rs | full | - |
| snipdeck-app main.rs | full (start-up, quit) | - |
| typing_worker.rs (1-640), trigger_ctl.rs, usecase.rs (300-540), use_ctl.rs (paste, clear, quit), hello_ctl.rs, screen_clip(_ctl).rs, dock_ctl.rs, frame.rs, host.rs, session_end.rs, platform.rs (typing, session) | relevant parts | rest |
| windows/dpapi.rs | partial | body not reviewed |
| src/eyedrop.rs, src/clipboard.rs (portable logic) | not read | time |

Settled questions:
- Hook dropped by Windows: Learn (LowLevelKeyboardProc, remarks) says a timed-out hook is silently removed on Windows 7+ and the app cannot know. Snipdeck never reinstalls it, so triggers stay dead until restart. The hook procedure does little, so no separate finding; the restart in P-0 would also cover it.
- Delayed hook: a swallowed Tab is counted and re-sent by the worker; own keys are skipped by tag. No defect found.
- Held modifiers: stray ones are released with a mask key; Alt/Win are waited for (see P-1). Toggle keys: see P-0.
- Monitor unplug, DPI change: dock follows the move event, eyedropper ends on display change, tray reloads its icon. No defect found.
- Explorer restart: the tray window is a hidden top-level window (not message-only), so TaskbarCreated arrives; the icon is re-added. No defect found.
- Sleep/resume: lock on suspend, hotkeys re-registered on resume. The typing hook is not restarted (P-0).
- Logoff: the tray thread holds WM_ENDSESSION while the UI thread flushes draft, settings and clipboard clear. No defect found.

## 2. Findings

### P-0 (medium, needs Windows): the hook's own Caps Lock flag can invert, and stays inverted
- Where: `crates/snipdeck-platform/src/typing.rs:215-218` (`self.caps = !self.caps` per Caps Lock key-down), seeded only once at `windows/typing_hook.rs:215-217`, used to translate letters at `typing_hook.rs:416`.
- Steps (default settings): with Snipdeck running and a trigger `sig`, press Win+L; at the Windows password box press Caps Lock (turning it on or off); sign in. The same with a UAC prompt. The hook lives on the Default desktop and does not see keys typed on the Winlogon desktop (Learn: "Desktops"; SetWindowsHookEx is per desktop).
- Also without a desktop switch: Windows' "press SHIFT to turn off Caps Lock" setting (Caps turns it off only via Shift, the flag flips on every Caps press), and a held, auto-repeating Caps Lock (each repeat flips it).
- Happens: lower-case typing is read as upper case. Exact-case triggers (the default, `trigger.rs:55`) silently stop firing; `Adapt` triggers fire and insert the text in ALL CAPS. Later Caps presses flip both, so it stays wrong. The hook is restarted only by restarting the app or switching typed triggers off and on (`platform.rs` `set_enabled`; lock does not stop it, `typing_wanted` is settings only).
- Should: the flag follows the real toggle state.
- Why no test: `typing.rs:570` seeds `with_caps(true)` and only feeds presses the classifier sees; nothing models a press it does not see.
- Smallest fix: restart the hook thread (which re-seeds) on the existing session-unlock and resume events; read KLF_SHIFTLOCK (flag name from memory, not looked up) and, when set, make Caps set the flag and Shift clear it; ignore repeats until the key-up. Failing test: a `Classifier` with shift-lock: Caps, Shift, then `s` must read as off (the API does not exist yet); for the desktop case, a `WinTyping`-level fake asserting a restart on unlock.
- Disproof tried: no resync found anywhere (`grep with_caps` has one production caller). UAC has no unlock notification, so the restart does not cover it. Whether a new thread's `GetKeyState` seed is accurate is unverified, as is all of this on Windows. Effort S to M.

### P-1 (low, needs Windows): the paste's target check runs before a wait of up to 1 s
- Where: `crates/snipdeck-platform/src/pipeline.rs` `paste_begin`: `proceed()` is asked, then `held_after_release` sleeps up to `RELEASE_WAIT_CAP` (1 s) while Alt or Win is held, then `keyboard.send` runs with no second check.
- Steps: use an item with Alt or Win still down (a Ctrl+Alt hotkey not yet released), and switch window in that second (Alt is already held: press Tab). For a typed trigger: press Alt+Tab right after the last trigger character.
- Happens: Ctrl+V (and for a typed trigger, the Backspaces) goes to the newly focused window. Should: nothing is sent; clipboard restored, as for `Superseded`.
- For a plain paste `still_aimed` returns true with `erase == None`, so `proceed` would not notice the switch even after the wait; the window check has to include the paste's target there too.
- Why no test: the fake keyboard tests of the wait never change the target during the sleeps, and the `proceed` tests hold no modifier.
- Smallest fix: call `held_after_release` before `proceed()` (the check then sits next to `send`), and give the plain paste an aimed-window check like `still_in_front`.
- Failing test: FakeKeyboard reports Alt held for 3 polls; FakeTiming's sleep flips `proceed` to false; assert no events sent and `Err(Superseded)`.
- Disproof tried: the wait is capped and only happens with Alt/Win down, so the window is narrow. No later check found between the wait and `send`. Earlier audits list only that the wait blocks the calling thread ("recent 13"). Effort S.

### P-2 (low, needs Windows): starting a second data folder's instance deletes the first one's pasted files
- Where: `windows/clipboard.rs` `WinClipboard::new` calls `remove_paste_files()`, which removes every `paste-*` folder under the one `%TEMP%\Snipdeck` (packaged: `%USERPROFILE%\Snipdeck paste files`). `single_instance.rs` deliberately lets copies on different data folders run side by side, and they share that root (so does `write_paste_files`, which removes all but the newest folder).
- Steps: in instance A paste (or copy) a file item; start instance B on another data folder; press Ctrl+V in Explorer.
- Happens: the `CF_HDROP` on the clipboard points at deleted files; the paste fails. Should: B leaves A's live folders alone.
- Why no test: the cleanup tests use one owner of the root.
- Smallest fix: put the instance id in the paste root (`Snipdeck\<id>`), keeping the old-root cleanup for legacy folders only when no other instance runs. Failing test: two roots derived from two instance ids differ.
- Disproof tried: a second launch on the same folder returns before `WinClipboard::new` (platform.rs connect acquires the instance first), so only the two-folder case remains, which is rare. Effort S.

## 3. Dropped candidates
- `WTSRegisterSessionNotification` result ignored: only an early-logon failure; negligible.
- RDP disconnect / fast user switch not treated as lock: Windows locks or isolates the session itself.
- Modern Standby suspend not handled: the lock screen covers it (unverified).
- Low-level hook removed by Windows after a timeout is never reinstalled: the hook does minimal work.
- Monitor unplugged under a docked tab: handled by the Moved event, then `dock_on_monitor`.
- Session end loses the last edit: `flush_for_session_end` covers the editor draft, settings and a pending sensitive clipboard.
- `frame::clamp` min > max panic: both bounds use the same scale.
- Tray `WM_CLOSE`, hidden window and hotkey thread lifetimes, screen clip flow, autostart `REG_SZ` length: sound.
- Second launch before the clipboard cleanup deletes the live instance's files: the instance is claimed first.
- Paste-failure path rewriting the clipboard over newer content: it does not rewrite.
- `Surface` GDI drop order: bitmap is deselected before deletion.

- Hello credential name "Snipdeck" shared by all data folders (`windows/hello.rs:27`), so turning Hello off in one deletes the other's: the other falls back to the master password and enrols again after it; recoverable.
- Explorer verb command line over the 32,767 limit: at most 21 paths of 1,024 characters.
- Quit leaves pasted sensitive files in temp when no clipboard clear is pending: `clear_pending_clipboard_now` deletes them and waits.
- Stray modifiers not pressed again after a synthetic Ctrl+V: a released Shift/Alt is what the paste needs; no stuck key.
- Crash-log folder for the exception handler missing: created before it is registered.
- Clipboard write that fails to confirm returns without restore: only when another app has taken the clipboard.
- AltGr against Ctrl+Alt default chords: settled decision (`docs/reviews/default-chords.md`).

## 4. Weakest part
The weakest part is that the typing hook keeps its own copy of system state (Caps Lock, foreground, installed or not) and never checks it again. I would restart the hook on unlock and resume, which re-seeds Caps Lock and replaces a hook Windows may have removed. Next to that, I would merge "wait for modifiers, check window and typed count, send" into one function (P-1).
