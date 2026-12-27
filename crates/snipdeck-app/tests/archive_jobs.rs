//! Backup and export run as jobs a worker can carry: the job opens its own read connection to the
//! open library, a second request is refused while one is going, and the daily backup reaches the
//! scheduler through `Started` and `backup_finished`. Over temporary folders and a frozen clock.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a failure is a failed test"
)]

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use snipdeck_app::{
    archive_job::{self, Inline, Threads},
    controller::{ArchiveEnd, Begun, Controller, MainAction, Services, spawn_archive},
    demo,
    failure::Cause,
    host::{FakeTargets, FixedClock},
    item_editor::{EditorInput, Origin},
    main_window::Section,
    maintenance::{BackupResult, Maintenance},
    settings::Settings,
    toast::ToastMessage,
};
use snipdeck_core::{Placement, Timestamp};
use snipdeck_platform::testing::{FakeClipboard, FakeKeyboard, FakeTiming};
use snipdeck_store::{BlobStore, BoardRepo, ItemRepo, ListRepo, Store};

#[path = "support/mod.rs"]
mod support;
use support::on_ui_thread;

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;

fn now() -> Timestamp {
    "2026-10-17T10:30:00Z".parse().expect("timestamp")
}

fn start(dir: &std::path::Path) -> Ctl {
    start_at(dir, &FixedClock::new(now()))
}

fn start_at(dir: &std::path::Path, clock: &FixedClock) -> Ctl {
    let mut store = Store::open(dir).expect("store");
    demo::seed(&mut store, now()).expect("seed");
    Controller::new(
        store,
        Services {
            clipboard: FakeClipboard::default(),
            keyboard: FakeKeyboard::default(),
            timing: FakeTiming::default(),
        },
        Box::new(FakeTargets::new(Some(demo::target()))),
        Box::new(clock.clone()),
        Settings::default(),
    )
    .expect("controller")
}

fn job(begun: Begun) -> snipdeck_app::archive_job::ArchiveJob {
    match begun {
        Begun::Job(job) => job,
        other => panic!("an on-disk library hands out a job, got {other:?}"),
    }
}

#[test]
fn an_open_library_hands_the_backup_to_a_worker_and_a_second_request_waits() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    assert!(!ctl.archive_busy());

    let backup = job(ctl.begin_backup_now(dir.path()));
    assert!(ctl.archive_busy());
    assert!(matches!(ctl.begin_backup_now(dir.path()), Begun::Refused));
    let out = tempfile::tempdir().expect("out");
    assert!(matches!(ctl.begin_export(out.path()), Begun::Refused));

    // The worker's half: no borrow of the controller, its own connection.
    let done = backup.run();
    assert!(matches!(
        ctl.finish_archive(done),
        ArchiveEnd::BackupNow(true)
    ));
    assert!(!ctl.archive_busy());
    assert_eq!(
        snipdeck_portable::backup::list_backups(&snipdeck_portable::backup::backups_dir(
            dir.path()
        ))
        .expect("list")
        .len(),
        1
    );
}

#[test]
fn the_store_builds_copy_goes_to_documents_for_the_daily_and_the_manual_backup_and_is_pruned() {
    let dir = tempfile::tempdir().expect("dir");
    let docs = tempfile::tempdir().expect("docs");
    let copies = docs.path().join("Snipdeck backups");
    let mut ctl = start(dir.path());
    ctl.set_backup_copy_folder(Some(copies.clone()));
    let names = |folder: &std::path::Path| {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    };

    // The scheduled one, at the fixed "now".
    let zoned = now().to_zoned(jiff::tz::TimeZone::system());
    let daily = job(ctl.begin_daily_backup(dir.path(), &zoned).expect("begun"));
    ctl.finish_archive(daily.run());
    let today = names(&copies);
    assert_eq!(today.len(), 1, "the daily backup is copied too: {today:?}");
    assert_eq!(
        today,
        names(&snipdeck_portable::backup::backups_dir(dir.path()))
    );

    // "Back up now" writes a file of its own and copies that one: today's daily copy stays, and
    // the manual file is beside it, named like the one in the backups folder.
    let now_job = job(ctl.begin_backup_now(dir.path()));
    assert!(matches!(
        ctl.finish_archive(now_job.run()),
        ArchiveEnd::BackupNow(true)
    ));
    let both = names(&copies);
    assert_eq!(both.len(), 2, "the daily copy and the manual one: {both:?}");
    assert!(
        both.contains(&today[0]),
        "today's daily copy is not replaced"
    );
    assert_eq!(
        both,
        names(&snipdeck_portable::backup::backups_dir(dir.path()))
    );

    // Old copies beyond the kept count go: keep is 7, so plant 8 older daily ones. The manual
    // copy is not a daily one and stays.
    let id = ctl.library_id().expect("id");
    for day in 1..=8 {
        std::fs::write(
            copies.join(format!("snipdeck-backup-202610{day:02}_{id}.snipdeck")),
            "old",
        )
        .expect("plant");
    }
    let again = job(ctl.begin_daily_backup(dir.path(), &zoned).expect("begun"));
    ctl.finish_archive(again.run());
    let now_job = job(ctl.begin_backup_now(dir.path()));
    ctl.finish_archive(now_job.run());
    let kept = names(&copies);
    let daily: Vec<_> = kept.iter().filter(|n| n.len() == today[0].len()).collect();
    assert_eq!(
        daily.len(),
        7,
        "daily copies pruned to the retention: {kept:?}"
    );
    assert!(kept.contains(&today[0]), "today's copy stays");
    assert_eq!(
        kept.len(),
        8,
        "the manual copy is kept beside them: {kept:?}"
    );
}

