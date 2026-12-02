# blind3-panel remaining work

## Done (PR #94, branch claude/blind3-panel)
- H1 toast names the paste just made; H9 toast above footer; H8 quick-add kind row; H3 test (passes, fixed by H1)
- M2: open_new_item_with ignores a parked New draft when text is supplied (test a_seeded_new_item_ignores_a_parked_new_item_draft)
- H2 test the_tab_strip_scrolls_the_current_list_into_view_when_the_host_changes_it passes: Slint strip already reveals the current tab

## Blocked
- Goldens moved by H9, NOT blessed (owner must type OK in the blind3-panel session): panel_copy_route_with_a_toast_in_dark, panel_undo_toast_in_dark, colours-{light,dark}-x{100,150}. Crops in .claude/audit/blind3-panel/. CI Linux test fails only on colours_window until blessed (UPDATE_GOLDEN=1).

## Next
- H2: try the "All lists" menu pick and Recent/none-selected routes (test through ListsMenu `picked`, then check the strip); also a 128px strip: consider collapsing into the All lists menu
- H4: Panel grows with text size; keep "Keep Panel open"/pin visible at 150%+, never drop a toolbar action without putting it in the More menu
- Mediums: M6 list jumps to top after save, M11 menu roles/focus return, M13 closed windows in a11y tree, M14 selection contrast, M18 quick-box hint and "Add (Enter)" label, M20 cursor starts in Title
- Lows: "Def…" board name cut, toast wording ("Item pinned"/"Restored 1 item"), raw template text in toast
- Run scripts/gate.sh --changed before each push (never run yet); regenerate docs/CODEMAP.md (python3 scripts/codemap.py) after any code edit
- Build: CARGO_BUILD_JOBS=1, -j2, one test file at a time, swapon /swapfile
