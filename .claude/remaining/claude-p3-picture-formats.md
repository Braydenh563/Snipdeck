# claude/p3-picture-formats (plan row critic-image-formats-jpeg)

Done: tests first (df426e7 is tests + stubs); picture.rs, replace (save.rs, editors.slint,
history), file dialog filter, i18n (strict check passes), SPEC, user guide, CHANGELOG, CODEMAP,
rustfmt.
Next: red run (app files and file_dialog.rs from df426e7, keep the new slint), green run,
goldens (item-editor-image-light, item-editor-file-dark) + screenshots, clippy --no-deps on the
touched crates, cargo deny, size, plan tick.
Blocked: cargo on hold at the coordinator's request (nothing has been compiled or run yet).
For package 5: HANDOVER "Not built yet" (~line 89) and windows-playtest Step 38 ("a JPEG ...
Nothing was added") are wrong once this merges.
