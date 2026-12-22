//! Blind user test 1 (`.claude/audit/blind1.md`), measured on fixed-position probes
//! (`ui/gallery/blind1_probe.slint`): H6 (high contrast: the search match and a toggled-on button must be drawn in
//! highlight text on the highlight) and M22 (light theme: the selected sidebar row must stand out from the sidebar).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test helpers: a failure here is a failed test"
)]

use std::time::Duration;

use slint::ComponentHandle;
use snipdeck_ui::{
    Blind1Probe, SystemLook,
    testing::{Frame, Harness},
};

/// `SystemLook` defaults: the "High Contrast Black" highlight colour.
const HC_HIGHLIGHT: [u8; 3] = [0x1A, 0xEB, 0xFF];

fn probe(hc: bool) -> Frame {
    let h = Harness::new(Blind1Probe::new, 360, 220);
    h.component.global::<SystemLook<'_>>().set_high_contrast(hc);
    h.advance(Duration::from_millis(300));
    h.render_settled()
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

/// The best contrast against `fill` of any pixel in the box.
fn best_contrast(frame: &Frame, (x0, x1): (u32, u32), (y0, y1): (u32, u32), fill: [u8; 3]) -> f64 {
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .map(|(x, y)| contrast(frame.pixel(x, y), fill))
        .fold(1.0, f64::max)
}

#[test]
fn hc_the_search_match_is_highlight_text_on_the_highlight() {
    let frame = probe(true);
    // The marked span: the run of highlight pixels across the title's row band.
    let (y0, y1) = (16, 56);
    let lit: Vec<(u32, u32)> = (y0..y1)
        .flat_map(|y| (16..336).map(move |x| (x, y)))
        .filter(|&(x, y)| frame.pixel(x, y) == HC_HIGHLIGHT)
        .collect();
    assert!(lit.len() > 100, "the match is marked with the highlight");
    let (mx0, mx1) = (
        lit.iter().map(|p| p.0).min().unwrap(),
        lit.iter().map(|p| p.0).max().unwrap(),
    );
    let (my0, my1) = (
        lit.iter().map(|p| p.1).min().unwrap(),
        lit.iter().map(|p| p.1).max().unwrap(),
    );
    // The glyphs on the mark are highlight text (black): 4.5:1 at least, not window text (white, 1.44:1).
    let dark = (my0..=my1)
        .flat_map(|y| (mx0..=mx1).map(move |x| (x, y)))
        .filter(|&(x, y)| luminance(frame.pixel(x, y)) < 0.05)
        .count();
    assert!(
        dark > 20,
        "the match's glyphs are drawn dark on the highlight ({dark} dark pixels in {mx0}..{mx1} x {my0}..{my1})"
    );
    let white = (my0..=my1)
        .flat_map(|y| (mx0..=mx1).map(move |x| (x, y)))
        .filter(|&(x, y)| frame.pixel(x, y) == [0xFF, 0xFF, 0xFF])
        .count();
    assert_eq!(white, 0, "no window-text glyph is left on the highlight");
}

#[test]
fn hc_a_toggled_on_buttons_glyph_is_visible_on_the_highlight() {
    let frame = probe(true);
    assert_eq!(
        frame.pixel(19, 75),
        HC_HIGHLIGHT,
        "the on button is filled with the highlight"
    );
    assert!(
        best_contrast(&frame, (20, 40), (76, 96), HC_HIGHLIGHT) >= 4.5,
        "the glyph is highlight text on it, not highlight on highlight (1.01:1)"
    );
}

#[test]
fn light_the_selected_sidebar_row_is_marked_at_3_to_1_against_the_sidebar() {
    let frame = probe(false);
    let sidebar = frame.pixel(4, 124);
    assert!(
        best_contrast(&frame, (16, 216), (136, 168), sidebar) >= 3.0,
        "the selected row carries a mark of 3:1 against the sidebar (its fill alone is 1.02:1)"
    );
    // Not only from its text: the left edge (before the glyph) carries the mark.
    assert!(
        best_contrast(&frame, (16, 22), (140, 164), sidebar) >= 3.0,
        "the selection bar at the row's left edge"
    );
}

/// L5: a bulk-bar button in a row too narrow for it was squeezed until its label ran past its border. Squeezed, the
/// label ends inside the button: nothing is drawn to the right of it.
#[test]
fn a_squeezed_buttons_label_stays_inside_its_border() {
    let h = Harness::new(Blind1Probe::new, 360, 220);
    h.advance(Duration::from_millis(50));
    let squeezed = h.component.get_squeezed_w();
    assert!(
        squeezed < 100.0,
        "the probe row must squeeze the button: {squeezed}px"
    );
    let frame = h.render_settled();
    let empty = frame.pixel(300, 204);
    let past: Vec<(u32, u32)> = (squeezed.ceil() as u32 + 1..200)
        .flat_map(|x| (192..216).map(move |y| (x, y)))
        .filter(|&(x, y)| frame.pixel(x, y) != empty)
        .collect();
    assert_eq!(
        past.len(),
        0,
        "drawn past the {squeezed}px button: {:?}",
        past.first()
    );
}

/// M10: at text size 225 % a Main-window search result's "Board · List" line ran 45px past its row, under the next row.
/// At every text size the line ends inside the row.
#[test]
fn a_search_results_where_line_stays_inside_its_row_at_every_text_size() {
    for scale in [1.0_f32, 1.5, 2.25] {
        let h = Harness::new(snipdeck_ui::Blind1RowProbe::new, 600, 400);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        h.advance(Duration::from_millis(50));
        let row_h = h.component.get_row_h();
        let labels = i_slint_backend_testing::ElementQuery::from_root(&h.component)
            .match_descendants()
            .match_inherits("ListLabel")
            .find_all();
        assert_ne!(labels.len(), 0, "the where line is drawn at {scale}");
        for label in labels {
            let bottom = label.absolute_position().y + label.size().height;
            assert!(
                bottom <= row_h + 0.5,
                "at {scale}: the where line ends at {bottom}, the row at {row_h}"
            );
        }
    }
}

/// H6: the title's match was drawn one letter late ("nvoice " of "Invoice"). The marked span starts where the title's
/// first glyph starts.
#[test]
fn the_title_match_starts_at_the_titles_first_letter() {
    let first_ink = |mark: &str| -> u32 {
        let h = Harness::new(Blind1Probe::new, 360, 220);
        h.component.set_mark(mark.into());
        h.advance(Duration::from_millis(300));
        let frame = h.render_settled();
        let bg = frame.pixel(300, 20);
        (60..300)
            .find(|&x| (18..40).any(|y| contrast(frame.pixel(x, y), bg) > 1.5))
            .expect("the title is drawn")
    };
    let glyph = first_ink("");
    let mark = first_ink("Invoice");
    assert!(
        mark <= glyph && glyph - mark <= 3,
        "the mark starts at {mark}, the title's first letter at {glyph}"
    );
}

/// H11: with the Settings search on "erase" and the erase confirmation open, the page's Help button was drawn over
/// "Erase everything". Help sits below the confirmation's buttons, with or without a search, wide or narrow.
#[test]
fn settings_help_stays_below_the_erase_confirmation() {
    use snipdeck_ui::{SettingsFilter, SettingsPage};
    let find = |ui: &SettingsPage, label: &'static str| {
        let hits = i_slint_backend_testing::ElementQuery::from_root(ui)
            .match_descendants()
            .match_predicate(move |e| e.accessible_label().is_some_and(|l| l == label))
            .find_all();
        assert_ne!(hits.len(), 0, "{label} is on the page");
        let e = &hits[0];
        (
            e.absolute_position().y,
            e.absolute_position().y + e.size().height,
        )
    };
    let mut problems = Vec::new();
    for (query, width) in [("erase", 1200), ("erase", 640), ("", 1200), ("", 640)] {
        let h = Harness::new(SettingsPage::new, width, 6000);
        h.component.set_sections_built(9); // the finished page; a plain search builds it too
        h.component
            .global::<SettingsFilter<'_>>()
            .on_matches(|text, query| text.to_lowercase().contains(&query.to_lowercase()));
        h.component
            .global::<SettingsFilter<'_>>()
            .set_query(query.into());
        h.component.set_has_data_folder(true);
        h.component.set_erase_open(true);
        h.advance(Duration::from_millis(300));
        let _ = h.render_settled();
        let (_, erase_bottom) = find(&h.component, "Erase everything");
        let (help_top, _) = find(&h.component, "Open the user guide (F1)");
        if help_top < erase_bottom {
            problems.push(format!(
                "query {query:?} at {width}: Help starts at {help_top}, above the end of Erase everything at {erase_bottom}"
            ));
        }
    }
    assert_eq!(problems.len(), 0, "{}", problems.join("\n"));
}

