# release-fixtures (branch claude/release-fixtures, PR targets claude/compassionate-pascal-pod8ux, NOT main)
Task from hub session_01NKjURvsEA3dFnaaLRKtoag: one consistent sample library across every shot; fixtures/goldens only.
Story (doc comment atop crates/snipdeck-ui/tests/support/main_fixture.rs): board Work = Everyday 6 (teal), Auto-replies 1 (amber), Screenshots 1 (violet) = 8 items, All items 8, Recent 2; pinned = Invoice reminder, Retry helper, Design spec (Main flags + Panel strip); Personal·Addresses has Home address; Invoice reminder form = Name, Number, Due date, Notes, Sign-off (`fill_fixture::invoice_fields`, used by `populate`; `fields()` kept for logic tests); Symbols tests set board name "Work" (no tabs: they overflow the 320 px strip); CROP_TOP removed from scripts/promo_video.py and docs/promo/script.md.
## Done
- Fixtures (main, panel, picker, editor, fill, symbols), list renames in logic tests, tag counts (billing 2, meeting 1, sql 1), editor-tools golden now a Retry helper code item with sql tag, template editor content, logic-test fixes (blind2_a11y, polish_1, panel_logic chips, picker_logic breadcrumb, main_window_logic tag-delete text, fill_logic preview, panel.rs hc tab run 45..=80, picker.rs X column). Gallery lines in editors_logic (2740/2783) deliberately keep "Addresses"/"Email replies".
- Build warm in /tmp/target-shots (needs 12G swap: fallocate -l 12G /tmp/swapf; chmod 600; mkswap; swapon).
## Test status
- Before blessing: all real logic failures listed above were fixed one by one; picker/symbols/panel/polish_1 targeted tests pass. NOT yet confirmed: full `cargo test -p snipdeck-ui` after fixes. A `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --no-fail-fast` run (log /tmp/logs/t2.log) was in progress at handover; the golden PNGs in the last commit may be partial.
## Next
1. `UPDATE_GOLDEN=1 CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR=/tmp/target-shots cargo test -p snipdeck-ui --locked --no-fail-fast -- --test-threads=4`, then the same without UPDATE_GOLDEN; fix any remaining non-golden failure (grep "^---- " in the log, ignore testing.rs:323).
2. List changed goldens (`git status --short crates/snipdeck-ui/tests/golden`) for the PR body.
3. `CARGO_BUILD_JOBS=1 scripts/release_shots.sh`; view each changed image at 1x; check README captions (fill form, Panel tab, counts).
4. `scripts/gate.sh --changed`; open ready PR (base claude/compassionate-pascal-pod8ux); Opus-medium reviewer subagent looks at the images and fills "## Review".
5. Message hub when CI is green. If the Fable polish PR merges first: merge base, re-bless, rerun shots.
## Blocked
- none