#[test]
fn nothing_is_copied_without_a_folder() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let backup = job(ctl.begin_backup_now(dir.path()));
    ctl.finish_archive(backup.run());
    assert!(!dir.path().join("Snipdeck backups").exists());
}

fn add_item(ctl: &mut Ctl, title: &str) {
    ctl.open_new_item(Origin::Panel);
    let v = ctl.item_editor_view().expect("editor");
    ctl.item_editor_save(&EditorInput {
        title: title.to_owned(),
        content: "written after the export began".to_owned(),
        ..v.fields.clone()
    });
    assert!(!ctl.item_editor_open());
}

fn titles(path: &std::path::Path) -> Vec<String> {
    let other = tempfile::tempdir().expect("other");
    let mut store = Store::open(other.path()).expect("store");
    snipdeck_portable::import_archive_path(
        &mut store,
        path,
        now(),
        &snipdeck_portable::ImportOptions::default(),
    )
    .expect("import");
    store
        .all_items()
        .expect("items")
        .into_iter()
        .map(|i| i.title)
        .collect()
}

#[test]
fn an_export_cut_on_a_worker_holds_the_library_as_it_was_when_it_began() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    // An export leaves the sensitive items out.
    let before = ctl
        .store()
        .all_items()
        .expect("items")
        .iter()
        .filter(|i| !i.sensitive)
        .count();
    assert!(before > 0);
    let out = tempfile::tempdir().expect("out");

    let export = job(ctl.begin_export(out.path()));
    // The library changes between the begin and the worker's run.
    add_item(&mut ctl, "Written after the export began");
    let ArchiveEnd::Exported(Some(file)) = ctl.finish_archive(export.run()) else {
        panic!("the export is written");
    };
    assert!(file.starts_with(out.path()));
    assert!(file.metadata().expect("file").len() > 0);

    let written = titles(&file);
    assert_eq!(written.len(), before, "the library as it was at the begin");
    assert!(
        !written
            .iter()
            .any(|t| t == "Written after the export began")
    );
    assert!(
        ctl.store()
            .all_items()
            .expect("items")
            .iter()
            .any(|i| i.title == "Written after the export began"),
        "the live library kept the new item"
    );
}

#[test]
fn replacing_an_items_big_content_while_a_backup_runs_does_not_break_it() {
    let dir = tempfile::tempdir().expect("dir");
    let mut store = Store::open(dir.path()).expect("store");
    demo::seed(&mut store, now()).expect("seed");
    let list = store
        .lists(store.boards().expect("boards")[0].id)
        .expect("lists")[0]
        .id;
    let content = store
        .put(vec![b'x'; snipdeck_core::INLINE_LIMIT + 1])
        .expect("blob");
    let item =
        snipdeck_core::Item::new(list, "Big".to_owned(), snipdeck_core::ItemKind::Text, now());
    let formats =
        snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(content)]).expect("formats");
    store
        .insert_item(&item, &formats, Placement::Last)
        .expect("item");
    let mut ctl = Controller::new(
        store,
        Services {
            clipboard: FakeClipboard::default(),
            keyboard: FakeKeyboard::default(),
            timing: FakeTiming::default(),
        },
        Box::new(FakeTargets::new(Some(demo::target()))),
        Box::new(FixedClock::new(now())),
        Settings::default(),
    )
    .expect("controller");

    let out = tempfile::tempdir().expect("out");
    let export = job(ctl.begin_export(out.path()));
    // The item is deleted for good: its blob file is orphaned, and used to be deleted at once,
    // under the worker's snapshot.
    let screen = ctl.main_screen();
    let at = screen
        .rows
        .iter()
        .position(|r| r.title == "Big")
        .expect("the item is listed");
    ctl.main_action(MainAction::Delete, at);
    ctl.main_empty_trash();
    assert_eq!(
        walk_files(&dir.path().join("blobs")),
        1,
        "held for the worker"
    );
    let ArchiveEnd::Exported(Some(file)) = ctl.finish_archive(export.run()) else {
        panic!("the export reads the blob it began with");
    };
    assert!(titles(&file).iter().any(|t| t == "Big"));
    // The hold is over: the orphaned file is gone.
    assert_eq!(
        walk_files(&dir.path().join("blobs")),
        0,
        "no blob file is left"
    );
}

fn walk_files(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).map_or(0, |d| {
        d.flatten()
            .map(|e| {
                if e.path().is_dir() {
                    walk_files(&e.path())
                } else {
                    1
                }
            })
            .sum()
    })
}

