//! Lets go of a closed dialog, so it leaves the accessibility tree (blind test 1, M16).
//!
//! Slint's `hide()` keeps the native window and with it its accessibility tree: a closed dialog
//! stays in a screen reader's list of windows (on Linux an AT-SPI `frame`, which can still say
//! `active`). The dialogs whose fields are filled again on every open (the Welcome tour, the
//! item, list and board editors, the Tag and Board managers) are let go of on close and made
//! again on the next open. The always-on and hotkey windows (Panel, Main, Quick box, template
//! fill, toasts) stay hidden instead: see `.claude/remaining/a11y.md`.
//!
//! A close is often asked for from the window's own callback (Save, Esc, the title bar's X), and
//! a component must not be freed while its callback runs: the drop waits for the next turn of
//! the event loop.

use std::{cell::RefCell, time::Duration};

use slint::ComponentHandle;

/// Hides the window in `slot`, empties the slot and drops the window on the next turn of the
/// event loop. Does nothing when the slot is empty or in use (the next close tries again).
pub fn release<W: ComponentHandle + 'static>(slot: &RefCell<Option<W>>) {
    let window = slot.try_borrow_mut().ok().and_then(|mut slot| slot.take());
    let_go(window);
}

/// Hides `window`, if any, and drops it on the next turn of the event loop.
pub fn let_go<W: ComponentHandle + 'static>(window: Option<W>) {
    if let Some(window) = window {
        hide(&window);
        drop_later(window);
    }
}

/// Hides `window` and forgets its focus: a window dropped while it had the focus sends no
/// focus-lost event.
pub fn hide<W: ComponentHandle>(window: &W) {
    let _ = window.hide();
    crate::native_window::forget_focus(window.window());
}

/// Drops `held` (a window, or a window with its binding) on the next turn of the event loop.
pub fn drop_later<T: 'static>(held: T) {
    slint::Timer::single_shot(Duration::ZERO, move || drop(held));
}
