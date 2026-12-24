//! Screenshot tests for the Panel window in the states the design calls out (light, dark, 225% text,
//! empty, no results, long titles, 20+ rows scrolled, toast), plus pixel measurements of the
//! layout claims in DESIGN.md §5 and §6.
//!
//! Goldens: `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test panel`, then look at every PNG.
//! Goldens use only glyphs IBM Plex has (no CJK, no U+21B5: system fallback fonts differ per machine); the pixel
//! assertions below do not depend on glyph shapes.

use slint::{ComponentHandle, Global, ModelRc, VecModel};
use snipdeck_ui::{
    PanelLayout, PanelWindow, SystemLook, ToastKind,
    testing::{Frame, Harness, assert_golden},
};

#[path = "support/panel_fixture.rs"]
mod fixture;

const SIZE: (u32, u32) = (320, 560);

// Palette values from design/tokens/palette.json.
const APP_LIGHT: [u8; 3] = [0xF5, 0xF3, 0xF1];
const APP_DARK: [u8; 3] = [0x11, 0x0F, 0x0D];
const BORDER_SUBTLE_LIGHT: [u8; 3] = [0xDE, 0xDC, 0xD8];
const BORDER_SUBTLE_DARK: [u8; 3] = [0x20, 0x1E, 0x1B];
const BORDER_DEFAULT_LIGHT: [u8; 3] = [0xC6, 0xC4, 0xC0];
const BORDER_DEFAULT_DARK: [u8; 3] = [0x2D, 0x2B, 0x28];
const ACCENT: [u8; 3] = [0x28, 0x70, 0xD4];

fn panel(size: (u32, u32), dark: bool) -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, size.0, size.1);
    h.component.set_dark(dark);
    fixture::populate(&h.component);
    h
}

fn render(h: &Harness<PanelWindow>) -> Frame {
    // `changed` handlers (scroll-into-view) run during a frame; settle until nothing more changes.
    h.render_settled()
}

/// The window is the active one, so the search field has the focus it is given on open.
fn activate(h: &Harness<PanelWindow>) {
    use slint::platform::WindowEvent;
    h.component
        .window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    let _ = render(h);
}

/// Types `keys` as the keyboard does: the first printable character pulls the focus into the search field.
fn type_keys(h: &Harness<PanelWindow>, keys: &[slint::SharedString]) {
    use slint::platform::WindowEvent;
    for text in keys {
        h.component
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        h.component
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: text.clone() });
    }
    h.component.window().request_redraw();
}

/// The shipped Panel: the List layout is the default.
fn list_panel(size: (u32, u32), dark: bool) -> Harness<PanelWindow> {
    panel(size, dark)
}

#[test]
fn panel_light() {
    let h = list_panel(SIZE, false);
    h.component.set_selected_index(1);
    assert_golden("panel-light", &render(&h));
}

/// A Panel docked to the left: the same window, grab strip and all (and no outer-edge grips).
#[test]
fn panel_docked_left_keeps_the_grab_strip() {
    let h = list_panel(SIZE, false);
    h.component.set_dock_edge(1);
    assert_golden("panel-docked-left-light", &render(&h));
}

#[test]
fn panel_docked_top_dark_keeps_the_grab_strip() {
    let h = list_panel(SIZE, true);
    h.component.set_dock_edge(3);
    assert_golden("panel-docked-top-dark", &render(&h));
}

/// A drag held at a screen edge: the accent frame and "Release to dock" over the Panel, and the strip's pill wide
/// and in the accent colour.
#[test]
fn panel_drag_held_at_an_edge_says_release_to_dock() {
    for (dark, name) in [
        (false, "panel-dock-preview-light"),
        (true, "panel-dock-preview-dark"),
    ] {
        let h = list_panel(SIZE, dark);
        h.component.set_dragging(true);
        h.component.set_dock_preview(2);
        assert_golden(name, &render(&h));
    }
}

/// A drag held at the top edge: the Panel is shown as short as a top dock is, and the frame and the badge fit
/// in it.
#[test]
fn panel_drag_held_at_the_top_edge_fits_a_short_dock() {
    let h = list_panel((SIZE.0, 260), false);
    h.component.set_dragging(true);
    h.component.set_dock_preview(3);
    assert_golden("panel-dock-preview-top-light", &render(&h));
}

/// "Release to dock" is text on the accent badge: 4.5:1 in both themes, and the badge 3:1 against the Panel.
#[test]
fn release_to_dock_reads_on_its_badge_in_both_themes() {
    for (dark, bg) in [(false, APP_LIGHT), (true, APP_DARK)] {
        let h = panel(SIZE, dark);
        h.component.set_dragging(true);
        h.component.set_dock_preview(2);
        let f = render(&h);
        // The badge is in the middle of the Panel; its fill is the colour most of its middle wears.
        let (mid_x, mid_y) = (SIZE.0 / 2, SIZE.1 / 2);
        let pixels: Vec<[u8; 3]> = (mid_x - 30..mid_x + 30)
            .flat_map(|x| (mid_y - 6..mid_y + 6).map(move |y| (x, y)))
            .map(|(x, y)| f.pixel(x, y))
            .collect();
        let mut counts = std::collections::HashMap::new();
        for p in &pixels {
            *counts.entry(*p).or_insert(0_usize) += 1;
        }
        let fill = counts
            .into_iter()
            .max_by_key(|&(_, n)| n)
            .map(|(p, _)| p)
            .expect("pixels");
        let label = pixels
            .iter()
            .map(|p| contrast(*p, fill))
            .fold(0.0_f64, f64::max);
        assert!(
            label >= 4.5,
            "dark={dark}: the label is {label:.2}:1 on its badge"
        );
        assert!(
            contrast(fill, bg) >= 3.0,
            "dark={dark}: the badge is {:.2}:1 against the Panel",
            contrast(fill, bg)
        );
    }
}

/// A floating Panel while it is dragged: only the pill says so.
#[test]
fn panel_dragged_floating_shows_the_accent_pill_and_no_frame() {
    let h = list_panel(SIZE, false);
    h.component.set_dragging(true);
    assert_golden("panel-dragging-light", &render(&h));
}

#[test]
fn panel_dark() {
    let h = list_panel(SIZE, true);
    h.component.set_selected_index(1);
    assert_golden("panel-dark", &render(&h));
}

/// Top y of the first run of `colour` down column `x`.
fn first_y_of(f: &Frame, x: u32, colour: [u8; 3]) -> Option<u32> {
    (0..SIZE.1).find(|&y| f.pixel(x, y) == colour)
}

/// Top y of the Enter-target row: found by its 2px accent bar at the left edge (which starts 4px below the row's top,
/// a 20px vertical run, so no header control matches), then checked to wear `colour` beside the bar.
fn first_row_of(f: &Frame, x: u32, colour: [u8; 3]) -> Option<u32> {
    let bar_top = (0..SIZE.1.saturating_sub(20))
        .find(|&y| (0..12).any(|bx| (y..y + 20).all(|yy| f.pixel(bx, yy) == ACCENT)))?;
    let top = bar_top.checked_sub(4)?;
    (f.pixel(x, top + 2) == colour).then_some(top)
}

const SELECTED_LIGHT: [u8; 3] = [0xD0, 0xE3, 0xFE];
const HOVER_LIGHT: [u8; 3] = [0xEB, 0xE9, 0xE7];
const SELECTED_DARK: [u8; 3] = [0x05, 0x30, 0x6A];
/// The keyboard cursor row while nothing is selected: the hover fill (plus the accent bar), not the selection fill, so
/// it does not read as chosen (owner, 2026-11-23).
const CURSOR_LIGHT: [u8; 3] = HOVER_LIGHT;
const CURSOR_DARK: [u8; 3] = [0x20, 0x1E, 0x1B];

#[test]
fn panel_row_hover_light() {
    let h = list_panel(SIZE, false);
    h.component.set_selected_index(1);
    let f = render(&h);
    // Row stride: a 56px row and the 6px gap of the comfortable list.
    let top = first_row_of(&f, 150, CURSOR_LIGHT).expect("the cursor row is drawn");
    assert!(
        first_y_of(&f, 150, SELECTED_LIGHT).is_none(),
        "the cursor row does not wear the selection fill"
    );
    let hover_y = u16::try_from(top + 2 * 62 + 28).unwrap();
    h.component
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(150.0, f32::from(hover_y)),
        });
    let f = render(&h);
    assert_eq!(
        f.pixel(150, u32::from(hover_y) - 20),
        HOVER_LIGHT,
        "the hovered row is filled with bg.hover"
    );
    assert_eq!(
        f.pixel(150, top + 62 + 50),
        [0xFB, 0xFA, 0xF7],
        "an idle row stays on the surface"
    );
    assert_golden("panel-row-hover-light", &f);
}

#[test]
fn panel_row_selected_sensitive_dark() {
    let h = list_panel(SIZE, true);
    h.component.set_selected_index(4);
    let f = render(&h);
    assert!(
        first_row_of(&f, 150, CURSOR_DARK).is_some(),
        "the sensitive cursor row is drawn"
    );
    assert_golden("panel-row-selected-sensitive-dark", &f);
}

#[test]
fn panel_no_target_light() {
    let h = list_panel(SIZE, false);
    h.component.set_target_name("".into());
    h.component.set_target_title("".into());
    h.component.set_selected_index(1);
    assert_golden("panel-no-target-light", &render(&h));
}

