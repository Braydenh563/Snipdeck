# Audit 4: ux
Snapshot c7e8365d. Draft in progress (earlier findings re-checked; fresh pass under way).

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M14 (ux 1) | HC: a control in its "on" state loses icon or label | fixed (one hover remainder, new finding 1) | `components/icon-button.slint:70,99,110` accent + text-on-accent; `main_window.slint:165,170` on-selected tokens; `editors.slint:383`; `symbols.slint:722,736`; `components/group-header.slint:89,110,152`; `components/button.slint:68` |
| M15 (ux 2) | Command palette current row has no mark in HC | fixed | `components/command-palette.slint:37-38` 2 px focus-ring border in HC |
| M16 (ux 3) | HC: Panel open tab underline in an app-theme hue | fixed | `components/tab.slint:123` underline is `text-primary` in HC; `:25` shown-accent |
| ux 4 | HC: chosen list/board icon vanishes on hover | fixed | `editors.slint:2142` selected before hover |
| ux 6 | three HC pairs outside the system pairs | fixed | `theme.slint:154,156,161`; `tests/hc_contrast.rs:51-68` |
| ux 7 | Picker empty state "Open Snipdeck" | fixed | `picker.slint:731` "Open Panel" |
| ux 8 | Names table leftovers | fixed | `toast_texts.slint:594`, `settings.slint:1108`, `command_texts.slint:67`, `main_window.slint:2467`, `tip_texts.slint:16,20` |
| ux 9 | "item" vs "snippet" | fixed | DESIGN.md Names row 1; `onboarding.slint` has no "snippet" string left |
