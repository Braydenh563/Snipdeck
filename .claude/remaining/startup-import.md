# startup-import (branch claude/startup-import-fix)
Done: startup.rs plan fn + tests; main.rs uses it (Main window opens on normal launch, one-time hidden-start notice, problems/first run never hidden); empty-state Import -> Command::ImportLibrary; i18n for notice.
Next: run startup unit tests, main_window test, gate --changed, push, PR.
Blocked: Windows behaviour unverified.