/// 225% at 360 wide (Panel v2 leftovers): the pinned chips show a readable title (their glyph goes when it would
/// leave one letter), and the tab label, the pinned chips and the row numbers all start at x16.
#[test]
fn at_225_percent_the_chips_read_and_the_content_starts_at_x16() {
    let h = panel((360, 760), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    h.component.set_selected_index(1);
    let f = render(&h);
    let ink = |x0: u32, x1: u32, y0: u32, y1: u32| -> Vec<u32> {
        (x0..x1)
            .filter(|&x| {
                (y0..y1).any(|y| {
                    let p = f.pixel(x, y);
                    u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 330
                })
            })
            .collect()
    };
    // First chip: x8..125, y142..176 (the strip sits under the tab row).
    let chip = ink(8, 125, 142, 176);
    assert!(
        chip.len() >= 52,
        "the chip shows a word, not a letter: {} ink columns",
        chip.len()
    );
    assert!(
        chip.first().is_some_and(|&x| (16..=20).contains(&x)),
        "chip title starts at x16: {chip:?}"
    );
    // Row 1's number (digit ink starts within 4px of the 16px cell) and the tab label (the first tab).
    let number = ink(0, 40, 209, 249);
    assert!(
        number.first().is_some_and(|&x| (16..=20).contains(&x)),
        "number gutter starts at x16: {number:?}"
    );
    let tab = ink(0, 60, 99, 129);
    assert!(
        tab.first().is_some_and(|&x| (16..=19).contains(&x)),
        "tab label starts at x16: {tab:?}"
    );
}

#[test]
fn panel_at_225_percent_text_size() {
    let h = panel((360, 760), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    h.component.set_selected_index(1);
    assert_golden("panel-scale-light", &render(&h));
}

/// O50: the header's Select mode (a checkbox on each row, two marked) and Delete mode (a delete button on each row, one
/// row collapsed to "Deleted · Undo"), light and dark.
#[test]
fn panel_select_and_delete_modes() {
    for (dark, tag) in [(false, "light"), (true, "dark")] {
        let h = panel(SIZE, dark);
        h.component.set_select_mode(true);
        let mut rows = fixture::sample_rows();
        rows[1].marked = true;
        rows[3].marked = true;
        fixture::set_rows(&h.component, rows);
        h.component.set_marked_count(2);
        assert_golden(&format!("panel-select-mode-{tag}"), &render(&h));

        let h = panel(SIZE, dark);
        h.component.set_delete_mode(true);
        let mut rows = fixture::sample_rows();
        rows[1].deleted_pending = true;
        // As the app draws it: the live rows after the collapsed one count on from it (1, 2, 3, 4, 5).
        for (i, row) in rows.iter_mut().enumerate() {
            row.ghosts_before = i32::from(i > 1);
        }
        fixture::set_rows(&h.component, rows);
        h.component
            .set_quick_rows(ModelRc::new(VecModel::from(vec![0, 2, 3, 4, 5])));
        assert_golden(&format!("panel-delete-mode-{tag}"), &render(&h));
    }
}

/// v1.1 slice 3b: a group inside the list. An expanded header with its two indented items, the header selected (focus
/// ring), and a collapsed header below with its count. Numbers skip the headers.
#[test]
fn panel_with_a_group_light_dark_and_cards() {
    for (layout, dark, name) in [
        (PanelLayout::List, false, "panel-group-light"),
        (PanelLayout::List, true, "panel-group-dark"),
        (PanelLayout::Cards, false, "panel-group-cards-light"),
    ] {
        let h = panel(SIZE, dark);
        let mut rows = fixture::sample_rows();
        rows.truncate(4);
        let header = |title: &str, count: i32, collapsed: bool| snipdeck_ui::PanelRow {
            title: title.into(),
            is_header: true,
            group_count: count,
            group_collapsed: collapsed,
            group_colour: -1,
            ..Default::default()
        };
        rows.insert(0, header("Replies", 2, false));
        rows[1].depth = 1;
        rows[2].depth = 1;
        rows.push(header("Archive", 5, true));
        for (i, row) in rows.iter_mut().enumerate() {
            row.ghosts_before = i32::from(i > 0 && i < 5);
        }
        rows[5].ghosts_before = 1;
        fixture::set_rows(&h.component, rows);
        h.component.set_layout(layout);
        // The host sets this whenever a header is shown (a header spans the whole width).
        h.component.set_has_groups(true);
        h.component.set_selected_index(0);
        assert_golden(name, &render(&h));
    }
}

/// O50: the header (board, search, New, pin, More, close) and the Delete-mode strip (Select | Delete, Clear list, Done) still fit at text scale 1.5
/// and 2.0, in a window wide enough for the larger text (the Panel's minimum width grows with the text size).
#[test]
fn panel_header_and_strip_at_text_scale_150_and_200() {
    for (scale, size, name) in [
        (1.5_f32, (480, 720), "panel-strip-150-light"),
        (2.0, (640, 900), "panel-strip-200-light"),
    ] {
        let h = panel(size, false);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        h.component.set_delete_mode(true);
        assert_golden(name, &render(&h));
    }
}

#[test]
fn panel_empty_list_and_no_results_and_no_lists() {
    let h = panel(SIZE, false);
    fixture::set_rows(&h.component, Vec::new());
    assert_golden("panel-empty-light", &render(&h));

    h.component.set_add_list_name("Everyday".into());
    h.component.set_query("zzz".into());
    assert_golden("panel-no-results-light", &render(&h));
    drop(h);

    let dark = panel(SIZE, true);
    fixture::set_rows(&dark.component, Vec::new());
    dark.component.set_add_list_name("Everyday".into());
    dark.component.set_query("zzz".into());
    assert_golden("panel-no-results-dark", &render(&dark));
    drop(dark);

    let none = panel(SIZE, false);
    fixture::set_rows(&none.component, Vec::new());
    none.component.set_tabs(ModelRc::new(VecModel::default()));
    none.component.set_pinned(ModelRc::new(VecModel::default()));
    assert_golden("panel-no-lists-light", &render(&none));
}

/// The Compact and Cards layouts at rest (Panel v2 spec 3): the second row selected, the first and the fourth idle.
#[test]
fn panel_compact_and_cards_layouts() {
    for (layout, size, dark, name) in [
        (PanelLayout::Compact, SIZE, false, "panel-compact-light"),
        (PanelLayout::Compact, SIZE, true, "panel-compact-dark"),
        (PanelLayout::Cards, SIZE, false, "panel-cards-light"),
        (PanelLayout::Cards, SIZE, true, "panel-cards-dark"),
        (
            PanelLayout::Cards,
            (280, 560),
            false,
            "panel-cards-280-light",
        ),
    ] {
        let h = panel(size, dark);
        h.component.set_layout(layout);
        h.component.set_selected_index(1);
        assert_golden(name, &render(&h));
    }
}

/// Rich paste: an item that keeps HTML or RTF shows a quiet "Formatted" chip left of the stack mark and the actions (the
/// third row also carries a stack mark, the second is selected with its actions shown).
#[test]
fn panel_formatted_rows_show_the_mark() {
    for (layout, dark, name) in [
        (PanelLayout::List, false, "panel-formatted-light"),
        (PanelLayout::List, true, "panel-formatted-dark"),
        (PanelLayout::Compact, false, "panel-formatted-compact-light"),
    ] {
        let h = panel(SIZE, dark);
        h.component.set_layout(layout);
        let mut rows = fixture::sample_rows();
        rows[0].formatted = true;
        rows[1].formatted = true;
        rows[2].formatted = true;
        rows[2].stack_position = 1;
        fixture::set_rows(&h.component, rows);
        h.component.set_selected_index(1);
        assert_golden(name, &render(&h));
    }
}

/// The Menu switcher (Panel v2 spec 3): no tab row, "Board · List" in the header, and its menu open.
#[test]
fn panel_with_the_menu_switcher_closed_and_open() {
    let h = panel(SIZE, false);
    h.component.set_lists_in_menu(true);
    assert_golden("panel-lists-menu-light", &render(&h));
    h.component.set_recent_available(true);
    h.component.set_board_menu_open(true);
    assert_golden("panel-lists-menu-open-light", &render(&h));
}

/// The Recent list with the three kinds of entry: copied text, a picture (thumbnail) and files.
#[test]
fn panel_recent_rows_show_text_a_thumbnail_and_files() {
    use snipdeck_ui::{ItemKind, RecentRow};
    // A 48 x 32 gradient stands in for a thumbnail.
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(48, 32);
    for (i, px) in pixels.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (
            u8::try_from(i % 48).unwrap_or(0),
            u8::try_from(i / 48).unwrap_or(0),
        );
        *px = slint::Rgba8Pixel::new(x * 5, 120, 255 - y * 7, 255);
    }
    let thumb = slint::Image::from_rgba8(pixels);
    let row = |id, preview: &str, app: &str, kind, image| RecentRow {
        id,
        preview: preview.into(),
        app: app.into(),
        age_minutes: 3,
        kind,
        image,
    };
    let h = panel(SIZE, false);
    h.component.set_recent_available(true);
    h.component.set_recent_open(true);
    h.component
        .set_recent_rows(ModelRc::new(VecModel::from(vec![
            row(
                1,
                "Meeting notes for Thursday",
                "Notepad",
                ItemKind::Text,
                slint::Image::default(),
            ),
            row(2, "640 \u{d7} 360", "Snipping Tool", ItemKind::Image, thumb),
            row(
                3,
                "report.pdf, budget.xlsx",
                "Explorer",
                ItemKind::File,
                slint::Image::default(),
            ),
        ])));
    assert_golden("panel-recent-rows-light", &render(&h));
}

/// final2 #4: the Recent cursor row uses the list cursor look (faint fill + accent bar), not the blue selection fill.
#[test]
fn recent_cursor_row_wears_cursor_look() {
    use snipdeck_ui::{ItemKind, RecentRow};
    let h = panel(SIZE, false);
    h.component.set_recent_available(true);
    h.component.set_recent_open(true);
    let rows: Vec<_> = (1..=3)
        .map(|id| RecentRow {
            id,
            preview: format!("row {id}").into(),
            app: "App".into(),
            age_minutes: 3,
            kind: ItemKind::Text,
            image: slint::Image::default(),
        })
        .collect();
    h.component
        .set_recent_rows(ModelRc::new(VecModel::from(rows)));
    let f = render(&h);
    let top = first_row_of(&f, 150, HOVER_LIGHT).expect("cursor row: accent bar + faint fill");
    assert_ne!(f.pixel(150, top + 2), SELECTED_LIGHT);
}

#[test]
fn panel_long_titles_in_both_layouts() {
    for (view, name) in [
        (PanelLayout::Compact, "panel-awkward-compact-light"),
        (PanelLayout::List, "panel-awkward-comfortable-light"),
    ] {
        let h = panel((300, 480), false);
        fixture::set_rows(&h.component, fixture::awkward_rows());
        h.component.set_layout(view);
        h.component.set_query("w".into());
        assert_golden(name, &render(&h));
    }
}

#[test]
fn panel_with_many_rows_scrolled_shows_both_deck_edges() {
    let h = panel(SIZE, false);
    fixture::set_rows(&h.component, fixture::numbered_rows(24));
    // Navigate after the first frame, as a person does: the jump lands on a row the list has not built.
    let _ = render(&h);
    h.component.set_selected_index(15);
    let frame = render(&h);
    assert!(
        h.component.get_scroll_y() < -100.0 && h.component.get_scroll_y() > -1100.0,
        "scrolled mid-list (the deck fades into both edges): {}",
        h.component.get_scroll_y()
    );
    assert_golden("panel-scrolled-light", &frame);
}

/// Blind test 2 L1: the list draws nothing over its last visible row (the `DeckEdge` bars were removed). In a list
/// scrolled mid-way the 10px just above the footer is clear: no pixel there is more than a few levels off the app background.
#[test]
fn a_scrolled_list_draws_nothing_dark_in_the_10px_above_the_footer() {
    // A little slack for anti-aliased row edges; the removed bars were a card edge far darker than this.
    const SLACK: u8 = 6;
    for dark in [false, true] {
        let h = panel(SIZE, dark);
        fixture::set_rows(&h.component, fixture::numbered_rows(24));
        let _ = render(&h);
        h.component.set_selected_index(15);
        let frame = render(&h);
        assert!(
            h.component.get_scroll_y() < -100.0,
            "scrolled: {}",
            h.component.get_scroll_y()
        );
        let footer_top = SIZE.1 - FOOTER_H;
        for y in (footer_top - 10)..footer_top {
            // The app background of this line: the margin left of the rows.
            let bg = frame.pixel(4, y);
            for x in 8..SIZE.0 - 8 {
                let p = frame.pixel(x, y);
                for c in 0..3 {
                    assert!(
                        p[c].abs_diff(bg[c]) <= SLACK,
                        "dark {dark}: pixel ({x}, {y}) is {p:?}, off the background {bg:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn panel_copy_route_with_a_toast_in_dark() {
    let h = panel(SIZE, true);
    h.component.set_target_name("".into());
    h.component.set_toast_text("Copied".into());
    h.component.set_toast_kind(ToastKind::Success);
    assert_golden("panel-copy-toast-dark", &render(&h));
}

#[test]
fn panel_with_the_app_menu_open() {
    for (dark, name) in [
        (false, "panel-app-menu-light"),
        (true, "panel-app-menu-dark"),
    ] {
        let h = panel(SIZE, dark);
        h.component.set_app_menu_open(true);
        assert_golden(name, &render(&h));
    }
}

#[test]
fn panel_with_an_overflowing_pinned_strip_shows_scroll_buttons_not_a_fade() {
    let h = panel(SIZE, false);
    h.component
        .set_pinned(ModelRc::new(VecModel::from(fixture::pinned_n(12))));
    assert_golden("panel-pinned-overflow-light", &render(&h));
}

/// Search results as the app hands them over: every board is searched, each row says where it lives, and the match
/// in the title is marked.
fn search_rows() -> Vec<snipdeck_ui::PanelRow> {
    let mut rows = fixture::sample_rows();
    rows.truncate(3);
    for (row, (before, found, list)) in rows.iter_mut().zip([
        ("Thanks, ", "re", "Work · Everyday"),
        ("Invoice ", "re", "Work · Everyday"),
        ("Retry helper", "", "Work · Everyday"),
    ]) {
        row.mark_before = before.into();
        row.mark_text = found.into();
        row.list_name = list.into();
        row.list_color = fixture::TEAL_600;
    }
    // The first row also matches in its preview (cut around the match); the third only through a tag.
    rows[0].preview = "\u{2026}ver. I'll review it today and get back to you.".into();
    rows[0].preview_before = "\u{2026}ver. I'll ".into();
    rows[0].preview_match = "re".into();
    rows[2].tag_hit = "regex".into();
    rows
}

#[test]
fn panel_search_suggestions_drop_under_the_field_with_the_key_row_ringed() {
    let h = panel(SIZE, false);
    activate(&h);
    fixture::set_rows(&h.component, search_rows());
    type_keys(&h, &["r".into(), "e".into()]);
    let rows: Vec<snipdeck_ui::SuggestRow> =
        [("regex", 0), ("Reference", 1), ("reply", 2), ("retry", 2)]
            .into_iter()
            .map(|(text, kind)| snipdeck_ui::SuggestRow {
                text: text.into(),
                kind,
            })
            .collect();
    h.component.set_suggest_query("re".into());
    h.component
        .set_suggestions(slint::ModelRc::new(slint::VecModel::from(rows)));
    // Down enters the dropdown: the first row is highlighted and ringed.
    type_keys(&h, &[slint::platform::Key::DownArrow.into()]);
    assert_eq!(h.component.get_suggest_current(), 0);
    let f = render(&h);
    let ring = (4..300)
        .flat_map(|x| (80..140).map(move |y| (x, y)))
        .filter(|&(x, y)| f.pixel(x, y) == FOCUS_RING)
        .count();
    assert!(
        ring > 100,
        "the key-highlighted suggestion wears the ring: {ring}"
    );
    assert_golden("panel-suggest-light", &f);
}

/// The search suggestions are a solid surface at every text size: each row (`max(32px, line + 8px)`) lies inside the
/// `bg.overlay` surface, whatever is under the list (the result rows), so no row is drawn past it onto the page.
#[test]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "pixel positions inside a window of a few hundred pixels"
)]
fn panel_search_suggestions_are_a_solid_surface_at_every_text_size() {
    use i_slint_backend_testing::{AccessibleRole, ElementQuery};
    const OVERLAY: [[u8; 3]; 2] = [[0xFB, 0xFA, 0xF7], [0x20, 0x1E, 0x1B]];
    const HOVER: [[u8; 3]; 2] = [[0xEB, 0xE9, 0xE7], [0x2D, 0x2B, 0x28]];
    let words = ["regex", "Reference", "reply", "retry"];
    for (dark, scale) in [(false, 1.0), (true, 1.0), (false, 2.25), (true, 2.25)] {
        let h = panel((SIZE.0, 900), dark);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        activate(&h);
        fixture::set_rows(&h.component, search_rows());
        type_keys(&h, &["r".into(), "e".into()]);
        let rows: Vec<snipdeck_ui::SuggestRow> = words
            .iter()
            .map(|text| snipdeck_ui::SuggestRow {
                text: (*text).into(),
                kind: 2,
            })
            .collect();
        h.component.set_suggest_query("re".into());
        h.component
            .set_suggestions(slint::ModelRc::new(slint::VecModel::from(rows)));
        let f = render(&h);
        let mut items: Vec<_> = ElementQuery::from_root(&h.component)
            .match_accessible_role(AccessibleRole::ListItem)
            .find_all()
            .into_iter()
            .filter(|e| {
                e.accessible_label()
                    .is_some_and(|l| words.contains(&l.as_str()))
            })
            .map(|e| (e.absolute_position(), e.size()))
            .collect();
        items.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        assert_eq!(items.len(), words.len(), "dark {dark}, scale {scale}: rows");
        let i = usize::from(dark);
        for (n, (pos, size)) in items.iter().enumerate() {
            let cy = (pos.y + size.height / 2.0) as u32;
            for y in (cy - 2)..=(cy + 2) {
                // The right third of the row: past the label, before the edge.
                for x in ((pos.x + size.width * 0.66) as u32)..((pos.x + size.width - 6.0) as u32) {
                    let p = f.pixel(x, y);
                    assert!(
                        p == OVERLAY[i] || p == HOVER[i],
                        "dark {dark}, scale {scale}: row {n} at ({x}, {y}) is {p:?}, not the popup surface"
                    );
                }
            }
        }
        // The surface reaches past the last row (its 4px padding), not just up to it.
        let (pos, size) = items[items.len() - 1];
        let below = f.pixel(
            (pos.x + size.width / 2.0) as u32,
            (pos.y + size.height + 2.0) as u32,
        );
        assert_eq!(
            below, OVERLAY[i],
            "dark {dark}, scale {scale}: surface under the last row"
        );
    }
}

#[test]
fn panel_search_expanded_replaces_the_tabs_and_pins_and_marks_matches() {
    for (dark, name) in [(false, "panel-search-light"), (true, "panel-search-dark")] {
        let h = panel(SIZE, dark);
        // The field holds the focus as it does on open (spec 2.11), so the golden shows its ring (audit 2, item 9).
        activate(&h);
        fixture::set_rows(&h.component, search_rows());
        type_keys(&h, &["r".into(), "e".into()]);
        assert_eq!(h.component.get_query(), "re");
        h.component.set_selected_index(0);
        let f = render(&h);
        let ring = (4..200)
            .flat_map(|x| (44..90).map(move |y| (x, y)))
            .filter(|&(x, y)| f.pixel(x, y) == FOCUS_RING)
            .count();
        assert!(
            ring > 100,
            "the focused field wears its ring (dark={dark}): {ring}"
        );
        // Header 40, then the 72px search block; the list starts right under it (no tab row, no pinned strip).
        let hairline = if dark {
            BORDER_SUBTLE_DARK
        } else {
            BORDER_SUBTLE_LIGHT
        };
        assert_eq!(
            f.pixel(160, HEADER_H + 72 - 1),
            hairline,
            "the block's bottom hairline sits at y={} (dark={dark})",
            HEADER_H + 71
        );
        assert_golden(name, &f);
    }
}

/// WCAG relative luminance of an sRGB colour.
fn luminance(c: [u8; 3]) -> f64 {
    let lin = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn the_header_more_glyph_reads_at_3_to_1_against_the_header() {
    for (dark, bg) in [(false, APP_LIGHT), (true, APP_DARK)] {
        let h = panel(SIZE, dark);
        let f = render(&h);
        // The kebab button spans x 254..278 in the 320 wide header; its glyph is three dots.
        let best = (256..278)
            .flat_map(|x| (32..56).map(move |y| (x, y)))
            .map(|(x, y)| contrast(f.pixel(x, y), bg))
            .fold(0.0_f64, f64::max);
        assert!(
            best >= 3.0,
            "dark={dark}: the darkest glyph pixel is {best:.2}:1 against the header"
        );
    }
}

#[test]
fn the_grab_pill_reads_at_3_to_1_against_the_panel_in_both_themes_floating_and_docked() {
    for (dark, bg) in [(false, APP_LIGHT), (true, APP_DARK)] {
        for edge in [0, 1, 3] {
            let h = panel(SIZE, dark);
            h.component.set_dock_edge(edge);
            let f = render(&h);
            // The middle of the grab strip, the top 24 px of the Panel.
            let mid = SIZE.0 / 2;
            let best = (mid - 16..mid + 16)
                .flat_map(|x| (4..22).map(move |y| (x, y)))
                .map(|(x, y)| contrast(f.pixel(x, y), bg))
                .fold(0.0_f64, f64::max);
            assert!(
                best >= 3.0,
                "dark={dark} edge={edge}: the pill is {best:.2}:1 against the header"
            );
        }
    }
}

#[test]
fn a_search_marks_the_preview_match_and_a_tag_hit_reads_tag_name() {
    let h = panel(SIZE, false);
    fixture::set_rows(&h.component, search_rows());
    h.component.set_query("re".into());
    h.component.set_selected_index(2);
    let f = render(&h);
    let top = HEADER_H + 72;
    let row_h: u32 = 74;
    let marked_in = |row: u32| {
        (top + row * row_h..top + (row + 1) * row_h)
            .filter(|&y| (8..312).any(|x| f.pixel(x, y) == SEARCH_MARK_LIGHT))
            .count()
    };
    // Title mark (row 0 has both): taller than the preview span alone, so compare against row 2, which has neither.
    assert_eq!(marked_in(2), 0, "a tag hit marks nothing");
    assert!(
        marked_in(0) > 14,
        "row 0 marks the title and the preview match"
    );
    let mut quiet = search_rows();
    quiet[0].preview_match = "".into();
    quiet[0].preview_before = "".into();
    fixture::set_rows(&h.component, quiet);
    let without = render(&h);
    let title_only = (top..top + row_h)
        .filter(|&y| (8..312).any(|x| without.pixel(x, y) == SEARCH_MARK_LIGHT))
        .count();
    assert!(
        marked_in(0) > title_only,
        "the preview adds a span of its own"
    );
}

#[test]
fn a_search_match_is_a_filled_span_not_an_underline() {
    let h = panel(SIZE, false);
    fixture::set_rows(&h.component, search_rows());
    h.component.set_query("re".into());
    h.component.set_selected_index(2);
    let f = render(&h);
    let top = HEADER_H + 72;
    let (mut filled, mut lines) = (0, 0);
    for y in top..top + 30 {
        let run = (8..312)
            .filter(|&x| f.pixel(x, y) == SEARCH_MARK_LIGHT)
            .count();
        if run > 6 {
            filled += 1;
        }
        // An underline would be a thin full-width-of-the-word run on one row only.
        if run > 6 && (f.pixel(0, y) == SEARCH_MARK_LIGHT) {
            lines += 1;
        }
    }
    assert!(
        filled >= 12,
        "the span is a block at least 12px tall behind the match: {filled}"
    );
    assert_eq!(lines, 0);
}

#[test]
fn panel_search_always_shows_a_44px_strip_and_keeps_tabs_and_pins() {
    let h = panel(SIZE, false);
    activate(&h);
    h.component.set_search_always(true);
    // The field has the focus as on open: typing a letter and deleting it leaves it empty and focused.
    type_keys(
        &h,
        &[
            "r".into(),
            char::from(slint::platform::Key::Backspace)
                .to_string()
                .into(),
        ],
    );
    assert_eq!(h.component.get_query(), "");
    let f = render(&h);
    // Tabs bottom hairline sits under the 44px strip, header 40 + strip 44 + tabs 32.
    assert_eq!(
        f.pixel(160, HEADER_H + 44 + 32 - 1),
        BORDER_SUBTLE_LIGHT,
        "tab row follows the strip"
    );
    assert_golden("panel-search-always-light", &f);
}

#[test]
fn panel_undo_toast_in_dark() {
    let h = panel(SIZE, true);
    h.component
        .set_toast_text("Moved “Q3 report” to Addresses".into());
    h.component.set_toast_undo_label("Undo".into());
    h.component.set_toast_kind(ToastKind::Neutral);
    let f = render(&h);
    // The ink toast: 40 tall, inset 12 from both sides, 4 above the footer (blind test 3 H9). Dark ink is the light neutral. Sampled in the upper part of the toast, clear of the text (a neutral
    // toast has no icon: the text starts at the inset).
    let left = 12 + 2;
    let (top, _) =
        ink_span(&f, left, [0xEB, 0xE9, 0xE7]).expect("ink fill at the toast's left inset");
    let y = top + 6;
    assert_ne!(
        f.pixel(8, y),
        [0xEB, 0xE9, 0xE7],
        "nothing left of the 12px inset"
    );
    assert_golden("panel-undo-toast-dark", &f);
}

/// The first row down column `x` that holds `ink` (the toast's fill), and the last: where the toast lies. The toast
/// moves above the "+ New item" row when it would cover it, so its height is measured, not assumed.
fn ink_span(f: &Frame, x: u32, ink: [u8; 3]) -> Option<(u32, u32)> {
    let top = (0..SIZE.1).find(|&y| f.pixel(x, y) == ink)?;
    let bottom = (top..SIZE.1).take_while(|&y| f.pixel(x, y) == ink).last()?;
    Some((top, bottom))
}

/// Blind test 3 H9: the toast's Undo lay on "Open Main window". The toast sits just above the footer
/// (and above the selection bar while that takes the footer's slot), so the footer stays clear.
#[test]
fn the_toast_sits_above_the_footer_and_leaves_it_clear() {
    const INK: [u8; 3] = [0xEB, 0xE9, 0xE7];
    let h = panel(SIZE, true);
    h.component.set_toast_text("Saved to Addresses".into());
    h.component.set_toast_kind(ToastKind::Neutral);
    let in_footer = SIZE.1 - 8;
    let f = render(&h);
    let (_, bottom) = ink_span(&f, 14, INK).expect("the toast is drawn");
    assert!(bottom < SIZE.1 - FOOTER_H, "the toast is above the footer");
    assert_ne!(f.pixel(14, in_footer), INK, "the footer is clear");
    h.component.set_marked_count(2);
    let f = render(&h);
    let (_, bottom) = ink_span(&f, 14, INK).expect("the toast is drawn");
    assert!(bottom < SIZE.1 - FOOTER_H, "above the selection bar too");
    assert_ne!(f.pixel(14, in_footer), INK, "the bar is not covered");
}

// ---- Keyboard focus ---------------------------------------------------------------------------

const FOCUS_RING: [u8; 3] = [0x28, 0x70, 0xD4];
/// Palette `search.mark`, light: blue-400.
const SEARCH_MARK_LIGHT: [u8; 3] = [0x74, 0xAC, 0xFF];

/// Key press and release into the Panel's window, as the platform sends them.
fn tap(h: &Harness<PanelWindow>, key: slint::platform::Key) {
    use slint::platform::WindowEvent;
    let text: slint::SharedString = key.into();
    h.component
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    h.component
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

/// Focus-ring coloured pixels within `reach` px outside the box `(left, top, width, height)`.
fn ring_pixels(frame: &Frame, bounds: (u32, u32, u32, u32), reach: u32) -> usize {
    let (left, top, width, height) = bounds;
    let mut count = 0;
    for row in top.saturating_sub(reach)..(top + height + reach).min(SIZE.1) {
        for col in left.saturating_sub(reach)..(left + width + reach).min(SIZE.0) {
            let inside = col >= left && col < left + width && row >= top && row < top + height;
            if !inside && frame.pixel(col, row) == FOCUS_RING {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn focus_ring_only_on_keyboard_focus() {
    use slint::{
        LogicalPosition,
        platform::{PointerEventButton, WindowEvent},
    };
    let h = panel(SIZE, false);
    let w = h.component.window();
    w.dispatch_event(WindowEvent::WindowActiveChanged(true));
    // The keep-on-top button: 32 square at x 216, y 28 (measured from the accessibility tree).
    let pin = (216, 28, 32, 32);
    assert_eq!(ring_pixels(&render(&h), pin, 4), 0, "no ring at rest");

    // A pointer click gives the button the focus but draws no ring.
    let at = LogicalPosition::new(232.0, 44.0);
    w.dispatch_event(WindowEvent::PointerMoved { position: at });
    w.dispatch_event(WindowEvent::PointerPressed {
        position: at,
        button: PointerEventButton::Left,
    });
    w.dispatch_event(WindowEvent::PointerReleased {
        position: at,
        button: PointerEventButton::Left,
    });
    w.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(92.0, 44.0),
    });
    assert_eq!(
        ring_pixels(&render(&h), pin, 4),
        0,
        "a click leaves no focus ring"
    );

    // Tab to it: the ring shows.
    let mut seen = false;
    for _ in 0..12 {
        tap(&h, slint::platform::Key::Tab);
        if ring_pixels(&render(&h), pin, 4) > 0 {
            seen = true;
            break;
        }
    }
    assert!(
        seen,
        "Tab reaches the keep-on-top button and draws its ring"
    );
}

#[test]
fn panel_focus_ring_on_a_list_tab_from_the_keyboard() {
    use slint::platform::{Key, WindowEvent};
    let h = panel(SIZE, false);
    h.component
        .window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    let _ = render(&h);
    // The focus starts in the list (blind test 1 M2): the footer, then the header (board, search, New, its arrow, keep
    // on top, More, close), then the list tabs.
    for _ in 0..9 {
        tap(&h, Key::Tab);
    }
    let f = render(&h);
    // The ring sits above the selected tab's underline and never covers it: the tab row is y 64..96, its underline the
    // last 2px (y 94, 95) in the accent colour, the ring just above it.
    let rows: Vec<u32> = (65..94)
        .filter(|&y| (4..300).any(|x| f.pixel(x, y) == FOCUS_RING))
        .collect();
    assert!(!rows.is_empty(), "a focus ring is drawn on the tab row");
    // The selected tab's underline is its list colour (teal-600).
    assert_eq!(
        f.pixel(30, 95),
        [0x04, 0x84, 0x84],
        "the underline stays whole"
    );
    assert_golden("panel-focus-tab-light", &f);
}

/// Hover the close button (the last 28px square in the header, 8px from the right edge) and look under it.
/// One Harness per test: the frozen clock restarts at zero with each one.
fn tooltip_under_the_close_button(dark: bool, ink: [u8; 3]) {
    use slint::{LogicalPosition, platform::WindowEvent};
    let h = panel(SIZE, dark);
    let _ = render(&h);
    let at = LogicalPosition::new(300.0, 44.0); // 320 - 4 - 16: the 32px close button's centre, under the grab strip
    h.component
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: at });
    h.advance(std::time::Duration::from_millis(600));
    // A frame creates the tooltip and starts its 90ms fade; the one after the fade is checked.
    let _ = render(&h);
    h.advance(std::time::Duration::from_millis(200));
    let f = render(&h);
    // Below the button (bottom edge 56), a 4px gap, then the tooltip body; its right edge is clamped 8px
    // from the window.
    assert_eq!(f.pixel(SIZE.0 - 12, 68), ink, "tooltip body (dark={dark})");
    let app = if dark { APP_DARK } else { APP_LIGHT };
    assert_eq!(
        f.pixel(SIZE.0 - 3, 68),
        app,
        "clear of the window edge (dark={dark})"
    );
}

#[test]
fn a_hovered_header_button_shows_an_ink_tooltip_under_it_inside_the_window_light() {
    tooltip_under_the_close_button(false, [0x17, 0x16, 0x13]);
}

#[test]
fn a_hovered_header_button_shows_an_ink_tooltip_under_it_inside_the_window_dark() {
    tooltip_under_the_close_button(true, [0xEB, 0xE9, 0xE7]);
}

// ---- Measurements ----------------------------------------------------------------------------

// Layout of the populated Panel at 320 wide (ui/panel.slint, spec 2.1-2.6): header 40, tabs 32, pinned strip 36,
// then the list; the footer is the last 32px. The search is collapsed to nothing until it is used.
const HEADER_H: u32 = 64;
const FOOTER_H: u32 = 32;

#[test]
fn the_window_is_outlined_with_a_1px_default_border_and_solid_app_chrome() {
    for (dark, outline, app) in [
        (false, BORDER_DEFAULT_LIGHT, APP_LIGHT),
        (true, BORDER_DEFAULT_DARK, APP_DARK),
    ] {
        let h = panel(SIZE, dark);
        let f = render(&h);
        for (x, y) in [(0, 200), (SIZE.0 - 1, 200), (160, 0), (160, SIZE.1 - 1)] {
            assert_eq!(f.pixel(x, y), outline, "outline at ({x},{y}) dark={dark}");
        }
        assert_eq!(
            f.pixel(1, HEADER_H / 2),
            app,
            "chrome inside the outline (dark={dark})"
        );
        // Header: nothing but the app background between the board picker and the search button.
        assert_eq!(
            f.pixel(92, HEADER_H / 2),
            app,
            "header is chrome (dark={dark})"
        );
    }
}

#[test]
fn the_footer_is_32px_with_a_subtle_hairline_on_top() {
    for (dark, hairline, app) in [
        (false, BORDER_SUBTLE_LIGHT, APP_LIGHT),
        (true, BORDER_SUBTLE_DARK, APP_DARK),
    ] {
        let h = panel(SIZE, dark);
        let f = render(&h);
        let top = SIZE.1 - FOOTER_H;
        // Right of the text and left of the hints, clear of glyphs.
        let x = 20;
        assert_eq!(f.pixel(x, top), hairline, "footer hairline (dark={dark})");
        assert_eq!(
            f.pixel(x, top + 1),
            app,
            "footer chrome below it (dark={dark})"
        );
        assert_ne!(
            f.pixel(x, top - 1),
            hairline,
            "and not above it (dark={dark})"
        );
    }
}

// ---- The collapsed dock handle (DESIGN.md §5 Panel: a 6px raised tab with an accent grip) ---------

const RAISED_LIGHT: [u8; 3] = [0xFB, 0xFA, 0xF7];
const RAISED_DARK: [u8; 3] = [0x20, 0x1E, 0x1B];
/// `border.strong`, the same in both themes: >= 4:1 against a white and a black wallpaper.
const BORDER_STRONG: [u8; 3] = [0x7C, 0x7A, 0x76];
const RAISED_HOVER_LIGHT: [u8; 3] = [0xEB, 0xE9, 0xE7];

/// A collapsed Panel docked to `edge` (Settings' order: 1 left, 2 right, 3 top, 4 bottom).
fn handle(size: (u32, u32), edge: i32, dark: bool) -> Harness<PanelWindow> {
    let h = panel(size, dark);
    h.component.set_dock_vertical(edge <= 2);
    h.component.set_dock_edge(edge);
    h.component.set_dock_collapsed(true);
    h
}

fn hover(h: &Harness<PanelWindow>, x: f32, y: f32) {
    h.component
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(x, y),
        });
}

/// The y range (inclusive) of `colour` in column `x`.
fn run_in_column(f: &Frame, x: u32, height: u32, colour: [u8; 3]) -> Option<(u32, u32)> {
    let ys: Vec<u32> = (0..height).filter(|&y| f.pixel(x, y) == colour).collect();
    Some((*ys.first()?, *ys.last()?))
}

#[test]
fn a_right_handle_is_a_raised_tab_with_an_inner_border_and_bordered_ends() {
    for (dark, raised, border) in [
        (false, RAISED_LIGHT, BORDER_STRONG),
        (true, RAISED_DARK, BORDER_STRONG),
    ] {
        let h = handle((6, 480), 2, dark);
        let f = render(&h);
        // The inner (left) side is a 1px border; the screen side has none.
        assert_eq!(f.pixel(0, 100), border, "inner border (dark={dark})");
        for x in [1, 4, 5] {
            assert_eq!(
                f.pixel(x, 100),
                raised,
                "raised fill at x={x} (dark={dark})"
            );
        }
        // The ends are bordered too. Outside the rounded inner corners the window is the border's colour,
        // never the opaque window background.
        assert_eq!(f.pixel(5, 0), border, "top end border (dark={dark})");
        assert_eq!(f.pixel(5, 479), border, "bottom end border (dark={dark})");
        assert_eq!(f.pixel(0, 0), border, "top inner corner (dark={dark})");
        assert_eq!(f.pixel(0, 479), border, "bottom inner corner (dark={dark})");
        // No full-height accent strip any more.
        assert_ne!(
            f.pixel(3, 100),
            ACCENT,
            "the strip is not the accent (dark={dark})"
        );
    }
}

/// Owner bug (Windows): the collapsed strip's window is opaque (`window_kind::TRANSPARENT` is false), so
/// any pixel the tab does not cover shows whatever is behind it: opaque black corners in the dark theme
/// when that was the window background. No pixel of the window background is left anywhere in the strip.
#[test]
fn a_collapsed_handle_leaves_no_window_background_corners() {
    for (edge, size) in [(1, (6, 160)), (2, (6, 160)), (3, (160, 6)), (4, (160, 6))] {
        for (dark, app) in [(false, APP_LIGHT), (true, APP_DARK)] {
            let f = render(&handle(size, edge, dark));
            let stray: Vec<(u32, u32)> = (0..size.0)
                .flat_map(|x| (0..size.1).map(move |y| (x, y)))
                .filter(|&(x, y)| f.pixel(x, y) == app)
                .collect();
            assert!(
                stray.is_empty(),
                "edge {edge}, dark={dark}: window-background pixels {stray:?}"
            );
        }
    }
}

/// Owner (2026-12-20): "put it back to the rounded corners but fix the black box from behind". The tab's
/// inner corners are round again, and on Windows the window itself is cut to the tab
/// (`snipdeck_platform::strip_region`, the same radius). The cut and the drawing agree: the cut removes
/// exactly the three pixels outside each round corner, all of them plain border colour (nothing of the
/// fill or the grip is cut away), and every pixel it keeps at a corner is the tab's border arc.
#[test]
fn the_window_cut_follows_the_drawn_round_corners() {
    use snipdeck_platform::strip_region::{RADIUS_LOGICAL, covers, strip_bands};
    for (edge, size) in [(1, (6, 160)), (2, (6, 160)), (3, (160, 6)), (4, (160, 6))] {
        for (dark, raised) in [(false, RAISED_LIGHT), (true, RAISED_DARK)] {
            let f = render(&handle(size, edge, dark));
            let bands = strip_bands(size.0, size.1, u8::try_from(edge).unwrap(), RADIUS_LOGICAL);
            let at = |x: u32, y: u32| {
                covers(&bands, i32::try_from(x).unwrap(), i32::try_from(y).unwrap())
            };
            let cut: Vec<(u32, u32)> = (0..size.0)
                .flat_map(|x| (0..size.1).map(move |y| (x, y)))
                .filter(|&(x, y)| !at(x, y))
                .collect();
            assert_eq!(cut.len(), 6, "edge {edge}: three pixels a corner, {cut:?}");
            for &(x, y) in &cut {
                // Border drawn over border: the blend may round one level off.
                let off = f
                    .pixel(x, y)
                    .iter()
                    .zip(BORDER_STRONG)
                    .map(|(a, b)| a.abs_diff(b))
                    .max()
                    .unwrap();
                assert!(
                    off <= 1,
                    "edge {edge}, dark={dark}: the cut pixel ({x}, {y}) is plain border, got {:?}",
                    f.pixel(x, y)
                );
                // The corner is drawn round: the kept pixels next to a cut one along the strip's
                // length and thickness are the border arc, not the fill.
                for (nx, ny) in [
                    (x + 1, y),
                    (x.wrapping_sub(1), y),
                    (x, y + 1),
                    (x, y.wrapping_sub(1)),
                ] {
                    if nx < size.0 && ny < size.1 && at(nx, ny) {
                        assert_ne!(
                            f.pixel(nx, ny),
                            raised,
                            "edge {edge}, dark={dark}: ({nx}, {ny}) beside the cut is border, not fill"
                        );
                    }
                }
            }
            // A round corner, not a square one: one pixel in from the corner along the diagonal the fill
            // has not begun, two further in it has.
            let (cx, cy) = match edge {
                1 => (size.0 - 1, 0),
                2 | 3 => (0, size.1 - 1),
                _ => (0, 0),
            };
            let inward = |n: u32| {
                let x = if cx == 0 { n } else { cx - n };
                let y = if cy == 0 { n } else { cy - n };
                f.pixel(x, y)
            };
            assert_ne!(
                inward(1),
                raised,
                "edge {edge}, dark={dark}: the arc passes the diagonal"
            );
            assert_eq!(
                inward(3),
                raised,
                "edge {edge}, dark={dark}: fill inside the arc"
            );
        }
    }
}

#[test]
fn the_grip_is_a_short_accent_pill_in_the_middle_that_grows_on_hover() {
    let h = handle((6, 480), 2, false);
    let f = render(&h);
    // A 2px pill, 20px long, centred: x 2-3, y 230-249; its rounded 1px ends are blended, so the
    // solid accent runs 231-248.
    assert_eq!(run_in_column(&f, 2, 480, ACCENT), Some((231, 248)));
    assert_eq!(run_in_column(&f, 3, 480, ACCENT), Some((231, 248)));
    assert_eq!(f.pixel(1, 240), RAISED_LIGHT, "the pill is 2px wide");
    assert_eq!(f.pixel(4, 240), RAISED_LIGHT, "the pill is 2px wide");

    hover(&h, 3.0, 240.0);
    let f = render(&h);
    assert_eq!(
        run_in_column(&f, 2, 480, ACCENT),
        Some((225, 254)),
        "hovered, the pill is 32px long (224-255, ends blended)"
    );
    assert_eq!(
        f.pixel(3, 100),
        RAISED_HOVER_LIGHT,
        "hovered, the tab is filled with bg.overlay-hover"
    );
}

#[test]
fn a_left_handle_borders_its_right_side() {
    let h = handle((6, 480), 1, false);
    let f = render(&h);
    assert_eq!(f.pixel(5, 100), BORDER_STRONG, "inner border");
    assert_eq!(
        f.pixel(0, 100),
        RAISED_LIGHT,
        "no border against the screen"
    );
    assert_eq!(f.pixel(0, 0), BORDER_STRONG, "top end border");
    assert_eq!(f.pixel(5, 0), BORDER_STRONG, "outside the top inner corner");
}

#[test]
fn a_top_handle_borders_its_bottom_side_and_runs_its_pill_along_the_strip() {
    let h = handle((480, 6), 3, true);
    let f = render(&h);
    assert_eq!(f.pixel(100, 5), BORDER_STRONG, "inner border");
    assert_eq!(f.pixel(100, 0), RAISED_DARK, "no border against the screen");
    assert_eq!(f.pixel(0, 5), BORDER_STRONG, "outside the inner corner");
    let xs: Vec<u32> = (0..480).filter(|&x| f.pixel(x, 2) == ACCENT).collect();
    assert_eq!(
        (xs[0], xs[xs.len() - 1]),
        (231, 248),
        "x 230-249, ends blended"
    );
}

#[test]
fn the_grip_wears_the_list_colour_unless_high_contrast_is_on() {
    let teal = slint::Color::from_rgb_u8(0x04, 0x84, 0x84);
    let h = handle((6, 480), 2, false);
    h.component.set_dock_list_color(teal);
    h.component.set_dock_has_list_color(true);
    let f = render(&h);
    assert_eq!(f.pixel(2, 240), [0x04, 0x84, 0x84]);
    assert_eq!(
        f.pixel(3, 100),
        RAISED_LIGHT,
        "the list colour is only the grip"
    );

    h.component.set_dock_has_list_color(false);
    assert_eq!(render(&h).pixel(2, 240), ACCENT, "no accent: the theme's");

    h.component.set_dock_has_list_color(true);
    let look = h.component.global::<SystemLook<'_>>();
    look.set_hc_window(slint::Color::from_rgb_u8(0, 0, 0));
    look.set_hc_window_text(slint::Color::from_rgb_u8(0xFF, 0xFF, 0xFF));
    look.set_hc_highlight(slint::Color::from_rgb_u8(0x1A, 0xEB, 0xFF));
    look.set_high_contrast(true);
    let f = render(&h);
    assert_eq!(
        f.pixel(2, 240),
        [0x1A, 0xEB, 0xFF],
        "high contrast: the grip is Highlight"
    );
    assert_eq!(
        f.pixel(0, 100),
        [0xFF, 0xFF, 0xFF],
        "high contrast: the border is WindowText"
    );
    assert_eq!(
        f.pixel(3, 100),
        [0, 0, 0],
        "high contrast: the fill is Window"
    );
}

#[test]
fn collapsed_handle_goldens() {
    for (name, edge, size, dark) in [
        ("panel-dock-handle-right-light", 2, (6, 160), false),
        ("panel-dock-handle-right-dark", 2, (6, 160), true),
        ("panel-dock-handle-top-dark", 3, (160, 6), true),
    ] {
        let h = handle(size, edge, dark);
        assert_golden(name, &render(&h));
    }
}

/// Pixels of exactly `colour` in the header band (y < 40).
fn header_pixels_of(f: &Frame, colour: [u8; 3]) -> usize {
    (0..320)
        .flat_map(|x| (0..HEADER_H).map(move |y| (x, y)))
        .filter(|&(x, y)| f.pixel(x, y) == colour)
        .count()
}

/// Audit 1: the keep-on-top "on" state used to be a fill 1.02:1 against the header and a primary glyph.
/// It now wears a 1px accent outline (>= 3:1 against the header) and an accent-text glyph.
#[test]
fn keep_on_top_on_wears_a_visible_accent_outline() {
    for (dark, bg) in [(false, APP_LIGHT), (true, APP_DARK)] {
        let off = panel(SIZE, dark);
        off.component.set_on_top(false);
        let off = header_pixels_of(&render(&off), ACCENT);
        let on = panel(SIZE, dark);
        on.component.set_on_top(true);
        let on_frame = render(&on);
        let ring = header_pixels_of(&on_frame, ACCENT) - off;
        assert!(ring >= 80, "dark={dark}: only {ring} outline pixels");
        assert!(
            contrast(ACCENT, bg) >= 3.0,
            "dark={dark}: outline vs header"
        );
    }
}

/// Audit 3: the selected row's fill is 1.08:1 (light) and 1.41:1 (dark) against the list, so the Enter target
/// also wears a 2px accent bar on its left edge.
#[test]
fn the_selected_row_wears_a_two_px_accent_bar_on_its_left_edge() {
    for (dark, fill) in [(false, CURSOR_LIGHT), (true, CURSOR_DARK)] {
        let h = list_panel(SIZE, dark);
        h.component.set_selected_index(1);
        let f = render(&h);
        let top = first_row_of(&f, 150, fill).expect("the cursor row is drawn");
        let mid = top + 28;
        let bar: Vec<u32> = (0..12).filter(|&x| f.pixel(x, mid) == ACCENT).collect();
        assert_eq!(
            bar.len(),
            2,
            "dark={dark}: accent pixels at {bar:?} on y {mid}"
        );
        // An idle row has no bar.
        let idle = top + 62 + 28;
        assert!(
            (0..12).all(|x| f.pixel(x, idle) != ACCENT),
            "dark={dark}: idle row"
        );
    }
}

/// Audit 4: "+ New item" is drawn in accent.text (4.5:1 on both themes), never the 3.76:1 accent fill.
#[test]
fn the_new_item_row_reads_in_accent_text() {
    for (dark, text) in [(false, [0x19, 0x5A, 0xB3]), (true, [0xAB, 0xCD, 0xFE])] {
        let h = list_panel(SIZE, dark);
        h.component.set_selected_index(0);
        let f = render(&h);
        let count = |c: [u8; 3]| {
            (8..120)
                .flat_map(|x| (490..526).map(move |y| (x, y)))
                .filter(|&(x, y)| f.pixel(x, y) == c)
                .count()
        };
        assert!(
            count(text) >= 30,
            "dark={dark}: accent.text pixels {}",
            count(text)
        );
        assert_eq!(
            count(ACCENT),
            0,
            "dark={dark}: the accent fill colour must not be used for the text"
        );
    }
}

/// Where the focus ring shows after a Tab: a band of the Panel (header, tab row, pinned strip, footer), with the
/// ring's mean x in the header. `-` when the focus is somewhere that draws no ring in these bands (the list).
fn ring_stop(f: &Frame) -> String {
    let bands: [(&str, u32, u32); 4] =
        [("H", 0, 40), ("T", 41, 70), ("P", 72, 108), ("F", 515, 560)];
    for (name, y0, y1) in bands {
        let xs: Vec<u32> = (0..SIZE.0)
            .filter(|&x| (y0..y1).any(|y| f.pixel(x, y) == FOCUS_RING))
            .collect();
        if xs.len() > 20 {
            return if name == "H" {
                format!(
                    "H{}",
                    xs.iter().sum::<u32>() / xs.iter().map(|_| 1u32).sum::<u32>() / 40
                )
            } else {
                name.to_string()
            };
        }
    }
    "-".to_string()
}

/// Spec 2.11: Tab visits the header controls, the tab row (one stop), the pinned strip (one stop), the list and the
/// footer, then wraps.
#[test]
fn focus_order_matches_spec() {
    use slint::platform::{Key, WindowEvent};
    let h = panel(SIZE, false);
    // The "on" outline of the keep-on-top button is the ring's colour: leave it off.
    h.component.set_on_top(false);
    h.component
        .window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    let _ = render(&h);
    let mut seen = Vec::new();
    for _ in 0..24 {
        tap(&h, Key::Tab);
        h.component.window().request_redraw();
        seen.push(ring_stop(&render(&h)));
    }
    let cycle = seen
        .iter()
        .skip(1)
        .position(|s| *s == seen[0])
        .map_or(0, |p| p + 1);
    assert!(cycle > 0, "Tab wraps: {seen:?}");
    let one: Vec<&String> = seen[..cycle].iter().collect();
    let count = |p: &str| one.iter().filter(|s| s.starts_with(p)).count();
    // The tab row is one stop (arrows inside) and the add-list "+" the next: it must stay keyboard-reachable (WCAG 2.1.1).
    assert_eq!(count("T"), 2, "the tab row and its + button: {seen:?}");
    assert_eq!(count("P"), 1, "the pinned strip is one stop: {seen:?}");
    assert_eq!(
        count("F"),
        1,
        "the footer's Open Snipdeck is one stop: {seen:?}"
    );
    assert_eq!(
        count("H"),
        7,
        "board, search, New, its arrow, keep on top, More, close: {seen:?}"
    );
    // One stop draws no ring in these bands: the list (the window's `rest` scope). The window's own FocusScope used to be a
    // second one: it now hands the focus on.
    assert_eq!(
        one.iter().filter(|s| s.as_str() == "-").count(),
        1,
        "only the list is ring-less: {seen:?}"
    );
    assert_eq!(
        cycle, 12,
        "7 header + 2 tabs + pinned + list + footer: {seen:?}"
    );
}

/// Shift+Tab walks the same stops the other way round: no stop is skipped, none repeats, and the window's own scope
/// does not trap the focus between the list and the footer.
#[test]
fn shift_tab_walks_the_same_stops_backwards() {
    use slint::platform::{Key, WindowEvent};
    let walk = |key: Key| {
        let h = panel(SIZE, false);
        h.component.set_on_top(false);
        h.component
            .window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        let _ = render(&h);
        let mut seen = Vec::new();
        for _ in 0..11 {
            tap(&h, key);
            h.component.window().request_redraw();
            seen.push(ring_stop(&render(&h)));
        }
        seen
    };
    let mut forward = walk(Key::Tab);
    let mut backward = walk(Key::Backtab);
    // Both start from the list (blind test 1 M2): compare as the same cycle read in reverse, from the board (H1).
    backward.reverse();
    for walk in [&mut forward, &mut backward] {
        let start = walk.iter().position(|s| s == "H1").expect("board stop");
        walk.rotate_left(start);
    }
    assert_eq!(backward, forward, "forward {forward:?}");
}

/// Audit 11: the search field shows the 2px focus ring while it holds the focus with a query typed.
#[test]
fn the_search_field_with_a_query_wears_the_focus_ring() {
    use slint::platform::WindowEvent;
    let h = panel(SIZE, false);
    h.component
        .window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    fixture::set_rows(&h.component, search_rows());
    // Type "re" as the keyboard does: the characters pull the focus into the field.
    for ch in ["r", "e"] {
        let text: slint::SharedString = ch.into();
        h.component
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        h.component
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text });
    }
    assert_eq!(h.component.get_query(), "re");
    h.component.window().request_redraw();
    let f = render(&h);
    let ring = (4..200)
        .flat_map(|x| (44..90).map(move |y| (x, y)))
        .filter(|&(x, y)| f.pixel(x, y) == FOCUS_RING)
        .count();
    assert!(ring > 100, "ring pixels around the field: {ring}");
}

/// The minimum width (284 since New gained its arrow): the board picker keeps its room and nothing
/// clips (spec 2.12).
#[test]
fn panel_at_the_284px_minimum_width() {
    let h = panel((284, 560), false);
    h.component.set_selected_index(1);
    assert!(
        (h.component.get_floor_width() - 284.0).abs() < 0.5,
        "this is the floor"
    );
    assert_golden("panel-284-light", &render(&h));
}

/// The minimum height of the List layout (spec 2.12: 296, plus the 32px "New item" row that floats over the list's foot, audit 2
/// item 2): two whole rows with the pinned strip, no row cut by the edge.
#[test]
fn panel_at_the_list_layouts_minimum_height() {
    let h = panel((320, 328), false);
    h.component.set_selected_index(0);
    assert_golden("panel-min-height-light", &render(&h));
}

// ---- Audit 2 (2026-11-07) ----------------------------------------------------------------------------------------

/// Dark ink columns (any of x0..x1 with a dark pixel in y0..y1) of a light-theme frame.
fn ink_columns(f: &Frame, x0: u32, x1: u32, y0: u32, y1: u32) -> Vec<u32> {
    (x0..x1)
        .filter(|&x| {
            (y0..y1).any(|y| {
                let p = f.pixel(x, y);
                u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 330
            })
        })
        .collect()
}

/// Item 1: at 225 % text the board name keeps at least six characters (spec 2.1; it was "W…").
#[test]
fn at_225_percent_the_board_name_keeps_six_characters() {
    let h = panel((360, 760), false);
    h.component.set_board_name("Workspace".into());
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    let f = render(&h);
    // The name starts at x16; the picker ends before the search button. Six characters of a 31px font are about 100px.
    let ink = ink_columns(&f, 10, 150, 32, 74);
    let first = *ink.first().expect("the name has ink");
    let width = ink.iter().filter(|&&x| x < 16 + 120).count();
    assert!(first <= 20, "the name starts at the left: {first}");
    assert!(
        width >= 6 * 10,
        "at least six characters of ink columns: {width} (ink {ink:?})"
    );
}

/// Item 4: the header glyphs follow the text size to 1.75 (the search glyph was 15-16px beside a 22px name). The search
/// button is the first of the four 40px boxes, so its glyph sits in x 170-200 at the 360px window (it was 200-300
/// before the boxes stopped shrinking at 2.0).
#[test]
fn at_225_percent_the_header_glyphs_grow_with_the_text() {
    let h = panel((360, 760), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    let f = render(&h);
    let rows: Vec<u32> = (28..80)
        .filter(|&y| {
            (170..200).any(|x| {
                let p = f.pixel(x, y);
                u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 500
            })
        })
        .collect();
    let tall = rows.last().unwrap() - rows.first().unwrap() + 1;
    assert!(tall >= 22, "a header glyph is {tall}px tall (was 15-16)");
}

/// Item 5: the selected Cards number is `text.primary`, not secondary (4.56:1 on #05306A).
#[test]
fn the_selected_cards_number_is_text_primary() {
    let mut h = panel(SIZE, true);
    h.component.set_layout(PanelLayout::Cards);
    h.component.set_selected_index(1);
    let f = render(&h);
    let _ = &mut h;
    // The selected tile is the top-right one; its number sits at its top right.
    let best = (150..312)
        .flat_map(|x| (118..150).map(move |y| (x, y)))
        .filter(|&(x, y)| f.pixel(x, y) != SELECTED_DARK)
        .map(|(x, y)| contrast(f.pixel(x, y), SELECTED_DARK))
        .fold(0.0_f64, f64::max);
    assert!(best >= 8.0, "brightest ink in the tile header: {best:.2}:1");
}

/// Item 6: the no-results footer starts with an Enter keycap and its sentence does not run into the divider.
#[test]
fn the_no_results_footer_has_an_enter_keycap() {
    let h = panel(SIZE, false);
    fixture::set_rows(&h.component, Vec::new());
    h.component.set_add_list_name("Everyday".into());
    h.component.set_query("zzz".into());
    let f = render(&h);
    let y0 = SIZE.1 - 32;
    let strong = (8..70)
        .flat_map(|x| (y0..SIZE.1).map(move |y| (x, y)))
        .filter(|&(x, y)| f.pixel(x, y) == [0x7C, 0x7A, 0x76])
        .count();
    assert!(
        strong >= 40,
        "the keycap outline (border.strong): {strong}px"
    );
}

/// The first-run question about the Recent list (asked once; nothing is kept before Yes), light
/// and dark at the usual size, and at the narrowest Panel (260px) with the largest text size.
#[test]
fn panel_recent_question_light_dark_and_narrowest_at_225_percent() {
    for (dark, name) in [
        (false, "panel-recent-question-light"),
        (true, "panel-recent-question-dark"),
    ] {
        let h = panel(SIZE, dark);
        h.component.set_recent_question_open(true);
        assert_golden(name, &render(&h));
    }
    let h = panel((260, SIZE.1), false);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    h.component.set_recent_question_open(true);
    assert_golden("panel-recent-question-narrow-scale-light", &render(&h));
}

/// The title mark of the first row, measured in every theme at 100%, 150% and 225% text: it is a
/// box as tall as the title line, inside its row, and the title's ink on it stays legible.
#[test]
#[allow(
    clippy::print_stderr,
    reason = "the measurements are printed for whoever reads the run"
)]
fn the_title_mark_fits_and_reads_at_every_text_scale_and_theme() {
    for theme in ["light", "dark", "high contrast"] {
        for scale in [1.0_f32, 1.5, 2.25] {
            let h = panel((480, 900), theme == "dark");
            let look = h.component.global::<SystemLook<'_>>();
            look.set_text_scale(scale);
            if theme == "high contrast" {
                look.set_hc_window(slint::Color::from_rgb_u8(0, 0, 0));
                look.set_hc_window_text(slint::Color::from_rgb_u8(0xFF, 0xFF, 0xFF));
                look.set_hc_highlight(slint::Color::from_rgb_u8(0x1A, 0xEB, 0xFF));
                look.set_hc_highlight_text(slint::Color::from_rgb_u8(0, 0, 0));
                look.set_high_contrast(true);
            }
            let mut quiet = search_rows();
            for row in &mut quiet {
                row.mark_before = "".into();
                row.mark_text = "".into();
                row.preview_before = "".into();
                row.preview_match = "".into();
            }
            h.component.set_query("re".into());
            h.component.set_selected_index(2);
            fixture::set_rows(&h.component, quiet);
            let plain = render(&h);
            fixture::set_rows(&h.component, search_rows());
            let marked = render(&h);
            let differs = |x: u32, y: u32| plain.pixel(x, y) != marked.pixel(x, y);
            // The first band of changed lines from the top is the title mark of row 0.
            let first = (0..marked.height)
                .find(|&y| (0..marked.width).any(|x| differs(x, y)))
                .unwrap_or_else(|| panic!("{theme} {scale}: no mark drawn"));
            let last = (first..marked.height)
                .take_while(|&y| (0..marked.width).any(|x| differs(x, y)))
                .last()
                .unwrap();
            let xs: Vec<u32> = (0..marked.width)
                .filter(|&x| (first..=last).any(|y| differs(x, y)))
                .collect();
            let (left, right) = (xs[0], *xs.last().unwrap());
            let (w, hgt) = (right - left + 1, last - first + 1);
            // The fill is the colour most pixels of the box share.
            let mut counts = std::collections::HashMap::new();
            for y in first..=last {
                for x in left..=right {
                    *counts.entry(marked.pixel(x, y)).or_insert(0_u32) += 1;
                }
            }
            let fill = *counts.iter().max_by_key(|(_, n)| **n).unwrap().0;
            let ink = (first..=last)
                .flat_map(|y| (left..=right).map(move |x| (x, y)))
                .map(|(x, y)| contrast(fill, marked.pixel(x, y)))
                .fold(1.0_f64, f64::max);
            eprintln!(
                "mark {theme:>13} @{scale:.2}: box {w}x{hgt} at ({left},{first}), fill {fill:02X?}, best ink contrast {ink:.2}"
            );
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "small positive lengths"
            )]
            let (line, widest) = ((14.0 * scale) as u32, (60.0 * scale) as u32);
            assert!(
                hgt >= line,
                "{theme} {scale}: the box is a title line tall ({hgt} >= {line})"
            );
            assert!(
                w >= 8 && w < widest,
                "{theme} {scale}: the box covers the two letters only: {w}px"
            );
            assert!(
                ink >= 4.5,
                "{theme} {scale}: the title's ink on the mark reads at 4.5:1 or better: {ink:.2}"
            );
        }
    }
}

