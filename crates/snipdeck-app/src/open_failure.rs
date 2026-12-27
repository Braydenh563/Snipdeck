//! The library could not be opened at the start (audit A1-2): which cause it comes down to, the
//! actions that can help with that cause, and the window that says so and asks.
//!
//! The store tells a damaged library apart and the start sets that one aside on its own
//! ([`crate::paths::open_library_folder`]). Everything else lands here. The sentence for each
//! cause is `ToastTexts.open-failed` in the UI crate ([`crate::wording::open_failure_text`]), so
//! it is translated; the store's own English is only the small "Details" line.

use std::{
    cell::{Cell, RefCell},
    panic::AssertUnwindSafe,
    path::Path,
    rc::Rc,
};

use slint::ComponentHandle;
use snipdeck_platform::system_look::SystemLook;
use snipdeck_store::{Error, Trouble};
use snipdeck_ui::StartupFailureWindow;

use crate::settings::Theme;

/// What stopped the library from opening, as far as a person can act on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OpenCause {
    /// Another Snipdeck holds the folder, or another program holds the file.
    InUse,
    /// The library was saved by a newer Snipdeck.
    NewerVersion,
    /// Updating the library to this version's format failed; it was left as it was.
    MigrationFailed,
    /// The disk (or the quota on it) has no room left.
    DiskFull,
    /// The folder or the file may not be written.
    NotAllowed,
    /// A rebuild from backup was interrupted and could not be undone on its own.
    RebuildInterrupted,
    /// A read or write failed and the system says nothing more specific.
    Other,
}

/// What the start-up failure window offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenAction {
    /// Open the same library again, once the other program has let it go.
    TryAgain,
    /// Set the library aside, start on a new one and point at Settings > Restore.
    Restore,
    /// Show the data folder in the file manager.
    OpenFolder,
    /// Leave everything as it is and exit.
    Quit,
}

/// What the person chose in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// "Try again".
    TryAgain,
    /// "Start a new library", confirmed.
    Restore,
    /// Quit (the button, Esc, or the window closed).
    Quit,
}

impl OpenCause {
    /// Every cause.
    pub const ALL: [Self; 7] = [
        Self::InUse,
        Self::NewerVersion,
        Self::MigrationFailed,
        Self::DiskFull,
        Self::NotAllowed,
        Self::RebuildInterrupted,
        Self::Other,
    ];

    /// The cause behind the store's error. What the system reports (a full disk, a file in use,
    /// no permission) wins over where it happened: a migration that ran out of disk is a full
    /// disk, and freeing space is what helps.
    #[must_use]
    pub fn of(error: &Error) -> Self {
        match error {
            Error::Locked { .. } => return Self::InUse,
            Error::SchemaTooNew { .. } => return Self::NewerVersion,
            Error::RebuildInterrupted { .. } => return Self::RebuildInterrupted,
            _ => {}
        }
        match error.trouble() {
            Trouble::DiskFull => Self::DiskFull,
            Trouble::InUse => Self::InUse,
            Trouble::NotAllowed => Self::NotAllowed,
            Trouble::Other if matches!(error, Error::Migration { .. }) => Self::MigrationFailed,
            Trouble::Other => Self::Other,
        }
    }

    /// [`Self::of`], with a look at the library's files when SQLite only says that it cannot open
    /// one. On Windows that is also what a file held by another program gives, and the system's
    /// own error says which; anything else is not blamed on another program.
    #[must_use]
    pub fn at(error: &Error, folder: &Path) -> Self {
        if !error.is_cannot_open() {
            return Self::of(error);
        }
        Self::of_files(|name| {
            let path = folder.join(name);
            // A folder in a file's place cannot be opened either, and Windows calls that denied.
            if path.is_dir() {
                return Ok(());
            }
            std::fs::File::open(path).map(drop)
        })
    }

    /// What opening each of the library's files says about why SQLite could not.
    fn of_files(open: impl Fn(&str) -> std::io::Result<()>) -> Self {
        ["snipdeck.db", "snipdeck.db-wal", "snipdeck.db-shm"]
            .into_iter()
            .find_map(|name| match Trouble::of_io(&open(name).err()?) {
                Trouble::InUse => Some(Self::InUse),
                Trouble::NotAllowed => Some(Self::NotAllowed),
                _ => None,
            })
            .unwrap_or(Self::Other)
    }

