//! Spike: a drop-down list in its own window. Placed at the trigger's screen rectangle (under it,
//! over it at the bottom of the screen, kept on the monitor), given the keyboard, and answering
//! the field that opened it through the window's `DropdownBridge`: a choice, or -1 on Esc.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use snipdeck_app::{
    dropdown_window::{DetachedDropdown, Restore, place_dropdown, trigger_screen_rect},
    frame::{Monitor, Rect},
    placement::FakePopups,
};
use snipdeck_ui as ui;

#[path = "support/mod.rs"]
mod support;
use support::{key, on_ui_thread, press};

const SCREEN: Rect = Rect {
    x: 0,
    y: 0,
    w: 1920,
    h: 1040,
};

fn popups(scale: f32) -> Rc<FakePopups> {
    Rc::new(FakePopups::one(Monitor {
        taskbar: None,
        id: Monitor::id_of("DISPLAY1", 1920, 1080),
        work_area: SCREEN,
        scale,
    }))
}

fn options() -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(vec![
        SharedString::from("One"),
        SharedString::from("Two"),
        SharedString::from("Three"),
    ]))
}

#[test]
fn the_trigger_rect_is_the_client_origin_plus_the_scaled_logical_rect() {
    let r = trigger_screen_rect((100, 50), 1.5, (10.0, 20.0, 200.0, 32.0));
    assert_eq!(
        r,
        Rect {
            x: 115,
            y: 80,
            w: 300,
            h: 48
        }
    );
    // A window on a monitor left of the primary has negative coordinates.
    let r = trigger_screen_rect((-1920, 0), 1.0, (8.0, 8.0, 100.0, 30.0));
    assert_eq!(r.x, -1912);
}

#[test]
fn the_list_opens_below_flips_above_and_stays_on_the_monitor() {
    let trigger = Rect {
        x: 400,
        y: 300,
        w: 200,
        h: 32,
    };
    let below = place_dropdown((200, 100), trigger, SCREEN, 4);
    assert_eq!((below.x, below.y, below.h), (400, 336, 100));
    // Past the window's edge is fine: only the monitor's work area bounds it.
    let low = Rect { y: 1000, ..trigger };
    let above = place_dropdown((200, 100), low, SCREEN, 4);
    assert_eq!((above.y, above.h), (896, 100), "over the trigger: {above:?}");
    let right = Rect { x: 1850, ..trigger };
    let kept = place_dropdown((200, 100), right, SCREEN, 4);
    assert_eq!(kept.x, 1720, "pulled back onto the monitor");
    // Taller than either side: the larger side, cut to it.
    let mid = Rect { y: 500, ..trigger };
    let cut = place_dropdown((200, 2000), mid, SCREEN, 4);
    assert_eq!((cut.y, cut.h), (536, 500));
}

/// A Panel window (it holds the `DropdownBridge` global) served by a dropdown host.
fn served(host: &Rc<FakePopups>) -> (ui::PanelWindow, Rc<DetachedDropdown>) {
    let parent = ui::PanelWindow::new().expect("panel window");
    let dropdown = DetachedDropdown::new(host.clone());
    dropdown.bind(&parent, Restore::Target);
    (parent, dropdown)
}

fn open(parent: &ui::PanelWindow, token: i32) {
    parent.global::<ui::DropdownBridge<'_>>().invoke_open(
        token,
        "Scheme".into(),
        options(),
        1,
        20.0,
        40.0,
        180.0,
        32.0,
    );
}

fn answer(parent: &ui::PanelWindow) -> (i32, i32, i32) {
    let b = parent.global::<ui::DropdownBridge<'_>>();
    (
        b.get_answer_serial(),
        b.get_answer_token(),
        b.get_answer_index(),
    )
}

#[test]
fn binding_turns_the_bridge_on_and_opening_shows_a_placed_window() {
    on_ui_thread(|| {
        let host = popups(1.0);
        let (parent, dropdown) = served(&host);
        assert!(parent.global::<ui::DropdownBridge<'_>>().get_detached());
        open(&parent, 7);
        assert!(dropdown.is_open());
        let window = dropdown.window().expect("window");
        assert_eq!(window.get_label(), "Scheme");
        assert_eq!(window.get_hl(), 1, "the highlight starts on the current option");
        let frame = dropdown.placed().expect("placed on the fake monitor");
        let origin = parent.window().position();
        assert_eq!(frame.x, origin.x + 20);
        assert_eq!(frame.y, origin.y + 40 + 32 + 4, "4px under the trigger");
        assert_eq!(frame.w, 180);
    });
}

#[test]
fn arrows_and_enter_choose_and_answer_the_field() {
    on_ui_thread(|| {
        let host = popups(1.0);
        let (parent, dropdown) = served(&host);
        open(&parent, 3);
        let window = dropdown.window().expect("window");
        window.window().dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
        press(window.window(), &key(slint::platform::Key::DownArrow));
        press(window.window(), "\n");
        assert_eq!(answer(&parent), (1, 3, 2));
        assert!(!dropdown.is_open());
        assert!(
            host.calls.borrow().contains(&"release"),
            "the Panel's list gives the keyboard back to the Target"
        );
    });
}

#[test]
fn escape_closes_with_no_choice_and_a_new_open_answers_the_old_field() {
    on_ui_thread(|| {
        let host = popups(1.0);
        let (parent, dropdown) = served(&host);
        open(&parent, 1);
        let window = dropdown.window().expect("window");
        window.window().dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
        press(window.window(), &key(slint::platform::Key::Escape));
        assert_eq!(answer(&parent), (1, 1, -1));
        assert!(!dropdown.is_open());
        // A second field opens while the first is open: the first is told it closed.
        open(&parent, 2);
        open(&parent, 5);
        assert_eq!(answer(&parent), (2, 2, -1));
        assert!(dropdown.is_open());
        // The field closing its own list (a second click) closes it, answered with -1.
        parent
            .global::<ui::DropdownBridge<'_>>()
            .invoke_close(5);
        assert_eq!(answer(&parent), (3, 5, -1));
        assert!(!dropdown.is_open());
    });
}
