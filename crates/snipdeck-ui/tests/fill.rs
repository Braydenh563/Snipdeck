//! Screenshot tests for the Template fill form (light, dark, 225% text, required fields flagged, long labels and
//! values, a single field), plus pixel measurements of its layout.
//!
//! Goldens: `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test fill`, then look at every PNG.
//! Goldens use only glyphs IBM Plex has (no CJK, no U+21B5: system fallback fonts differ per machine); the pixel
//! assertions below do not depend on glyph shapes.

use slint::{ComponentHandle, LogicalSize};
use snipdeck_ui::{
    SystemLook, TemplateFillWindow,
    testing::{Frame, Harness, assert_golden},
};

#[path = "support/fill_fixture.rs"]
mod fixture;

// Palette values from design/tokens/palette.json.
const OVERLAY_LIGHT: [u8; 3] = [0xFB, 0xFA, 0xF7];
const OVERLAY_DARK: [u8; 3] = [0x20, 0x1E, 0x1B];
const SUNKEN_LIGHT: [u8; 3] = [0xEB, 0xE9, 0xE7];
const BORDER_SUBTLE_LIGHT: [u8; 3] = [0xDE, 0xDC, 0xD8];
const BORDER_DEFAULT_LIGHT: [u8; 3] = [0xC6, 0xC4, 0xC0];
const BORDER_DEFAULT_DARK: [u8; 3] = [0x2D, 0x2B, 0x28];
const INK_LIGHT: [u8; 3] = [0x17, 0x16, 0x13];
const DANGER_LIGHT: [u8; 3] = [0xAA, 0x1E, 0x25];

const WIDTH: u32 = 440;
const WIDTH_F: f32 = 440.0;

fn form(width: u32, dark: bool) -> Harness<TemplateFillWindow> {
    let h = Harness::new(TemplateFillWindow::new, width, 1400);
    h.component.set_dark(dark);
    fixture::populate(&h.component);
    h
}

/// Sizes the window to its content, as the host does, and renders it.
fn render(h: &Harness<TemplateFillWindow>) -> Frame {
    h.component.window().request_redraw();
    let _ = h.render_settled();
    let height = h.component.get_content_height();
    let window = h.component.window();
    let width = window.size().to_logical(window.scale_factor()).width;
    window.set_size(LogicalSize::new(width, height));
    h.component.window().request_redraw();
    h.render_settled()
}

/// The last column of row `y` that is not the window fill, the window's own 1 px border aside.
#[allow(
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test code: a failure is a failed test; pixel rows are small"
)]
fn right_edge(f: &Frame, y: u32, bg: [u8; 3]) -> u32 {
    (0..WIDTH - 1)
        .rev()
        .find(|&x| f.pixel(x, y) != bg)
        .expect("something is drawn on the row")
}

/// The preview box ends on the same column as the fields above it, not 12 px further right in the scrollbar gutter.
#[allow(
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test code: a failure is a failed test; pixel rows are small"
)]
#[test]
fn the_preview_ends_where_the_fields_end() {
    use i_slint_backend_testing::{AccessibleRole, ElementQuery};
    let h = form(WIDTH, false);
    let f = render(&h);
    let middle = |role: AccessibleRole, label: &'static str| {
        let e = ElementQuery::from_root(&h.component)
            .match_accessible_role(role)
            .match_predicate(move |e| e.accessible_label().as_deref() == Some(label))
            .find_first()
            .unwrap_or_else(|| panic!("no {label}"));
        (e.absolute_position().y + e.size().height / 2.0) as u32
    };
    let field = right_edge(
        &f,
        middle(AccessibleRole::TextInput, "Number, Required"),
        OVERLAY_LIGHT,
    );
    let preview = right_edge(
        &f,
        middle(AccessibleRole::Groupbox, "Preview"),
        OVERLAY_LIGHT,
    );
    assert_eq!(
        preview, field,
        "the preview's right edge against the Number field's"
    );
    assert_eq!(
        WIDTH - 1 - field,
        16 + 12,
        "the fields keep the 16 px padding and the 12 px gutter"
    );
}

#[test]
fn fill_light() {
    assert_golden("fill-light", &render(&form(WIDTH, false)));
}

#[test]
fn fill_dark() {
    assert_golden("fill-dark", &render(&form(WIDTH, true)));
}

