# Audit 5: platform
Snapshot dfa50fd7 (audit 4 was c7e8365d). Read-only; nothing built or run. Every row and finding below is
Windows-only code read on Linux: **unverified on Windows** applies to all of it. UI statements are read from source.
PR #195 was read first; nothing it fixes is reported (catch_unwind in the COM methods, HKCU verbs removed when the
setting is off).

Read: `pr195.diff`; the whole of `crates/snipdeck-shell`; `explorer_menu.rs` and `windows/explorer_menu.rs`;
`handover.rs` (:20-36, :90-150, :180-300, :340-540); `windows/single_instance.rs` (:452-476, :565-613);
`explorer_save.rs`; `controller/create_ctl.rs` (:316-372); `cli.rs` (:95-186); `main.rs` (:124-216, :300-398,
:683-694, :736-790, :870-899); `selection.rs`; `controller/use_ctl.rs` (:470-640, :1009-1055, :1115-1160);
`controller/trigger_ctl.rs` (:400-460); `pipeline.rs` (:202-300, :368-380) and its diff; `windows/clipboard.rs`
(:355-400, :449-494, :1013-1110, :1160-1262, :1369-1399) and its added lines; diffs of `windows/target.rs`,
`windows/tray.rs`, `host.rs`, `platform.rs`, `packaging/`; `release.yml` (:283-296, :392-410); `win_logic.rs`
(:460-510, :559-587). Unsafe added since c7e8365d is only in `windows/explorer_menu.rs` and `snipdeck-shell`
(grep of the diff): both read in full.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M9 / platform4 1 | `{clipboard:2}` and the history import wait on WinRT on the UI thread, no limit | open (medium, re-verified) | `crates/snipdeck-app/src/host.rs:155-169` still calls `read_current_session()` inline ("Blocks until Windows answers"); `crates/snipdeck-platform/src/windows/clipboard_history.rs:5, 36, 62` still `join()` and still say "from a worker thread, not the UI thread" |
| M10 / platform4 2 | Restore 50 ms after the first read by anyone | fixed by redesign; one part left as a recorded choice | delayed rendering is gone (`pipeline.rs:1-12`, no `render_requested`), the restore runs a fixed `RESTORE_DELAY` = 500 ms after the key (`pipeline.rs:244-246`, `.claude/now.md:14`). A foreign reader can no longer trigger the restore. Left: a Target slower than 500 ms pastes the old clipboard under "Pasted" (written in the constant's comment; the owner's playtest must time Remote Desktop and a busy Electron app) |
| platform4 3 | A copy made in the moment of a restore never reaches Recent | open (low) | `windows/clipboard.rs:1373-1391`: the drained `WM_CLIPBOARDUPDATE` is dropped, nothing calls `report_change` after the restore |
| platform4 4 | Taking back an expansion while its paste waits loses the earlier clipboard | open, now worse: see new finding 2 | `controller/trigger_ctl.rs:408-457` still calls `pipeline::use_item_erasing` with no `begin_use`/`drain_paste`; the window grew from ~60 ms to 500 ms on every paste |
| platform 4 (PLATFORM-36) | Release toolchain floats on stable; smoke test is `--check-db` only | open (low) | `.github/workflows/release.yml:285, 305-308, 345`, `release-build.yml:36` |
| platform 5 (PLATFORM-39) | Launcher pinned-hash file has no entries | open (low) | `tools/launcher/release-sha256.txt`: 0 non-comment lines |
| recent 13 | `held_after_release` waits up to 1 s on the calling thread | open (low) | `crates/snipdeck-platform/src/pipeline.rs:368-380`; now also on the capture-hotkey path (`selection.rs:75`) |
| extras 12 | SEH filter allocates and writes a file in a damaged process | open (low) | `windows/exception.rs:37-50` unchanged |
| platform 6 (PLATFORM-41) | No ARM64 build | open (info) | no `aarch64`/`arm64` in `.github/workflows/release*.yml` |
| platform 7 | Setup has no Simplified Chinese | open (info), a written choice | `packaging/inno/snipdeck.iss:78, 89` |

Tally: 1 fixed (by redesign), 9 open (1 medium M9, 1 raised to medium as new finding 2, 5 low, 2 info), 0 regressed.

## New findings

No critical or high. Finding 1 was the one candidate high; the second look is in its entry.

