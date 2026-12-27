//! Binds the unlock window (the master password prompt, SPEC 5.7) to the [`Controller`].
//!
//! The controller decides when the prompt is wanted ([`Controller::request_unlock`], which
//! queues [`Effect::OpenUnlock`](crate::controller::Effect::OpenUnlock)); the host opens the
//! window through [`UnlockUi::open`]. The window reports the typed password once, through
//! `submitted`: it goes straight to [`Controller::begin_unlock_with_password`] and the field is
//! emptied whatever the answer, so the password is not kept in the window between tries. The key
//! derivation then runs where [`crate::master_job::offload`] says, and the window shows it is
//! waiting until [`Controller::finish_master`] has the outcome.

use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};

use slint::ComponentHandle;
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_store::Store;
use snipdeck_ui as ui;

use crate::{
    binding::{redraw_all, register_redraw},
    controller::{Controller, MasterProblem, QuitQuestion},
    hello_job::{HelloFailure, HelloJob},
    host::ClipboardText,
    main_binding::{create_window, set_look},
    native_window::fit_when_settled,
};

/// The Slint word for `problem`.
#[must_use]
pub fn slint_problem(problem: &MasterProblem) -> ui::MasterProblem {
    match problem {
        MasterProblem::CurrentEmpty => ui::MasterProblem::CurrentEmpty,
        MasterProblem::WrongPassword => ui::MasterProblem::WrongPassword,
        MasterProblem::TooShort => ui::MasterProblem::TooShort,
        MasterProblem::Mismatch => ui::MasterProblem::Mismatch,
        MasterProblem::Unavailable => ui::MasterProblem::Unavailable,
        MasterProblem::KeyRejected => ui::MasterProblem::KeyRejected,
        MasterProblem::Failed => ui::MasterProblem::Failed,
        MasterProblem::ReSealFailed => ui::MasterProblem::ReSealFailed,
        MasterProblem::Unreadable(_) => ui::MasterProblem::Unreadable,
        MasterProblem::DiskFull => ui::MasterProblem::DiskFull,
        MasterProblem::Wait => ui::MasterProblem::Wait,
        MasterProblem::HelloFailed => ui::MasterProblem::HelloFailed,
        MasterProblem::HelloCancelled => ui::MasterProblem::HelloCancelled,
        MasterProblem::HelloChanged => ui::MasterProblem::HelloChanged,
        MasterProblem::HelloTurnedOff => ui::MasterProblem::HelloTurnedOff,
    }
}

/// Asks Hello, on its worker, whether it can be used now, and redraws when it answers. Called at
/// start-up and when Settings or the unlock window opens, so a PIN added or removed after launch
/// shows. UI thread only.
pub fn refresh_hello<C, K, T>(controller: &Rc<RefCell<Controller<Store, C, K, T>>>)
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let (job, first) = {
        let mut ctl = controller.borrow_mut();
        let first = !ctl.hello_availability_known();
        (ctl.begin_hello_refresh(), first)
    };
    let Some(job) = job else {
        return;
    };
    let again = Rc::clone(controller);
    run_step(controller, Some(job), move |answered| {
        // A quick password unlock may have come before Hello's first answer, so nothing was
        // sealed then: seal the open key now. Only that first answer does: opening Settings or the
        // unlock window later must not put a Hello prompt on screen.
        if first && answered.is_some() {
            seal_open_key(&again);
        }
    });
}

/// Runs a Hello step where Hello jobs run and applies its outcome. `then` gets the result, or
/// `None` when the outcome was of a step given up on (the library was locked, a newer step began):
/// that is dropped with its key and must not turn anything off. UI thread only.
fn run_step<C, K, T>(
    controller: &Rc<RefCell<Controller<Store, C, K, T>>>,
    job: Option<HelloJob>,
    then: impl FnOnce(Option<Result<(), HelloFailure>>) + 'static,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let Some(job) = job else {
        return;
    };
    let controller = Rc::clone(controller);
    crate::hello_job::run_job(
        job,
        Box::new(move |done| {
            if controller.borrow().hello_stale(&done) {
                drop(done);
                redraw_all();
                then(None);
                return;
            }
            let result = controller.borrow_mut().finish_hello(done);
            redraw_all();
            then(Some(result));
        }),
    );
}

