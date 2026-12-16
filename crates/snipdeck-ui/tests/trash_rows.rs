//! The Trash tells a trashed board and a trashed list from a trashed snippet: their cards carry a
//! board or list glyph (and say so to a screen reader) and a line on what restoring brings back.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use i_slint_backend_testing::ElementHandle;
use snipdeck_ui::{
    ItemKind, MainRow, MainSection, MainWindow,
    testing::{Harness, assert_golden},
};

#[path = "support/main_fixture.rs"]
mod fixture;

fn trash(dark: bool) -> Harness<MainWindow> {
    let h = Harness::new(MainWindow::new, 1040, 640);
    h.component.set_dark(dark);
    let _ = fixture::populate(&h.component);
    h.component.set_section(MainSection::Trash);
    fixture::set_rows(
        &h.component,
        vec![
            MainRow {
                trash_note: 2,
                ..fixture::row(ItemKind::Text, "Personal", "")
            },
            MainRow {
                trash_note: 1,
                ..fixture::row(ItemKind::Text, "Email replies", "")
            },
            fixture::row(
                ItemKind::Text,
                "Thanks, received",
                "Thanks for sending this over.",
            ),
        ],
    );
    h
}

fn count(h: &Harness<MainWindow>, label: &str) -> usize {
    ElementHandle::find_by_accessible_label(&h.component, label).count()
}

#[test]
fn a_trashed_board_and_list_are_marked_apart_from_a_trashed_snippet() {
    let h = trash(false);
    let frame = h.render_settled();
    assert_eq!(count(&h, "Board"), 1, "one board tile");
    assert_eq!(count(&h, "List"), 1, "one list tile");
    assert_eq!(count(&h, "Text"), 1, "only the snippet reads as text");
    assert_golden("main-trash-kinds-light", &frame);
}

#[test]
fn the_trash_kinds_in_dark() {
    let h = trash(true);
    assert_golden("main-trash-kinds-dark", &h.render_settled());
}
