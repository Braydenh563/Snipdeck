# Platform audit 3 (snapshot 9168f077)

## Scope and method (files read, what was not verified)

Read only, from the snapshot of `origin/claude/compassionate-pascal-pod8ux` @ 9168f077. Nothing was built or
run. Paths below are snapshot paths; `P/` is `crates/snipdeck-platform/src/`, `A/` is `crates/snipdeck-app/src/`.

Read in full: `P/windows/clipboard.rs`, `keyboard.rs`, `target.rs`, `typing_hook.rs`, `single_instance.rs`,
`tray.rs`, `eyedrop.rs` (to the tests at :1956), `hello.rs`, `dpapi.rs`, `erase.rs`, `edge_reset.rs`,
`screen.rs`, `hotkey.rs` (to :400), `package.rs`, `autostart.rs`, `window_style.rs`, `dpi.rs`, `dwm.rs`,
`hidden_window.rs` (:150-313), `A/native_window.rs`, `A/platform.rs` (:40-478), `A/selection.rs` (:30-93),
`P/pipeline.rs` (:290-396).

Read by search and line ranges: `P/win_logic.rs`, `P/handover.rs`, `P/instance_names.rs`, `P/chord.rs`,
`P/hotkey_table.rs`, `P/system_look.rs`, `P/windows/system_look.rs`, `file_dialog.rs`, `paint_diag.rs`,
`console.rs`, `dll_search.rs`, `A/main.rs`, `A/host.rs`, `A/session_end.rs`, `A/recent.rs`,
`A/controller/use_ctl.rs`, `A/controller/recent_ctl.rs`, `A/screen_clip.rs`, `A/main_binding.rs` (:1160-1180),
`packaging/inno/snipdeck.iss`, `packaging/msix/AppxManifest.xml`, `.github/workflows/*.yml`,
`rust-toolchain.toml`, `tools/launcher/release.ps1`, `release-sha256.txt`.

Not read: `P/windows/exception.rs`, `clipboard_history.rs`, `data_record.rs`, `app_description.rs`,
`shell_open.rs`, `message_box.rs`, `update_region.rs`, `regional.rs`; `A/key_provider.rs`, `A/repaint.rs`,
`A/diag.rs`; the `[Code]` section of the installer beyond the lines cited.

Not verified: everything. All of this is Windows-only code read on Linux. No finding and no "fixed" row was
exercised on Windows; "fixed" means the code that the earlier finding asked for is present at the cited
line. The behaviour of `OpenClipboard` when the same window already holds the clipboard (finding 2) is from
memory of the Win32 contract, not from a run. One library fact was checked by reading the source of
`windows-result` 0.4.1 (see Dropped).

Open branches checked with `git diff 9168f077 origin/claude/<b> -- <path>`: dropdowns, template-help,
boards-manage, boards-drag, ci-split, edge-polish. dropdowns, template-help, boards-manage and boards-drag
differ from the snapshot in this area only by lacking the edge-reset files (they are behind it). edge-polish
is dated 15 Nov and is 1849 commits behind the snapshot; its copies of the files cited below hold the same
code. ci-split changes only `ci.yml` (splits the Linux job). `claude/perf-lag` and `claude/symbols-math-runes`:
not on remote, could not check.

## Earlier findings: status

