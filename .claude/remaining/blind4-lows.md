# blind4-lows (Sonnet worker, branch claude/blind4-lows)
## Done (tests in crates/snipdeck-ui/tests/blind4_lows.rs, trash test in main_window.rs)
- L6 Esc on Welcome steps 2+ does nothing (step 1 still skips)
- L8 Trash rows keep the item's kind (TrashEntry.kind)
- L10 toast: last row gets room below it while a toast shows, and a selected last row is scrolled clear
- L11 SelectField gives the keyboard back to itself after a pick or Esc (list closes after `chosen` ran; focus ended on a Reset button; reproduced in a test)
- L12 fades at the Symbols kind row's cut-off edges (not measured visually; the Panel list tab "Email replies" under "Scroll left" at 225 % is not touched)
- L15 Theme options disabled in high contrast (the existing "High contrast (from Windows)" line stays)
## Not done, with reasons
- L1: reproduced (switcher 76 px, label 40 px at 320) but the width is the header floor on purpose (`header-need`, 69 px = about six characters); the header has no spare room there. Widening it means dropping "New" to an icon or moving other header controls: an owner design call.
- L2: Panel v2 spec 2.4 fixes two chips + "+N more"; owner design call
- L3: by design: item_menu.rs lists every Panel-only / Main-only row with its reason (UX-19)
- L5: scripts/glossary.json (key-ctrl, key-shift) records that keycaps stay English; translating contradicts it (tried: the i18n check refuses "Strg"/"Umschalt")
- L14: not reproduced: the Main toolbar has "Show Panel (hotkey)" from 524 px of room (main_window_logic.rs:2255); below that only Commands, tray and hotkey remain
- L16: needs the running app at 225 %; the a11y rects overlap because the route line is a footer under a clipped scroll area, not verified as a visual overlap

## Review follow-ups (Opus review of PR #138; for next worker)
- L10: after toast clears, check content-y is clamped (blank 56px band?); add assertion after set_toast_text(""). Cards layout: snap only when sel in last row group (sel >= (row-groups-1)*cols); ignore follow-sel.
- L11: detached-list path (form.slint answer-serial branch) does not set `refocus`; Windows-only, unverified.
- L12: fade is Space.s6 wide but reveal-kind margin is Space.s2: widen margin or narrow fade; no measurement.
- L10/L15 tests not yet shown red against base: run against base and paste.
- CI: bless golden diffs from artifacts (Symbols fades, Settings Theme disabled, Panel bottom padding).
