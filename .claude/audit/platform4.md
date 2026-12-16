# Audit 4: platform
Snapshot c7e8365d. Read-only; nothing built or run. Read: the whole diff 9168f077..c7e8365d for
`crates/snipdeck-platform` and for `selection.rs`, `usecase.rs`, `controller/use_ctl.rs`, `controller/trigger_ctl.rs`,
`platform.rs`, `main.rs`, `native_window.rs`; then by line range `selection.rs` (:1-95), `pipeline.rs` (:150-395),
`windows/clipboard.rs` (:1-75, :835-1075, :1255-1320, :1479-1503), `windows/package.rs` (:55-110), `windows/erase.rs`,
`windows/clipboard_history.rs`, `windows/exception.rs`, `controller/use_ctl.rs` (:785-1000, :1170-1340),
`controller/trigger_ctl.rs` (:276-460), `host.rs` (:112-170), `startup.rs`, release workflows, installer languages.
Not re-read this round (unchanged since 9168f077, read in audit 3): `typing_hook.rs`, `keyboard.rs`, `target.rs`,
`hotkey.rs`, `single_instance.rs`, `tray.rs`, `eyedrop.rs`, `hello.rs`, `dpapi.rs`, `autostart.rs`.
Could not verify: everything. All of it is Windows-only code read on Linux ("unverified on Windows" applies to every
row and finding below). No high or critical was found, so no second-look section applies.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M13 / platform 1 | Selection template puts the selected text into Recent | fixed | `crates/snipdeck-app/src/controller/use_ctl.rs:987-992` closes the Recent gate before `selection::capture` and re-syncs it after; the Target's queued update is taken by the restore's drain without the listener (`windows/clipboard.rs:1303, 1484-1503`) |
| platform 2 | Queued clipboard update inside a restore closes the clipboard under it | fixed | `crates/snipdeck-platform/src/windows/clipboard.rs:1484-1503`: the drain only calls `note_update_in_ledger`, nothing opens the clipboard a second time (side effect: new finding 3) |
| platform 3 | Class brush deleted while the class still uses it | fixed | `crates/snipdeck-platform/src/windows/erase.rs:62-68`: reads the class brush back, deletes the new brush and returns false when the set was refused |
| platform 4 (PLATFORM-36) | Release toolchain floats on stable; smoke test is `--check-db` only | open (low) | `.github/workflows/release.yml:215, 237, 275`, `release-build.yml:36`, `rust-toolchain.toml:2` |
| platform 5 (PLATFORM-39) | Launcher pinned-hash file has no entries | open (low) | `tools/launcher/release-sha256.txt` has no non-comment line |
| platform 6 (PLATFORM-41) | No ARM64 build | open (info) | no `aarch64`/`arm64` in `.github/workflows/release*.yml` |
| platform 7 | Setup has no Simplified Chinese | open (info), now written down as a choice | `packaging/inno/snipdeck.iss` `[Languages]` comment: "Inno 6 does not ship Chinese Simplified, so that one falls back to English here" |
| platform 8 | Packaged build waits without a limit at start-up | fixed | `crates/snipdeck-platform/src/windows/package.rs:69, 86-101`: `on_worker_for(ACTIVATION_WAIT = 2 s, ..)` with `recv_timeout`; over it the app starts with its window |
| panel 3 (platform caller) | Taking back an expansion over 512 characters erases only 512 | fixed | `crates/snipdeck-app/src/usecase.rs:320-325`: no undo is offered over `MAX_BACKSPACES` or when a character has several code points |
| recent 13 | `held_after_release` waits up to 1 s on the calling thread | open (low) | `crates/snipdeck-platform/src/pipeline.rs:384-396` unchanged |
| extras 12 | SEH filter allocates and writes a file in a damaged process | open (low) | `crates/snipdeck-platform/src/windows/exception.rs:38-50` unchanged |

Tally: 5 fixed, 6 open (4 low, 2 info), 0 partly, 0 regressed.

## New findings

