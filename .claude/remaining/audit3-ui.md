# audit3-ui
Done+merged (PR 45): #8, M11, M12
Done+merged (PR 50): M14+ux4, M15, M16, M17, M18 (no render test), M10, M19, M7, M22 (Main/Settings only, no test), ux5
audit3-ui-3 (branch claude/audit3-ui-3):
- skip: M13 (done on base 30aba9d), M21 (bindings 1, audit3-data-2), M23 (Windows only), library 3/5 (base), tools 5/6 (base)
- done: M20, main 4/6/7/10, panel 7/9, recent 5/6/8/12, ux 6/7 (+ i18n for 4 new strings); PR #60. Then tools 7/8 (8 = guard test only)/9, recent 11, ux 8 (+3 help-tips goldens), base merged in twice
- done: ux 9 (+onboarding-welcome, library-chips goldens)
- done: recent 10, M17/M18 render tests
- done: panel 3/4/5/6, recent 7
- dropped: main 5 (glossary decision: keycaps stay English); recent 13 deferred (needs the pipeline's release wait on a timer, Windows-only to verify)
- done: main 9 (Filter/Sort focus return, keyboard menus at the cursor row), panel 8 (frame floor follows text size); base 5c202a28 merged; Settings + library-chips goldens re-blessed (base L8 Reset buttons)
- done: base 68dffbb3 merged (a6dbcd6c), gate --changed ok, CI green, #60 clean
- skip: tools 4 (done on base d07be356); library 4, recent 14-19 (final2 #2-#9), bindings, extras: on audit3-data's next list
- next: none (scope finished; #60 awaits the coordinator)
- note: snipdeck_ui compiles only at CARGO_BUILD_JOBS=1 here (OOM at 2)
- blocked: none
