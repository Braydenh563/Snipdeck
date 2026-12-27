# Spike: dropdowns past the window edge, and blind-3 H5 (Slint 1.18.1)

Branch `claude/spike-dropdown` (from `claude/compassionate-pascal-pod8ux`). Time box 2 h.

## Verdicts

### Goal 1a. Slint 1.18.1 `PopupWindow` on its own: NOT SOUND for "past the edge"
Read from the 1.18.1 sources:
- The generated code asks the window adapter for a child window per popup
  (`i-slint-compiler-1.18.1/generator/rust.rs` ~4613, `window.create_child_window_adapter(kind)`).
- `WindowAdapterInternal::create_child_window_adapter` defaults to `None` (`i-slint-core-1.18.1/window.rs` 249) and the
  winit backend does not override it (no match in `i-slint-backend-winit-1.18.1`; its own comment at
  `winitwindowadapter.rs` 1215: "We don't render popups as separate windows yet").
- With no child adapter, `show_popup` makes a `PopupWindowLocation::ChildWindow` clamped to the parent's size
  (`window.rs` ~2127-2147). So every `PopupWindow` is drawn inside, and clipped to, its window.
- `PopupWindow` options (`close-policy`, x/y, size) only move it within that window. They are enough for the
  "pushes UI aside / grows the scroll" complaint (already fixed: `SelectField` is a `PopupWindow`, placed by the
  `Dropdown` global with flip-up), not for "past the Panel edge".
- Overriding `create_child_window_adapter` ourselves needs `i_slint_core::InternalToken` and a custom platform that
  wraps the winit adapter: internal, unstable API. Not sound.

### Goal 1b. A separate borderless top-level Slint window per list: SOUND (prototype works headless; Windows unverified)
The app already does this for the Picker, the fill form, the toast and the suggestion hint (`popup_window::Shell`,
`placement::PopupHost`: non-activating tool window, never a paste Target, `activate` = `SetForegroundWindow` with
the Target captured). The prototype reuses it:
- `ui/components/dropdown.slint`: per-window global `DropdownBridge` (token, open/close callbacks, answer properties).
- `ui/components/form.slint` `SelectField`: new `may-detach`; when the window's host set `DropdownBridge.detached`,
  opening calls the host with the trigger's window rect instead of `popup.show()`; the answer (token, index or -1)
  closes it and calls `chosen`. Without a host nothing changes (goldens, Linux dev build, tests).
- `ui/dropdown_window.slint` `DropdownWindow`: same rows/keys as the in-window list (Up/Down/Home/End, Enter/Space,
  Esc/Tab close), `accessible-delegate-focus` on the highlight.
