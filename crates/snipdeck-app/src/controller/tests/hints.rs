//! The one-time hints through the controller: each shows once, is remembered in the settings, can be dismissed, never
//! shows two at a time, and waits for the welcome tour. The clock is the fixed one the other controller tests use.

use super::*;
use crate::hints::{Hint, HintWindow};

fn seen(hints: &[Hint]) -> Settings {
    Settings {
        panel_pinned: true,
        hints_seen: hints.iter().map(|h| h.id().to_owned()).collect(),
        ..Settings::new_install()
    }
}

/// The hints the ordinary test library's rows already raise (a plain list of several items, one a template).
const ROWS: [Hint; 2] = [Hint::Marking, Hint::Placeholders];

/// Dismisses hints one after another until none shows; returns them in the order they came.
fn run_through(w: &mut World) -> Vec<Hint> {
    let mut shown = Vec::new();
    for _ in 0..10 {
        w.ctl.offer_panel_hints(false);
        let Some(hint) = showing(w) else { break };
        shown.push(hint);
        w.ctl.dismiss_hint();
    }
    shown
}

fn showing(w: &World) -> Option<Hint> {
    w.ctl.view().hint
}

#[test]
fn a_hint_shows_when_its_surface_appears_and_is_recorded_as_seen() {
    let mut w = world();
    assert_eq!(showing(&w), None, "nothing before the Panel is drawn");
    w.ctl.offer_panel_hints(false);
    // The ordinary test library holds several items and no stack: the marking hint's surface.
    assert_eq!(showing(&w), Some(Hint::Marking));
    assert!(
        w.ctl
            .settings()
            .hints_seen
            .iter()
            .any(|s| s == Hint::Marking.id())
    );
}

#[test]
fn a_dismissed_hint_does_not_come_back() {
    let mut w = world();
    let shown = run_through(&mut w);
    assert_eq!(shown, ROWS, "each once, in order");
    // Redrawing again brings none of them back.
    w.ctl.offer_panel_hints(false);
    w.ctl.offer_panel_hints(false);
    assert_eq!(showing(&w), None, "shown once is shown once");
}

#[test]
fn a_hint_stays_up_across_redraws_until_it_is_dismissed() {
    let mut w = world();
    w.ctl.offer_panel_hints(false);
    w.ctl.offer_panel_hints(false);
    assert_eq!(showing(&w), Some(Hint::Marking));
    assert_eq!(
        w.ctl
            .settings()
            .hints_seen
            .iter()
            .filter(|s| *s == Hint::Marking.id())
            .count(),
        1
    );
}

#[test]
fn a_hint_seen_in_an_earlier_run_does_not_show_again() {
    let mut w = world();
    run_through(&mut w);
    let saved = w.ctl.settings().clone();
    let mut again = world_with(Some(outlook()), saved);
    again.ctl.offer_panel_hints(false);
    assert_eq!(showing(&again), None);
}

#[test]
fn two_hints_never_show_at_once() {
    let mut w = world();
    let id = w.ids[0];
    super::use_paste::make_sensitive(&mut w, id);
    w.ctl.refresh_panel().expect("refresh");
    w.ctl.offer_panel_hints(false);
    let first = showing(&w).expect("one hint");
    // The second surface (the sensitive item) waits behind the first.
    w.ctl.offer_panel_hints(true);
    assert_eq!(showing(&w), Some(first));
    w.ctl.dismiss_hint();
    w.ctl.offer_panel_hints(true);
    let second = showing(&w).expect("the next hint");
    assert_ne!(first, second);
}

#[test]
fn the_palettes_hint_shows_with_the_colours_tab() {
    let mut w = world_with(Some(outlook()), seen(&ROWS));
    w.ctl.offer_panel_hints(false);
    assert_eq!(showing(&w), None);
    w.ctl.offer_panel_hints(true);
    assert_eq!(showing(&w), Some(Hint::Palettes));
}

#[test]
fn the_sensitive_hint_shows_with_a_sensitive_item() {
    let mut w = world_with(Some(outlook()), seen(&ROWS));
    let id = w.ids[0];
    super::use_paste::make_sensitive(&mut w, id);
    w.ctl.refresh_panel().expect("refresh");
    w.ctl.offer_panel_hints(false);
    assert_eq!(showing(&w), Some(Hint::Sensitive));
}

