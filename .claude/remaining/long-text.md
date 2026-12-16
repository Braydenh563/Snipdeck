# long-text worker (branch claude/long-text-tools, PR into claude/compassionate-pascal-pod8ux)
## Done
- core: faster find_all, line_numbers_from; app: long_text.rs (count cache, step, whole-text tools, first_line) + wiring in editor_binding.rs; editors.slint (tools shown for long text, Previous/Next match, host-held Undo, first-line); 6 locales; SPEC/HANDOVER text.
## Next
- run targeted tests, fix; report timings; golden item-editor-text-tools-light moves (Next/Previous row): crops to .claude/audit/long-text/, do NOT bless; push, PR, message hub.
## Blocked
- none
