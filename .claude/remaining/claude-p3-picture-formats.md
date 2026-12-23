# claude/p3-picture-formats (plan row critic-image-formats-jpeg)

Done: the feature; both review rounds, tests first; decoding and reading of pictures on a worker
on every way in (crates/snipdeck-app/src/off_ui.rs, drop_read.rs); merged claude/hub3-train-4
(ba3c7f58).
Next: targeted tests, clippy 1.100.0, scripts/checks.sh, push, report. Then nothing.
Blocked: nothing.

Limits: damage inside a JPEG restart interval is accepted; a JPEG without an end marker and a
progressive one with padding between scans are refused; Ctrl+Enter from a field scrolled out of
view reaches nobody (Slint drops focus first, the same in every scrolling form).
For package 5: HANDOVER "Not built yet" (~line 89) and windows-playtest Step 38 ("a JPEG ...
Nothing was added") are wrong once this merges.
