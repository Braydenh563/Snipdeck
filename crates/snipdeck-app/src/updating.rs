//! "Updating your library…" (owner, 2026-12-21): the schema-11 update rebuilds the search index
//! inside the open, which takes a moment on a large library. The open runs on a worker thread
//! while the UI thread keeps a small window up, so a start never looks like nothing happened.
//!
//! Nothing here can stop a start: when no window or thread can be made, the work just runs.

use std::{cell::Cell, sync::Mutex};

use slint::ComponentHandle;
use snipdeck_platform::system_look::SystemLook;
use snipdeck_ui::UpdatingWindow;

use crate::{main_binding::RegularWindow, settings::Theme};

thread_local! {
    /// The window's event loop is running and waits for the work to end.
    static WAITING: Cell<bool> = const { Cell::new(false) };
}

/// Runs `work` on a worker thread while `pump` runs on this one. `wake` is called on the worker
/// when the work ends, also by a panic, so `pump` can return. The work is never abandoned: this
/// waits for it however `pump` ended.
///
/// # Panics
///
/// When `work` panics: the panic is passed on.
pub fn run_beside<T: Send>(
    work: impl FnOnce() -> T + Send,
    pump: impl FnOnce(),
    wake: impl Fn() + Send,
) -> T {
    struct Wake<F: Fn()>(F);
    impl<F: Fn()> Drop for Wake<F> {
        fn drop(&mut self) {
            (self.0)();
        }
    }
    let slot = Mutex::new(Some(work));
    let take = || {
        slot.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    };
    let done = std::thread::scope(|scope| {
        let worker = std::thread::Builder::new()
            .name("snipdeck-update".to_owned())
            .spawn_scoped(scope, move || {
                let _wake = Wake(wake);
                take().map(|work| work())
            });
        match worker {
            Ok(worker) => {
                pump();
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            }
            Err(e) => {
                crate::warn!("no thread for the update, running it here: {e}");
                None
            }
        }
    });
    #[expect(
        clippy::expect_used,
        reason = "the work is taken only by the thread that runs it"
    )]
    done.unwrap_or_else(|| take().expect("work that never ran")())
}

/// Makes the window, dressed for the theme and language.
fn window(theme: Theme, look: &SystemLook, language: &str) -> Option<UpdatingWindow> {
    // An ordinary window (taskbar, activated): the person may look for it while they wait.
    let window = RegularWindow::create(UpdatingWindow::new).ok()?;
    if let Err(e) = crate::language::apply(language) {
        crate::warn!("{e}");
    }
    window.set_dark(match theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => look.dark,
    });
    crate::main_binding::set_look(
        &window,
        look.high_contrast.as_ref(),
        None,
        look.reduce_motion,
    );
    // It goes away by itself; closing it would only hide that the update still runs.
    window
        .window()
        .on_close_requested(|| slint::CloseRequestResponse::KeepWindowShown);
    crate::native_window::size_before_show(
        window.window(),
        snipdeck_ui::layout::updating_size(&window),
    );
    Some(window)
}

/// Runs `work` with the window up, and closes the window when it ends.
///
/// Unverified on Windows: the event loop is run here and again for the app.
pub fn show_while<T: Send>(
    theme: Theme,
    look: &SystemLook,
    language: &str,
    work: impl FnOnce() -> T + Send,
) -> T {
    let Some(window) = window(theme, look, language).filter(|w| w.show().is_ok()) else {
        return work();
    };
    let done = run_beside(
        work,
        || {
            WAITING.set(true);
            if let Err(e) = slint::run_event_loop_until_quit() {
                crate::warn!("the update window's event loop: {e}");
            }
            WAITING.set(false);
        },
        || {
            // Quits only the loop above: were it already gone, a plain quit would be left
            // queued and end the app's own loop.
            let _ = slint::invoke_from_event_loop(|| {
                if WAITING.replace(false) {
                    let _ = slint::quit_event_loop();
                }
            });
        },
    );
    let _ = window.hide();
    done
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn the_work_runs_on_another_thread_while_the_pump_waits_for_it() {
        let (woke, wait) = mpsc::channel();
        let here = std::thread::current().id();
        let done = run_beside(
            move || std::thread::current().id(),
            || wait.recv().expect("woken"),
            move || woke.send(()).expect("sent"),
        );
        assert_ne!(done, here);
    }

    #[test]
    fn a_panic_in_the_work_still_wakes_the_pump_and_is_passed_on() {
        let (woke, wait) = mpsc::channel();
        let caught = std::panic::catch_unwind(|| {
            run_beside(
                || panic!("broken update"),
                || wait.recv().expect("woken"),
                move || woke.send(()).expect("sent"),
            )
        });
        let panic = caught.err().expect("passed on");
        assert_eq!(panic.downcast_ref::<&str>(), Some(&"broken update"));
    }

    #[test]
    fn the_result_is_waited_for_when_the_pump_gives_up_early() {
        let done = run_beside(
            || {
                std::thread::sleep(std::time::Duration::from_millis(20));
                7
            },
            || {},
            || {},
        );
        assert_eq!(done, 7);
    }
}
