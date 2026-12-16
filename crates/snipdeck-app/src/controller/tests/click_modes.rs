//! The Panel's click modes: what a click, a double click, a middle click and Enter do for each
//! "Clicking an item", "Middle-click" and "Enter" choice. Selecting is what the view does before
//! any of these calls, so "only selects" is an empty effect list and nothing used.

use super::*;
use crate::controller::ClickKind;
use crate::settings::{PanelClick, PanelEnter, PanelMiddleClick};

fn used(w: &World) -> usize {
    w.ctl.services().clipboard.written.len()
}

fn pasted(w: &World) -> usize {
    w.ctl.services().keyboard.sent.len()
}

fn set(w: &mut World, click: PanelClick) {
    w.ctl.update_settings(|s| s.panel_click = click);
}

#[test]
fn single_click_mode_uses_on_the_click_and_ignores_the_double_click() {
    let mut w = world();
    assert_eq!(w.ctl.settings().panel_click, PanelClick::Single);
    w.ctl.click_row(1, ClickKind::Click);
    assert_eq!((used(&w), pasted(&w)), (1, 1), "pasted into Outlook");
    w.ctl.click_row(1, ClickKind::DoubleClick);
    assert_eq!(
        (used(&w), pasted(&w)),
        (1, 1),
        "the second click is not a second use"
    );
}

#[test]
fn single_click_mode_copies_when_there_is_no_target() {
    let mut w = world();
    w.targets.set(None);
    w.ctl.on_target_changed();
    w.ctl.click_row(0, ClickKind::Click);
    assert_eq!((used(&w), pasted(&w)), (1, 0));
}

#[test]
fn double_click_mode_selects_on_one_click_and_uses_on_two() {
    let mut w = world();
    set(&mut w, PanelClick::Double);
    assert_eq!(w.ctl.click_row(1, ClickKind::Click), Vec::new());
    assert_eq!((used(&w), pasted(&w)), (0, 0));
    w.ctl.click_row(1, ClickKind::DoubleClick);
    assert_eq!((used(&w), pasted(&w)), (1, 1));
}

#[test]
fn paste_mode_pastes_on_one_click_and_only_selects_with_no_target() {
    let mut w = world();
    set(&mut w, PanelClick::Paste);
    w.ctl.click_row(1, ClickKind::Click);
    assert_eq!((used(&w), pasted(&w)), (1, 1));
    w.ctl.click_row(1, ClickKind::DoubleClick);
    assert_eq!(used(&w), 1, "a double click adds nothing");
    w.targets.set(None);
    w.ctl.on_target_changed();
    w.ctl.click_row(2, ClickKind::Click);
    assert_eq!(
        (used(&w), pasted(&w)),
        (1, 1),
        "no app to paste into: selects only"
    );
}

#[test]
fn middle_click_pins_opens_or_does_nothing() {
    let mut w = world();
    let id = w.ctl.model().rows()[1].id;
    assert!(!w.ctl.store().item(id).expect("item").pinned);
    w.ctl.click_row(1, ClickKind::Middle);
    assert!(
        w.ctl.store().item(id).expect("item").pinned,
        "pin is the default"
    );
    w.ctl.click_row(1, ClickKind::Middle);
    assert!(!w.ctl.store().item(id).expect("item").pinned, "and unpins");
    w.ctl
        .update_settings(|s| s.panel_middle_click = PanelMiddleClick::Open);
    assert_eq!(
        w.ctl.click_row(1, ClickKind::Middle),
        [Effect::EditItem(id)]
    );
    assert!(!w.ctl.store().item(id).expect("item").pinned);
    w.ctl
        .update_settings(|s| s.panel_middle_click = PanelMiddleClick::Nothing);
    assert_eq!(w.ctl.click_row(1, ClickKind::Middle), Vec::new());
    assert!(!w.ctl.store().item(id).expect("item").pinned);
    assert_eq!(used(&w), 0, "a middle click never uses the item");
}

#[test]
fn enter_pastes_or_copies_whatever_the_click_mode_is() {
    for click in [PanelClick::Single, PanelClick::Double, PanelClick::Paste] {
        let mut w = world();
        set(&mut w, click);
        w.ctl.click_row(1, ClickKind::Enter);
        assert_eq!((used(&w), pasted(&w)), (1, 1), "{click:?}: Enter pastes");
        let mut w = world();
        set(&mut w, click);
        w.ctl.update_settings(|s| s.panel_enter = PanelEnter::Copy);
        w.ctl.click_row(1, ClickKind::Enter);
        assert_eq!(
            (used(&w), pasted(&w)),
            (1, 0),
            "{click:?}: Enter copies only"
        );
    }
}

#[test]
fn the_plain_activation_still_uses_in_every_mode() {
    // The screen reader's default action and the keyboard shortcuts call `activate_row`.
    for click in [PanelClick::Single, PanelClick::Double, PanelClick::Paste] {
        let mut w = world();
        set(&mut w, click);
        w.ctl.activate_row(1, UseMode::Paste);
        assert_eq!(used(&w), 1, "{click:?}");
    }
}

#[test]
fn a_click_selects_the_row_in_the_model_so_delete_hits_it() {
    let mut w = world();
    w.ctl.model.select_row(0);
    w.ctl.click_row(1, ClickKind::Click);
    assert_eq!(w.ctl.model.selected_position(), Some(1));
    set(&mut w, PanelClick::Double);
    w.ctl.model.select_row(0);
    w.ctl.click_row(1, ClickKind::Click);
    assert_eq!(
        w.ctl.model.selected_position(),
        Some(1),
        "select-only click"
    );
}

#[test]
fn hover_edit_selects_the_row_it_edits() {
    let mut w = world();
    w.ctl.model.select_row(0);
    w.ctl.edit_row(1);
    assert_eq!(w.ctl.model.selected_position(), Some(1));
}

#[test]
fn undo_of_a_delete_puts_the_selection_on_the_restored_row() {
    let mut w = world();
    let first = w.ctl.model.rows()[0].id;
    w.ctl.model.select_row(0);
    w.ctl.delete_row(0);
    w.ctl.model.select_row(1);
    w.ctl.undo();
    assert_eq!(
        w.ctl.model.selected(),
        Some(first),
        "the restored item is the selected one"
    );
}