#[test]
fn fill_at_225_percent_text_size() {
    let h = form(800, false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    assert_golden("fill-scale-light", &render(&h));
}

#[test]
fn fill_flags_required_fields_left_empty() {
    let h = form(WIDTH, false);
    let mut fields = fixture::fields();
    fields[0] = fixture::text("Name", "", true);
    fixture::set_fields(&h.component, fields);
    // The host answers a failed submit with this (the app's `flag_missing`).
    h.component.invoke_show_required_errors();
    assert!(h.component.get_showing_errors());
    assert_golden("fill-errors-light", &render(&h));
}

#[test]
fn fill_with_long_labels_values_and_choices() {
    let h = form(360, false);
    h.component.set_template_title(
        "A very long template title that will not fit on one line of the header at all".into(),
    );
    h.component.set_submit_label("Copy".into());
    fixture::set_fields(
        &h.component,
        vec![
            fixture::text(
                "A prompt label that is long enough to need more than the width of the form",
                "Pneumonoultramicroscopicsilicovolcanoconiosis_and_other_unbreakable_words",
                true,
            ),
            fixture::choice(
                "Tone",
                &[
                    "A friendly tone with an unusually long description that goes past the edge",
                    "Formal",
                ],
                1,
            ),
        ],
    );
    h.component.set_preview(
        "Line one of a long preview that wraps because it is wider than the preview box allows for.\nLine two\nLine three\nLine four\nLine five\nLine six\nLine seven\nLine eight\nLine nine\nLine ten"
            .into(),
    );
    assert_golden("fill-long-light", &render(&h));
}

#[test]
fn fill_with_a_single_field() {
    let h = form(WIDTH, false);
    fixture::set_fields(&h.component, vec![fixture::text("Name", "", true)]);
    h.component.set_preview("Hi ".into());
    assert_golden("fill-single-light", &render(&h));
}

// ---- Measurements ----------------------------------------------------------------------------

const HEADER_H: u32 = 40;
const FOOTER_H: u32 = 48;

#[test]
fn the_window_is_outlined_with_a_1px_default_border_on_the_overlay_surface() {
    for (dark, outline, overlay) in [
        (false, BORDER_DEFAULT_LIGHT, OVERLAY_LIGHT),
        (true, BORDER_DEFAULT_DARK, OVERLAY_DARK),
    ] {
        let f = render(&form(WIDTH, dark));
        for (x, y) in [(0, 100), (WIDTH - 1, 100), (300, 0), (300, f.height - 1)] {
            assert_eq!(f.pixel(x, y), outline, "outline at ({x},{y}) dark={dark}");
        }
        assert_eq!(f.pixel(1, 100), overlay, "dialog surface (dark={dark})");
    }
}

#[test]
fn the_header_is_40px_and_the_footer_48px_each_with_a_subtle_hairline() {
    let f = render(&form(WIDTH, false));
    // Clear of glyphs: the header text is at the left, the close button at the right.
    assert_eq!(
        f.pixel(250, HEADER_H - 1),
        BORDER_SUBTLE_LIGHT,
        "header hairline"
    );
    assert_eq!(
        f.pixel(250, HEADER_H),
        OVERLAY_LIGHT,
        "form surface below it"
    );
    let top = f.height - FOOTER_H;
    assert_eq!(f.pixel(250, top), BORDER_SUBTLE_LIGHT, "footer hairline");
    assert_eq!(
        f.pixel(250, top + 1),
        OVERLAY_LIGHT,
        "footer surface below it"
    );
}

#[test]
fn the_preview_sits_in_a_sunken_box_above_the_footer() {
    let f = render(&form(WIDTH, false));
    // The box ends 16px above the footer's hairline; its last row of padding is plain sunken fill.
    let bottom = f.height - FOOTER_H - 16;
    assert_eq!(f.pixel(300, bottom - 3), SUNKEN_LIGHT, "sunken fill");
    assert_eq!(
        f.pixel(300, bottom - 1),
        BORDER_SUBTLE_LIGHT,
        "subtle bottom border"
    );
    assert_eq!(
        f.pixel(300, bottom),
        OVERLAY_LIGHT,
        "16px gap to the footer"
    );
}

#[test]
fn the_submit_button_is_ink_and_a_required_field_in_error_has_a_danger_border() {
    let h = form(WIDTH, false);
    let mut fields = fixture::fields();
    fields[0] = fixture::text("Name", "", true);
    fixture::set_fields(&h.component, fields);
    let f = render(&h);
    // The primary button is the last control in the footer: right-aligned inside 16px of padding.
    let (x, y) = (WIDTH - 16 - 4, f.height - FOOTER_H / 2);
    assert_eq!(f.pixel(x, y), INK_LIGHT, "Insert is ink, never blue");

    h.component.invoke_show_required_errors();
    // The border colour fades in over `Motion.instant`.
    h.advance(std::time::Duration::from_millis(200));
    let f = render(&h);
    // Column 300 is clear of every glyph: the box's top and bottom edges are the only danger-coloured pixels.
    let edges = (0..f.height)
        .filter(|y| f.pixel(300, *y) == DANGER_LIGHT)
        .count();
    assert_eq!(
        edges, 2,
        "the invalid field's 1px border is danger-coloured"
    );
}

#[test]
fn a_form_cut_to_a_small_height_keeps_its_footer_and_scrolls_its_fields() {
    const SMALL: u32 = 320;
    const SMALL_F: f32 = 320.0;
    let h = form(WIDTH, false);
    let many: Vec<_> = (0..12)
        .map(|i| fixture::text(&format!("Field {i}"), "", false))
        .collect();
    fixture::set_fields(&h.component, many);
    h.component.window().request_redraw();
    let _ = h.render_settled();
    let wanted = h.component.get_content_height();
    assert!(
        wanted > SMALL_F,
        "twelve fields want more than {SMALL}px (got {wanted})"
    );
    h.component
        .window()
        .set_size(LogicalSize::new(WIDTH_F, SMALL_F));
    h.component.window().request_redraw();
    let f = h.render_settled();
    assert_eq!(f.height, SMALL);
    // The footer's primary button is still at the bottom, drawn in ink.
    assert_eq!(
        f.pixel(WIDTH - 16 - 4, f.height - FOOTER_H / 2),
        INK_LIGHT,
        "the footer stays inside the window"
    );
    // Focus on the last field scrolls it into view: its label differs from the first screen.
    let before = f.rgb.clone();
    h.component.invoke_focus_field(11);
    let after = render_at(&h, SMALL_F);
    assert_ne!(before, after.rgb, "the fields moved to show the last one");
}

fn render_at(h: &Harness<TemplateFillWindow>, height: f32) -> Frame {
    h.component
        .window()
        .set_size(LogicalSize::new(WIDTH_F, height));
    h.component.window().request_redraw();
    h.render_settled()
}

/// Opens the month grid of the "Due date" field the way a user does.
#[allow(clippy::expect_used, reason = "test code: a failure is a failed test")]
fn open_calendar(h: &Harness<TemplateFillWindow>) {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    let buttons: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, "Pick a date")
        .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .collect();
    assert_eq!(buttons.len(), 1, "one calendar button");
    buttons
        .iter()
        .for_each(ElementHandle::invoke_accessible_default_action);
    let _ = h.render_settled();
}

