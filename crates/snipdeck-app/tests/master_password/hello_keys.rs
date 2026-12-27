//! Each library has its own Windows Hello key (`docs/crypto.md` "One Hello key per library"). One
//! [`FakeHello`] stands for one Windows user, so the libraries here see each other's keys.

use std::{path::Path, sync::Arc};

use snipdeck_app::hello_job::HelloFailure;
use snipdeck_platform::{
    hello::{HelloAuthenticator as _, HelloKey},
    testing::FakeHello,
};
use snipdeck_store::crypto::SealedKey;

use super::*;

fn attach(r: &mut Rig, hello: &Arc<FakeHello>) {
    r.ctl.set_hello(hello.clone());
    let job = r.ctl.begin_hello_refresh().expect("a Hello");
    r.ctl.finish_hello(job.run()).expect("answered");
}

/// A library with a master password and Hello on, open.
fn with_hello(hello: &Arc<FakeHello>) -> Rig {
    let mut r = with_password();
    attach(&mut r, hello);
    let job = r.ctl.set_hello_unlock(true).expect("a sealing step");
    r.ctl.finish_hello(job.run()).expect("sealed");
    r
}

fn restart(r: Rig, hello: &Arc<FakeHello>) -> Rig {
    let settings = r.ctl.settings().clone();
    let mut r = r.restart_with(settings);
    attach(&mut r, hello);
    r
}

/// Locks and opens with Hello.
fn opens_by_hello(r: &mut Rig) -> Result<(), HelloFailure> {
    r.ctl.lock_now();
    let job = r.ctl.begin_hello_unlock().expect("Hello is offered");
    r.ctl.finish_hello(job.run())
}

/// Locks, opens with the password and lets Hello seal again.
fn reseal(r: &mut Rig) {
    r.ctl.lock_now();
    r.ctl.unlock_with_password(password()).expect("password");
    let job = r.ctl.begin_hello_seal().expect("a sealing step");
    r.ctl.finish_hello(job.run()).expect("sealed");
}

fn copy_folder(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        let to = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            std::fs::create_dir(&to).expect("folder");
            copy_folder(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).expect("copy");
        }
    }
}

/// The library of `r` and a copy of its whole folder, settings included, both running.
fn copied(r: Rig, hello: &Arc<FakeHello>) -> (Rig, Rig) {
    both(r, hello, copy_folder)
}

/// The libraries in the folder of `r` and in a second one, both with the settings of `r`, after
/// `place` filled the second (empty) folder.
fn both(r: Rig, hello: &Arc<FakeHello>, place: impl FnOnce(&Path, &Path)) -> (Rig, Rig) {
    let settings = r.ctl.settings().clone();
    let r = r.closed(|folder| {
        let to = tempfile::tempdir().expect("dir");
        place(folder, to.path());
        to
    });
    let (closed, data) = r;
    let mut copy = Rig {
        ctl: start_with(
            &closed.provider,
            data.path(),
            &closed.clock,
            settings.clone(),
            true,
        ),
        clock: closed.clock.clone(),
        provider: closed.provider.clone(),
        data,
        id: closed.id,
    };
    let mut first = closed.open(settings);
    attach(&mut first, hello);
    attach(&mut copy, hello);
    (first, copy)
}

/// The bug: turning Hello off in a second library took it from the first.
#[test]
fn turning_hello_off_in_one_library_leaves_the_other_alone() {
    let hello = Arc::new(FakeHello::new());
    let mut first = with_hello(&hello);
    let mut second = with_hello(&hello);
    assert_eq!(hello.keys().len(), 2, "one key each");
    assert_ne!(
        first.ctl.settings().hello_key,
        second.ctl.settings().hello_key
    );
    assert!(second.ctl.set_hello_unlock(false).is_none());
    assert_eq!(hello.keys().len(), 1);
    assert_eq!(second.ctl.settings().hello_key, "");
    opens_by_hello(&mut first).expect("the first still opens");
    // The same for the other ways its key goes.
    let mut third = with_hello(&hello);
    third
        .ctl
        .remove_master_password(password())
        .expect("removed");
    let mut fourth = with_hello(&hello);
    assert!(fourth.ctl.erase_library(fourth.data.path(), true));
    assert_eq!(hello.keys().len(), 1);
    opens_by_hello(&mut first).expect("and still");
}

