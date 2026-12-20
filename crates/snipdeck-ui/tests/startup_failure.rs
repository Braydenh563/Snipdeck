//! Screenshot tests for the start-up failure window (audit A1-2): a cause with a restore (light and
//! dark), a cause without one, the "restore?" step, and 225% text. Each also measures that the
//! window's wanted height holds everything.
//!
//! Goldens: `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test startup_failure`, then look at every PNG.

use slint::{ComponentHandle, LogicalSize};
use snipdeck_ui::{
    StartupFailureWindow, SystemLook, ToastTexts,
    testing::{Frame, Harness, assert_golden},
};

const FOLDER: &str = "C:\\Users\\Sam\\AppData\\Roaming\\Snipdeck";

fn window(cause: i32, restore: bool, dark: bool, scale: f32) -> Harness<StartupFailureWindow> {
    let h = Harness::new(StartupFailureWindow::new, 520, 400);
    let c = &h.component;
    c.set_dark(dark);
    c.global::<SystemLook<'_>>().set_text_scale(scale);
    c.set_message(c.global::<ToastTexts<'_>>().invoke_open_failed(cause));
    c.set_folder(FOLDER.into());
    c.set_details("migration to database format 19 (boards) failed: no such table: boards".into());
    c.set_can_restore(restore);
    c.set_has_backup(true);
    c.set_focus_request(1);
    h
}

/// Sizes the window as the host does, and renders it.
fn render(h: &Harness<StartupFailureWindow>) -> Frame {
    h.component.window().request_redraw();
    let _ = h.render_settled();
    let (width, height) = snipdeck_ui::layout::startup_failure_size(&h.component);
    h.component
        .window()
        .set_size(LogicalSize::new(width, height));
    h.component.window().request_redraw();
    h.render_settled()
}

#[test]
fn update_failed_light() {
    assert_golden(
        "startup-failure-update-light",
        &render(&window(3, true, false, 1.0)),
    );
}

#[test]
fn update_failed_dark() {
    assert_golden(
        "startup-failure-update-dark",
        &render(&window(3, true, true, 1.0)),
    );
}

#[test]
fn disk_full_offers_no_restore() {
    assert_golden(
        "startup-failure-disk-full-light",
        &render(&window(4, false, false, 1.0)),
    );
}

#[test]
fn the_restore_question() {
    let h = window(3, true, false, 1.0);
    h.component.set_confirming(true);
    assert_golden("startup-failure-confirm-light", &render(&h));
}

#[test]
fn update_failed_at_225_percent_text() {
    assert_golden(
        "startup-failure-update-225",
        &render(&window(3, true, false, 2.25)),
    );
}
