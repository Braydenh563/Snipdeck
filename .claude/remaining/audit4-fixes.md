# audit4-fixes
Done: H2, H1, M1, M2, M8, M3, M6, M14 (fullwidth punctuation/U+3000 only).
Next: reviewer pass, PR body, hub report.
Not done (owner call): M14 rest (circled digits, Letterlike, small caps), M11, M12, M17-M21 (need a running app, Windows or a profile).
Skipped on purpose: M15.
Unverified: no local cargo run; CI is the check.

## Owner calls (decision → recommended default)
- M4 import undo erases later additions → record item ids in the import step and undo only those; default: do that (store change, own PR).
- M5 Ctrl+Z on new secret item is permanent → default: toast "can't be redone" and keep the item in Trash instead of hard-deleting.
- M7 Reset in Privacy/Programs wipes lists → default: Undo toast (no confirm dialog); update the test to assert the toast.
- M13 symbol group names English → default: translate the 10 names in `i18n.tsv` (data only).
- M14 rest (circled digits, Letterlike, small caps) → default: leave unchanged; styles own them.
- M15 styled glyph fonts → needs a Windows look at the Styles tab; default: ship, bundle a maths font later.
- M9/M10 Windows waits → default: add a timeout (M9 2 s) and restore clipboard after the Target's first read plus 250 ms (M10), verify on Windows.

## Not-reached mediums, triaged (no change made; each needs a running app or Windows to verify)
- M11/M12 Slint list cursor/scroll: need a measurement from the running app (ListView virtualisation); default: scroll the list to the cursor row after Page/End and F2/Delete only when the list owns focus.
- M16 DONE in #124: start-up toast `DataFolderAtRisk` (every start while at risk), translated, unit-tested.
- M17 eyedropper: hide Settings/Help/Symbols too (main.rs:1070); Windows-only, verify there.
- M18 names: data work (names-*.tsv.z), own PR.
- M21 only fires for 1–2 CJK/Thai characters (fts.rs `searches_body`); a fix is a debounce or off-thread search, which needs a profile and a running UI → owner call.
- M19/M20 perf: need a profile first; default for M21: run the 1–2 char LIKE scan off the UI thread or debounce 120 ms.

- #124 DONE: M16, M13, M9 (2 s bound on the history read), M10 (SETTLE 250 ms), M7 (Undo toast on Reset), M5 (undo of a secret creation goes to the Trash with a toast), M4 (import undo removes only its own items). M9/M10 are on the Windows checklist in tools/windows-test/README.md (unverified on Windows).