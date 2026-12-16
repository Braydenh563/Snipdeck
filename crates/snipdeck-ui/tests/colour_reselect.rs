//! Owner, 2026-12-05: in a little colour popup, clicking the colour that is already selected did nothing, so
//! keeping it meant picking another colour and picking this one back. Clicking the selected colour keeps it and
//! closes the popup, and tells the host nothing (there is no change to apply).

#![allow(clippy::expect_used, reason = "test frame")]

use std::{cell::RefCell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{ModelRc, VecModel};
use snipdeck_ui::{MainRow, MainSection, MainWindow, TagManager, testing::Harness};

#[path = "support/editor_fixture.rs"]
mod editor;
#[path = "support/main_fixture.rs"]
mod main_fixture;

fn swatches(root: &impl i_slint_backend_testing::ElementRoot) -> Vec<ElementHandle> {
    ElementQuery::from_root(root)
        .match_descendants()
        .match_accessible_role(AccessibleRole::RadioButton)
        .find_all()
}

fn checked(root: &impl i_slint_backend_testing::ElementRoot) -> ElementHandle {
    swatches(root)
        .into_iter()
        .find(|e| e.accessible_checked() == Some(true))
        .expect("a selected colour")
}

#[test]
fn clicking_a_tags_selected_colour_closes_the_popup_without_a_change() {
    let h = Harness::new(TagManager::new, 440, 520);
    editor::tag_manager(&h.component);
    h.component
        .set_colours(ModelRc::new(VecModel::from(vec![0, 3, -1, 7, -1])));
    let told = Rc::new(RefCell::new(Vec::new()));
    let t = told.clone();
    h.component
        .on_colour_chosen(move |i, a| t.borrow_mut().push((i, a)));
    h.component.set_colour_index(1);
    let _ = h.render_settled();
    assert!(!swatches(&h.component).is_empty(), "the popup is open");
    checked(&h.component).invoke_accessible_default_action();
    assert_eq!(h.component.get_colour_index(), -1, "the popup closed");
    assert_eq!(told.borrow().len(), 0, "no change reported");
}

#[test]
fn clicking_a_groups_selected_colour_closes_the_popup_without_a_change() {
    let h = Harness::new(MainWindow::new, 640, 640);
    let _ = main_fixture::populate(&h.component);
    h.component.set_section(MainSection::List);
    h.component.set_section_index(0);
    let mut rows = main_fixture::sample_rows();
    rows.truncate(3);
    rows.insert(
        0,
        MainRow {
            title: "Replies".into(),
            is_header: true,
            group_count: 2,
            group_colour: 1,
            ..Default::default()
        },
    );
    main_fixture::set_rows(&h.component, rows);
    h.component.set_has_groups(true);
    let told = Rc::new(RefCell::new(Vec::new()));
    let t = told.clone();
    h.component
        .on_group_colour_chosen(move |i, a| t.borrow_mut().push((i, a)));
    h.component.invoke_open_group_colour(0);
    let _ = h.render_settled();
    assert!(!swatches(&h.component).is_empty(), "the popup is open");
    checked(&h.component).invoke_accessible_default_action();
    assert_eq!(told.borrow().len(), 0, "no change reported");
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h.render_settled()));
    assert_eq!(swatches(&h.component).len(), 0, "the popup closed");
}