#[test]
fn a_second_request_while_one_runs_says_so_and_the_daily_backup_defers_as_busy() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let running = job(ctl.begin_backup_now(dir.path()));
    assert!(ctl.archive_busy());

    assert!(matches!(ctl.begin_backup_now(dir.path()), Begun::Refused));
    assert_eq!(
        ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::ArchiveBusy)
    );
    let out = tempfile::tempdir().expect("out");
    assert!(matches!(ctl.begin_export(out.path()), Begun::Refused));

    let now_zoned = now().to_zoned(jiff::tz::TimeZone::UTC);
    let err = ctl
        .begin_daily_backup(dir.path(), &now_zoned)
        .expect_err("deferred behind the running backup");
    assert_eq!(err.cause, Cause::Busy);
    assert!(err.detail.contains("another backup or export"), "{err}");

    ctl.finish_archive(running.run());
    assert!(!ctl.archive_busy());
}

#[test]
fn the_daily_backup_through_spawn_backup_updates_the_scheduler() {
    let dir = tempfile::tempdir().expect("dir");
    let ctl = Rc::new(RefCell::new(start(dir.path())));
    let maintenance = Rc::new(RefCell::new(Maintenance::new(
        dir.path(),
        Box::new(FixedClock::new(now())),
    )));
    let job = {
        let mut c = ctl.borrow_mut();
        let mut m = maintenance.borrow_mut();
        snipdeck_app::maintenance::run(&mut m, &mut c)
            .backup
            .expect("a job")
    };
    snipdeck_app::maintenance::spawn_backup(job, &maintenance, &ctl);
    // The inline offload has finished it: the scheduler noted the backup and the controller is free.
    assert!(!ctl.borrow().archive_busy());
    assert!(dir.path().join("maintenance.json").exists());
    assert_eq!(
        snipdeck_portable::backup::list_backups(&snipdeck_portable::backup::backups_dir(
            dir.path()
        ))
        .expect("list")
        .len(),
        1
    );
}

#[test]
fn the_threads_offload_hands_the_outcome_back_on_the_event_loop() {
    on_ui_thread(|| {
        archive_job::set_offload(Rc::new(Threads));
        let dir = tempfile::tempdir().expect("dir");
        let ctl = Rc::new(RefCell::new(start(dir.path())));
        let begun = ctl.borrow_mut().begin_backup_now(dir.path());
        let result = Rc::new(Cell::new(None));
        let seen = Rc::clone(&result);
        spawn_archive(&ctl, begun, move |end| {
            seen.set(Some(matches!(end, ArchiveEnd::BackupNow(true))));
            let _ = slint::quit_event_loop();
        });
        assert!(ctl.borrow().archive_busy(), "busy until the loop delivers");
        slint::run_event_loop().expect("loop");
        assert_eq!(result.get(), Some(true));
        assert!(!ctl.borrow().archive_busy());
        archive_job::set_offload(Rc::new(Inline));
    });
}

#[test]
fn the_daily_backup_goes_to_a_worker_and_the_scheduler_waits_for_it() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let clock = FixedClock::new(now());
    let mut m = Maintenance::new(dir.path(), Box::new(clock.clone()));

    let ran = snipdeck_app::maintenance::run(&mut m, &mut ctl);
    let backup = ran.backup.expect("the daily backup is a job");
    assert!(ctl.archive_busy());

    // A tick while it runs starts nothing else.
    let again = snipdeck_app::maintenance::run(&mut m, &mut ctl);
    assert!(again.backup.is_none());

    let ArchiveEnd::Daily(result) = ctl.finish_archive(backup.run()) else {
        panic!("a daily end");
    };
    let outcomes = m.backup_finished(result.map(BackupResult::from));
    assert_eq!(outcomes.len(), 1, "one BackupCreated");
    assert!(dir.path().join("maintenance.json").exists());
    assert_eq!(
        snipdeck_portable::backup::list_backups(&snipdeck_portable::backup::backups_dir(
            dir.path()
        ))
        .expect("list")
        .len(),
        1
    );
}

#[test]
fn quitting_mid_export_removes_only_the_part_file_of_that_export() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let out = tempfile::tempdir().expect("out");
    let export = job(ctl.begin_export(out.path()));
    let target = export.path().expect("an export path").to_path_buf();
    let mut part = target.clone().into_os_string();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    std::fs::write(&part, b"half").expect("part");
    let other = out.path().join("someone-elses.snipdeck.part");
    std::fs::write(&other, b"not ours").expect("other");

    ctl.abandon_unfinished_archive();
    assert!(!part.exists(), "this export's leftover is removed");
    assert!(other.exists(), "another .part is left alone");
}

/// A folder of text files, one per entry of `texts`.
fn notes(dir: &std::path::Path, texts: &[&str]) -> snipdeck_app::controller::ImportSource {
    let folder = dir.join("notes");
    std::fs::create_dir_all(&folder).expect("folder");
    for (i, text) in texts.iter().enumerate() {
        std::fs::write(folder.join(format!("n{i}.txt")), text).expect("note");
    }
    snipdeck_app::controller::ImportSource::Folder(folder)
}

fn item_count(ctl: &Ctl) -> usize {
    ctl.store().all_items().expect("items").len()
}

/// Runs `job` and every job that follows it (an import's read is followed by its write), each
/// as a worker would, and gives the end of the step.
fn finish(ctl: &mut Ctl, job: archive_job::ArchiveJob) -> ArchiveEnd {
    match ctl.finish_archive(job.run()) {
        ArchiveEnd::Again(next) => finish(ctl, next),
        end => end,
    }
}

