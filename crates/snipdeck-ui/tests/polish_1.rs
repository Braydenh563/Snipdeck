//! Polish pass 1, measured on the rendered Panel: the high-contrast focus ring on a selected row (blind test 3, M14),
//! three pinned chips instead of "+1 more" (blind test 4, L2), and the board name kept whole before the "New" label
//! (blind test 4, L1). Time is never read.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::many_single_char_names,
    reason = "test code: a failure is a failed test; pixel sizes are tiny"
)]

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{ComponentHandle, ModelRc, VecModel};
use snipdeck_ui::{PanelWindow, SystemLook, testing::Harness};

#[path = "support/panel_fixture.rs"]
mod fixture;

/// `SystemLook` defaults: the "High Contrast Black" highlight colour.
const HC_HIGHLIGHT: [u8; 3] = [0x1A, 0xEB, 0xFF];

fn panel(width: u32, text_scale: f32) -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, width, 640);
    h.component
        .global::<SystemLook<'_>>()
        .set_text_scale(text_scale);
    fixture::populate(&h.component);
    h
}

fn settle(h: &Harness<PanelWindow>) -> snipdeck_ui::testing::Frame {
    h.advance(Duration::from_millis(300));
    h.component.window().request_redraw();
    h.render_settled()
}

fn all(
    h: &Harness<PanelWindow>,
    role: AccessibleRole,
    pred: impl Fn(&str) -> bool + 'static,
) -> Vec<ElementHandle> {
    ElementQuery::from_root(&h.component)
        .match_accessible_role(role)
        .match_predicate(move |e| e.accessible_label().is_some_and(|l| pred(l.as_str())))
        .find_all()
        .into_iter()
        .filter(|e| e.size().width > 0.0 && e.size().height > 0.0)
        .collect()
}

fn one(h: &Harness<PanelWindow>, role: AccessibleRole, label: &'static str) -> ElementHandle {
    let found = all(h, role, move |l| l == label);
    assert_eq!(found.len(), 1, "one {label}, found {}", found.len());
    found.into_iter().next().unwrap()
}

