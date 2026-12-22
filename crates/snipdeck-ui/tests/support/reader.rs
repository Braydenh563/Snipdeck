//! What a screen reader is told: the node the platform adapter reports as focused, and the live regions.
//! Shared by the tests of the keyboard's one-stop lists.

#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test binary uses part of it"
)]

use i_slint_core::{
    accessibility::{AccessibleStringProperty, accessible_descendents},
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub role: String,
    pub label: String,
    pub value: String,
    pub description: String,
    /// The place in its list and the size of the list, both as the adapter gets them ("0/9"; "/" without).
    pub place: String,
    pub checked: String,
}

fn node(item: &ItemRc) -> Node {
    let s = |p| {
        item.accessible_string_property(p)
            .unwrap_or_default()
            .to_string()
    };
    Node {
        role: format!("{:?}", item.accessible_role()),
        label: s(AccessibleStringProperty::Label),
        value: s(AccessibleStringProperty::Value),
        description: s(AccessibleStringProperty::Description),
        place: format!(
            "{}/{}",
            s(AccessibleStringProperty::ItemIndex),
            s(AccessibleStringProperty::ItemCount)
        ),
        checked: s(AccessibleStringProperty::Checked),
    }
}

fn holder(window: &slint::Window) -> Option<ItemRc> {
    let mut cur = WindowInner::from_pub(window).focus_item.borrow().upgrade();
    while let Some(i) = cur {
        if i.is_accessible() {
            return Some(i);
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    None
}

/// The accessible node that holds the keyboard focus (the list, not its row).
pub fn focus_holder(window: &slint::Window) -> Option<Node> {
    holder(window).map(|i| node(&i))
}

/// The node announced as focused: the holder, or the child it delegates the focus to, resolved the way
/// Slint's `AccessKit` adapter does.
pub fn reader_focus(window: &slint::Window) -> Option<Node> {
    let parent = holder(window)?;
    let child = parent
        .accessible_string_property(AccessibleStringProperty::DelegateFocus)
        .and_then(|s| s.parse::<usize>().ok())
        .and_then(|i| accessible_descendents(&parent).nth(i));
    Some(node(&child.unwrap_or(parent)))
}

/// Every node of the tree, depth first.
pub fn nodes(window: &slint::Window) -> Vec<Node> {
    nodes_where(window, |_| true)
}

/// The text of every polite or assertive live region that says something.
pub fn live_texts(window: &slint::Window) -> Vec<String> {
    nodes_where(window, |i| {
        i.accessible_string_property(AccessibleStringProperty::LiveRegion)
            .is_some_and(|v| v != "off")
    })
    .into_iter()
    .map(|n| n.label)
    .filter(|l| !l.is_empty())
    .collect()
}

fn nodes_where(window: &slint::Window, keep: impl Fn(&ItemRc) -> bool) -> Vec<Node> {
    fn walk(item: &ItemRc, keep: &dyn Fn(&ItemRc) -> bool, out: &mut Vec<Node>) {
        if item.is_accessible() && keep(item) {
            out.push(node(item));
        }
        for child in accessible_descendents(item) {
            walk(&child, keep, out);
        }
    }
    let root = ItemRc::new_root(WindowInner::from_pub(window).component());
    let mut out = Vec::new();
    walk(&root, &keep, &mut out);
    out
}
