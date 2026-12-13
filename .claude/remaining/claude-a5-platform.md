# claude/a5-platform remaining work

## Done (uncommitted work is committed in slices; see git log)
- M1 explorer_save: ensure_key, secrets sealed or skipped+counted, finish_create always, locked library undo
- M11 refused paths -> Request::Save with left_out + toast (handover, cli, explorer_menu)
- M19 installer dontcreatekey + installer_check rule
- platform 8 (DllCanUnloadNow), 9 (selection cap in shell), 10 (demo run skips registry), recent5 #3 (hidden start)
- platform 11 worker + recall-file skip in explorer_save
- M21 docs + test; workflow edits (release.yml, release-build.yml, scripts/check-shell-dll.ps1) in a last commit
- extras 5 docs (README, site, privacy, store-listing, playtest, changelog, user-guide)

## Also done (second slice)
- bindings 4 (Explorer switch reverts + toast on a failed registry write), platform 7 (classic menu N saves join), tools 2 (Styles font last for non-Latin scripts), tools 3 (decimal mark), tools 4 (alpha, translucent note), tools 5 (unique names)

## Next
- fmt, clippy, doc, gate, codemap; commit slices; workflow commit last; PR + reviewer pass + CI

## Blocked / not done
- M23 (Styles fold rewrites typed characters): real fix is range tracking (M); narrowing the map breaks pinned round-trip tests for circled/fullwidth/small caps. Left for the hub.
- extras 12 (SEH filter allocates): large and unverifiable off Windows; not changed.
- M18/M24 (3,817 names), PLATFORM-39 (no release yet), ARM64, zh-Hans installer: recorded choices
- GUI start/--quit smoke test in release.yml: not added (cannot verify on a runner from here)
