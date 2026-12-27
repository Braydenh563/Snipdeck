//! Where the key of a backup's sensitive items comes from: Restore, Rebuild and the restore
//! preview either ask for the backup's password or say how many items stay out and why (package 1
//! of `docs/plans/finish-2026-12-22.md`, the owner's "Foreign backup fix").

use snipdeck_app::controller::{ArchiveEnd, Begun, ImportPreview, LeftOut, LeftOutWhy};
use snipdeck_app::master_job::MasterJob;

use super::*;

/// A backup of the library of `r`, copied out of its folder.
fn backup_of(r: &mut Rig) -> (std::path::PathBuf, tempfile::TempDir) {
    assert!(r.ctl.backup_now(r.data.path()));
    let kept = tempfile::tempdir().expect("dir");
    let file = kept.path().join("backup.snipdeck");
    std::fs::copy(backup_files(r.data.path()).remove(0).0, &file).expect("copy");
    (file, kept)
}

/// A library with a key ring of its own (the demo's sensitive item made it), not the backup's.
fn own_library(provider: &SharedProvider, clock: &FixedClock) -> (Ctl, tempfile::TempDir) {
    let data = tempfile::tempdir().expect("dir");
    let ctl = start(provider, data.path(), clock);
    assert!(ctl.store().key_ring_exists().expect("read"));
    (ctl, data)
}

fn toast(ctl: &Ctl) -> ToastMessage {
    ctl.view().toast.expect("a toast").message
}

fn restored_left_out(ctl: &Ctl) -> Option<LeftOut> {
    match toast(ctl) {
        ToastMessage::BackupRestored { left_out, .. } => left_out,
        other => panic!("not a restore's toast: {other:?}"),
    }
}

/// `(left_out, missing_sensitive)` of the notice after a rebuild.
fn rebuilt_left_out(ctl: &Ctl) -> (Option<LeftOut>, usize) {
    match toast(ctl) {
        ToastMessage::DatabaseRebuilt {
            left_out,
            missing_sensitive,
            ..
        } => (left_out, missing_sensitive),
        other => panic!("not a rebuild's toast: {other:?}"),
    }
}

fn sensitive(ctl: &Ctl) -> usize {
    let items = ctl.store().all_items().expect("items");
    items.iter().filter(|i| i.sensitive).count()
}

const fn out(count: usize, why: LeftOutWhy) -> LeftOut {
    LeftOut { count, why }
}

/// What must not change while nothing was agreed to: the items and the key material.
fn state(ctl: &Ctl) -> (usize, Option<Vec<u8>>, Option<Vec<u8>>) {
    let store = ctl.store();
    (
        store.all_items().expect("items").len(),
        store
            .key_record()
            .expect("read")
            .map(|r| r.as_bytes().to_vec()),
        store.key_history().expect("read"),
    )
}

fn preview(ctl: &mut Ctl, file: &Path) -> ImportPreview {
    let before = state(ctl);
    let preview = ctl.preview_restore(file).expect("a preview");
    assert_eq!(state(ctl), before, "a preview writes nothing");
    preview
}

/// Changes the last byte of every sealed payload of the item `id` in the database in `data`.
fn damage(data: &Path, id: ItemId) {
    let db = rusqlite::Connection::open(data.join("snipdeck.db")).expect("open");
    let id = id.as_uuid().as_bytes().to_vec();
    let mut sealed: Vec<u8> = db
        .query_row(
            "SELECT inline_bytes FROM item_formats WHERE item_id = ?1",
            [&id],
            |row| row.get(0),
        )
        .expect("one inline payload");
    *sealed.last_mut().expect("not empty") ^= 1;
    db.execute(
        "UPDATE item_formats SET inline_bytes = ?2 WHERE item_id = ?1",
        rusqlite::params![id, sealed],
    )
    .expect("damage");
}

fn unlock_job(ctl: &mut Ctl, password: &str) -> MasterJob {
    ctl.begin_unlock_with_password(password)
        .expect("checked")
        .expect("a derivation")
}

