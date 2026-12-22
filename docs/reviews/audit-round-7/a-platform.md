# Platform audit (suite A), round 7, snapshot 2375fcc

Paths are under `crates/`. Nothing here ran on Windows. In a second round the Win32 calls
listed in section 5 were compared with their Microsoft Learn pages; the other Windows code was read only.

Count: critical 0, high 0, medium 0, low 2.

## 1. Coverage

### Pass A: the diff e370ee295664..HEAD

| File | Lines read | Not read, why |
|---|---|---|
| `snipdeck-shell` | no changes in the diff | - |
| platform `cf_html.rs`, `keys.rs`, `pipeline.rs`, `regional.rs`, `route.rs`, `testing.rs`, `typing.rs`, `win_formats.rs`, `data_record.rs`, `tray.rs` | whole diff | - |
| platform `windows/{regional,single_instance,target,tray,typing_hook,screen}.rs` | whole diff | - |
| platform `windows/clipboard.rs` | whole diff, plus 520-1862 | - |
| app `main.rs`, `host.rs`, `typing_worker.rs`, `doctor.rs`, `updating.rs`, `dock_ctl.rs` | whole diff | - |
| app `use_ctl.rs`, `usecase.rs`, `trigger_ctl.rs`, `grab_ctl.rs`, `held.rs`, `frame.rs`, `platform.rs`, `binding.rs`, `panel.rs` | whole diff | - |
| app `settings.rs` | whole diff | - |
| app `open_failure.rs`, `paths.rs`, `toast_ctl.rs` | whole diff | - |

### Pass B: gaps of round 6

| File | Lines read | Not read, why |
|---|---|---|
| platform `eyedrop.rs` (portable) | 86-1607 | 1607 on: tests |
| platform `win_logic.rs` | 1-640 | 640 on: tests |
| platform `hotkey_table.rs`, `clipboard_watch.rs` | 1-235; 1-260 | tests |
| platform `windows/hotkey.rs`, `windows/typing_hook.rs` | 180-441; whole | `hotkey.rs` rest: read in round 6 |
| platform `windows/dpapi.rs` | 1-130 | tests |
| platform `windows/clipboard_history.rs`, `windows/hello.rs` | whole | - |
| platform `windows/{explorer_menu,erase,file_dialog}.rs` | whole | - |
| platform `windows/{package,strip_region,dwm,exception,eyedrop}.rs` | whole | - |
| app `usecase.rs` | 60-620, 955-1012, 1516-1595, 1700-1735 | rest: not a paste path |
| app `use_ctl.rs` | 84-128, 325-366, 495-980, 982-1262, 1290-1960 | rest: another area |
| app `dock_ctl.rs` | 1-420, 440-1090 | 420-440 |
| app `panel.rs`, `frame.rs`, `platform.rs` | 960-1193; 57-82; 440-760 | rest: another area, or pure and tested |
| app `main.rs` | whole | - |
| app `capture.rs`, `headless.rs`, `paste_next.rs`, `hotkey_health.rs` | 1-400; 1-260; all; all | tests |
| app `typing_worker.rs`, `trigger_ctl.rs`, `selection.rs`, `session_end.rs` | 40-470; 185-600; all code; 10-110 | rest: tests or read in round 6 |
| app `placement.rs` | all code | tests. (`placement/platform.rs` does not exist in this snapshot) |

## 2. Findings

### P7-1 (low): a template that ends in a key can empty the clipboard and say "Copied"
- Effort: S. Proof: run (portable logic, on Linux with the fakes).
- Where: `snipdeck-app/src/usecase.rs:482-489` (`copy_rest`), reached from `:543` and `:550`.
- User steps: copy something. Use the template `On my way{key:enter}`. Bring another window to the front in the
  roughly half a second between the text going in and the Enter.
- What happens: the text was pasted and the user's clipboard was put back. The Enter is rightly held back, but
  `copy_rest` then copies "the rest", which is an empty text. The user's clipboard content is replaced by nothing,
  and the toast says it was copied because the window went away.
- What should happen: with no text left, the clipboard is not touched and the toast does not say "Copied".
- Same class: a template made only of keys, used with Copy, writes an empty text too.
- Why no test catches it: every test of this path has text after the key (`Done`).
- Tried to disprove: `Payload::new` (`snipdeck-platform/src/payload.rs:61`) refuses only an empty list of formats, not
  an empty text; the Windows writer (`windows/clipboard.rs:661`) has no check either; no caller checks. The in-flight
  branches on the remote do not touch this code. May be covered by an unseen branch (clipboard edges).
- Why low: the window has to change in that half second.
- Smallest fix: in `copy_rest`, when `from == text.len()`, write nothing and return an outcome that says the paste was
  cut short, not one that says "copied".
- Failing test: `a-proofs/platform-trailing-key-empties-clipboard.patch`
  (`a_key_at_the_end_that_cannot_go_out_leaves_the_clipboard_alone`). It fails today with:

  ```
  usecase.rs:1580: assertion `left == right` failed
    left: ["On my way", ""]
   right: ["On my way"]
  ```