/// At 225 % text size a restore preview with long lines ends above what follows it: its section used to count each
/// wrapped line as one, and the Support section was drawn over the Erase row and the preview's buttons.
#[test]
fn the_restore_preview_pushes_down_what_follows_it() {
    use snipdeck_ui::SettingsPage;
    // The lowest element with that label: a section link carries the heading's words too.
    let find = |ui: &SettingsPage, label: &'static str| {
        let hits = i_slint_backend_testing::ElementQuery::from_root(ui)
            .match_descendants()
            .match_predicate(move |e| e.accessible_label().is_some_and(|l| l == label))
            .find_all();
        hits.iter()
            .map(|e| {
                (
                    e.absolute_position().y,
                    e.absolute_position().y + e.size().height,
                )
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or_else(|| panic!("{label} is on the page"))
    };
    let mut problems = Vec::new();
    for (width, items, left_out) in [(765, 0, 0), (765, 0, 3), (765, 12, 3), (1200, 12, 3)] {
        let h = Harness::new(SettingsPage::new, width, 20000);
        h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
        h.component.set_sections_built(9);
        h.component.set_has_data_folder(true);
        h.component.set_import_restore(true);
        h.component
            .set_import_name("snipdeck-backup-2026-12-01.snipdeck".into());
        h.component.set_import_items(items);
        h.component.set_import_left_out(left_out);
        h.component.set_import_left_out_why(2);
        h.component.set_import_open(true);
        h.advance(Duration::from_millis(300));
        let _ = h.render_settled();
        let (_, preview_bottom) = find(&h.component, "Restore");
        let (erase_top, erase_bottom) = find(&h.component, "Erase library…");
        let (support_top, _) = find(&h.component, "Support");
        if erase_top < preview_bottom || support_top < erase_bottom {
            problems.push(format!(
                "{items} items, {left_out} left out at {width}: preview ends at {preview_bottom}, Erase is {erase_top} to {erase_bottom}, Support starts at {support_top}"
            ));
        }
    }
    assert_eq!(problems.len(), 0, "{}", problems.join("\n"));
}

/// L3: the Panel's board button showed "My sni…" with free room beside it. When the name is cut, the button reaches
/// the next control; with room to spare the whole name shows.
#[test]
fn the_panel_board_name_is_cut_only_when_there_is_no_room() {
    use snipdeck_ui::PanelWindow;
    let rect = |ui: &PanelWindow, label: &'static str| {
        let hits = i_slint_backend_testing::ElementQuery::from_root(ui)
            .match_descendants()
            .match_predicate(move |e| e.accessible_label().is_some_and(|l| l == label))
            .find_all();
        assert_ne!(hits.len(), 0, "{label} is in the Panel");
        let (p, s) = (hits[0].absolute_position(), hits[0].size());
        (p.x, p.x + s.width)
    };
    let natural = |scale: f32| {
        let h = Harness::new(PanelWindow::new, 900, 600);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        h.component.set_board_name("My snippets".into());
        let _ = h.render_settled();
        let (l, r) = rect(&h.component, "Board: My snippets");
        r - l
    };
    for scale in [1.0_f32, 1.5, 2.25] {
        let full = natural(scale);
        for width in [300, 320, 340, 360, 400] {
            let h = Harness::new(PanelWindow::new, width, 600);
            h.component.global::<SystemLook<'_>>().set_text_scale(scale);
            h.component.set_board_name("My snippets".into());
            let _ = h.render_settled();
            let (left, right) = rect(&h.component, "Board: My snippets");
            let (next, _) = rect(&h.component, "Search (Ctrl+F)");
            let room = next - right;
            assert!(
                right - left >= full - 0.5 || room <= 4.0,
                "at {width}px, text {scale}: the board button is {} of {full}px with {room}px free beside it",
                right - left
            );
        }
    }
}