#[test]
fn a_hint_goes_when_its_surface_leaves() {
    let mut w = world_with(Some(outlook()), seen(&ROWS));
    w.ctl.offer_panel_hints(true);
    assert_eq!(showing(&w), Some(Hint::Palettes));
    w.ctl.offer_panel_hints(false);
    assert_eq!(showing(&w), None);
}

#[test]
fn no_hint_shows_over_the_welcome_tour() {
    let mut w = world();
    w.ctl.show_welcome_tour();
    w.ctl.offer_panel_hints(false);
    assert_eq!(showing(&w), None);
    assert_eq!(w.ctl.settings().hints_seen, Vec::<String>::new());
}

#[test]
fn the_main_window_and_the_panel_share_one_hint_at_a_time() {
    let mut w = world();
    w.ctl.offer_panel_hints(false);
    assert_eq!(w.ctl.hint(HintWindow::Panel), Some(Hint::Marking));
    let screen = w.ctl.main_screen();
    assert_eq!(screen.hint, None, "the Panel holds the hint");
    w.ctl.dismiss_hint();
    let screen = w.ctl.main_screen();
    assert_ne!(screen.hint, Some(Hint::Marking), "it was seen");
}

#[test]
fn a_hint_goes_when_the_panel_hides_and_the_main_window_may_then_show_one() {
    let mut w = world();
    w.ctl.offer_panel_hints(false);
    assert_eq!(showing(&w), Some(Hint::Marking));
    w.ctl.hide_panel_hint();
    assert_eq!(showing(&w), None);
    let screen = w.ctl.main_screen();
    assert_eq!(screen.hint, Some(Hint::Placeholders), "the next unseen one");
}

#[test]
fn a_main_window_nobody_can_see_does_not_use_up_a_hint() {
    let mut w = world();
    w.ctl.set_main_on_screen(false);
    let screen = w.ctl.main_screen();
    assert_eq!(screen.hint, None);
    assert!(w.ctl.settings().hints_seen.is_empty(), "none was spent");
    w.ctl.set_main_on_screen(true);
    assert!(
        w.ctl.main_screen().hint.is_some(),
        "it shows with the window"
    );
}

#[test]
fn a_hint_left_in_a_closed_main_window_does_not_hold_back_the_panel() {
    let mut w = world();
    w.ctl.set_main_on_screen(true);
    assert!(w.ctl.main_screen().hint.is_some());
    w.ctl.set_main_on_screen(false);
    assert_eq!(showing(&w), None);
    w.ctl.offer_panel_hints(false);
    assert!(w.ctl.hint(HintWindow::Panel).is_some());
}

#[test]
fn a_board_menu_hint_left_in_a_closed_main_window_does_not_hold_back_the_panel() {
    let mut w = world_with(Some(outlook()), seen(&[]));
    w.ctl.set_main_on_screen(true);
    w.ctl.main_board_menu_open();
    let _ = w.ctl.main_screen();
    assert_eq!(w.ctl.hint(HintWindow::Main), Some(Hint::Boards));
    w.ctl.set_main_on_screen(false);
    w.ctl.offer_panel_hints(false);
    assert!(w.ctl.hint(HintWindow::Panel).is_some());
}

#[test]
fn the_boards_hint_stays_after_the_board_menu_closes_until_dismissed() {
    let mut w = world_with(Some(outlook()), seen(&[]));
    w.ctl.open_board_menu();
    w.ctl.offer_panel_hints(false);
    assert_eq!(showing(&w), Some(Hint::Boards));
    w.ctl.close_board_menu();
    w.ctl.offer_panel_hints(false);
    assert_eq!(
        showing(&w),
        Some(Hint::Boards),
        "the menu's scrim covered it; it must be readable after the menu closes"
    );
    w.ctl.dismiss_hint();
    w.ctl.offer_panel_hints(false);
    assert_ne!(showing(&w), Some(Hint::Boards), "dismissed for good");
}
