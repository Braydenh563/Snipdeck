# P9a: what a screen reader and the keyboard get in the Picker, choosers and grids

Branch `claude/roam-a-p9a-reader`, PR into `claude/compassionate-pascal-pod8ux` (needs P6 `e48eb780`, merged in here).

Done: audit round 6 rows 4, 20, 37, 50, 70; Copy of several rows from the item menu; Tab into a long text keeps its
caret; descriptions of the placeholder chips, the Insert button and the chip hint.

Not reproducible: "focus after a wheel scroll". A test shows that the wheel leaves the keyboard in the field.

Not verified: Narrator and NVDA, and row 37 with real Windows hotkeys (playtest steps sent to the hub).
## Blind round 7
- M15 done: the header had its expanded state all along (UIA ExpandCollapse on Windows; accesskit_atspi_common 0.19.1 does not pass it on, so AT-SPI cannot show it). What a keyboard user hears is the list's value, which was the group's title alone: it is now "group One, 2 items, folded" / "unfolded", Panel and Main window. Two tests, tree only; no screen reader run.
- L5 left, a Slint matter: a row that turns into a header in place has its button in the item tree at once (`the_main_list_says_whether_the_group_is_folded_and_has_a_new_group_at_once`). Read in i-slint-backend-winit 1.18.1, not measured over AT-SPI (no registry in this container): `register_item_tree` (winitwindowadapter.rs:2231) skips `reload_tree` while the adapter is borrowed, on the reasoning that the tree is being built then. `rebuild_tree_of_dirty_nodes` borrows it too, but reuses the cached children, so a component first created during that pass stays out until the next structure change (opening another list is one).