| id / title | status | evidence |
|---|---|---|
| PLATFORM-1 session end does not flush | fixed | `P/win_logic.rs:511-535`, `P/windows/tray.rs:598-609`, `A/main.rs:755-768` |
| PLATFORM-2 second launch lacks AllowSetForegroundWindow | fixed | `P/windows/single_instance.rs:588` |
| PLATFORM-3 failed hotkey never retried | fixed | `A/host.rs:697` (`retry_failed`), tests :853-866 |
| PLATFORM-4 no hotkey check after resume or unlock | fixed | `P/system_look.rs:126-135`, `A/main.rs:261-262` |
| PLATFORM-5 no reserved chords | fixed | `P/chord.rs:71-79, 418-427` |
| PLATFORM-6 swapping two chords fails | fixed | `A/settings_binding.rs:197, 3103-3117`, `P/hotkey_table.rs:350` |
| PLATFORM-7 own-action conflict worded as another app | fixed | `P/hotkey_table.rs:40, 115, 162` (`OwnAction`) |
| PLATFORM-8 alternatives not probed | fixed | `P/windows/hotkey.rs:162` (`probe`) |
| PLATFORM-9 OEM key labels US-only | fixed | `P/windows/hotkey.rs:315-328`, `P/chord.rs:536` |
| PLATFORM-10 timed-out commands still run, unbounded join | fixed | ticket: `P/windows/hotkey.rs:184-188, 268-271`; bounded drop :192-223 |
| PLATFORM-11 OS error code not surfaced | fixed | `P/hotkey_table.rs:45-47`, `A/platform.rs:169` |
| PLATFORM-12 autostart ignores StartupApproved and a stale path | fixed | `P/windows/autostart.rs:151-162, 236-262` |
| PLATFORM-13 Setup leaves the StartupApproved value | fixed | `packaging/inno/snipdeck.iss:150` |
| PLATFORM-14 MSIX startup task blocks the UI, DisabledByUser not explained | fixed | `P/windows/package.rs:140-159` (worker, callback), :116-126, :181-209 (cached state). One blocking read stays at start-up, see finding 8 |
| PLATFORM-15 no app manifest | fixed | `crates/snipdeck-app/build.rs:22-23, 68`, `snipdeck.manifest` |
| PLATFORM-16 dll_search doc overpromises | fixed | `P/windows/dll_search.rs:8` |
| PLATFORM-17 file dialogs modal on the UI thread | fixed | `P/windows/file_dialog.rs:54-69` |
| PLATFORM-18 no DONTADDTORECENT | fixed | `P/file_dialog.rs:141-187` |
| PLATFORM-19 title bar ignores the app theme | fixed | `P/windows/dwm.rs:55-57`, `A/native_window.rs:797-801` |
| PLATFORM-20 no version gates, corner preference | fixed | `P/dwm_look.rs:7-62`, `P/windows/dwm.rs:22-33, 61-63`. `MinVersion=10.0.18362` (`snipdeck.iss:58`) is still untested on Windows 10 |
| PLATFORM-21 accent from ColorizationColor | fixed | `P/windows/system_look.rs:157-167` |
| PLATFORM-22 console output after the prompt | fixed (documented) | `P/windows/console.rs:9` |
| PLATFORM-23 tray NIM_ADD not retried | fixed | `P/windows/tray.rs:219, 333-385` |
| PLATFORM-24 tray icon not reloaded on DPI change | fixed | `P/windows/tray.rs:389-398, 566-571` |
| PLATFORM-25 NIN_KEYSELECT twice, click delay | fixed | `P/windows/tray.rs:507, 519-526` |
| PLATFORM-26 second launch silent when the first hangs | fixed | `A/platform.rs:416-417`, `A/main.rs:296-299`, `P/windows/single_instance.rs:596-613` |
| PLATFORM-27 default DACL, guessable names | fixed | `P/windows/single_instance.rs:116-194` |
| PLATFORM-28 instance id not per data folder | fixed | `A/main.rs:283-287` |
| PLATFORM-29 no argument hand-over, associations, protocol, alias | fixed | `P/handover.rs:100-190` (allow-list, lone argument), `snipdeck.iss:154-161`, `AppxManifest.xml:84-87` |
| PLATFORM-30 installer messages English only | fixed for 6 languages | `snipdeck.iss:77-124`. Simplified Chinese is still missing, see finding 7 |
| PLATFORM-31 erase ignores a custom data folder | fixed | `snipdeck.iss:151, 172-175, 298-339`, `P/data_record.rs` |
| PLATFORM-32 no downgrade guard, relaunch visible | fixed | `snipdeck.iss:119-124` (warning), :163-165, :189-193 (`--hidden`) |
| PLATFORM-33 MSIX uninstall deletes the library | mitigated | `A/main.rs:393-395` (copy to Documents), :718 (reminder). Not read in full |
| PLATFORM-34 MSIX target sizes, resources.pri | fixed | `scripts/make_msix_assets.py:68-69`, `packaging/msix/README.md:51-70` |
| PLATFORM-35 dev build uses the console subsystem | fixed | `A/main.rs:12` |
| PLATFORM-36 unpinned toolchain, no GUI smoke test | still open | finding 4 |
| PLATFORM-37 launcher force-kills the hidden app | fixed | `tools/launcher/core.ps1:283-307` |
| PLATFORM-38 file named `--cjk` | fixed | no tracked file starts with `-` at 9168f077 |
| PLATFORM-39 no committed sha256 pins | still open | finding 5 |
| PLATFORM-40 paint_diag I/O inside hooks | fixed | `P/windows/paint_diag.rs:20, 60, 81-104` |
| PLATFORM-41 no ARM64 build | still open | finding 6 |
| final2: `eyedrop.rs:453`, `hello.rs:137` allocation sizes "unverified" | read, no defect found | `hello.rs:134-140` sizes the buffer from `UnconsumedBufferLength` of an RSA signature; `eyedrop.rs:1889` slices `cells.len()` = 121 pixels of an 11 x 11 DIB |
| final2: tray, typing hook, password probe, docking/DWM, eyedropper, Hello, hand-over, clipboard restore "unverified on Windows" | unchanged | still read-only; see Scope |