/// The row: a library with a key ring of its own is asked for the backup's password, gets the
/// items with it, and keeps its own key ring as it was.
#[test]
fn a_library_with_its_own_key_is_asked_for_the_password_of_a_backup() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let (mut own, _dir) = own_library(&r.provider, &r.clock);
    let count = sensitive(&r.ctl);
    let before = state(&own);

    assert_eq!(
        preview(&mut own, &file).left_out,
        Some(out(count, LeftOutWhy::AsksPassword))
    );
    assert!(!own.restore_backup(&file), "the password first");
    assert_eq!(toast(&own), ToastMessage::BackupNeedsPassword { count });
    assert!(own.unlock_prompt_open() && own.unlock_is_for_backup());
    assert_eq!(state(&own), before, "nothing was written");

    assert_eq!(
        own.unlock_with_password(support::pw("wrong")),
        Err(MasterProblem::WrongPassword)
    );
    assert!(own.unlock_prompt_open(), "another try");
    assert_eq!(state(&own), before);

    own.unlock_with_password(password()).expect("the password");
    assert_eq!(toast(&own), ToastMessage::BackupPasswordAccepted);
    assert!(!own.unlock_prompt_open() && !own.unlock_is_for_backup());
    assert_eq!(own.master_password_state(), MasterState::NotSet);
    assert_eq!(state(&own).1, before.1, "its own key record");

    assert_eq!(preview(&mut own, &file).left_out, None);
    assert!(own.restore_backup(&file));
    assert_eq!(restored_left_out(&own), None);
    assert_eq!(vault_code(&own).as_deref(), Some(SECRET));
    assert_eq!(state(&own).1, before.1);
    assert!(!own.library_locked());
}

/// The restored items are sealed under the library's own key: they open after a restart, with no
/// password.
#[test]
fn items_restored_with_a_backup_password_open_after_a_restart() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let (mut own, dir) = own_library(&r.provider, &r.clock);
    assert!(!own.restore_backup(&file));
    own.unlock_with_password(password()).expect("the password");
    assert!(own.restore_backup(&file));
    drop(own);
    let own = start(&r.provider, dir.path(), &r.clock);
    assert!(!own.library_locked());
    assert_eq!(vault_code(&own).as_deref(), Some(SECRET));
    assert_no_plaintext(dir.path(), &[SECRET.as_bytes(), password().as_bytes()]);
}

#[test]
fn leaving_the_prompt_restores_the_rest_once_and_then_asks_again() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let (mut own, _dir) = own_library(&r.provider, &r.clock);
    let count = sensitive(&r.ctl);
    let before = state(&own);

    assert!(!own.restore_backup(&file));
    own.cancel_unlock();
    assert_eq!(toast(&own), ToastMessage::BackupPasswordLeft);
    assert_eq!(state(&own), before, "cancelled: nothing changed");
    assert_eq!(
        preview(&mut own, &file).left_out,
        Some(out(count, LeftOutWhy::NoPassword)),
        "the preview says what the next restore does"
    );
    assert!(own.restore_backup(&file), "the rest");
    assert_eq!(
        restored_left_out(&own),
        Some(out(count, LeftOutWhy::NoPassword))
    );
    assert_eq!(vault_code(&own), None);
    assert_eq!((state(&own).1, state(&own).2), (before.1, before.2));
    assert!(!own.restore_backup(&file), "asks again");
    assert!(own.unlock_prompt_open());
}

/// The library locks (or is locked) while a backup's password is asked for or checked: the offer
/// is gone, and the late answer opens nothing.
#[test]
fn locking_takes_a_backup_password_prompt_back() {
    let mut other = with_password();
    let (file, _kept) = backup_of(&mut other);
    let (mut own, _dir) = own_library(&other.provider, &other.clock);
    let mine = support::pw("marble");
    own.set_master_password(mine, mine).expect("set");
    let before = state(&own);

    assert!(!own.restore_backup(&file));
    let job = unlock_job(&mut own, password());
    own.lock_now();
    assert!(!own.unlock_is_for_backup());
    assert!(own.finish_master(run_elsewhere(job)).is_err());
    assert!(own.library_locked(), "a backup's password opens no library");
    assert_eq!(state(&own), before);

    assert!(!own.restore_backup(&file), "its own password first");
    assert_eq!(toast(&own), ToastMessage::UnlockFirst);
    assert!(!own.unlock_is_for_backup());
    assert_eq!(
        own.unlock_with_password(password()),
        Err(MasterProblem::WrongPassword)
    );
    own.unlock_with_password(mine).expect("its own");
    assert!(!own.restore_backup(&file), "then the backup's");
    own.unlock_with_password(password()).expect("the backup's");
    assert!(own.restore_backup(&file));
    assert_eq!(vault_code(&own).as_deref(), Some(SECRET));
    own.lock_now();
    own.unlock_with_password(mine)
        .expect("its password is unchanged");
}

