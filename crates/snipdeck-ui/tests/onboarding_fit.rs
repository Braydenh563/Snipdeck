//! MAIN-55: the welcome window against the text scale. At the size it asks for, every control of every step is
//! inside the window; in a smaller window the Skip / Back / Next row is still inside (the content scrolls).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::panic,
    reason = "pixel geometry of a test frame"
)]

use i_slint_backend_testing::{AccessibleRole, ElementQuery};
use slint::ComponentHandle;
use snipdeck_ui::{OnboardingWindow, SystemLook, testing::Harness};

#[path = "support/editor_fixture.rs"]
mod editor;

fn window(size: (u32, u32), scale: f32, step: i32) -> Harness<OnboardingWindow> {
    let h = Harness::new(OnboardingWindow::new, size.0, size.1);
    h.component.global::<SystemLook<'_>>().set_text_scale(scale);
    editor::onboarding(&h.component, step);
    let _ = h.render_settled();
    h
}

fn boxes(h: &Harness<OnboardingWindow>) -> Vec<(String, f32, f32, f32, f32)> {
    ElementQuery::from_root(&h.component)
        .match_descendants()
        .find_all()
        .into_iter()
        .filter(|e| {
            matches!(
                e.accessible_role(),
                Some(AccessibleRole::Button | AccessibleRole::Checkbox | AccessibleRole::Switch)
            )
        })
        .map(|e| {
            let (p, s) = (e.absolute_position(), e.size());
            (
                e.accessible_label()
                    .map(|l| l.to_string())
                    .unwrap_or_default(),
                p.x,
                p.y,
                s.width,
                s.height,
            )
        })
        .filter(|b| b.3 > 0.0)
        .collect()
}

fn outside(h: &Harness<OnboardingWindow>, size: (u32, u32), only: &[&str]) -> Vec<String> {
    boxes(h)
        .into_iter()
        .filter(|b| only.is_empty() || only.contains(&b.0.as_str()))
        .filter(|b| {
            b.1 < -0.5
                || b.2 < -0.5
                || b.1 + b.3 > size.0 as f32 + 0.5
                || b.2 + b.4 > size.1 as f32 + 0.5
        })
        .map(|b| {
            format!(
                "{:?} x {:.0}..{:.0} y {:.0}..{:.0} of {}x{}",
                b.0,
                b.1,
                b.1 + b.3,
                b.2,
                b.2 + b.4,
                size.0,
                size.1
            )
        })
        .collect()
}

