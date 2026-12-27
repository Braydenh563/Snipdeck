done: P8 rows 23 33 34 35 38 39 45 46 66 67 68 69 71 72 83, pushed; CHANGELOG; scripts/checks.sh ok
now: PR #272 open; full gate and all 8 CI checks green on 14adf3a
next: none here; the hub combines the branches (no more base merges from this worker)
blocked: #272 conflicts with the base, left to the hub
for the PR/hub: .slint changes in template_fill, form_texts, import_texts, settings (privacy text); pinned tests changed on purpose (two Espanso expander tests, folder import warnings, number parse units); not done: merged-board colour/icon (row 67)
playtest (Windows): number format under regional overrides; paste a copied Excel range into Outlook/Gmail web and Excel; Settings > Privacy text fits

## Review (opus, on 701e2e6)
Findings 1-6 fixed: Enter wiring shared (snipdeck-ui fill_form), groups made in one pass, mistyped
thousands groups refused, Beeftext case/matching, duplicate notes, German wording.
Second review: no high/medium; interleaved groups fixed (14adf3a); French "1000.000" = 1000 kept (SPEC 5.4a).
Tell hub: `{number:Rate|1.125}` in a shared template reads by each user's number format (owner to confirm);
store gained `GroupRepo::import_groups`.
