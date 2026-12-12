# claude-a5-paste (audit-5: paste, clipboard, capture, paste stack)

## Done (uncommitted until first build is green)
- M6 stack prune (paste_next forget, prune_stack in refresh_panel, erase_library end_stack)
- M7/M8 grab_ctl.rs async PendingCapture, own_foreground guard, secrets Sensitive
- M9 OwnerLedger restored/excludes, snapshot.excluded, fake models restored markers
- M10 begin_use in undo_expansion, use_payload, recent_use, capture_clipboard, quick_capture_main
- M12 redraw only at chain end (binding.rs)

## Next
- build + fix; update capture tests with drain_paste; new tests
- M13 stack_next_clicked, M14 stack bar layout, M22, M27, lows (bindings5/perf5/recent5*)
- i18n if new strings; gate.sh; codemap last; PR with Review + Not verified

## Blocked
- none
