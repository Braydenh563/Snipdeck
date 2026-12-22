# claude/p3-picture-formats (plan row critic-image-formats-jpeg)

Done: the feature (pushed 7792b25); the 11 review fixes written, tests first (13 app tests and 2
UI tests seen failing on the old behaviour), translations, SPEC, user guide, CHANGELOG, cargo deny
and third-party notices pass.
Next: green run (app, then UI), goldens if they move, clippy 1.100.0, scripts/checks.sh, push,
merge origin/claude/hub3-train-all (2375fcc1), run the checks again, push.
Blocked: nothing.
For package 5: HANDOVER "Not built yet" (~line 89) and windows-playtest Step 38 ("a JPEG ...
Nothing was added") are wrong once this merges.
