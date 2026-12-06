# Audit 4: panel
Snapshot c7e8365d. Method: read from source (snapshot + `git diff 9168f077 c7e8365d`); no cargo, nothing run. Windows behaviour unverified. PRELIMINARY: being updated.
## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M11 / panel 1 | Palette does not keep Tab inside | fixed | `crates/snipdeck-ui/ui/components/command-palette.slint:205-210` accepts Tab and Backtab |
| M12 / panel 2 | Alt+1-9 on AZERTY | fixed (unverified on Windows) | Shift no longer excluded: `ui/panel.slint:1519-1530`, `ui/picker.slint:483-487` |
| panel 3 | Undo of expansion over 512 chars | fixed | `usecase.rs:321-325` (no count over `MAX_BACKSPACES`) |
| panel 4 | Undo counts code points | fixed | `usecase.rs:322-324` grapheme count must equal char count |
| panel 5 | Second use blocks UI up to 2 s | fixed | `use_ctl.rs:851-866` `begin_use` waits 200 ms (`controller.rs:111`), then "Still pasting" toast |
| panel 6 | Keyboard Move/Size ignores pointer drag | fixed | `controller/panel.rs:790-791`, `dock_ctl.rs:773-774` clear `frame_keys` |
| panel 7 | Delete on a tab/header button trashes item | fixed | `ui/panel.slint:1680` needs `search-focused` |
| panel 8 | Rust frame limits ignore text-scale floor | fixed | `frame.rs:185-212` `panel_min_w`; fed at `binding.rs:775` |
| panel 9 | "Hold Space to reveal" with a query | fixed | `ui/panel.slint:2583`, `ui/picker.slint:671` hint changes with a query |
| panel 10 | Collapsed dock tab 6 px | open (low) | `frame.rs:16` `HANDLE_THICKNESS = 6` |
| panel 11 | Palette status joins with ": " in code | open (info) | `command-palette.slint:157` |