/// Whether any pixel of the grab strip (the top 24px, where only the line is coloured) is `rgb`.
fn grab_line_has(f: &Frame, rgb: [u8; 3]) -> bool {
    (0..24).any(|y| (0..SIZE.0).any(|x| f.pixel(x, y) == rgb))
}

#[test]
fn the_grab_line_follows_the_list_colour_while_dragged_and_falls_back_to_the_accent() {
    let teal = slint::Color::from_rgb_u8(0x04, 0x84, 0x84);
    let h = list_panel(SIZE, false);
    h.component.set_dragging(true);
    assert!(
        grab_line_has(&render(&h), ACCENT),
        "no list colour: the accent"
    );
    h.component.set_grip_list_color(teal);
    let f = render(&h);
    assert!(grab_line_has(&f, [0x04, 0x84, 0x84]), "the list's colour");
    assert!(!grab_line_has(&f, ACCENT));
}

/// Audit 3 ux 3: in high contrast the open list tab's underline is the system text colour, a long run in a
/// colour no list hue can be, not a palette hue that follows the app theme.
#[test]
fn hc_the_open_tab_is_underlined_in_window_text() {
    let h = panel((420, 640), false);
    let look = h.component.global::<SystemLook<'_>>();
    look.set_hc_window(slint::Color::from_rgb_u8(0, 0, 0));
    look.set_hc_window_text(slint::Color::from_rgb_u8(0xFF, 0xFF, 0xFF));
    look.set_hc_highlight(slint::Color::from_rgb_u8(0x1A, 0xEB, 0xFF));
    look.set_high_contrast(true);
    let f = render(&h);
    // The first tab ("Everyday") is about 60 px wide: a window-text run of that length in the tab strip is its underline.
    let found = (60..120u32).any(|y| {
        let (mut best, mut run) = (0, 0);
        for x in 0..420 {
            run = if f.pixel(x, y) == [0xFF, 0xFF, 0xFF] {
                run + 1
            } else {
                0
            };
            best = best.max(run);
        }
        (45..=80).contains(&best)
    });
    assert!(found, "no window-text underline under the open tab");
}

