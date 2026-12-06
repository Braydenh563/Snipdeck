# blind4-lows (Sonnet worker, branch claude/blind4-lows)
## Done
- L6 Esc on Welcome steps 2+ does nothing (step 1 still skips); test blind4_lows
- L8 Trash rows keep the item's kind (TrashEntry.kind); test in main_window.rs + store tests
- L15 Theme radios disabled in high contrast; test blind4_lows
- L12 fades at the Symbols kind row's cut-off edges (unmeasured visually)
## Next
- L11 (Jump to a section focus), L1, L10, L16
## Not doable / notes
- L5: glossary.json (key-ctrl, key-shift) decides keycaps stay English; translating would contradict it
- L3: by design, item_menu.rs lists every Panel-only/Main-only row with its reason (UX-19)
- L2: Panel v2 spec 2.4 fixes two chips + "+N more"; owner design call, unchanged
- L14: Main toolbar has "Show Panel (hotkey)" from 524 px of room (main_window_logic.rs:2255); not reproduced