/// The password of backup A is being checked when backup B takes its place in the prompt. A's
/// key must not be taken for B's.
#[test]
fn the_answer_for_one_backup_is_not_taken_for_another() {
    let mut a = with_password();
    let (file_a, _ka) = backup_of(&mut a);
    let b_password = support::pw("marble");
    let b_data = tempfile::tempdir().expect("dir");
    let mut b = start(&a.provider, b_data.path(), &a.clock);
    b.set_master_password(b_password, b_password).expect("set");
    assert!(b.backup_now(b_data.path()));
    let file_b = backup_files(b_data.path()).remove(0).0;

    for own_ring in [false, true] {
        let (mut ctl, _dir) = if own_ring {
            own_library(&a.provider, &a.clock)
        } else {
            fresh_library(&a)
        };
        let before = state(&ctl);
        assert!(!ctl.restore_backup(&file_a));
        let late = unlock_job(&mut ctl, password());
        assert!(!ctl.restore_backup(&file_b));
        assert!(ctl.finish_master(run_elsewhere(late)).is_err());
        assert_eq!(state(&ctl), before);
        assert!(ctl.unlock_is_for_backup(), "B's prompt stands");
        assert_eq!(
            ctl.unlock_with_password(password()),
            Err(MasterProblem::WrongPassword)
        );
        ctl.unlock_with_password(b_password).expect("B's");
        assert!(ctl.restore_backup(&file_b));
        assert_eq!(restored_left_out(&ctl), None);
    }
}

/// The library's own backup from before its password changed: the key history opens it, so
/// nothing is asked and nothing stays out.
#[test]
fn a_password_changed_since_the_backup_asks_for_nothing() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let new = support::pw("marble");
    r.ctl
        .change_master_password(password(), new, new)
        .expect("change");
    assert_eq!(preview(&mut r.ctl, &file).left_out, None);
    assert!(r.ctl.restore_backup(&file));
    assert!(!r.ctl.unlock_prompt_open());
    assert_eq!(restored_left_out(&r.ctl), None);
}

/// A backup of another Windows account or PC: nothing here opens it. The preview, the toast and
/// the rebuild notice say how many items stay out, and why; no password is asked for.
#[test]
fn a_backup_of_another_account_says_how_many_stay_out_and_why() {
    for password_set in [false, true] {
        let mut r = if password_set { with_password() } else { rig() };
        let (file, _kept) = backup_of(&mut r);
        let count = sensitive(&r.ctl);
        let left = Some(out(count, LeftOutWhy::OtherAccount));

        let empty = tempfile::tempdir().expect("dir");
        let mut other = start_on(&SharedProvider::new(), empty.path(), &r.clock, false);
        assert_eq!(preview(&mut other, &file).left_out, left);
        assert!(other.restore_backup(&file), "the rest is restored");
        assert_eq!(restored_left_out(&other), left);
        assert!(!other.unlock_prompt_open());
        assert!(!other.store().key_ring_exists().expect("read"));

        let empty = tempfile::tempdir().expect("dir");
        let mut other = start_on(&SharedProvider::new(), empty.path(), &r.clock, false);
        assert!(other.rebuild_from_backup(empty.path(), &file));
        assert_eq!(rebuilt_left_out(&other), (left, 0));
        assert!(!other.store().key_ring_exists().expect("read"));
    }
}

/// The preview of a backup only this Windows account opens counts what the restore brings back,
/// into a library with no key and into one with its own, and keeps nothing of the key.
#[test]
fn a_preview_counts_what_the_restore_brings_back() {
    let mut r = rig();
    let (file, _kept) = backup_of(&mut r);
    for own_ring in [false, true] {
        let (mut ctl, _dir) = if own_ring {
            own_library(&r.provider, &r.clock)
        } else {
            fresh_library(&r)
        };
        let shown = preview(&mut ctl, &file);
        assert_eq!(shown.left_out, None);
        assert!(shown.warnings.is_empty(), "{:?}", shown.warnings);
        assert!(ctl.restore_backup(&file));
        let ToastMessage::BackupRestored {
            items, left_out, ..
        } = toast(&ctl)
        else {
            panic!("restored");
        };
        assert_eq!((items, left_out), (shown.items, None));
        assert_eq!(vault_code(&ctl).as_deref(), Some(SECRET));
    }
}

/// The items no key opens are said once, with the reason, and not again in the warnings.
#[test]
fn a_restore_preview_names_the_items_left_out_once() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let (mut own, _dir) = own_library(&r.provider, &r.clock);
    let shown = preview(&mut own, &file);
    assert!(shown.left_out.is_some());
    assert!(shown.warnings.is_empty(), "{:?}", shown.warnings);
    // An import does not take over a backup's key, by design: it lists them as before.
    let import = own
        .preview_import(&ImportSource::Snipdeck(file))
        .expect("a preview");
    assert_eq!(import.left_out, None);
    assert_ne!(import.warnings, [] as [snipdeck_portable::Warning; 0]);
}

