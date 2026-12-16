//! Measured palette strip in the Panel: its place and height, how many squares show at a given
//! width and the "+N more" text for the rest, and that a search or an empty palette hides it.
//! Squares are counted on a rendered frame (a run of the swatch colour along the strip's middle
//! line). Time never moves (the harness clock is frozen).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "pixel geometry of a test frame"
)]

use i_slint_backend_testing::ElementHandle;
use slint::{ModelRc, VecModel};
use snipdeck_ui::{
    PaletteSwatch, PanelWindow,
    testing::{Frame, Harness},
};

#[path = "support/panel_fixture.rs"]
mod fixture;

const MAGENTA: [u8; 3] = [0xFF, 0x00, 0xFF];
/// The palette-actions button kept at the strip's right end (Space.hit-min wide): the squares and
/// the "+N more" text share the rest.
const BUTTON: u32 = 24;

fn panel(width: u32, swatches: usize) -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, width, 900);
    fixture::populate(&h.component);
    fixture::set_rows(&h.component, fixture::sample_rows());
    set_swatches(&h, swatches);
    h
}

fn set_swatches(h: &Harness<PanelWindow>, n: usize) {
    let swatches: Vec<PaletteSwatch> = (0..n)
        .map(|_| PaletteSwatch {
            color: slint::Color::from_rgb_u8(0xFF, 0x00, 0xFF),
            tip: "".into(),
        })
        .collect();
    h.component
        .set_palette(ModelRc::new(VecModel::from(swatches)));
}

/// The strip's rectangle (x, y, width, height) in physical pixels, if it is in the tree.
fn strip(h: &Harness<PanelWindow>) -> Option<(f32, f32, f32, f32)> {
    ElementHandle::find_by_element_type_name(&h.component, "PaletteStrip")
        .next()
        .map(|e| {
            let p = e.absolute_position();
            let s = e.size();
            (p.x, p.y, s.width, s.height)
        })
}

/// The runs of the swatch colour along the middle of the strip, and whether anything else (the
/// "+N more" text) is drawn to the right of the last run.
fn squares(frame: &Frame, (left, top, width, height): (f32, f32, f32, f32)) -> (usize, bool) {
    let line = (top + height / 2.0).round() as u32;
    // The Panel draws a 1 px border on its right edge (x = 319 at 320 px): not the strip's.
    let right = (left + width).round() as u32 - 1 - BUTTON;
    let is_swatch = |px: [u8; 3]| px.iter().zip(MAGENTA).all(|(a, b)| a.abs_diff(b) <= 6);
    let mut runs = 0;
    let mut prev = false;
    let mut last_end = 0;
    for px in (left.round() as u32)..right.min(frame.width) {
        let on = is_swatch(frame.pixel(px, line));
        if on && !prev {
            runs += 1;
        }
        if on {
            last_end = px;
        }
        prev = on;
    }
    // The left padding is bare strip: the right edge may carry the Panel border.
    let bg = frame.pixel(left.round() as u32 + 2, line);
    let text_after = ((last_end + 4)..right.min(frame.width)).any(|px| {
        frame
            .pixel(px, line)
            .iter()
            .zip(bg)
            .any(|(a, b)| a.abs_diff(b) > 40)
    });
    (runs, text_after)
}

/// What is drawn along the strip's middle line right of the first 100 px, for a failure message:
/// each x where the pixel differs from the left padding, with its colour (first 12 found).
fn dump(frame: &Frame, (left, top, width, height): (f32, f32, f32, f32)) -> String {
    let line = (top + height / 2.0).round() as u32;
    let bg = frame.pixel(left.round() as u32 + 2, line);
    let found: Vec<String> = (100..((left + width).round() as u32).min(frame.width))
        .filter(|&px| {
            frame
                .pixel(px, line)
                .iter()
                .zip(bg)
                .any(|(a, b)| a.abs_diff(b) > 40)
        })
        .take(12)
        .map(|px| format!("x{px}={:?}", frame.pixel(px, line)))
        .collect();
    format!("strip {left},{top} {width}x{height}, line y{line}, bg {bg:?}, differing: {found:?}")
}

#[test]
fn a_palette_that_fits_shows_every_square_and_no_more_text() {
    let h = panel(320, 3);
    let f = h.render_settled();
    let r = strip(&h).expect("the strip is in the tree");
    assert!(
        (r.3 - 32.0).abs() < 0.5,
        "24 px squares and 8 px of padding: {r:?}"
    );
    assert!(r.0 + r.2 <= 320.0, "the strip stays inside the Panel");
    assert_eq!(squares(&f, r).0, 3);
    let (_, other) = squares(&f, r);
    assert!(
        !other,
        "nothing to say about colours left out: {}",
        dump(&f, r)
    );
}

#[test]
fn a_long_palette_shows_the_squares_that_fit_whole_then_the_count_left() {
    let h = panel(320, 40);
    let f = h.render_settled();
    let r = strip(&h).expect("strip");
    let (runs, text) = squares(&f, r);
    // 280 px inside the padding and the button holds 10 squares of 24 px and a 2 px gap; two
    // places go to the text.
    assert_eq!(runs, 8, "strip {r:?}");
    assert!(text, "the \"+31 more\" text is drawn after the squares");
    assert!(r.0 + r.2 <= 320.0);
}

#[test]
fn a_narrower_panel_shows_fewer_squares() {
    let h = panel(200, 10);
    let f = h.render_settled();
    let r = strip(&h).expect("strip");
    assert_eq!(
        squares(&f, r).0,
        4,
        "160 px beside the button holds 6, two go to the text"
    );
    assert!(squares(&f, r).1);
}

#[test]
fn the_strip_shows_only_while_the_palette_has_colours_and_no_search_runs() {
    let h = panel(320, 3);
    let _ = h.render_settled();
    assert!(strip(&h).is_some());
    h.component.set_query("abc".into());
    let _ = h.render_settled();
    assert!(strip(&h).is_none(), "a search hides the strip");
    h.component.set_query("".into());
    set_swatches(&h, 0);
    let _ = h.render_settled();
    assert!(strip(&h).is_none(), "an empty palette has no strip");
}
