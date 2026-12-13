# claude-a5-paste remaining

## Done (committed)
- M6, M7, M8, M9, M10, M12, M13, M14 (locale_fit "Panel stack bar"), M22, M27 with tests.
- bindings 1, 2, 3, 5, 6, 7, 8 (decision in now.md), perf 3, 6 (test only), 8, 9, recent 7, recent-b 1, recent-c 1.

## Next
- clippy (also +1.99.1), doc, gate.sh, codemap last, reviewer pass, PR, CI to green, tell the hub.

## Not done, with reasons (in the PR body)
- perf 4: a deliberate decision of 2026-12-08; queueing a second use changes every use entry point. Left.
- perf 7: needs counters through every whole-text step; left.
- perf4 perf 4 (regex count over a whole long text): the whole-text join is needed for matches across parts. Left.
- perf 5 (fonts): Windows only, measure first.
- bindings 4 (Explorer menu result): Explorer worker.
- recent-b 2/3/4/5, recent-c 2/4-8: palette export, shortcut sheet, hints, date formats: UI/i18n worker or not paste/capture.