/// Blind test 2, L4: with a long query and no match, "Create “…”" was 93 px wider than the Panel. The button stays
/// inside the Panel; its label ends in "…".
#[test]
fn the_create_button_of_a_long_query_stays_inside_the_panel() {
    use i_slint_backend_testing::{AccessibleRole, ElementQuery};
    let h = panel(SIZE, false);
    fixture::set_rows(&h.component, Vec::new());
    h.component
        .set_query("a citation from the annual report of the regional water board".into());
    let _ = render(&h);
    let buttons: Vec<_> = ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .filter(|e| {
            e.accessible_label()
                .is_some_and(|l| l.starts_with("Create “"))
        })
        .collect();
    assert!(!buttons.is_empty(), "a Create button");
    for b in &buttons {
        let (x, w) = (b.absolute_position().x, b.size().width);
        assert!(
            x >= 0.0 && f64::from(x + w) <= f64::from(SIZE.0),
            "{:?} spans {x}..{} in a {} px Panel",
            b.accessible_label(),
            x + w,
            SIZE.0
        );
    }
}

/// A palette list's Panel: the swatch strip, and (second golden) the palette menu opened from the
/// row's "Palette" entry or a right click on the strip.
fn palette_panel(dark: bool) -> Harness<PanelWindow> {
    let h = panel(SIZE, dark);
    fixture::set_rows(&h.component, fixture::sample_rows());
    // The shown list is a palette: its tab carries the palette glyph, as the app sets it.
    let mut tabs = fixture::tabs();
    tabs[0].icon = snipdeck_ui::Icons::get(&h.component).get_palette();
    h.component.set_tabs(ModelRc::new(VecModel::from(tabs)));
    let colours: [(u8, u8, u8); 6] = [
        (0x3A, 0x7B, 0xD5),
        (0xD5, 0x3A, 0x3A),
        (0x3A, 0xD5, 0x7B),
        (0xF2, 0xC9, 0x4C),
        (0x8E, 0x44, 0xAD),
        (0x22, 0x22, 0x22),
    ];
    let swatches: Vec<snipdeck_ui::PaletteSwatch> = colours
        .iter()
        .map(|&(r, g, b)| snipdeck_ui::PaletteSwatch {
            color: slint::Color::from_rgb_u8(r, g, b),
            tip: format!("Colour #{r:02x}{g:02x}{b:02x}").into(),
        })
        .collect();
    h.component
        .set_palette(ModelRc::new(VecModel::from(swatches)));
    h
}

