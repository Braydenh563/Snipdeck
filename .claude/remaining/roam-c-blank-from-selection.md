# claude/roam-c-blank-from-selection
- Done: selection becomes a placeholder (unit + window tests), Ctrl+Z undo, six locales, guide, CHANGELOG, app check.
- Next: independent review, full gate, PR (stays open for the owner).
- Blocked: nothing.

## When claude/roam-b merges into the base first (its "Ask each time")
- In `help-insert`: drop B's `root.has-backup = false` (a chip here can be undone), add `root.asked-from-kind = -1;`.
- One `undo-tool()` (B's, which also restores the kind); Ctrl+Z calls it.
- `Backup` is a 3-tuple here (selection added): B's `wire_ask` passes `&Backup` to `apply_tool`.
- Add a test: Ctrl+Z after "Ask each time" restores text and kind.

Base merged (2026-12-22, includes roam-b's keep-selection, #259). For #268 also: one `'z'` UNLISTED entry in
shortcut_coverage.rs, and the Ctrl+Z condition is `root.has-backup` (not `asked-from-kind >= 0 && has-backup`).