/// (x, y, width, height) in whole pixels.
fn bounds(e: &ElementHandle) -> (u32, u32, u32, u32) {
    let (p, s) = (e.absolute_position(), e.size());
    (
        p.x.round() as u32,
        p.y.round() as u32,
        s.width.round() as u32,
        s.height.round() as u32,
    )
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

/// M14: in high contrast a marked row is filled with the highlight. The focus ring on the keyboard row was the same
/// colour, so nothing told it from the other marked rows. Its top edge now contrasts 3:1 with the fill.
#[test]
fn hc_the_focus_ring_shows_on_a_marked_row() {
    let h = panel(360, 1.0);
    let ui = &h.component;
    ui.global::<SystemLook<'_>>().set_high_contrast(true);
    let mut rows = fixture::sample_rows();
    for r in &mut rows {
        r.marked = true;
    }
    let n = i32::try_from(rows.len()).unwrap();
    fixture::set_rows(ui, rows);
    ui.set_marked_count(n);
    ui.set_selected_index(1);
    let frame = settle(&h);

    let cards = all(&h, AccessibleRole::ListItem, |l| {
        l.starts_with("Thanks, received") || l.starts_with("Invoice reminder")
    });
    assert_eq!(cards.len(), 2, "the first two rows");
    let mut edges = Vec::new();
    for card in &cards {
        let (x, y, w, hgt) = bounds(card);
        // The middle of the row's inner field is the highlight: the row is drawn selected.
        assert_eq!(
            frame.pixel(x + w - 24, y + hgt - 6),
            HC_HIGHLIGHT,
            "a marked row is highlight-filled"
        );
        // Along the top edge, away from the rounded corners: the best contrast with the fill in the ring's 2 px.
        let best = (y..y + 2)
            .flat_map(|yy| (x + 40..x + w - 40).map(move |xx| (xx, yy)))
            .map(|(xx, yy)| contrast(frame.pixel(xx, yy), HC_HIGHLIGHT))
            .fold(1.0, f64::max);
        edges.push(best);
    }
    // Row 0 is marked but not the keyboard row: no ring. Row 1 is the keyboard row: a ring that shows.
    assert!(edges[0] < 3.0, "row 0 has no ring: {edges:?}");
    assert!(
        edges[1] >= 3.0,
        "the keyboard row's ring contrasts with the highlight fill: {edges:?}"
    );
}

fn chip_titles(h: &Harness<PanelWindow>) -> Vec<String> {
    let mut chips: Vec<(u32, String)> = all(h, AccessibleRole::Button, |_| true)
        .into_iter()
        .filter(|e| {
            e.accessible_description()
                .is_some_and(|d| d.starts_with("Pinned item"))
        })
        .map(|e| (bounds(&e).0, e.accessible_label().unwrap().to_string()))
        .collect();
    chips.sort();
    chips.into_iter().map(|c| c.1).collect()
}

fn more_buttons(h: &Harness<PanelWindow>) -> Vec<String> {
    all(h, AccessibleRole::Button, |l| {
        l.starts_with('+') && l.ends_with(" more")
    })
    .into_iter()
    .map(|e| e.accessible_label().unwrap().to_string())
    .collect()
}

/// L2: with exactly three pins "+1 more" hid one chip and took its room. Three chips show when each keeps a readable
/// width; four pins, or a Panel too narrow for the text size, keep two chips and the menu.
#[test]
fn three_pins_show_three_chips_when_they_fit() {
    // 320: the Panel's smallest width with a tab row. Each chip gets (320 - 12 - 12) / 3 = 98 px.
    let h = panel(320, 1.0);
    let _ = settle(&h);
    assert_eq!(
        chip_titles(&h),
        ["Thanks, received", "Home address", "Retry helper"]
    );
    assert!(more_buttons(&h).is_empty(), "{:?}", more_buttons(&h));
    // The chips sit left to right inside the strip, a gap apart, none past the right edge.
    let boxes: Vec<_> = ["Thanks, received", "Home address", "Retry helper"]
        .into_iter()
        .map(|t| bounds(&one(&h, AccessibleRole::Button, t)))
        .collect();
    for pair in boxes.windows(2) {
        assert!(pair[1].0 >= pair[0].0 + pair[0].2 + 4, "{boxes:?}");
        assert_eq!(pair[0].1, pair[1].1, "one row: {boxes:?}");
    }
    assert!(boxes[2].0 + boxes[2].2 <= 320 - 4, "{boxes:?}");
    assert!(boxes.iter().all(|b| b.2 >= 88), "readable chips: {boxes:?}");

    // Four pins: two chips and "+2 more", as before.
    h.component
        .set_pinned(ModelRc::new(VecModel::from(fixture::pinned_n(4))));
    let _ = settle(&h);
    assert_eq!(chip_titles(&h), ["Pinned 01", "Pinned 02"]);
    assert_eq!(more_buttons(&h), ["+2 more"]);
}

/// L2 at 225 % text in the same 320 px: three chips would keep three letters each, so the menu stays.
#[test]
fn three_pins_keep_the_menu_when_the_text_is_large() {
    let big = panel(320, 2.25);
    let _ = settle(&big);
    assert_eq!(chip_titles(&big).len(), 2);
    assert_eq!(more_buttons(&big), ["+1 more"]);
}

fn switcher_width(h: &Harness<PanelWindow>, label: &'static str) -> u32 {
    bounds(&one(h, AccessibleRole::Button, label)).2
}

fn new_width(h: &Harness<PanelWindow>) -> u32 {
    bounds(&one(h, AccessibleRole::Button, "New text item")).2
}

/// L1: "Default" read "Def…" in a 320 px Panel while "New" kept its label. At every width from the smallest to a wide
/// Panel the board picker is as wide as its whole name needs, or else the "New" label has already gone.
#[test]
fn the_board_name_is_whole_before_the_new_label_is_shown() {
    for scale in [1.0_f32, 1.25] {
        let wide = panel(700, scale);
        wide.component.set_board_name("Default".into());
        let _ = settle(&wide);
        let full = switcher_width(&wide, "Board: Default");
        let labelled = new_width(&wide);
        let mut label_seen_at = None;
        for width in (300..=420).step_by(4) {
            let w = (width as f32 * scale).round() as u32;
            let h = panel(w, scale);
            h.component.set_board_name("Default".into());
            let _ = settle(&h);
            let (sw, nw) = (switcher_width(&h, "Board: Default"), new_width(&h));
            assert!(
                sw >= full || nw < labelled,
                "at {w} px, text size {scale}: the picker is {sw} of {full} px while New keeps its label ({nw} px)"
            );
            if nw == labelled && label_seen_at.is_none() {
                label_seen_at = Some(w);
                assert!(sw >= full, "at {w}: {sw} of {full}");
            }
            // The header's last button stays inside the Panel.
            let close = bounds(&one(&h, AccessibleRole::Button, "Close panel"));
            assert!(close.0 + close.2 <= w, "at {w}: close {close:?}");
        }
        // The label is not given up for good: it is back within 40 px of where the name first fits beside it.
        let at = label_seen_at.expect("the label shows at some width up to 420 px per text size");
        assert!(
            at <= (372.0 * scale).round() as u32,
            "text size {scale}: the label first shows at {at}"
        );
    }
    // A short name at the default width keeps the label.
    let h = panel(360, 1.0);
    let _ = settle(&h);
    let wide = panel(700, 1.0);
    let _ = settle(&wide);
    assert_eq!(new_width(&h), new_width(&wide));
}
