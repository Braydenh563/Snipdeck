//! Owner, 2026-11-25: "a little gap under the side arrows on the lists line in the panel". Measured on a frame with
//! twelve lists (the strip overflows, so Scroll left, Scroll right and All lists show): the divider under the tab
//! row is unbroken across the arrows, and the selected tab's underline never runs under one.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "pixel geometry of a test frame"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{ModelRc, VecModel};
use snipdeck_ui::{PanelWindow, TabItem, testing::Harness};

#[path = "support/panel_fixture.rs"]
mod fixture;

/// `border-subtle`, light.
const DIVIDER: [u8; 3] = [0xDE, 0xDC, 0xD8];
const WIDTH: u32 = 320;

fn button(h: &Harness<PanelWindow>, name: &str) -> ElementHandle {
    ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no button {name:?}"))
}

#[test]
fn the_divider_runs_unbroken_under_the_scroll_arrows() {
    let h = Harness::new(PanelWindow::new, WIDTH, 560);
    fixture::populate(&h.component);
    let first = fixture::tabs().remove(0);
    let tabs: Vec<TabItem> = (0..12)
        .map(|i| TabItem {
            text: format!("List number {i}").into(),
            ..first.clone()
        })
        .collect();
    h.component.set_tabs(ModelRc::new(VecModel::from(tabs)));
    let frame = h.render_settled();
    let (left, lists, add) = (
        button(&h, "Scroll left"),
        button(&h, "All lists"),
        button(&h, "Add list"),
    );
    // The tab row's last pixel row is the bottom of the Add button's box.
    let bottom = (add.absolute_position().y + add.size().height).round() as u32 - 1;
    let from = left.absolute_position().x.floor() as u32;
    let to = (lists.absolute_position().x + lists.size().width).ceil() as u32;
    for x in from..to {
        assert_eq!(
            frame.pixel(x, bottom)[..3],
            DIVIDER,
            "x{x}, y{bottom}: the divider breaks under the arrows (from x{from} to x{to})"
        );
        assert_eq!(
            frame.pixel(x, bottom - 1)[..3],
            frame.pixel(from - 1, bottom - 1)[..3],
            "x{x}: something other than the row background right above the divider"
        );
    }
}