#[test]
fn panel_palette_strip_golden_light_and_dark() {
    for (name, dark) in [
        ("panel-palette-strip-light", false),
        ("panel-palette-strip-dark", true),
    ] {
        let h = palette_panel(dark);
        assert_golden(name, &render(&h));
    }
}

#[test]
fn panel_palette_menu_golden_light_and_dark() {
    let labels = [
        "Copy all as HEX",
        "Copy all as CSS variables",
        "Copy all as SCSS",
        "Copy all as JSON",
        "Copy all as Tailwind",
        "Copy all comma-separated",
        "Export as PNG picture…",
        "Export as GIMP palette (.gpl)…",
        "Export as text file (.txt)…",
        "Contrast grid",
        "Shades of a colour…",
    ];
    for (name, dark) in [
        ("panel-palette-menu-light", false),
        ("panel-palette-menu-dark", true),
    ] {
        let h = palette_panel(dark);
        let entries: Vec<snipdeck_ui::MenuEntry> = labels
            .iter()
            .map(|t| snipdeck_ui::MenuEntry {
                text: (*t).into(),
                ..Default::default()
            })
            .collect();
        h.component
            .set_item_menu_entries(ModelRc::new(VecModel::from(entries)));
        h.component.set_item_menu_label("Palette".into());
        h.component.set_item_menu_open(true);
        assert_golden(name, &render(&h));
    }
}

