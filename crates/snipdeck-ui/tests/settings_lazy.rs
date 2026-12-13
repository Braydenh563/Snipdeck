//! M26: Settings is one tall page (about 700 items) under the software renderer. It builds its sections in steps: the
//! first two have their rows when the window opens, the others get theirs from a 1 ms timer (one section per tick),
//! and a search or a jump to a section builds the rest at once. These tests pin how many items exist at each point
//! (a count, never a duration), that the finished page is the page the eager build gave, and that every section keeps
//! its name for a screen reader while its rows are still to come. Time is the harness's frozen clock.

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementQuery};
use i_slint_core::{
    accessibility::AccessibleStringProperty,
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::{SettingsFilter, SettingsPage, testing::Harness};

#[path = "support/mod.rs"]
mod support;
use support::{key, press};

#[path = "support/editor_fixture.rs"]
mod editor;

/// The sections of the page.
const SECTIONS: i32 = 9;

/// A page as the app opens it: filled with the sample data, its sections not yet built beyond the first two.
fn fresh() -> Harness<SettingsPage> {
    let h = Harness::new(SettingsPage::new, 640, 700);
    editor::settings(&h.component);
    // The fixture builds every section (the other tests want the finished page): put the page back as it opens.
    h.component.set_sections_built(2);
    h.settle();
    h
}

/// Runs the page's build timer to its end: one tick per section still to come.
fn run_build_steps(h: &Harness<SettingsPage>) {
    for _ in 0..SECTIONS {
        h.advance(Duration::from_millis(1));
        h.settle();
    }
}

/// Everything in the page's tree: every item that has a type name or an accessible role.
fn items(h: &Harness<SettingsPage>) -> usize {
    ElementQuery::from_root(&h.component)
        .match_descendants()
        .find_all()
        .len()
}

fn section_names(h: &Harness<SettingsPage>) -> Vec<String> {
    ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_all()
        .iter()
        .map(|e| e.accessible_label().unwrap_or_default().to_string())
        .collect()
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

/// The names of the first `stops` keyboard stops after the search field, in order.
fn tab_order(h: &Harness<SettingsPage>, stops: usize) -> Vec<String> {
    (0..stops)
        .map(|_| {
            press(h.component.window(), &key(Key::Tab));
            h.settle();
            focus_label(h)
        })
        .collect()
}

#[test]
fn a_page_opens_with_a_fraction_of_its_items_and_builds_the_rest_in_steps() {
    let h = fresh();
    assert_eq!(h.component.get_sections_built(), 2);
    let at_open = items(&h);
    run_build_steps(&h);
    assert_eq!(h.component.get_sections_built(), SECTIONS);
    let finished = items(&h);
    // Measured on the page as it stands: the first two sections are about a third of the items.
    assert!(
        at_open * 2 < finished,
        "the page opened with {at_open} of its {finished} items: the later sections are not waiting"
    );
    // The timer builds one section per tick, never all at once.
    let h = fresh();
    h.advance(Duration::from_millis(1));
    h.settle();
    assert_eq!(h.component.get_sections_built(), 3, "one section per tick");
    assert!(items(&h) < finished, "one tick does not build the page");
}

#[test]
fn every_section_has_its_name_before_its_rows_are_built() {
    let h = fresh();
    let names_at_open = section_names(&h);
    run_build_steps(&h);
    let names_finished = section_names(&h);
    assert_eq!(names_at_open.len(), SECTIONS as usize, "{names_at_open:?}");
    assert_eq!(names_at_open, names_finished);
    assert!(
        names_at_open.iter().all(|n| !n.trim().is_empty()),
        "{names_at_open:?}"
    );
}

#[test]
fn the_finished_page_has_the_items_of_the_eager_page() {
    let lazy = fresh();
    run_build_steps(&lazy);
    let after_steps = items(&lazy);
    let eager = Harness::new(SettingsPage::new, 640, 700);
    editor::settings(&eager.component); // builds every section at once
    eager.settle();
    assert_eq!(after_steps, items(&eager));
}

#[test]
fn the_keyboard_order_of_the_finished_page_is_the_eager_pages() {
    let lazy = fresh();
    run_build_steps(&lazy);
    let after_steps = tab_order(&lazy, 130);
    let eager = Harness::new(SettingsPage::new, 640, 700);
    editor::settings(&eager.component);
    eager.settle();
    let order = tab_order(&eager, 130);
    assert_eq!(after_steps, order);
    // The walk reaches rows of a late section: the order really covers the page, not only the first sections.
    assert!(
        order.iter().any(|l| l.contains("Hover delay")),
        "the walk of {} stops never reached a row of Opening the Panel: {order:?}",
        order.len()
    );
}

#[test]
fn a_typed_search_builds_every_section_at_once() {
    let h = fresh();
    h.component
        .global::<SettingsFilter<'_>>()
        .on_matches(|text, query| text.to_lowercase().contains(&query.to_lowercase()));
    let at_open = items(&h);
    h.component
        .global::<SettingsFilter<'_>>()
        .set_query("backup".into());
    h.settle();
    assert!(
        items(&h) > at_open,
        "a search can match any section: they all build"
    );
}

#[test]
fn a_jump_to_a_late_section_builds_the_sections_above_it_first() {
    let h = fresh();
    let at_open = items(&h);
    let filter = h.component.global::<SettingsFilter<'_>>();
    filter.set_jump_target(7);
    filter.set_jump_seq(filter.get_jump_seq() + 1);
    h.settle();
    assert!(
        items(&h) > at_open,
        "the jump to Backups and your data built nothing: its position would be wrong"
    );
    assert_eq!(
        h.component.get_sections_built(),
        2,
        "the timer was not needed: the jump builds the sections itself"
    );
}
