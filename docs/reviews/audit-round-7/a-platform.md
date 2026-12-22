# Platform audit (suite A), round 7, snapshot 2375fcc

Paths are under `crates/`. Nothing here ran on Windows. Windows code was read only, without looking up Microsoft Learn.

Count: critical 0, high 0, medium 0, low 1.

## 1. Coverage

### Pass A: the diff e370ee295664..HEAD

| File | Lines read | Not read, why |
|---|---|---|
| `snipdeck-shell` | no changes in the diff | - |
| platform `cf_html.rs`, `keys.rs`, `pipeline.rs`, `regional.rs`, `route.rs`, `testing.rs`, `typing.rs`, `win_formats.rs`, `data_record.rs`, `tray.rs` | whole diff | - |
| platform `windows/{regional,single_instance,target,tray,typing_hook,screen}.rs` | whole diff | - |
| platform `windows/clipboard.rs` | diff, plus 215-250, 770-850 | end of the diff in its tests: output cut |
| app `main.rs`, `host.rs`, `typing_worker.rs`, `doctor.rs`, `updating.rs`, `dock_ctl.rs` | whole diff | - |
| app `use_ctl.rs`, `usecase.rs`, `trigger_ctl.rs`, `grab_ctl.rs`, `held.rs`, `frame.rs`, `platform.rs`, `binding.rs`, `panel.rs` | whole diff | - |
| app `settings.rs` | the geometry part (60-170) | the rest: another area |
| app `open_failure.rs`, `paths.rs`, `toast_ctl.rs` | none | time |

### Pass B: gaps of round 6

| File | Lines read | Not read, why |
|---|---|---|
| platform `eyedrop.rs` (portable) | 86-260, 372-500, 750-1050, 1110-1300 | 260-372, 500-750, 1300-1607 (painting, key tables, glue): time |
| platform `win_logic.rs` | 1-640 | 640 on: tests |
| platform `hotkey_table.rs`, `clipboard_watch.rs` | 1-235; 1-260 | tests |
| platform `windows/hotkey.rs`, `windows/typing_hook.rs` | 180-441; 262-365, 486-585 | rest read in round 6 |
| platform `windows/dpapi.rs` | 1-130 | tests |
| platform `windows/clipboard_history.rs`, `windows/hello.rs` | whole | - |
| platform `windows/{explorer_menu,erase}.rs` | whole | - |
| platform `windows/file_dialog.rs` | 1-220 of 298 | folder picker: time |
| platform `windows/{package,strip_region,dwm,exception}.rs`, `windows/eyedrop.rs` painting and HDR | none | time; suite B read them in round 6 (not the painting) |
| app `usecase.rs` | 60-620, 955-1012, 1516-1595, 1700-1735 | rest: not a paste path |
| app `use_ctl.rs` | 84-128, 325-366, 495-980, 982-1262, 1290-1960 | rest: another area |
| app `dock_ctl.rs` | 1-420, 440-1090 | 420-440 |
| app `panel.rs`, `frame.rs`, `platform.rs` | 960-1193; 57-82; 440-760 | rest: another area, or pure and tested |
| app `main.rs` | 1-1480, 1660-1715 | 1480-1660: time |
| app `capture.rs`, `headless.rs`, `paste_next.rs`, `hotkey_health.rs` | 1-400; 1-260; all; all | tests |
| app `typing_worker.rs`, `trigger_ctl.rs`, `selection.rs`, `session_end.rs` | 40-470; 185-600; all code; 10-110 | rest: tests or read in round 6 |
| app `placement/platform.rs` | - | no such file in this snapshot; `placement.rs` not read: time |

## 2. Findings

### P7-1 (low): a template that ends in a key can empty the clipboard and say "Copied"
- Effort: S. Proof: read (the proving test had not run when this was saved).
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
  (`a_key_at_the_end_that_cannot_go_out_leaves_the_clipboard_alone`).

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

## 4. Do the round-6 fixes hold

By reading. "Needs Windows" means the live behaviour is not verified.

| Finding | Result |
|---|---|
| 7 | holds: the wait is before the last window check |
| 9 | holds by reading, needs Windows |
| 10 | holds |
| 15 | holds by reading, needs Windows |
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