/// Seals the open key under Hello if Hello is on and no copy exists. Whatever comes back (cancelled,
/// failed, removed) changes nothing: the option stays, there is no copy, the password unlocks, and
/// the next password unlock tries again. A prompt the user cancels never turns Hello off.
pub(crate) fn seal_open_key<C, K, T>(controller: &Rc<RefCell<Controller<Store, C, K, T>>>)
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let job = controller.borrow_mut().begin_hello_seal();
    run_step(controller, job, |_| {});
}

struct UnlockCore<C: Clipboard, K, T> {
    controller: Rc<RefCell<Controller<Store, C, K, T>>>,
    window: slint::Weak<ui::UnlockWindow>,
    /// Closes the window if the controller no longer wants the prompt (registered with
    /// `binding::register_redraw`).
    redraw: Rc<dyn Fn()>,
}

/// A bound unlock window. Dropping it does not unbind the window; its callbacks keep the binding
/// alive.
pub struct UnlockBinding<C: Clipboard, K, T> {
    core: Rc<UnlockCore<C, K, T>>,
}

impl<C: Clipboard, K, T> std::fmt::Debug for UnlockBinding<C, K, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnlockBinding").finish_non_exhaustive()
    }
}

impl<C, K, T> UnlockBinding<C, K, T>
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// Closes the window if the controller no longer wants the prompt (the library was opened
    /// another way, or the password removed). Every window's redraw does this too.
    pub fn redraw(&self) {
        self.core.close_if_not_wanted();
    }

    /// Gets the window ready to be shown: an empty field and no error, the look of the app, and
    /// the keyboard on the password field.
    pub fn prepare(&self) {
        let Some(window) = self.core.window.upgrade() else {
            return;
        };
        let controller = self.core.controller.borrow();
        let look = controller.settings_look();
        window.set_dark(look.dark);
        crate::text_scale::apply(&window.global::<ui::SystemLook<'_>>());
        set_look(
            &window,
            look.high_contrast.as_ref(),
            controller.accent().as_ref(),
            look.reduce_motion,
        );
        drop(controller);
        window.set_password(slint::SharedString::new());
        // Said once: the note is taken, so the next time the window opens it is not repeated.
        window.set_problem(
            if self
                .core
                .controller
                .borrow_mut()
                .take_hello_turned_off_note()
            {
                ui::MasterProblem::HelloTurnedOff
            } else {
                ui::MasterProblem::None
            },
        );
        window.set_hello_available(self.core.controller.borrow().hello_button_shown());
        window.set_for_backup(self.core.controller.borrow().unlock_is_for_backup());
        window.set_quit_question(quit_question(self.core.controller.borrow().quit_question()));
        window.set_focus_request(window.get_focus_request() + 1);
    }
}

impl<C, K, T> Controller<Store, C, K, T>
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// Wires the unlock window to `this`.
    pub fn bind_unlock(
        this: &Rc<RefCell<Self>>,
        window: &ui::UnlockWindow,
    ) -> UnlockBinding<C, K, T> {
        let core = Rc::new_cyclic(|weak: &Weak<UnlockCore<C, K, T>>| {
            let weak = weak.clone();
            UnlockCore {
                controller: Rc::clone(this),
                window: window.as_weak(),
                redraw: Rc::new(move || {
                    if let Some(core) = weak.upgrade() {
                        core.close_if_not_wanted();
                    }
                }),
            }
        });
        register_redraw(&core.redraw);
        {
            let core = Rc::clone(&core);
            window.on_submitted(move |password| core.submitted(&password));
        }
        {
            let core = Rc::clone(&core);
            window.on_hello_requested(move || core.hello_requested());
        }
        {
            let core = Rc::clone(&core);
            window.on_cancelled(move || core.cancelled());
        }
        {
            let core = Rc::clone(&core);
            window.on_quit_anyway(move || {
                core.controller.borrow_mut().quit_anyway();
                redraw_all();
            });
        }
        {
            // The title bar's close button is a cancel, so the controller knows the prompt is gone.
            let core = Rc::clone(&core);
            let weak = window.as_weak();
            window.window().on_close_requested(move || {
                core.controller.borrow_mut().cancel_unlock();
                if let Some(window) = weak.upgrade() {
                    crate::closed_window::hide(&window);
                }
                redraw_all();
                slint::CloseRequestResponse::KeepWindowShown
            });
        }
        UnlockBinding { core }
    }
}

