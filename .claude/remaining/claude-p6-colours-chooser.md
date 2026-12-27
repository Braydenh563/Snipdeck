# p6 colours chooser (PR #290)

- Done: chooser, tests, six locales, docs, screenshots, plan row.
- Next: reviewer and ux-auditor findings; report to hub with #263.
- Blocked: nothing.

## Stopped 2026-12-22 (hub: usage limit, push and end)
Not done, hub asks that concern #263:
- A held Delete still deletes row after row (Main, Panel, Trash). Wanted: one per key press, tested with KeyPressRepeated.
- claude/hub3-train-3 (56480fea) not merged into claude/p6-interface; its Settings goldens not remade there.
- High contrast: the chosen row in drop-down lists looks like the others (blind-round-7 H7); colour copy icons use the switched-off colour (L10).
Chooser (#290): the UX audit was stopped before reporting; CI after b1bad870 not seen.
