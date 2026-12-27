//! Screenshot tests for the Main window in the states the design calls out (light, dark, 225% text, rail,
//! comfortable / compact / tile, empty states, long titles, menu, dialog, bulk bar), plus pixel measurements of the
//! layout claims in DESIGN.md §5 and ADR-0008.
//!
//! Goldens: `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test main_window`, then look at every PNG.
//! Goldens use only glyphs IBM Plex has (no CJK, no U+21B5: system fallback fonts differ per machine); the pixel
//! assertions below do not depend on glyph shapes.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "pixel geometry of a test frame: logical sizes are small and positive"
)]

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use snipdeck_ui::{
    ColourFormatCell, DropdownWindow, MainSection, MainView, MainWindow, PaletteRow, SystemLook,
    ToastKind,
    testing::{Frame, Harness, assert_golden},
};

#[path = "support/main_fixture.rs"]
mod fixture;
#[path = "support/mod.rs"]
mod support;

const SIZE: (u32, u32) = (1040, 640);

// Palette values from design/tokens/palette.json.
const APP_LIGHT: [u8; 3] = [0xF5, 0xF3, 0xF1];
const APP_DARK: [u8; 3] = [0x11, 0x0F, 0x0D];
const BORDER_SUBTLE_LIGHT: [u8; 3] = [0xDE, 0xDC, 0xD8];
const BORDER_SUBTLE_DARK: [u8; 3] = [0x20, 0x1E, 0x1B];

fn window(size: (u32, u32), dark: bool) -> Harness<MainWindow> {
    let h = Harness::new(MainWindow::new, size.0, size.1);
    h.component.set_dark(dark);
    let _ = fixture::populate(&h.component);
    h
}

fn render(h: &Harness<MainWindow>) -> Frame {
    // `changed` handlers (scroll-into-view) run during a frame; settle until nothing more changes.
    h.render_settled()
}

#[test]
fn main_window_light_and_dark() {
    let h = window(SIZE, false);
    h.component.set_board_name("Work".into());
    assert_golden("main-light", &render(&h));
    drop(h);
    let h = window(SIZE, true);
    assert_golden("main-dark", &render(&h));
}

#[test]
fn main_window_compact_and_tile_views() {
    let h = window(SIZE, false);
    h.component.set_view(MainView::Compact);
    assert_golden("main-compact-light", &render(&h));
    drop(h);
    let h = window(SIZE, false);
    h.component.set_view(MainView::Tile);
    assert_golden("main-tile-light", &render(&h));
    drop(h);
    let h = window(SIZE, true);
    h.component.set_view(MainView::Tile);
    assert_golden("main-tile-dark", &render(&h));
}

#[test]
fn main_window_at_225_percent_text_size() {
    let h = window((1400, 900), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    assert_golden("main-scale-light", &render(&h));
}

#[test]
fn main_window_collapses_to_an_icon_rail_below_720px() {
    let h = window((640, 520), false);
    let f = render(&h);
    assert!(h.component.get_rail(), "rail below 720");
    assert_golden("main-rail-light", &f);
    drop(h);
    let h = window((760, 520), false);
    let _ = render(&h);
    assert!(!h.component.get_rail(), "full sidebar at 760");
}

#[test]
fn main_window_rail_drawer_shows_the_full_sidebar_over_the_list() {
    let h = window((640, 520), false);
    i_slint_backend_testing::ElementHandle::find_by_accessible_label(
        &h.component,
        "Expand sidebar (Ctrl+B)",
    )
    .next()
    .expect("the rail's toggle")
    .invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    let f = render(&h);
    assert!(h.component.get_drawer_open(), "the drawer is open");
    assert_golden("main-rail-drawer-light", &f);
}

/// The ink of the glyph inside an element's box, resampled to a 12x12 mask (so a 16 px and a 20 px copy of the
/// same icon give the same mask). Ink is any pixel that differs from the box's fill, sampled at its left edge (the corners are rounded).
#[allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "pixel arithmetic: x/y/w/h and min/max of each axis read best short"
)]
fn glyph_mask(f: &Frame, e: &i_slint_backend_testing::ElementHandle) -> Vec<bool> {
    const N: usize = 12;
    let (p, s) = (e.absolute_position(), e.size());
    let (x0, y0) = (p.x.round() as u32, p.y.round() as u32);
    let (w, h) = (s.width.round() as u32, s.height.round() as u32);
    let bg = f.pixel(x0 + 2, y0 + h / 2);
    let ink = |x: u32, y: u32| {
        let c = f.pixel(x0 + x, y0 + y);
        c.iter()
            .zip(bg)
            .map(|(a, b)| u32::from(a.abs_diff(b)))
            .sum::<u32>()
            > 60
    };
    let pts: Vec<(u32, u32)> = (0..w)
        .flat_map(|x| (0..h).map(move |y| (x, y)))
        .filter(|&(x, y)| ink(x, y))
        .collect();
    assert!(!pts.is_empty(), "no glyph ink in {w}x{h} box");
    let (mut minx, mut maxx, mut miny, mut maxy) = (u32::MAX, 0, u32::MAX, 0);
    for &(x, y) in &pts {
        (minx, maxx, miny, maxy) = (minx.min(x), maxx.max(x), miny.min(y), maxy.max(y));
    }
    let (bw, bh) = ((maxx - minx + 1) as usize, (maxy - miny + 1) as usize);
    let mut mask = vec![false; N * N];
    for &(x, y) in &pts {
        let (cx, cy) = ((x - minx) as usize * N / bw, (y - miny) as usize * N / bh);
        mask[cy * N + cx] = true;
    }
    mask
}

#[test]
fn rail_top_two_icons_are_different_glyphs() {
    use i_slint_backend_testing::ElementHandle;
    let h = window((640, 520), false);
    h.component.set_board_name("Work".into());
    let f = render(&h);
    assert!(h.component.get_rail());
    let board = ElementHandle::find_by_accessible_label(&h.component, "Board: Work")
        .next()
        .expect("the rail has the board button");
    let all = ElementHandle::find_by_accessible_label(&h.component, "All items")
        .next()
        .expect("the rail has the All items row");
    let (a, b) = (glyph_mask(&f, &board), glyph_mask(&f, &all));
    let differing = a.iter().zip(&b).filter(|(x, y)| x != y).count();
    assert!(
        differing >= 50, // the same glyph at two sizes differs in about 28, two glyphs in about 87
        "board and All items show the same glyph ({differing} of 144 cells differ)"
    );
}

#[test]
fn main_window_empty_states() {
    let h = window(SIZE, false);
    fixture::set_rows(&h.component, Vec::new());
    assert_golden("main-empty-all-light", &render(&h));

    h.component.set_board_name("Work".into());
    h.component.set_query("zzz".into());
    assert_golden("main-no-results-light", &render(&h));
    h.component.set_query("".into());

    h.component.set_section(MainSection::Trash);
    assert_golden("main-empty-trash-light", &render(&h));
    drop(h);

    let dark = window(SIZE, true);
    fixture::set_rows(&dark.component, Vec::new());
    dark.component.set_section(MainSection::List);
    dark.component.set_section_index(1);
    assert_golden("main-empty-list-dark", &render(&dark));
}