### platform 1. [medium] `{clipboard:2}` and the Windows-history import wait on WinRT on the UI thread with no time limit
- Where: `crates/snipdeck-app/src/host.rs:155-169` (called from `controller/use_ctl.rs:1000`),
  `crates/snipdeck-app/src/settings_binding.rs:439-443`, `crates/snipdeck-platform/src/windows/clipboard_history.rs:36, 62`
- Scenario: the user uses a template that names an older clipboard entry (`{clipboard:2}` and up), or opens the
  import preview for the Windows clipboard history. The controller thread (the UI thread, an STA) calls
  `GetHistoryItemsAsync().join()` and then `GetTextAsync().join()` once per history item. If Windows
  answers late or needs the calling thread to finish the call, every Snipdeck window freezes; there is no way out
  but ending the process. Second effect: Microsoft's page for `Clipboard` says the clipboard can be reached only
  "when the calling application is in focus"; during a paste the Target has the focus, so the read may come back
  as access denied and the placeholder is filled with nothing, silently.
- Evidence: `read_history` calls `read_current_session()` inline ("Blocks until Windows answers", host.rs:156).
  The platform function says the opposite of how it is used: "call [`read_current_session`] from a worker thread,
  not the UI thread" (`windows/clipboard_history.rs:5`) and "call it off the UI thread"
  (`clipboard_history.rs:44`). `settings_binding.rs:440` only asserts "it returns at once in practice". Any result
  but `Entries` becomes an empty list with no message (host.rs:159-163). Audit 3 fixed the same pattern for the
  startup task (2 s limit, `package.rs:86-101`) but not here.
- Why tests miss it: `FakeClipboard::read_history` returns a field; the WinRT path has never run ("UNVERIFIED",
  `windows/clipboard_history.rs:8-11`).
- Fix direction: run the read on a worker (MTA) thread and wait with a limit of a second or two, as
  `package.rs::on_worker_for` does; treat a time-out as "no history". Have the owner try `{clipboard:2}` while
  pasting into Notepad and say in the toast when the history could not be read.

### platform 2. [medium] The restore of the earlier clipboard follows the first read by anyone, 50 ms later
- Where: `crates/snipdeck-platform/src/pipeline.rs:244-262` (`SETTLE` = 50 ms, :28),
  `crates/snipdeck-platform/src/windows/clipboard.rs:503-505, 960-976`
- Scenario: (a) a clipboard tool that does not honour the privacy markers (or a VM / remote-session clipboard
  bridge) reads the item the moment it is written. That counts as "the Target asked"; 50 ms later the earlier
  clipboard is put back. A Target that handles Ctrl+V later than that pastes the user's old clipboard, not the
  item, and the toast still says "Pasted" (it now goes up when the keys go out, `use_ctl.rs:890-893`). (b) a
  Target that reads the clipboard in more than one open/close (first one format, later another) gets the item
  for the first read and the old clipboard for the next.
- Evidence: `None if clipboard.render_requested(written) => { self.requested = Some(now) ..}` then
  `if now - requested < SETTLE { return None }` then `clipboard.restore(..)`. `render_requested` is true after the
  first `WM_RENDERFORMAT` from any process. The code says so itself: "any reader's request counts, not only the
  Target's ... the restore may then beat the Target's own read" (`windows/clipboard.rs:31-34`). The restore does
  wait while another window holds the clipboard open, so a Target that reads everything in one open is safe.
- Why tests miss it: the fake answers "asked" after N polls and has one reader. The owner test list has
  "Clipboard manager records nothing" with Ditto/CopyQ marked optional (`tools/windows-test/tests/m2-platform.json:14, 126`);
  nothing checks that a paste still lands the item when such a tool is running.
- Fix direction: count a request only after the paste key went out (ignore renders before `started`), and after the
  first request wait until no further `WM_RENDERFORMAT` came for a longer quiet time (150 to 300 ms) before the
  restore. Make the owner test "paste with Ditto/CopyQ running and in a Remote Desktop window" a required step
  before release.