/// The write job an import's read ends in: nothing is written by the call that returns it.
fn write_job(ctl: &mut Ctl, read: archive_job::ArchiveJob) -> archive_job::ArchiveJob {
    match ctl.finish_archive(read.run()) {
        ArchiveEnd::Again(write) => write,
        other => panic!("an on-disk library hands the write to a worker, got {other:?}"),
    }
}

/// Moves the first item of the deck to the Trash and opens the Trash.
fn trash_one(ctl: &mut Ctl) {
    ctl.main_action(MainAction::Delete, 0);
    ctl.main_open(Section::Trash);
    assert_eq!(ctl.main_screen().counts.trash, 1);
}

/// A permanent delete during an import's write is not a failure to restart over, which would
/// abandon the import: it says the library is busy.
#[test]
fn deleting_for_good_during_an_import_says_the_library_is_busy() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["alpha text"]);
    trash_one(&mut ctl);
    let read = job(ctl.begin_apply_import(&source));
    let write = write_job(&mut ctl, read);

    ctl.main_action(MainAction::DeleteForever, 0);
    assert_eq!(
        toast(&ctl),
        Some(ToastMessage::ArchiveBusy),
        "delete forever"
    );
    ctl.main_empty_trash();
    assert_eq!(toast(&ctl), Some(ToastMessage::ArchiveBusy), "empty trash");
    finish(&mut ctl, write);
    assert_eq!(ctl.main_screen().counts.trash, 1, "nothing was removed");
}

/// The automatic clear-out waits for the write to be over, and stays due.
#[test]
fn the_trash_clear_out_waits_while_an_import_is_written() {
    let dir = tempfile::tempdir().expect("dir");
    let clock = FixedClock::new(now());
    let ctl = Rc::new(RefCell::new(start_at(dir.path(), &clock)));
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["alpha text"]);
    let m = Rc::new(RefCell::new(Maintenance::new(
        dir.path(),
        Box::new(clock.clone()),
    )));
    trash_one(&mut ctl.borrow_mut());
    // Past the entry's days in the Trash.
    let later = now().as_second() + 31 * 86_400;
    clock.set(Timestamp::from_second(later).expect("a time"));
    let read = job(ctl.borrow_mut().begin_apply_import(&source));
    let write = write_job(&mut ctl.borrow_mut(), read);

    let said = toast(&ctl.borrow());
    assert!(tick(&m, &ctl).is_none());
    assert_eq!(m.borrow().state().last_purge, None, "stays due");
    assert_eq!(toast(&ctl.borrow()), said, "nothing failed");

    finish(&mut ctl.borrow_mut(), write);
    if let Some(job) = tick(&m, &ctl) {
        snipdeck_app::maintenance::spawn_backup(job, &m, &ctl);
    }
    assert_eq!(m.borrow().state().last_purge, Some(later));
    assert_eq!(ctl.borrow_mut().main_screen().counts.trash, 0);
}

/// Makes the database refuse the insert that would bring it to `at` items: a write that fails
/// part-way, after the rows before it went in.
fn fail_at_item(dir: &std::path::Path, at: usize) {
    let db = rusqlite::Connection::open(dir.join("snipdeck.db")).expect("db");
    db.execute_batch(&format!(
        "CREATE TRIGGER a3_2_fault AFTER INSERT ON items \
         WHEN (SELECT count(*) FROM items) >= {at} \
         BEGIN SELECT RAISE(ABORT, 'injected fault'); END;"
    ))
    .expect("trigger");
}

fn clear_fault(dir: &std::path::Path) {
    let db = rusqlite::Connection::open(dir.join("snipdeck.db")).expect("db");
    db.execute_batch("DROP TRIGGER a3_2_fault;").expect("drop");
}

fn list_count(ctl: &Ctl) -> usize {
    let store = ctl.store();
    store
        .boards()
        .expect("boards")
        .iter()
        .map(|b| store.lists(b.id).expect("lists").len())
        .sum()
}

fn toast(ctl: &Ctl) -> Option<ToastMessage> {
    ctl.view().toast.map(|t| t.message)
}

/// A3-2: the write of an import is a job for a worker. The call that ends the read returns
/// with nothing written; until the write's outcome is applied the library reads as it was and
/// refuses edits; afterwards one Undo takes the import back.
#[test]
fn an_import_is_written_by_a_worker_while_the_library_reads_on_and_refuses_edits() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["alpha text", "beta text"]);
    let before = item_count(&ctl);

    let read = job(ctl.begin_apply_import(&source));
    let write = write_job(&mut ctl, read);
    assert_eq!(write.op(), archive_job::ArchiveOp::Apply);
    assert_eq!(item_count(&ctl), before, "the UI thread wrote nothing");
    assert!(ctl.archive_busy());
    assert_eq!(ctl.archive_busy_op(), 3, "the Import button stays busy");
    assert!(ctl.store().writes_paused());
    assert!(matches!(ctl.begin_apply_import(&source), Begun::Refused));

    // An edit meanwhile is refused at once and changes nothing.
    ctl.open_new_item(Origin::Panel);
    let v = ctl.item_editor_view().expect("editor");
    ctl.item_editor_save(&EditorInput {
        title: "typed during the write".to_owned(),
        content: "typed during the write".to_owned(),
        ..v.fields.clone()
    });
    assert_eq!(item_count(&ctl), before, "the edit was refused");
    assert!(ctl.item_editor_open(), "what was typed stays in the editor");
    assert_eq!(toast(&ctl), Some(ToastMessage::ArchiveBusy));
    ctl.toast_dismiss();

    // The worker: another thread, its own connection, beside the open library.
    let done = std::thread::spawn(move || write.run())
        .join()
        .expect("worker");
    assert!(ctl.store().writes_paused(), "until the outcome is applied");
    assert!(matches!(
        ctl.finish_archive(done),
        ArchiveEnd::Imported(true)
    ));
    assert_eq!(toast(&ctl), Some(ToastMessage::Imported { items: 2 }));
    assert_eq!(item_count(&ctl), before + 2);
    assert!(!ctl.archive_busy());
    assert!(!ctl.store().writes_paused());

    // One Undo removes exactly what the import added.
    ctl.undo();
    assert_eq!(item_count(&ctl), before);
}