#[test]
fn a_library_keeps_its_key_over_restarts_and_password_changes() {
    let hello = Arc::new(FakeHello::new());
    let r = with_hello(&hello);
    let key = r.ctl.settings().hello_key.clone();
    let mut r = restart(r, &hello);
    opens_by_hello(&mut r).expect("opened");
    reseal(&mut r);
    r.ctl
        .change_master_password(password(), support::pw("c2"), support::pw("c2"))
        .expect("changed");
    let job = r.ctl.begin_hello_seal().expect("a sealing step");
    r.ctl.finish_hello(job.run()).expect("sealed");
    opens_by_hello(&mut r).expect("opened");
    assert_eq!(r.ctl.settings().hello_key, key);
    assert_eq!((hello.keys().len(), hello.creates()), (1, 1));
}

/// A library set up by an earlier build: its copy is sealed under the shared key.
fn from_an_earlier_build(hello: &Arc<FakeHello>) -> Rig {
    hello.add_shared_key();
    let r = with_password();
    let store = r.ctl.store();
    let copy = SealedKey::seal_once(
        &store.duplicate_data_key().expect("open"),
        &store.key_record().expect("read").expect("a record"),
        Duration::from_secs(u64::try_from(r.clock_now().as_second()).expect("after 1970")),
        |challenge| hello.sign_challenge(&HelloKey::Shared, challenge),
    )
    .expect("sealed");
    let settings = Settings {
        hello_unlock: true,
        hello_copy: copy.to_stored(),
        ..Settings::default()
    };
    let mut r = r.restart_with(settings);
    attach(&mut r, hello);
    r
}

#[test]
fn a_library_that_used_the_shared_key_goes_on_and_moves_at_the_next_password_unlock() {
    let hello = Arc::new(FakeHello::new());
    let mut r = from_an_earlier_build(&hello);
    let mut other = from_an_earlier_build(&hello);
    opens_by_hello(&mut r).expect("opened with the shared key");
    assert_eq!(hello.keys(), [HelloKey::Shared], "no prompt to move yet");
    assert_eq!(r.ctl.settings().hello_key, "");
    reseal(&mut r);
    assert_eq!(hello.keys().len(), 2, "its own key now");
    assert_ne!(r.ctl.settings().hello_key, "");
    let mut r = restart(r, &hello);
    opens_by_hello(&mut r).expect("opened with its own key");
    // Its key goes with Hello; the shared one stays for the library that did not move.
    assert!(r.ctl.set_hello_unlock(false).is_none());
    assert_eq!(hello.keys(), [HelloKey::Shared]);
    opens_by_hello(&mut other).expect("the other still opens");
}

#[test]
fn turning_hello_off_before_the_move_leaves_the_shared_key() {
    let hello = Arc::new(FakeHello::new());
    let mut r = from_an_earlier_build(&hello);
    let mut other = from_an_earlier_build(&hello);
    assert!(r.ctl.set_hello_unlock(false).is_none());
    assert_eq!(
        (hello.keys(), hello.deletions()),
        (vec![HelloKey::Shared], 0)
    );
    opens_by_hello(&mut other).expect("the other still opens");
}

/// A cancelled move leaves nothing half done: the password opens, Hello stays on, and the next
/// password unlock tries again.
#[test]
fn a_cancelled_move_is_tried_again() {
    let hello = Arc::new(FakeHello::new());
    let mut r = from_an_earlier_build(&hello);
    r.ctl.lock_now();
    r.ctl.unlock_with_password(password()).expect("password");
    hello.set_ensure(Err(snipdeck_platform::hello::HelloError::Cancelled));
    let job = r.ctl.begin_hello_seal().expect("a sealing step");
    assert_eq!(r.ctl.finish_hello(job.run()), Err(HelloFailure::Cancelled));
    assert!(r.ctl.settings().hello_unlock);
    assert_eq!(hello.keys(), [HelloKey::Shared]);
    hello.set_ensure(Ok(()));
    let mut r = restart(r, &hello);
    assert!(!r.ctl.hello_unlock_available(), "only the password");
    reseal(&mut r);
    opens_by_hello(&mut r).expect("opened");
}

