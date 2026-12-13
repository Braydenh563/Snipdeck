//! M26: Settings is one tall page (over two thousand items in the live tree) under the software renderer. It builds its sections in steps: the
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

/// Every item of the live item tree, counted by walking it: conditional bodies exist only while their condition holds.
fn items(h: &Harness<SettingsPage>) -> usize {
    fn count(item: &ItemRc) -> usize {
        let mut n = 1;
        let mut child = item.first_child();
        while let Some(c) = child {
            n += count(&c);
            child = c.next_sibling();
        }
        n
    }
    let tree = WindowInner::from_pub(h.component.window()).component();
    count(&ItemRc::new_root(tree))
}

/// The accessible names of the group boxes in the live item tree, in tree order.
fn section_names(h: &Harness<SettingsPage>) -> Vec<String> {
    fn walk(item: &ItemRc, out: &mut Vec<String>) {
        if item.is_accessible()
            && item.accessible_role() == i_slint_core::items::AccessibleRole::Groupbox
        {
            out.push(
                item.accessible_string_property(AccessibleStringProperty::Label)
                    .unwrap_or_default()
                    .to_string(),
            );
        }
        let mut child = item.first_child();
        while let Some(c) = child {
            walk(&c, out);
            child = c.next_sibling();
        }
    }
    let mut out = Vec::new();
    walk(
        &ItemRc::new_root(WindowInner::from_pub(h.component.window()).component()),
        &mut out,
    );
    out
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

/// Puts the page back as it opens, on the same window (a second window would restart the frozen clock).
fn reopen(h: &Harness<SettingsPage>) {
    h.component.set_sections_built(2);
    h.settle();
}

/// The nine section titles, in page order.
const TITLES: [&str; 9] = [
    "Shortcuts",
    "Appearance",
    "Panel layout",
    "Opening the Panel",
    "Privacy",
    "Programs",
    "Typing",
    "Backups and your data",
    "Support",
];

#[test]
fn a_page_opens_with_a_fraction_of_its_items_and_builds_the_rest_in_steps() {
    let h = fresh();
    assert_eq!(h.component.get_sections_built(), 2);
    let at_open = items(&h);
    run_build_steps(&h);
    assert_eq!(h.component.get_sections_built(), SECTIONS);
    let finished = items(&h);
    // Measured on the page as it stands: the first two sections are under a third of the items.
    assert!(
        at_open * 2 < finished,
        "the page opened with {at_open} of its {finished} items: the later sections are not waiting"
    );
    // The timer builds one section per tick, never all at once.
    reopen(&h);
    h.advance(Duration::from_millis(1));
    h.settle();
    assert_eq!(h.component.get_sections_built(), 3, "one section per tick");
    let one_tick = items(&h);
    assert!(one_tick > at_open, "a tick builds a section");
    assert!(one_tick < finished, "one tick does not build the page");
}

#[test]
fn every_section_has_its_name_before_its_rows_are_built() {
    let h = fresh();
    let at_open = items(&h);
    let names_at_open = section_names(&h);
    for title in TITLES {
        assert!(
            names_at_open.iter().any(|n| n == title),
            "{title:?} is missing at open: {names_at_open:?}"
        );
    }
    run_build_steps(&h);
    assert!(items(&h) > at_open);
    let names_finished = section_names(&h);
    for title in TITLES {
        assert!(
            names_finished.iter().any(|n| n == title),
            "{title:?} is missing when finished"
        );
    }
    assert!(
        names_at_open.iter().all(|n| !n.trim().is_empty()),
        "{names_at_open:?}"
    );
}

#[test]
fn the_finished_page_is_the_page_with_every_section_built() {
    let h = fresh();
    run_build_steps(&h);
    let by_timer = (items(&h), section_names(&h));
    reopen(&h);
    h.component.set_sections_built(SECTIONS); // what the fixture, and the page before the change, give
    h.settle();
    assert_eq!(by_timer, (items(&h), section_names(&h)));
}

#[test]
fn the_keyboard_walk_of_the_finished_page_reaches_rows_of_the_late_sections() {
    let h = fresh();
    run_build_steps(&h);
    let order = tab_order(&h, 130);
    // Rows of Opening the Panel (section 3) are Tab stops once built, in page order after the earlier sections.
    let at = |needle: &str| order.iter().position(|l| l.contains(needle));
    let (theme, hover) = (at("Theme"), at("Hover delay"));
    assert!(
        theme.is_some() && hover.is_some() && theme < hover,
        "Appearance rows come before Opening the Panel rows: {order:?}"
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
        SECTIONS,
        "the jump records that the whole page is built"
    );
}

#[test]
fn clearing_a_search_keeps_the_rows_it_built() {
    let h = fresh();
    h.component
        .global::<SettingsFilter<'_>>()
        .on_matches(|text, query| text.to_lowercase().contains(&query.to_lowercase()));
    let at_open = items(&h);
    let filter = h.component.global::<SettingsFilter<'_>>();
    filter.set_query("backup".into());
    h.settle();
    filter.set_query("".into());
    h.settle();
    assert_eq!(h.component.get_sections_built(), SECTIONS);
    assert!(
        items(&h) > at_open * 2,
        "the rows built for the search stay when it is cleared: {} items against {at_open} at open",
        items(&h)
    );
}