#[test]
fn main_window_long_titles_in_every_view() {
    for (view, name) in [
        (MainView::Compact, "main-awkward-compact-light"),
        (MainView::Comfortable, "main-awkward-comfortable-light"),
        (MainView::Tile, "main-awkward-tile-light"),
    ] {
        let h = window((820, 520), false);
        fixture::set_rows(&h.component, fixture::awkward_rows());
        h.component.set_view(view);
        h.component.set_query("w".into());
        assert_golden(name, &render(&h));
    }
}

#[test]
fn main_window_many_rows_scrolled_shows_both_deck_edges() {
    let h = window(SIZE, false);
    fixture::set_rows(&h.component, fixture::numbered_rows(40));
    let _ = render(&h);
    h.component.set_cursor(20);
    assert_golden("main-scrolled-light", &render(&h));
}

#[test]
fn main_window_toast_in_dark() {
    let h = window(SIZE, true);
    h.component.set_toast_text("Deleted 2 items".into());
    h.component.set_toast_undo_label("Undo".into());
    h.component.set_toast_kind(ToastKind::Neutral);
    assert_golden("main-toast-dark", &render(&h));
}

#[test]
fn main_window_bulk_bar_with_a_selection() {
    let h = window(SIZE, false);
    let rows = fixture::set_rows(&h.component, fixture::sample_rows());
    for i in 1..4 {
        let mut row = slint::Model::row_data(&*rows, i).expect("row");
        row.selected = true;
        slint::Model::set_row_data(&*rows, i, row);
    }
    h.component.set_selected_count(3);
    assert_golden("main-bulk-light", &render(&h));
}

/// MAIN-60: in high contrast the row actions of the selected row are drawn in the text colour for the
/// highlight (black on the cyan), not in the window text colour (white on it is 1.46:1); and a row nobody
/// points at or has selected has no action buttons in the accessibility tree at all.
#[test]
fn hc_the_selected_rows_action_icons_are_visible_on_the_highlight() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    const HC_HIGHLIGHT: [u8; 3] = [0x1A, 0xEB, 0xFF];
    let h = window(SIZE, true);
    h.component
        .global::<SystemLook<'_>>()
        .set_high_contrast(true);
    let button = |label: &str| {
        ElementHandle::find_by_accessible_label(&h.component, label)
            .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
    };
    let _ = render(&h);
    assert!(
        button("Copy").is_none() && button("Edit").is_none(),
        "hover-only actions are not in the tree while hidden"
    );
    let rows = fixture::set_rows(&h.component, fixture::sample_rows());
    let mut row = slint::Model::row_data(&*rows, 1).expect("row");
    row.selected = true;
    slint::Model::set_row_data(&*rows, 1, row);
    h.component.set_selected_count(1);
    let frame = render(&h);
    for label in ["Copy", "Edit"] {
        let e = button(label).unwrap_or_else(|| panic!("the selected row offers {label}"));
        let (p, s) = (e.absolute_position(), e.size());
        let (x0, y0) = (p.x.round() as u32, p.y.round() as u32);
        let (x1, y1) = (x0 + s.width.round() as u32, y0 + s.height.round() as u32);
        let drawn = (y0..y1).any(|y| {
            (x0..x1).any(|x| {
                let px = frame.pixel(x, y);
                (0..3).any(|c| px[c].abs_diff(HC_HIGHLIGHT[c]) >= 48)
            })
        });
        assert!(drawn, "the {label} icon is invisible on the highlight");
    }
}

/// Audit 3 ux 1: in high contrast a toggled-on icon button (the chosen view) keeps its glyph, drawn in the
/// text colour for the highlight; before, it was highlight on highlight.
#[test]
fn hc_the_chosen_view_button_keeps_its_glyph_on_the_highlight() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    const HC_HIGHLIGHT: [u8; 3] = [0x1A, 0xEB, 0xFF];
    let h = window(SIZE, true);
    h.component
        .global::<SystemLook<'_>>()
        .set_high_contrast(true);
    h.component.set_view(snipdeck_ui::MainView::Compact);
    let frame = render(&h);
    let e = ElementHandle::find_by_accessible_label(&h.component, "Compact view")
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .expect("the Compact view button");
    let (p, s) = (e.absolute_position(), e.size());
    let (x0, y0) = (p.x.round() as u32 + 3, p.y.round() as u32 + 3);
    let (x1, y1) = (
        x0 + s.width.round() as u32 - 6,
        y0 + s.height.round() as u32 - 6,
    );
    let drawn = (y0..y1).any(|y| {
        (x0..x1).any(|x| {
            let px = frame.pixel(x, y);
            (0..3).any(|c| px[c].abs_diff(HC_HIGHLIGHT[c]) >= 48)
        })
    });
    assert!(
        drawn,
        "the chosen view button's glyph is invisible on the highlight"
    );
}

// ---- Measurements ----------------------------------------------------------------------------

#[test]
fn the_sidebar_is_232px_wide_with_a_subtle_hairline_and_app_chrome() {
    for (dark, hairline, app) in [
        (false, BORDER_SUBTLE_LIGHT, APP_LIGHT),
        (true, BORDER_SUBTLE_DARK, APP_DARK),
    ] {
        let h = window(SIZE, dark);
        let f = render(&h);
        assert_eq!(f.pixel(231, 300), hairline, "rule at x=231 (dark={dark})");
        assert_eq!(f.pixel(230, 600), app, "chrome left of it (dark={dark})");
        assert_ne!(f.pixel(232, 600), hairline, "and not right of it");
    }
}

#[test]
fn the_toolbar_leaves_the_caption_button_strip_free() {
    let h = window(SIZE, false);
    // The theme's inset defaults to 0 (renders show the toolbar buttons); the app sets the real strip.
    h.component
        .global::<SystemLook<'_>>()
        .set_caption_inset(138.0);
    let f = render(&h);
    // ADR-0008: 138px (3 x 46) at the top right belong to the OS caption buttons; nothing is drawn there.
    for x in (SIZE.0 - 138)..SIZE.0 {
        assert_eq!(f.pixel(x, 22), APP_LIGHT, "caption strip at x={x}");
    }
    // The New item button ends 8px left of the strip.
    h.component
        .global::<SystemLook<'_>>()
        .set_caption_inset(200.0);
    let f = render(&h);
    for x in (SIZE.0 - 200)..SIZE.0 {
        assert_eq!(f.pixel(x, 22), APP_LIGHT, "wider strip at x={x}");
    }
    assert_eq!(
        rightmost_ink(&f, SIZE.0 - 200),
        SIZE.0 - 200 - 8 - 1,
        "the toolbar's right edge follows the strip"
    );
}

/// The x of the last pixel in the toolbar's middle row that is not the app background, looking left from `from`.
fn rightmost_ink(f: &Frame, from: u32) -> u32 {
    (0..from)
        .rev()
        .find(|&x| f.pixel(x, 22) != APP_LIGHT)
        // No ink at all reads as 0, which fails every comparison below.
        .unwrap_or(0)
}

#[test]
fn the_new_item_button_ends_at_the_toolbars_right_padding() {
    // Right-aligned with the view toggles beside it, not centred: its right edge is the 8px padding left of the
    // caption strip, at 100% and at 225% text size, and the toggles sit directly left of it.
    for (scale, size) in [(1.0_f32, SIZE), (2.25, (1400, 900))] {
        let h = window(size, false);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        h.component
            .global::<SystemLook<'_>>()
            .set_caption_inset(138.0);
        let f = render(&h);
        let edge = size.0 - 138 - 8 - 1;
        assert_eq!(
            rightmost_ink(&f, size.0 - 138),
            edge,
            "button right edge at scale {scale}"
        );
        // The button is dark: its fill reaches the edge's neighbours, so this is the button and not a toggle.
        assert_ne!(
            f.pixel(edge - 4, 22),
            APP_LIGHT,
            "button body at scale {scale}"
        );
    }
}

