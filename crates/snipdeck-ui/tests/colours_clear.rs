//! The Colours tab's bulk actions (owner playtest 2026-12-20, #17): "Clear" beside Recently used and "Remove all"
//! beside Saved. Each is there only when its section has colours, sits inside the Panel and reports its click. Time
//! is never read.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::Cell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{ComponentHandle, ModelRc, VecModel};
use snipdeck_ui::{ColourState, ColourSwatch, PanelWindow, testing::Harness};

#[path = "support/panel_fixture.rs"]
mod fixture;

const WIDTH: u32 = 260;

fn open() -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, WIDTH, 900);
    fixture::populate(&h.component);
    h.component.set_colours_available(true);
    h.component.invoke_open_colours();
    h
}

fn swatches(n: u8) -> ModelRc<ColourSwatch> {
    let chips: Vec<ColourSwatch> = (0..n)
        .map(|i| ColourSwatch {
            color: slint::Color::from_rgb_u8(i * 20, 80, 200),
            hex: format!("#{:02x}50c8", i * 20).into(),
            label: format!("#{:02x}50c8", i * 20).into(),
            translucent: false,
        })
        .collect();
    ModelRc::new(VecModel::from(chips))
}

fn buttons(h: &Harness<PanelWindow>, label: &'static str) -> Vec<ElementHandle> {
    ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::Button)
        .match_predicate(move |e| e.accessible_label().as_deref() == Some(label))
        .find_all()
}

#[test]
fn clear_and_remove_all_show_only_with_colours_fit_the_panel_and_report_their_click() {
    let h = open();
    let state = h.component.global::<ColourState<'_>>();
    let _ = h.render_settled();
    assert_eq!(buttons(&h, "Clear").len(), 0, "no recents: no Clear");
    assert_eq!(buttons(&h, "Remove all").len(), 0, "nothing saved: no Remove all");

    state.set_recents(swatches(3));
    state.set_saved(swatches(2));
    let (cleared, removed) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let c = Rc::clone(&cleared);
    state.on_recents_cleared(move || c.set(c.get() + 1));
    let r = Rc::clone(&removed);
    state.on_saved_cleared(move || r.set(r.get() + 1));
    let _ = h.render_settled();

    for (label, tip) in [
        ("Clear", "Clear the recently used colours"),
        (
            "Remove all",
            "Move every colour in the Saved colours list to the Trash",
        ),
    ] {
        let found = buttons(&h, label);
        assert_eq!(found.len(), 1, "one {label}");
        let b = &found[0];
        let (at, size) = (b.absolute_position(), b.size());
        assert!(
            at.x >= 0.0 && at.x + size.width <= WIDTH as f32 && size.height >= 24.0,
            "{label} lies in the Panel and is 24px tall or more: {at:?} {size:?}"
        );
        assert_eq!(b.accessible_description().as_deref(), Some(tip), "{label}");
        b.invoke_accessible_default_action();
    }
    assert_eq!((cleared.get(), removed.get()), (1, 1));
}
