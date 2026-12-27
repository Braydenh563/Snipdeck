//! Audit A1-2: a library that cannot be opened at the start is explained in one plain,
//! translatable sentence per cause, with the actions that can help (open the data folder, restore
//! from a backup, quit). No raw store text is the message. One process for this file (the testing
//! platform is process-wide).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{
    cell::{Cell, RefCell},
    io::ErrorKind,
    path::{Path, PathBuf},
    rc::Rc,
};

use snipdeck_app::{
    open_failure::{self, Choice, OpenAction, OpenCause},
    wording::open_failure_text,
};
use snipdeck_store::{Error, Store};
use snipdeck_ui::StartupFailureWindow;

#[path = "support/mod.rs"]
mod support;
use support::on_ui_thread;

const WITH_RESTORE: &[OpenAction] = &[
    OpenAction::Restore,
    OpenAction::OpenFolder,
    OpenAction::Quit,
];
const WITHOUT_RESTORE: &[OpenAction] = &[OpenAction::OpenFolder, OpenAction::Quit];
const IN_USE: &[OpenAction] = &[
    OpenAction::TryAgain,
    OpenAction::OpenFolder,
    OpenAction::Quit,
];

fn sqlite(code: rusqlite::ErrorCode) -> rusqlite::Error {
    rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error {
            code,
            extended_code: 0,
        },
        None,
    )
}

fn migration(source: Option<rusqlite::Error>) -> Error {
    Error::Migration {
        version: 19,
        name: "boards",
        reason: "no such table: boards".into(),
        source,
    }
}

/// A real failed migration: the library looks like version 8 but already holds version 9's
/// changes.
fn folder_with_a_failing_migration() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    drop(Store::open(dir.path()).unwrap());
    let raw = rusqlite::Connection::open(dir.path().join("snipdeck.db")).unwrap();
    raw.pragma_update(None, "user_version", 8).unwrap();
    drop(raw);
    dir
}

/// Each fault, the cause it comes down to, words its sentence must hold, and its actions.
fn cases() -> Vec<(Error, OpenCause, &'static str, &'static [OpenAction])> {
    vec![
        (
            migration(None),
            OpenCause::MigrationFailed,
            "couldn’t update your library",
            WITH_RESTORE,
        ),
        (
            migration(Some(sqlite(rusqlite::ErrorCode::DiskFull))),
            OpenCause::DiskFull,
            "disk is full",
            WITHOUT_RESTORE,
        ),
        (
            Error::Io(ErrorKind::StorageFull.into()),
            OpenCause::DiskFull,
            "disk is full",
            WITHOUT_RESTORE,
        ),
        (
            Error::Sqlite(sqlite(rusqlite::ErrorCode::DiskFull)),
            OpenCause::DiskFull,
            "disk is full",
            WITHOUT_RESTORE,
        ),
        (
            Error::Locked {
                folder: PathBuf::from("data"),
            },
            OpenCause::InUse,
            "Another program is using",
            IN_USE,
        ),
        (
            Error::Sqlite(sqlite(rusqlite::ErrorCode::DatabaseBusy)),
            OpenCause::InUse,
            "Another program is using",
            IN_USE,
        ),
        (
            Error::Io(ErrorKind::PermissionDenied.into()),
            OpenCause::NotAllowed,
            "isn’t allowed to write",
            WITHOUT_RESTORE,
        ),
        (
            Error::SchemaTooNew {
                found: 99,
                supported: 20,
            },
            OpenCause::NewerVersion,
            "newer version of Snipdeck",
            WITHOUT_RESTORE,
        ),
        (
            Error::RebuildInterrupted {
                folder: PathBuf::from("data"),
                aside: PathBuf::from("data/snipdeck.damaged-1"),
            },
            OpenCause::RebuildInterrupted,
            "rebuild of your library was interrupted",
            WITHOUT_RESTORE,
        ),
        (
            Error::Io(std::io::Error::other("the device is not ready")),
            OpenCause::Other,
            "couldn’t read your library",
            WITH_RESTORE,
        ),
        (
            Error::Sqlite(sqlite(rusqlite::ErrorCode::SystemIoFailure)),
            OpenCause::Other,
            "couldn’t read your library",
            WITH_RESTORE,
        ),
    ]
}

