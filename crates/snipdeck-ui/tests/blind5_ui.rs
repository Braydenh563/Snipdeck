//! Blind test 5 (UI, keyboard and accessibility): each test pins one finding of `.claude/audit/blind5.md`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::ComponentHandle;
use snipdeck_ui::{PanelWindow, SystemLook, testing::Harness};

#[path = "support/panel_fixture.rs"]
mod panel;

fn panel_with_hint(scale: f32, hint: i32, size: (u32, u32)) -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, size.0, size.1);
    panel::populate(&h.component);
    h.component.global::<SystemLook<'_>>().set_text_scale(scale);
    h.component.set_hint(hint);
    h.settle();
    h
}

fn hint_bar_height(h: &Harness<PanelWindow>) -> f32 {
    ElementHandle::find_by_accessible_label(
        &h.component,
        "A placeholder like {field:Name} asks for a value each time the item is used.",
    )
    .find(|e| e.accessible_role() == Some(AccessibleRole::Groupbox))
    .expect("the hint bar")
    .size()
    .height
}

/// H2: at 225 % text a hint is cut short instead of taking the room of the list.
#[test]
fn h2_a_hint_never_takes_more_than_three_buttons_of_height_at_large_text() {
    let big = panel_with_hint(2.25, 4, (320, 760));
    let normal = panel_with_hint(1.0, 4, (320, 760));
    let (hb, hn) = (hint_bar_height(&big), hint_bar_height(&normal));
    assert!(
        hb <= 3.0 * 28.0 * 2.25 + 0.5,
        "225 %: the hint is {hb}px tall, over its cap"
    );
    assert!(
        hn > 0.0 && hn < hb,
        "the hint is shorter at normal size ({hn}px)"
    );
}
