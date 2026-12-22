# P11 round 7 repairs: PR #288 (time box reached 2026-12-22 15:32 UTC)

Done: all rows fixed with tests; goldens re-blessed for this branch's changes; reviewer pass (before the hub's additions).

Next:
- `picker_logic::the_controls_have_roles_and_labels` fails: "Shift Enter" footer hint missing (line 786). Suspect `fit-width` as preferred-width or the `narrow` value at first layout in `picker.slint`.
- Re-run `snipdeck-app` tests (use_paste L5, colours_window "More formats…", main_window Trash search, settings_window L6 and import row).
- Look at the dark goldens; clippy (+1.100.0), rustdoc, `scripts/checks.sh`, one ux-auditor.

Red on claude/p6-interface too (not this branch): colours x150 golden, select-field count 23/22, multi-delete, three Delete-key tests in main_window_logic.
