# dropdown-windows-2 (follow-up to #129)
Done: Tab / Shift+Tab in the detached list close it and move the field's window on (`DetachedDropdown::on_tab`, default dispatches Tab to the parent); answers set in one turn reach the fields one to a turn (`Turn`, used in `open`).
Next: Opus review, PR `## Review`, CI 5/5, message hub.
Unverified: real Windows focus move after Tab (README 4b); that Slint runs a field's change handler between two timer turns (unit test covers only the delivery order).
