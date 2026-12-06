# release-fixtures (branch claude/release-fixtures, PR targets claude/compassionate-pascal-pod8ux)
Task: one sample library across every shot (hub session_01NKjURvsEA3dFnaaLRKtoag). Fixtures/goldens only.
Story (also in the doc comment of tests/support/main_fixture.rs): board Work = Everyday 6, Auto-replies 1, Screenshots 1 (= 8, pinned 3); Personal·Addresses has Home address; Invoice reminder form = Name, Number, Due date, Notes, Sign-off.
## Done
- Fixtures edited (main/panel/picker/editor/fill/symbols), list names renamed in logic tests, CROP_TOP removed.
## Next
1. `cargo test -p snipdeck-ui --locked` (CARGO_TARGET_DIR=/tmp/target-shots, swap 12G first); fix logic-test breaks.
2. `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui`, then list changed PNGs for the PR body.
3. `CARGO_BUILD_JOBS=1 scripts/release_shots.sh`; view changed images at 1x.
4. `scripts/gate.sh --changed`; PR (ready, base claude/compassionate-pascal-pod8ux); Opus-medium reviewer fills "## Review"; message hub when CI green.
5. If the Fable polish PR merges first: merge base, re-bless, rerun shots.
## Blocked
- none