## New and still-open findings, most severe first

### 1. medium: A template that uses the selection puts the selected text into Recent
`crates/snipdeck-app/src/selection.rs:76`, `crates/snipdeck-platform/src/windows/clipboard.rs:1010-1017, 1032-1045`, `crates/snipdeck-app/src/controller/use_ctl.rs:828-834`

- **Scenario:** Recent is on. The user selects a paragraph in Word and uses an item whose template has
  the selection placeholder. Snipdeck sends Ctrl+C to Word to read the selection. Word's copy is an
  ordinary clipboard change from another app, so the Recent listener stores the paragraph as a Recent
  entry. The user never copied it, and it stays in the library until Recent's own expiry.
- **Evidence:** `capture` sends the copy with the listener untouched:
  `if ready && env.keyboard.send(&copy_sequence(held)).is_ok() {` (`selection.rs:76`). The listener only
  skips Snipdeck's own writes: `if owner == Some(hwnd) { return ClipboardChange { own: true, ..` and
  otherwise reads the text (`clipboard.rs:1033-1061`). `report_change` runs whenever
  `watch.gate.is_open()` (:1015), and the gate is set only from settings and lock state:
  `gate.set(self.recent_settings().collecting() && !self.library_locked())` (`recent_ctl.rs:110`).
  `RecentCapture::consider` (`A/recent.rs:210-236`) has no rule for a copy Snipdeck asked for.
- **Why tests miss it:** `selection.rs` tests use `FakeClipboard`, which has no listener; Recent tests
  feed observations by hand. Nothing joins the two.
- **Fix direction:** close the gate (or set a "copy requested by us" flag the listener reports as `own`)
  from before the Ctrl+C until after `restore_forced`, including the update that arrives late.
- **Open branches:** none touch `selection.rs`, `recent_ctl.rs` or `clipboard.rs`.
- **Verified by:** second read of the three call sites and of `connect` (`A/platform.rs:421-425`), where
  the only filter installed is the gate. Unverified on Windows.

### 2. low: Reading a queued clipboard update inside a restore closes the clipboard under it
`crates/snipdeck-platform/src/windows/clipboard.rs:1298` (also :1262), with :1043 and :1528-1533

- **Scenario:** Recent is on. During a selection capture the Target's copy posts `WM_CLIPBOARDUPDATE`.
  If the restore job starts while that message is still queued (the job loop at :857 takes every queued
  job in one pass, so a restore sent right after the last read can run first), the restore opens the
  clipboard, then dispatches the update. The listener opens the clipboard again on the same window and
  its guard closes it. `EmptyClipboard` then fails, and the user's earlier clipboard is not put back:
  the selected text stays on the clipboard.
- **Evidence:** `let open = OpenGuard::open(hwnd, RESTORE_OPEN_BUDGET)...; drain_clipboard_updates(hwnd);
  unsafe { EmptyClipboard() }.map_err(...)?;` (:1297-1300). The drain dispatches to `clipboard_updated`
  -> `report_change` -> `observe_change`, which does `let Some(_open) = OpenGuard::open(hwnd,
  READ_OPEN_BUDGET)` (:1043); `Drop for OpenGuard` calls `CloseClipboard()` (:1532). The clipboard has no
  open count.
- **Why tests miss it:** the job runs only on Windows and needs a message ordering no test creates.
- **Fix direction:** in the drain, update only the ledger (do not call `report_change`), or have
  `observe_change` skip its own open when the thread already holds the clipboard.
