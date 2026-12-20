# w3-symbols-colours, PR (a): Styles reset + formatting options (playtest #14/#15)

## Done
- `snipdeck_symbols::formatted_plain` + tests; `use_formatted_text` writes it as the plain flavour.
- `StylesEditor::{reset, can_reset, has_selection}` + test; Reset button wired (panel, binding).
- `StyleSample` draws bold / italic / underline / strike on rows 14-18 and in the preview bar.

- Full snipdeck-ui suite green; goldens symbols-styles-320-light/dark blessed (diff = the Reset button in the tool row only, y 160-183); i18n done.

## Next
- app tests, CODEMAP, gate, review, PR.

## Blocked
- none
