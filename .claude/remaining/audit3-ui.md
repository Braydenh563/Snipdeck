# audit3-ui
Done+merged (PR 45): #8, M11, M12
Done+merged (PR 50): M14+ux4, M15, M16, M17, M18 (no render test), M10, M19, M7, M22 (Main/Settings only, no test), ux5
audit3-ui-3 (branch claude/audit3-ui-3):
- skip: M13 (done on base 30aba9d), M21 (bindings 1, audit3-data-2), M23 (Windows only), library 3/5 (base), tools 5/6 (base)
- done: M20, main 4/6/7/10, panel 7/9, recent 5/6/8/12, ux 6/7 (+ i18n for 4 new strings); PR #60. Then tools 7, tools 9 (pushed to #60), base merged in
- next: render tests M17/M18, main 5/8/9, panel 3-6/8, recent 7/10/11/13, ux 8/9, tools 4/8 (test in progress); then recheck audit3-data-2 for bindings/extras/library 4/recent 14-19
- note: snipdeck_ui compiles only at CARGO_BUILD_JOBS=1 here (OOM at 2)
- blocked: none
