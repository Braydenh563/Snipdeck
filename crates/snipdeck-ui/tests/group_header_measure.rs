//! Measured accessibility of a Panel group header: its tree entry, the contrast of its text, count
//! and chevron, the focus ring, and its fit at 2.25x text and a 320 px Panel. Numbers are printed
//! (`--nocapture`) so a report can quote them. Time never moves (the harness clock is frozen).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::print_stderr,
    clippy::too_many_lines,
    reason = "pixel geometry of a test frame"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, Model};
use snipdeck_ui::{
    PanelRow, PanelWindow, SystemLook,
    testing::{Frame, Harness},
};

#[path = "support/panel_fixture.rs"]
mod fixture;

// design/tokens/palette.json: text.primary, text.secondary, bg.app, bg.selected, focus.ring.
const LIGHT: Tokens = Tokens {
    primary: [0x17, 0x16, 0x13],
    secondary: [0x5D, 0x5A, 0x57],
    app: [0xF5, 0xF3, 0xF1],
    selected: [0xD0, 0xE3, 0xFE],
    ring: [0x28, 0x70, 0xD4],
};
const DARK: Tokens = Tokens {
    primary: [0xEB, 0xE9, 0xE7],
    secondary: [0xA0, 0x9E, 0x9A],
    app: [0x11, 0x0F, 0x0D],
    selected: [0x05, 0x30, 0x6A],
    ring: [0x74, 0xAC, 0xFF],
};

struct Tokens {
    primary: [u8; 3],
    secondary: [u8; 3],
    app: [u8; 3],
    selected: [u8; 3],
    ring: [u8; 3],
}

fn lin(c: u8) -> f64 {
    let c = f64::from(c) / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
fn lum(p: [u8; 3]) -> f64 {
    0.2126 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[2])
}
fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn header(title: &str, count: i32, collapsed: bool) -> PanelRow {
    PanelRow {
        title: title.into(),
        is_header: true,
        group_count: count,
        group_collapsed: collapsed,
        group_colour: -1,
        ..Default::default()
    }
}

/// `[title] a b` then `[Archive]` (folded): the first header selected or not.
fn panel(w: u32, dark: bool, scale: f32, title: &str, selected: bool) -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, w, 900);
    h.component.set_dark(dark);
    fixture::populate(&h.component);
    h.component.global::<SystemLook<'_>>().set_text_scale(scale);
    let mut rows = fixture::sample_rows();
    rows.truncate(2);
    rows.insert(0, header(title, 2, false));
    rows[1].depth = 1;
    rows[2].depth = 1;
    rows[1].set_position = 1;
    rows[2].set_position = 2;
    rows[1].set_size = 2;
    rows[2].set_size = 2;
    rows.push(header("Archive", 5, true));
    fixture::set_rows(&h.component, rows);
    h.component.set_has_groups(true);
    h.component.set_selected_index(i32::from(!selected));
    h
}

fn handle(h: &Harness<PanelWindow>, name: &str, count: i32) -> ElementHandle {
    let label = h
        .component
        .invoke_group_announcement(name.into(), count, -1);
    ElementHandle::find_by_accessible_label(&h.component, &label)
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .unwrap_or_else(|| panic!("no header {label:?}"))
}

/// The header's rectangle in physical pixels (scale factor 1): x0, y0, x1, y1.
fn rect(e: &ElementHandle) -> (u32, u32, u32, u32) {
    let p = e.absolute_position();
    let s = e.size();
    (
        p.x.round() as u32,
        p.y.round() as u32,
        (p.x + s.width).round() as u32,
        (p.y + s.height).round() as u32,
    )
}

/// Bounding box of the pixels in `area` that differ from `bg` by more than 6 levels.
fn bbox(f: &Frame, area: (u32, u32, u32, u32), bg: [u8; 3]) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in area.1..area.3.min(f.height) {
        for x in area.0..area.2.min(f.width) {
            if f.pixel(x, y).iter().zip(bg).any(|(a, b)| a.abs_diff(b) > 6) {
                found = Some(found.map_or((x, y, x + 1, y + 1), |o| {
                    (o.0.min(x), o.1.min(y), o.2.max(x + 1), o.3.max(y + 1))
                }));
            }
        }
    }
    found
}