### P7-2 (low): Caps Lock changed at a UAC prompt can stay wrong in the typing hook (gap in fix 15)
- Effort: S. Proof: read; needs Windows. Run: a scratch test shows that `missed` answers "no" once the mouse has moved.
- Where: `snipdeck-platform/src/windows/typing_hook.rs:529-531` (the re-read on a new foreground window) and
  `snipdeck-platform/src/typing.rs:306` (`HookHealth::missed`).
- User steps: Caps Lock is on. Do something that asks for an administrator password. At the prompt turn Caps Lock off,
  type the password. Back in the same window move the mouse and type an exact-case trigger, without Shift.
- What happens: the prompt is on another desktop, so the hook sees none of its keys (Learn, "Desktops"). Fix 15 reads
  Caps Lock again when the foreground window differs from the last one, after a lock, after a Shift while the lock is
  thought to be on, after a Caps Lock press, and when the 10 s check finds unseen input. Here the window is the same,
  and the mouse move makes the hook "seen" again, so the check finds nothing unless it ran during the prompt. Snipdeck
  reads small letters as capitals: the trigger does not fire until a Shift or Caps Lock is pressed.
- What should happen: Caps Lock is read again after the prompt.
- Why no test catches it: `typing.rs` tests cover presses the hook sees and hooks that stay lost, not unseen input
  followed by seen input.
- Tried to disprove: an elevated window (no desktop switch) is covered, because its handle differs from the last one;
  a lock is covered by `rearm`. No code listens for a desktop switch. Not verified: whether Windows reports another
  foreground window around the prompt, which would hide the fault.
- Why low: it needs a Caps Lock change inside the prompt, and the next Shift puts it right.
- Smallest fix: post `WM_READ_CAPS` on `EVENT_SYSTEM_DESKTOPSWITCH` (a WinEvent hook), or have the hook ask for it
  when the first event comes after a gap of a second or more.
- Failing test (sketch, the needed entry point does not exist yet): a `Classifier` with Caps on, input seen at 0 s and
  next at 8 s; assert that the event at 8 s asks for a new reading.

## 3. Checked and dropped

- Stale "target held" flag: every use takes it in `run_use_now` or `queue_use`. Left over only when a colour item stops
  being a colour in between; the front-window check still guards the paste.
- Tab after a hook overflow: the Tab path needs `!hooked.dropped`, and `put_back` posts a reset.
- Queued use with a changed Target: a different window in front gives a toast and no paste.
- Clipboard, single-instance guard and `is_running` with different ids: all use the same instance id.
- Dock size scaled twice: `read_on` sets `scale_percent` on each read.
- Drag along an edge past the monitor border: `drag_ctx` keeps the Panel's own monitor while sliding.
- Request or session end before the window is bound: kept in EARLY; an empty FLUSH means nothing to save.
- Early wake ending the loop in `updating.rs`: `WAITING.replace(false)`.
- Lock or quit during a paste: `drain_paste` runs before the clipboard is cleared.
- Timed clear while the clipboard is borrowed: `clipboard_borrowed` puts it off; `sequence_now_of` follows a put-back.
- Only one of the two hooks lost: the last input is compared at each tick, with a 60 s rest between restarts.
- Caps Lock key-up missed: the next key-up reads the true state again.
- Ctrl let go during the last look: the modifiers are read again before the keys go out.
- A second start deleting the first one's pasted files: folders are per instance and made after the guard.
- Tray icon used after destroy: the old icon is dropped after `NIM_MODIFY`.
- Clipboard history blocking the UI: worker thread, 2 s limit.
- Shift+Enter held in the eyedropper collects the same colour many times: `ColourRecents::push` keeps each colour once; at worst
  the count shown is too high and the limit of 64 is reached. The repeat flag of `WM_KEYDOWN` is not looked at.
- Strip region fed back by its own messages: `remember` skips a repeat; a refused region is deleted and the window made whole.
- A failed `SetClipboardData`: the memory block stays ours and is wiped and freed.
- `settings.json.bad` rotation dropping a file while a number is free: it stops at the first free number.
- A Quit while the start-up failure window is open: `quit_if_asking` answers that window.
- The Panel put back by the system on a monitor plugged in again, where it is docked: `remember_frame` leaves the frame
  alone; the next show or tuck places it at its edge. Where Windows puts it was not verified.
- A privacy marker block over 16 bytes reads as "no value" (`read_markers`): the known markers are a 4-byte number.

## 4. Do the round-6 fixes hold

By reading. "Needs Windows" means the live behaviour is not verified. The event orders tried in the second round are
below the table.

