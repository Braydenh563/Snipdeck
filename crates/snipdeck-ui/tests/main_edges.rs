//! The Main window's edges: the Detail pane's splitter stays clear of the list's scrollbar, and the splitters' blue
//! focus line is for the keyboard, not for a mouse press. The Harness clock is frozen; nothing reads the real one.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::expect_used,
    clippy::float_cmp,
    reason = "pixel geometry of a test frame: logical sizes are small and positive"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{
    ComponentHandle, LogicalPosition,
    platform::{PointerEventButton, WindowEvent},
};
use snipdeck_ui::{
    DetailData, ItemKind, MainWindow,
    testing::{Harness, assert_golden},
};

#[path = "support/main_fixture.rs"]
mod fixture;

const SIZE: (u32, u32) = (1400, 640);

fn window(rows: usize) -> Harness<MainWindow> {
    let h = Harness::new(MainWindow::new, SIZE.0, SIZE.1);
    let _ = fixture::populate(&h.component);
    let _ = fixture::set_rows(&h.component, fixture::numbered_rows(rows));
    h.component.set_detail_open(true);
    h.component.set_detail(DetailData {
        has_item: true,
        kind: ItemKind::Text,
        title: "Snippet 01".into(),
        text: "Body".into(),
        ..DetailData::default()
    });
    let _ = h.render_settled();
    h
}

fn labelled(h: &Harness<MainWindow>, label: &str, role: AccessibleRole) -> ElementHandle {
    ElementHandle::find_by_accessible_label(&h.component, label)
        .find(|e| e.accessible_role() == Some(role))
        .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
}

fn pointer(h: &Harness<MainWindow>, event: WindowEvent) {
    h.component.window().dispatch_event(event);
}

fn press(h: &Harness<MainWindow>, at: LogicalPosition) {
    pointer(h, WindowEvent::PointerMoved { position: at });
    pointer(
        h,
        WindowEvent::PointerPressed {
            position: at,
            button: PointerEventButton::Left,
        },
    );
}

fn release(h: &Harness<MainWindow>, at: LogicalPosition) {
    pointer(
        h,
        WindowEvent::PointerReleased {
            position: at,
            button: PointerEventButton::Left,
        },
    );
}

/// The label of the topmost list row on screen: it changes when the list scrolls.
fn first_row(h: &Harness<MainWindow>) -> String {
    ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .filter(|e| e.absolute_position().x > 239.0 && e.absolute_position().y >= 80.0)
        .min_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y))
        .and_then(|e| e.accessible_label())
        .map(|l| l.to_string())
        .unwrap_or_default()
}

#[test]
fn the_detail_splitter_leaves_the_list_scrollbar_alone() {
    let h = window(60);
    let pane_x = ElementHandle::find_by_accessible_label(&h.component, "Details")
        .next()
        .expect("the pane")
        .absolute_position()
        .x;
    let splitter = labelled(&h, "Resize detail pane", AccessibleRole::Slider);
    assert!(
        splitter.absolute_position().x >= pane_x - 0.5,
        "the splitter's strip ({}) starts at the pane's edge ({pane_x}), not over the list's scrollbar",
        splitter.absolute_position().x
    );
    // The cards' highlight ends before the hovered well (14 px) too, not under it.
    let card_right = ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .filter(|e| e.absolute_position().x > 239.0)
        .map(|e| e.absolute_position().x + e.size().width)
        .fold(0.0_f32, f32::max);
    assert!(
        card_right <= pane_x - 14.0 + 0.5,
        "a card ends at {card_right}, the scrollbar's well starts at {}",
        pane_x - 14.0
    );
    // Press the scrollbar's thumb (3 px wide, 4 px in from the list's edge) and drag it down.
    let top = first_row(&h);
    assert!(!top.is_empty(), "rows are on screen");
    let thumb = LogicalPosition::new(pane_x - 5.0, 120.0);
    press(&h, thumb);
    let to = LogicalPosition::new(pane_x - 5.0, 300.0);
    pointer(&h, WindowEvent::PointerMoved { position: to });
    release(&h, to);
    let _ = h.render_settled();
    assert_eq!(
        h.component.get_detail_width(),
        360,
        "dragging the scrollbar must not resize the pane"
    );
    assert_ne!(
        first_row(&h),
        top,
        "the list scrolled under the dragged thumb"
    );
}

#[test]
fn a_mouse_press_on_a_splitter_leaves_no_blue_line_behind() {
    let h = window(8);
    let splitter = labelled(&h, "Resize detail pane", AccessibleRole::Slider);
    let at = LogicalPosition::new(
        splitter.absolute_position().x + splitter.size().width / 2.0,
        300.0,
    );
    press(&h, at);
    release(&h, at);
    // The pointer leaves; only the keyboard focus could still draw the line.
    pointer(
        &h,
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(600.0, 300.0),
        },
    );
    let frame = h.render_settled();
    assert!(
        h.component.get_detail_splitter_focused(),
        "the press still gives it the focus, so the arrow keys work"
    );
    assert!(
        !h.component.get_detail_ring(),
        "but the focus ring is for keyboard focus"
    );
    assert_golden("main-detail-splitter-after-click-light", &frame);
}
