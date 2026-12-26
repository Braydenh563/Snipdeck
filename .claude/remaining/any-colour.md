# any-colour (branch claude/any-colour, PR into claude/compassionate-pascal-pod8ux, never merge)
Done, pushed: core `Colour`, store V20 (+custom_colours), format 1.5, app `hues.rs` (registry, picker wiring), UI picker, filters/menu, SPEC/DESIGN/guide/changelog, translations, CODEMAP.
Build: CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0, 8G /swapfile.
## Next
- [ ] full `cargo test --workspace` (log: scratchpad/test.log), fix failures; view every changed golden light+dark
- [ ] reviewer findings (opus reviewer agent)
- [ ] goldens: picker, list tab + sidebar with a custom colour, light and dark
- [ ] fmt, clippy (+1.100.0 too), doc, scripts/checks.sh, scripts/gate.sh
- [ ] merge origin base branch, remove this file, PR ("What and why / Checks / Not verified"), subscribe, report to @parent
PR notes: V20 uses add/copy/drop/rename, not rebuild (nothing dropped, FKs/FTS untouched); inline picker not a modal; Panel colour menu has no "More colours…" (text menu); custom name = hex; items/tags gain Rose.
