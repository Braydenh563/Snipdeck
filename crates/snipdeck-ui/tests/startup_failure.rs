//! Screenshot tests for the start-up failure window (audit A1-2): a cause with a restore (light and
//! dark), a cause without one, the "restore?" step, and 225% text. Each also measures that the
//! window's wanted height holds everything.
//!
//! Goldens: `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test startup_failure`, then look at every PNG.

#![allow(clippy::expect_used, reason = "test code: a failure is a failed test")]

use i_slint_backend_testing::ElementHandle;
use slint::{
    ComponentHandle, LogicalSize,
    platform::{Key, WindowEvent},
};
use snipdeck_ui::{
    StartupFailureWindow, SystemLook, ToastTexts, UpdatingWindow,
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

/// Opens the question the way a person does (the button), so the focus lands on Back.
fn ask_to_start_new(h: &Harness<StartupFailureWindow>, label: &str) {
    // The window's first focus (on Quit) happens at its first frame, before anyone can click.
    let _ = h.render_settled();
    ElementHandle::find_by_accessible_label(&h.component, label)
        .next()
        .expect("the button")
        .invoke_accessible_default_action();
    h.settle();
    assert!(h.component.get_confirming());
}

#[test]
fn the_restore_question() {
    let h = window(3, true, false, 1.0);
    ask_to_start_new(&h, "Start a new library…");
    assert_golden("startup-failure-confirm-light", &render(&h));
}

#[test]
fn the_question_without_a_backup() {
    let h = window(3, true, false, 1.0);
    h.component.set_has_backup(false);
    ask_to_start_new(&h, "Start a new library…");
    assert_golden("startup-failure-confirm-no-backup-light", &render(&h));
}

#[test]
fn a_move_that_failed() {
    // Only a cause that offers the move can fail it.
    let h = window(3, true, false, 1.0);
    h.component.set_aside_failed(true);
    assert_golden("startup-failure-aside-failed-light", &render(&h));
}

#[test]
fn update_failed_at_225_percent_text() {
    assert_golden(
        "startup-failure-update-225",
        &render(&window(3, true, false, 2.25)),
    );
}

#[test]
fn a_bug_report_can_copy_the_folder_and_the_details() {
    let h = window(3, true, false, 1.0);
    let _ = h.render_settled();
    for (label, value) in [
        ("Your Snipdeck folder", FOLDER),
        (
            "Details",
            "migration to database format 19 (boards) failed: no such table: boards",
        ),
    ] {
        let field = ElementHandle::find_by_accessible_label(&h.component, label)
            .find(|e| e.accessible_value().is_some())
            .unwrap_or_else(|| panic!("a field called {label}"));
        assert_eq!(field.accessible_value().as_deref(), Some(value));
        assert_eq!(field.accessible_read_only(), Some(true), "{label}");
    }
}

/// Tab reaches both fields, so they can be copied without a mouse, and Quit still comes first.
#[test]
fn tab_reaches_the_copy_fields() {
    let h = window(3, true, false, 1.0);
    let _ = h.render_settled();
    let mut frames = Vec::new();
    for _ in 0..6 {
        h.component
            .window()
            .dispatch_event(WindowEvent::KeyPressed {
                text: Key::Tab.into(),
            });
        h.component
            .window()
            .dispatch_event(WindowEvent::KeyReleased {
                text: Key::Tab.into(),
            });
        frames.push(h.render_settled());
    }
    assert_golden("startup-failure-folder-focus-light", &frames[0]);
    // Two fields and three buttons: the sixth Tab is back on the folder.
    assert_golden("startup-failure-folder-focus-light", &frames[5]);
}

#[test]
fn confirm_at_225_percent() {
    let h = window(3, true, false, 2.25);
    ask_to_start_new(&h, "Start a new library…");
    assert_golden("startup-failure-confirm-225", &render(&h));
}

fn updating(dark: bool, scale: f32) -> Frame {
    let h = Harness::new(UpdatingWindow::new, 360, 100);
    let c = &h.component;
    c.set_dark(dark);
    c.global::<SystemLook<'_>>().set_text_scale(scale);
    let _ = h.render_settled();
    let (width, height) = snipdeck_ui::layout::updating_size(c);
    c.window().set_size(LogicalSize::new(width, height));
    c.window().request_redraw();
    h.render_settled()
}

#[test]
fn updating_light() {
    assert_golden("updating-light", &updating(false, 1.0));
}

#[test]
fn updating_dark() {
    assert_golden("updating-dark", &updating(true, 1.0));
}

#[test]
fn updating_225() {
    assert_golden("updating-225", &updating(false, 2.25));
}
