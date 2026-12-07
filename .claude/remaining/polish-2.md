# polish-2 remaining work (handover written at the context ceiling)

Branch `claude/polish-2`, to be a ready PR into `claude/compassionate-pascal-pod8ux` (never main). No PR is open yet.
Gate, clippy, doc, fmt and the full UI suite have NOT been run on this branch. No goldens blessed yet.

## Build notes
- Env: `export CARGO_TARGET_DIR=/tmp/target-main CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0`
- The snipdeck-ui lib rustc needs more than the cgroup's 14 GB: add swap first
  (`fallocate -l 24G /tmp/swapf; chmod 600 /tmp/swapf; mkswap /tmp/swapf; swapon /tmp/swapf`).
- A Slint change costs a 10 minute lib rebuild; a test-only change 1 to 2 minutes. Batch Slint edits.
- Do not end a turn while cargo runs (the container is reclaimed). Run detached (setsid, logged) and wait in a
  foreground loop under 600 s, one test file at a time. `panel_logic` alone takes 6 minutes to run.
- Inside `ui_tests! { }` in `panel_logic.rs` use `//`, not `///`.

## Failing (2)
1. `blind4_lows::l11_jump_to_a_section_keeps_the_focus_in_the_field` (the older L11 test; 640x700, Tab, Down x3, Return).
   Measured after the Return: the page is at "Panel layout" (jump worked) and no element labelled
   "Jump to a section" exists; focus label is "". Theory: the test only passed before because the page was pulled
   back to the field. Root cause of the pull-back (measured with debug prints): when the closing list calls
   `scope.focus()`, Slint's Flickable scrolls to the focused item (content-y went to -76 with no `reveal-field`
   call). The fix on this branch (settings.slint, the "Jump to a section" SelectField) defers the jump until the
   focus has returned (`pending`), so the jump now sticks; the field then leaves the built part of the page and
   the focus item is gone. The new test `l11_a_jump_is_not_scrolled_back_to_the_field` (640x420, row picked by its
   default action) passes, and there the field is still labelled after the jump. Not yet known why the field
   survives at 420 px and not at 700 px. Decide: either keep the header block (search + jump field) alive when
   scrolled away, or put the focus on the section's heading/first control after a jump (better for keyboard
   users) and change the old test's claim to "never on a Reset button, on the section jumped to" (that restates
   the L11 finding; it is not a weakening, but say so in the PR).
2. `panel_logic::a_click_on_a_recent_row_is_routed_like_an_item_row` (inherited from polish-2's Recent 10 commit,
   never run before). Got `["rclick:8:1", "rclick:8:0", "rclick:8:0"]`, wanted `["rclick:8:0", "rclick:8:1"]`.
   Theory: mock time did not move between the single click and the double click, so the first press of the pair
   counted as a double. A `mock_elapsed_time(2 s)` before the pair is in the test now but NOT re-run. If three
   events remain, look at `clicked`/`double-clicked` on the Recent `ItemCard` in panel.slint (about L2885) against
   the item row's routing.

## Green (seen passing)
- Merge of the base branch and polish-1 (PR #140 was still open); i18n strict check clean after the merge.
- `-p snipdeck-ui --test polish_2` (2): wrapped toast at 320 px (red first: 470 > 469), one-line gap kept.
  Fix: panel.slint `toast-top`, written by the Toast (`init`, `changed y`), reserve is zero until it is placed.
- `-p snipdeck-ui --test blind4_lows`: 6 of 7 (the three L10 toast tests, L6, L15, the new L11 scroll-back test).
- `-p snipdeck-ui --test panel_logic`: 203 of 204 (M6 click cursor, right-click cursor, M11 Left/Right pass).
- `-p snipdeck-app --test panel_window` (103), app lib `recent` (78), store tests (before `trashed_formats`).

## Written, not verified
- Trash Image thumbnails: `TrashEntry.sensitive`, `TrashRepo::trashed_formats` (store repo.rs, trash.rs, batch.rs),
  `usecase::trashed_png`, `MainWindow::trashed_image_stamp`, `main_thumbnail` (main_ctl/detail.rs). Test
  `main_controller::a_trashed_image_row_gets_its_thumbnail` failed once at `ctl.main_thumbnail(row)` (formats needed
  a live item); `trashed_formats` was added for that and has not been compiled. No red run was seen before the
  first implementation (red by construction: `image_stamp: None`); say so in the PR. Add a store test:
  `trashed_formats` is not found for a live item and for a sensitive one.
- Fill form height: `fill_binding.rs` `floor` + `height()`, `template_fill.slint` `calendar-open`. Test
  `fill_window::the_form_gives_the_height_back_when_the_month_grid_closes` was red; not re-run. Keep
  `the_form_grows_by_its_error_rows_and_does_not_shrink_while_open` green.

## Not started
- Low #11: the symbol toast names the symbol (`symbol_ctl.rs` `use_text`, `ToastMessage::Pasted { item, app }`
  takes a name; a "Copied" with a name needs 6 translations).
- Low #9, #12, #17 (blind-3); blind-4 L1 header floor (design), L2 spec 2.4, L3 confirm by design, L5 glossary
  keycaps, L14 not reproduced, L16 at 225 %.
- Focus back to the opener when a Panel menu closes by Escape; HC tile ring test in Main; main-19.
- Wide sweep per window: empty and error states, wording, dark, HC, 225 %.
- Full `snipdeck-ui` suite, bless goldens (`UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test panel`) and name them.
- `python3 scripts/codemap.py`, `python3 scripts/i18n.py extract` then `check --strict`, fmt, clippy (also
  `cargo +1.99.1`), doc, `scripts/gate.sh --changed`, PR, `subscribe_pr_activity`, Opus-medium reviewer filling
  "## Review", hub message at CI 5/5, `retro`.
- Unverified, owner/Windows only (list in the PR): M25, M19/M20, perf 3, data 8, the host-window dropdown path
  of the section jump.

## Commands
```
S=<scratchpad>; run detached: setsid nohup bash -c "cargo test --locked --no-fail-fast -p snipdeck-ui --test blind4_lows > log 2>&1; echo \$? > done" &
cargo test --locked -p snipdeck-ui --test panel_logic a_click_on_a_recent_row
cargo test --locked -p snipdeck-store
cargo test --locked -p snipdeck-app --test main_controller a_trashed_image
cargo test --locked -p snipdeck-app --test fill_window
```