### platform 3. [low] A copy made in the moment of a restore never reaches Recent
- Where: `crates/snipdeck-platform/src/windows/clipboard.rs:1267, 1303, 1484-1503`
- Scenario: Recent is on. The user copies something in the ~60 ms between a Snipdeck paste and its restore (or
  during a selection capture). The restore is rightly refused, the copy stays on the clipboard, but its
  `WM_CLIPBOARDUPDATE` was taken out of the queue by the drain and only the ledger heard of it. The copy is
  missing from Recent.
- Evidence: the fix for audit 3 platform 2 replaced `DispatchMessageW` with `note_update_in_ledger(hwnd)`; the
  message is removed (`PM_REMOVE`) and `report_change` is not called later.
- Why tests miss it: Windows-only, needs a message ordering no test makes.
- Fix direction: remember that an update was drained and call `report_change` once after the restore job has
  closed the clipboard (the listener then sees `own` for our restore, or the foreign copy).

### platform 4. [low] Taking back an expansion while its paste still waits loses the earlier clipboard
- Where: `crates/snipdeck-app/src/controller/trigger_ctl.rs:406-457`
- Scenario: a typed code expands; the user presses Backspace before the expansion's own restore has run (within
  about 60 ms of the text appearing, or up to 2 s when the Target never asked). `undo_expansion` starts a second
  pipeline run while `self.paste` still holds the first one's snapshot: the second run snapshots the expansion
  text as "the earlier clipboard" and puts that back; the first run's restore is then refused. The clipboard ends
  up holding the expansion, and what the user had copied before is gone.
- Evidence: `undo_expansion` calls `pipeline::use_item_erasing` directly; it does not go through `begin_use`
  (`use_ctl.rs:851-866`), which every other use does so "two pastes would [not] share one clipboard".
- Why tests miss it: the undo tests drain the paste before pressing Backspace.
- Fix direction: call `begin_use()` first in `undo_expansion` and return false when it refuses.

## Dropped candidates
- Late answer to the selection Ctrl+C (after the 400 ms wait) lands in Recent and replaces the clipboard: needs a Target slower than 400 ms; the gate fix covers the normal case.
- `show_notice` runs `MessageBoxW` with no owner on its own thread (`platform.rs:591-601`): the thread ends with the process; shown once (`running_notice_seen`).
- "Pasted" toast shown at key-out and the paste then fails: `finish_use` shows the failure toast after it (`use_ctl.rs:944-947`).
- `begin_use` sleeps on the UI thread: capped at 200 ms (`controller.rs:111`).
- `drain_paste` at quit and lock is a loop with a sleep: ends at `RENDER_WAIT_CAP` (2 s), `pipeline.rs:251`.
- Sensitive item's text in the new "Pasted <name>" toast: a sensitive item stores an empty preview (`snipdeck-core/src/item.rs:127-130`), so only its title shows.
- `protect(b"")` now returns an error (`windows/dpapi.rs:81`): a comment and test change only; callers already handle `Err`.
- `set_strip_look` (new DWM calls, `windows/dwm.rs:67-75`): plain attribute sets through the existing `apply`; nothing on Windows 10.
- A hotkey conflict or missing tray makes every sign-in start with both windows (`startup.rs:43-50`): intended and documented there.
- Non-Windows stubs: `read_history` empty, `show_notice` and `set_strip_look` no-ops; nothing reachable that panics.

## Not verified
- Everything Windows-only: no row or finding above was run on Windows.
- New finding 1: whether `join()` on the UI thread hangs or only stalls, and whether the history read is refused when
  Snipdeck is not in focus, can only be seen on Windows (the focus rule is from Microsoft's `Clipboard` class page).
- New finding 2: which clipboard tools ignore `ExcludeClipboardContentFromMonitorProcessing`, and how Chrome, Word
  and a Remote Desktop window read (one open or several), are not known from source.
- Unsafe/FFI code unchanged since 9168f077 was not re-read; audit 3's "clean areas" stand as they were.
- PR 119 and PR 121 diffs and `reconcile.md` do not touch any file named in the new findings (grep).