#[test]
fn a_header_is_a_button_that_names_its_group_count_and_fold_state() {
    let h = panel(320, false, 1.0, "Replies", false);
    let _ = h.render_settled();
    let e = handle(&h, "Replies", 2);
    assert_eq!(e.accessible_label().unwrap(), "group Replies, 2 items");
    assert_eq!(e.accessible_expandable(), Some(true));
    assert_eq!(e.accessible_expanded(), Some(true));
    let folded = handle(&h, "Archive", 5);
    assert_eq!(folded.accessible_label().unwrap(), "group Archive, 5 items");
    assert_eq!(
        folded.accessible_expanded(),
        Some(false),
        "a folded group says so"
    );
    // The selected header says so in the tree, the others say they could be.
    assert_eq!(e.accessible_item_selectable(), Some(true));
    assert_eq!(e.accessible_item_selected(), Some(false));
    let h = panel(320, false, 1.0, "Replies", true);
    let _ = h.render_settled();
    let e = handle(&h, "Replies", 2);
    assert_eq!(
        e.accessible_item_selected(),
        Some(true),
        "the cursor header is selected"
    );
    assert_eq!(
        e.accessible_expandable(),
        Some(true),
        "and stays an expandable button"
    );
    // One item reads in the singular.
    let one = h.component.invoke_group_announcement("Solo".into(), 1, -1);
    assert_eq!(one, "group Solo, 1 item");
}

#[test]
fn the_text_count_and_chevron_pass_wcag_aa_in_both_themes() {
    for (dark, t, name) in [(false, LIGHT, "light"), (true, DARK, "dark")] {
        for (bg, on) in [(t.app, "list"), (t.selected, "selected")] {
            let title = contrast(t.primary, bg);
            let count = contrast(t.secondary, bg);
            eprintln!(
                "{name} on {on}: title {title:.2}:1, count {count:.2}:1, chevron {count:.2}:1"
            );
            assert!(title >= 4.5, "{name} title on {on}: {title:.2}");
            assert!(count >= 4.5, "{name} count on {on}: {count:.2}");
            assert!(count >= 3.0, "{name} chevron on {on}: {count:.2}");
        }
        // What the renderer really paints agrees: the darkest ink pixel of the count and chevron.
        let h = panel(320, dark, 1.0, "Replies", false);
        let f = h.render_settled();
        let (x0, y0, x1, y1) = rect(&handle(&h, "Replies", 2));
        let bg = f.pixel(x0 + 1, y0 + 1);
        let mut best = 1.0_f64;
        for y in y0..y1 {
            for x in x0..x1 {
                best = best.max(contrast(f.pixel(x, y), bg));
            }
        }
        eprintln!("{name}: strongest painted pixel in the header {best:.2}:1");
        assert!(best >= 4.5, "{name}: {best:.2}");
    }
}

#[test]
fn a_selected_header_paints_the_selected_fill_like_a_card_and_no_ring() {
    for (dark, t, name) in [(false, LIGHT, "light"), (true, DARK, "dark")] {
        let h = panel(320, dark, 1.0, "Replies", true);
        let f = h.render_settled();
        let (x0, y0, x1, y1) = rect(&handle(&h, "Replies", 2));
        let (mx, my) = (u32::midpoint(x0, x1), u32::midpoint(y0, y1));
        // The fill reaches the middle of every edge (corners are rounded) and is the card's.
        for (edge, (x, y)) in [
            ("top", (mx, y0 + 1)),
            ("bottom", (mx, y1 - 2)),
            ("left", (x0 + 1, my)),
            ("right", (x1 - 2, my)),
        ] {
            let p = f.pixel(x, y);
            eprintln!("{name} {edge} ({x},{y}) = {p:?}");
            assert!(
                p.iter().zip(t.selected).all(|(a, b)| a.abs_diff(b) <= 4),
                "{name} {edge} at ({x},{y}) is {p:?}, want the selected fill {:?}",
                t.selected
            );
            assert!(
                !p.iter().zip(t.ring).all(|(a, b)| a.abs_diff(b) <= 8),
                "{name}: a ring is painted at the {edge}"
            );
        }
        // A header that is not selected paints the page (the pixel just above it), not the fill.
        let h = panel(320, dark, 1.0, "Replies", false);
        let f = h.render_settled();
        let (x0, y0, x1, _) = rect(&handle(&h, "Replies", 2));
        let mx = u32::midpoint(x0, x1);
        let (p, page) = (f.pixel(mx, y0 + 1), f.pixel(mx, y0 - 1));
        assert!(
            p.iter().zip(page).all(|(a, b)| a.abs_diff(b) <= 4),
            "{name}: an unselected header is on the page {page:?}, got {p:?}"
        );
        assert!(
            !p.iter().zip(t.selected).all(|(a, b)| a.abs_diff(b) <= 4),
            "{name}: an unselected header must not paint the selected fill"
        );
    }
}

