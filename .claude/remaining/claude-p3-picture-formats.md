# claude/p3-picture-formats (plan row critic-image-formats-jpeg)

Done: tests first for picture decoding (all paths), replacement, history budget; callers wired to
`picture::into_png` (stubbed to the old PNG-only behaviour until the red run).
Next: red run, implement picture.rs, replace in save.rs/editors.slint/file_dialog, i18n, goldens,
screenshots, SPEC/CHANGELOG/CODEMAP, cargo deny, size.
Blocked: cargo waits for another worktree's `gate.sh --full`.
