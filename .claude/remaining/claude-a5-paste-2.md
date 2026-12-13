# claude-a5-paste-2 remaining

## Done (committed unless noted)
- perf 4: a use inside the restore window is queued (`UseResult::Queued`), not slept on.
- perf 7 / perf4-4: long-text steps counted in bytes (gate test), pattern count no longer scans every part first.
- blind5 M11 (uncommitted until the build is green): Ctrl+K "Add selected item to paste stack", "Paste previous item", "Restart paste stack", "End paste stack"; Main item menu row "Add to paste stack"; Clear/End/Esc say "Paste stack cleared" with Undo (marks and place restored); Clear hands the focus to the search field; Help > Shortcuts titles name the paste stack; the tip says what ends the stack.

## Next
- clippy (also +1.99.1 if present), doc, i18n check, gate.sh, codemap last, reviewer pass, PR into claude/compassionate-pascal-pod8ux, CI to green, tell the hub.

## Not done, with reasons (in the PR body)
- perf 4 on the Picker, trigger, symbol, recent and fill paths: they still drain the paste on the UI thread.
- perf 5 (fonts fallback): Windows only, measure first.
- bindings 4 (Explorer menu result): Explorer worker.
- "Set a Paste next shortcut…" Tab stop, paste next while a stack template form is open, platform-6 `restore_forced` retry, hotkey retry/backup-poll timers, M19/M20, rest of M22 Help toast, recent-b 2-5, recent-c 2, 4, 6-8.
