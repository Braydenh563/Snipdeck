# Snipdeck reconcile (origin/claude/compassionate-pascal-pod8ux, 3433 commits; 106 merged PRs through #115)
Sources read from the branch copies where newer (now.md, HANDOVER). work-order.md read from the checkout (the branch copy is stale).
Not verified at runtime anywhere: code/log/test evidence only. Windows-only items are unverified until the owner runs them.

## OPEN (not in code, not in an open PR)
| item | source | status | evidence | suggested worker |
|---|---|---|---|---|
| CI lint job dies ~1 in 4 runs (runner shutdown, likely clippy OOM): add CARGO_BUILD_JOBS=2 | work-order:22 | OPEN | `git grep CARGO_BUILD_JOBS origin/..:.github` is empty; ci.yml job "Linux (fmt, clippy, doc, deny)" has no env | Sonnet, one-line workflow edit; owner OK (workflow change) |
| Popups/dropdowns extending past the Panel/window edge (native top-level popup window) | now.md Inbox 11-23 x4, 11-24 | PARTIAL: #37 floats lists over the page (no layout push; dropdown.slint:25 flips, "never past the window's edge") but they are still clipped to the window (DESIGN.md:225 Slint 1.18.1 limit) | Owner accepts the limit as fallback; Opus spike to find a workaround first (separate popup window) | Opus spike |
| Promo video | work-order (release prep), now.md 11-25 | OPEN: only draft (#43 storyboard, stills 9b87b523) | no final video | Sonnet + owner (Store upload) |
| Release prep refresh (screenshots, README, guide, changelog via scripts/readme_shots.py) | work-order:23, now.md 12-05 | OPEN: #93 was the first pass; features since (palettes, styles editor, find bar, detail toggle) need re-shot | after #112/#116 merge | Sonnet |
| Fable round: deep audits + deep dives, blind tests, Sonnet fixes, Fable whole-app polish | now.md 12-05 x4 | OPEN (queued last; must verify model claude-fable-5-2 via get_session; push notice to owner on refusal/fallback) | no audit4 / blind4 files in .claude/audit | hub |
| Blind-3 Mediums/Lows not done: M19 Trash restore message, 3rd pinned "+1 more", "Def..." board name cut, Trash unlabelled Restore, quick-box 24px button shift | .claude/remaining/blind3-panel.md "Final state" | OPEN | listed "Open, not started" (branch claude/blind3-mediums); #115 etc. do not mention them | Sonnet (blind3-mediums worker) |
| Blind-3 M1 tag chip on card, M7 template editor pane jump per placeholder, M4 symbol "sum"/"less" ranking at All, M12 Manage boards/lists 420x1175, M15 menus cut at 225% text | .claude/audit/blind3.md:151-165 | UNVERIFIED (no merged PR names them; M12/M15 may be fixed by #103/#102) | grep of log finds only blind-1/2 numbers | Sonnet sweep: re-measure each |
| Blind-3 Lows (22) | blind3.md:172+ | UNVERIFIED; only L4 fixed, #101 (code font), #104, #95 touch some | no per-Low status table | Sonnet sweep with the Fable round |
| Blind-3 H5 reader focus stays on container | HANDOVER 12-02 | OPEN, upstream limit (Slint 1.18.1) | #95 only "partly" | Owner accepts as fallback; same Opus spike looks for a workaround |
| Rope viewer for text 16 KB-5 MB, image editor (crop/rotate/resize/redact), decode JPEG/WebP/GIF/BMP to PNG, Replace on Image/File | HANDOVER "Not built yet" | OPEN by decision (cut from 1.0; SPEC 5.4) | | OWNER: confirm post-1.0 |
| Tags `+`/Lists gear pair, Pin all/Unpin all chevron menu for mixed selection | now.md 11-23, 11-24 | PARTIAL: bulk Pin/Unpin follows selection (main_window.slint:399,3389; main_binding.rs:2047); no "Pin all / Unpin all" mixed menu found | git grep "Pin all" is empty | Sonnet, small; or OBSOLETE if owner is fine |
| Tab strip "gap under side arrows" (11-25), Recent selected row showing "=====" (11-25) | now.md 11-25 | UNVERIFIED (no log line names them; arrows work in #86 tab strip) | | Sonnet check with a test/measure |

## IN-FLIGHT (open PRs)
| item | source | PR |
|---|---|---|
| Styles multi-line rich editor, selection styling, find/replace | now.md 12-05 | #112 claude/styles-editor |
| Palettes gaps (rename/reorder/export/import checks, SPEC/HANDOVER lines) | .claude/remaining/palettes.md | #116 claude/palettes-gaps (#113 + #114 merged; swatch strip f2127bff/81ac9881 on branch) |
| Scroll-gutter audit of every OverlayScrollbar user (picker, dialog, text_field, item-viewer, chooser, palette, list_manager, board_manager, panel, main, tag list) into tests/scroll_gutter.rs | now.md UI item 13 | pending on claude/blind3-mediums; #109 did the first pass |
| M11 menu roles workaround (palette container list role + label "Command palette" + test) | now.md 12-05 | queued to Panel worker; Slint has no menu role (leftovers-5 blocked) |

## OWNER (needs the owner)
| item | source | status | note |
|---|---|---|---|
| Windows checks: Notepad paste (M2), tray icon missing, Windows 11 DWM dock-strip outline, symbols scroll frame time/blank glyphs, drag flicker, Hello, WACK | now.md 11-25 x3, 11-23, HANDOVER | code DONE, unverified: Notepad pipeline.rs:21 (access-key mode handling), dwm_look.rs round_corners only for open Panel, symbols afe7ea01 + "Snipdeck Symbols" font stand-ins 4441482f | owner runs Test Snipdeck on Windows.bat / tools/windows-test |
| Store submission, Entra app Manager role (Partner Center "Entra applications" tab not found), STORE_* secrets, auto-submit workflow | now.md 11-16 x5, work-order:24 | OWNER | name reserved 9N358S63JBHH; parked until first manual publish |
| Merge PR #5 into main, tag, Release workflow | HANDOVER | OWNER (never unasked) | |
| Multiple Panel instances ("one panel per list") | now.md 12-05 | OBSOLETE for 1.0: hub answered keep cut (2026-11-12 decision, Decision line 99); owner "alr"; placed v1.1 | no code; keep in v1.1 list |
| "snippet" vs "item" wording | now.md 11-23/11-24 | DONE: "item" kept, "New note" -> "New item" (6ad28d7b) | owner left it to Claude |
| M3 number-field clamp (blind3) | blind3-panel | DONE #100 (clamp notice); M3 "past max restarts with new digit" was deferred as owner design | |
| Support/donation link, WACK, MSIX identity | now.md 11-14..16 | owner steps done/ongoing | |
| Help>Tips art key caps vs chosen hotkeys | blind3-panel | DONE #101 | |

## DONE (owner asks, with evidence)
| item | source | evidence |
|---|---|---|
| Resizable + hideable detail pane | now.md 11-23, 12-05 item 6 | #103 + #109; main_detail_width setting (main_ctl.rs:388, panel_ctl.rs:74, main_binding.rs:1101); toggle kept at every width 9b0e221f |
| Backups: delete per row + count | now.md 11-23 | 945acbdb "Backups: a Delete button per row"; #47 backup delete; keep-count stepper pre-existing; 464e1e4c translations |
| Dropdowns not displacing the UI ("different layer") | now.md 11-23/24 | #37 (popups float, gap 4px, flips); remaining past-window limit is in OPEN |
| Drafts cap with DRAFT_TEXT_MAX_BYTES | now.md 11-21 | fc47cfd3 "draft cap follows the item text limit", fa5116ae test; editor_controller.rs:1304-1315; drafts.rs:186 |
| Symbols tab-switch freeze, slow scroll, blank cells/invisible stand-ins, kaomoji/characters groups | now.md 11-23, 11-24 | afe7ea01, #49, #63, #72, #77, #103; 4441482f (stand-ins) |
| Top-dock/side-dock collapsed outline | now.md 11-23 x2 | dwm_look.rs:11 (round only for open Panel); #48 collapsed strip look/colour; cbe1500d records opaque corners as known limit; Windows unverified |
| Recents auto-scroll to top for new entries | now.md 11-23 | 6ad28d7b; 1e7da867 cursor stays on its entry |
| Panel cursor row subtler | now.md 11-23 | b20e19eb, #84 |
| Boards: All boards/Default, icon+colour, Manage boards, delete confirm/Undo, Clear board, drag reorder, Alt+N, Move to board | now.md 11-23/24 | #36, #52, #68, #82, #87, #105 |
| All list + delete list "Also delete its items" | now.md 11-23 | .po msgid "Also delete its items"; Manage lists #68 |
| Settings long text behind "?" buttons; Jump-to dropdown popup | now.md 11-23 | #47, #89, #37 |
| Empty-state redesign | now.md 11-24 | #55 |
| Edit-dialog live preview (list/board/tag) | now.md 11-24 | 501dff57 (#52); editors_logic.rs:1601 |
| Filter section labels + count ("Filter (2)") + 4px gap | now.md 11-24 | main_window.slint:3956,3964, 2448 |
| Tab indent in Code/Template editor, Esc then Tab leaves | now.md 11-24 | editors.slint:936, 1535 |
| Template `{` placeholder suggestions + help examples | now.md 11-24 | editors.slint:931; item_editor.rs:870; #34 template-help |
| Bulk Pin label from selection | now.md 11-24 | main_window.slint:399, 3389 |
| Double-click edge resets size | now.md 11-24 | edge_reset.rs; controller/panel.rs:797-809 |
| Click modes (single-click copy toggles) | now.md 11-24 | settings.rs:466-472 |
| Panel "floats again" toast at start-up | now.md 11-24 | #32 (start-up dock toast); toast.rs:528 |
| Quick-add toasts cover Add; blank Panel after Open in Colours; right-sidebar toggle | now.md 12-05 | #115, #111, #109 |
| Palettes (save multiple colours as lists) | now.md 12-05 | #113, #114 (+#116 in flight) |
| Styles editor multi-line | now.md 12-05 | in flight #112 |
| Fancy-text converter, accented/Cyrillic, chess/cards/dice/zodiac/Braille/music, kaomoji ~1000, maths, runes | now.md 11-23 | #39, #90, #91, symbols extras |
| Settings scroll lag, trackpad scroll, scroll glitches | now.md 11-15, 11-24 | ui-polish-2, #57, perf PRs; Windows frame time unverified |
| work-order [ ] items: merge workers (all listed merged), blind1/2/3 fixes (#53-#107), empty-state (#55), audit3 data (#58,#64,#70,#81), rail one gear (#75), Fable blind 2 (#76) and 3 (#92) | work-order:11-23 | PR list |
| Audit final3/final2 (4 High, 27 Med): data/bindings/platform/ux | final3.md | #58-#84 batches; remaining items listed as "deferred by decision (SPEC.md:278-290)" |
| Visual / v1 T1-T13, Windows 2026-10-21 | now.md v1 T-items | archived in earlier PRs; Windows unverified |

## Deferred to the Fable blind-test round (2026-12-06, hub)
Need a repro or design call; the Fable blind tests re-check them on the current build: Trash visible "Restore" label; Trash detail "Select an item…" vs footer "1 selected"; "Def…" board name cut; third pin "+1 more"; quick-box 24px shift; M19 Trash restore message.