#[test]
fn a_write_that_fails_part_way_leaves_the_library_as_it_was() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["one text", "two text", "three text"]);
    let before = item_count(&ctl);
    let boards = ctl.store().boards().expect("boards").len();
    let lists = list_count(&ctl);

    let read = job(ctl.begin_apply_import(&source));
    let write = write_job(&mut ctl, read);
    // The second of the three new items is refused: the board, the list and the first item
    // have gone in by then.
    fail_at_item(dir.path(), before + 2);
    assert!(matches!(
        ctl.finish_archive(write.run()),
        ArchiveEnd::Imported(false)
    ));
    assert!(matches!(toast(&ctl), Some(ToastMessage::ImportFailed(_))));
    assert_eq!(item_count(&ctl), before, "no item of the import stays");
    assert_eq!(ctl.store().boards().expect("boards").len(), boards);
    assert_eq!(list_count(&ctl), lists);
    assert!(!ctl.archive_busy());

    // The library is editable again, and Undo has no import to take back.
    clear_fault(dir.path());
    add_item(&mut ctl, "typed afterwards");
    assert_eq!(item_count(&ctl), before + 1);
    ctl.undo();
    assert_eq!(
        item_count(&ctl),
        before,
        "Undo took the typed item, nothing else"
    );
    // The same import then goes through whole.
    let again = job(ctl.begin_apply_import(&source));
    assert!(matches!(
        finish(&mut ctl, again),
        ArchiveEnd::Imported(true)
    ));
    assert_eq!(item_count(&ctl), before + 3);
}

#[test]
fn a_worker_that_stops_before_it_commits_leaves_the_library_as_it_was_and_editable() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["one text", "two text"]);
    let before = item_count(&ctl);

    let read = job(ctl.begin_apply_import(&source));
    let write = write_job(&mut ctl, read);
    // No thread could be started, or the work panicked: the job never ran to its commit.
    drop(write);
    assert!(matches!(
        ctl.finish_archive(archive_job::ArchiveDone::failed(
            archive_job::ArchiveOp::Apply
        )),
        ArchiveEnd::Imported(false)
    ));
    assert!(matches!(toast(&ctl), Some(ToastMessage::ImportFailed(_))));
    assert_eq!(item_count(&ctl), before);
    assert!(!ctl.archive_busy());
    add_item(&mut ctl, "typed afterwards");
    assert_eq!(item_count(&ctl), before + 1);
}

#[test]
fn quitting_while_an_import_is_being_written_keeps_all_of_it_or_none() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["one text", "two text"]);
    let before = item_count(&ctl);

    let read = job(ctl.begin_apply_import(&source));
    let write = write_job(&mut ctl, read);
    ctl.abandon_unfinished_archive();
    drop(ctl);
    // Never run: nothing. (Run to its commit after the controller is gone: all of it.)
    drop(write);
    let store = Store::open(dir.path()).expect("reopen");
    assert_eq!(store.all_items().expect("items").len(), before);
}

#[test]
fn an_import_reads_on_a_worker_previews_the_same_as_it_adds_and_a_second_start_waits() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["alpha text", "beta text"]);
    let before = item_count(&ctl);

    let preview = job(ctl.begin_import_preview(&source));
    assert!(ctl.archive_busy());
    assert!(matches!(ctl.begin_apply_import(&source), Begun::Refused));
    let ArchiveEnd::ImportPreview(Ok(preview)) = ctl.finish_archive(preview.run()) else {
        panic!("a preview");
    };
    assert_eq!(preview.items, 2);
    assert_eq!(item_count(&ctl), before, "a preview writes nothing");

    let apply = job(ctl.begin_apply_import(&source));
    assert!(matches!(
        finish(&mut ctl, apply),
        ArchiveEnd::Imported(true)
    ));
    assert_eq!(item_count(&ctl), before + preview.items);
    assert!(!ctl.archive_busy());
}

