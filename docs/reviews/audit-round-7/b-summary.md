# Audit round 7, suite B: summary

Snapshot `2375fcc1`. Critical 0, high 0, medium 5, low 6. Every medium was re-checked by the coordinator
with a failing test run on Linux. Nothing was run on Windows.

| Severity | Id | Problem | file:line | Proof | Effort |
|---|---|---|---|---|---|
| medium | D4 | A New item editor opened with text keeps no draft: closing its window loses all typing, unasked | `crates/snipdeck-app/src/controller/editor_ctl/open.rs:170` | run | S |
| medium | D3 | The editor draft lacks the trigger, its options and "Always paste as plain text" | `crates/snipdeck-app/src/drafts.rs:60`, `controller/editor_ctl.rs:238` | run | S |
| medium | F2 | "Move group to list…" fails for a three-level group | `crates/snipdeck-app/src/controller/main_ctl/items.rs:587` | run | S |
| medium | F1 | Several marked items dragged or Alt-moved onto a group header: only one moves as asked | `crates/snipdeck-app/src/controller/group_ctl.rs:873`, `:1089` | run | S |
| medium | I1 | Clear filter or Clear selection by keyboard leaves focus nowhere; shortcuts are dead until Tab | `crates/snipdeck-ui/ui/main_window.slint:2586`, `:3610` | run | S |
| low | F3 | A template ending in `{key:tab}` or `{key:enter}` can replace the clipboard with empty text | `crates/snipdeck-app/src/usecase.rs:482` | run | S |
| low | P1 | A second copy of a sensitive Files item loses its files at the first copy's deadline | `crates/snipdeck-app/src/controller/use_ctl.rs:1742`, `:1889` | run | S |
| low | D1 | A trashed case-option trigger is not freed for another casing; after Restore a save fails. Fixed: `8e4384a1` | `crates/snipdeck-store/src/triggers.rs` (`TriggerBook::read`) | run | S |
| low | P2 | Two later file pastes delete the folder of a file copy still on the clipboard | `crates/snipdeck-platform/src/windows/clipboard.rs:747` | read, needs Windows | S |
| low | D2 | A blocked master password change advises clearing Recent, which cannot help. Cured on `claude/p1-backup-keys` | `crates/snipdeck-ui/ui/master_password.slint:124` | read | S to M |
| low | I2 | The Ask each time bar takes focus from Kind when Kind returns to Template | `crates/snipdeck-ui/ui/editors.slint:1558` | read | S |

## Coverage gaps

- Interface: Main sidebar, Recent view, detail overlay and drag; Panel header, tabs, rows, Recent and dock;
  other Settings sections, PasteRuleList and import preview; colour, chip, symbol, tooltip and dropdown parts;
  225 % text, CJK, right to left and high-contrast pixels not checked.
- Flows: unchanged lines of `dock_ctl`, `views`, `history`, `trigger_ctl`, `item_editor`, `usecase`,
  `fill_binding`, `settings`; parts of `history_ctl`, `group_ctl`, `colour_ctl`, `archive_ctl`.
- Data: `history.rs` beyond record, undo, redo and trim; migration tests, V1 to V8 schemas, importer tests.
- Platform: `app_names`, `associations`, `payload`, `native_crash`, `paint_record`, `clipboard_history`,
  `system_look`, `strip_region`, `edge_reset`; several app diffs only skimmed.
- `history.rs` as rewritten on `claude/ul-undo-lock` was not reviewed. `claude/p10-clipboard-edges` and
  `claude/editor-edges` were not on the remote.
- No Windows or Narrator run.

## Proving tests

One patch per finding in `patches/` (none for D2 or P2). `b-interface-I1-I2.patch` is a probe that never
compiled; use `b-interface-I1.patch` for I1. Building `snipdeck-ui` needs about 14 GB of memory for the
compiler: swap was added to the container to run these.
