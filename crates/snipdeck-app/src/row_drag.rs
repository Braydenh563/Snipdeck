//! The parts of dragging a row that only the host can do: Slint finds the place under the pointer
//! when the pointer moves, and has no call that ends a drag.

use std::time::Duration;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use snipdeck_ui as ui;

/// Runs `then` with the window once the callback that asked for it is over.
fn after<W: ComponentHandle + 'static>(w: &slint::Weak<W>, then: impl FnOnce(&W) + 'static) {
    let w = w.clone();
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(w) = w.upgrade() {
            then(&w);
        }
    });
}

/// Ends the drag as if the pointer had left the window: nothing takes it, so nothing moves.
fn cancel(window: &slint::Window) {
    window.dispatch_event(WindowEvent::PointerExited);
}

fn moved(window: &slint::Window, x: f32, y: f32) {
    window.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

/// Wires the Main window's drags.
pub fn wire_main(w: &ui::MainWindow) {
    let weak = w.as_weak();
    w.on_drag_scrolled(move |x, y| {
        after(&weak, move |w| {
            // A drag that is over by now does not come back.
            if w.get_drag_live() {
                w.invoke_drag_away();
                moved(w.window(), x, y);
            }
        });
    });
    let weak = w.as_weak();
    w.on_drag_cancelled(move || after(&weak, |w| cancel(w.window())));
}

/// Wires the Panel's drags.
pub fn wire_panel(w: &ui::PanelWindow) {
    let weak = w.as_weak();
    w.on_drag_scrolled(move |x, y| {
        after(&weak, move |w| {
            if w.get_drag_live() {
                w.invoke_drag_away();
                moved(w.window(), x, y);
            }
        });
    });
    let weak = w.as_weak();
    w.on_drag_cancelled(move || after(&weak, |w| cancel(w.window())));
    let weak = w.as_weak();
    w.on_drag_through(move |from_x, from_y, x, y| {
        after(&weak, move |w| {
            let window = w.window();
            // The toast lets go of the pointer, then the press goes to the row under it.
            cancel(window);
            moved(window, from_x, from_y);
            window.dispatch_event(WindowEvent::PointerPressed {
                position: LogicalPosition::new(from_x, from_y),
                button: PointerEventButton::Left,
            });
            // The first move starts the drag, the second one is part of it.
            moved(window, x, y);
            moved(window, x, y);
            if !w.get_drag_live() {
                // No row to drag there: letting go must not click what is under the toast.
                cancel(window);
                w.set_drag_under(false);
            }
        });
    });
}
