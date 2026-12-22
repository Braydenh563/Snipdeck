# Audit round 7 B, second pass: clipboard and paste-target edges

Diff `86e6b6560..fe571faa` (worktree `wt-clip`). Nothing was run: no medium or higher finding, so no proving test and no patch. Windows code is proof by reading only.

## Findings

### C1 (low): a clipboard write that answers late leaves its content on the clipboard, with nothing left to undo it
- Where: `crates/snipdeck-platform/src/windows/clipboard.rs` `call` (a job already running after `REPLY_TIMEOUT` still finishes) and `write` (`written_sequence` is set only on an answer in time); `crates/snipdeck-platform/src/pipeline.rs` `paste_over` (`write_transient(payload)?`); `crates/snipdeck-app/src/selection.rs` `PendingCapture::begin` (`write_transient(&probe).ok()?`); `controller/use_ctl.rs` `left_behind`. Older code, met by the new restore on an unconfirmed write, which does not reach this path.
- Steps: the write job is held for more than 5 s after it started (likeliest in `EmptyClipboard`, while the previous owner does not respond: not verified on Windows). Paste a sensitive item, or press the capture hotkey.
- Happens: the caller gets an error and drops the snapshot. The job then writes. A paste leaves the item on the clipboard and arms no clear (`written_sequence` is unchanged, so `left_behind` says no). A capture leaves the probe string there, although `begin` says "then nothing is touched". The user's own clipboard is gone in both.
- Should: a write that may still land is undone or cleared (queue the restore behind it, or record the sequence number inside the job so the clear can find it).
- Why no test: `FakeClipboard` writes either succeed or fail; none fails and then lands.
- Smallest fix: on a write timeout in `paste_over` and `begin`, call `restore` when the write's handle is known (`call` would have to hand it out before the job ends).
- Test that would fail today: a fake whose `write_transient` returns an error and then puts the payload on the clipboard; assert the clipboard holds the user's text, or that a clear is armed.
- Effort M. Proof: read (needs Windows to show the stall).

## Checked and dropped
- A grab that got no answer (`Over::Anything`) also retries over a copy made meanwhile, including after `PutBack::Changed` or a busy clipboard. This is a stated decision (a late copy of the Target cannot be told apart) and no worse than before.
- Newer copy before the first restore, between the two reads, during the Alt wait, after a partial put-back: kept (`Over`, `holds_probe`, sequence checked with the clipboard open).
- `sequence` read before a read that renders a delayed format: the stale number gives `Changed`, the next try compares the text and restores.
- Emptied clipboard counted as free to restore: the window in which another program has emptied but not yet written is too narrow to path.
- Partly sent keys: `acted` is computed from the expanded sequence, the mask key comes before the main key, and the keys left down are released.
- Unconfirmed paste write: restore goes through the ledger check, so it never overwrites another owner.
- Failed use now always calls `schedule_clipboard_clear`: `Pasted` arms no clipboard clear and drops no pending one. It can start the sensitive-files timer for a use that wrote no file, which only shortens a later one (P1's mechanism).
- Lock and quit drain a pending grab before clearing.
- Wrong window: the in-front checks before `Ctrl+C`, each piece and each stop key are unchanged.

## Coverage
| File or flow | How |
|---|---|
| `selection.rs`, `pipeline.rs` diffs, `windows/clipboard.rs` write/snapshot/restore/put-back jobs, `call` | read |
| `use_ctl.rs` use, error, clear paths; `grab_ctl.rs`; `usecase.rs` pieces; `host.rs`, `testing.rs`, `clipboard_watch.rs`, `win_logic.rs`, `windows/keyboard.rs` diffs | read |
| Changes to controller tests (`aimed.rs`, `learned_template.rs`) | not read |
| Existing tests | not run |
| Anything on Windows (stall in C1, `holds`, partial put-back, delayed rendering) | not run |