#[test]
fn the_empty_state_keeps_the_list_pane_free_of_cards() {
    let h = window(SIZE, false);
    fixture::set_rows(&h.component, Vec::new());
    let f = render(&h);
    // No card fill (bg-surface) anywhere in the middle of the list pane.
    for y in (120..560).step_by(40) {
        assert_ne!(f.pixel(260, y), [0xFB, 0xFA, 0xF7], "no card at y={y}");
    }
}

// ---- CJK (measured, never a golden: system fallback fonts differ per machine) ----------------------

const SURFACE_LIGHT: [u8; 3] = [0xFB, 0xFA, 0xF7];

/// The (top, height, right edge) of every row (a `ListItem` right of the sidebar), in the order they are laid out. Rows are quiet: they
/// have no fill of their own at rest, so their place is read from the accessibility tree and not from pixels.
fn row_boxes(h: &Harness<MainWindow>) -> Vec<(f32, f32, f32)> {
    use i_slint_backend_testing::{AccessibleRole, ElementQuery};
    let mut boxes: Vec<(f32, f32, f32)> = ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .filter(|e| e.absolute_position().x > 235.0)
        .map(|e| {
            let (p, s) = (e.absolute_position(), e.size());
            (p.y, s.height, p.x + s.width)
        })
        .collect();
    boxes.sort_by(|a, b| a.0.total_cmp(&b.0));
    boxes.dedup_by(|a, b| (a.0 - b.0).abs() < 0.5);
    boxes
}

fn long_rows(cjk: bool) -> Vec<snipdeck_ui::MainRow> {
    let (title, preview) = if cjk {
        (
            "請求書のお願い",
            "お世話になっております。先月分の請求書をお送りいただけますでしょうか。ご確認のほどよろしくお願いいたします。先月分の請求書をお送りいただけますでしょうか。",
        )
    } else {
        (
            "Invoice request",
            "Thank you for your help so far. Could you send last month's invoice when you have a moment? Payment reminder attached, thanks again.",
        )
    };
    // Three times over, so both scripts need more lines than a row allows: the cap (two preview lines in
    // comfortable, one in compact) is what is compared. A Japanese sentence has no spaces to break at.
    let preview = preview.repeat(3);
    (0..4)
        .map(|_| fixture::row(snipdeck_ui::ItemKind::Text, title, &preview))
        .collect()
}

#[test]
fn cjk_rows_keep_the_card_pitch_and_stay_inside_the_list_pane() {
    for view in [MainView::Comfortable, MainView::Compact] {
        let mut pitches = Vec::new();
        for cjk in [false, true] {
            let h = window(SIZE, false);
            fixture::set_rows(&h.component, long_rows(cjk));
            h.component.set_view(view);
            let f = render(&h);
            let boxes = row_boxes(&h);
            assert!(boxes.len() >= 3, "{view:?} cjk={cjk}: rows {boxes:?}");
            pitches.push(
                boxes
                    .windows(2)
                    .map(|w| w[1].0 - w[0].0)
                    .collect::<Vec<_>>(),
            );

            // The rows stop 8px short of the pane's right edge, and nothing is drawn in that padding: it is the
            // item area's own fill.
            for (_, _, right) in &boxes {
                assert!(
                    *right <= SIZE.0 as f32 - 8.0 + 0.5,
                    "{view:?} cjk={cjk}: row ends at {right}"
                );
            }
            for y in (110..SIZE.1 - 60).step_by(3) {
                assert_eq!(
                    f.pixel(SIZE.0 - 6, y),
                    SURFACE_LIGHT,
                    "{view:?} cjk={cjk}: ink at the right edge, y={y}"
                );
            }
            // The first row holds ink (the glyphs drew, tofu or not).
            let (top, height, _) = boxes[0];
            let (top, bottom) = (top as u32, (top + height) as u32);
            let mut ink = 0;
            for y in top + 2..bottom - 2 {
                for x in (256..SIZE.0 - 40).step_by(2) {
                    if f.pixel(x, y) != SURFACE_LIGHT {
                        ink += 1;
                    }
                }
            }
            assert!(
                ink > 50,
                "{view:?} cjk={cjk}: only {ink} ink pixels in the first row"
            );
        }
        assert_eq!(
            pitches[0], pitches[1],
            "{view:?}: CJK text changes the row height"
        );
    }
}

#[test]
fn the_cjk_family_setting_reaches_every_text_of_the_window() {
    use snipdeck_ui::Fonts;
    let h = window(SIZE, false);
    let base = render(&h);
    // Plex Mono is bundled, so the effect is the same on every machine: all UI text changes family.
    h.component
        .global::<Fonts<'_>>()
        .set_cjk_family("IBM Plex Mono".into());
    let changed = render(&h);
    let mut differing = 0;
    for y in (0..SIZE.1).step_by(2) {
        for x in (0..SIZE.0).step_by(2) {
            if base.pixel(x, y) != changed.pixel(x, y) {
                differing += 1;
            }
        }
    }
    assert!(differing > 1500, "only {differing} pixels changed");
    h.component.global::<Fonts<'_>>().set_cjk_family("".into());
    let back = render(&h);
    for y in (0..SIZE.1).step_by(7) {
        for x in (0..SIZE.0).step_by(7) {
            assert_eq!(
                back.pixel(x, y),
                base.pixel(x, y),
                "resetting the family restores Plex Sans at ({x}, {y})"
            );
        }
    }
}

// ---- Quiet rows ---------------------------------------------------------------------------------

const FOCUS_RING: [u8; 3] = [0x28, 0x70, 0xD4];
const SELECTED_LIGHT: [u8; 3] = [0xD0, 0xE3, 0xFE];
const ACCENT_LIGHT: [u8; 3] = [40, 112, 212];
const HOVER_LIGHT: [u8; 3] = [0xF5, 0xF3, 0xF1];

fn move_pointer(h: &Harness<MainWindow>, at: slint::LogicalPosition) {
    use slint::platform::WindowEvent;
    h.component
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: at });
}

fn click(h: &Harness<MainWindow>, at: slint::LogicalPosition) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let w = h.component.window();
    w.dispatch_event(WindowEvent::PointerMoved { position: at });
    w.dispatch_event(WindowEvent::PointerPressed {
        position: at,
        button: PointerEventButton::Left,
    });
    w.dispatch_event(WindowEvent::PointerReleased {
        position: at,
        button: PointerEventButton::Left,
    });
}

/// Pixels of the focus-ring colour inside the first row's box, along its top edge.
fn ring_on_top_edge(f: &Frame, row: (f32, f32, f32)) -> usize {
    let (top, _, right) = row;
    (260..right as u32 - 20)
        .filter(|x| f.pixel(*x, top as u32) == FOCUS_RING)
        .count()
}

