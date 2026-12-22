done: P8 rows 23 33 34 35 38 39 45 46 66 67 68 69 71 72 83, pushed; CHANGELOG; scripts/checks.sh ok
now: second `scripts/gate.sh --full` after fixing the first run's two errors (Slint binding loop in template_fill, clippy too_many_lines); independent reviewer running (diff origin/claude/p3-importers...HEAD)
next: fix findings; cargo +1.100.0 check; CODEMAP; PR (only once #255 is merged; base claude/compassionate-pascal-pod8ux), subscribe, report to @parent
blocked: PR waits for #255
for the PR/hub: .slint changes in template_fill, form_texts, import_texts, settings (privacy text); pinned tests changed on purpose (two Espanso expander tests, folder import warnings, number parse units); not done: merged-board colour/icon (row 67)
playtest (Windows): number format under regional overrides; paste a copied Excel range into Outlook/Gmail web and Excel; Settings > Privacy text fits

## Review (opus, on 701e2e6)
Findings 1-6 fixed: Enter wiring shared (snipdeck-ui fill_form), groups made in one pass, mistyped
thousands groups refused, Beeftext case/matching, duplicate notes, German wording.
Next: gate --full, PR once #255 merges.
Tell hub: `{number:Rate|1.125}` in a shared template reads by each user's number format (owner to confirm);
store gained `GroupRepo::import_groups`.
