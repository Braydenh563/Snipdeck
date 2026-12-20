# W2/W2b capture/clipboard/toast feedback (owner playtest 2026-12-20)

## Done
- #216 clipboard-exclusion and #215 capture-toast: merged by the hub (base 236a124). #215: `from_outside` renamed `with_outside` (clippy 1.100.0); Undo on capture/Explorer toasts is asserted in `tests/picker_window.rs` (label + click).
- #217 claude/w2-file-text-copy: base 236a124 merged (create_ctl.rs doc conflict, codemap), test added `a_text_file_and_a_picture_together_do_not_claim_that_all_were_saved_as_text`. Sonnet review: no blockers.

## Next (#217)
- Local run in progress when context filled: `cargo test -p snipdeck-app --lib explorer_save`, then `RUSTUP_TOOLCHAIN=1.100.0 GATE_BASE=origin/claude/compassionate-pascal-pod8ux scripts/gate.sh --changed` (logs were in the session scratchpad: not kept). Read CI instead: one `gh api repos/braydenh563/snipdeck/commits/<sha>/check-runs` call.
- If a Settings golden differs (description grew one sentence): view the diff, bless, list it in `## Review`.
- Fill `## Review` (sonnet verdict below) and `## Checks` (three gate lines) in the #217 body.
- Review findings left open: (low) a text save with skipped files shows AddedSomeFiles, which does not say "as text" (needs a new string in 6 locales); (nit) Settings description is long.
- `scripts/gate.sh --full` once; retro.

## Blocked
- Windows-only behaviour: owner playtest items 13, 13a, 35-46.