#[test]
fn fill_with_the_month_grid_open_light() {
    let h = form(WIDTH, false);
    open_calendar(&h);
    assert_golden("fill-calendar-light", &render(&h));
}

#[test]
fn fill_with_the_month_grid_open_dark() {
    let h = form(WIDTH, true);
    open_calendar(&h);
    assert_golden("fill-calendar-dark", &render(&h));
}

#[test]
fn fill_with_the_month_grid_open_at_225_percent_text_size() {
    let h = form(800, false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    open_calendar(&h);
    assert_golden("fill-calendar-scale-light", &render(&h));
}

/// Blind test 1, M3: at text size 225 % in a short window Cancel and Paste were drawn below the window. A 1080p work
/// area at 225 % display scale is 480 logical px tall (456 above a taskbar): each footer button stays inside, at the
/// narrowest width too.
#[test]
fn the_footer_buttons_stay_inside_a_short_window_at_225_percent_text_size() {
    let h = form(WIDTH, false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    let min_w = h.component.get_min_window_width();
    for (w, ht) in [
        (min_w, 480.0_f32),
        (min_w, 456.0),
        (min_w.max(WIDTH_F) + 200.0, 456.0),
    ] {
        h.component.window().set_size(LogicalSize::new(w, ht));
        h.component.window().request_redraw();
        let _ = h.render_settled();
        let buttons: Vec<_> = i_slint_backend_testing::ElementQuery::from_root(&h.component)
            .match_descendants()
            .match_predicate(|e| {
                e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
            })
            .find_all()
            .into_iter()
            .filter(|e| {
                e.accessible_label().is_some_and(|l| {
                    l == "Cancel" || l.starts_with("Paste") || l.starts_with("Copy")
                })
            })
            .collect();
        assert_ne!(
            buttons.len(),
            0,
            "the footer buttons are listed at {w}x{ht}"
        );
        for b in buttons {
            let (p, s) = (b.absolute_position(), b.size());
            assert!(
                p.y + s.height <= ht + 0.5 && p.x + s.width <= w + 0.5 && p.x >= -0.5,
                "{:?} at {w}x{ht}: [{} {} {}x{}]",
                b.accessible_label(),
                p.x,
                p.y,
                s.width,
                s.height
            );
        }
    }
}
