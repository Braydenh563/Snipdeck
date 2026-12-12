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

## Update (mediums branch)
- Done: M10, M16, M18, M19 (seconds only), M20, Low: untitled-template toast.
- Deferred (owner decision): M3 (test documents "past max restarts with new digit"), M14 (palette token change moves many goldens).
- Not done: M19 Trash restore message; M1, M4, M6, M7, M8, M9, M11, M12, M13, M15, M17 and other Lows.
- Deferred (needs owner OK for goldens): Help>Tips art cards 0 and 3 draw fixed key caps (Ctrl+Alt+V, Ctrl+Shift) that ignore the chosen hotkeys; fix = drop the caps or feed them from settings; moves help-tips-{light,dark,all-light,min-light}.
- Not reproduced from code: Settings "Jump to a section" > Support focus (jump only scrolls; focus stays on the select; needs a running-app measurement).
- Next candidates: Trash details/footer text + labelled Restore; quick box code font + 24px button shift; Welcome 225% fold.

## Update
- Done+merged: quick-box code font, Tips key caps, Rename row/F2 (#101, #104). Welcome 225% and Trash: no defect found.
- H7 quick-box Title field: implemented on claude/blind3-mediums, tests pass, no golden moved.

## Final state (session end)
- Done and merged: #101, #104, #107 (5e20679): code font, Tips key caps, Rename/F2, quick-box Title field.
- No defect found: Welcome 225%, Trash details.
- Open, not started: M3 (owner design), M14 (palette, moves goldens), M19 Trash restore message, third pinned "+1 more", "Def…" board name cut, Trash unlabelled Restore, quick-box 24px button shift. Not reproduced: Settings "Jump to a section" focus.
- Out of scope per hub: scrollbars/gutters, Manage boards, Symbols, editor find bar.

## Scroll-gutter audit (hub slice, local branch local/scroll-gutter-audit; push to claude/blind3-mediums only after #115 merges)
- Done + tested in tests/scroll_gutter.rs: Panel rows, Main rows (comfortable/compact/tile), Picker rows, Board/List/Tag manager delete buttons. Fix: ItemCard `reserve-r` (also honoured by tile and qti previews), manager row padding-right = Space.scroll-gutter.
- Next: command palette, chooser, dialog, item-viewer, text_field, main nav-flick, symbols, form (probe first: print elements near the right edge, then fix, then assert).
- Goldens for Panel/Main/Picker/manager rows will change: run the golden tests with SNIPDECK_SHOTS_DIR and bless (owner: auto bless all goldens).

## #119 follow-ups (this session)
- Done: panel delete-mode button clear of the well; tile last-column eye/actions (reserve-r); item-viewer test; panel test List-role filter; Dialog scroll-only gutter (+ DialogGallery `long-body`, Dialog `text-w`).
- Not done (each needs a repro first, not a guess): M19 Trash restore message; third pinned "+1 more"; "Def…" board name; Trash details "Select an item to see its details." (detail-pane.slint:112, shown while a footer says "1 selected": a checked item with no cursor?); quick-box 24px button shift. Trash row Restore already has the accessible name "Restore" (item-card use-tip); the finding is probably the visible label (a design call).
- Stale reviewer notes closed: item-viewer/text_field done; Dialog done.
