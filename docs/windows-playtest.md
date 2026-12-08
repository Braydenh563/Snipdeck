# Windows playtest

What only the owner can check, on Windows. Each line says what to do and what a pass looks like.
Nothing here has been seen running on Windows by anyone but the owner.

## Paint after a show (unverified)

- **Panel after "Open in Colours" from the Main window.** In the Main window, pick an item that is a
  colour, then Open in Colours (item menu, or the Colours palette's open action). Pass: the Panel appears
  with its Colours tab drawn at once (tabs, strip, fields), with no click needed. Fail: a dark rectangle
  with only a blinking text caret until you click it. Also try with the Panel hidden, docked and tucked,
  and on a second monitor with another display scale.
  Change under test: a show now owes the Panel's first three frames drawn whole (`repaint::Signal::Shown`),
  instead of one repaint 50 ms after the show.
- **Trash page rows.** Open Trash in the Main window with several items, one selected; click, scroll and
  hover over rows. Pass: each row shows its title above its preview, nothing drawn over anything. Note the
  Windows display scale and whether a stale frame fixes itself on hover or scroll (owner report, 2026-12-08:
  the selected row's preview over its title; titles missing in the other rows; one blank row).
