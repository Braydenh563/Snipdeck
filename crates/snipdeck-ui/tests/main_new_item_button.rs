//! Playtest (owner, 2026-12-20, "Main toolbar +"): the "New item" button of the Main toolbar is as tall as the
//! Detail-pane toggle beside it (the toolbar's control height), centred on the same line, and once the bar is
//! tight (an icon alone) it is a square of that side, like the view-mode buttons. Measured at 100%, 150% and
//! 225% Windows text size. Sizes are logical pixels.

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "pixel geometry of a test frame"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::ComponentHandle;
use snipdeck_ui::{MainSection, MainWindow, SystemLook, testing::Harness};

#[path = "support/main_fixture.rs"]
mod fixture;
#[path = "support/mod.rs"]
mod support;

const SCALES: [f32; 3] = [1.0, 1.5, 2.25];

fn window(width: u32, scale: f32) -> Harness<MainWindow> {
    let probe = Harness::new(MainWindow::new, width, 600);
    probe
        .component
        .global::<SystemLook<'_>>()
        .set_text_scale(scale);
    let _ = probe.render_settled();
    let (mw, mh) = (probe.component.get_min_w(), probe.component.get_min_h());
    drop(probe);
    let h = Harness::new(
        MainWindow::new,
        width.max(mw.ceil() as u32),
        (600.0_f32.max(mh.ceil())) as u32,
    );
    h.component.global::<SystemLook<'_>>().set_text_scale(scale);
    let _ = fixture::populate(&h.component);
    fixture::set_rows(&h.component, fixture::sample_rows());
    h.component.set_section(MainSection::List);
    h.component.set_section_index(1);
    let _ = h.render_settled();
    h
}

fn button(h: &Harness<MainWindow>, name: &str) -> ElementHandle {
    ElementQuery::from_root(&h.component)
        .match_predicate(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().as_deref() == Some(name) && e.size().width > 0.5)
        .unwrap_or_else(|| panic!("no button named {name}"))
}

fn rect(e: &ElementHandle) -> (f32, f32, f32, f32) {
    let (p, s) = (e.absolute_position(), e.size());
    (p.x, p.y, s.width, s.height)
}

#[test]
fn new_item_is_as_tall_as_the_toolbar_controls_and_on_their_line() {
    for scale in SCALES {
        let h = window(1100, scale);
        let new = rect(&button(&h, "New item"));
        let detail = rect(&button(&h, "Detail pane"));
        assert!(
            (new.3 - detail.3).abs() <= 0.5,
            "at {scale}: New item is {} tall, the Detail toggle {}",
            new.3,
            detail.3
        );
        let (cn, cd) = (new.1 + new.3 / 2.0, detail.1 + detail.3 / 2.0);
        assert!(
            (cn - cd).abs() <= 0.5,
            "at {scale}: New item is centred at y {cn}, the Detail toggle at {cd}"
        );
    }
}

#[test]
fn new_item_is_a_square_of_the_control_side_when_the_bar_is_tight() {
    for scale in SCALES {
        // The narrowest window: the bar has little room, so New item is an icon alone.
        let h = window(480, scale);
        let new = rect(&button(&h, "New item"));
        let detail = rect(&button(&h, "Detail pane"));
        assert!(
            (new.2 - new.3).abs() <= 0.5,
            "at {scale}: tight New item is {} x {}, not square",
            new.2,
            new.3
        );
        assert!(
            (new.3 - detail.3).abs() <= 0.5,
            "at {scale}: tight New item side {} vs the Detail toggle {}",
            new.3,
            detail.3
        );
    }
}
