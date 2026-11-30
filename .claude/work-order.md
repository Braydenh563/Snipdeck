mode: continue
status: active
max-continues: 80
max-idle-minutes: 60
finish-up-line: 85%
started: 2026-11-29 15:25   # owner asleep: "continue pushing to finish everything"

- [x] Merge #38 ci-split (06a89d80; #34 #37 #39 #40 updated, #36 conflict resolved e3d649c1; hub notes PR #41) when green; push hub notes onto it after; update-branch #34 #36 #37, merge each when green
- [x] Merge #39 symbols+runes (merged 9526cf92) (#40 audit-3 merged 10154f86; #34 674b0c3a, #37 a2a2d405, #41 merged)
- [x] boards-drag PR #52 opened by hub (merge when green)
- [ ] Merge worker PRs as green: merged #43 #45 #47 #42 #44 #49 #50 #46 #39, #48 13c77cb1, #51 8a4feb8c, #52 501dff57, #57 2eb2ee61, #58 M4 3e113151, #59 21f1ba2a, #53 a954b101 (hub merges), #63 952c050e, #64 85841322; open: #62 blind1-boards, #65 blind1-visual, #56 templates, #60 audit3-ui-3, #61 blind1-fixes, #59 audit3-extras, #53 a11y, #54 settings-lazy (testing), #55 empty-state (approved)
- [x] Fable blind user test 1 (#46 merged 8bf72e17) -> 54 findings assigned: a11y session_01NKjURsjRGUWCM9mEihDxAB, visual session_01NKjURtwDDQwRcbnGntHHea, boards (H4 H9 H14 M4 M6 M17 M18 L4 L17), template-help (H7 H12 M7 M19 L14 L16), perf (H8 M5 M8 M12-15 L2 L8 L15)
- [ ] Merge blind1 fix PRs as green
- [ ] Empty-state: 16 goldens blessed 9aafb377 on #55; [!] owner to OK the 9 sibling crops (sent) before merge
- [ ] Fable blind user test 2 (owner named Fable) after every audit-3 and blind-1 finding is merged; assign and fix all findings
- [ ] Fable blind user test 3 after blind-2 findings are merged; assign and fix all findings
- [ ] [!] owner: the Linux (fmt, clippy, doc, deny) job dies with 'runner received a shutdown signal' and no log on ~1 in 4 runs (#51 #52 #56 #61 #62); likely clippy OOM on ubuntu-latest. Suggested CI change: CARGO_BUILD_JOBS=2 for that job. Hub reruns failed jobs meanwhile. (lint-job runner deaths)
- [ ] Release prep (screenshots, README, guide, changelog) after features + audit fixes land
- [ ] Store submission [!] owner
