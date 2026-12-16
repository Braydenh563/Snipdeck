//! Blind test 2, M11: Settings opened with the focus nowhere, and its "Help: ..." buttons did nothing when a key
//! activated them. The page opens with the focus in "Search settings" (Esc closes it from there: an empty field leaves
//! the key to the page), and Enter or Space on a help button opens its popup at once, as a click does.

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::Cell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use i_slint_core::{
    accessibility::AccessibleStringProperty,
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::{SettingsPage, testing::Harness};

#[path = "support/mod.rs"]
mod support;
use support::{key, press};

#[path = "support/editor_fixture.rs"]
mod editor;

fn settings() -> Harness<SettingsPage> {
    let h = Harness::new(SettingsPage::new, 640, 700);
    editor::settings(&h.component);
    h.settle();
    h
}

fn focus_label(h: &Harness<SettingsPage>) -> String {
    let mut cur: Option<ItemRc> = WindowInner::from_pub(h.component.window())
        .focus_item
        .borrow()
        .upgrade();
    while let Some(i) = cur {
        if i.is_accessible() {
            return i
                .accessible_string_property(AccessibleStringProperty::Label)
                .unwrap_or_default()
                .to_string();
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    String::new()
}

#[test]
fn settings_opens_with_the_focus_in_the_search_field() {
    let h = settings();
    assert_eq!(focus_label(&h), "Search settings");
}

#[test]
fn escape_closes_settings_from_the_opening_focus() {
    let h = settings();
    let closed = Rc::new(Cell::new(0));
    let c = Rc::clone(&closed);
    h.component.on_close_requested(move || c.set(c.get() + 1));
    press(h.component.window(), &key(Key::Escape));
    h.settle();
    assert_eq!(closed.get(), 1, "one Esc closes it");
}

#[test]
fn escape_clears_a_typed_search_first_and_closes_on_the_next_press() {
    let h = settings();
    let closed = Rc::new(Cell::new(0));
    let c = Rc::clone(&closed);
    h.component.on_close_requested(move || c.set(c.get() + 1));
    support::type_text(h.component.window(), "trash");
    h.settle();
    press(h.component.window(), &key(Key::Escape));
    h.settle();
    assert_eq!(closed.get(), 0, "the first Esc only clears the search");
    press(h.component.window(), &key(Key::Escape));
    h.settle();
    assert_eq!(closed.get(), 1, "the second closes the page");
}

fn tooltips(h: &Harness<SettingsPage>) -> Vec<ElementHandle> {
    ElementQuery::from_root(&h.component)
        .match_inherits("Tooltip")
        .find_all()
}

/// Tabs to the first "Help: ..." button.
fn focus_first_help_button(h: &Harness<SettingsPage>) -> String {
    for _ in 0..40 {
        press(h.component.window(), &key(Key::Tab));
        h.settle();
        let label = focus_label(h);
        if label.starts_with("Help: ") {
            return label;
        }
    }
    panic!("no help button in the first 40 stops");
}

#[test]
fn enter_and_space_on_a_help_button_open_its_popup_at_once() {
    for activate in ["\n", " "] {
        let h = settings();
        let label = focus_first_help_button(&h);
        // Resting on the button shows its tooltip only after half a second: the key must not wait.
        assert_eq!(tooltips(&h).len(), 0, "nothing is open yet on {label}");
        press(h.component.window(), activate);
        h.settle();
        assert_eq!(
            tooltips(&h).len(),
            1,
            "{activate:?} on {label:?} opened the popup"
        );
        // A reader meets the popup's words in the tree, as a text of its own.
        let tip = &tooltips(&h)[0];
        assert_eq!(tip.accessible_role(), Some(AccessibleRole::Text));
        assert_ne!(
            tip.accessible_label().unwrap_or_default().len(),
            0,
            "the popup carries its words"
        );
    }
}