### platform 1. [medium] After any paste or selection capture, Snipdeck refuses to save the user's own clipboard ("Nothing to capture")
- Scenario: the user copies text in a browser, pastes any Snipdeck item (or uses the capture hotkey on a selection,
  or a `{selection}` template). Snipdeck puts the user's clipboard back. The user then presses the capture hotkey
  with nothing selected, or the Panel's add-from-clipboard button, or the Main window's Save from clipboard, to
  save what they had copied: the toast says there is nothing to capture/save. It stays so until they copy again.
- Evidence: every restore goes through `put_back`, which sets the three privacy markers on the user's content
  whenever the snapshot is not empty (`crates/snipdeck-platform/src/windows/clipboard.rs:1203-1219`; reason at
  :51, so clipboard managers do not record the restore). `read_rich_job` reads the markers first and returns
  `excluded` (`clipboard.rs:1249-1252`, `clipboard_watch.rs:124-128`); it does not ask who wrote them. The three
  callers refuse an excluded clipboard: `controller/use_ctl.rs:521-526` (`save_clip`, used by `quick_capture`
  :503-512 and `capture_clipboard` :517-520) and :577-581 (`quick_capture_main`). The code is older than audit 4,
  but #187 made the capture hotkey a taught, default-on flow whose own selection copy ends in `restore_forced`
  (`clipboard.rs:1186-1201`), which stamps the markers too.
- Second look: searched `.claude/now.md`, `docs/HANDOVER.md`, `docs/SPEC.md` for a decision on markers after a
  restore: none. Looked for an owner or ledger exemption in `read_rich_job` and `read_markers` (:1013-1032): none.
  Not high because nothing is lost and a fresh copy clears it; medium because it is a wrong, unexplained refusal in a
  first-week flow (copy, paste a snippet, save the copy).
- Why tests miss it: `FakeClipboard::read_rich` is excluded only for `held_excluded` or a private last write
  (`host.rs:197-208`); the fake's restore does not carry markers.
