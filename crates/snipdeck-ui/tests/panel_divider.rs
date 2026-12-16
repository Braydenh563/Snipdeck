//! The hairline above "+ New item" must stop at the scrollbar's left edge, hovered or not (owner: the line
//! poked into the track when the bar was hovered). Time never moves except by the harness's own steps.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a failure is a failed test"
)]

use std::time::Duration;

use slint::ComponentHandle;
use slint::{LogicalPosition, platform::WindowEvent};
use snipdeck_ui::{PanelWindow, testing::Harness};

#[path = "support/panel_fixture.rs"]
mod fixture;

const SIZE: (u32, u32) = (320, 560);

fn panel() -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, SIZE.0, SIZE.1);
    fixture::populate(&h.component);
    fixture::set_rows(&h.component, fixture::numbered_rows(40));
    let _ = h.render_settled();
    h
}

#[test]
fn the_divider_stops_at_the_scrollbar_hovered_or_not() {
    let h = panel();
    let c = &h.component;
    let idle = (c.get_end_line_right(), c.get_list_bar_left());
    assert!(
        idle.0 <= idle.1,
        "idle: the line ends at {} but the bar starts at {}",
        idle.0,
        idle.1
    );
    // On the bar's idle strip (8px), clear of the 6px resize grip over the window's right edge.
    let over = LogicalPosition::new(idle.1 + 0.5, 300.0);
    c.window()
        .dispatch_event(WindowEvent::PointerMoved { position: over });
    h.advance(Duration::from_millis(400));
    h.settle();
    let hovered = (c.get_end_line_right(), c.get_list_bar_left());
    assert!(
        hovered.1 < idle.1,
        "the bar widened leftwards on hover ({} -> {})",
        idle.1,
        hovered.1
    );
    assert!(
        hovered.0 <= hovered.1,
        "hovered: the line ends at {} but the bar starts at {}",
        hovered.0,
        hovered.1
    );
    // Out again: the line is back where it was.
    c.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(100.0, 300.0),
    });
    h.advance(Duration::from_millis(400));
    h.settle();
    assert_eq!(
        (c.get_end_line_right(), c.get_list_bar_left()),
        idle,
        "back to the idle geometry"
    );
}