/// A preview whose library changed while the file was read asks again, and again on a worker:
/// reading what the library holds hashes its files, which would freeze the window.
#[test]
fn a_preview_of_a_library_edited_meanwhile_is_worked_out_again_on_a_worker() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["written after the export began", "beta text"]);

    let preview = job(ctl.begin_import_preview(&source));
    let done = preview.run();
    add_item(&mut ctl, "typed meanwhile");
    let ArchiveEnd::Again(again) = ctl.finish_archive(done) else {
        panic!("read again on a worker");
    };
    assert!(ctl.archive_busy());
    // Edited once more: the second answer is shown all the same, never a third read.
    let done = again.run();
    ctl.open_new_item(Origin::Panel);
    let v = ctl.item_editor_view().expect("editor");
    ctl.item_editor_save(&EditorInput {
        title: "another".to_owned(),
        content: "and one more".to_owned(),
        ..v.fields.clone()
    });
    assert!(!ctl.item_editor_open());
    let ArchiveEnd::ImportPreview(Ok(preview)) = ctl.finish_archive(done) else {
        panic!("a preview");
    };
    assert_eq!((preview.items, preview.duplicates), (1, 1));
    assert!(!ctl.archive_busy());
}

#[test]
fn an_item_made_between_the_read_and_the_apply_is_still_skipped_as_a_duplicate() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let source = notes(
        src.path(),
        &["written after the export began", "something else"],
    );
    let before = item_count(&ctl);

    let apply = job(ctl.begin_apply_import(&source));
    // Typed while the worker reads: the file's first text is now in the library.
    add_item(&mut ctl, "typed meanwhile");
    assert!(matches!(
        finish(&mut ctl, apply),
        ArchiveEnd::Imported(true)
    ));
    assert_eq!(
        item_count(&ctl),
        before + 1 + 1,
        "the typed one and one new"
    );
}

#[test]
fn a_corrupt_source_fails_and_leaves_the_library_untouched() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let file = src.path().join("broken.snipdeck");
    std::fs::write(&file, b"this is not an archive").expect("file");
    let source = snipdeck_app::controller::ImportSource::Snipdeck(file.clone());
    let before = item_count(&ctl);

    let apply = job(ctl.begin_apply_import(&source));
    assert!(matches!(
        ctl.finish_archive(apply.run()),
        ArchiveEnd::Imported(false)
    ));
    assert_eq!(item_count(&ctl), before);
    let restore = job(ctl.begin_restore_backup(&file));
    assert!(matches!(
        ctl.finish_archive(restore.run()),
        ArchiveEnd::Imported(false)
    ));
    assert_eq!(item_count(&ctl), before);
    assert!(!ctl.archive_busy());
}

#[test]
fn quitting_while_a_source_is_being_read_writes_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["one", "two"]);
    let before = item_count(&ctl);

    let apply = job(ctl.begin_apply_import(&source));
    ctl.abandon_unfinished_archive();
    drop(ctl);
    // The worker finishes after the controller is gone: nobody applies it.
    let _done = apply.run();
    let store = Store::open(dir.path()).expect("reopen");
    assert_eq!(store.all_items().expect("items").len(), before);
}

/// A tick of the scheduler on `ctl`, its jobs not yet run.
fn tick(m: &Rc<RefCell<Maintenance>>, ctl: &Rc<RefCell<Ctl>>) -> Option<archive_job::ArchiveJob> {
    snipdeck_app::maintenance::run(&mut m.borrow_mut(), &mut ctl.borrow_mut()).backup
}

fn scheduler(dir: &std::path::Path) -> Rc<RefCell<Maintenance>> {
    Rc::new(RefCell::new(Maintenance::new(
        dir,
        Box::new(FixedClock::new(now())),
    )))
}

#[test]
fn the_weekly_check_runs_on_a_worker_and_is_noted_when_it_comes_back() {
    let dir = tempfile::tempdir().expect("dir");
    let ctl = Rc::new(RefCell::new(start(dir.path())));
    let m = scheduler(dir.path());

    let jobs = tick(&m, &ctl).expect("jobs");
    assert_eq!(
        m.borrow().state().last_integrity,
        None,
        "nothing was checked on the calling thread"
    );
    assert!(
        tick(&m, &ctl).is_none(),
        "a tick meanwhile starts no second one"
    );
    snipdeck_app::maintenance::spawn_backup(jobs, &m, &ctl);
    assert_eq!(m.borrow().state().last_integrity, Some(now().as_second()));
    assert!(!ctl.borrow().archive_busy());
    assert_eq!(toast(&ctl.borrow()), None, "a healthy library says nothing");
}

#[test]
fn the_check_on_a_worker_still_reports_a_damaged_search_index() {
    let dir = tempfile::tempdir().expect("dir");
    let ctl = Rc::new(RefCell::new(start(dir.path())));
    rusqlite::Connection::open(dir.path().join("snipdeck.db"))
        .expect("raw")
        .execute("UPDATE item_fts_data SET block = x'0000' WHERE id > 10", [])
        .expect("damage");
    let m = scheduler(dir.path());

    let jobs = tick(&m, &ctl).expect("jobs");
    snipdeck_app::maintenance::spawn_backup(jobs, &m, &ctl);
    assert_eq!(toast(&ctl.borrow()), Some(ToastMessage::LibraryProblem));
}

/// The backup of the same tick holds blob release, so a sweep then would delete nothing: it
/// stays due instead of being noted as done.
#[test]
fn a_blob_sweep_held_by_the_backup_stays_due() {
    let dir = tempfile::tempdir().expect("dir");
    let ctl = Rc::new(RefCell::new(start(dir.path())));
    let m = scheduler(dir.path());

    let jobs = tick(&m, &ctl).expect("the backup");
    assert_eq!(m.borrow().state().last_gc, None, "nothing was swept");
    snipdeck_app::maintenance::spawn_backup(jobs, &m, &ctl);
    if let Some(check) = tick(&m, &ctl) {
        snipdeck_app::maintenance::spawn_backup(check, &m, &ctl);
    }
    assert_eq!(m.borrow().state().last_gc, Some(now().as_second()));
}

