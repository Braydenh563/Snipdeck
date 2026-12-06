# blind3-lows (branch claude/blind3-lows, base compassionate-pascal-pod8ux 3d1c29ef)
Done: arrow-gap pixel check (tests/panel_tab_arrows_measure.rs): divider unbroken under the arrows at 320 px, 12 lists; not reproduced.
Next: "New tag" (needs a design, see blind3-lows.md #16); the other open Lows in .claude/audit/blind3-lows.md.
Done: colour popup reselect (ColourPicker `kept` callback; TagManager + group popups close; tests/colour_reselect.rs). Inline pickers (item label, list colour) need no change: already-chosen is a no-op there. Palette strip / Styles swatches: still to audit.
