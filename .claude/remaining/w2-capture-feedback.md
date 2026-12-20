# W2 capture/clipboard/toast feedback (owner playtest 2026-12-20)

Base: claude/compassionate-pascal-pod8ux at 5624069 (merged into all three branches). Stopped on the hub's request; a fresh W2 session takes over.

## Done (PRs open into the base, ready for review)
- #215 claude/w2-capture-toast (head 5bd02b8 + this note): toast window shows while the Panel is collapsed/hidden and for capture/Explorer saves made outside Snipdeck; outside saves go to the list the Panel last showed, never a palette (`capture::outside_list`). Results: `--test picker_window` 24 passed; `--lib` 1895 passed, 1 ignored; red confirmed with the old rule. Sonnet review: no blockers, findings applied.
- #216 claude/w2-clipboard-exclusion (head 2d0720a): `CanUploadToCloudClipboard`=0 and browser password pages excluded; snapshot reads markers from the open clipboard; Win+V "no sync" decision in now.md, SPEC, privacy.md, user guide, playtest 13/13a. Results: `-p snipdeck-platform --lib clipboard_watch` 7 passed; `cargo check` and stable `cargo clippy -D warnings` for `x86_64-pc-windows-gnu` clean. Sonnet review: no blockers, findings applied.
- #217 claude/w2-file-text-copy (head c6b69b7): "Save contents to Snipdeck", toast `AddedFileText`, Settings/guide copy, 6 locales (`i18n.py check --strict` clean). Results: `--lib explorer_save` 24 passed; `--test toast_texts` 9 passed; `-p snipdeck-platform --lib explorer_menu` 13 passed.

## Next
- #215: the test added after review, `a_save_while_the_panel_shows_a_palette_goes_to_an_ordinary_list_and_names_it` (controller/tests/explorer_save.rs), has NOT been run. Run `cargo test -p snipdeck-app --lib explorer_save`.
- All three: `scripts/gate.sh --changed` (GATE_BASE=5624069) and `cargo +1.100.0 clippy --workspace --all-targets --locked -- -D warnings` have NOT completed on any branch (first run lost to a full disk, second stopped). Paste the three gate lines into each PR's Checks.
- #217: no independent review yet (reviewer / ux-auditor); Settings goldens may differ (description grew one sentence): bless after viewing the diff.
- `subscribe_pr_activity` not called for any PR. `scripts/gate.sh --full` once before the final push; retro.
- Environment notes: enable swap before building snipdeck-ui (OOM); one gate run fills ~30 GB of target/debug/deps: prune test executables between runs. The 1.100.0 toolchain needed `rustup component add clippy`.

## Blocked
- Windows-only behaviour needs the owner's playtest (items 13, 13a, 35-46 and the collapsed-Panel capture step in #215).