impl<C, K, T> UnlockCore<C, K, T>
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    fn submitted(self: &Rc<Self>, password: &str) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        // Cleared first and whatever the answer: the window never holds a password between tries.
        window.set_password(slint::SharedString::new());
        // Cleared before the answer is set, so a repeated error is announced again.
        window.set_problem(ui::MasterProblem::None);
        let begun = self
            .controller
            .borrow_mut()
            .begin_unlock_with_password(password);
        match begun {
            Ok(Some(job)) => {
                // The key derivation takes a moment on purpose: the window waits, on another
                // thread in the app, and `finished` carries on from here.
                window.set_busy(true);
                let core = Rc::clone(self);
                crate::master_job::offload().run(job, Box::new(move |done| core.finished(done)));
            }
            Ok(None) => Self::opened(&window),
            Err(problem) => Self::refused(&window, &problem),
        }
    }

    /// The outcome of the key derivation `submitted` started.
    fn finished(self: &Rc<Self>, done: crate::master_job::MasterDone) {
        let (current, idle) = {
            let ctl = self.controller.borrow();
            (ctl.master_current(&done), ctl.master_busy().is_none())
        };
        if !current {
            // The window was closed or the library locked again while the password was being
            // checked: the answer is dropped (with its key) and the window only stops waiting.
            drop(done);
            if let Some(window) = self.window.upgrade()
                && idle
            {
                window.set_busy(false);
            }
            return;
        }
        let was_locked = !self.controller.borrow().store().is_unlocked();
        let result = self.controller.borrow_mut().finish_master(done);
        let Some(window) = self.window.upgrade() else {
            redraw_all();
            return;
        };
        window.set_busy(false);
        match result {
            Ok(()) => {
                Self::opened(&window);
                // The password just unlocked: Hello is asked once to seal the copy. The password of
                // a backup unlocks nothing here, and is no proof of this library's.
                if was_locked {
                    self.seal_after_unlock();
                }
            }
            Err(problem) => Self::refused(&window, &problem),
        }
    }

    fn seal_after_unlock(&self) {
        // A paste the unlock finished ends first: the Hello prompt takes the foreground.
        self.controller.borrow_mut().drain_paste();
        seal_open_key(&self.controller);
    }

    /// The Hello button: Hello opens the sealed copy. Any failure leaves the password prompt as it
    /// was, with a hint.
    fn hello_requested(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        window.set_problem(ui::MasterProblem::None);
        let job = self.controller.borrow_mut().begin_hello_unlock();
        if job.is_none() {
            window.set_hello_available(false);
            Self::refused(&window, &MasterProblem::HelloFailed);
            return;
        }
        window.set_busy(true);
        let weak = self.window.clone();
        let weak_controller = Rc::clone(&self.controller);
        run_step(&self.controller, job, move |result| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            window.set_busy(false);
            match result {
                Some(Ok(())) => {
                    crate::closed_window::hide(&window);
                }
                // A step given up on (the library was locked meanwhile): the prompt stays as
                // it is, and the field has the focus.
                None => window.set_focus_request(window.get_focus_request() + 1),
                // The copy is gone: the password is the way in.
                Some(Err(failure)) => {
                    // A cancel keeps the copy, so the button stays for another try.
                    window.set_hello_available(weak_controller.borrow().hello_unlock_available());
                    // A Hello that changed says so once; the password sets it up again.
                    let changed = failure == HelloFailure::Mismatch
                        && weak_controller.borrow_mut().take_hello_changed_note();
                    let problem = match failure {
                        _ if changed => MasterProblem::HelloChanged,
                        HelloFailure::Cancelled => MasterProblem::HelloCancelled,
                        _ => MasterProblem::HelloFailed,
                    };
                    Self::refused(&window, &problem);
                }
            }
        });
    }

    fn opened(window: &ui::UnlockWindow) {
        crate::closed_window::hide(window);
        redraw_all();
    }

    fn refused(window: &ui::UnlockWindow, problem: &MasterProblem) {
        window.set_problem(slint_problem(problem));
        window.set_focus_request(window.get_focus_request() + 1);
    }

    fn cancelled(self: &Rc<Self>) {
        self.controller.borrow_mut().cancel_unlock();
        if let Some(window) = self.window.upgrade() {
            window.set_password(slint::SharedString::new());
            crate::closed_window::hide(&window);
        }
        // Leaving the prompt for a backup says so, in the window the restore was started from.
        redraw_all();
    }

    fn close_if_not_wanted(&self) {
        if let Some(window) = self.window.upgrade()
            && window.window().is_visible()
            && !self.controller.borrow().unlock_prompt_open()
        {
            window.set_password(slint::SharedString::new());
            crate::closed_window::hide(&window);
        } else if let Some(window) = self.window.upgrade() {
            // Every redraw: a button for a copy that is gone (expired, Hello turned off) is never left.
            window.set_hello_available(self.controller.borrow().hello_button_shown());
            // The library may lock while the window asks about quitting.
            window.set_quit_question(quit_question(self.controller.borrow().quit_question()));
        }
    }
}