    /// The number `ToastTexts.open-failed` knows this cause by.
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::Other => 0,
            Self::InUse => 1,
            Self::NewerVersion => 2,
            Self::MigrationFailed => 3,
            Self::DiskFull => 4,
            Self::NotAllowed => 5,
            Self::RebuildInterrupted => 6,
        }
    }

    /// What the window offers for this cause, in the order of its buttons. A restore is offered
    /// only where the library itself is the obstacle: it cannot free a disk, release a file
    /// another program holds, grant a permission, read a newer format or finish a rebuild.
    #[must_use]
    pub const fn actions(self) -> &'static [OpenAction] {
        match self {
            Self::MigrationFailed | Self::Other => &[
                OpenAction::Restore,
                OpenAction::OpenFolder,
                OpenAction::Quit,
            ],
            Self::InUse => &[
                OpenAction::TryAgain,
                OpenAction::OpenFolder,
                OpenAction::Quit,
            ],
            Self::NewerVersion | Self::DiskFull | Self::NotAllowed | Self::RebuildInterrupted => {
                &[OpenAction::OpenFolder, OpenAction::Quit]
            }
        }
    }
}

/// Puts the failure into the window: the sentence for its cause, the data folder, the store's
/// report as the details, and whether a restore is offered (and has a backup to bring back).
pub fn fill(window: &StartupFailureWindow, error: &Error, folder: &Path, has_backup: bool) {
    let cause = OpenCause::at(error, folder);
    window.set_message(crate::wording::open_failure_text(window, cause).into());
    window.set_folder(folder.display().to_string().into());
    window.set_details(error.to_string().into());
    window.set_can_restore(cause.actions().contains(&OpenAction::Restore));
    window.set_can_retry(cause.actions().contains(&OpenAction::TryAgain));
    window.set_has_backup(has_backup);
    window.set_open_folder_failed(false);
    window.set_aside_failed(false);
    window.set_confirming(false);
}

/// Wires the window's buttons: "Open data folder" calls `open_folder` with `folder` and stays (a
/// failure is said in the window); a confirmed restore and Quit go to `chosen`.
pub fn wire(
    window: &StartupFailureWindow,
    folder: &Path,
    open_folder: impl Fn(&Path) -> Result<(), String> + 'static,
    chosen: impl Fn(Choice) + 'static,
) {
    let chosen = Rc::new(chosen);
    {
        let (weak, folder) = (window.as_weak(), folder.to_owned());
        window.on_open_folder_requested(move || {
            let failed = open_folder(&folder)
                .inspect_err(|e| crate::warn!("cannot open {}: {e}", folder.display()))
                .is_err();
            if let Some(window) = weak.upgrade() {
                snipdeck_ui::layout::show_open_folder_failed(&window, failed);
            }
        });
    }
    {
        let chosen = Rc::clone(&chosen);
        window.on_restore_confirmed(move || chosen(Choice::Restore));
    }
    {
        let chosen = Rc::clone(&chosen);
        window.on_retry_requested(move || chosen(Choice::TryAgain));
    }
    window.on_quit_requested(move || chosen(Choice::Quit));
}

/// How a start that could not open the library ended.
#[derive(Debug)]
pub struct GaveUp {
    /// The folder and the last error.
    pub message: String,
    /// Whether the person saw it in the window; if not, the caller still has to say it.
    pub shown: bool,
}

/// The library could not be opened: `ask` says why and returns the answer (`None` when there is
/// no window; its flag is set once setting aside has failed). A confirmed "Start a new library"
/// calls `open_aside`, which sets the library aside (nothing is deleted) and opens a new one. If
/// that fails too (nothing moved, or it was undone), `ask` comes back with the new cause.
///
/// # Errors
///
/// [`GaveUp`] when the person quits or there is no window.
pub fn reopen_or_quit<T>(
    folder: &Path,
    mut error: Error,
    mut ask: impl FnMut(&Error, bool) -> Option<Choice>,
    mut open_aside: impl FnMut() -> Result<T, Error>,
    mut open_again: impl FnMut() -> Result<T, Error>,
) -> Result<T, GaveUp> {
    let mut aside_failed = false;
    loop {
        let message = format!("{}: {error}", folder.display());
        let choice = ask(&error, aside_failed);
        let (opened, aside) = match choice {
            Some(Choice::Restore) => (open_aside(), true),
            Some(Choice::TryAgain) => (open_again(), false),
            Some(Choice::Quit) | None => {
                return Err(GaveUp {
                    message,
                    shown: choice.is_some(),
                });
            }
        };
        match opened {
            Ok(opened) => return Ok(opened),
            Err(e) => {
                crate::warn!("{message}; opening it again failed: {e}");
                error = e;
                aside_failed = aside;
            }
        }
    }
}

