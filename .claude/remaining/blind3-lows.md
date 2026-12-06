# blind3-lows (branch claude/blind3-lows, base compassionate-pascal-pod8ux 3d1c29ef)
Done: arrow-gap pixel check (tests/panel_tab_arrows_measure.rs): divider unbroken under the arrows at 320 px, 12 lists; not reproduced.
Next: "New tag" (needs a design, see blind3-lows.md #16); the other open Lows in .claude/audit/blind3-lows.md.
Done: colour popup reselect (ColourPicker `kept` callback; TagManager + group popups close; tests/colour_reselect.rs). Inline pickers (item label, list colour) need no change: already-chosen is a no-op there. Palette strip / Styles swatches: still to audit.
Done: New tag… palette command (Command::NewTag, same flow as the Tags heading +; test the_palette_new_tag_opens_the_tag_manager_on_its_new_tag_field). Inline colour pickers: re-click emits `kept` with no handler: no toggle, no dirty flag.
Next: remaining open Lows; then Opus-medium review; PR #121 Review section.
