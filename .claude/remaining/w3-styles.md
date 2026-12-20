# w3-symbols-colours, PR (a): Styles reset + formatting options (playtest #14/#15)

## Done
- `snipdeck_symbols::formatted_plain` + tests; `use_formatted_text` writes it as the plain flavour.
- `StylesEditor::{reset, can_reset, has_selection}` + test; Reset button wired (panel, binding).
- `StyleSample` draws bold / italic / underline / strike on rows 14-18 and in the preview bar.

## Next
- UI tests green (formatted samples, Reset), bless styles goldens, i18n (2 new msgids, 1 changed), CODEMAP, gate, review, PR.

## Blocked
- none