#[test]
fn each_cause_has_its_own_plain_sentence_and_its_actions() {
    on_ui_thread(|| {
        let window = StartupFailureWindow::new().unwrap();
        let mut seen = std::collections::BTreeMap::new();
        for (error, cause, words, actions) in cases() {
            assert_eq!(OpenCause::of(&error), cause, "{error:?}");
            assert_eq!(cause.actions(), actions, "{cause:?}");
            let text = open_failure_text(&window, cause);
            assert!(text.contains(words), "{cause:?}: {text}");
            // A sentence for a person: none of the store's own words, paths or code names.
            assert!(!text.contains(&error.to_string()), "{cause:?}: {text}");
            assert!(!text.contains('`') && !text.contains("migration"), "{text}");
            seen.insert(cause.code(), text);
        }
        assert_eq!(seen.len(), OpenCause::ALL.len(), "every cause has a case");
        let distinct: std::collections::BTreeSet<_> = seen.values().collect();
        assert_eq!(
            distinct.len(),
            seen.len(),
            "one sentence per cause: {seen:#?}"
        );
    });
}

#[test]
fn a_real_failed_migration_and_a_held_folder_are_told_apart() {
    let dir = folder_with_a_failing_migration();
    let err = Store::open(dir.path()).err().unwrap();
    assert_eq!(OpenCause::of(&err), OpenCause::MigrationFailed, "{err:?}");
    let dir = tempfile::tempdir().unwrap();
    let _held = Store::open(dir.path()).unwrap();
    let err = Store::open(dir.path()).err().unwrap();
    assert_eq!(OpenCause::of(&err), OpenCause::InUse, "{err:?}");
}

#[test]
fn the_window_says_the_cause_and_offers_only_its_actions() {
    on_ui_thread(|| {
        let window = StartupFailureWindow::new().unwrap();
        let folder = Path::new("/data/Snipdeck");
        let error = migration(None);
        open_failure::fill(&window, &error, folder, true);
        assert_eq!(
            window.get_message().as_str(),
            open_failure_text(&window, OpenCause::MigrationFailed)
        );
        assert_eq!(window.get_folder().as_str(), "/data/Snipdeck");
        assert_eq!(window.get_details().as_str(), error.to_string());
        assert!(window.get_can_restore());
        assert!(window.get_has_backup());

        let error = Error::Locked {
            folder: folder.to_owned(),
        };
        open_failure::fill(&window, &error, folder, false);
        assert_eq!(
            window.get_message().as_str(),
            open_failure_text(&window, OpenCause::InUse)
        );
        assert!(!window.get_can_restore());
        assert!(!window.get_has_backup());
    });
}

#[test]
fn the_buttons_open_the_folder_restore_and_quit() {
    on_ui_thread(|| {
        let window = StartupFailureWindow::new().unwrap();
        let folder = Path::new("/data/Snipdeck");
        open_failure::fill(&window, &migration(None), folder, true);
        let opened = Rc::new(RefCell::new(Vec::new()));
        let fail = Rc::new(Cell::new(false));
        let chosen = Rc::new(RefCell::new(Vec::new()));
        open_failure::wire(
            &window,
            folder,
            {
                let (opened, fail) = (Rc::clone(&opened), Rc::clone(&fail));
                move |path: &Path| {
                    opened.borrow_mut().push(path.to_owned());
                    if fail.get() {
                        Err("no file manager".to_owned())
                    } else {
                        Ok(())
                    }
                }
            },
            {
                let chosen = Rc::clone(&chosen);
                move |choice| chosen.borrow_mut().push(choice)
            },
        );

        // Opening the folder keeps the window: it is a look, not an answer.
        window.invoke_open_folder_requested();
        assert_eq!(*opened.borrow(), [folder.to_owned()]);
        assert!(!window.get_open_folder_failed());
        assert!(chosen.borrow().is_empty());
        // A folder that will not open is said in the window (its path is on screen).
        fail.set(true);
        window.invoke_open_folder_requested();
        assert!(window.get_open_folder_failed());
        fail.set(false);
        window.invoke_open_folder_requested();
        assert!(!window.get_open_folder_failed());

        window.invoke_restore_confirmed();
        window.invoke_quit_requested();
        assert_eq!(*chosen.borrow(), [Choice::Restore, Choice::Quit]);
    });
}

#[test]
fn restore_sets_the_library_aside_and_points_at_the_backups() {
    let dir = folder_with_a_failing_migration();
    let before = std::fs::read(dir.path().join("snipdeck.db")).unwrap();
    let backups = snipdeck_portable::backup::backups_dir(dir.path());
    std::fs::create_dir_all(&backups).unwrap();
    std::fs::write(backups.join("snipdeck-backup-20261115.snipdeck"), b"x").unwrap();
    let now: jiff::Timestamp = "2026-11-16T10:00:00Z".parse().unwrap();
    // The plain start refuses and moves nothing.
    assert!(snipdeck_app::paths::open_library_folder(dir.path(), &backups, now).is_err());
    assert_eq!(
        std::fs::read(dir.path().join("snipdeck.db")).unwrap(),
        before
    );

    let (_store, toast) =
        snipdeck_app::paths::open_library_folder_aside(dir.path(), &backups, now).unwrap();
    let toast = toast.expect("the set-aside notice");
    assert_eq!(toast.kind, snipdeck_app::toast::ToastKind::Danger);
    let snipdeck_app::toast::ToastMessage::LibrarySetAside { folder, has_backup } = toast.message
    else {
        panic!("the set-aside notice");
    };
    assert!(has_backup);
    assert_eq!(
        std::fs::read(dir.path().join(&folder).join("snipdeck.db")).unwrap(),
        before,
        "nothing was deleted"
    );
    assert!(backups.join("snipdeck-backup-20261115.snipdeck").is_file());
}