/// A copied folder has the id of the first one's key. It may open with it, but never deletes it,
/// and gets a key of its own at the next password unlock.
#[test]
fn a_copied_library_never_deletes_the_first_ones_key() {
    let hello = Arc::new(FakeHello::new());
    let (mut first, mut copy) = copied(with_hello(&hello), &hello);
    opens_by_hello(&mut copy).expect("the copy opens too");
    assert!(copy.ctl.set_hello_unlock(false).is_none());
    assert_eq!(hello.deletions(), 0);
    opens_by_hello(&mut first).expect("the first still opens");

    let (mut first, mut copy) = copied(first, &hello);
    reseal(&mut copy);
    assert_ne!(
        first.ctl.settings().hello_key,
        copy.ctl.settings().hello_key
    );
    assert!(first.ctl.set_hello_unlock(false).is_none());
    opens_by_hello(&mut copy).expect("the copy has its own key");
}

/// The first library's key goes before its copy got one: the copy falls back to the password.
#[test]
fn a_copy_whose_key_went_with_the_first_library_opens_with_the_password() {
    let hello = Arc::new(FakeHello::new());
    let (mut first, mut copy) = copied(with_hello(&hello), &hello);
    assert!(first.ctl.set_hello_unlock(false).is_none());
    assert!(opens_by_hello(&mut copy).is_err());
    assert!(copy.ctl.library_locked());
    assert!(copy.ctl.settings().hello_unlock, "Hello stays on");
    reseal(&mut copy);
    opens_by_hello(&mut copy).expect("a key of its own");
}

#[test]
fn a_damaged_key_id_deletes_nothing_and_is_replaced() {
    for damaged in ["Snipdeck", ":", "zz:yy", "../x:y"] {
        let hello = Arc::new(FakeHello::new());
        hello.add_shared_key();
        let r = with_password();
        let mut r = r.restart_with(Settings {
            hello_unlock: true,
            hello_key: damaged.into(),
            ..Settings::default()
        });
        attach(&mut r, &hello);
        reseal(&mut r);
        opens_by_hello(&mut r).expect("opened");
        assert_ne!(r.ctl.settings().hello_key, damaged);
        assert!(r.ctl.set_hello_unlock(false).is_none());
        assert_eq!(hello.keys(), [HelloKey::Shared], "{damaged}");
    }
}

/// Windows may refuse to delete the key. The sealed copy goes all the same, and the id stays so
/// that the next switch-off can delete the key.
#[test]
fn turning_hello_off_drops_the_copy_even_when_the_key_stays() {
    let hello = Arc::new(FakeHello::new());
    let mut r = with_hello(&hello);
    let key = r.ctl.settings().hello_key.clone();
    hello.set_delete(Err(snipdeck_platform::hello::HelloError::Failed));
    assert!(r.ctl.set_hello_unlock(false).is_none());
    assert!(!r.ctl.settings().hello_unlock);
    assert_eq!(r.ctl.settings().hello_copy, "");
    assert_eq!(r.ctl.settings().hello_key, key);
    r.ctl.lock_now();
    assert!(r.ctl.begin_hello_unlock().is_none());
    let mut r = restart(r, &hello);
    assert!(r.ctl.begin_hello_unlock().is_none(), "nor after a restart");
    r.ctl.unlock_with_password(password()).expect("password");
    hello.set_delete(Ok(()));
    let job = r.ctl.set_hello_unlock(true).expect("a sealing step");
    r.ctl.finish_hello(job.run()).expect("sealed");
    assert_eq!(hello.keys().len(), 1, "the same key again");
    assert!(r.ctl.set_hello_unlock(false).is_none());
    assert!(!hello.credential_exists());
}