/// Ticks more than 6 h apart each start a backup, which holds the sweep: it runs when the
/// backup is done, once a day.
#[test]
fn the_blob_sweep_runs_when_the_backup_of_its_tick_is_done() {
    const SEVEN_HOURS: i64 = 7 * 3600;
    let dir = tempfile::tempdir().expect("dir");
    let clock = FixedClock::new(now());
    let ctl = Rc::new(RefCell::new(start_at(dir.path(), &clock)));
    let m = Rc::new(RefCell::new(Maintenance::new(
        dir.path(),
        Box::new(clock.clone()),
    )));

    let mut swept = Vec::new();
    for n in 0..9 {
        let at = now().as_second() + n * SEVEN_HOURS;
        clock.set(Timestamp::from_second(at).expect("a time"));
        let jobs = tick(&m, &ctl).expect("the backup is due at every tick");
        snipdeck_app::maintenance::spawn_backup(jobs, &m, &ctl);
        let last = m.borrow().state().last_gc.expect("swept by now");
        swept.push((last - now().as_second()) / SEVEN_HOURS);
    }
    assert_eq!(swept, [0, 0, 0, 0, 4, 4, 4, 4, 8]);
}

/// The check must not start beside an import (or a rebuild) that is being read or written: it
/// stays due and runs at a later tick.
#[test]
fn the_weekly_check_stays_due_while_an_import_runs() {
    let dir = tempfile::tempdir().expect("dir");
    let ctl = Rc::new(RefCell::new(start(dir.path())));
    let src = tempfile::tempdir().expect("src");
    let source = notes(src.path(), &["alpha text"]);
    let m = scheduler(dir.path());

    let read = job(ctl.borrow_mut().begin_apply_import(&source));
    assert!(tick(&m, &ctl).is_none(), "no check beside the read");
    let write = write_job(&mut ctl.borrow_mut(), read);
    assert!(tick(&m, &ctl).is_none(), "no check beside the write");
    assert_eq!(m.borrow().state().last_integrity, None);

    finish(&mut ctl.borrow_mut(), write);
    let jobs = tick(&m, &ctl).expect("the check is still due");
    snipdeck_app::maintenance::spawn_backup(jobs, &m, &ctl);
    assert_eq!(m.borrow().state().last_integrity, Some(now().as_second()));
}

#[test]
fn a_rebuild_waits_while_the_library_is_being_checked() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let check = ctl.begin_integrity_check().expect("an on-disk library");
    // The check is not an archive the user started: the backup buttons stay usable.
    assert!(!ctl.archive_busy());
    assert!(matches!(
        ctl.begin_rebuild_from_backup(dir.path(), &dir.path().join("none.snipdeck")),
        Begun::Refused
    ));
    assert_eq!(toast(&ctl), Some(ToastMessage::LibraryBeingChecked));
    assert_eq!(ctl.finish_integrity_check(check.run()), Ok(Vec::new()));
}

#[test]
fn a_library_being_checked_is_not_erased() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let check = ctl.begin_integrity_check().expect("an on-disk library");
    assert!(!ctl.erase_library(dir.path(), true));
    // Nothing was touched, so it must not read as a half-done erase.
    assert_eq!(toast(&ctl), Some(ToastMessage::LibraryBeingChecked));
    assert_eq!(ctl.finish_integrity_check(check.run()), Ok(Vec::new()));
}

#[test]
fn a_library_is_not_erased_while_an_import_runs() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = start(dir.path());
    let src = tempfile::tempdir().expect("src");
    let read = job(ctl.begin_apply_import(&notes(src.path(), &["alpha text"])));
    let before = item_count(&ctl);
    assert!(!ctl.erase_library(dir.path(), true));
    assert_eq!(toast(&ctl), Some(ToastMessage::ArchiveBusy));
    assert_eq!(item_count(&ctl), before, "nothing was touched");
    assert!(matches!(finish(&mut ctl, read), ArchiveEnd::Imported(true)));
}

#[test]
fn the_log_is_emptied_when_the_check_that_held_it_up_comes_back() {
    let dir = tempfile::tempdir().expect("dir");
    let clock = FixedClock::new(now());
    let mut ctl = start_at(dir.path(), &clock);
    let wal = || std::fs::metadata(dir.path().join("snipdeck.db-wal")).map_or(0, |m| m.len());
    ctl.main_action(MainAction::Delete, 0);
    let check = ctl.begin_integrity_check().expect("an on-disk library");
    // Past the Trash's days: the purge removes plaintext while the check reads.
    clock.set("2026-11-17T10:31:00Z".parse().expect("timestamp"));
    assert_eq!(ctl.purge_expired_trash().expect("purge"), 1);
    assert!(wal() > 0, "the check's snapshot still needs the log");
    ctl.finish_integrity_check(check.run()).expect("checked");
    assert_eq!(wal(), 0);
}