/// What `reopen_or_quit` did with these answers and these results of setting aside.
fn reopen(
    answers: &[Option<Choice>],
    mut aside: Vec<Result<u32, Error>>,
) -> (Result<u32, open_failure::GaveUp>, Vec<(String, bool)>) {
    let mut asked = Vec::new();
    let mut answers = answers.iter();
    let result = open_failure::reopen_or_quit(
        std::path::Path::new("data"),
        Error::LastBoard,
        |error, aside_failed| {
            asked.push((error.to_string(), aside_failed));
            *answers.next().expect("asked once more than expected")
        },
        || aside.remove(0),
        || Err(Error::HomeBoard),
    );
    (result, asked)
}

#[test]
fn a_failed_start_new_asks_again_with_the_new_cause() {
    let (result, asked) = reopen(
        &[Some(Choice::Restore), Some(Choice::Restore)],
        vec![Err(Error::HomeBoard), Ok(7)],
    );
    assert_eq!(result.ok(), Some(7));
    assert_eq!(
        asked,
        [
            (Error::LastBoard.to_string(), false),
            (Error::HomeBoard.to_string(), true)
        ]
    );
}

#[test]
fn quit_ends_the_start_and_the_error_counts_as_shown() {
    let (result, _) = reopen(&[Some(Choice::Quit)], Vec::new());
    let gave_up = result.expect_err("quit");
    assert!(gave_up.shown);
    assert_eq!(gave_up.message, format!("data: {}", Error::LastBoard));
}

#[test]
fn without_a_window_the_error_is_left_for_the_message_box() {
    let (result, _) = reopen(&[None], Vec::new());
    assert!(!result.expect_err("no window").shown);
    let (result, _) = reopen(&[Some(Choice::Restore), None], vec![Err(Error::HomeBoard)]);
    let gave_up = result.expect_err("no window the second time");
    assert!(!gave_up.shown);
    assert_eq!(gave_up.message, format!("data: {}", Error::HomeBoard));
}

#[test]
fn a_panic_while_opening_becomes_an_error_for_the_window() {
    let failed = open_failure::catching::<()>(|| panic!("a migration bug"));
    assert!(matches!(failed, Err(Error::Io(_))));
    assert_eq!(open_failure::catching(|| Ok(3)).ok(), Some(3));
}

#[test]
fn a_quit_from_outside_answers_the_window_that_is_asking() {
    on_ui_thread(|| {
        assert!(!open_failure::quit_if_asking());
        let window = StartupFailureWindow::new().unwrap();
        let chosen = Rc::new(RefCell::new(Vec::new()));
        open_failure::wire(&window, Path::new("data"), |_: &Path| Ok(()), {
            let chosen = Rc::clone(&chosen);
            move |choice| chosen.borrow_mut().push(choice)
        });
        open_failure::watch(&window);
        assert!(open_failure::quit_if_asking());
        assert_eq!(*chosen.borrow(), [Choice::Quit]);
        drop(window);
        assert!(!open_failure::quit_if_asking());
    });
}

/// SQLite's "cannot open" does not say why, so the file is asked: only a file another program holds
/// is blamed on another program.
#[test]
fn a_library_that_cannot_be_opened_is_not_blamed_on_another_program() {
    on_ui_thread(|| {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("snipdeck.db")).unwrap();
        let window = StartupFailureWindow::new().unwrap();
        let error = Error::Sqlite(sqlite(rusqlite::ErrorCode::CannotOpen));
        open_failure::fill(&window, &error, dir.path(), false);
        let said = window.get_message();
        assert!(said.contains("couldn’t read your library"), "{said}");
    });
}

#[test]
fn try_again_opens_the_library_as_it_is() {
    let mut answers = [Some(Choice::TryAgain), Some(Choice::TryAgain)].into_iter();
    let mut opens = vec![Err(Error::LastBoard), Ok(3)].into_iter();
    let result = open_failure::reopen_or_quit(
        std::path::Path::new("data"),
        Error::HomeBoard,
        |_, aside_failed| {
            assert!(!aside_failed, "nothing was set aside");
            answers.next().expect("asked twice")
        },
        || -> Result<u32, Error> { panic!("nothing is set aside") },
        || opens.next().expect("opened twice"),
    );
    assert_eq!(result.ok(), Some(3));
}
