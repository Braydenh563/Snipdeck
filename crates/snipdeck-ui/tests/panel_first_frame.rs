//! The Panel opened in Colours from the Main window ("Open in Colours") draws all of its content
//! in its first frame, with no click: tabs, the colour area and the footer are all there, not a
//! blank rectangle with a caret (owner, Windows, 2026-12-08). Windows can still throw a frame away
//! (see `snipdeck_app::repaint`: a show owes its first frames drawn whole); this holds the part
//! that is ours: what the first frame contains.

#![allow(clippy::expect_used, reason = "test code: a failure is a failed test")]

use slint::ComponentHandle;
use snipdeck_ui::{
    ColourState, PanelWindow, damage,
    testing::{Frame, Harness},
};

#[path = "support/panel_fixture.rs"]
mod fixture;

/// Pixels in rows `y0..y1` that differ from the most common colour of the whole frame.
fn ink(frame: &Frame, y0: u32, y1: u32) -> usize {
    let background = frame.pixel(2, frame.height / 2);
    (y0..y1)
        .flat_map(|y| (0..frame.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = frame.pixel(x, y);
            p.iter().zip(background).any(|(a, b)| a.abs_diff(b) > 24)
        })
        .count()
}

fn opened_in_colours() -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, 360, 900);
    let ui = &h.component;
    fixture::populate(ui);
    ui.set_colours_available(true);
    ui.global::<ColourState<'_>>()
        .set_eyedropper_available(true);
    // The order of `Effect::ShowPanel`, `Effect::ShowColours`: the tab opens in the same turn as the show.
    ui.invoke_open_colours();
    damage::whole_window(ui.window());
    h
}

#[test]
fn the_first_frame_after_open_in_colours_has_content_in_every_part_of_the_panel() {
    let h = opened_in_colours();
    let frame = h.render();
    let third = frame.height / 3;
    for (name, y0) in [("top", 0), ("middle", third), ("bottom", 2 * third)] {
        let found = ink(&frame, y0, y0 + third);
        assert!(
            found > 400,
            "the {name} third of the first frame is nearly blank ({found} px of ink)"
        );
    }
}

#[test]
fn the_first_frame_is_drawn_whole_so_a_kept_buffer_holds_all_of_it() {
    let h = opened_in_colours();
    assert_eq!(
        h.damaged_area(),
        Some(360 * 900),
        "the first presented frame covers the whole window"
    );
}
