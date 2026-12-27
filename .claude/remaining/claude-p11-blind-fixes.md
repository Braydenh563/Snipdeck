# P11 remaining (stopped at the hub's limit)

Done: the P11 rows, the hub's points, `claude/hub3-train-3` merged.

Left (review of e6f4ece6..28a498c9, none high):
- settings.slint Import command: the chooser is taller than a small or large-text window, so `reveal`
  bottom-aligns it and its first rows are above the view. Clamp the height given to `reveal-field` to the page's.
- settings.slint `show-chooser` clears only when the chooser is built: run the command while a preview is
  open and it scrolls later.
- main_window.slint `open-section` with a search typed has no test of its own (the empty Trash search
  test covers one route).
- store/repo.rs: the default `any_sensitive` reads live items only (only test wrappers use it).
- Not run: a second UI audit (hub said skip), the full gate, anything on Windows.
- Red from the base: goldens settings-full-light and settings-panel-layout-light (P6 makes them again).