#[test]
fn focus_ring_only_on_keyboard_focus() {
    use slint::platform::{Key, WindowEvent};
    let h = window(SIZE, false);
    h.component
        .window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    let _ = render(&h);
    let boxes = row_boxes(&h);
    // A pointer click on the second row takes the focus but draws no ring on it.
    let (top, height, _) = boxes[1];
    click(&h, slint::LogicalPosition::new(500.0, top + height / 2.0));
    let f = render(&h);
    assert_eq!(
        ring_on_top_edge(&f, boxes[1]),
        0,
        "a click leaves no focus ring"
    );
    // A key brings it.
    let text: slint::SharedString = Key::DownArrow.into();
    h.component
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    h.component
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    let f = render(&h);
    let boxes = row_boxes(&h);
    let rings: usize = boxes.iter().map(|b| ring_on_top_edge(&f, *b)).sum();
    assert!(
        rings > 100,
        "the keyboard shows a 2px ring on the cursor row: {rings}px"
    );
}

/// The columns (first, last) with ink in a row's title line: 6px below its top to 20px below, from x 292 to the
/// last column before the actions.
fn title_ink(f: &Frame, row: (f32, f32, f32)) -> Option<(u32, u32)> {
    let top = row.0 as u32;
    let bg = f.pixel(900, top + 10);
    let ink = |x: u32| {
        (top + 6..top + 20).any(|y| {
            f.pixel(x, y)
                .iter()
                .zip(bg)
                .any(|(a, b)| a.abs_diff(b) > 40)
        })
    };
    let first = (292..900).find(|x| ink(*x))?;
    let last = (292..900).rev().find(|x| ink(*x))?;
    Some((first, last))
}

#[test]
fn title_width_unchanged_on_hover() {
    let h = window(SIZE, false);
    let rest = render(&h);
    let boxes = row_boxes(&h);
    let before = title_ink(&rest, boxes[2]).expect("title ink");
    let (top, height, _) = boxes[2];
    move_pointer(&h, slint::LogicalPosition::new(600.0, top + height / 2.0));
    let hovered = render(&h);
    assert_ne!(
        hovered.pixel(900, top as u32 + 10),
        rest.pixel(900, top as u32 + 10),
        "the row is hovered: it has a fill"
    );
    // Antialiasing on a different fill may move the last column by one pixel; the title does not move more.
    let after = title_ink(&hovered, boxes[2]).expect("title ink while hovered");
    assert!(
        after.0.abs_diff(before.0) <= 1 && after.1.abs_diff(before.1) <= 1,
        "the actions appear, the title does not move: {before:?} -> {after:?}"
    );
    assert_golden("main-row-hover-light", &hovered);
}

/// v1.1: a group inside the Main list. An expanded header with its two indented cards (the header holds the keyboard
/// cursor), and a collapsed header below with its count.
#[test]
fn main_window_with_a_group_light_and_dark() {
    for (dark, name) in [(false, "main-group-light"), (true, "main-group-dark")] {
        let h = window(SIZE, dark);
        let header = |title: &str, count: i32, collapsed: bool| snipdeck_ui::MainRow {
            title: title.into(),
            is_header: true,
            group_count: count,
            group_collapsed: collapsed,
            group_colour: -1,
            ..Default::default()
        };
        let mut rows = fixture::sample_rows();
        rows.truncate(4);
        rows.insert(0, header("Replies", 2, false));
        rows[1].depth = 1;
        rows[2].depth = 1;
        rows.push(header("Archive", 5, true));
        fixture::set_rows(&h.component, rows);
        h.component.set_has_groups(true);
        // The footer counts items (9), not rows (6): the host sets it from the headers' counts.
        h.component.set_list_total(9);
        assert_golden(name, &render(&h));
    }
}

/// A Main group header is a full hit target (28 px inside its ring inset) and grows with the text size, so its name
/// stays inside it at 2.25x.
#[test]
fn a_main_group_header_grows_with_the_text_size() {
    for (scale, min) in [(1.0_f32, 28.0_f32), (2.25, 28.0 * 2.25)] {
        let h = window(SIZE, false);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        let mut rows = fixture::sample_rows();
        rows.truncate(2);
        rows.insert(
            0,
            snipdeck_ui::MainRow {
                title: "Replies".into(),
                is_header: true,
                group_count: 2,
                group_colour: -1,
                ..Default::default()
            },
        );
        rows[1].depth = 1;
        rows[2].depth = 1;
        fixture::set_rows(&h.component, rows);
        h.component.set_has_groups(true);
        let _ = render(&h);
        let header = i_slint_backend_testing::ElementHandle::find_by_accessible_label(
            &h.component,
            "group Replies, 2 items",
        )
        .next()
        .expect("the header is in the tree");
        let height = header.size().height;
        assert!(
            height >= min - 0.5,
            "header at {scale}x is {height} px tall, wants at least {min}"
        );
    }
}

#[test]
fn main_window_search_results_light_and_dark() {
    for (dark, name) in [(false, "main-search-light"), (true, "main-search-dark")] {
        let h = window(SIZE, dark);
        fixture::set_rows(&h.component, fixture::search_rows());
        h.component.set_query("re".into());
        h.component.set_selected_count(1);
        assert_golden(name, &render(&h));
    }
}

#[test]
fn the_selected_row_is_a_fill_with_an_accent_ring_and_resting_rows_have_no_outline() {
    let h = window(SIZE, false);
    fixture::set_rows(&h.component, fixture::search_rows());
    h.component.set_selected_count(1);
    let f = render(&h);
    let boxes = row_boxes(&h);
    let (top, height, right) = boxes[1];
    let mid = top as u32 + height as u32 / 2;
    assert_eq!(f.pixel(700, mid), SELECTED_LIGHT, "selection fill");
    // The 1px accent ring is what tells a selected row from a hovered one without colour alone.
    assert_eq!(
        f.pixel(700, top as u32),
        ACCENT_LIGHT,
        "ring on the top edge"
    );
    assert_eq!(
        f.pixel(700, (top + height) as u32 - 1),
        ACCENT_LIGHT,
        "ring on the bottom edge"
    );
    assert_eq!(
        f.pixel(700, top as u32 + 1),
        SELECTED_LIGHT,
        "fill inside the ring"
    );
    // The resting rows are the item area's surface: no outline, no fill of their own.
    let (top0, height0, _) = boxes[0];
    for (x, y) in [
        (300, top0 as u32),
        (300, top0 as u32 + height0 as u32 - 1),
        (right as u32 - 1, top0 as u32 + 10),
    ] {
        assert_eq!(f.pixel(x, y), SURFACE_LIGHT, "row 0 at ({x},{y})");
    }
    let _ = HOVER_LIGHT;
}

// ---- Toast (ink) ---------------------------------------------------------------------------------

const INK_LIGHT: [u8; 3] = [0x17, 0x16, 0x13];
const INK_DARK: [u8; 3] = [0xEB, 0xE9, 0xE7];
/// `toast.action` on ink: `blue-300` in light, `blue-700` in dark.
const TOAST_ACTION_LIGHT: [u8; 3] = [0xAB, 0xCD, 0xFE];
const TOAST_ACTION_DARK: [u8; 3] = [0x19, 0x5A, 0xB3];

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    fn lum(c: [u8; 3]) -> f64 {
        let lin = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    }
    let (hi, lo) = (lum(a).max(lum(b)), lum(a).min(lum(b)));
    (hi + 0.05) / (lo + 0.05)
}