#[test]
fn an_import_never_asks_for_or_keeps_a_backups_key() {
    for password_set in [false, true] {
        let mut r = if password_set { with_password() } else { rig() };
        let (file, _kept) = backup_of(&mut r);
        let (mut own, _dir) = own_library(&r.provider, &r.clock);
        let (_, record, history) = state(&own);
        assert!(own.apply_import(&ImportSource::Snipdeck(file)));
        assert!(!own.unlock_prompt_open());
        assert_eq!(vault_code(&own), None);
        assert_eq!((state(&own).1, state(&own).2), (record, history));
    }
}

/// A locked library cannot tell yet; its preview says so instead of naming a wrong reason.
#[test]
fn a_locked_librarys_preview_says_to_unlock_first() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let count = sensitive(&r.ctl);
    let mut r = r.restart();
    assert!(r.ctl.library_locked());
    assert_eq!(
        preview(&mut r.ctl, &file).left_out,
        Some(out(count, LeftOutWhy::LibraryLocked))
    );
}

/// Rebuild: the password is asked for before anything is touched; with it everything is back.
#[test]
fn a_rebuild_asks_for_the_backups_password_before_it_touches_anything() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let count = sensitive(&r.ctl);
    for own_ring in [false, true] {
        let (mut ctl, dir) = if own_ring {
            own_library(&r.provider, &r.clock)
        } else {
            fresh_library(&r)
        };
        let before = state(&ctl);
        assert!(!ctl.rebuild_from_backup(dir.path(), &file));
        assert_eq!(toast(&ctl), ToastMessage::BackupNeedsPassword { count });
        assert!(ctl.unlock_prompt_open());
        assert_eq!(state(&ctl), before);
        let left: Vec<String> = std::fs::read_dir(dir.path())
            .expect("dir")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains("damaged") || n.contains("salvage"))
            .collect();
        assert!(left.is_empty(), "{left:?}");

        ctl.unlock_with_password(password()).expect("the password");
        assert!(ctl.rebuild_from_backup(dir.path(), &file));
        assert_eq!(rebuilt_left_out(&ctl), (None, 0));
        assert_eq!(vault_code(&ctl).as_deref(), Some(SECRET));
        drop(ctl);
        // The key it holds is the key it can open again.
        let mut ctl = start(&r.provider, dir.path(), &r.clock);
        if !own_ring {
            assert!(ctl.library_locked(), "the backup's key and password");
            ctl.unlock_with_password(password()).expect("unlock");
        }
        assert_eq!(vault_code(&ctl).as_deref(), Some(SECRET));
    }
}

/// The row: the notice after a rebuild names the sensitive items it left out, and does not count
/// those the old library still had.
#[test]
fn a_rebuild_without_the_password_says_what_it_left_out() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let count = sensitive(&r.ctl);

    let (mut fresh, dir) = fresh_library(&r);
    assert!(!fresh.rebuild_from_backup(dir.path(), &file));
    fresh.cancel_unlock();
    assert!(fresh.rebuild_from_backup(dir.path(), &file));
    assert_eq!(
        rebuilt_left_out(&fresh),
        (Some(out(count, LeftOutWhy::NoPassword)), 0)
    );
    assert!(!fresh.rebuild_from_backup(dir.path(), &file), "asks again");

    // This library has the demo's sensitive item too, and its salvage brings that one back.
    let (mut own, dir) = own_library(&r.provider, &r.clock);
    let had = sensitive(&own);
    assert!(had > 0 && had < count);
    assert!(!own.rebuild_from_backup(dir.path(), &file));
    own.cancel_unlock();
    assert!(own.rebuild_from_backup(dir.path(), &file));
    assert_eq!(sensitive(&own), had);
    assert_eq!(
        rebuilt_left_out(&own),
        (Some(out(count - had, LeftOutWhy::NoPassword)), 0)
    );
}

/// The library locks between a rebuild's two steps: nothing is written, nothing is lost.
#[test]
fn a_rebuild_interrupted_by_the_lock_changes_nothing() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let before = state(&r.ctl);
    let Begun::Job(job) = r.ctl.begin_rebuild_from_backup(r.data.path(), &file) else {
        panic!("a job");
    };
    let done = job.run();
    r.ctl.lock_now();
    let end = r.ctl.finish_archive(done);
    assert!(!matches!(end, ArchiveEnd::Rebuilt(true)), "{end:?}");
    assert_eq!(state(&r.ctl), before);
    r.ctl.unlock_with_password(password()).expect("unlock");
    assert_eq!(r.secret().as_deref(), Some(SECRET));
}

