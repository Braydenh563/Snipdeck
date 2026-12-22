# Drags (blind A retest: R8, Escape, below the last card, Panel message)

Branch `claude/roam-a-drag`, based on group 3 at 683b6290. Paused on 2026-12-22 for the weekly limit. No PR yet.

## Done (written and pushed; the window tests have NOT run yet)

- R8: the drop line follows the list while it scrolls (edge or wheel): `list-seen`/`grid-seen` in `main_window.slint` and
  `panel.slint` ask the host (`crates/snipdeck-app/src/row_drag.rs`) to report the resting pointer again.
- Escape ends a drag in Main and the Panel; nothing moves, the Panel stays open.
- A drop below the last card lands at the end (`end-drop`, `grid-end-drop`), not when the last row is a group header.
- The Panel message is hidden while an item is dragged over the list; a drag that starts on it goes to the row below.
- Independent review of 0b3454de done. Its two high findings are fixed after it: a list the pointer has left stays at rest
  (`drag-elsewhere`, `dragged-here`), and a drag whose row scrolled out of the list ends too (the ancestor TouchArea's
  hover comes back). Finding 4 (fast pull from the message onto a tab) is fixed with `drag-on`.
- `main_window_logic` before the review fixes: 152 of 155 pass; the three that fail were red on #263 as well.

## Next

1. `cargo test --locked -p snipdeck-app --test panel_window --test main_window`; never compiled since the last test
   names changed. `touch` the sources first when the target dir is shared between worktrees.
2. `cargo test --locked -p snipdeck-ui --test main_window_logic --test panel_logic`, clippy 1.100.
3. A second look at the review fixes by someone else (the window now sits in `window-area`, a TouchArea, in Main).
4. Merge the group 3 branch (only `docs/CODEMAP.md` conflicts at 56480fea), then open the PR.
5. Playtest on Windows: drag a card to the lower edge and let it scroll, the line shows where it lands; Escape in the
   middle; a drop in the empty space below the last card; the same in the Panel with a message showing.

## Left alone

- A group's header dragged below its own last card shows a line but does not move (the group rules are UL's).
- Escape and a release within the same instant: the release may still drop.