/// The contrast grid of a four-colour palette in the Panel's viewer (the ratios are the real WCAG ones).
#[test]
fn panel_palette_contrast_grid_golden_light_and_dark() {
    const COLOURS: [(u8, u8, u8); 4] = [
        (0xFF, 0xFF, 0xFF),
        (0x00, 0x00, 0x00),
        (0x3A, 0x7B, 0xD5),
        (0xF2, 0xC9, 0x4C),
    ];
    const RATIOS: [[(&str, &str); 4]; 4] = [
        [("", ""), ("21.00", "AAA"), ("4.22", "L"), ("1.58", "-")],
        [("21.00", "AAA"), ("", ""), ("4.97", "AA"), ("13.23", "AAA")],
        [("4.22", "L"), ("4.97", "AA"), ("", ""), ("2.66", "-")],
        [("1.58", "-"), ("13.23", "AAA"), ("2.66", "-"), ("", "")],
    ];
    for (name, dark) in [
        ("panel-palette-grid-light", false),
        ("panel-palette-grid-dark", true),
    ] {
        let h = palette_panel(dark);
        let colour = |i: usize| {
            let (r, g, b) = COLOURS[i];
            slint::Color::from_rgb_u8(r, g, b)
        };
        let cells: Vec<snipdeck_ui::GridCell> = (0..4)
            .flat_map(|fg| (0..4).map(move |bg| (fg, bg)))
            .map(|(fg, bg)| {
                let (ratio, code) = RATIOS[fg][bg];
                snipdeck_ui::GridCell {
                    fg: colour(fg),
                    bg: colour(bg),
                    ratio: ratio.into(),
                    code: code.into(),
                    speak: format!("{fg} on {bg}: {ratio}").into(),
                }
            })
            .collect();
        h.component.set_viewer(snipdeck_ui::ViewerData {
            open: true,
            title: "Brand colours: contrast".into(),
            note: "WCAG contrast ratio: the text colour down the side, the background across the top.\nAAA: 7 or more. AA: 4.5 or more. L: large text only, 3 or more. -: below 3.".into(),
            grid_n: 4,
            grid: ModelRc::new(VecModel::from(cells)),
            ..snipdeck_ui::ViewerData::default()
        });
        assert_golden(name, &render(&h));
    }
}

