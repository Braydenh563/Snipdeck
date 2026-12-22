# The "1.0 check" (tools/windows-test, -Mode release)

Done (nothing has run, here or on Windows):
- `tests/release-check.json`: 30 steps, 37.5 min on paper, 21 judged by the machine. `judge` says who judges a step and how,
  `guide` names the steps of `docs/windows-playtest.md` it covers. Checked with python only.
- The new opening of `docs/windows-playtest.md`. It describes a mode that does not exist yet: do not merge it alone.

Next (waits for the owner: PowerShell in this container was denied by auto mode; do not work around it):
- `run-tests.ps1 -SelfTest` fails with this JSON until flow.ps1 knows the mode: a `quickOnly` file is checked with mode `qc`,
  and these steps have `release`, not `qc`, so none would run.
- flow.ps1 `Test-StepInMode` and `Get-PlanSpikeIds`: mode `release` = steps with `release: true`. run-tests.ps1: the
  ValidateSet, the data folders, `Get-StepVars` (reads qc-data now), the reset of a new run, Close-OtherSnipdeck, the
  SelfTest's mode list. The .bat gets the third choice, as 1.
- `auto/rc.ps1` with the 22 `Invoke-Rc*` functions, their mock and selftests, each with a case where the app is wrong and the step says F.

Reuse as it is: Resolve-AutoChecks, New-AutoCheck, Enter-AutoHandsOff, Wait-Auto*, Send-AutoKeys, Send-AutoText,
Invoke-AutoClick (held keys), Get-AutoClipboard, Get-AutoUiaElements, Get-AutoEditText, Get-AutoWorkArea,
Open-S1Notepad, Reset-S1Notepad, Get-QcPanel, Set-QcPanelVisible, Find-QcPanelElements, Enter-QcNotepad.
Invoke-QcHotkey and Invoke-QcDockWorkArea need only the settings path as a parameter.
New: read/put back string and binary registry values and whole keys; formats on the clipboard; Caps Lock state and hold.

Hazards found in the app's code. The script must handle each one:
- A start without `--data-dir` opens the OWNER'S library: the start-up entry has only `--hidden`, and an Explorer save or a
  `.snipdeck` argument starts Snipdeck when none is running. So: no sign-out while the entry is on, and an Explorer command
  only while the test copy is seen running. Copy a backup into the test library's `backups` folder, never pass it as an argument.
- Every start with the Explorer setting on points `HKCU\Software\Classes\*\shell\Snipdeck.SaveFile` and `.SavePath` at the running
  copy. Save both keys before the FIRST launch, restore at the end and after a crash. The Quick check does this today
  without putting them back (the owner's own Snipdeck repairs it at its next start): give it the same save and restore.
  Package 5 changes the app here and package 1 the shared Hello key; keep these guards anyway.
- Start with Windows writes `Run\Snipdeck` and deletes the `StartupApproved\Run` record (binary). Save and restore both.
- All libraries share one Windows Hello key named "Snipdeck". Turning Hello on reuses it; turning it OFF, in any
  library, deletes it and breaks Hello in the owner's own library. The Hello step is skipped when the owner uses Hello.
- A settings.json without `hotkeys` gets the old chords. The prepared one must name them (Ctrl+Shift+Y, Ctrl+Shift+Space,
  Ctrl+Alt+C) and set onboarded, expand_triggers, suggest_triggers, clipboard_clear_secs 10, recent_history.
- The owner's clipboard is overwritten: say so at the start. Never write it to a result file.

Test items: a prepared `.snipdeck` file (docs/format.md, 1.2 or later for triggers): Check one, Check two (trigger ;rc),
Check command, Check secret. A sensitive item cannot be prepared in the file without a key, so the script marks Check
secret Sensitive in the app. Check the file here with snipdeck-portable's importer.

Left out: #267 (final line breaks in a terminal), #254 (Picker per app), #263 and #270 are open; step 6 uses one line, so it
does not depend on #267. After #271 shows as merged: merge the release branch into claude/kd-keys-dock, bring this
commit over, open the PR from there.
