# golden-regen (PR #103, head b5e3fba)

## Done
- Nothing pushed. Branch fast-forwarded locally to b5e3fba.

## Blocked
- rustc `snipdeck_ui` (lib) OOM-killed twice, peak RSS ~13.8-13.9 GB on a 15 GB box.
  - Run 1: CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 UPDATE_GOLDEN=1 cargo test -p snipdeck-app --test colours_window --locked
  - Run 2: same + CARGO_PROFILE_{TEST,DEV}_CODEGEN_UNITS=256 RUSTFLAGS="-C debuginfo=0 -C opt-level=0"
- Needs a bigger machine (owner).

## Next (on a bigger machine)
1. Merge base claude/compassionate-pascal-pod8ux; take base's version of the 17 conflicted PNGs (item-editor-*-light, symbols-*-light).
2. UPDATE_GOLDEN=1, one test file at a time: colours_window, settings_*, editors, help, then all other snipdeck-app / snipdeck-ui tests (--no-fail-fast).
3. Owner OK on goldens already given in the worker session (no crops needed); commit, scripts/gate.sh --changed, push, tell hub the head.
