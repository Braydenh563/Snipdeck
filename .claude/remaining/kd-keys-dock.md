# KD: keys, typing, dock

Done (coded, tests written, not all run): rows 10, 32, 9, 15, 31, 78, 26, 43, 53, 54, 55, 56, 57.
Closed as wrong: 49 (the tray's window is made before its icon and stays when the icon is refused, so it hears the session end; both hidden windows come from the same `HiddenWindow::spawn`).
Next: run tests, see each new test fail without its fix, Windows-target check, clippy 1.100.0, two reviews, gate.
Blocked: the PR waits for the hub's word that #260 is merged and which branch to merge.