#[test]
fn the_welcome_window_fits_its_content_at_every_text_scale() {
    let mut problems = Vec::new();
    for scale in [1.0_f32, 1.5, 2.25] {
        for step in 0..4 {
            // The size the window asks for at this scale, read from a probe window of the same scale.
            let probe = window((560, 540), scale, step);
            let want = (
                probe.component.get_wanted_width().ceil() as u32,
                probe.component.get_wanted_height().ceil() as u32,
            );
            drop(probe);
            let h = window(want, scale, step);
            for p in outside(&h, want, &[]) {
                problems.push(format!("scale {scale} step {step} at the wanted size: {p}"));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

#[test]
fn the_welcome_buttons_stay_in_a_small_window_at_every_text_scale() {
    let mut problems = Vec::new();
    for scale in [1.0_f32, 1.5, 2.25] {
        for size in [(560_u32, 520_u32), (720, 620)] {
            for step in 0..4 {
                let h = window(size, scale, step);
                for p in outside(&h, size, &["Skip", "Back", "Next", "Get started"]) {
                    problems.push(format!("scale {scale} step {step}: {p}"));
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// Blind test 1, M21: at 225 % the welcome window opened 1175px tall with 580px of it blank: its wanted height was
/// read while the window still had another width, where the text wraps more. The host sizes it as here: once to
/// take the wanted width, then to the height wanted at that width. The first step (the one it opens at) then has no
/// blank band above the buttons taller than 120px.
#[test]
fn the_welcome_window_asks_for_no_more_height_than_its_content() {
    let mut problems = Vec::new();
    for scale in [1.0_f32, 1.5, 2.25] {
        let h = window((560, 540), scale, 0);
        let wanted = || {
            (
                h.component.get_wanted_width(),
                h.component.get_wanted_height(),
            )
        };
        let first = wanted();
        h.component
            .window()
            .set_size(slint::LogicalSize::new(first.0, first.1));
        let size = wanted();
        h.component
            .window()
            .set_size(slint::LogicalSize::new(size.0, size.1));
        h.component.window().request_redraw();
        let _ = h.render_settled();
        let foot = boxes(&h)
            .into_iter()
            .filter(|b| ["Skip", "Back", "Next", "Get started"].contains(&b.0.as_str()))
            .map(|b| b.2)
            .fold(f32::MAX, f32::min);
        h.component.window().request_redraw();
        let frame = h.render_settled();
        let blank = |y: u32| (0..frame.width).all(|x| frame.pixel(x, y) == frame.pixel(0, y));
        let (mut run, mut longest) = (0_u32, 0_u32);
        for y in 0..(foot as u32).min(frame.height) {
            run = if blank(y) { run + 1 } else { 0 };
            longest = longest.max(run);
        }
        if longest > 120 {
            problems.push(format!(
                "scale {scale} at {size:?}: {longest}px blank above the buttons"
            ));
        }
    }
    assert_eq!(problems.len(), 0, "{}", problems.join("\n"));
}

/// Blind test 2, L3: the two choices of "Where the Panel sits" were 119 and 368 px wide (each as wide as its hint).
/// They share the row equally at every text scale.
#[test]
fn the_panel_choices_are_equally_wide() {
    for scale in [1.0_f32, 1.5, 2.25] {
        let h = window((560, 540), scale, 2);
        let width = |label: &str| {
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(&h.component, label)
                .find(|e| e.accessible_role() == Some(AccessibleRole::RadioButton))
                .unwrap_or_else(|| panic!("{label} at {scale}"))
                .size()
                .width
        };
        let (floating, docked) = (width("Floating"), width("Docked to the right"));
        assert!(
            (floating - docked).abs() <= 1.0,
            "at {scale}: Floating is {floating} px, Docked {docked} px"
        );
    }
}

/// Blind 4 M4: a "?" Help button in the welcome window shows its tip (the window had no tooltip layer).
#[test]
fn a_welcome_help_button_shows_its_tip() {
    use slint::platform::{PointerEventButton, WindowEvent};
    let mut tried = 0;
    let mut shown = 0;
    for step in 0..4 {
        let h = window((900, 900), 1.0, step);
        let Some(b) = boxes(&h).into_iter().find(|b| b.0.starts_with("Help:")) else {
            continue;
        };
        tried += 1;
        let position = slint::LogicalPosition::new(b.1 + b.3 / 2.0, b.2 + b.4 / 2.0);
        let w = h.component.window();
        w.dispatch_event(WindowEvent::PointerMoved { position });
        w.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        w.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
        h.advance(std::time::Duration::from_millis(800));
        let _ = h.render_settled();
        h.advance(std::time::Duration::from_millis(200));
        let _ = h.render_settled();
        if !ElementQuery::from_root(&h.component)
            .match_inherits("Tooltip")
            .find_all()
            .is_empty()
        {
            shown += 1;
        }
    }
    assert!(tried > 0, "no Help button found on any step");
    assert_eq!(tried, shown, "a Help button showed no tip");
}

/// Blind test 5, L5 and L15: at 225 % the question "Also keep what I copy?" sat below the fold of the first step, and
/// the 4 px focus ring of its Yes / No control was cut at the sides by the scrolled area.
#[test]
fn the_recent_question_is_on_screen_with_room_for_its_focus_ring() {
    let mut problems = Vec::new();
    for scale in [1.0_f32, 1.5, 2.25] {
        let probe = window((560, 540), scale, 0);
        let want = (
            probe.component.get_wanted_width().ceil() as u32,
            probe.component.get_wanted_height().ceil() as u32,
        );
        drop(probe);
        let h = window(want, scale, 0);
        let find = |id: &str| {
            ElementQuery::from_root(&h.component)
                .match_id(id)
                .find_first()
                .unwrap_or_else(|| panic!("{id}"))
        };
        let view = find("OnboardingWindow::steps-scroll");
        let question = find("OnboardingWindow::keep-recent");
        let (v, vs) = (view.absolute_position(), view.size());
        let (q, qs) = (question.absolute_position(), question.size());
        // The ring is drawn 4 px outside the control.
        for (what, short) in [
            ("left", (q.x - 4.0) - v.x),
            ("top", (q.y - 4.0) - v.y),
            ("right", (v.x + vs.width) - (q.x + qs.width + 4.0)),
            ("bottom", (v.y + vs.height) - (q.y + qs.height + 4.0)),
        ] {
            if short < -0.5 {
                problems.push(format!("scale {scale}: {what} cut by {}", -short));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:?}");
}

/// A 1080p laptop at 150 % has a work area of 1280 by 672 px: at 225 % text the window is cut to that, and the
/// question on the first step is still on screen without scrolling.
#[test]
fn the_recent_question_is_on_screen_in_a_laptops_height_at_225_percent() {
    let probe = window((560, 540), 2.25, 0);
    let want = probe.component.get_wanted_width().ceil() as u32;
    drop(probe);
    let size = (want.min(1280), 672);
    let h = window(size, 2.25, 0);
    let find = |id: &str| {
        ElementQuery::from_root(&h.component)
            .match_id(id)
            .find_first()
            .unwrap_or_else(|| panic!("{id}"))
    };
    let view = find("OnboardingWindow::steps-scroll");
    let question = find("OnboardingWindow::keep-recent");
    let (top, bottom) = (
        view.absolute_position().y,
        view.absolute_position().y + view.size().height,
    );
    let (q, qs) = (question.absolute_position(), question.size());
    assert!(
        q.y >= top && q.y + qs.height + 4.0 <= bottom,
        "at {size:?}: the question is at {}..{}, the view at {top}..{bottom}",
        q.y,
        q.y + qs.height
    );
}
