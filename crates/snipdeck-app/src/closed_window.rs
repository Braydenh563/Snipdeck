//! Lets go of a closed dialog, so it leaves the accessibility tree (blind test 1, M16).
//!
//! Slint's `hide()` keeps the native window and with it its accessibility tree: a closed dialog
//! stays in a screen reader's list of windows (on Linux an AT-SPI `frame`, which can still say
//! `active`). The dialogs whose fields are filled again on every open (the Welcome tour, the
//! item, list and board editors, the Tag and Board managers, Settings, Help, Unlock, the template
//! fill form) are let go of on close and made again on the next open, and so is a Main window that
//! was made only to host an editor for the Panel and never shown (blind test 2, M16). The always-on
//! and hotkey windows (Panel, Main once the user has opened it, Quick box, Picker, toasts) stay
//! hidden instead: see `.claude/remaining/a11y.md`.
//!
//! A window kept in a slot with its binding is registered with [`release_on_hide`]: every
//! [`hide`] of it then empties the slot on the next turn, unless it was shown again by then.
//!
//! A close is often asked for from the window's own callback (Save, Esc, the title bar's X), and
//! a component must not be freed while its callback runs: the drop waits for the next turn of
//! the event loop.

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
    time::Duration,
};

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
    let key = key(window.window());
    if RELEASERS.with(|r| r.borrow().contains_key(&key)) {
        slint::Timer::single_shot(Duration::ZERO, move || {
            let release = RELEASERS.with(|r| r.borrow().get(&key).cloned());
            if let Some(release) = release {
                release();
            }
        });
    }
}

/// A slot that holds a window with its binding.
pub type Slot<W, B> = RefCell<Option<(W, B)>>;

thread_local! {
    /// What empties the slot of each registered window, by the window's address.
    static RELEASERS: RefCell<HashMap<usize, Rc<dyn Fn()>>> = RefCell::new(HashMap::new());
}

fn key(window: &slint::Window) -> usize {
    std::ptr::from_ref(window) as usize
}

/// Makes every [`hide`] of `window` let go of it: on the next turn of the event loop, if it is
/// still hidden and still the one in `slot`, the slot is emptied and the window and its binding
/// are dropped. Call it once, when the window is made; the next open makes a new one.
pub fn release_on_hide<W: ComponentHandle + 'static, B: 'static>(
    window: &W,
    slot: Weak<Slot<W, B>>,
) {
    let key = key(window.window());
    let release: Rc<dyn Fn()> = Rc::new(move || {
        let Some(slot) = slot.upgrade() else {
            RELEASERS.with(|r| r.borrow_mut().remove(&key));
            return;
        };
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return;
        };
        let ours = slot
            .as_ref()
            .is_some_and(|(w, _)| self::key(w.window()) == key && !w.window().is_visible());
        if ours {
            RELEASERS.with(|r| r.borrow_mut().remove(&key));
            let held = slot.take();
            drop(slot);
            drop(held);
        }
    });
    RELEASERS.with(|r| r.borrow_mut().insert(key, release));
}

/// Drops `held` (a window, or a window with its binding) on the next turn of the event loop.
pub fn drop_later<T: 'static>(held: T) {
    slint::Timer::single_shot(Duration::ZERO, move || drop(held));
}
