# claude-a5-paste remaining

## Done (committed unless noted)
- M6 prune/erase, M7/M8 async capture (PendingCapture), M9 restore ledger, M10 begin_use on every writer, M12 redraw at chain end, M13 stack Paste next, M14 stack bar fit (locale_fit test), M27 shared QueryWait.
- M22 clipboard history on a worker with a 2 s wait (Windows only, uncompiled here).
- bindings 1, 2, 3, 5, 6, perf 3, 6 (test only), 8, recent 7.
- bindings 8 decision recorded in now.md.

## Next
- Remaining tests: PendingCapture poll unit tests, M10 tests for undo/symbol/Recent/colour pastes, Main/Panel query-wait binding test, master password failure after Settings closed.
- perf 4 (second paste waits in begin_use), perf 7, perf 9, bindings 7, other lows.
- gate.sh, fmt, clippy (also 1.99.1), doc, codemap last, PR, reviewer pass.

## Blocked / not mine
- bindings 4 (Explorer menu result): Explorer worker.
- perf 5 fonts: Windows only, measure first.
