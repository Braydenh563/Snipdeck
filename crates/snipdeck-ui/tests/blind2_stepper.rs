//! Blind test 2, M4: a Settings number ("Days in the Trash") could not be typed into: a click on the number took no
//! focus, so the digits went nowhere and Tab then started over at the search field. A click takes the focus, digits
//! build the number, and a reader that sets the value outright is heard (held to the limits).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::ComponentHandle;
use snipdeck_ui::FormControlsGallery;

#[path = "support/mod.rs"]
mod support;
use support::{hold, key, on_ui_thread, press, type_text};

fn gallery() -> FormControlsGallery {
    let ui = FormControlsGallery::new().expect("gallery");
    ui.show().expect("show");
    slint::platform::update_timers_and_animations();
    ui
}

fn spin(ui: &FormControlsGallery) -> ElementHandle {
    ElementHandle::find_by_accessible_label(ui, "Panel width")
        .find(|e| e.accessible_role() == Some(AccessibleRole::Spinbox))
        .expect("the Panel width stepper")
}

fn click(ui: &FormControlsGallery, at: slint::LogicalPosition) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let w = ui.window();
    w.dispatch_event(WindowEvent::PointerMoved { position: at });
    w.dispatch_event(WindowEvent::PointerPressed {
        position: at,
        button: PointerEventButton::Left,
    });
    w.dispatch_event(WindowEvent::PointerReleased {
        position: at,
        button: PointerEventButton::Left,
    });
    slint::platform::update_timers_and_animations();
}

fn centre(e: &ElementHandle) -> slint::LogicalPosition {
    let (p, s) = (e.absolute_position(), e.size());
    slint::LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0)
}

#[test]
fn a_click_on_the_number_takes_the_focus() {
    on_ui_thread(|| {
        let ui = gallery();
        assert!(!ui.get_num_focused());
        click(&ui, centre(&spin(&ui)));
        assert!(
            ui.get_num_focused(),
            "the click put the focus in the stepper"
        );
    });
}

#[test]
fn digits_typed_after_a_click_become_the_number() {
    on_ui_thread(|| {
        let ui = gallery();
        // The gallery's number runs 260 to 480 in steps of 10: 3 and 30 are under the minimum and wait.
        click(&ui, centre(&spin(&ui)));
        assert_eq!(ui.get_num(), 320);
        type_text(ui.window(), "300");
        slint::platform::update_timers_and_animations();
        assert_eq!(ui.get_num(), 300, "300 is inside the limits");
        press(ui.window(), "\n");
        type_text(ui.window(), "450");
        slint::platform::update_timers_and_animations();
        assert_eq!(ui.get_num(), 450);
    });
}

#[test]
fn a_reader_can_set_the_number_and_it_is_held_to_the_limits() {
    on_ui_thread(|| {
        let ui = gallery();
        spin(&ui).set_accessible_value("400");
        slint::platform::update_timers_and_animations();
        assert_eq!(ui.get_num(), 400);
        spin(&ui).set_accessible_value("9999");
        slint::platform::update_timers_and_animations();
        assert_eq!(ui.get_num(), 480, "too large: the nearest limit");
        spin(&ui).set_accessible_value("3");
        slint::platform::update_timers_and_animations();
        assert_eq!(ui.get_num(), 260, "too small: the nearest limit");
    });
}

/// Holding an arrow key is how a number is moved far: a held key presses a button once, but it steps a number each time.
#[test]
fn a_held_arrow_keeps_stepping_the_number() {
    on_ui_thread(|| {
        let ui = gallery();
        click(&ui, centre(&spin(&ui)));
        assert_eq!(ui.get_num(), 320);
        // `hold` is one press and two repeats, in steps of 10.
        hold(ui.window(), &key(slint::platform::Key::UpArrow));
        assert_eq!(ui.get_num(), 350);
        hold(ui.window(), &key(slint::platform::Key::DownArrow));
        assert_eq!(ui.get_num(), 320);
    });
}
