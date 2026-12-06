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
## Batch 2 triage (no code change; #127 merged)
- audit3 M6: base already had DataFolderAtRisk (paths.rs); my duplicate dropped in the merge.
- audit4 data 9 (missing-db check) and M22 (minimised windows): already handled in base.
- audit4 panel 30 (6 px collapsed tab): DESIGN.md §5 specifies 6 px; a design call for the owner.
- Fable blind round / UI-coupled: recent 4 (Styles text kept across tab), recent 5 (14 styled copies per caret move), recent 10 (click settings on Recent rows), bindings 7 (Rust-worded text after language change), main-19 key names.
- Windows-only, owner: platform 3 (clipboard-restore copy to Recent), platform 4 (undo expansion loses earlier clipboard), platform 36/39, recent 13, extras 12, extras 2/3, M23.
- Perf, needs measurement: perf 3, audit3 M25-M27. Data: data 8, audit3 M24 (English symbol names).
## Batch 2 measurements (hub: "fix perf items if real")
- M27 (1-2 char search): only 1-2 character terms in an unspaced script (CJK, Thai, Lao, Khmer, Myanmar, Hangul) use the LIKE scan (`Term::searches_body`), other short terms skip the body. Measured in a dev-profile test (`measure_one_character_cjk_search`, ignored, prints): 20,000 items x ~500-char bodies, every item a hit: 60 ms. (Extrapolated, not measured: ~300 ms at 100k in dev; release should be several times faster.) Not worth a debounce/FTS change now; closed as low. (`snipdeck-store` refuses a release build with the `testing` feature (compile check in `src/lib.rs`), so the numbers are dev-profile.)
- M24 (English symbol names, 2,194 chars): content translation of the name tables per language, not a code fix; owner/translator work. Left open.
- M25 (rows rebuilt several times per sync): needs a running Main with a large library to measure; the quadratic part is already gone. Left for the perf round (needs UI).
- M26 (Settings Flickable under software renderer): owner-reported lag on Windows; not measurable on Linux. Left open, Windows.
- data 8 (backup silently over attachment-bytes/items.json limit): items-count near-limit warning already exists (doctor.rs); attachment-bytes warning not added.
- panel 30: DESIGN.md §5 says "a 6px tab"; code (`frame.rs HANDLE_THICKNESS = 6`) already follows it. No change.
- README/SECURITY "no release yet" text: left for release prep.
