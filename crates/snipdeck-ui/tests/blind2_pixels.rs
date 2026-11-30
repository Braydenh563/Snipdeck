//! Blind user test 2 (`.claude/audit/blind2.md`), measured on fixed-position probes
//! (`ui/gallery/blind2_probe.slint`): H5 (the search match in a card title is drawn over the title's own letters, not
//! a letter off).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "test helpers: a failure here is a failed test"
)]

use std::time::Duration;

use slint::ComponentHandle;
use snipdeck_ui::{
    Blind2Probe, ItemCardVariant, SystemLook,
    testing::{Frame, Harness},
};

const W: u32 = 480;
const H: u32 = 200;

fn dark(p: [u8; 3]) -> bool {
    u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 3 * 110
}

fn frame(h: &Harness<Blind2Probe>) -> Frame {
    h.advance(Duration::from_millis(50));
    h.component.window().request_redraw();
    h.render_settled()
}

/// The columns (and rows) where two frames differ: the mark's span.
fn diff_box(a: &Frame, b: &Frame) -> Option<(u32, u32, u32, u32)> {
    let mut bx: Option<(u32, u32, u32, u32)> = None;
    for y in 0..H {
        for x in 0..W {
            if a.pixel(x, y) != b.pixel(x, y) {
                bx = Some(bx.map_or((x, x, y, y), |(x0, x1, y0, y1)| {
                    (x0.min(x), x1.max(x), y0.min(y), y1.max(y))
                }));
            }
        }
    }
    bx
}

/// Dark-pixel count per column over rows `y0..=y1`.
fn ink(f: &Frame, x0: u32, x1: u32, y0: u32, y1: u32) -> Vec<i32> {
    (x0..=x1)
        .map(|x| (y0..=y1).filter(|&y| dark(f.pixel(x, y))).count() as i32)
        .collect()
}

/// H5: "invoice" on "Invoice reminder" drew as "I" + a marked "Invoice"; "for (int" as "ffor". The letters drawn on
/// the mark must sit exactly on the title's letters, in every variant and at every text size.
#[test]
fn the_title_mark_redraws_the_match_on_the_titles_own_letters() {
    let h = Harness::new(Blind2Probe::new, W, H);
    let mut failures = Vec::new();
    for scale in [1.0_f32, 1.25, 2.25] {
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        for variant in [ItemCardVariant::Compact, ItemCardVariant::Comfortable] {
            h.component.set_variant(variant);
            for (title, before, found) in [
                ("Invoice reminder", "", "Invoice"),
                ("Meeting follow-up", "", "Meeting"),
                ("for (int i = 0; i < n; i++)", "", "for"),
                ("Browser Extension notes", "Browser ", "Extension"),
            ] {
                h.component.set_card_title(title.into());
                h.component.set_mark_before("".into());
                h.component.set_mark("".into());
                let plain = frame(&h);
                h.component.set_mark_before(before.into());
                h.component.set_mark(found.into());
                let marked = frame(&h);
                let Some((x0, x1, y0, y1)) = diff_box(&plain, &marked) else {
                    failures.push(format!("{scale} {variant:?} {title}: no mark drawn"));
                    continue;
                };
                let a = ink(&plain, x0, x1, y0, y1);
                let b = ink(&marked, x0, x1, y0, y1);
                let score = |s: i32| -> i32 {
                    (0..a.len() as i32)
                        .filter_map(|i| {
                            let j = i + s;
                            (j >= 0 && (j as usize) < b.len())
                                .then(|| (a[i as usize] - b[j as usize]).abs())
                        })
                        .sum()
                };
                let best = (-12..=12).min_by_key(|&s| (score(s), s.abs())).unwrap();
                if best != 0 {
                    eprintln!("{title} {scale} {variant:?}\n a={a:?}\n b={b:?}");
                    failures.push(format!(
                        "{scale} {variant:?} {title}: the marked letters are {best} px off (span {x0}..{x1})"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

fn luminance(p: [u8; 3]) -> f64 {
    let lin = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The best contrast of any pixel in the box against `fill`.
fn best_contrast(f: &Frame, (x0, x1): (u32, u32), (y0, y1): (u32, u32), fill: [u8; 3]) -> f64 {
    (x0..x1)
        .flat_map(|x| (y0..y1).map(move |y| (x, y)))
        .map(|(x, y)| contrast(f.pixel(x, y), fill))
        .fold(1.0, f64::max)
}

/// M20: in the dark theme a disabled Undo or Redo was 2.31:1 and the selected sidebar row about 1.4:1 against the
/// sidebar (blind test 1, M22 was fixed for the light theme only). The glyph of a disabled button and the mark of a
/// selected row reach 3:1 in both themes.
#[test]
fn disabled_buttons_and_the_selected_sidebar_row_reach_3_to_1_in_both_themes() {
    let h = Harness::new(Blind2Probe::new, W, H);
    for dark in [false, true] {
        h.component.set_dark(dark);
        let f = frame(&h);
        let app = f.pixel(4, 190);
        let surface = f.pixel(66, 114);
        let sidebar = f.pixel(244, 114);
        let undo = best_contrast(&f, (16, 48), (120, 152), app);
        let redo = best_contrast(&f, (72, 104), (120, 152), surface);
        let row = best_contrast(&f, (256, 262), (130, 160), sidebar);
        assert!(
            undo >= 3.0 && redo >= 3.0,
            "dark {dark}: a disabled glyph is {undo:.2}:1 on the app fill, {redo:.2}:1 on the surface"
        );
        assert!(
            row >= 3.0,
            "dark {dark}: the selected row's left mark is {row:.2}:1 against the sidebar"
        );
    }
}
