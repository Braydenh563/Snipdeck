//! Blind user test 2, accessibility tree (`.claude/audit/blind2.md` H8, M1, M10, M17, L12). What a screen
//! reader meets is read the way Slint's AccessKit adapter builds it: the focus holder's nearest accessible
//! ancestor, or the descendant it delegates the focus to (`accessible-delegate-focus`).
//! Frames come from the headless renderer; the frozen clock never moves on its own.

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use i_slint_core::{
    accessibility::{AccessibleStringProperty, accessible_descendents},
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::{ItemEditor, PanelWindow, testing::Harness};

#[path = "support/mod.rs"]
mod support;
use support::{key, press};

#[path = "support/editor_fixture.rs"]
mod editor;
#[path = "support/panel_fixture.rs"]
mod panel_fx;

#[derive(Clone, Debug, PartialEq)]
struct Node {
    role: String,
    label: String,
    value: String,
    description: String,
    checkable: String,
    checked: String,
    selected: String,
    expandable: String,
    expanded: String,
    enabled: String,
}

fn node(i: &ItemRc) -> Node {
    let s = |p| {
        i.accessible_string_property(p)
            .unwrap_or_default()
            .to_string()
    };
    Node {
        role: format!("{:?}", i.accessible_role()),
        label: s(AccessibleStringProperty::Label),
        value: s(AccessibleStringProperty::Value),
        description: s(AccessibleStringProperty::Description),
        checkable: s(AccessibleStringProperty::Checkable),
        checked: s(AccessibleStringProperty::Checked),
        selected: s(AccessibleStringProperty::ItemSelected),
        expandable: s(AccessibleStringProperty::Expandable),
        expanded: s(AccessibleStringProperty::Expanded),
        enabled: s(AccessibleStringProperty::Enabled),
    }
}

/// The focus holder's nearest accessible ancestor.
fn focused_item(window: &slint::Window) -> Option<ItemRc> {
    let item = WindowInner::from_pub(window)
        .focus_item
        .borrow()
        .upgrade()?;
    let mut cur: Option<ItemRc> = Some(item);
    while let Some(i) = cur {
        if i.is_accessible() {
            return Some(i);
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    None
}

/// What the platform adapter reports as focused: the focus holder, or the child it delegates the
/// focus to.
fn reader_focus(window: &slint::Window) -> Option<Node> {
    let parent = focused_item(window)?;
    let delegated = parent
        .accessible_string_property(AccessibleStringProperty::DelegateFocus)
        .and_then(|s| s.parse::<usize>().ok())
        .and_then(|i| accessible_descendents(&parent).nth(i));
    Some(node(&delegated.unwrap_or(parent)))
}

/// The nearest accessible ancestor of the focus holder.
fn focused(window: &slint::Window) -> Option<Node> {
    focused_item(window).map(|i| node(&i))
}

fn tab_to(w: &slint::Window, limit: usize, want: impl Fn(&Node) -> bool) -> Option<Node> {
    for _ in 0..limit {
        press(w, &key(Key::Tab));
        if let Some(n) = focused(w).filter(|n| want(n)) {
            return Some(n);
        }
    }
    None
}

fn panel() -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, 320, 560);
    panel_fx::populate(&h.component);
    h.component.set_selected_index(0);
    h.settle();
    h
}

/// Every accessible node under the window, in tree order.
fn all_nodes(window: &slint::Window) -> Vec<(ItemRc, Node)> {
    fn walk(item: &ItemRc, out: &mut Vec<(ItemRc, Node)>) {
        for child in accessible_descendents(item) {
            out.push((child.clone(), node(&child)));
            walk(&child, out);
        }
    }
    let root = WindowInner::from_pub(window)
        .window_item_rc()
        .expect("a window item");
    let mut out = Vec::new();
    walk(&root, &mut out);
    out
}

// H8, as delivered: with the arrows in the Panel list the reader is on the list, which names the current row
// as its value, and every row is in the tree once. Handing the reader's focus to the row itself is blocked in
// Slint 1.18.1: the rows sit in a virtualised ListView, and `accessible-delegate-focus` counts only the rows
// that exist (`.claude/remaining/a11y.md`).
#[test]
fn panel_list_names_the_current_row_and_shows_each_row_once() {
    let h = panel();
    let w = h.component.window();
    let once = |title: &str| {
        let n = all_nodes(w)
            .into_iter()
            .filter(|(_, n)| n.role == "ListItem" && n.label.starts_with(title))
            .count();
        assert_eq!(n, 1, "{title}: one row in the tree");
    };
    let r = reader_focus(w).expect("a reader focus on open");
    assert_eq!(
        (r.role.as_str(), r.label.as_str()),
        ("List", "Item list"),
        "on open: {r:?}"
    );
    assert!(r.value.starts_with("Thanks, received"), "{r:?}");
    once("Thanks, received");
    press(w, &key(Key::DownArrow));
    h.settle();
    let r = reader_focus(w).expect("a reader focus");
    assert_eq!(r.label, "Item list", "after Down: {r:?}");
    assert!(r.value.starts_with("Invoice reminder"), "{r:?}");
    once("Invoice reminder");
    press(w, &key(Key::End));
    h.settle();
    let r = reader_focus(w).expect("a reader focus");
    assert!(r.value.starts_with("Q3 report"), "after End: {r:?}");
    once("Q3 report");
}

// H8: the pinned chips: the reader follows Left and Right to the chip (and "+N more").
#[test]
fn pinned_strip_hands_the_reader_to_the_chip() {
    let h = panel();
    let w = h.component.window();
    tab_to(w, 30, |n| n.label == "Pinned items").expect("the strip is a Tab stop");
    let r = reader_focus(w).expect("a reader focus");
    assert_eq!(r.role, "Button", "{r:?}");
    assert_eq!(r.label, "Invoice reminder", "{r:?}");
    press(w, &key(Key::RightArrow));
    let r = reader_focus(w).expect("a reader focus");
    assert_eq!(r.label, "Retry helper", "{r:?}");
    // Three pins are three chips (polish 1, blind test 4 L2): the third stop is the third chip, and the last.
    press(w, &key(Key::RightArrow));
    let r = reader_focus(w).expect("a reader focus");
    assert_eq!(r.label, "Retry helper", "{r:?}");
    press(w, &key(Key::RightArrow));
    let r = reader_focus(w).expect("a reader focus");
    assert_eq!(
        r.label, "Retry helper",
        "no stop after the last chip: {r:?}"
    );
}

// H8 with more pins than chips: the third stop is "+N more".
#[test]
fn pinned_strip_hands_the_reader_to_the_more_button() {
    let h = panel();
    h.component
        .set_pinned(slint::ModelRc::new(slint::VecModel::from(
            panel_fx::pinned_n(4),
        )));
    let w = h.component.window();
    tab_to(w, 30, |n| n.label == "Pinned items").expect("the strip is a Tab stop");
    press(w, &key(Key::RightArrow));
    let r = reader_focus(w).expect("a reader focus");
    assert_eq!(r.label, "Pinned 02", "{r:?}");
    press(w, &key(Key::RightArrow));
    let r = reader_focus(w).expect("a reader focus");
    assert_eq!(r.label, "+2 more", "{r:?}");
}

// L12: the template placeholder help has no node without a role.
#[test]
fn template_placeholder_help_has_a_role() {
    let h = Harness::new(ItemEditor::new, 560, 900);
    editor::text_item(&h.component);
    h.component.set_kind_index(3);
    h.settle();
    let unnamed: Vec<String> = all_nodes(h.component.window())
        .into_iter()
        .filter(|(_, n)| n.role == "None")
        .map(|(_, n)| n.label)
        .collect();
    assert_eq!(unnamed, Vec::<String>::new(), "template editor");
}

// L12: a tag chip in the editor is a removable label, not a toggle with no state.
#[test]
fn editor_tag_chip_is_not_a_toggle() {
    let h = Harness::new(ItemEditor::new, 560, 900);
    editor::text_item(&h.component);
    h.settle();
    let chips: Vec<Node> = all_nodes(h.component.window())
        .into_iter()
        .map(|(_, n)| n)
        .filter(|n| n.role == "Button" && n.label == "billing")
        .collect();
    assert_eq!(chips.len(), 1, "one chip for the ticked tag: {chips:?}");
    assert_ne!(
        chips[0].checkable, "true",
        "a chip with an x is not a toggle: {:?}",
        chips[0]
    );
}

// M1: with Symbols or Colours open from the tab row, the reader hears the page on the row it is on
// (the bar keeps the focus; its value names the page), not a stale list tab.
#[test]
fn tab_row_value_names_the_open_page() {
    let h = panel();
    h.component.set_symbols_available(true);
    h.component.set_colours_available(true);
    h.settle();
    let w = h.component.window();
    tab_to(w, 20, |n| n.label == "Lists").expect("the tab row is a stop");
    press(w, &key(Key::Home));
    press(w, &key(Key::LeftArrow));
    h.settle();
    assert_eq!(
        reader_focus(w).map(|n| n.value),
        Some("Colours".to_string()),
        "Left from the first list"
    );
    press(w, &key(Key::LeftArrow));
    h.settle();
    assert_eq!(
        reader_focus(w).map(|n| n.value),
        Some("Symbols".to_string()),
        "Left from Colours"
    );
}

// M10: a combo box says it can expand, and says whether it is open.
#[test]
fn editor_combo_boxes_are_expandable() {
    let h = Harness::new(ItemEditor::new, 560, 900);
    editor::text_item(&h.component);
    h.settle();
    let combos: Vec<Node> = all_nodes(h.component.window())
        .into_iter()
        .map(|(_, n)| n)
        .filter(|n| n.role == "Combobox")
        .collect();
    assert_ne!(combos.len(), 0, "the editor has combo boxes");
    let flat: Vec<(String, String, String)> = combos
        .iter()
        .map(|n| (n.label.clone(), n.expandable.clone(), n.expanded.clone()))
        .collect();
    let closed: Vec<(String, String, String)> = flat
        .iter()
        .map(|(l, _, _)| (l.clone(), "true".into(), "false".into()))
        .collect();
    assert_eq!(flat, closed, "every combo box is expandable and closed");
}

// L12: an item's kind and tags are said with its row. They go in the description, so the name stays what the row
// shows (title, then preview) and nothing that reads names has to change.
#[test]
fn a_row_says_its_kind_and_tags_in_the_description_and_keeps_its_name() {
    let h = panel();
    let mut rows = panel_fx::sample_rows();
    rows[1].tags = "billing, sql".into();
    panel_fx::set_rows(&h.component, rows);
    h.settle();
    let nodes = all_nodes(h.component.window());
    let row = |title: &str| {
        nodes
            .iter()
            .find(|(_, n)| n.role == "ListItem" && n.label.starts_with(title))
            .map_or_else(|| panic!("no row {title:?}"), |(_, n)| n.clone())
    };
    let tagged = row("Invoice reminder");
    assert!(
        tagged.label.starts_with("Invoice reminder, "),
        "the name is the title and the preview: {tagged:?}"
    );
    assert!(
        !tagged.label.contains("tags") && !tagged.label.contains("Template"),
        "the name carries neither the kind nor the tags: {tagged:?}"
    );
    assert_eq!(
        tagged.description, "Template, tags: billing, sql",
        "kind first, the tags last"
    );
    let plain = row("Thanks, received");
    assert_eq!(
        plain.description, "Text",
        "a row with no tags says its kind alone"
    );
}

// Blind test 3 H5: with Symbols open the focus holder is not called "Item list" and holds no hidden row.
#[test]
fn symbols_tab_does_not_present_the_hidden_item_list() {
    let h = panel();
    let w = h.component.window();
    h.component.set_symbols_open(true);
    h.settle();
    for _ in 0..12 {
        press(w, &key(Key::Tab));
        h.settle();
        let n = focused(w);
        assert!(
            n.as_ref().is_none_or(|n| n.label != "Item list"),
            "Tab reached the hidden item list: {n:?}"
        );
    }
}