/// The window's number for what it asks about quitting.
const fn quit_question(question: QuitQuestion) -> i32 {
    match question {
        QuitQuestion::None => 0,
        QuitQuestion::Locked => 1,
        QuitQuestion::Waiting => 2,
    }
}

thread_local! {
    /// Opens the unlock window; set by [`UnlockUi::new`].
    static OPENER: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Opens the unlock window (creating it the first time), if the host made one with
/// [`UnlockUi::new`]. UI thread only.
pub fn request_open() {
    let opener = OPENER.with(|o| o.borrow().clone());
    if let Some(opener) = opener {
        opener();
    }
}

/// Creates the unlock window the first time it is asked for, binds it, and shows and raises it
/// every time. Not generic: the host keeps one of these.
pub struct UnlockUi {
    open: Box<dyn Fn() -> Result<(), slint::PlatformError>>,
    window: Box<dyn Fn() -> Option<ui::UnlockWindow>>,
}

impl std::fmt::Debug for UnlockUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnlockUi").finish_non_exhaustive()
    }
}

impl UnlockUi {
    /// An unlock window for `controller`, not created yet.
    pub fn new<C, K, T>(controller: &Rc<RefCell<Controller<Store, C, K, T>>>) -> Self
    where
        C: Clipboard + ClipboardText + 'static,
        K: Keyboard + 'static,
        T: Timing + 'static,
    {
        type Slot<C, K, T> = Rc<RefCell<Option<(ui::UnlockWindow, UnlockBinding<C, K, T>)>>>;
        let slot: Slot<C, K, T> = Rc::default();
        let controller = Rc::clone(controller);
        let slot_handle = Rc::clone(&slot);
        let window_slot = Rc::clone(&slot);
        let open: Rc<dyn Fn() -> Result<(), slint::PlatformError>> = Rc::new(move || {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                let window = create_window(ui::UnlockWindow::new)?;
                crate::text_scale::apply(&window.global::<ui::SystemLook<'_>>());
                crate::native_window::size_before_show(
                    window.window(),
                    (window.get_wanted_width(), window.get_wanted_height()),
                );
                let binding = Controller::bind_unlock(&controller, &window);
                // A hidden window keeps its accessibility tree (M16): a closed prompt is let go
                // of (with the password it held), and the next open makes it again.
                crate::closed_window::release_on_hide(&window, Rc::downgrade(&slot_handle));
                *slot = Some((window, binding));
            }
            let Some((window, binding)) = slot.as_ref() else {
                return Ok(());
            };
            binding.prepare();
            refresh_hello(&controller);
            crate::native_window::place_over_owner(window.window());
            window.show()?;
            fit_when_settled(window);
            crate::native_window::activate_regular(window);
            Ok(())
        });
        OPENER.with(|o| {
            let open = Rc::clone(&open);
            *o.borrow_mut() = Some(Rc::new(move || {
                if let Err(e) = open() {
                    crate::trace!("cannot open the unlock window: {e}");
                }
            }));
        });
        Self {
            open: Box::new(move || open()),
            window: Box::new(move || {
                window_slot
                    .borrow()
                    .as_ref()
                    .map(|(window, _)| window.clone_strong())
            }),
        }
    }

    /// Shows the window, creating it the first time.
    ///
    /// # Errors
    ///
    /// The window could not be created or shown.
    pub fn open(&self) -> Result<(), slint::PlatformError> {
        (self.open)()
    }

    /// The window, while it is made (from an open until it is closed).
    #[must_use]
    pub fn window(&self) -> Option<ui::UnlockWindow> {
        (self.window)()
    }
}