/// The library locks while the rebuild's worker reads a backup of another password: the user is
/// asked for the library's own password, not for one that could not be used on a locked library.
#[test]
fn a_rebuild_that_finds_the_library_locked_asks_for_its_own_password_first() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let count = sensitive(&r.ctl);
    let (mut own, dir) = own_library(&r.provider, &r.clock);
    let mine = "a password of its own";
    own.set_master_password(mine, mine).expect("set");
    let before = state(&own);
    let Begun::Job(job) = own.begin_rebuild_from_backup(dir.path(), &file) else {
        panic!("a job");
    };
    let done = job.run();
    own.lock_now();
    let end = own.finish_archive(done);
    assert!(matches!(end, ArchiveEnd::Rebuilt(false)), "{end:?}");
    assert_eq!(toast(&own), ToastMessage::UnlockFirst);
    assert!(own.unlock_prompt_open() && !own.unlock_is_for_backup());
    assert_eq!(state(&own), before);
    own.unlock_with_password(mine).expect("its own password");

    assert!(!own.rebuild_from_backup(dir.path(), &file));
    assert_eq!(toast(&own), ToastMessage::BackupNeedsPassword { count });
}

/// A sensitive item that is neither in the backup nor readable in the old library is reported
/// missing, also when the salvage brings back others the backup keeps sealed.
#[test]
fn a_rebuild_reports_the_item_it_lost_beside_those_it_salvaged() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let count = sensitive(&r.ctl);
    // The backup's key is known nowhere any more.
    let other = "quite another password";
    r.ctl
        .change_master_password(password(), other, other)
        .expect("changed");
    let known: Vec<ItemId> = r
        .ctl
        .store()
        .all_items()
        .expect("items")
        .iter()
        .map(|i| i.id)
        .collect();
    r.ctl.open_new_item(Origin::Main);
    let v = r.ctl.item_editor_view().expect("editor");
    r.ctl.item_editor_save(&EditorInput {
        sensitive: true,
        title: "Lost".into(),
        content: "only here".into(),
        ..v.fields
    });
    let lost = r
        .ctl
        .store()
        .all_items()
        .expect("items")
        .iter()
        .find(|i| !known.contains(&i.id))
        .expect("the new item")
        .id;
    damage(r.data.path(), lost);
    rusqlite::Connection::open(r.data.path().join("snipdeck.db"))
        .expect("open")
        .execute("UPDATE key_ring SET history = NULL", [])
        .expect("forget the earlier key");

    assert!(!r.ctl.rebuild_from_backup(r.data.path(), &file));
    assert_eq!(toast(&r.ctl), ToastMessage::BackupNeedsPassword { count });
    r.ctl.cancel_unlock();
    assert!(r.ctl.rebuild_from_backup(r.data.path(), &file));
    let after = sensitive(&r.ctl);
    let (left_out, missing) = rebuilt_left_out(&r.ctl);
    assert_eq!(
        after + left_out.map_or(0, |l| l.count) + missing,
        count + 1,
        "every one is there or accounted for: {after} there, {left_out:?}, {missing} missing"
    );
    assert_eq!(missing, 1, "the lost one is not in the backup");
}

/// The key store goes away between the prompt and the answer: nothing changes, and it works once
/// it is back.
#[test]
fn a_key_store_that_goes_away_at_the_prompt_changes_nothing() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let count = sensitive(&r.ctl);
    let (mut own, _dir) = own_library(&r.provider, &r.clock);
    let before = state(&own);
    assert!(!own.restore_backup(&file));
    r.provider.fail_unwraps_after(Some(0));
    assert!(own.unlock_with_password(password()).is_err());
    assert_eq!(state(&own), before);
    assert_eq!(
        preview(&mut own, &file).left_out,
        Some(out(count, LeftOutWhy::KeyStore))
    );
    r.provider.fail_unwraps_after(None);
    own.unlock_with_password(password()).expect("the password");
    assert!(own.restore_backup(&file));
    assert_eq!(vault_code(&own).as_deref(), Some(SECRET));
}

/// A damaged item: the rest comes back, it is named as damaged, and the password that was right
/// is not asked for over and over.
#[test]
fn a_damaged_item_is_said_to_be_damaged_and_does_not_ask_forever() {
    let mut r = with_password();
    let count = sensitive(&r.ctl);
    let ids: Vec<ItemId> = r
        .ctl
        .store()
        .all_items()
        .expect("items")
        .iter()
        .filter(|i| i.sensitive)
        .map(|i| i.id)
        .collect();
    // Backed up locked: the envelopes go in as they are stored.
    r.ctl.lock_now();
    damage(r.data.path(), r.id);
    let (one, _k1) = backup_of(&mut r);
    for id in ids.iter().filter(|id| **id != r.id) {
        damage(r.data.path(), *id);
    }
    r.advance(Duration::from_mins(1));
    assert!(r.ctl.backup_now(r.data.path()));
    let all = snipdeck_portable::backup::list_backups(&snipdeck_portable::backup::backups_dir(
        r.data.path(),
    ))
    .expect("list")
    .first()
    .expect("a backup")
    .path
    .clone();

    for (file, damaged) in [(&one, 1), (&all, count)] {
        let (mut own, _dir) = own_library(&r.provider, &r.clock);
        assert!(!own.restore_backup(file), "sealed: the password");
        own.unlock_with_password(password()).expect("it is right");
        assert_eq!(
            preview(&mut own, file).left_out,
            Some(out(damaged, LeftOutWhy::Damaged))
        );
        assert!(own.restore_backup(file), "not asked again");
        assert_eq!(
            restored_left_out(&own),
            Some(out(damaged, LeftOutWhy::Damaged))
        );
        assert!(!own.unlock_prompt_open());
    }
    // The owner is not locked out by it either.
    r.ctl.unlock_with_password(password()).expect("unlock");
}

