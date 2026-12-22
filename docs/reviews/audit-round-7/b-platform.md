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
- Test that fails today: `patches/b-platform-P1.patch`.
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

## Coverage

(to be completed)
