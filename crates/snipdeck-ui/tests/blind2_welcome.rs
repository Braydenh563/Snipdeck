//! Blind test 2, M2: the Welcome tour opened with the focus nowhere (Esc was the only key it took), "Skip" sat before
//! Back and Next in the Tab order, and a "Test" button next to a recorded shortcut shifted every stop after it. The
//! window opens with the focus on "Next"; "Skip" is the last stop.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use i_slint_core::{
    accessibility::AccessibleStringProperty,
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::OnboardingWindow;

#[path = "support/mod.rs"]
mod support;
use support::{key, on_ui_thread, press};

#[path = "support/editor_fixture.rs"]
mod fixture;

fn open(step: i32) -> OnboardingWindow {
    let ui = OnboardingWindow::new().expect("onboarding");
    fixture::onboarding(&ui, step);
    ui.window().set_size(slint::LogicalSize::new(560.0, 700.0));
    ui.show().expect("show");
    slint::platform::update_timers_and_animations();
    ui
}

/// Role and label of what has the keyboard focus: the nearest accessible ancestor of the focus holder.
fn focus_name(ui: &OnboardingWindow) -> (String, String) {
    let mut cur: Option<ItemRc> = WindowInner::from_pub(ui.window())
        .focus_item
        .borrow()
        .upgrade();
    while let Some(i) = cur {
        if i.is_accessible() {
            let label = i
                .accessible_string_property(AccessibleStringProperty::Label)
                .unwrap_or_default();
            return (format!("{:?}", i.accessible_role()), label.to_string());
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    (String::new(), String::new())
}

fn button(label: &str) -> (String, String) {
    ("Button".to_string(), label.to_string())
}

fn tab(ui: &OnboardingWindow, k: Key) {
    press(ui.window(), &key(k));
    slint::platform::update_timers_and_animations();
}

#[test]
fn the_tour_opens_with_the_focus_on_next() {
    on_ui_thread(|| {
        for (step, label) in [(0, "Next"), (2, "Next"), (4, "Get started")] {
            let ui = open(step);
            assert_eq!(focus_name(&ui), button(label), "step {step}");
        }
    });
}

#[test]
fn skip_is_the_last_stop_after_back_and_next() {
    on_ui_thread(|| {
        let ui = open(1);
        assert_eq!(focus_name(&ui), button("Next"));
        tab(&ui, Key::Tab);
        assert_eq!(
            focus_name(&ui),
            button("Skip"),
            "Tab from Next reaches Skip"
        );
        tab(&ui, Key::Backtab);
        tab(&ui, Key::Backtab);
        assert_eq!(focus_name(&ui), button("Back"), "Back comes before Next");
        // On the first step there is no Back: the stop before Next is not Skip.
        let ui = open(0);
        tab(&ui, Key::Backtab);
        assert_ne!(focus_name(&ui), button("Skip"), "Skip is not before Next");
    });
}

/// Skip comes last in the Tab order but is still drawn at the left edge of the footer, where it was.
#[test]
fn skip_is_still_drawn_at_the_left_edge_of_the_footer() {
    on_ui_thread(|| {
        let ui = open(0);
        let find = |name: &str| {
            ElementHandle::find_by_accessible_label(&ui, name)
                .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
                .unwrap_or_else(|| panic!("no {name} button"))
        };
        let (skip, next) = (find("Skip"), find("Next"));
        let (skip_x, next_x) = (skip.absolute_position().x, next.absolute_position().x);
        assert!(
            skip_x < 60.0,
            "Skip sits at the left edge, not at {skip_x} (Next is at {next_x})"
        );
        assert!(
            (skip.absolute_position().y - next.absolute_position().y).abs() < 1.0,
            "Skip and Next share a line"
        );
        assert!(
            skip_x + skip.size().width <= next_x,
            "Skip ends before Next starts: it is {} wide and would cover it",
            skip.size().width
        );
    });
}
