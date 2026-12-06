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

## Review follow-ups (done by the second worker)
- L10: blank band after the toast clears: NOT a bug (test l10_no_blank_band passes on base; the list clamps itself). Cards: snap now fires for any row in the last group (test l10_cards_* red on base: "538 > 492", green after).
- L11: detached path sets `refocus` on a pick (i >= 0). Windows-only, unverified; no test.
- L12: reveal margin widened to Space.s6 to match the fade. Unmeasured, no test.
- L15 red on base (assertion hc true), green with the fix.
- CI: bless golden diffs from artifacts if they fail (Symbols fades, Settings Theme disabled, Panel bottom padding).
- Review follow-ups (round 2): L11 jump scroll-back (review #1): NOT reproduced. A harness test could not tell a scroll-back from the page's own max scroll (field y 76 -> 0 with and without a `just-jumped` guard; the section headings have no accessible label to measure), so no guard was shipped. Needs the running app: Tab to Jump to a section, pick Support, see whether the page stays on Support. Unknown Trash kind now reads as None (test an_unknown_item_kind_does_not_fail_the_trash_read).
- For the Fable polish: (a) a multi-line toast (320 px, Undo + Edit) is taller than the fixed 56 px*scale reserve in panel.slint `toast-reserve`; measure the Toast height instead. (b) Trash rows of kind Image have no thumb/stamp (main_window.rs trash rows): not cheap, needs the thumb cache for trashed items. (c) Reserve toggles with selection while a toast shows (cosmetic).
