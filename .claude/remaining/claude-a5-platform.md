# claude/a5-platform remaining work

## Done (uncommitted work is committed in slices; see git log)
- M1 explorer_save: ensure_key, secrets sealed or skipped+counted, finish_create always, locked library undo
- M11 refused paths -> Request::Save with left_out + toast (handover, cli, explorer_menu)
- M19 installer dontcreatekey + installer_check rule
- platform 8 (DllCanUnloadNow), 9 (selection cap in shell), 10 (demo run skips registry), recent5 #3 (hidden start)
- platform 11 worker + recall-file skip in explorer_save
- M21 docs + test; workflow edits (release.yml, release-build.yml, scripts/check-shell-dll.ps1) in a last commit
- extras 5 docs (README, site, privacy, store-listing, playtest, changelog, user-guide)

## Next
- compile + targeted tests (first build OOM-killed once; retry)
- bindings 4 (Explorer switch on failed registry write), extras 12 (SEH filter), platform 7 (classic menu N saves)
- tools 2/3/4/5, M23 (flag to hub), recent-b 2/3
- i18n strings if any new; fmt, clippy, doc, gate, codemap
- PR + reviewer pass + CI

## Blocked / not done
- M18/M24 (3,817 names), PLATFORM-39 (no release yet), ARM64, zh-Hans installer: recorded choices
- GUI start/--quit smoke test in release.yml: not added (cannot verify on a runner from here)
