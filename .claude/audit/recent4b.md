# Audit 4: recent changes, part 2
Snapshot c7e8365d. In progress (written early; updated as the audit goes).

## New findings

### recent-b 1. [low] Panel Tags menu: "New tag…" with several rows selected tags only the clicked row
- Where: `crates/snipdeck-app/src/controller/panel_select.rs:531-546`, `crates/snipdeck-app/src/binding.rs:663-668`
- Scenario: select five rows, open Tags on one of them, choose "New tag…". Every other row of that menu acts on all five; this one opens the item editor of the one row on its tag field, so the new tag lands on one item.
- Evidence: `choose_tag` clears `menu_targets` and returns `Effect::EditItemTag(id)` with the one id; the tag rows above use `menu_targets.clone()`.
- Fix direction: hide or disable the row while more than one item is the target, or make the tag and put it on all targets.