- Fix for the class (M): let the ledger know what our own restore put back. In `put_back`, record in
  `OwnerLedger` whether the snapshot itself carried excluding markers (its `formats` list has them; today they are
  skipped at :1207). In `read_rich_job` (and the listener's check at :956), when `GetClipboardOwner()` is our window
  and the ledger says the content is our restore of a snapshot that was not excluded, do not treat the markers as
  excluding. A password manager's copy that we restored stays excluded. Test: make the fake's `restore` and
  `restore_forced` set an "our markers" flag that `read_rich` honours the same way, then
  `paste -> restore -> capture_clipboard` saves the text, and the same with a snapshot that was excluded saves nothing.
- Windows run must confirm: copy in Notepad, paste a Snipdeck item, press the capture hotkey with nothing selected.

### platform 2. [medium] A second clipboard sequence started over a waiting paste loses the earlier clipboard and leaves the item on it (window now 500 ms)
- Scenario: (a) a typed code expands and the user presses Backspace within half a second to take it back (the
  feature is made for exactly that moment); (b) the user pastes an item and presses the capture hotkey within half
  a second. In both, the clipboard still holds the pasted item and `self.paste` still holds the user's snapshot. The
  new sequence snapshots the *item* as "the earlier clipboard" and puts that back; the first paste's restore is
  then refused as "changed since" (`Ok(false)`). The user's real clipboard is gone and the item, a Sensitive one
  included, stays on the clipboard for good. In (a) the UI thread also sleeps the whole 500 ms inside
  `use_item_erasing` (`pipeline.rs:212-217`).
- Evidence: `undo_expansion` calls `pipeline::use_item_erasing` directly (`controller/trigger_ctl.rs:450`), and
  `quick_capture` -> `grab_selection` -> `selection::capture` (`controller/use_ctl.rs:503-512, 541-559`) takes its
  own snapshot (`selection.rs:60`); neither calls `begin_use`/`drain_paste`, which every other use does
  (`use_ctl.rs:317, 333, 456, 1170`, reason at :1011-1013). Audit 4 rated (a) low for a ~60 ms window; #181 made
  the window `RESTORE_DELAY` = 500 ms for every paste (`pipeline.rs:244-246`).
- Second look: `Waiting::poll` (`pipeline.rs:244-262`) has no path that notices a foreign snapshot; the ledger
  check in `restore_job` (`clipboard.rs:1160-1168`) is what refuses the first restore. No test starts either
  sequence with a paste pending.
- Why tests miss it: the undo and capture tests drain the paste first.
- Fix for the class (S): call `self.drain_paste()` as the first line of `undo_expansion` (after the cheap gates,
  before `on_target_changed`) and of `grab_selection`; better, make `Env` creation for the clipboard go through one
  helper that drains, so a new caller cannot skip it. Tests: expansion then Backspace with the tail still waiting,
  and paste then `quick_capture`, both assert the fake's final clipboard is the user's original and the log ends
  with one `restore` per sequence.

### platform 3. [medium] "Save to Snipdeck" on a file it refuses opens an error box with the command-line usage, once per selected file
- Scenario: Setup or portable build. The user right-clicks a file on a network share (`\\server\share\a.txt`), in
  WSL (`\\wsl.localhost\Ubuntu\...`), or with a path over 1024 characters, and picks Save to Snipdeck. Explorer
  starts `snipdeck.exe --save-files "<path>"`; the path is refused and the process shows the start-up failure
  message box: "`...` is not the path of a file Snipdeck can save" followed by the whole `--help` text. With
  several files selected (the verb is `MultiSelectModel=Document`, one process per file) there is one box per
  file, up to 15. In the Store build the same choice does nothing and says nothing.
- Evidence: `parse_save_path` refuses any `\\` path (`crates/snipdeck-platform/src/handover.rs:268-276`);
  `save_request` turns that into `ArgError::NotSavable` (`crates/snipdeck-app/src/cli.rs:158-186`); `main` treats
  every parse error as a start-up failure and calls `report_startup_failure(&format!("{e}\n\n{}", cli::USAGE))`
  (`main.rs:138-146`). The verb is registered for every file (`explorer_menu.rs:25`, `*\shell`). Store build:
  `explorer_menu::invocation` filters the same paths and `Invoke` answers `E_NOTIMPL`
  (`crates/snipdeck-shell/src/command.rs:125-126`).
- Second look: refusing UNC is a recorded reason (stall, credentials to a host of the sender's choosing,
  `handover.rs:264-267`), so the refusal stays; what is wrong is how it is said. No test covers the launch path
  for a refused save (cli tests only assert the error value).
- Why tests miss it: the message box is in `main`, outside every test.
- Fix for the class (M): a refused Explorer save is a request, not a bad command line. In `cli::parse`, when the
  first word is a save flag and no path survives, return `Request::Save` with `paths` empty and `left_out` = the
  count (allow an empty batch in `SaveBatch`, `save_payload` and `read_save`: payload is the count alone); when
  some survive, keep them and count the rest in `left_out` instead of failing the whole batch (`from_arguments`
  now fails on the first bad word). `explorer_save` already toasts `FilesNotAdded` for nothing loaded and
  "some were skipped" for `left_out`. In the shell DLL, pass the refused case on the same way (start the exe
  with the flag and no usable path) so the Store build toasts too. Tests: `parse(["--save-files", r"\\srv\s\a.txt"])`
  is `Ok` with an empty batch; frame round trip of an empty batch; controller test that it toasts `FilesNotAdded`.
- Windows run must confirm: a file under `\\wsl.localhost`, a file on a mapped drive (allowed), 3 files on a share.

### platform 4. [low] Capture hotkey on a slow Target saves the old clipboard as the item, then the late copy replaces the user's clipboard
- Scenario: the Target needs more than 400 ms to answer Ctrl+C (Remote Desktop, a large Excel or Word selection).
  `capture` gives up, restores, returns `None`; `quick_capture` then saves what was on the clipboard before, as
  if nothing were selected. The Target's copy arrives afterwards, replaces the user's clipboard and, the Recent
  gate being open again, is recorded in Recent.
- Evidence: `selection.rs:26-28, 77-92`; `use_ctl.rs:507-511, 553-558`. Audit 4 dropped the late-answer case for
  `{selection}` alone; the fallback save is new with #187.
- Fix (S): `capture` returns three answers (text, nothing selected, no answer in time). On "no answer" `quick_capture`
  shows `NothingToCapture` and saves nothing; keep the Recent gate closed and watch the sequence number for about
  one more second, restoring again if it moves. Test with `copy_arrives` later than `POLLS`.
- Windows run must time Ctrl+C in a Remote Desktop window, Word (20 pages selected) and Excel (a large range).

### platform 5. [low] Capture hotkey pressed while a Snipdeck window has the keyboard sends Ctrl+C to Snipdeck itself
- Scenario: a new user tries the shortcut the tour just taught while the Main window is in front. The route is
  taken from the tracked Target (the last other app), so `copy_is_safe` says yes and Ctrl+C goes to the foreground
  window, which is Snipdeck. Whatever Snipdeck's window copies (the selected item, or selected text in a field)
  is saved as a new item. What Main does with Ctrl+C was not traced.
- Evidence: `use_ctl.rs:541-559` has no `own_focus` check (`undo_expansion` has one, `trigger_ctl.rs:420`);
  `controller.rs:1175-1178`.
- Fix (S): in `grab_selection` return `None` when `self.own_focus != OwnFocus::Elsewhere`; the clipboard fallback
  then applies. Test: own focus set, `quick_capture` sends no keys.

### platform 6. [low] A selection capture whose restore finds the clipboard busy leaves the probe text or the selection on the clipboard
- Scenario: a clipboard manager opens the clipboard the moment the Target copies. `restore_forced` waits 250 ms
  for the open, fails, and `capture` returns `None`. Nothing tries again: the user's clipboard is gone and holds the
  selection, or, if the Target never answered, the text "snipdeck-selection-probe".
- Evidence: `selection.rs:87-91`; `windows/clipboard.rs:107, 1186-1190`.
- Fix (S): retry `restore_forced` a few times with a short sleep; if it still fails and the clipboard text is
  `PROBE`, clear it (`clear_if_text`). Test: fake `restore_forced` failing once, then succeeding.

### platform 7. [low] Classic menu on several files: one save, one toast and one undo step per file; a cold start can end in "did not answer" boxes
- Scenario: 10 files selected, Save to Snipdeck (Setup/portable). Explorer starts 10 processes. Each holds the
  mailbox lock until the first instance acknowledges, so they are served one by one: 10 toasts, 10 history steps,
  Undo in the toast takes back one file. The joining in `Mailbox::put` almost never runs. If Snipdeck was not
  running and needs more than 5 s to start, the waiting launches time out and each shows the "already running,
  but it did not answer" box.
- Evidence: `windows/single_instance.rs:569-613` (`_locked` lives until after the ack wait), `handover.rs:493-510`,
  `win_logic.rs:464-470, 501-508`, `main.rs:330-335, 892-899`. `.claude/now.md:6` promises "the usual toast + Undo"
  for the selection.
- Fix (M): a Save request does not wait for the ack: put, signal, release, exit (`hand_over` returns `Acked`
  after `SetEvent` for `Request::Save`); the listener waits ~150 ms after a Save signal before `take`, so the
  joined batch arrives as one. A launch that carries a Save never shows the not-answering box.
- Windows run must confirm with 2, 15 and 16 files, app running and not running.

### platform 8. [low] `DllCanUnloadNow` always answers `S_FALSE`, so the surrogate never ends
- `crates/snipdeck-shell/src/server.rs:83-87` (unchanged by PR #195). After the first right-click a `dllhost.exe`
  stays for the session with `snipdeck_shell.dll` loaded from the package folder. Windows ends package processes
  for an update, so this is memory and tidiness, not a block.
- Fix (S): a static `AtomicUsize` of live `Command`/`Factory` objects (increment on creation, decrement in `Drop`)
  plus the `LockServer` count; answer `S_OK` at zero. Test in `snipdeck-platform` style: the counter logic as a
  pure function.

### platform 9. [low] The handler reads the name of every selected file before keeping 21
- `crates/snipdeck-shell/src/command.rs:55-72`: `paths_of` calls `GetItemAt` + `GetDisplayName` for the whole
  selection (10 000 files in a folder is normal) and only then `invocation` keeps `MAX_FILES_HANDED`. Explorer
  waits meanwhile. Fix (S): stop collecting once `MAX_FILES_HANDED` accepted paths are found (filter with
  `parse_save_path` inside the loop) and look at no more than a few hundred items.

### platform 10. [low] Demo and `--data-dir` runs write the Explorer verbs to the user's registry; a deleted portable copy leaves them
- `main.rs:392-395` runs the sync on every `run`, also with `--demo` (default settings, menu on) and for a
  developer or second-profile build, each start pointing the verbs at its own exe (`platform.rs` `set_explorer_menu`;
  PR #195 keeps this). The portable build has no uninstaller, so a deleted folder leaves two entries that open
  "Windows cannot find ...".
- Fix (S): skip the sync when `args.demo` or no settings folder is in use; say in the portable README section
  that the Settings switch (or `data.ps1`) removes the entries before the folder is deleted.

### platform 11. [low] Explorer save reads the files on the UI thread: a cloud placeholder or a dead mapped drive freezes every window
- `crates/snipdeck-app/src/explorer_save.rs:73-85`: `metadata` then `File::open` + read. A OneDrive
  "online-only" file under 2 MiB is downloaded inside the read; a disconnected mapped drive (allowed, unlike UNC)
  stalls `metadata` for the network time-out. The 2 MiB cap bounds bytes, not time.
- Fix (M): skip files with `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`/`OFFLINE` (from `MetadataExt::file_attributes`),
  or load on a worker with a limit as `package.rs::on_worker_for` does and apply the result on the UI thread.

## Dropped candidates
- `DllGetClassObject`, `CreateInstance`, `query`: null checks before every dereference, out-pointer nulled, refcounts
  by `windows-core` (`server.rs:49-80`); panics are PR #195's.
- `GetTitle`/`GetIcon`: `SHStrDupW` of a NUL-terminated vector; `GetModuleFileNameW` length checked against the
  32 768 buffer (`command.rs:43-48`). Sound.
- `windows/explorer_menu.rs::read`: a value that grows between the two queries fails with `ERROR_MORE_DATA` and reads
  as absent; odd byte counts are cut by `as_chunks`. Sound.
- Exe path with spaces or quotes: quoted in the command and the icon; a `"` or NUL is refused
  (`explorer_menu.rs:105-110`); file names cannot hold `"`, and `%1` is always absolute, so it cannot look like a flag;
  `check_alone` keeps other flags out.
- Hostile or huge file: device and pipe paths refused by the path rule; 2 MiB cap with a re-check after the read;
  binary and non-UTF-8 skipped; PNG size checked at preview (`item_editor.rs:807`). Never run, never a File item.
- Mailbox overflow: a joined batch is cut to 20 paths / 7000 bytes before the copy (`handover.rs:367-391`);
  frame fits the 8 KiB section.
- Uninstall: Inno and `registration.json` remove both verb keys and `Software\Snipdeck` (`snipdeck.iss:152-155`).
- MSIX: DLL built and staged (`release.yml:293, 402`), class ids checked by `scripts/test_msix_manifest.py:113-129`,
  static CRT (`.cargo/config.toml`), MinVersion 18362 matches `desktop5`.
- Target probe memo (#168): 250 ms, only for a probe that found a field (`windows/target.rs`, `win_logic.rs:559-587`).
- UI thread sleeping up to 500 ms in `begin_use` and at lock/quit: recorded (`.claude/now.md:328`).
- Typing hook starved by those sleeps: it has its own thread (`windows/typing_hook.rs:3-4`).
- `write_transient` failing part-way in `selection::capture`: `write_job` puts the snapshot back when nothing was
  placed (`clipboard.rs:1066-1074`).
- First launch from the Explorer menu opens both windows: follows the "never start with nothing to see" rule
  (`main.rs:783-784`).
- Explorer save while the library is locked: not traced past `create_ctl.rs:322`; nothing Sensitive is shown, an
  item is only added.

## Not verified / what a Windows run must check
- Everything above. In particular for #189: the menu shows on Windows 11 top level (Store) and under "Show more
  options" (Setup); the surrogate (`dllhost.exe`) sees the `HKCU\Software\Snipdeck` values the packaged app wrote
  (if it does not, the Settings switch and the translated words do nothing in the Store build: absent reads as
  shown, English); `snipdeck.exe` started by the surrogate reaches the running packaged instance (same instance
  id and data folder); a path with spaces, `&`, `%`, `!`, a non-ASCII name; turning the switch off hides both.
- #181: paste into Chrome, Edge, VS Code, Word, Remote Desktop; time how late each reads against the 500 ms.
- #187: capture hotkey in Notepad, a browser, Word, Windows Terminal (must not send Ctrl+C), KeePass, an elevated
  window; with Ditto/CopyQ running; then findings 1, 2, 4, 5, 6 as written.
- M9: `{clipboard:2}` while pasting into Notepad; whether WinRT refuses when Snipdeck is not in focus.
- Not re-read this round (unchanged since audit 3/4 by diff stat): `typing_hook.rs`, `keyboard.rs`, `hotkey.rs`,
  `eyedrop.rs`, `hello.rs`, `dpapi.rs`, `autostart.rs`, `window_style.rs`, `dwm.rs`. Panel z-order (#163) and
  dropdown windows (#129, #135) live in `snipdeck-app` (`native_window.rs`, `dropdown_window.rs`) and add no
  unsafe (diff grep); their window behaviour was not audited here for lack of time.
