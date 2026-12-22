# Audit round 7 B: platform

Snapshot 2375fcc. Area: Windows layer, paste, capture, clipboard, typed triggers, hotkeys, docking, start-up and quit.

## Findings

### P1 (low): a second use of a sensitive Files item loses its pasted files early
- Where: `crates/snipdeck-app/src/controller/use_ctl.rs:1742-1749` (keeps the earliest delete time) and `:1889` (`forget_secret_files` deletes every sensitive paste folder at once).
- Steps: Copy a sensitive Files item. 29 s later copy it again (or another sensitive Files item). 2 s later press Ctrl+V in Explorer.
- Happens: at the first copy's 30 s deadline the folders of both copies are deleted. The clipboard still lists the second copy's files and is only cleared 30 s after the second copy, so the paste fails on missing files.
- Should: the files on the clipboard last as long as the clipboard holds them.
- Why no test: `a_later_use_does_not_postpone_the_temp_file_delete` asserts only that the delete time stays; the fake clipboard has no folders.
- Smallest fix: give each listed sensitive paste folder its own due time (or keep the newest folder and re-arm the timer for it).
- The kept time is deliberate ("a later use must not postpone the delete"); the harm is that the newer files go with the older ones.
- Test that should fail today: `patches/b-platform-P1.patch`. Not run: `snipdeck-ui` was killed for memory in two builds, and a third try did not get the shared cargo lock.
- Effort S. Proof: read.

### P2 (low): two later file pastes delete the folder of a file copy that is still on the clipboard
- Where: `crates/snipdeck-platform/src/windows/clipboard.rs:747-748` (`write_paste_files` keeps only the newest earlier folder).
- Steps: Copy a Files item A. Paste a Files item B with a paste hotkey or a click (the clipboard goes back to A). Paste a Files item C the same way (back to A again). Press Ctrl+V in Explorer.
- Happens: C's write keeps B's folder ("previous") and deletes A's. The restored `CF_HDROP` points at files that are gone, and the paste fails.
- Should: the folder the clipboard (or the snapshot being held) names is kept.
- Why no test: the Windows clipboard test covers one copy and one later write; the fakes have no folders. Code older than this round.
- Smallest fix: before removing, read the file paths on the clipboard (or keep them from the last persistent write) and keep the folders they are in.
- Test that would fail today: Windows clipboard test: persistent write of A, two `write_transient`/`restore` rounds with files, then assert A's paths exist.
- Effort S. Proof: read (needs Windows to run).

## Checked and dropped

- App names: the window probe and the refocus check work the name out the same way.
- Queued use: the target captured at the press is kept (`target_held`) on the queued and the normal path.
- `monitor_gone`: `monitor_at` returns the nearest monitor, so a removed display is still noticed.
- Monitor ids: winit and `screen::monitors` give the same device name.
- Old paste-folder layout: still removed at start (`remove_left_paste_files` sweeps the base).
- Early events (hotkey, request, quit) before the window is bound, and during the updating window, are kept.
- Typing hook health: one time stamp for both hooks, but typing without the mouse still trips it.

## Coverage

| File or flow | How | Note |
|---|---|---|
| Pass A diffs: platform `windows/{clipboard,target,typing_hook,screen,single_instance,tray}.rs`, `keys.rs`, `typing.rs`, `pipeline.rs`, `route.rs`, `cf_html.rs`, `data_record.rs`, `regional.rs`, `tray.rs` | read | |
| `win_formats.rs` diff | skimmed | first 330 diff lines and the paste-folder parts |
| Pass A diffs, app: `selection.rs`, `held.rs`, `updating.rs`, `typing_worker.rs`, `main.rs`, `platform.rs`, `host.rs`, `frame.rs`, `binding.rs`, `controller.rs`, `grab_ctl`, `trigger_ctl`, `dock_ctl`, `panel`, `panel_ctl`, `colour_ctl`, `recent_ctl`, `symbol_ctl`, `shortcuts`, `settings_binding` | read | |
| `use_ctl.rs`, `usecase.rs`, `open_failure.rs`, `settings.rs` diffs | skimmed | the parts on use, clear, geometry, quit |
| `settings_ctl.rs`, `paths.rs`, `doctor.rs`, `maintenance.rs` diffs | skimmed | other areas' concerns |
| `snipdeck-shell` | not read | unchanged since e370ee295664; round 6 read it whole |
| Pass B: `command_line.rs`, `startup_task.rs`, `instance_names.rs` | read | |
| Pass B: `app_names.rs`, `associations.rs`, `payload.rs`, `native_crash.rs`, `paint_record.rs`, portable `clipboard_history.rs`, `system_look.rs`, `strip_region.rs`, `edge_reset.rs` | not read | time |
| In-flight branches (p6-interface, ul-undo-lock, roam-d-picker-per-app) | skimmed | neither finding's lines are touched |
| Anything that needs Windows to run | not run | |
| Tests | none ran | see P1 |