/// The bounding box (x0, y0, x1, y1; inclusive) of the pixels equal to `ink` in the bottom band (below the last list row), right of the sidebar.
fn ink_box(f: &Frame, ink: [u8; 3]) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for y in 550..SIZE.1 {
        for x in 240..SIZE.0 {
            if f.pixel(x, y) == ink {
                b = Some(match b {
                    None => (x, y, x, y),
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                });
            }
        }
    }
    b
}

#[test]
fn toast_fill_is_ink() {
    for (dark, ink) in [(false, INK_LIGHT), (true, INK_DARK)] {
        let h = window(SIZE, dark);
        h.component.set_toast_text("Deleted 2 items".into());
        h.component.set_toast_undo_label("Undo".into());
        h.component.set_toast_kind(ToastKind::Neutral);
        let f = render(&h);
        let (x0, y0, x1, y1) = ink_box(&f, ink).expect("an ink toast");
        assert_eq!(y1 - y0 + 1, 40, "h40 (dark {dark}) box {x0},{y0},{x1},{y1}");
        assert!(x1 - x0 < 480, "max width 480 (dark {dark})");
        // Centred in the item area (right of the 232px sidebar).
        let mid = f64::midpoint(f64::from(x0), f64::from(x1));
        let area_mid = f64::midpoint(232.0, f64::from(SIZE.0));
        assert!((mid - area_mid).abs() < 4.0, "centred: {mid} vs {area_mid}");
        // The colour above the toast is not ink, and the toast is not a tinted neutral card.
        assert_ne!(f.pixel(x0 + 4, y0 - 3), ink);
        assert_eq!(f.pixel(x0 + 20, y0 + 4), ink);
    }
}

#[test]
fn toast_action_contrast_4_5() {
    assert!(contrast(TOAST_ACTION_LIGHT, INK_LIGHT) >= 4.5);
    assert!(contrast(TOAST_ACTION_DARK, INK_DARK) >= 4.5);
    // The rendered action carries that colour on the ink, not the text colour.
    for (dark, ink, action) in [
        (false, INK_LIGHT, TOAST_ACTION_LIGHT),
        (true, INK_DARK, TOAST_ACTION_DARK),
    ] {
        let h = window(SIZE, dark);
        h.component.set_toast_text("Deleted 2 items".into());
        h.component.set_toast_undo_label("Undo".into());
        let f = render(&h);
        let (x0, y0, x1, y1) = ink_box(&f, ink).expect("an ink toast");
        let near = |p: [u8; 3]| p.iter().zip(action).all(|(a, b)| a.abs_diff(b) <= 24);
        let found = (y0..=y1).any(|y| (x0..=x1).any(|x| near(f.pixel(x, y))));
        assert!(
            found,
            "the Undo action is drawn in toast.action (dark {dark})"
        );
    }
}

// ---- Command palette ------------------------------------------------------------------------------

/// `search.mark` in light and dark (design/tokens/palette.json).
const SEARCH_MARK_LIGHT: [u8; 3] = [0x74, 0xAC, 0xFF];
const SEARCH_MARK_DARK: [u8; 3] = [0x0C, 0x44, 0x8F];

fn palette_row(id: i32, label: &str, before: &str, mark: &str, keys: &[&str]) -> PaletteRow {
    PaletteRow {
        id,
        label: label.into(),
        keys: ModelRc::new(VecModel::from(
            keys.iter()
                .map(|k| (*k).into())
                .collect::<Vec<SharedString>>(),
        )),
        spoken: keys.join(" ").into(),
        mark_before: before.into(),
        mark_text: mark.into(),
        hint: "".into(),
    }
}

fn open_palette(dark: bool, query: &str, rows: Vec<PaletteRow>) -> Harness<MainWindow> {
    let h = window(SIZE, dark);
    h.component.invoke_open_palette();
    for c in query.chars() {
        let text: SharedString = c.to_string().into();
        h.component
            .window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        h.component
            .window()
            .dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    }
    h.component
        .set_palette_rows(ModelRc::new(VecModel::from(rows)));
    h
}

fn palette_rows_for_key() -> Vec<PaletteRow> {
    vec![
        palette_row(9, "Keyboard shortcuts", "", "Key", &["Ctrl", "/"]),
        palette_row(3, "Show keyboard help", "Show ", "key", &[]),
        palette_row(1, "Open Settings", "", "", &["Ctrl", ","]),
    ]
}

#[test]
fn palette_marks_match() {
    for (dark, mark) in [(false, SEARCH_MARK_LIGHT), (true, SEARCH_MARK_DARK)] {
        let h = open_palette(dark, "key", palette_rows_for_key());
        let f = render(&h);
        let marked: Vec<u32> = (0..SIZE.1)
            .filter(|&y| (250..SIZE.0).any(|x| f.pixel(x, y) == mark))
            .collect();
        assert!(
            !marked.is_empty(),
            "search-mark pixels in the palette (dark {dark})"
        );
        // Two rows are marked, a 32 px pitch apart; the third has no mark.
        let first = marked[0];
        let last = *marked.last().unwrap_or(&first);
        assert!(
            (45..=56).contains(&(last - first)),
            "marks lie on two neighbouring rows: {first}..{last}"
        );
        assert!(
            marked.len() <= 2 * 22,
            "a mark is the match's height, not the row's (dark {dark}): {}",
            marked.len()
        );
    }
}

/// Audit 3 ux 2: in high contrast the palette's current row has no fill to tell it from the others, so it
/// is ringed in the highlight.
#[test]
fn hc_the_palette_current_row_is_ringed() {
    const HC_HIGHLIGHT: [u8; 3] = [0x1A, 0xEB, 0xFF];
    let rows = vec![
        palette_row(9, "Keyboard shortcuts", "", "", &["Ctrl", "/"]),
        palette_row(1, "Open Settings", "", "", &["Ctrl", ","]),
    ];
    let count = |rows: Vec<PaletteRow>| {
        let h = open_palette(true, "", rows);
        h.component
            .global::<SystemLook<'_>>()
            .set_high_contrast(true);
        let f = render(&h);
        (0..SIZE.1)
            .map(|y| {
                (0..SIZE.0)
                    .filter(|&x| f.pixel(x, y) == HC_HIGHLIGHT)
                    .count()
            })
            .sum::<usize>()
    };
    let (with, without) = (count(rows), count(Vec::new()));
    assert!(
        with > without + 1000,
        "no highlight ring on the current palette row: {with} vs {without}"
    );
}

#[test]
fn main_window_command_palette() {
    let h = open_palette(false, "key", palette_rows_for_key());
    assert_golden("palette-light", &render(&h));
    drop(h);
    let h = open_palette(
        true,
        "",
        vec![
            palette_row(0, "New item", "", "", &["Ctrl", "N"]),
            palette_row(2, "Search", "", "", &["Ctrl", "F"]),
            palette_row(9, "Keyboard shortcuts", "", "", &["Ctrl", "/"]),
        ],
    );
    assert_golden("palette-dark", &render(&h));
}

// ---- The Detail pane (MAIN-22) ------------------------------------------------------------------