/// Runs an open so that a panic (which the crash report already holds) comes back as an error:
/// the start then ends in the failure window, not in a process that just vanishes.
///
/// # Errors
///
/// What `open` returns, or an [`Error::Io`] when it panicked.
pub fn catching<T>(open: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    std::panic::catch_unwind(AssertUnwindSafe(open)).unwrap_or_else(|_| {
        Err(std::io::Error::other("opening the library stopped unexpectedly").into())
    })
}

thread_local! {
    /// The failure window while it is waiting for an answer.
    static ASKING: RefCell<Option<slint::Weak<StartupFailureWindow>>> = const { RefCell::new(None) };
}

/// Makes `window` the one [`quit_if_asking`] answers.
pub fn watch(window: &StartupFailureWindow) {
    ASKING.set(Some(window.as_weak()));
}

/// A Quit from outside (the tray, `--quit`) while the failure window is up answers it with Quit.
/// `false` when no such window is up.
pub fn quit_if_asking() -> bool {
    let window = ASKING.with_borrow(|w| w.as_ref().and_then(slint::Weak::upgrade));
    let Some(window) = window else { return false };
    window.invoke_quit_requested();
    true
}

/// Shows the window for `error` and waits for the answer. No other window exists yet, so this
/// runs the event loop until the person chooses; closing the window is Quit. `None` when no
/// window can be made or shown (the caller then falls back to a message box). `aside_failed` is
/// set when this is the window again after a "Start a new library" that did not work: it says so
/// above the cause.
///
/// Unverified on Windows: the event loop is run here and again for the app after a restore.
#[must_use]
pub fn ask(
    error: &Error,
    folder: &Path,
    has_backup: bool,
    theme: Theme,
    look: &SystemLook,
    language: &str,
    aside_failed: bool,
) -> Option<Choice> {
    let window = StartupFailureWindow::new().ok()?;
    // The interface language, now that a component has registered the catalogues.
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
    fill(&window, error, folder, has_backup);
    window.set_aside_failed(aside_failed);
    let choice = Rc::new(Cell::new(Choice::Quit));
    wire(
        &window,
        folder,
        |folder| crate::help_binding::launch(folder.as_os_str()),
        {
            let choice = Rc::clone(&choice);
            move |chosen| {
                choice.set(chosen);
                let _ = slint::quit_event_loop();
            }
        },
    );
    window.window().on_close_requested(|| {
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
    crate::native_window::size_before_show(
        window.window(),
        snipdeck_ui::layout::startup_failure_size(&window),
    );
    window.show().ok()?;
    window.set_focus_request(1);
    watch(&window);
    let ran = slint::run_event_loop_until_quit();
    ASKING.set(None);
    let _ = window.hide();
    ran.ok()?;
    Some(choice.get())
}

#[cfg(test)]
mod tests {
    use std::io::{Error, ErrorKind};

    use super::OpenCause;

    #[test]
    fn a_held_or_forbidden_file_is_named_and_anything_else_is_not() {
        let of = |refused: &str, kind: ErrorKind| {
            OpenCause::of_files(|name| {
                if name == refused {
                    Err(Error::from(kind))
                } else {
                    Ok(())
                }
            })
        };
        for file in ["snipdeck.db", "snipdeck.db-wal", "snipdeck.db-shm"] {
            assert_eq!(of(file, ErrorKind::ResourceBusy), OpenCause::InUse);
            assert_eq!(of(file, ErrorKind::PermissionDenied), OpenCause::NotAllowed);
            assert_eq!(of(file, ErrorKind::NotFound), OpenCause::Other);
        }
        assert_eq!(OpenCause::of_files(|_| Ok(())), OpenCause::Other);
    }
}
