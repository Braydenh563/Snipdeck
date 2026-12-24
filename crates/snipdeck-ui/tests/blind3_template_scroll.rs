//! Blind test 3, M7: in the template editor every inserted placeholder moved the pane (the text box went from y 31
//! to y 287), so each one needed a new scroll. Inserting at the caret keeps the form where it was.

#![allow(clippy::expect_used, reason = "test frame")]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use snipdeck_ui::{ItemEditor, testing::Harness};

#[path = "support/editor_fixture.rs"]
mod fixture;

fn find(h: &Harness<ItemEditor>, label: &str, role: AccessibleRole) -> ElementHandle {
    ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(role)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no {label:?}"))
}

#[test]
fn inserting_a_placeholder_keeps_the_form_where_it_was() {
    let h = Harness::new(ItemEditor::new, 560, 520);
    fixture::text_item(&h.component);
    h.component.set_kind_index(3);
    h.component.set_content("Due on ".into());
    let _ = h.render_settled();
    let chip = find(&h, "Insert {field:Name}", AccessibleRole::Button);
    let field = find(&h, "Template text", AccessibleRole::TextInput);
    chip.invoke_accessible_default_action();
    let before = field.absolute_position().y;
    h.component.set_content("Due on {field:Name}".into());
    h.component.invoke_place_caret(19);
    let _ = h.render_settled();
    let after = find(&h, "Template text", AccessibleRole::TextInput)
        .absolute_position()
        .y;
    assert!(
        (after - before).abs() < 1.0,
        "the text box moved from y {before} to y {after}"
    );
}