- `snipdeck-app/src/dropdown_window.rs`: `DetachedDropdown` (bind/open/close/dismiss), pure `trigger_screen_rect`
  (client origin + logical rect x scale) and `place_dropdown` (below, flip above when more room, cut to the
  monitor's work area, x kept on the monitor). Dismiss on Esc, Tab, a choice, the field's own close, and
  `Focused(false)` of the list window (a click outside) via its winit hook (which also runs `repaint::follow`).
  On close, `Restore::Target` (Panel: `host.release()`) or `Restore::Parent` (Settings/Main: re-activate parent).
- Wired to ONE dropdown: the Panel Colours "Scheme" list (owner complaint 2026-11-23), `cfg!(windows)` only.
- Tests `crates/snipdeck-app/tests/dropdown_window.rs`: placement (below, flip, monitor edge, cut, negative
  monitor coords), bridge round trip (open shows a placed window, Down+Enter answers index 2, Esc answers -1,
  a second open answers the first field, the field's own close), and the Panel restore (`release`).

Not production quality, so no PR. Gaps before it is:
1. Look: the list window does not get `dark`, high contrast, accent or text scale (`set_look_globals`) yet.
2. Parent moves, hides (Panel auto-hide, dock tuck) or scrolls while the list is open: nothing closes the list.
   Needs `dismiss()` from the Panel hide path and from the parent's winit hook (Moved/Resized/Focused) — the parent
   already has one hook (`repaint::watch`/main_binding), so it must be called from inside that hook.
3. Activation refused (foreground lock): the list shows but the keyboard stays in the field; only Esc in the field
   (added) and a click on the trigger close it; a click elsewhere in the parent does not.
4. Mouse wheel / lists taller than the room: clips like today, no scrolling.
5. Restore when the Panel search box held text entry: `release()` hands the keyboard to the Target, not back to
   the search box.

## Risks (all need the owner on Windows)
- Focus/activation: the list must take the foreground to get keys; from the non-activating Panel that steals focus
  from the Target (same as the Picker, which works), and closing must give it back (`release`) without the Target
  losing its caret/selection. `SetForegroundWindow` can be refused (foreground lock) — retry exists in `Shell`.
  Hiding the active list lets Windows pick the next window to activate: must be the Target (Panel) or the parent
  (Settings), never a random window. `Focused(false)` firing before the first `Focused(true)` must not close it.
- DPI / multi-monitor: the trigger rect uses the parent's scale and winit `inner_position` (framed Settings window:
  client vs outer origin). The list is sized with the scale of the monitor under the trigger's top-left; a trigger
  straddling two monitors of different DPI, or winit re-scaling the new window on WM_DPICHANGED after
  `set_position`, can size it wrong by one frame. Negative coordinates (monitor left/above primary) are handled in
  the math (tested), not seen live.
- Accessibility: the list is a separate top-level window; Narrator should announce the window and follow
  `accessible-delegate-focus` there, but the combobox's `expanded` state lives in the other window's tree, so the
  reader may not tie list to combobox (no `controls` relation in Slint 1.18.1). Closed windows linger in the
  reader's list (blind-2 M16): `Shell::release` exists for that and should be used on close.
- Golden screenshots: the detached path is off without a host, so existing goldens keep the in-window list. A
  golden of the detached list needs its own window render (the Picker/toast goldens show how); a golden of
  "list past the Panel edge" cannot be made headless (two windows, one screen) — Windows check only.

## Plan (if the owner wants it)
1. Close the 5 gaps above; switch `may-detach` to default-on for every `SelectField` (22 uses: settings 10,
   editors 6, colours 2, board/list manager, gallery) and bind `DetachedDropdown` in Panel (`Restore::Target`),
   Settings, Main and editors (`Restore::Parent`). Files: `form.slint`, `dropdown.slint`, `dropdown_window.slint`,
   `dropdown_window.rs`, `binding.rs`, `settings_binding.rs`, `main_binding.rs`, `editor_binding.rs`.
2. Menus (Panel More/New/list switcher, Main Sort/Filter/Tag) are separate overlay components, not `SelectField`:
   same bridge pattern with a menu window; a second step, larger (submenus, icons, shortcuts).
3. Effort: step 1 about 1 day (Sonnet high) plus a review; step 2 about 2 days.
4. Owner checks on Windows: open the Panel Colours Scheme list near the Panel's bottom edge (it should pass the
   edge), keys, Esc, click outside, click another app, the Target keeps its caret after a pick, 100/150/200 %,
   second monitor left of primary, Narrator reads the options.

## Goal 2. Blind-3 H5 (reader focus on the current row): workaround PLAUSIBLE, unproven
Why it is blocked today (`.claude/remaining/a11y.md` 83-95): `accessible-delegate-focus = i` focuses the i-th
accessible descendant among *instantiated* rows of a virtualised `ListView`; the first instantiated row's model
index is not readable in .slint, so i cannot be computed.
A way around it within 1.18.1: `accessible_descendents` (`i-slint-core-1.18.1/accessibility.rs` 84-124) walks only
items that exist, and an `if` element exists only while its condition holds. So: rows get `accessible-role: none`
and no accessible inner controls; each row holds `if i == current: Rectangle { accessible-role: list-item;
accessible-label: ...; accessible-item-index: i; accessible-item-count: n }`. The list then has exactly one
accessible descendant, the current row, and `accessible-delegate-focus: 0` lands on it whatever the virtualisation
offset. The a11y note's "is_accessible is fixed at compile time" holds per item, but the conditional item itself
comes and goes.
Costs and open points: the reader can no longer browse the other rows (only the current one exists for it; index
"3 of 40" still announced); any accessible control inside a row (hover buttons) must leave the tree or it shifts
index 0; a current row scrolled out of view has no node (reader falls back to the list); the earlier stand-in
attempt (e3255264) failed because rows stayed accessible too (double reading) — this variant removes that. Tree-walking
tests in `panel_logic`/`main_window_logic` need updating. Not prototyped in this box. Next step: a one-list spike
with a test asserting the list's only accessible descendant is the current row, then Narrator on Windows.

## Build status (not verified locally)
This container could not compile `snipdeck-ui`: rustc was SIGKILLed at ~13 GB RSS with `CARGO_BUILD_JOBS=1` (15 GB
box, nothing else running), twice. Not checked whether the base branch hits the same wall here. The prototype is
therefore unbuilt and untested locally; CI was dispatched on this branch (`workflow_dispatch` of ci.yml) to
compile and run `tests/dropdown_window.rs`. Expect small compile fixes (Slint `let` in a `changed` handler, the
`for<'a> Global` bound in `DetachedDropdown::bind`, `inner_position` on the winit window).
