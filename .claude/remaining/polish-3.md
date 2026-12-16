# polish-3 remaining work (handover at the context ceiling)

Branch `claude/polish-2`; no PR yet (target `claude/compassionate-pascal-pod8ux`, never main). Build notes and
commands: `.claude/remaining/polish-2.md` (still right; a fresh container needs a full cold build, about 25 min
to the app tests). Gate, clippy, doc, fmt, the full UI suite: NOT run. No goldens blessed.

## Done this round
- Store test `crypto::trashed_formats_are_for_a_trashed_item_that_is_not_sensitive`: green.
- `main_controller::a_trashed_image_row_gets_its_thumbnail`: green (Trash thumbnails compile and pass).
- L11 decision recorded in `.claude/now.md`.

## Written, NOT run
- L11 landing: `form.slint` (`SettingsFilter.land` callback; `FormSection` has a hidden `landing` FocusScope above
  its rows, focused on a jump, then `land()`), `snipdeck_ui::layout::focus_next` (WindowInner::focus_next_item),
  wired in `settings_binding.rs` (`on_land`) and in `tests/support/editor_fixture.rs` `settings()`.
  The Slint compiles (the app tests built with it). Tests rewritten, not run:
  `blind4_lows::l11_jump_to_a_section_puts_the_focus_on_its_first_control` (expects focus "Panel width", y in
  0..260) and `l11_a_jump_is_not_scrolled_back_to_the_field` (expects focus "Keep what you copy in Recent").
  If the focus lands on a row's "?" help button instead, decide whether that counts as the first control.
  Say in the PR that the old test's claim changed by hub decision (not a weakening).
- `panel_logic::a_click_on_a_recent_row_is_routed_like_an_item_row`: still not re-run (see polish-2.md, item 2).

## Fill form height (still RED)
`fill_window::the_form_gives_the_height_back_when_the_month_grid_closes`. Measured:
- The date field's "Pick a date" button was not found because the form opened 230 px tall with 410 px content.
- Root cause: `show()` in `fill_binding.rs` calls `height()` while the window still has the default 800x600:
  content-height is 230 there and 410 once the window is 440 wide (content wraps to the width). The `resized`
  callback fires inside `shell.show` while `is_open()` is still false, so `refit()` returns early.
- Tried: `set_size(FILL_WIDTH, h)` before measuring: still 230 (removed). Now in the tree: `self.refit()` at the
  end of `show()` after `self.size.set(size)`: the test is still red, failure message NOT read yet. Next: read
  the message; print `get_content_height()` in refit. If content reads 230 again at that point, the content
  height also depends on the window height; then measure after `shell.show` with the change handlers run.
- The test now runs `i_slint_core::properties::ChangeTracker::run_change_handlers()` (no frame is drawn in the
  app tests, so `changed content-height` never fired) and asserts the form opens at its content's height.
- This is a real bug (a rich form opens too short on first show), not only a test problem. Keep
  `the_form_grows_by_its_error_rows_and_does_not_shrink_while_open` green (it was, each run).

## Then
Order from the hub: reds green; full UI suite per test file, bless goldens and name them; `scripts/gate.sh
--changed`; ready PR; Opus-medium reviewer fills "## Review"; hub message at green CI; then the not-started
list in polish-2.md as a follow-up PR on a new branch.