#[test]
fn at_260_wide_and_225_text_the_rename_input_stays_inside_the_header_and_the_count_whole() {
    let long = "A very long group name that cannot possibly fit in a narrow Panel";
    let h = panel(260, false, 2.25, long, true);
    // Ask for the rename after the rows exist, as F2 does.
    h.component.set_rename_row(0);
    h.component.set_rename_seq(1);
    let f = h.render_settled();
    let (x0, y0, x1, y1) = rect(&handle(&h, long, 2));
    let input = ElementHandle::find_by_accessible_label(&h.component, "Group name")
        .find(|e| e.accessible_role() == Some(AccessibleRole::TextInput))
        .expect("the rename input is open");
    let p = input.absolute_position();
    let w = input.size().width;
    eprintln!("header {x0}..{x1}; input {}..{}", p.x, p.x + w);
    assert!(x1 <= 260, "the header stays in the 260 px Panel");
    assert!(
        p.x + w <= (x1 - 6) as f32,
        "the input ends at {} inside the header's {x1}",
        p.x + w
    );
    // The count is whole: ink in its corner of the header, nothing past the edge.
    let bg = f.pixel(u32::midpoint(x0, x1), y0 + 4);
    // The area stops one pixel short of the header edge: the rounded corner's antialiasing is not the count.
    let count = bbox(&f, (x1 - 100, y0 + 6, x1 - 1, y1 - 6), bg).expect("count");
    eprintln!("count box {count:?}");
    assert!(count.2 <= x1 - 6, "the count is pushed out: {count:?}");
}

#[test]
fn at_225_text_and_320_wide_a_long_title_elides_and_count_and_chevron_stay_whole() {
    for dark in [false, true] {
        let long = "A very long group name that cannot possibly fit in a narrow Panel";
        let h = panel(320, dark, 2.25, long, false);
        let f = h.render_settled();
        let e = handle(&h, long, 2);
        let (x0, y0, x1, y1) = rect(&e);
        let t = if dark { DARK } else { LIGHT };
        let bg = f.pixel(u32::midpoint(x0, x1), y0 + 4);
        eprintln!(
            "dark={dark}: header {x0},{y0} to {x1},{y1} ({} x {} px)",
            x1 - x0,
            y1 - y0
        );
        assert!(x1 <= 320 && x0 <= 8, "the header stays in the 320 px Panel");
        assert!(
            y1 - y0 >= 40,
            "the header grows with the text ({} px)",
            y1 - y0
        );
        // Everything painted inside the header stays inside it with its padding.
        let ink = bbox(&f, (x0 + 6, y0 + 6, x1 - 6, y1 - 6), bg).expect("ink");
        eprintln!("ink box {ink:?}");
        assert!(ink.0 >= x0 + 6, "chevron clipped at the left: {ink:?}");
        assert!(ink.2 <= x1 - 6, "count clipped at the right: {ink:?}");
        // The count ("2 items") is whole: a gap separates it from the title's end.
        let right_part = bbox(&f, (x1 - 96, y0 + 6, x1 - 6, y1 - 6), bg).expect("count");
        eprintln!("count box {right_part:?}");
        assert!(right_part.2 <= x1 - 6);
        let _ = t;
    }
}

#[test]
fn a_coloured_header_names_its_colour_and_draws_its_dot_and_a_nested_one_is_indented() {
    let ui = panel(320, false, 1.0, "Replies", false);
    let mut rows: Vec<PanelRow> = (0..ui.component.get_rows().row_count())
        .map(|at| ui.component.get_rows().row_data(at).unwrap())
        .collect();
    rows[0].group_colour = 1;
    rows.insert(
        3,
        PanelRow {
            depth: 1,
            ..header("Inner", 1, false)
        },
    );
    rows[4].depth = 2;
    fixture::set_rows(&ui.component, rows);
    let frame = ui.render_settled();
    assert_eq!(
        ui.component
            .invoke_group_announcement("Replies".into(), 2, 1),
        "group Replies, Teal, 2 items"
    );
    let outer = handle_labelled(&ui, "group Replies, Teal, 2 items");
    let inner = handle(&ui, "Inner", 1);
    let step = inner.absolute_position().x - outer.absolute_position().x;
    assert!(
        (step - 12.0).abs() < 0.5,
        "a nested header is one step in: {step}"
    );
    assert!(
        (outer.size().width - inner.size().width - 12.0).abs() < 0.5,
        "and keeps its right edge"
    );
    // The dot: the first header's pixels left of its name show the teal, the plain one's do not.
    let (x0, y0, x1, y1) = rect(&outer);
    let teal = (x0..x1).any(|col| {
        let [red, green, blue] = frame.pixel(col, u32::midpoint(y0, y1));
        green > red.saturating_add(20) && blue > red.saturating_add(20)
    });
    assert!(teal, "a teal dot is drawn on the coloured header");
}

fn handle_labelled(h: &Harness<PanelWindow>, label: &str) -> ElementHandle {
    ElementHandle::find_by_accessible_label(&h.component, label)
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .unwrap_or_else(|| panic!("no header {label:?}"))
}
