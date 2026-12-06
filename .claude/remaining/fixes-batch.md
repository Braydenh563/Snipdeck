# fixes-batch (worker; base claude/compassionate-pascal-pod8ux)
## Done (batch 1, branch claude/fixes-batch-1)
- audit4 ux1 (HC hover on checked Button), ux2 (Welcome focus on `changed step`), ux3 (find count live), ux5 (Filter expanded only while its menu shows)
- audit4 main3 (focus return from key-opened dialog/palette), main4 (rail tag offset; nav-cursor clamp), main5 (menu Move up/down on the menu's row), main6 (splitter actions)
- audit4 bindings2 (backup Delete pending cleared on list change), bindings3 (Esc ignored while master step runs), bindings8 (minutes plural)
- audit4 data3 (set-aside notice names Settings > Backups and your data > Restore), panel1 (refused use keeps Picker/fill form), recent-b4 (no "New tag…" with several targets)
- audit4 extras4 (CHANGELOG/user guide), tools4 (notices); README/SECURITY "no release" text left to owner at release time
## Not real / already fixed
- audit4 recent-b3: quick box already keeps its text when the host did not take it (keep-ticks, audit4 M2 fix).
- blind3 M13 (Manage lists released on close), M3 (clamp message), M16, M2: fixed earlier (leftovers-5).
- blind3 Lows 1-12,17,19-22: the blind3-lows-2 worker's; #121 did 14-16,18.
## Blocked / owner or Fable
- blind3 M11 menu roles: Slint 1.18.1 has no menu/menu-item AccessibleRole (menu.slint note); focus parts need AT-SPI: to Fable blind round.
- blind3 M14 selection contrast (palette token change, moves many goldens; design call): to Fable blind round.
- blind3 M6 list jumps to top after save: controller keeps the selection (test exists); scroll offset needs a running Panel: to Fable blind round.
- H2 follow-up: tab strip reveal test covers host set_current_tab (All lists pick and Recent are the same property path); no defect found.
## Next
- batches 2+: audit4 Lows (data, library, perf, recent, platform, extras), audit3 M6 M23-M27
## Review notes (batch 1)
- Opus "blocking" (Move up/down collapses multi-select) not real: those menu rows are `disabled: root.multi`.
- de at-risk toast "sie"->"ihn" fixed.
