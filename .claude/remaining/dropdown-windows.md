# dropdown-windows (branch claude/dropdown-windows, base claude/spike-dropdown + claude/compassionate-pascal-pod8ux)

Owner decision: separate top-level dropdown window for ALL 22 SelectFields, Windows only. Menus unchanged.

## Done
- Merged base. Slint: may-detach removed (every SelectField detaches when the host sets DropdownBridge.detached); DropdownWindow scrolls (Flickable, go/start-at).
- Rust: look copy (dark/HC/accent/text scale/CJK font), parent watch (poll 100ms: hide/move; winit observer via repaint::observe: moved/resized/wheel/focus, press outside trigger), restore before hide, Panel retakes keyboard when search held, all 7 host windows wired (Panel bind_on_windows, six regular windows serve_regular).
- Tests written first in crates/snipdeck-app/tests/dropdown_window.rs.

## Next
- CI compile fixes (local build OOMs: rely on GitHub CI).
- tools/windows-test/README.md checks; Known limits (menus clip, H5); CODEMAP + .pot; PR + Opus review; message hub when CI 5/5.

## Blocked
- Nothing. Windows behaviour unverified (owner must run tools/windows-test).

## Review round 1 (Opus)
- Fixed: restore only on close from inside the list; HidePanel dismiss no longer activates the Panel; same-click reopen guard (`just_closed`, 400 ms).
- Left (nits): Tab does not move to the next field on Windows; answers in one turn can drop the first; stale observer entry (Weak only).