- **Open branches:** none.
- **Verified by:** second read of :997-1021, :1257-1311, :1478-1496. The race window is narrow. That a
  second `OpenClipboard` by the same window succeeds is unverified on Windows; if it fails instead, the
  only effect is a skipped Recent observation.

### 3. low: A refused class-brush change deletes the brush the window class still uses
`crates/snipdeck-platform/src/windows/erase.rs:57-69`

- **Scenario:** the theme changes and `SetClassLongPtrW` fails (a window that is closing). The old brush
  is deleted although the class still points to it, so later windows are erased with a dead brush (a
  white or unpainted flash), and the function records the new colour and never retries.
- **Evidence:** `let _ = SetClassLongPtrW(HWND(hwnd as *mut _), GCLP_HBRBACKGROUND, brush.0 as isize);
  let old = BRUSH.swap(brush.0 as isize, Ordering::Relaxed); if old != 0 { let _ =
  DeleteObject(HGDIOBJ(old as *mut _)); }` then `COLOUR.store(colour + 1, ..); true`. The comment above
  says "a stale handle makes `SetClassLongPtrW` fail, and the brush is then deleted again", which the
  code does not do.
- **Why tests miss it:** Windows-only, and no test makes the call fail.
- **Fix direction:** read the class brush back with `GetClassLongPtrW`; if it is not the new brush,
  delete the new one, keep `BRUSH` and `COLOUR`, return false.
- **Open branches:** edge-polish has the same lines.
- **Verified by:** second read of the function and its caller (`A/native_window.rs:825-829`, a live
  window of the UI thread, so the failure is rare).

### 4. low (PLATFORM-36, still open): release builds use whatever stable is current, and the smoke test never opens a window
`.github/workflows/release.yml:209, 220-223, 260-261`, `.github/workflows/release-build.yml:36`, `rust-toolchain.toml:2`

- **Scenario:** a new stable Rust changes behaviour on the release day; the release is built with a
  compiler no CI run used. A build whose window, tray or hotkey start-up fails on Windows still ships,
  because the only run is `--check-db`.
- **Evidence:** `rustup toolchain install stable --profile minimal`; `channel = "stable"`;
  `Start-Process ... -ArgumentList "--check-db","--data-dir",$data`.
- **Why tests miss it:** this is the test gap itself.
- **Fix direction:** `CLAUDE.md` chooses the newest stable on purpose, so keep that but record the
  version in the release notes; add a start, `--quit` round trip on the Windows runner as the smoke test.
- **Open branches:** ci-split changes `ci.yml` only; not fixed there.
- **Verified by:** second read of both workflow files.

### 5. low (PLATFORM-39, still open): the launcher's pinned-hash file has no entries
`tools/launcher/release-sha256.txt:1-7`, `tools/launcher/release.ps1:95-116`

- **Scenario:** `Snipdeck.bat` downloads a release zip. With no pin it checks the zip only against the
  `.sha256` published next to it, which anyone able to replace the zip can replace too.
- **Evidence:** the file holds comments only; "A release with no line here is checked against the
  published .sha256 file only (the launcher says so)".
- **Why tests miss it:** `selftest.ps1` tests the parser, not that pins exist.
- **Fix direction:** add each release's line when it is published (a release-workflow step that opens a
  PR), or drop the pin file and rely on the attestation.
- **Open branches:** none.
- **Verified by:** second read of the file and of `Get-PinFilePath` users.

### 6. info (PLATFORM-41, still open): no ARM64 build
`.github/workflows/release.yml`, `release-build.yml` (no `aarch64` target); `packaging/inno/snipdeck.iss:53`, `packaging/msix/AppxManifest.xml:33` already take an architecture

- **Scenario:** on a Windows-on-ARM laptop Snipdeck runs emulated; the keyboard and mouse hooks then
  run emulated code on every key press.
- **Evidence:** `grep aarch64\|arm64 .github/workflows` finds nothing.
- **Why tests miss it:** not a test matter.
- **Fix direction:** add `aarch64-pc-windows-msvc` to the release matrix once x64 is verified.
- **Open branches:** none.
- **Verified by:** search of the workflows.

