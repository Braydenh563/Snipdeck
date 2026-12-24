//! The Colours tab's small alignments, measured: the Picker disclosure's chevron against its label (pixels), and
//! the "other colour" row's swap and eyedropper buttons against the field (boxes). Time is never read.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test code: a failure is a failed test; pixel sizes are tiny"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::ComponentHandle;
use snipdeck_ui::{
    ColourState, PanelWindow,
    testing::{Frame, Harness},
};

#[path = "support/panel_fixture.rs"]
mod fixture;

fn open() -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, 360, 900);
    let ui = &h.component;
    fixture::populate(ui);
    ui.set_colours_available(true);
    ui.global::<ColourState<'_>>()
        .set_eyedropper_available(true);
    ui.invoke_open_colours();
    h
}

fn by_label(h: &Harness<PanelWindow>, label: &'static str, role: AccessibleRole) -> ElementHandle {
    ElementQuery::from_root(&h.component)
        .match_accessible_role(role)
        .match_predicate(move |e| e.accessible_label().as_deref() == Some(label))
        .find_all()
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no {label}"))
}

/// The vertical middle of the pixels that differ from `bg` in the columns `xs`, rows `ys`.
fn ink_middle(f: &Frame, bg: [u8; 3], xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) -> f32 {
    let (mut lo, mut hi) = (u32::MAX, 0);
    for y in ys {
        for x in xs.clone() {
            let p = f.pixel(x, y);
            let d: i32 = (0..3)
                .map(|i| (i32::from(p[i]) - i32::from(bg[i])).abs())
                .sum();
            if d > 60 {
                lo = lo.min(y);
                hi = hi.max(y);
            }
        }
    }
    assert!(lo <= hi, "no ink found");
    f32::from(u16::try_from(lo + hi + 1).expect("a small row number")) / 2.0
}

#[test]
fn the_picker_chevron_and_label_share_a_centre() {
    let h = open();
    let f = h.render_settled();
    let b = by_label(&h, "Picker", AccessibleRole::Button);
    let (at, size) = (b.absolute_position(), b.size());
    let (x0, y0) = (at.x as u32, at.y as u32);
    let bg = f.pixel(x0 + size.width as u32 - 2, y0 + 2);
    let ys = y0..y0 + size.height as u32;
    let icon = ink_middle(&f, bg, x0 + 3..x0 + 20, ys.clone());
    let label = ink_middle(&f, bg, x0 + 24..x0 + 60, ys);
    assert!(
        (icon - label).abs() <= 1.5,
        "chevron centre {icon}, label centre {label}"
    );
}

#[test]
fn the_swap_and_eyedropper_buttons_share_a_row_centred_on_the_field() {
    let h = open();
    let _ = h.render_settled();
    let swap = by_label(&h, "Swap the two colours", AccessibleRole::Button);
    let drop = by_label(
        &h,
        "Pick the other colour from the screen",
        AccessibleRole::Button,
    );
    let field = by_label(&h, "Other colour", AccessibleRole::TextInput);
    let mid = |e: &ElementHandle| e.absolute_position().y + e.size().height / 2.0;
    assert!(
        (mid(&swap) - mid(&drop)).abs() < 0.5,
        "one row: {} vs {}",
        mid(&swap),
        mid(&drop)
    );
    assert!(
        drop.absolute_position().x >= swap.absolute_position().x + swap.size().width,
        "the eyedropper is to the right of the swap"
    );
    assert!(
        (mid(&swap) - mid(&field)).abs() <= 1.5,
        "buttons {} vs field {}",
        mid(&swap),
        mid(&field)
    );
}