/// Whatever `settings.json` says, the password opens the library, no other library's key opens or
/// goes, and Hello can be set up again.
#[test]
fn a_settings_file_that_is_not_its_own_costs_only_a_new_set_up() {
    let whole = |mine: &Settings, others: &Settings, how: usize| match how {
        0 => Settings::default(),
        1 => others.clone(),
        2 => Settings {
            hello_key: others.hello_key.clone(),
            ..mine.clone()
        },
        3 => Settings {
            hello_copy: others.hello_copy.clone(),
            ..mine.clone()
        },
        4 => Settings {
            hello_key: String::new(),
            ..mine.clone()
        },
        _ => Settings {
            hello_copy: "sdh1:not:a:copy".into(),
            hello_key: "Snipdeck:x".into(),
            ..mine.clone()
        },
    };
    for how in 0..6 {
        let hello = Arc::new(FakeHello::new());
        let mut other = with_hello(&hello);
        let r = with_hello(&hello);
        let settings = whole(r.ctl.settings(), other.ctl.settings(), how);
        let mut r = r.restart_with(settings);
        attach(&mut r, &hello);
        if let Some(job) = r.ctl.begin_hello_unlock() {
            assert!(r.ctl.finish_hello(job.run()).is_err(), "{how}");
        }
        assert!(r.ctl.library_locked(), "{how}");
        r.ctl.unlock_with_password(password()).expect("password");
        assert!(r.secret().is_some(), "{how}");
        // Off, and on again.
        assert!(r.ctl.set_hello_unlock(false).is_none());
        let job = r.ctl.set_hello_unlock(true).expect("a sealing step");
        r.ctl.finish_hello(job.run()).expect("sealed");
        opens_by_hello(&mut r).expect("opened");
        opens_by_hello(&mut other).expect("the other one still opens");
    }
}

/// The folder was moved away and a copy of it put where it was: the copy is at the path where the
/// key was made, and still must not take the key from the moved library.
#[test]
fn a_copy_put_back_where_the_library_was_does_not_delete_its_key() {
    let hello = Arc::new(FakeHello::new());
    let r = with_hello(&hello);
    let (mut put_back, mut moved) = both(r, &hello, |folder, away| {
        std::fs::rename(folder, away).expect("move");
        std::fs::create_dir(folder).expect("folder");
        copy_folder(away, folder);
    });
    assert!(put_back.ctl.set_hello_unlock(false).is_none());
    assert_eq!(hello.deletions(), 0);
    opens_by_hello(&mut moved).expect("the moved one still opens");
    reseal(&mut moved);
    assert_eq!(hello.keys().len(), 2, "and gets its own key");
}

/// Switching off reaches the file at once: until it does, a crash would bring the copy back.
#[test]
fn turning_hello_off_is_written_at_once() {
    use snipdeck_app::settings_store::{FileSink, SettingsSaver};
    let hello = Arc::new(FakeHello::new());
    let mut r = with_hello(&hello);
    let dir = tempfile::tempdir().expect("dir");
    snipdeck_app::settings_store::write_atomic(dir.path(), r.ctl.settings()).expect("write");
    let sink = Box::new(FileSink::new(dir.path()));
    let saver = SettingsSaver::new(sink, r.ctl.settings().clone());
    r.ctl.set_settings_saver(saver);
    hello.set_delete(Err(snipdeck_platform::hello::HelloError::Failed));
    assert!(r.ctl.set_hello_unlock(false).is_none());
    let file = snipdeck_app::paths::read_settings(dir.path()).settings;
    assert!(!file.hello_unlock);
    assert_eq!(file.hello_copy, "");
}

/// So does the switch-off Snipdeck makes itself, after Hello failed to seal twice.
#[test]
fn an_automatic_switch_off_is_written_at_once() {
    use snipdeck_app::settings_store::{FileSink, SettingsSaver};
    let hello = Arc::new(FakeHello::new());
    let mut r = with_hello(&hello);
    let dir = tempfile::tempdir().expect("dir");
    snipdeck_app::settings_store::write_atomic(dir.path(), r.ctl.settings()).expect("write");
    let sink = Box::new(FileSink::new(dir.path()));
    let saver = SettingsSaver::new(sink, r.ctl.settings().clone());
    r.ctl.set_settings_saver(saver);
    hello.set_sign(Err(snipdeck_platform::hello::HelloError::Failed));
    assert!(opens_by_hello(&mut r).is_err());
    for _ in 0..2 {
        r.ctl.lock_now();
        r.ctl.unlock_with_password(password()).expect("password");
        let job = r.ctl.begin_hello_seal().expect("a sealing step");
        assert!(r.ctl.finish_hello(job.run()).is_err());
    }
    assert!(!r.ctl.settings().hello_unlock);
    let file = snipdeck_app::paths::read_settings(dir.path()).settings;
    assert!(!file.hello_unlock);
    assert_eq!(file.hello_copy, "");
}