fn detail_sample() -> snipdeck_ui::DetailData {
    snipdeck_ui::DetailData {
        has_item: true,
        kind: snipdeck_ui::ItemKind::Text,
        title: "Out of office".into(),
        text: "Hello,\n\nI am away until Monday and will answer when I am back.".into(),
        text_cut: false,
        image: slint::Image::default(),
        formats: ModelRc::new(VecModel::from(vec![0, 1])),
        use_count: 3,
        last_used: "2026-10-16 09:12".into(),
        created: "2026-09-01 08:00".into(),
        updated: "2026-10-01 17:45".into(),
        source_app: "Outlook".into(),
        list_name: "Auto-replies".into(),
        tags: "work, mail".into(),
    }
}

#[test]
fn the_detail_pane_shows_only_where_the_list_keeps_480px_beside_it() {
    // At 100% text size: pane 360px, sidebar 232px, list at least 480px, so from 1072px.
    for (width, shown) in [
        (480, false),
        (760, false),
        (1040, false),
        (1071, false),
        (1072, true),
        (1400, true),
    ] {
        let h = window((width, 640), false);
        let _ = render(&h);
        assert_eq!(h.component.get_detail_shown(), shown, "{width}px wide");
    }
    let h = window((1400, 640), false);
    h.component.set_detail_open(false);
    let _ = render(&h);
    assert!(
        !h.component.get_detail_shown(),
        "the View menu switches it off"
    );
}

#[test]
fn the_detail_pane_is_labelled_and_names_its_fields_for_assistive_technology() {
    use i_slint_backend_testing::ElementQuery;
    let h = window((1280, 720), false);
    h.component.set_detail(detail_sample());
    let _ = render(&h);
    assert!(h.component.get_detail_shown());
    let labels: Vec<String> = ElementQuery::from_root(&h.component)
        .match_descendants()
        .find_all()
        .into_iter()
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .collect();
    for want in [
        "Details",
        "Title: Out of office",
        "Preview",
        "Formats: Text, HTML",
        "List: Auto-replies",
        "Source: Outlook",
        "Created: 2026-09-01 08:00",
    ] {
        assert!(labels.iter().any(|l| l == want), "no label {want:?}");
    }
}

/// L11: plain text is every item's baseline, so "Formats: Text" says nothing and is left out; a second format shows.
#[test]
fn the_detail_pane_names_formats_only_when_there_is_more_than_plain_text() {
    use i_slint_backend_testing::ElementQuery;
    let formats_label = |formats: Vec<i32>| {
        let h = window((1280, 720), false);
        let mut data = detail_sample();
        data.formats = ModelRc::new(VecModel::from(formats));
        h.component.set_detail(data);
        let _ = render(&h);
        ElementQuery::from_root(&h.component)
            .match_descendants()
            .find_all()
            .into_iter()
            .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
            .find(|l| l.starts_with("Formats"))
    };
    assert_eq!(formats_label(vec![0]), None, "plain text only: no field");
    assert_eq!(
        formats_label(vec![0, 1]).as_deref(),
        Some("Formats: Text, HTML")
    );
    assert_eq!(formats_label(vec![3]).as_deref(), Some("Formats: Image"));
}

#[test]
fn the_detail_pane_keeps_the_list_at_480px_or_more() {
    use i_slint_backend_testing::ElementQuery;
    let h = window((1072, 640), false);
    h.component.set_detail(detail_sample());
    let _ = render(&h);
    assert!(h.component.get_detail_shown());
    let pane = ElementQuery::from_root(&h.component)
        .match_descendants()
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().is_some_and(|l| l == "Details"))
        .expect("the pane");
    assert!(
        (pane.size().width - 360.0).abs() < 0.5,
        "{}",
        pane.size().width
    );
    assert!((pane.absolute_position().x + 360.0 - 1072.0).abs() < 0.5);
}

fn long_detail() -> snipdeck_ui::DetailData {
    let mut d = detail_sample();
    d.text = (1..=60)
        .map(|n| format!("Line {n}"))
        .collect::<Vec<_>>()
        .join("\n")
        .into();
    d
}

fn buttons_named(
    h: &Harness<MainWindow>,
    label: &str,
) -> Vec<i_slint_backend_testing::ElementHandle> {
    i_slint_backend_testing::ElementHandle::find_by_accessible_label(&h.component, label)
        .filter(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button))
        .collect()
}

#[test]
fn a_clipped_preview_offers_show_all_and_show_less_and_a_short_one_does_not() {
    // Tall enough that the expanded text and the toggle stay inside the window.
    let h = window((1280, 2400), false);
    h.component.set_detail(detail_sample());
    let _ = render(&h);
    assert!(
        buttons_named(&h, "Show all").is_empty(),
        "a short text fits"
    );
    assert_eq!(buttons_named(&h, "Open in viewer").len(), 1);
    h.component.set_detail(long_detail());
    let _ = render(&h);
    let show_all = buttons_named(&h, "Show all");
    assert_eq!(show_all.len(), 1, "a long text is clipped");
    let clipped_h = show_all[0].absolute_position().y;
    show_all[0].invoke_accessible_default_action();
    let _ = render(&h);
    assert!(buttons_named(&h, "Show all").is_empty());
    let less = buttons_named(&h, "Show less");
    assert_eq!(less.len(), 1, "the toggle now collapses it");
    assert!(
        less[0].absolute_position().y > clipped_h + 100.0,
        "the whole text is taller than the clip"
    );
    less[0].invoke_accessible_default_action();
    let _ = render(&h);
    assert_eq!(buttons_named(&h, "Show all").len(), 1);
    // A different item starts clipped again.
    show_all_again(&h);
}

fn show_all_again(h: &Harness<MainWindow>) {
    buttons_named(h, "Show all")[0].invoke_accessible_default_action();
    let _ = render(h);
    let mut other = long_detail();
    other.title = "Another item".into();
    other.created = "2026-09-02 08:00".into();
    h.component.set_detail(other);
    let _ = render(h);
    assert_eq!(
        buttons_named(h, "Show all").len(),
        1,
        "collapsed for the new item"
    );
}

