# blind3 remaining work

## Done
- PR #94 (blind3-panel, merged): H1, H9, H8, M2, H3 test, H2 test (not reproduced), six goldens + panel-toast-wrapped-225 blessed (owner OK typed in this session).
- PR #97 (blind3-mediums, into claude/compassionate-pascal-pod8ux): M18 Add button names Ctrl+Enter; M20 new text item starts in Content (12 editor_window tests click the Title explicitly).
- H4: no defect confirmed (code already handles it; Slint test removed).

## Next (cheapest first; one commit + push per finding)
- M14 selection contrast; M11 menu roles/focus return; M13 closed windows in a11y tree; M6 list jumps to top after save
- Other blind-3 Mediums outside the Panel (read .claude/audit/blind3.md on origin/claude/blind3)
- Lows: "Def…" board name cut, toast wording ("Item pinned"/"Restored 1 item"), raw template text in toast
- H2 follow-up: "All lists" menu pick and Recent/none-selected routes

## Notes
- Gate: `CARGO_BUILD_JOBS=1 scripts/gate.sh --changed` takes ~40 min; stops at the first failing test binary.
- Moved goldens: crop into .claude/audit/blind3-mediums/, owner OK typed in THIS session before UPDATE_GOLDEN=1.
- Build: CARGO_BUILD_JOBS=1, `swapon /swapfile`, one test file at a time. Regenerate docs/CODEMAP.md after code edits; run `python3 scripts/i18n.py extract` after any new @tr.
