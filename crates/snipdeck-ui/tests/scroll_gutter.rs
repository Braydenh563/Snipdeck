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