/// Erasing the library forgets the prompt and what was answered.
#[test]
fn erasing_the_library_forgets_a_backup_password_prompt() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let (mut own, dir) = own_library(&r.provider, &r.clock);
    assert!(!own.restore_backup(&file));
    let late = unlock_job(&mut own, password());
    assert!(own.erase_library(dir.path(), true));
    assert!(!own.unlock_prompt_open());
    assert!(own.finish_master(run_elsewhere(late)).is_err());
    assert!(!own.store().is_unlocked());
}

/// A key Windows no longer opens is told from a wrong password.
#[test]
fn a_key_windows_rejects_is_not_called_a_wrong_password() {
    let r = with_password().restart();
    let Rig {
        ctl,
        data,
        clock,
        provider,
        ..
    } = r;
    drop(ctl);
    // The same library under another account: Windows refuses the key record itself.
    let mut moved = start(&SharedProvider::new(), data.path(), &clock);
    assert_eq!(toast(&moved), ToastMessage::LibraryKeyNotOpened);
    let out = tempfile::tempdir().expect("dir");
    assert_eq!(moved.export_library(out.path()), None);
    assert_eq!(toast(&moved), ToastMessage::CopyKeyUnavailable);
    drop(moved);

    // Windows stops opening it while Snipdeck runs.
    let mut locked = start(&provider, data.path(), &clock);
    locked.set_key_provider(Box::new(SharedProvider::new()));
    assert_eq!(
        locked.unlock_with_password(password()),
        Err(MasterProblem::KeyRejected)
    );
    assert!(locked.library_locked());
}

/// Runs `sql` on the database in `data`, beside the open library.
fn on_database(data: &Path, sql: &str) {
    rusqlite::Connection::open(data.join("snipdeck.db"))
        .expect("open")
        .execute_batch(sql)
        .expect("done");
}

/// The key table of a damaged database cannot be written any more.
const NO_KEY_WRITES: &str = "
    CREATE TRIGGER no_new_key BEFORE INSERT ON key_ring BEGIN SELECT RAISE(ABORT, 'no'); END;
    CREATE TRIGGER no_key_change BEFORE UPDATE ON key_ring BEGIN SELECT RAISE(ABORT, 'no'); END;";

/// A rebuild is what a damaged library needs: that it cannot store the backup's key is no
/// obstacle, and the rebuilt one brings the items back. With a key ring of its own or without.
#[test]
fn a_library_that_cannot_store_a_key_is_rebuilt_with_the_backups_password() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let count = sensitive(&r.ctl);
    for own_ring in [true, false] {
        let (mut own, dir) = if own_ring {
            own_library(&r.provider, &r.clock)
        } else {
            fresh_library(&r)
        };
        on_database(dir.path(), NO_KEY_WRITES);
        assert!(!own.rebuild_from_backup(dir.path(), &file));
        assert_eq!(toast(&own), ToastMessage::BackupNeedsPassword { count });
        own.unlock_with_password(password()).expect("the password");
        assert_eq!(toast(&own), ToastMessage::BackupPasswordAccepted);

        assert!(own.rebuild_from_backup(dir.path(), &file), "{own_ring}");
        assert_eq!(rebuilt_left_out(&own), (None, 0));
        assert_eq!(vault_code(&own).as_deref(), Some(SECRET));
        let state = own.master_password_state();
        if own_ring {
            assert_eq!(state, MasterState::NotSet, "its own key ring");
        } else {
            assert_eq!(state, MasterState::Set, "the backup's, password and all");
            own.lock_now();
            assert!(own.library_locked());
            own.unlock_with_password(password()).expect("unlock");
            assert_eq!(vault_code(&own).as_deref(), Some(SECRET));
        }
    }
}