/// Six colours (the grid's most) at the narrowest Panel: the cells keep their width (the figures stay whole) and the
/// grid scrolls sideways past the viewer's edge.
#[test]
fn panel_palette_contrast_grid_of_six_fits_the_narrowest_panel() {
    for (name, dark) in [
        ("panel-palette-grid6-light", false),
        ("panel-palette-grid6-dark", true),
    ] {
        let h = panel((260, 560), dark);
        let colours = [
            (0xFF, 0xFF, 0xFF),
            (0x00, 0x00, 0x00),
            (0x3A, 0x7B, 0xD5),
            (0xF2, 0xC9, 0x4C),
            (0x8E, 0x44, 0xAD),
            (0x22, 0x22, 0x22),
        ];
        let colour = |i: usize| {
            let (r, g, b) = colours[i];
            slint::Color::from_rgb_u8(r, g, b)
        };
        let cells: Vec<snipdeck_ui::GridCell> = (0..6)
            .flat_map(|fg| (0..6).map(move |bg| (fg, bg)))
            .map(|(fg, bg)| snipdeck_ui::GridCell {
                fg: colour(fg),
                bg: colour(bg),
                ratio: "12.34".into(),
                code: "AAA".into(),
                speak: format!("{fg} on {bg}").into(),
            })
            .collect();
        h.component.set_viewer(snipdeck_ui::ViewerData {
            open: true,
            title: "Six colours: contrast".into(),
            note:
                "WCAG contrast ratio: the text colour down the side, the background across the top."
                    .into(),
            grid_n: 6,
            grid: ModelRc::new(VecModel::from(cells)),
            ..snipdeck_ui::ViewerData::default()
        });
        assert_golden(name, &render(&h));
    }
}
