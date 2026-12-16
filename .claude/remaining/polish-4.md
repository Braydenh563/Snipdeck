# polish-4 remaining work (handover by hub request, for a Sonnet worker)

Branch `claude/polish-2`; no PR yet (target `claude/compassionate-pascal-pod8ux`, never main). Build notes and
commands: `polish-2.md` (still right). Older state: `polish-3.md`.

## Build
- Swap first (`fallocate -l 24G /tmp/swapf; chmod 600 /tmp/swapf; mkswap /tmp/swapf; swapon /tmp/swapf`), then the
  env line in polish-2.md. Cold build to the `snipdeck-app` tests: 13 min. A test-only change: about 1 min.
- No build error was found: the tree compiles (snipdeck-app tests). snipdeck-ui tests were not built this round.
- A failing test's message is hidden by `on_ui_thread`: run with `RUST_BACKTRACE=0 ... -- --nocapture`.

## Done this round
- `-p snipdeck-app --test fill_window`: 18 of 18 green (seen), including
  `the_form_gives_the_height_back_when_the_month_grid_closes` and the error-rows test.

## Fill form: root cause (measured)
- The product fix from polish-3 (`refit()` at the end of `show()` in `fill_binding.rs`) works: the form opens at
  410 px for 410 px of content (was 230).
- The last red was the test harness, not the product. After the "Pick a date" default action, `calendar-open` was
  true but `content-height` stayed 410 and no MonthGrid element existed. Slint makes a conditional element
  (`if cal-open: MonthGrid`) when the tree is visited (a frame, or an accessibility walk); only then does the
  layout's preferred height change. Measured: content 410 before a tree walk, 650 after it; one more
  `run_change_handlers` then sized the window to 650; Escape gave 410 back.
- The app tests draw no frame, so the test's `settle` now walks the tree
  (`ElementHandle::find_by_accessible_label(&form, "").count()`) between the timer update and the change handlers,
  twice. Assertions are unchanged. Say this in the PR; it is not a weakening.
- Unverified: the real app, where the frame does the walk (the window should follow one frame late). Owner check
  on Windows: open a date field's month grid in the fill form, the form grows; Esc, it shrinks back.

## Next (not run this round)
1. `-p snipdeck-ui --test blind4_lows` (both rewritten L11 tests; see polish-3.md for what they expect and the
   "?" help button question). The L11 decision is in `.claude/now.md`.
2. `-p snipdeck-ui --test panel_logic a_click_on_a_recent_row` (polish-2.md, Failing 2).
3. Full snipdeck-ui suite one test file at a time and full snipdeck-app suite; bless goldens and name them.
4. codemap, i18n extract + `check --strict`, fmt, clippy (also `cargo +1.99.1`), doc, `scripts/gate.sh --changed`.
5. Ready PR into `claude/compassionate-pascal-pod8ux`; independent reviewer (name its model) fills "## Review";
   `subscribe_pr_activity`; message the hub the PR number at green CI.
6. Follow-up PR: carry list in polish-3.md / polish-2.md "Not started".

## Blocked
Nothing.
