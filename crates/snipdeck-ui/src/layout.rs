//! Running a layout pass on a window that has not been drawn.
//!
//! A conditional row (`if`) is only created or removed by a layout pass, which a frame or a walk
//! of the item tree runs. A hidden editor window that is reused has no frame: its `wanted-height`
//! still describes the rows of the last time it was drawn. [`force_layout`] walks the tree so the
//! next read of a layout-derived property is current.

use std::ops::ControlFlow;

use i_slint_core::{item_tree::ItemRc, window::WindowInner};

/// Brings the rows of `window` (the `if` and `for` instances) up to date with its properties.
///
/// Reading `wanted-height` afterwards gives the height of the window as it would be drawn now.
pub fn force_layout(window: &slint::Window) {
    let root = ItemRc::new_root(WindowInner::from_pub(window).component());
    let _: Option<()> = root.visit_descendants(|_| ControlFlow::Continue(()));
}

/// Moves the keyboard focus of `window` to the next stop, as Tab does.
fn focus_next(window: &slint::Window) {
    WindowInner::from_pub(window).focus_next_item();
}

/// The spoken name of the item that holds the keyboard focus ("" when there is none or it has no name).
pub fn focus_label(window: &slint::Window) -> String {
    use i_slint_core::{
        accessibility::AccessibleStringProperty, item_tree::ParentItemTraversalMode,
    };
    let mut cur = WindowInner::from_pub(window).focus_item.borrow().upgrade();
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

/// The Settings page calls this (`SettingsFilter.land`) after a jump to a section: the focus is on the section's
/// hidden mark, and the next stops are the section's first row. A row's "?" button (its name starts with
/// `help_prefix`) is not the control, so the focus steps past it to the control itself.
pub fn land_on_first_control(window: &slint::Window, help_prefix: &str) {
    focus_next(window);
    // A "?" button is at most one stop before the control; the bound only guards a prefix that matches everything.
    for _ in 0..3 {
        if help_prefix.is_empty() || !focus_label(window).starts_with(help_prefix) {
            break;
        }
        focus_next(window);
    }
}