/// Owner report: a long text shown whole ("Show all") in the detail pane had no scrollbar and no keys. The pane now
/// draws the overlay scrollbar's thumb at its right edge and `PgDn` / `PgUp` / `End` / `Home` scroll it.
#[allow(
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "one walk through the pane: pixel arithmetic reads best short, and the keys follow one another on one window"
)]
#[test]
fn a_long_detail_text_scrolls_by_key_and_shows_a_scrollbar() {
    use i_slint_backend_testing::ElementHandle;
    use slint::platform::Key;
    let h = window((1280, 720), false);
    h.component
        .window()
        .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
    h.component.set_detail(long_detail());
    let _ = render(&h);
    assert_eq!(buttons_named(&h, "Show all").len(), 1);
    buttons_named(&h, "Show all")[0].invoke_accessible_default_action();
    let _ = render(&h);
    // A pointer click on the text takes the focus into the pane (the pane is one focus scope).
    let title = ElementHandle::find_by_accessible_label(&h.component, "Title: Out of office")
        .next()
        .expect("the title");
    let (p, s) = (title.absolute_position(), title.size());
    click(
        &h,
        slint::LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0),
    );
    let f = render(&h);
    let viewer_y = |h: &Harness<MainWindow>| {
        ElementHandle::find_by_accessible_label(&h.component, "Preview")
            .next()
            .expect("the preview card")
            .absolute_position()
            .y
    };
    let pane = ElementHandle::find_by_accessible_label(&h.component, "Details")
        .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Groupbox))
        .expect("the detail pane");
    let (pp, ps) = (pane.absolute_position(), pane.size());
    // The thumb (3 px wide at rest, centred 4 px in from the edge) is drawn: the pixels there are not the surface's.
    // The reference is the same pane with a short text: no thumb, the same background.
    let short = window((1280, 720), false);
    short
        .component
        .window()
        .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
    short.component.set_detail(detail_sample());
    let short_frame = render(&short);
    let thumb_px = |f: &Frame| {
        let x = (pp.x + ps.width - 4.0 - 2.0) as u32;
        let y0 = pp.y as u32 + 8;
        let y1 = (pp.y + ps.height) as u32 - 8;
        (y0..y1)
            .filter(|y| f.pixel(x, *y) != short_frame.pixel(x, *y))
            .count()
    };
    assert!(thumb_px(&f) > 20, "no scrollbar thumb: {} px", thumb_px(&f));
    let before = viewer_y(&h);
    let press = |k: Key| {
        let w = h.component.window();
        let t: slint::SharedString = k.into();
        w.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: t.clone() });
        w.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: t });
    };
    press(Key::PageDown);
    h.settle();
    let after_page = viewer_y(&h);
    assert!(
        after_page < before - 100.0,
        "PgDn scrolls a page: {before} -> {after_page}"
    );
    press(Key::End);
    h.settle();
    let at_end = viewer_y(&h);
    assert!(at_end <= after_page, "End goes to the bottom: {at_end}");
    let card = ElementHandle::find_by_accessible_label(&h.component, "Preview")
        .next()
        .expect("the preview card");
    assert!(
        card.absolute_position().y + card.size().height <= pp.y + ps.height + 1.0,
        "the end of the card is in view: ends at {} in a pane ending at {}",
        card.absolute_position().y + card.size().height,
        pp.y + ps.height
    );
    press(Key::PageUp);
    h.settle();
    assert!(viewer_y(&h) > at_end, "PgUp scrolls back up");
    press(Key::Home);
    h.settle();
    assert!(
        (viewer_y(&h) - before).abs() < 0.5,
        "Home returns to the top"
    );
    // Space opens the viewer (the pane has the focus, so the list's own Space does not run).
    let opened = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    {
        let opened = opened.clone();
        h.component
            .on_viewer_requested(move |_| opened.set(opened.get() + 1));
    }
    press(Key::Space);
    assert_eq!(opened.get(), 1, "Space in the pane opens the viewer");
    // A chord is not the pane's: Ctrl+End does not scroll.
    {
        let w = h.component.window();
        let end: slint::SharedString = Key::End.into();
        w.dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: Key::Control.into(),
        });
        w.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: end.clone() });
        w.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: end });
        w.dispatch_event(slint::platform::WindowEvent::KeyReleased {
            text: Key::Control.into(),
        });
    }
    h.settle();
    assert!(
        (viewer_y(&h) - before).abs() < 0.5,
        "Ctrl+End is left to the host"
    );
    // A new item opens at its top, even after the last one was scrolled to its end.
    press(Key::End);
    h.settle();
    assert!(viewer_y(&h) < before - 100.0, "scrolled to the end first");
    let mut other = long_detail();
    other.title = "Another item".into();
    h.component.set_detail(other);
    h.settle();
    assert!(
        (viewer_y(&h) - before).abs() < 0.5,
        "a new item starts at the top: {} vs {before}",
        viewer_y(&h)
    );
    // Esc hands the focus back to the item list.
    assert!(!h.component.get_items_focused());
    press(Key::Escape);
    h.settle();
    assert!(h.component.get_items_focused(), "Esc returns to the list");
}

/// The detail pane's preview card starts 12 px (`Space.s3`) under the title, not after a hole: the spare height of
/// the scrolled layout used to stretch the title's box by 32 px.
/// The item viewer ("Open in viewer", and Space on a Panel row) is the other surface that shows an item's whole text: it
/// draws the overlay scrollbar's thumb when the text overflows, and `PgDn` / `PgUp` / `End` / `Home` scroll it.
#[allow(
    clippy::many_single_char_names,
    reason = "pixel arithmetic: the card's position and size, the frame and a pixel column read best short"
)]
#[test]
fn a_long_viewer_text_scrolls_by_key_and_shows_a_scrollbar() {
    use i_slint_backend_testing::ElementHandle;
    use slint::platform::Key;
    let open = |text: &str| {
        let h = window((1280, 720), false);
        h.component
            .window()
            .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
        h.component.set_viewer(snipdeck_ui::ViewerData {
            open: true,
            title: "Out of office".into(),
            text: text.into(),
            ..snipdeck_ui::ViewerData::default()
        });
        h
    };
    let long = "A line of a long note that goes on and on. ".repeat(400);
    let short = open("Short.");
    let short_frame = render(&short);
    let h = open(long.trim_end());
    let f = render(&h);
    let body = ElementHandle::find_by_accessible_label(&h.component, long.trim_end())
        .next()
        .expect("the text");
    let (tp, ts) = (body.absolute_position(), body.size());
    // The thumb sits just right of the text, in the card's scrollbar gutter: pixels there differ from a viewer with
    // short text (no overflow, no thumb) laid out the same way.
    let diff: usize = (0_u8..24)
        .map(|k| {
            let x = (tp.x + ts.width + f32::from(k)) as u32;
            (tp.y as u32..tp.y as u32 + 500)
                .filter(|y| f.pixel(x, *y) != short_frame.pixel(x, *y))
                .count()
        })
        .sum();
    assert!(diff > 20, "no scrollbar thumb in the viewer: {diff} px");
    let text_y = |h: &Harness<MainWindow>| {
        ElementHandle::find_by_accessible_label(&h.component, long.trim_end())
            .next()
            .expect("the text")
            .absolute_position()
            .y
    };
    let top = text_y(&h);
    let press = |k: Key| {
        let w = h.component.window();
        let t: slint::SharedString = k.into();
        w.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: t.clone() });
        w.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: t });
    };
    press(Key::PageDown);
    h.settle();
    let page = text_y(&h);
    assert!(page < top - 100.0, "PgDn scrolls a page: {top} -> {page}");
    press(Key::End);
    h.settle();
    let end = text_y(&h);
    assert!(end <= page, "End goes to the bottom: {end}");
    press(Key::PageUp);
    h.settle();
    assert!(text_y(&h) > end, "PgUp scrolls back up");
    press(Key::Home);
    h.settle();
    assert!((text_y(&h) - top).abs() < 0.5, "Home returns to the top");
}

#[test]
fn the_detail_preview_sits_12_px_under_its_title() {
    use i_slint_backend_testing::ElementHandle;
    let h = window((1280, 720), false);
    h.component.set_detail(detail_sample());
    let _ = render(&h);
    let one = |label: &str| {
        ElementHandle::find_by_accessible_label(&h.component, label)
            .next()
            .unwrap_or_else(|| panic!("no {label}"))
    };
    let title = one("Title: Out of office");
    let preview = one("Preview");
    let gap = preview.absolute_position().y - (title.absolute_position().y + title.size().height);
    assert!((gap - 12.0).abs() < 0.5, "title to preview: {gap} px");
    // One line of the 16 px title, not a stretched box.
    assert!(
        title.size().height <= 24.5,
        "title box: {} px",
        title.size().height
    );
}

