mode: continue
status: active
max-continues: 80
max-idle-minutes: 60
finish-up-line: 85%
started: 2026-11-29 15:25   # owner asleep: "continue pushing to finish everything"

- [x] Merge #38 ci-split (06a89d80; #34 #37 #39 #40 updated, #36 conflict resolved e3d649c1; hub notes PR #41) when green; push hub notes onto it after; update-branch #34 #36 #37, merge each when green
- [x] Merge #39 symbols+runes (merged 9526cf92) (#40 audit-3 merged 10154f86; #34 674b0c3a, #37 a2a2d405, #41 merged)
- [ ] After #36 (merged a2f94b17): boards worker resolving base conflicts on claude/boards-drag, then hub opens its PR
- [ ] Merge worker PRs as green: #43 promo merged 3565c433, #45 audit3-ui merged f1f136e8; #47 template-help-2 merged c8eafbda; #42 audit3-data merged f0f918c5; #44 perf merged 1d585caa; #49 audit3-symbols merged 6b177b7d; #50 audit3-ui-2 merged be593536; #44 perf (conflict, worker merging base), edge-polish-2, template-help-2, audit3-data, audit3-ui-2, audit3-symbols
- [x] Fable blind user test 1 (#46 merged 8bf72e17) -> 54 findings assigned: a11y session_01NKjURsjRGUWCM9mEihDxAB, visual session_01NKjURtwDDQwRcbnGntHHea, boards (H4 H9 H14 M4 M6 M17 M18 L4 L17), template-help (H7 H12 M7 M19 L14 L16), perf (H8 M5 M8 M12-15 L2 L8 L15)
- [ ] Merge blind1 fix PRs as green
- [ ] Empty-state: [!] owner must OK the crops (sent 15:23) before blessing; then bless, gate, PR, merge
- [ ] Release prep (screenshots, README, guide, changelog) after features + audit fixes land
- [ ] Store submission [!] owner