/// A restore into a library with no key that cannot store one writes nothing: the items would go
/// in unsealed.
#[test]
fn a_restore_that_cannot_store_the_key_writes_nothing() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let (mut own, dir) = fresh_library(&r);
    on_database(dir.path(), NO_KEY_WRITES);
    assert!(!own.restore_backup(&file));
    own.unlock_with_password(password()).expect("the password");
    let before = state(&own);
    assert!(!own.restore_backup(&file));
    assert!(matches!(toast(&own), ToastMessage::RestoreFailed(_)));
    assert_eq!(state(&own), before);
}

/// The library locks while a rebuild writes: it stays locked, whether the rebuild goes through
/// or the old library is put back.
#[test]
fn a_lock_during_a_rebuilds_write_holds() {
    for goes_through in [true, false] {
        let mut r = with_password();
        let (file, _kept) = backup_of(&mut r);
        let Begun::Job(job) = r.ctl.begin_rebuild_from_backup(r.data.path(), &file) else {
            panic!("a job");
        };
        let ArchiveEnd::Again(write) = r.ctl.finish_archive(job.run()) else {
            panic!("the write");
        };
        r.ctl.lock_now();
        let done = write.run();
        let done = if goes_through {
            done
        } else {
            snipdeck_app::archive_job::ArchiveDone::failed(done.op())
        };
        let end = r.ctl.finish_archive(done);
        assert!(
            matches!(end, ArchiveEnd::Rebuilt(worked) if worked == goes_through),
            "{end:?}"
        );
        assert!(r.ctl.library_locked(), "{goes_through}");
        assert_eq!(vault_code(&r.ctl), None);
        r.ctl.unlock_with_password(password()).expect("unlock");
        assert_eq!(vault_code(&r.ctl).as_deref(), Some(SECRET));
    }
}

/// The library changed under a rebuild, so its copy is cut again, and locks meanwhile: the
/// rebuild stops before it touches anything and the library stays locked.
#[test]
fn a_lock_during_a_rebuilds_second_pass_stops_it() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let Begun::Job(first) = r.ctl.begin_rebuild_from_backup(r.data.path(), &file) else {
        panic!("a job");
    };
    r.ctl.open_new_item(Origin::Main);
    let v = r.ctl.item_editor_view().expect("editor");
    r.ctl.item_editor_save(&EditorInput {
        title: "Meanwhile".into(),
        content: "typed during the copy".into(),
        ..v.fields
    });
    let ArchiveEnd::Again(second) = r.ctl.finish_archive(first.run()) else {
        panic!("the copy is cut again");
    };
    assert_eq!(second.op(), snipdeck_app::archive_job::ArchiveOp::Salvage);
    r.ctl.lock_now();
    let before = state(&r.ctl);
    let end = r.ctl.finish_archive(second.run());
    assert!(matches!(end, ArchiveEnd::Rebuilt(false)), "{end:?}");
    assert!(r.ctl.library_locked() && !r.ctl.store().is_unlocked());
    assert_eq!(state(&r.ctl), before);
    r.ctl.unlock_with_password(password()).expect("unlock");
    assert_eq!(r.secret().as_deref(), Some(SECRET));
}

/// The library locks while a restore is written: all of it goes in, sealed, and the library
/// stays locked.
#[test]
fn a_lock_during_a_restores_write_holds() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let (mut own, dir) = own_library(&r.provider, &r.clock);
    let mine = support::pw("marble");
    own.set_master_password(mine, mine).expect("set");
    assert!(!own.restore_backup(&file));
    own.unlock_with_password(password()).expect("the backup's");
    let Begun::Job(job) = own.begin_restore_backup(&file) else {
        panic!("a job");
    };
    let ArchiveEnd::Again(write) = own.finish_archive(job.run()) else {
        panic!("the write");
    };
    own.lock_now();
    let end = own.finish_archive(write.run());
    assert!(matches!(end, ArchiveEnd::Imported(true)), "{end:?}");
    assert!(own.library_locked() && !own.store().is_unlocked());
    let unsealed: i64 = rusqlite::Connection::open(dir.path().join("snipdeck.db"))
        .expect("open")
        .query_row(
            "SELECT count(*) FROM items WHERE sensitive = 1 AND encrypted = 0",
            [],
            |row| row.get(0),
        )
        .expect("count");
    assert_eq!(unsealed, 0);
    own.unlock_with_password(mine).expect("its own");
    assert_eq!(vault_code(&own).as_deref(), Some(SECRET));
}