#[test]
fn main_window_with_the_detail_pane() {
    let h = window((1280, 720), false);
    h.component.set_board_name("Work".into());
    h.component.set_detail(detail_sample());
    assert_golden("main-detail-light", &render(&h));
    drop(h);
    let h = window((1280, 720), true);
    let mut empty = detail_sample();
    empty.has_item = false;
    h.component.set_detail(empty);
    assert_golden("main-detail-empty-dark", &render(&h));
}

/// Blind test 1, L5: the bulk bar's Tag and Move to list popups opened 170px above their button. Each popup opens
/// right against the button that opened it (within the dropdown gap), with no tags, a few, or many.
#[test]
fn bulk_bar_popups_open_against_their_button() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    let entry = |label: &str| snipdeck_ui::ChoiceEntry {
        label: label.into(),
        ..Default::default()
    };
    let one = |h: &Harness<MainWindow>, label: &str, role: AccessibleRole| -> ElementHandle {
        ElementHandle::find_by_accessible_label(&h.component, label)
            .find(|e| e.accessible_role() == Some(role))
            .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
    };
    // One harness: each new harness restarts the test clock, and the clock must only go forward.
    let h = window(SIZE, false);
    let rows = fixture::set_rows(&h.component, fixture::sample_rows());
    for i in 1..4 {
        let mut row = slint::Model::row_data(&*rows, i).expect("row");
        row.selected = true;
        slint::Model::set_row_data(&*rows, i, row);
    }
    h.component.set_selected_count(3);
    for (button, popup) in [("Tags…", "Tags"), ("Move to list…", "Move to list")] {
        for n in [0_usize, 2, 12] {
            let names: Vec<_> = (0..n).map(|i| entry(&format!("entry {i}"))).collect();
            h.component
                .set_tag_choices(ModelRc::new(VecModel::from(names.clone())));
            h.component
                .set_move_choices(ModelRc::new(VecModel::from(names)));
            h.component.window().request_redraw();
            let _ = render(&h);
            let b = one(&h, button, AccessibleRole::Button);
            let (bp, bs) = (b.absolute_position(), b.size());
            click(
                &h,
                slint::LogicalPosition::new(bp.x + bs.width / 2.0, bp.y + bs.height / 2.0),
            );
            h.advance(std::time::Duration::from_millis(100));
            h.component.window().request_redraw();
            let _ = render(&h);
            assert!(
                h.component.get_menu_open(),
                "{button} opened its popup (clicked at {bp:?} {bs:?})"
            );
            let p = one(&h, popup, AccessibleRole::List);
            let (b_top, b_bottom) = (
                b.absolute_position().y,
                b.absolute_position().y + b.size().height,
            );
            let (p_top, p_bottom) = (
                p.absolute_position().y,
                p.absolute_position().y + p.size().height,
            );
            let gap = if p_bottom <= b_top {
                b_top - p_bottom
            } else {
                p_top - b_bottom
            };
            assert!(
                (0.0..=8.0).contains(&gap),
                "{button} with {n} entries: the popup [{p_top}..{p_bottom}] is {gap}px from the button [{b_top}..{b_bottom}]"
            );
            let esc = slint::platform::Key::Escape;
            h.component
                .window()
                .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: esc.into() });
            h.component
                .window()
                .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: esc.into() });
            h.advance(std::time::Duration::from_millis(100));
            h.component.window().request_redraw();
            let _ = render(&h);
            assert!(
                !h.component.get_menu_open(),
                "Escape closed the {popup} popup"
            );
        }
    }
}

/// Blind test 5, M16: the Detail pane's Tab stop shows a focus ring when Tab (not a click) put the keyboard there.
#[test]
fn the_detail_pane_shows_a_ring_for_tab_focus_and_not_for_a_click() {
    use i_slint_backend_testing::ElementHandle;
    use slint::platform::Key;
    let h = window((1280, 720), false);
    h.component.set_detail(detail_sample());
    let at_rest = render(&h);
    let pane = ElementHandle::find_by_accessible_label(&h.component, "Details")
        .find(|e| e.accessible_role().is_some())
        .expect("the Detail pane");
    let (at, size) = (pane.absolute_position(), pane.size());
    let (x, y) = (at.x as u32 + 1, at.y as u32 + size.height as u32 / 2);
    let mut tabs = 0;
    while snipdeck_ui::layout::focus_label(h.component.window()) != "Details" {
        support::press(h.component.window(), &support::key(Key::Tab));
        tabs += 1;
        assert!(tabs < 60, "Tab never reached the Detail pane");
    }
    let tabbed = render(&h);
    assert_ne!(
        tabbed.pixel(x, y),
        at_rest.pixel(x, y),
        "the pane's left edge shows a ring after Tab"
    );
}

/// Round 7, L11: in high contrast the example text of an empty field is the system's grey, not the colour of typed text.
#[test]
fn hc_example_text_is_grey_text() {
    const HC_GREY: [u8; 3] = [0x3F, 0xF2, 0x3F];
    let h = window(SIZE, true);
    h.component
        .global::<SystemLook<'_>>()
        .set_high_contrast(true);
    let f = render(&h);
    // Inside the search field, right of its glyph.
    assert!((278..460).any(|x| (8..36).any(|y| f.pixel(x, y) == HC_GREY)));
}

/// Blind round 7, L10: in high contrast the copy icon of a colour format is not drawn in the switched-off grey.
#[test]
fn hc_colour_copy_icons_are_not_switched_off_grey() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    const HC_GREY: [u8; 3] = [0x3F, 0xF2, 0x3F];
    let h = window((1100, 900), true);
    let ui = &h.component;
    ui.global::<SystemLook<'_>>().set_high_contrast(true);
    ui.set_colour_block_shown(true);
    ui.set_colour_block_formats(ModelRc::new(VecModel::from(vec![ColourFormatCell {
        label: "HEX".into(),
        value: "#3a7bd5".into(),
    }])));
    let f = render(&h);
    let row = ElementHandle::find_by_accessible_label(ui, "Copy HEX #3a7bd5")
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .expect("the HEX row");
    let (at, size) = (row.absolute_position(), row.size());
    let end = (at.x + size.width) as u32;
    let grey = (end - 40..end)
        .flat_map(|x| (at.y as u32..(at.y + size.height) as u32).map(move |y| (x, y)))
        .filter(|(x, y)| f.pixel(*x, *y) == HC_GREY)
        .count();
    assert_eq!(grey, 0, "the copy icon is drawn as switched off");
}

/// Blind round 7, H7: in high contrast the chosen row of a list that opens from a field is ringed.
#[test]
fn hc_the_chosen_row_of_a_drop_down_can_be_seen() {
    let rows = |chosen: i32| {
        let h = Harness::new(DropdownWindow::new, 240, 160);
        let ui = &h.component;
        ui.global::<SystemLook<'_>>().set_high_contrast(true);
        ui.set_options(ModelRc::new(VecModel::from(vec![
            SharedString::from("Appearance"),
            SharedString::from("Panel layout"),
        ])));
        ui.set_hl(chosen);
        let f = h.render_settled();
        (0..240)
            .flat_map(|x| (0..160).map(move |y| (x, y)))
            .map(|(x, y)| f.pixel(x, y))
            .collect::<Vec<_>>()
    };
    assert!(rows(0) != rows(1), "the two choices look the same");
}
