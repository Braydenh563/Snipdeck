# leftovers-5
## Done
- M2/L13: already fixed on base (controller test more_options_keeps_the_kind..., panel_logic test).
- M16 (New list Escape): already fixed on base (closed => name-field.focus(), editors_logic test).
## In progress
- M6: controller test saving_an_edit_keeps_the_selection_on_the_edited_row added.
- M13: Manage lists window is now released on close (was only hidden), like Manage boards.
## Blocked
- M11 roles: Slint 1.18.1 AccessibleRole has no menu/menu-item (documented in menu.slint). Focus parts (submenu first item, Left/Right, Escape to opener) need AT-SPI; not reproducible here.
- L10 Fill dialog (180,2): Fill opens at caret, else Picker anchor, else mouse by design (placement::place_popup); (180,2) is the Linux test mouse; Windows-only check.