### 7. info: Setup has no Simplified Chinese although the app does
`packaging/inno/snipdeck.iss:77-85`, `crates/snipdeck-ui/lang/zh-Hans`

- **Scenario:** a zh-Hans user gets an English installer for an app that is then in Chinese.
- **Evidence:** `[Languages]` lists english, german, spanish, french, japanese, brazilianportuguese.
- **Why tests miss it:** `scripts/installer_check.py` checks that each listed language has every
  message, not that every app language is listed.
- **Fix direction:** vendor the unofficial `ChineseSimplified.isl` and add its custom messages, or
  record the gap as a decision.
- **Open branches:** edge-polish's installer is older; not fixed there.
- **Verified by:** second read of the section and the `lang` folder listing.

### 8. info: the packaged build waits without a limit for Windows at start-up
`crates/snipdeck-platform/src/windows/package.rs:65-77, 84-100`

- **Scenario:** Store build only. If `AppInstance::GetActivatedEventArgs` does not return, `main`
  never continues: no window, no tray.
- **Evidence:** `on_worker(...)` ends in `.join()` with no timeout, and `launched_by_startup_task` is
  documented as called "once, early in `main`".
- **Why tests miss it:** needs an installed MSIX.
- **Fix direction:** wait on a channel with a timeout of a second or two and treat a timeout as "not
  started by the task".
- **Open branches:** none.
- **Verified by:** second read of both functions. Unverified on Windows.

## Dropped after second look

- `set_delayed` (`clipboard.rs:1537-1547`) treating a NULL `SetClipboardData` return as failure: `windows-result` 0.4.1 `Error::code()` returns `HRESULT(0)` for an empty error, so `is_ok()` is true.
- Session-end flush stalls when the UI thread is inside `WinTray::call` at that instant: both waits are bounded (3 s, 5 s) and it needs a tray update in the same moment as the shutdown.
- `forget_pasted_files` (`clipboard.rs:343-357`) joins the earlier deletion on the UI thread: needs a deletion still running when the next clipboard clear is due.
- Foreground UWP apps all named `ApplicationFrameHost.exe`: known and handled (`A/panel.rs:1048`, "Windows app").
- Edge reset on a frameless window gets no `WM_NCLBUTTONDBLCLK`: it is installed on the Main window only (`A/main_binding.rs:1171`), which has a native frame.
- `snipdeck:` URL or `.snipdeck` path used to inject options: `P/handover.rs:100-190` takes three fixed URLs, an absolute `.snipdeck` path, and refuses any other argument beside them.
- Installer `AppMutex=Snipdeck-main` no longer matching the per-user mutex names: the first instance also holds `Local\Snipdeck-main` (`P/instance_names.rs:120-122`, checked by `scripts/installer_check.py`).
- Hotkey thread join unbounded (part of PLATFORM-10): the drop waits 300 polls of 10 ms and then detaches (`hotkey.rs:192-223`).

## Clean areas (checked, nothing found)

- `keyboard.rs`: one `SendInput` per chord, stuck keys released after a partial send, own input tagged.
- `typing_hook.rs`: injected input skipped by tag, AltGr handled, no blocking work in the hook.
- `target.rs`: foreground hook, integrity check before paste, UI Automation calls off the UI thread.
- `single_instance.rs`: owner-only security descriptor, mailbox bounds, acknowledgement wait.
- `tray.rs`, `hidden_window.rs`: handler pointer lifetime, `WM_CLOSE` kept from destroying the window, panics caught in the window procedure.
- `hotkey.rs`: ticket cancel, rollback through `HotkeyTable`, layout labels.
- `eyedrop.rs`: GDI objects and DCs released by guards in a stated drop order, per-monitor capture, re-entrancy guarded with `try_borrow`, panics caught, fallback hotkeys unregistered on drop.
- `dpapi.rs`: current-user scope, no UI, output wiped and freed. `hello.rs`: worker thread, statuses mapped, signature zeroised.
- `autostart.rs`, `package.rs` (apart from finding 8), `window_style.rs`, `dpi.rs`, `dwm.rs`, `screen.rs`, `edge_reset.rs`.
- `pipeline.rs` Alt-release wait (d285f5df): bounded by `RELEASE_WAIT_CAP`, covered by tests with a fake keyboard and clock.
- `A/native_window.rs`: handles looked up per call, nothing cached across window destruction.
