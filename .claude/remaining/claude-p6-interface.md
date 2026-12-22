# p6 interface (branch claude/p6-interface, base claude/compassionate-pascal-pod8ux)
## Done (uncommitted until first push)
- Rows: hint focus/Esc, manager rows HC, custom preview, long dates, dropdown focus, hints on hidden Main, paste-next tab stop, recent page step, segmented outline, lock mark, stack plural, mixed nouns, palette file name, main room per monitor
- New strings in six locales; fr "pile à coller" unified
## Next
- onboarding first run 225 % (test written, fix pending)
- check HC + segmented tests fail on old slint; settings_window.rs date tests
- fmt, clippy (+1.100.0), doc, goldens, gate --full, reviewer, ux-auditor, PR
- second PR: Colours "Saved" chooser on claude/p6-colours-chooser
## Blocked
- notes-menus-clip-at-window-edge: owner's Windows check
## Hub audit items (2026-12-22, all taken; tests first)
1. main_window.slint "Delete for good?" (confirm-kind 4) keeps a row index -> keep the id or close on change; check kinds 1, 2
2. components/colour-picker.slint ~130-146: arrows must move, Enter/Space/click apply (tag + group colour dialogs)
3. editors.slint ~2937/3096/3135 Tags window ListViews: Tab cannot reach rows past the view
4. MainModel::reload (main_window.rs ~740) cursor index vs selection key; Recent rows too (main_binding.rs ~2144); reuse cursor_after (binding.rs ~2179)
5. Main group rename: window keys beat the field (main_window.slint ~1656-1773; guard as panel.slint ~1512)
6. Colours chip menu "Delete" -> it moves to the Trash
## State
- pushed 506299f; base moved to ce04ca4 (docs/plans, hub3-state): merge before PR
