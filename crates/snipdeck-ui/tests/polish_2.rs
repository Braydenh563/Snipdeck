//! Polish pass 2, measured on the rendered windows. Time is never read.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "test code: a failure is a failed test; pixel sizes are tiny"
)]

use i_slint_backend_testing::ElementHandle;
use snipdeck_ui::{PanelLayout, PanelWindow, testing::Harness};

#[path = "support/panel_fixture.rs"]
mod fixture;

/// The Panel at 320 px with 20 numbered rows and `sel` selected.
fn panel_with_rows(layout: PanelLayout, sel: i32) -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, 320, 600);
    fixture::populate(&h.component);
    h.component.set_layout(layout);
    fixture::set_rows(&h.component, fixture::numbered_rows(20));
    h.component.set_selected_index(sel);
    h.settle();
    h
}

/// Bottom edge of the lowest `ItemCard`.
fn last_row_bottom(ui: &PanelWindow) -> f32 {
    ElementHandle::find_by_element_type_name(ui, "ItemCard")
        .map(|e| e.absolute_position().y + e.size().height)
        .fold(0.0_f32, f32::max)
}

fn toast(ui: &PanelWindow) -> ElementHandle {
    ElementHandle::find_by_element_type_name(ui, "Toast")
        .next()
        .expect("toast")
}

/// A toast whose message wraps (320 px, Undo and Edit beside it) is taller than one line; the last row, selected,
/// still ends above it (blind test 4, L10 follow-up: the reserve was a fixed 56 px).
#[test]
fn a_wrapped_toast_does_not_cover_the_row_just_added() {
    for layout in [PanelLayout::List, PanelLayout::Cards] {
        let h = panel_with_rows(layout, 19);
        h.component
            .set_toast_text("Saved to Email replies and follow-ups for the support team".into());
        h.component.set_toast_undo_label("Undo".into());
        h.component.set_toast_edit_label("Edit".into());
        h.settle();
        h.settle();
        let t = toast(&h.component);
        assert!(
            t.size().height > 48.0,
            "the fixture's toast should wrap: {} px tall",
            t.size().height
        );
        let (last, top) = (last_row_bottom(&h.component), t.absolute_position().y);
        assert!(
            last <= top,
            "{layout:?}: the toast covers the row: {last} > {top}"
        );
    }
}

/// A one-line toast keeps the reserve it had: 56 px less the toast's 40 leaves the row 8 px clear above it.
#[test]
fn a_one_line_toast_keeps_its_gap_above() {
    let h = panel_with_rows(PanelLayout::List, 19);
    h.component.set_toast_text("Saved to Work".into());
    h.settle();
    h.settle();
    let t = toast(&h.component);
    let gap = t.absolute_position().y - last_row_bottom(&h.component);
    assert!((0.0..=24.0).contains(&gap), "gap above the toast: {gap}");
}