#[test]
fn copies_set_aside_and_another_librarys_copies_take_no_place_in_the_copy_folder() {
    let (from, to) = (
        tempfile::tempdir().expect("from"),
        tempfile::tempdir().expect("to"),
    );
    let (mine, other) = ("0123456789abcdef", "fedcba9876543210");
    let put = |name: String| std::fs::write(to.path().join(name), b"x").expect("copy");
    for day in 10..13 {
        put(format!("snipdeck-backup-202611{day}_{other}.snipdeck"));
    }
    put(format!("snipdeck-backup-20261109_{mine}.snipdeck"));
    for second in 10..20 {
        put(format!(
            "snipdeck-backup-20261109-0900{second}_{mine}.snipdeck"
        ));
        put(format!(
            "snipdeck-backup-20261109-0900{second}-kept_{mine}.snipdeck"
        ));
    }
    put(format!("snipdeck-backup-20261110_{mine}.snipdeck"));
    put(format!(
        "snipdeck-backup-20261108-090000-kept_{mine}.snipdeck"
    ));
    let file = from.path().join(format!(
        "snipdeck-backup-20261112-090000-kept_{mine}.snipdeck"
    ));
    std::fs::write(&file, b"new").expect("file");
    let report = snipdeck_app::store_data::copy_out(
        &snipdeck_app::store_data::RealFs,
        &file,
        to.path(),
        2,
        jiff::civil::date(2026, 11, 12),
    )
    .expect("copied");
    assert_eq!(
        report.pruned, 1,
        "only the one set aside before the two days kept"
    );
    let left = snipdeck_portable::backup::list_backups(to.path()).expect("list");
    assert_eq!(left.iter().filter(|f| f.manual && !f.kept).count(), 10);
    assert_eq!(left.iter().filter(|f| !f.manual).count(), 5);
    assert_eq!(std::fs::read(report.copied).expect("copy"), b"new");
}

#[test]
fn a_file_set_aside_that_was_not_copied_goes_before_todays_goes_over_its_copy() {
    let dir = tempfile::tempdir().expect("dir");
    let docs = tempfile::tempdir().expect("docs");
    let mut ctl = start(dir.path());
    ctl.set_backup_copy_folder(Some(docs.path().to_path_buf()));
    let run = |ctl: &mut Ctl, hour: i64| {
        let then = now() + jiff::SignedDuration::from_hours(hour);
        let zoned = then.to_zoned(jiff::tz::TimeZone::UTC);
        let daily = job(ctl.begin_daily_backup(dir.path(), &zoned).expect("begun"));
        ctl.finish_archive(daily.run());
    };
    let kept = |folder: &std::path::Path| {
        let files = snipdeck_portable::backup::list_backups(folder).expect("list");
        files.into_iter().filter(|f| f.kept).collect::<Vec<_>>()
    };
    run(&mut ctl, 0);
    ctl.main_action(MainAction::Delete, 0);
    run(&mut ctl, 1);
    let copied = kept(docs.path());
    assert_eq!(copied.len(), 1);
    // As if that copy had failed: the next renewal sets nothing aside, and copies it all the same.
    std::fs::remove_file(&copied[0].path).expect("removed");
    ctl.main_action(MainAction::Delete, 0);
    run(&mut ctl, 2);
    assert_eq!(kept(docs.path()).len(), 1);
}

#[test]
fn a_backup_without_an_id_deletes_no_librarys_copies() {
    let (from, to) = (
        tempfile::tempdir().expect("from"),
        tempfile::tempdir().expect("to"),
    );
    for owner in ["0123456789abcdef", "fedcba9876543210"] {
        for day in 10..13 {
            let name = format!("snipdeck-backup-202611{day}_{owner}.snipdeck");
            std::fs::write(to.path().join(name), b"x").expect("copy");
        }
    }
    let file = from.path().join("snipdeck-backup-20261112.snipdeck");
    std::fs::write(&file, b"new").expect("file");
    let report = snipdeck_app::store_data::copy_out(
        &snipdeck_app::store_data::RealFs,
        &file,
        to.path(),
        1,
        jiff::civil::date(2026, 11, 12),
    )
    .expect("copied");
    assert_eq!(report.pruned, 0);
}

#[test]
fn a_renewal_prunes_no_daily_copies() {
    let dir = tempfile::tempdir().expect("dir");
    let docs = tempfile::tempdir().expect("docs");
    let mut ctl = start(dir.path());
    ctl.set_backup_copy_folder(Some(docs.path().to_path_buf()));
    let _ = ctl.set_backups_keep(1, dir.path());
    let zoned = |hour: i64| {
        (now() + jiff::SignedDuration::from_hours(hour)).to_zoned(jiff::tz::TimeZone::UTC)
    };
    let daily = job(ctl
        .begin_daily_backup(dir.path(), &zoned(0))
        .expect("begun"));
    ctl.finish_archive(daily.run());
    let older = docs.path().join(format!(
        "snipdeck-backup-20200101_{}.snipdeck",
        ctl.library_id().expect("id")
    ));
    std::fs::write(&older, b"x").expect("older");
    ctl.main_action(MainAction::Delete, 0);
    let renewal = job(ctl
        .begin_daily_backup(dir.path(), &zoned(1))
        .expect("begun"));
    ctl.finish_archive(renewal.run());
    assert!(older.exists(), "after a renewal");
}
