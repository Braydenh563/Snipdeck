//! Trash rows: each row's title and preview are on their own lines, both visible, neither drawn
//! over the other (owner, Windows, 2026-12-08: "this text is overlaying sometimes the trash page").
//!
//! Measured from the rendered frame, not from the layout: each row's ink is split into text bands
//! (runs of pixel rows that differ from the row's background); a row must show exactly a title
//! band above a preview band with blank pixel rows between them. At every text size, so a row
//! that is too short for its two lines fails.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "pixel geometry of a test frame"
)]

use slint::ComponentHandle;
use snipdeck_ui::{
    ItemKind, MainRow, MainSection, MainWindow, SystemLook,
    testing::{Frame, Harness},
};

#[path = "support/main_fixture.rs"]
mod fixture;

/// The left edge of the row text: right of the sidebar (232 px, or a 48 px-per-scale rail when the
/// text is larger) and the 32 px type tile with its gaps.
fn text_x(scale: f32) -> u32 {
    let rail = if scale > 1.0 { 48.0 * scale } else { 232.0 };
    (rail + 56.0) as u32
}

/// The vertical runs of pixel rows in `y0..y1` that hold ink in `x0..x1`, as (top, bottom). Ink is
/// a pixel that differs from the one at `x0 - 4` in the same pixel row (the row's own background,
/// selected or not, in the gap between its tile and its text).
fn ink_bands(frame: &Frame, x0: u32, x1: u32, y0: u32, y1: u32) -> Vec<(u32, u32)> {
    let mut bands: Vec<(u32, u32)> = Vec::new();
    for y in y0..y1 {
        let background = frame.pixel(x0 - 4, y);
        let inked = (x0..x1).any(|x| {
            let p = frame.pixel(x, y);
            p.iter().zip(background).any(|(a, b)| a.abs_diff(b) > 40)
        });
        match bands.last_mut() {
            Some(last) if inked && last.1 + 1 == y => last.1 = y,
            _ if inked => bands.push((y, y)),
            _ => {}
        }
    }
    bands
}

fn trash_rows() -> Vec<MainRow> {
    vec![
        MainRow {
            selected: true,
            ..fixture::row(
                ItemKind::Text,
                "Test Colour Palatte  List",
                "Right-clicking the strip opens the palette menu and the colour list menu",
            )
        },
        fixture::row(
            ItemKind::Text,
            "Add reference screenshots",
            "Add reference screenshots of styled text in every look so the styles can be compared",
        ),
        fixture::row(
            ItemKind::Code,
            "Retry helper",
            "async fn retry<T>(f: impl Fn() -> T, n: usize) -> T",
        ),
    ]
}

#[test]
fn trash_rows_show_a_title_line_above_a_preview_line_at_every_text_size() {
    for (scale, dark) in [(1.0f32, false), (1.0, true), (1.5, false), (2.25, false)] {
        let h = Harness::new(MainWindow::new, 1040, 640);
        h.component.set_dark(dark);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        let _ = fixture::populate(&h.component);
        fixture::set_rows(&h.component, trash_rows());
        h.component.set_section(MainSection::Trash);
        h.component.set_selected_count(1);
        let frame = h.render_settled();

        let x0 = text_x(scale);
        // The list starts under the "Trash" heading; the action buttons of the selected row are
        // right of the middle.
        let list_top = (72.0 * scale + 12.0) as u32;
        let bands = ink_bands(&frame, x0, frame.width / 2, list_top, frame.height - 40);
        let mut rows_found = 0;
        // A row is two bands (title, preview): never one (missing line, overlaid lines), never more.
        assert!(
            bands.len() >= 6,
            "{scale}x dark={dark}: {} text bands for 3 rows with two lines each ({bands:?})",
            bands.len()
        );
        for pair in bands.chunks(2).take(3) {
            let [title, preview] = pair else {
                panic!("{scale}x: odd bands {bands:?}")
            };
            assert!(
                title.1 < preview.0,
                "{scale}x dark={dark}: the title {title:?} and the preview {preview:?} overlap"
            );
            assert!(
                title.1 - title.0 >= 6 && preview.1 - preview.0 >= 5,
                "{scale}x dark={dark}: a line is too thin to be text: {title:?} {preview:?}"
            );
            rows_found += 1;
        }
        assert_eq!(rows_found, 3);
    }
}
