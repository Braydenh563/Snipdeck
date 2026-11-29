# blind1-visual (branch claude/blind1-visual)
Done (code + tests, per-fix commits): H1, H5, H6, H11, M3 (harness part), M10, M11, M20, M21 (sizing), M22, L1, L5 (labels), L6, L12, L18.
Not reproduced in harness (tests pass): L3, L5 popups.
Windows-only, unverified: M3 320x230 logical, L7 placement, M21 activation, H5 Windows text-size propagation.
Next: re-bless goldens after rebase; gate --changed; push; PR.
Never commit crates/snipdeck-app/src/platform.rs (skip-worktree, local patch).