| Finding | Result |
|---|---|
| 7 | holds: the wait is before the last window check |
| 9 | holds by reading, needs Windows |
| 10 | holds |
| 15 | holds for key repeat, lock and elevated windows; gap at a UAC prompt, P7-2; needs Windows |
| 26 | holds by reading, needs Windows |
| 31 | holds by reading, needs Windows |
| 32 | holds |
| 37 | not in snapshot (planned for P9) |
| 38 | holds |
| 43 | holds by reading, needs Windows |
| 49 | not in snapshot: round 6 left it as a known case |
| 53, 54, 55 | hold |
| 56 | holds by reading, needs Windows |
| 57, 60, 78 | hold |

Event orders tried:

- 9: hook lost while the user types on: the last input runs ahead of the last one seen, so the 10 s check puts it back.
  Lost again within 60 s: it stays lost for up to about 70 s (the rest time is on purpose).
- 10: Ctrl held for the whole paste, with Backspaces: the modifiers are read just before the keys, and
  `keys.rs` tests all 16 held combinations. A key let go between that read and `SendInput` can still slip through.
- 15: Caps held and repeating; its key-up missed over an elevated window: the next key-up reads the true state again (run: a scratch test of this order passes).
  UAC prompt: P7-2.
- 26: OLE formats are skipped by name before they are asked for, whatever the order they are listed in.
- 31, 56: monitor unplugged while the tab is tucked, and while the Panel is open: the remembered places are not
  overwritten (`tests/dock.rs:1610`, `:1890`). Resolution change while tucked: `:1720`.
- 32: the clear comes due during a paste: it is put off, then follows the clipboard's new number. Another program copies
  during the paste: the restore is refused and the clear leaves that copy alone.
- 43: the owner hangs: it is not asked. An owner stuck for less than 5 s still passes, because Windows calls a window
  hung only after 5 s, so the wait is shorter, not gone.
- 53: all pixels with alpha 0 become opaque; one visible pixel keeps the picture's transparency.

## 5. Win32 calls compared with Microsoft Learn

Pages are under `https://learn.microsoft.com/en-us/windows/win32/`. No difference that is a fault, except P7-2.

| Page | What it says | Code |
|---|---|---|
| `api/winuser/nf-winuser-setclipboarddata` | the system owns the memory after success only; movable memory, unlocked | `Global::copy_of`, `into_clipboard`: same |
| `api/winuser/nf-winuser-openclipboard` | fails while another window has it open; close after each success | retries within a limit, a guard closes |
| `dataxchg/clipboard-operations` | a delayed format must be rendered on request and at exit | nothing is delayed: all is written at once |
| `dataxchg/clipboard-formats` | private and GDI ranges are not plain memory to copy; names of the privacy markers | `is_memory_format` leaves out 0x200-0x3FF; names match |
| `api/winuser/nf-winuser-enumclipboardformats` | order placed, each followed by its converted forms; 0 is the end or an error | put back in the same order; an error reads as the end |
| `api/winbase/nf-winbase-globalsize` | may be larger than asked for; 0 on failure | 0 is treated as absent |
| `api/winuser/nf-winuser-getclipboardsequencenumber` | rises on each change, and when a delayed format is rendered | number taken after the reads |
| `api/winuser/nf-winuser-ishungappwindow` | no answer for 5 s | see 43 above |
| `winmsg/lowlevelkeyboardproc` | called on the installing thread; a slow hook is removed silently; limit 1 s | own thread with a message loop; 1.5 s slack; 10 s check |
| `api/winuser/nf-winuser-setwindowshookexw` | a global hook covers the threads of one desktop | see P7-2 |
| `winstation/desktops` | the UAC prompt switches to the Winlogon desktop | see P7-2 |
| `api/winuser/nf-winuser-tounicodeex` | flag 0x4 leaves the keyboard state alone; below 0 is a dead key | same |
| `api/winuser/nf-winuser-getkeystate` | follows the key messages the thread has read | read on a new thread. That it starts from the present state is not on the page: needs Windows |
| `api/winuser/nf-winuser-getlastinputinfo` | for this session only; the time may go back | wrapping difference |
| `api/winuser/nf-winuser-sendinput` | one call is not mixed with other input; held keys are not reset; a UIPI block is not reported | one batch, held keys read first |
| `api/winuser/nf-winuser-setforegroundwindow`, `nf-winuser-getforegroundwindow` | may be refused; may be null | the front window is checked afterwards |
| `api/shellapi/nf-shellapi-shell_notifyiconw` | set the version after every add | `add_icon` does, and removes the icon if that fails |
| `api/synchapi/nf-synchapi-createmutexw`, `nf-synchapi-openmutexw` | gone with its last handle; "not found" error when absent | only that error means "not running" |
| `api/winuser/nf-winuser-enumdisplaymonitors`, `nf-winuser-monitorfrompoint` | null arguments list all monitors; nearest one on request | same |
| `api/winuser/nf-winuser-setwindowrgn` | the system owns the region after success | deleted only on failure |
| `api/winuser/nf-winuser-registerhotkey`, `inputdev/wm-keydown` | ids up to 0xBFFF; repeats are sent unless asked not to | ids 1-23 in the eyedropper; repeats dropped in section 3 |