/// The same for a plain Import, whose sensitive items the library's own key opens.
#[test]
fn a_lock_during_an_imports_write_holds() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    on_database(r.data.path(), "DELETE FROM items WHERE sensitive = 1");
    assert_eq!(vault_code(&r.ctl), None);
    let Begun::Job(job) = r.ctl.begin_apply_import(&ImportSource::Snipdeck(file)) else {
        panic!("a job");
    };
    let ArchiveEnd::Again(write) = r.ctl.finish_archive(job.run()) else {
        panic!("the write");
    };
    r.ctl.lock_now();
    let end = r.ctl.finish_archive(write.run());
    assert!(matches!(end, ArchiveEnd::Imported(true)), "{end:?}");
    assert!(r.ctl.library_locked() && !r.ctl.store().is_unlocked());
    let (back, unsealed): (i64, i64) =
        rusqlite::Connection::open(r.data.path().join("snipdeck.db"))
            .expect("open")
            .query_row(
                "SELECT count(*), coalesce(sum(encrypted = 0), 0) FROM items WHERE sensitive = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("count");
    assert!(back > 0);
    assert_eq!(unsealed, 0);
    r.ctl.unlock_with_password(password()).expect("unlock");
    assert_eq!(vault_code(&r.ctl).as_deref(), Some(SECRET));
}

/// An item of the backup that the user has deleted since does not stand in for one that is lost.
#[test]
fn a_deleted_item_that_comes_back_does_not_hide_a_lost_one() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let old = (r.ctl.store().all_items().expect("items").iter())
        .find(|i| i.sensitive)
        .expect("one")
        .id;
    r.ctl.open_new_item(Origin::Main);
    let v = r.ctl.item_editor_view().expect("editor");
    r.ctl.item_editor_save(&EditorInput {
        sensitive: true,
        title: "Lost".into(),
        content: "only here".into(),
        ..v.fields
    });
    let lost = (r.ctl.store().all_items().expect("items").iter())
        .find(|i| i.title == "Lost")
        .expect("the new item")
        .id;
    on_database(
        r.data.path(),
        &format!(
            "DELETE FROM items WHERE id = x'{}'",
            old.as_uuid().as_simple()
        ),
    );
    damage(r.data.path(), lost);
    assert!(r.ctl.rebuild_from_backup(r.data.path(), &file));
    assert_eq!(rebuilt_left_out(&r.ctl), (None, 1));
}

/// The backup brings an older version of a secret back: the notice does not pass over that the
/// newest one is lost.
#[test]
fn an_older_version_from_the_backup_does_not_hide_a_lost_newer_one() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    damage(r.data.path(), r.id);
    on_database(
        r.data.path(),
        "UPDATE items SET updated_at = updated_at + 5000 WHERE sensitive = 1",
    );
    assert!(r.ctl.rebuild_from_backup(r.data.path(), &file));
    let back = vault_code(&r.ctl);
    assert_eq!(back.as_deref(), Some(SECRET), "the backup's version");
    assert_eq!(rebuilt_left_out(&r.ctl), (None, 1));
}

/// A library that cannot be read cannot say what it held: the notice says so instead of
/// reporting that nothing is missing.
#[test]
fn a_rebuild_of_an_unreadable_library_does_not_claim_that_all_is_back() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    on_database(
        r.data.path(),
        "PRAGMA ignore_check_constraints = 1;
         UPDATE items SET kind = 'hologram' WHERE sensitive = 1;",
    );
    assert!(r.ctl.store().all_items().is_err(), "unreadable");
    assert!(r.ctl.rebuild_from_backup(r.data.path(), &file));
    assert!(matches!(
        toast(&r.ctl),
        ToastMessage::DatabaseRebuilt {
            unreadable: true,
            ..
        }
    ));
}

/// Setting a password while a backup's prompt is open ends that prompt: the next unlock is the
/// library's own.
#[test]
fn setting_a_password_ends_a_backups_prompt() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let (mut own, _dir) = own_library(&r.provider, &r.clock);
    assert!(!own.restore_backup(&file));
    assert!(own.unlock_is_for_backup());
    let mine = support::pw("marble");
    own.set_master_password(mine, mine).expect("set");
    assert!(!own.unlock_is_for_backup() && !own.unlock_prompt_open());
    own.lock_now();
    own.unlock_with_password(mine).expect("its own password");
    assert!(own.store().is_unlocked());
}

/// The prompt was left: the preview says what the restore will leave out, and the restore does.
#[test]
fn after_leaving_the_prompt_the_preview_and_the_restore_agree() {
    let mut r = with_password();
    let (file, _kept) = backup_of(&mut r);
    let count = sensitive(&r.ctl);
    let (mut own, _dir) = own_library(&r.provider, &r.clock);
    assert!(!own.restore_backup(&file));
    own.cancel_unlock();
    assert_eq!(
        preview(&mut own, &file).left_out,
        Some(out(count, LeftOutWhy::NoPassword))
    );
    assert!(own.restore_backup(&file));
    assert_eq!(
        restored_left_out(&own),
        Some(out(count, LeftOutWhy::NoPassword))
    );
}
