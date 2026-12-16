# Blind-3 Lows: status on `claude/blind3-verify` (2026-12-05)

"Checked" = read in code or a test here. Nothing below was run on Windows. "Open" = not fixed or not looked at;
none of these were re-measured in a running app.

| # | Low | Status | Evidence |
|---|-----|--------|----------|
| 1 | Board name cut in Panel header ("Def…") | Open | dae2fd5f made the name fit more; not re-measured |
| 2 | Help > Tips shows Ctrl+Alt+V, not the chosen key | Fixed already | tip_texts.slint:19 now says "your Panel shortcut"; no literal chord in the tips |
| 3 | Paste toast shows raw template text for an untitled template | Fixed already | toast.rs:740 test "an untitled template never shows its raw placeholders"; toast_texts.slint:548 general wording |
| 4 | Trash "Select an item" vs "1 selected"; unlabelled Restore icon | Open (partly checked) | Restore has a tooltip and a text button (main_window.slint:2914, 3385, 3488); the "Select an item" vs "1 selected" wording is a state-timing effect, on-screen |
| 5 | Third pinned item hidden behind "+1 more" | Open | by design (cap), not checked |
| 6 | Welcome: focus on Next; question below the fold at 225 % | Open | blind2 H10 work covers the radio group only |
| 7 | Settings "Jump to a section" > Support focuses Typing | Open (code OK) | option 8 = FormSection index 8 (Support), Typing is 6; mapping is right, so any wrong focus is a on-screen scroll/focus effect: left for the Fable round |
| 8 | Quick box: code in proportional font; buttons shift 24 px | Open | not checked |
| 9 | New items land in different places | Open | new items landing in different places depends on the active view and selection; needs a rule written down first, not a code fix |
| 10 | Row tooltip drops first indent of code | Fixed | row_tip kept `.trim()` on the whole preview, which dropped the first line's indent (binding.rs); now only blank lines around it go; test a_row_tip_keeps_the_indent_of_the_first_line_of_code |
| 11 | Symbol toast covers the name and does not say which symbol | Open (design) | the symbol paste toast passes an empty `item` by design (toast_texts.slint:11); naming the symbol needs plumbing and a wording call, and "covers the name" is on-screen |
| 12 | Fill dialog tall after calendar closes; ISO dates only; invalid date blank in preview | Open | calendar height after close, ISO-only dates and the blank invalid-date preview are layout and locale design; left for the Fable round / a design |
| 13 | Fill dialog opens far from the Panel | Open | blind-2 L10, needs Windows |
| 14 | Toast wording "Item pinned" for three; "Restored 1 item" | Checked, fixed | `toast_texts.slint:284, 600` use plural forms |
| 15 | Command palette lacks "Empty Trash" | Checked, fixed | `commands.rs:913` |
| 16 | Command palette lacks "New tag" | Fixed | palette "New tag…" opens the Manage tags window on its New tag field (same as the sidebar +; the create flow already existed) |
| 17 | Search highlight marks stray single letters | Open (design) | fuzzy matching marks each character of a scattered subsequence (search.rs `find`, ~line 575); stray single letters are the intended fuzzy highlight. Changing it (e.g. only runs of 2+) is a design call, not a bug fix |
| 18 | Template help example `{date+1d}` stale | Checked, fixed | `template_help::examples()` renders with the engine; a test pins the result |
| 19 | Nested placeholder error gives no position | Fixed | multi-line templates now say "(line N)" (TemplateProblem::ParseAt, `form_texts.slint` template-unreadable-at, 6 locales); one-line templates unchanged; test a_problem_in_a_longer_template_names_its_line |
| 20 | "Already saved" text cut mid-word | Open | not checked |
| 21 | Panel and Main context menus differ | Open | by design in part, not checked |
| 22 | Delete 0.3 s after a click removed the previous card | Open | seen once in two tries; no repro |

Also checked in the main list: M4 fixed (tests), M12 fixed (`blind3_manage_size.rs`), M1 fixed (tag chip),
M7 not reproduced (`blind3_template_scroll.rs`), M15 covered by `ux_matrix` at 2.25x (focus loss on Windows unverified),
Recent "=====" row fixed (`a_row_title_is_the_first_visible_line_only`), tab-strip arrow gap not reproduced (`panel_tab_arrows_measure.rs`: the divider is unbroken under the arrows at 320 px with 12 lists).
