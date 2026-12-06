//! Blind test 4, the lows: each test pins one finding of `.claude/audit/blind4.md`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::Cell, rc::Rc};

use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::{OnboardingWindow, testing::Harness};

#[path = "support/mod.rs"]
mod support;
use support::{key, press};

#[path = "support/editor_fixture.rs"]
mod fixture;

/// L6: Esc on a later step of the tour neither goes back nor skips; on the first step it skips.
#[test]
fn l6_welcome_escape_does_not_step_back() {
    for (step, skips) in [(0, true), (2, false), (3, false)] {
        let h = Harness::new(OnboardingWindow::new, 560, 700);
        let ui = &h.component;
        fixture::onboarding(ui, step);
        h.settle();
        let back = Rc::new(Cell::new(false));
        let skip = Rc::new(Cell::new(false));
        let (b, s) = (back.clone(), skip.clone());
        ui.on_back_requested(move || b.set(true));
        ui.on_skip_requested(move || s.set(true));
        press(ui.window(), &key(Key::Escape));
        assert!(!back.get(), "step {step}: Esc went back");
        assert_eq!(skip.get(), skips, "step {step}: skip");
    }
}

/// L15: with Windows high contrast on, the Theme options are shown disabled.
#[test]
fn l15_theme_options_are_disabled_in_high_contrast() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    use snipdeck_ui::{SettingsPage, SystemLook, testing::Harness};
    for (hc, enabled) in [(false, true), (true, false)] {
        let h = Harness::new(SettingsPage::new, 640, 700);
        fixture::settings(&h.component);
        h.component.global::<SystemLook<'_>>().set_high_contrast(hc);
        h.settle();
        let light = ElementHandle::find_by_accessible_label(&h.component, "Light")
            .find(|e| e.accessible_role() == Some(AccessibleRole::RadioButton))
            .expect("Light radio");
        assert_eq!(light.accessible_enabled(), Some(enabled), "hc {hc}");
    }
}
