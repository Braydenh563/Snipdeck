//! The scroll surfaces keep their content clear of the overlay scrollbar's widest (hovered) well. One helper
//! asserts it for each surface: the rightmost content element's right edge is at or left of the well's left edge,
//! which is the surface's right edge less `WELL`. No clock is read.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a failure is a failed test"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use snipdeck_ui::{HelpWindow, ShortcutGroup, ShortcutLineData, testing::Harness};

/// The hovered well of `OverlayScrollbar`: a 6px thumb and a 4px margin each side.
const WELL: f32 = 14.0;

fn right(e: &ElementHandle) -> f32 {
    e.absolute_position().x + e.size().width
}

/// `content` must end at or before the well's left edge, `surface_right - WELL`.
fn assert_clear_of_well(what: &str, content_right: f32, surface_right: f32) {
    let limit = surface_right - WELL;
    assert!(
        content_right <= limit + 0.5,
        "{what}: content ends at {content_right}, the hovered scrollbar well starts at {limit}"
    );
}

fn line(title: &str, keys: &[&str]) -> ShortcutLineData {
    ShortcutLineData {
        title: title.into(),
        keys: slint::ModelRc::new(slint::VecModel::from(
            keys.iter()
                .map(|k| (*k).into())
                .collect::<Vec<slint::SharedString>>(),
        )),
        spoken: keys.join(" ").into(),
        plain: false,
    }
}

#[test]
fn the_help_shortcuts_keys_stay_left_of_the_scrollbar_well() {
    let h = Harness::new(HelpWindow::new, 608, 400);
    let lines: Vec<_> = (0..30)
        .map(|i| line(&format!("Shortcut {i}"), &["Ctrl", "Shift", "Space"]))
        .collect();
    h.component
        .set_shortcut_groups(slint::ModelRc::new(slint::VecModel::from(vec![
            ShortcutGroup {
                title: "Main window".into(),
                note: "".into(),
                lines: slint::ModelRc::new(slint::VecModel::from(lines)),
            },
        ])));
    h.component.set_tab(2);
    let _ = h.render_settled();
    let surface = ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all();
    let surface_right = right(surface.first().expect("the search field"));
    let rows = ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_all();
    assert!(!rows.is_empty(), "shortcut lines on screen");
    let rightmost = rows.iter().map(right).fold(0.0, f32::max);
    assert_clear_of_well("Help > Shortcuts", rightmost, surface_right);
}

#[path = "support/panel_fixture.rs"]
mod fixture;

/// Every element with a role in `root` whose right edge reaches into the well, by label.
fn into_well(root: &impl i_slint_backend_testing::ElementRoot, surface_right: f32) -> Vec<String> {
    ElementQuery::from_root(root)
        .find_all()
        .iter()
        .filter(|e| !matches!(e.accessible_role(), None | Some(AccessibleRole::None)) && right(e) > surface_right - WELL + 0.5)
        .map(|e| {
            format!(
                "{:?} {:?} y {} x {}..{}",
                e.accessible_role(),
                e.accessible_label(),
                e.absolute_position().y,
                e.absolute_position().x,
                right(e)
            )
        })
        .collect()
}

/// Buttons and texts (not the row cards, whose fill may run under the bar) whose right edge enters the well.
fn content_in_well(root: &impl i_slint_backend_testing::ElementRoot, surface_right: f32) -> Vec<String> {
    ElementQuery::from_root(root)
        .find_all()
        .iter()
        .filter(|e| {
            matches!(
                e.accessible_role(),
                Some(AccessibleRole::Button | AccessibleRole::Text | AccessibleRole::Checkbox)
            ) && right(e) > surface_right - WELL + 0.5
        })
        .map(|e| format!("{:?} {:?} ends at {}", e.accessible_role(), e.accessible_label(), right(e)))
        .collect()
}

#[test]
fn the_panel_rows_stay_left_of_the_scrollbar_well() {
    let h = Harness::new(snipdeck_ui::PanelWindow::new, 320, 560);
    fixture::populate(&h.component);
    fixture::set_rows(&h.component, fixture::numbered_rows(40));
    let _ = h.render_settled();
    // The list sits 4px in from the window edge: its bar's well starts WELL left of 316.
    let items: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, "Items").collect();
    let list_right = right(items.first().expect("the item list"));
    let bad: Vec<_> = content_in_well(&h.component, list_right)
        .into_iter()
        .filter(|l| l.contains("Snippet") || l.contains("More") || l.contains("Body of"))
        .collect();
    assert!(bad.is_empty(), "panel rows reach under the hovered scrollbar: {bad:?}");
}
