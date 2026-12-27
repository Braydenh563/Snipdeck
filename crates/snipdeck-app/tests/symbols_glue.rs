//! The Symbols tab's host glue on a real `PanelWindow`: the Styles text and the other tabs' search
//! query are two separate fields with separate state (owner: "if I type smth in the text box while
//! on the styles tab, I don't think it should carry over to the other tabs").

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a failure is a failed test"
)]

use snipdeck_app::{symbols_binding::Glue, symbols_panel::STYLES_TAB};
use snipdeck_symbols::Lang;
use snipdeck_ui::PanelWindow;

#[path = "support/mod.rs"]
mod support;
use support::on_ui_thread;

const EMOJI: i32 = 1;

fn rows(w: &PanelWindow) -> usize {
    use slint::Model;
    w.get_symbol_rows().row_count()
}

#[test]
fn the_styles_text_and_the_search_query_stay_apart_across_tab_switches() {
    on_ui_thread(|| {
        let w = PanelWindow::new().unwrap();
        let g = Glue::default();
        g.opened(&w, &[], Lang::En);
        g.kind(&w, EMOJI, &[], Lang::En);
        g.query(&w, "cat", &[], Lang::En);
        assert_eq!(w.get_symbol_query(), "cat");

        // To Styles: the box is Styles' own (empty), not the search word.
        g.kind(&w, STYLES_TAB, &[], Lang::En);
        assert_eq!(
            w.get_symbol_query(),
            "",
            "search text must not reach Styles"
        );
        assert_eq!(g.text(), "");
        g.query(&w, "Hello", &[], Lang::En);
        assert_eq!(g.text(), "Hello");

        // Back: the search word is back, Styles' text did not leak in.
        g.kind(&w, EMOJI, &[], Lang::En);
        assert_eq!(
            w.get_symbol_query(),
            "cat",
            "Styles text must not reach search"
        );
        // And Styles still has its own text.
        g.kind(&w, STYLES_TAB, &[], Lang::En);
        assert_eq!(w.get_symbol_query(), "Hello");
        assert_eq!(g.text(), "Hello");
    });
}

#[test]
fn a_search_with_no_match_shows_the_empty_state_on_every_search_tab() {
    on_ui_thread(|| {
        let w = PanelWindow::new().unwrap();
        let g = Glue::default();
        g.opened(&w, &[], Lang::En);
        for tab in 0..STYLES_TAB {
            g.kind(&w, tab, &[], Lang::En);
            g.query(&w, "zzzqqqxxx", &[], Lang::En);
            assert_eq!(rows(&w), 0, "tab {tab} has rows for a nonsense query");
            assert!(
                w.get_symbol_empty_heading().contains("zzzqqqxxx"),
                "tab {tab}: heading {:?}",
                w.get_symbol_empty_heading()
            );
            assert!(!w.get_symbol_empty_body().is_empty(), "tab {tab}: no body");
            g.query(&w, "", &[], Lang::En);
        }
    });
}

#[test]
fn leaving_styles_with_text_does_not_blank_the_other_tabs() {
    on_ui_thread(|| {
        let w = PanelWindow::new().unwrap();
        let g = Glue::default();
        g.opened(&w, &[], Lang::En);
        g.kind(&w, STYLES_TAB, &[], Lang::En);
        g.query(&w, "Hello world", &[], Lang::En);
        g.kind(&w, EMOJI, &[], Lang::En);
        assert!(
            rows(&w) > 0,
            "Emoji list is blank after leaving Styles with text"
        );
        assert_eq!(w.get_symbol_empty_heading(), "");
    });
}

#[test]
fn the_styles_selection_comes_back_with_its_text() {
    on_ui_thread(|| {
        let w = PanelWindow::new().unwrap();
        let g = Glue::default();
        g.opened(&w, &[], Lang::En);
        g.kind(&w, STYLES_TAB, &[], Lang::En);
        g.query(&w, "hello world", &[], Lang::En);
        g.style_selection(&w, 6, 11);
        g.kind(&w, EMOJI, &[], Lang::En);
        g.kind(&w, STYLES_TAB, &[], Lang::En);
        assert_eq!(w.get_symbol_query(), "hello world");
        assert_eq!(
            (w.get_symbol_select_from(), w.get_symbol_select_to()),
            (6, 11)
        );
    });
}

#[test]
fn a_style_applied_in_styles_never_reaches_the_search_box() {
    on_ui_thread(|| {
        let w = PanelWindow::new().unwrap();
        let g = Glue::default();
        g.opened(&w, &[], Lang::En);
        g.kind(&w, STYLES_TAB, &[], Lang::En);
        g.query(&w, "Hello", &[], Lang::En);
        assert!(g.style_apply(&w, 1));
        let styled = g.text();
        assert_ne!(styled, "Hello");
        g.kind(&w, EMOJI, &[], Lang::En);
        assert_eq!(w.get_symbol_query(), "");
        g.kind(&w, STYLES_TAB, &[], Lang::En);
        assert_eq!(w.get_symbol_query(), styled.as_str());
    });
}

#[test]
fn the_no_match_message_goes_when_the_search_is_cleared() {
    on_ui_thread(|| {
        let w = PanelWindow::new().unwrap();
        let g = Glue::default();
        g.opened(&w, &[], Lang::En);
        g.kind(&w, EMOJI, &[], Lang::En);
        g.query(&w, "zzzqqqxxx", &[], Lang::En);
        assert!(!w.get_symbol_empty_heading().is_empty());
        g.query(&w, "", &[], Lang::En);
        assert_eq!(w.get_symbol_empty_heading(), "");
        assert_eq!(w.get_symbol_empty_body(), "");
    });
}

#[test]
fn the_styles_text_survives_closing_and_reopening_on_any_tab() {
    on_ui_thread(|| {
        for last_tab in [STYLES_TAB, EMOJI] {
            let w = PanelWindow::new().unwrap();
            let g = Glue::default();
            g.opened(&w, &[], Lang::En);
            g.kind(&w, STYLES_TAB, &[], Lang::En);
            g.query(&w, "keep me", &[], Lang::En);
            g.kind(&w, EMOJI, &[], Lang::En);
            g.query(&w, "cat", &[], Lang::En);
            g.kind(&w, last_tab, &[], Lang::En);
            // Symbols is closed and opened again.
            g.opened(&w, &[], Lang::En);
            g.kind(&w, EMOJI, &[], Lang::En);
            assert_eq!(
                w.get_symbol_query(),
                "",
                "the search starts clean (last tab {last_tab})"
            );
            g.kind(&w, STYLES_TAB, &[], Lang::En);
            assert_eq!(w.get_symbol_query(), "keep me", "last tab {last_tab}");
            assert_eq!(g.text(), "keep me");
        }
    });
}

#[test]
fn a_blank_selection_in_styles_still_lists_the_styles() {
    on_ui_thread(|| {
        let w = PanelWindow::new().unwrap();
        let g = Glue::default();
        g.opened(&w, &[], Lang::En);
        g.kind(&w, STYLES_TAB, &[], Lang::En);
        g.query(&w, "hello world", &[], Lang::En);
        g.style_selection(&w, 5, 6);
        assert!(rows(&w) > 0);
        assert_eq!(w.get_symbol_empty_heading(), "");
    });
}
