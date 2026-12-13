# a5-i18nperf remaining work

## Done (PR 1, branch claude/a5-i18nperf)
- M18 register rule (de du, fr vous) + 22 strings + tests
- M23 unstyle narrowed to maths alphabets, plain row keeps full map + tests + docs
- Stale docs: README, site, store-listing, privacy, CHANGELOG, windows-playtest
- SEH filter no-alloc rewrite (native_crash.rs, windows/exception.rs, crash.rs)
- Portable app.old data guard (core.ps1, release.ps1, selftest case)
- Workflow patch docs/patches/release-yml-tag-check-and-shell-pdb.patch (extras 4 pdb, extras 6)
- Already fixed in code before: THIRD_PARTY_NOTICES credits (tools 4); spikes lockfile note (extras 14)

## Next
- compile-check windows target, fmt, clippy, doc, gate, codemap, reviewer, push, PR
- PR 2 (a5-perf): M25 build once per sync + counter test; M26 Settings lazy sections + numbers
- PR 3: M24 names translations

## Blocked
- snipdeck-ui is OOM-killed on test builds here (use CARGO_PROFILE_DEV_DEBUG=0)
