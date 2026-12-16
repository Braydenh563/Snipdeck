# leftovers (branch claude/leftovers, base claude/compassionate-pascal-pod8ux)

## Done / verified already in code
- 1 start-up floating toast: fixed in 02e162c (`dock_ctl.rs:778` drag starts docked only when the window lies at the stored edge); test `controller/tests/dock.rs:1773`.
- 2 audit3-data: bindings 3, 6, 7, 8, 10, 11, data 7, 8, 11, library 4 are done on base (see audit3-data.md: data-4 / rest / worker-2 sections).
- 3 final2 #1 (strip loops over `groups`, panel/symbols.slint:76), #2, #3 (HC half + Cards accent border), #5 cursor, #6-#9 done on base.
- 4a delete-board Undo toast: test `main_controller.rs:1473`. 4b Recent pins to top when read from the top (`panel.slint:2711`).

## Done here
- 4c Settings: long section paragraphs (Programs, Backups, Never-keep-copies) moved behind a "?" (`FormSection.help`, form.slint). Goldens: see below.

## Not done / blocked
- final2 #5 scroll half: a Recent list scrolled down does not keep its place when a copy arrives (needs measuring in a running app).
- final2 #4 (Recent/Picker cursor look): design call, owner.
- recent 13 (release wait on a timer): Windows-only to verify.
- Windows/owner: extras 12, platform 4-7; bindings 8 translations done on base.
