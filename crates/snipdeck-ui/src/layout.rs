//! Running a layout pass on a window that has not been drawn.
//!
//! A conditional row (`if`) is only created or removed by a layout pass, which a frame or a walk
//! of the item tree runs. A hidden editor window that is reused has no frame: its `wanted-height`
//! still describes the rows of the last time it was drawn. [`force_layout`] walks the tree so the
//! next read of a layout-derived property is current.

use std::ops::ControlFlow;

use i_slint_core::{item_tree::ItemRc, window::WindowInner};

/// Whether the window has the keyboard (is the active one).
#[must_use]
pub fn has_keyboard(window: &slint::Window) -> bool {
    WindowInner::from_pub(window).active()
}

/// The safety net (blind test 7): a list or a control that is made anew takes the keyboard with it, and then no key
/// reaches the window, so its shortcuts are dead until Tab. When nothing on screen has the keyboard, this calls
/// `give_back`. Call it after the host redraws and before the window takes a key press.
///
/// A control that a scrolled list only has out of view is still where the user is: it is left alone. Returns whether
/// the keyboard was given back.
pub fn keep_keyboard(window: &slint::Window, give_back: impl FnOnce()) -> bool {
    let inner = WindowInner::from_pub(window);
    inner.ensure_tree_instantiated();
    let held = inner.focus_item.borrow().upgrade();
    let lost = !held.is_some_and(|item| item.is_visible() || scrolled_away(&item));
    if lost {
        give_back();
        // What takes the keyboard may be built only now (a row the list had dropped), and the key comes next.
        inner.ensure_tree_instantiated();
    }
    lost
}

/// Ahead of a key: a focus item that a scroll has out of view is scrolled back into it. Slint takes the focus from an
/// item it cannot see and the key goes to nothing, which ends a half-typed name and leaves the next key to the list.
pub fn reveal_focus(window: &slint::Window) {
    use i_slint_core::{item_tree::ParentItemTraversalMode, items::Flickable};
    let inner = WindowInner::from_pub(window);
    inner.ensure_tree_instantiated();
    let Some(item) = inner.focus_item.borrow().upgrade() else {
        return;
    };
    if item.is_visible() || !scrolled_away(&item) {
        return;
    }
    let mut cur = item.parent_item(ParentItemTraversalMode::StopAtPopups);
    while let Some(i) = cur {
        if let Some(scroll) = i.downcast::<Flickable>() {
            let (at, size) = (
                item.map_to_window(item.geometry().origin),
                item.geometry().size,
            );
            let (view_at, view) = (i.map_to_window(i.geometry().origin), i.geometry().size);
            let dx = least_move(at.x, size.width, view_at.x, view.width);
            let dy = least_move(at.y, size.height, view_at.y, view.height);
            let scroll = scroll.as_pin_ref();
            let (x, y) = (
                Flickable::FIELD_OFFSETS.content_x(),
                Flickable::FIELD_OFFSETS.content_y(),
            );
            for (content, by) in [(x, dx), (y, dy)] {
                if by.abs() > 0.0 {
                    let content = content.apply_pin(scroll);
                    let mut to = content.get();
                    to.0 += by;
                    content.set(to);
                }
            }
        }
        cur = i.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
}

/// How far a span has to move to lie inside the view's, along one axis; its start wins when it is the longer one.
fn least_move(at: f32, len: f32, view_at: f32, view_len: f32) -> f32 {
    (view_at + view_len - at - len).min(0.0).max(view_at - at)
}

/// Out of view only because of a scroll: inside a `Flickable`, and not hidden (`visible: false`) or collapsed.
fn scrolled_away(item: &ItemRc) -> bool {
    use i_slint_core::{
        item_tree::ParentItemTraversalMode,
        items::{Clip, Flickable},
    };
    let empty = |i: &ItemRc| {
        let size = i.geometry().size;
        size.width <= 0.0 || size.height <= 0.0
    };
    if empty(item) {
        return false;
    }
    let mut scrolls = false;
    let mut cur = item.parent_item(ParentItemTraversalMode::StopAtPopups);
    while let Some(i) = cur {
        if let Some(clip) = i.downcast::<Clip>() {
            let clip = clip.as_pin_ref();
            if clip.clip() && (clip.is_visibility_clip() || empty(&i)) {
                return false;
            }
        }
        scrolls |= i.downcast::<Flickable>().is_some();
        cur = i.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    scrolls
}

/// [`keep_keyboard`] after the event being handled: what a redraw takes away is gone by then. A hidden window is left
/// alone (it takes the keyboard when it is shown).
pub fn keep_keyboard_soon<C: slint::ComponentHandle + 'static>(ui: &C, give_back: fn(&C)) {
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade()
            && ui.window().is_visible()
        {
            keep_keyboard(ui.window(), || give_back(&ui));
        }
    });
}

/// Brings the rows of `window` (the `if` and `for` instances) up to date with its properties.
///
/// Reading `wanted-height` afterwards gives the height of the window as it would be drawn now.
pub fn force_layout(window: &slint::Window) {
    let root = ItemRc::new_root(WindowInner::from_pub(window).component());
    let _: Option<()> = root.visit_descendants(|_| ControlFlow::Continue(()));
}

/// The size the start-up failure window opens at, in logical pixels: its wanted width, and the
/// taller of its two views (the failure, the restore question) at that width, so the window
/// does not have to change size when the view does. Leaves the view as it was.
#[must_use]
pub fn startup_failure_size(window: &crate::StartupFailureWindow) -> (f32, f32) {
    let width = window.get_wanted_width();
    (width, startup_failure_height(window, width))
}

/// The taller of the window's two views at `width`.
fn startup_failure_height(window: &crate::StartupFailureWindow, width: f32) -> f32 {
    use slint::ComponentHandle;
    let was = window.get_confirming();
    let mut height = 0.0_f32;
    for confirming in [!was, was] {
        window.set_confirming(confirming);
        // The text wraps, so the height depends on the width: lay it out at that width with room
        // to spare, then read where the buttons ended.
        window
            .window()
            .set_size(slint::LogicalSize::new(width, 4000.0));
        force_layout(window.window());
        height = height.max(window.get_wanted_height());
    }
    height
}

/// Says whether the data folder opened, and makes the window taller if the line about a failure
/// needs the room.
pub fn show_open_folder_failed(window: &crate::StartupFailureWindow, failed: bool) {
    use slint::ComponentHandle;
    let now = window
        .window()
        .size()
        .to_logical(window.window().scale_factor());
    window.set_open_folder_failed(failed);
    let height = startup_failure_height(window, now.width).max(now.height);
    window
        .window()
        .set_size(slint::LogicalSize::new(now.width, height));
}

/// The size the "Updating your library…" window wants: its width, and the height its wrapped
/// sentence ends at.
pub fn updating_size(window: &crate::UpdatingWindow) -> (f32, f32) {
    use slint::ComponentHandle;
    let width = window.get_wanted_width();
    window
        .window()
        .set_size(slint::LogicalSize::new(width, 4000.0));
    force_layout(window.window());
    (width, window.get_wanted_height())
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
