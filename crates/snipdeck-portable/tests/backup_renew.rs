//! Today's backup is renewed when the library changed since it was written, and nothing fuller is
//! ever lost to it (SPEC §5.7a).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::*;
use jiff::Zoned;
use jiff::civil::date;
use jiff::tz::{Offset, TimeZone};
use snipdeck_core::{Format, Formats, Item, ItemKind, ListId, Placement};
use snipdeck_portable::backup::{
    BackupOutcome, file_name, list_backups, newest_readable, run_if_due, run_manual,
};
use snipdeck_portable::{
    BoardLayout, Depth, ImportOptions, check_archive_path, import_archive_path,
};
use snipdeck_store::crypto::{KdfParams, KeyRing, MemoryKeyProvider};
use snipdeck_store::{BlobStore, ItemRepo, Store, TrashRepo, Trashable};

fn clock(d: i8, h: i8, min: i8) -> Zoned {
    date(2026, 11, d)
        .at(h, min, 0, 0)
        .to_zoned(TimeZone::fixed(Offset::from_hours(2).unwrap()))
        .unwrap()
}

struct Rig {
    data: tempfile::TempDir,
    folder: tempfile::TempDir,
    store: Store,
    list: ListId,
}

/// A library on disk with `items` text items.
fn rig(items: usize) -> Rig {
    let data = tempfile::tempdir().unwrap();
    let mut store = Store::open(data.path()).unwrap();
    let b = board(&mut store, "Work");
    let l = list(&mut store, b.id, "Replies").id;
    for n in 0..items {
        text_item(&mut store, l, &format!("Item {n}"), &format!("text {n}"));
    }
    Rig {
        data,
        folder: tempfile::tempdir().unwrap(),
        store,
        list: l,
    }
}

impl Rig {
    fn add(&mut self, title: &str) -> Item {
        text_item(&mut self.store, self.list, title, title)
    }
    fn run(&self, now: &Zoned) -> BackupOutcome {
        run_if_due(&self.store, self.folder.path(), now, 7, None).unwrap()
    }
    fn trash(&mut self, item: &Item) {
        self.store
            .trash(Trashable::Item(item.id), at(1_800_000_000))
            .unwrap();
    }
    fn names(&self) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(self.folder.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        out.sort();
        out
    }
}

fn items_in(path: &Path) -> usize {
    check_archive_path(path, Depth::Everything).unwrap().items
}

/// The file written, and the fuller one set aside for it.
fn renewed(out: BackupOutcome) -> (PathBuf, Option<PathBuf>) {
    match out {
        BackupOutcome::Created {
            path,
            renewed: true,
            parked,
            ..
        } => (path, parked),
        other => panic!("today's file is renewed: {other:?}"),
    }
}

fn not_due(out: &BackupOutcome) {
    assert!(matches!(out, BackupOutcome::NotDue { .. }), "{out:?}");
}

#[test]
fn what_is_added_on_the_first_day_is_in_a_backup_that_day() {
    let mut r = rig(5);
    r.run(&clock(10, 9, 0));
    for t in ["One", "Two", "Three"] {
        r.add(t);
    }
    let (path, parked) = renewed(r.run(&clock(10, 9, 30)));
    assert_eq!((items_in(&path), parked), (8, None));
    assert_eq!(r.names().len(), 1, "still one file a day");
    // The database is lost; a new library in its place finds and restores all eight.
    let fresh = tempfile::tempdir().unwrap();
    let mut store = Store::open(fresh.path()).unwrap();
    let options = ImportOptions {
        layout: BoardLayout::KeepBoards,
        ..ImportOptions::default()
    };
    import_archive_path(&mut store, &path, at(1_800_000_000), &options).unwrap();
    assert_eq!(store.all_items().unwrap().len(), 8);
}

#[test]
fn a_second_change_the_same_day_is_in_it_too_and_no_change_writes_nothing() {
    let mut r = rig(2);
    r.run(&clock(10, 9, 0));
    r.add("One");
    renewed(r.run(&clock(10, 10, 0)));
    let item = r.add("Two");
    let (path, _) = renewed(r.run(&clock(10, 11, 0)));
    let bytes = fs::read(&path).unwrap();
    not_due(&r.run(&clock(10, 17, 0)));
    // Using a snippet is not a change worth a new copy.
    r.store.record_use(item.id, at(1_800_000_000)).unwrap();
    not_due(&r.run(&clock(10, 23, 0)));
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn a_mass_delete_sets_the_fuller_file_aside_once() {
    let mut r = rig(0);
    let items: Vec<Item> = (0..8).map(|n| r.add(&format!("Item {n}"))).collect();
    r.run(&clock(10, 9, 0));
    for item in &items[..6] {
        r.trash(item);
    }
    let out = r.run(&clock(10, 15, 0));
    let BackupOutcome::Created {
        suspect, pruned, ..
    } = &out
    else {
        panic!("{out:?}")
    };
    assert_eq!(suspect.map(|s| (s.was, s.now)), Some((8, 2)));
    assert_eq!(*pruned, Vec::<PathBuf>::new());
    let (path, parked) = renewed(out);
    assert_eq!(items_in(&path), 2);
    assert_eq!(items_in(&parked.expect("kept beside it")), 8);
    r.add("New");
    let (_, parked) = renewed(r.run(&clock(10, 21, 0)));
    assert_eq!(parked, None, "only the loss itself sets a file aside");
    assert_eq!(r.names().len(), 2);
    // The next day compares with the newest copy, so the same loss is not reported again.
    let next = r.run(&clock(11, 9, 0));
    assert!(matches!(next, BackupOutcome::Created { suspect: None, .. }));
}

#[test]
fn what_was_in_a_backup_today_stays_in_one_and_one_file_set_aside_is_enough() {
    let mut r = rig(4);
    let (a, b, c) = (r.add("A"), r.add("B"), r.add("C"));
    r.run(&clock(10, 9, 0));
    // Deleted, and then the Trash emptied: the day's first file still has all three.
    r.trash(&a);
    let (_, parked) = renewed(r.run(&clock(10, 10, 0)));
    let parked = parked.unwrap();
    assert_eq!(items_in(&parked), 7);
    assert!(parked.to_str().unwrap().contains("-20261110-090000-kept_"));
    r.trash(&b);
    r.store.purge_entry(Trashable::Item(b.id)).unwrap();
    assert_eq!(renewed(r.run(&clock(10, 11, 0))).1, None, "it has B too");
    // Written and deleted between two runs of the same day: no earlier file has it.
    let short_lived = r.add("D");
    r.run(&clock(10, 12, 0));
    r.trash(&short_lived);
    assert!(renewed(r.run(&clock(10, 13, 0))).1.is_some());
    // The next day, yesterday's file is enough.
    r.run(&clock(11, 9, 0));
    r.trash(&c);
    assert_eq!(renewed(r.run(&clock(11, 10, 0))).1, None);
}

#[test]
fn an_older_version_of_an_item_does_not_push_out_the_newer_one() {
    let mut r = rig(2);
    let mut item = r.add("Letter");
    item.updated_at = at(1_700_000_000);
    r.store
        .update_item(&item, Some(&text_formats("today's text")))
        .unwrap();
    r.run(&clock(10, 9, 0));
    // An older database is put back: the same items, with an older text.
    item.updated_at = at(1_600_000_000);
    r.store
        .update_item(&item, Some(&text_formats("last week's text")))
        .unwrap();
    let (_, parked) = renewed(r.run(&clock(10, 10, 0)));
    assert_eq!(items_in(&parked.expect("the newer text is kept")), 3);
}

#[test]
fn files_set_aside_never_push_out_the_users_own_backups() {
    let mut r = rig(2);
    let id = r.store.library_id().unwrap();
    for hour in 1..=10 {
        run_manual(&r.store, r.folder.path(), &clock(9, hour, 0), None).unwrap();
    }
    for minute in 10..22 {
        let name = format!("snipdeck-backup-20261109-12{minute}00-kept_{id}.snipdeck");
        fs::write(r.folder.path().join(name), b"x").unwrap();
    }
    r.add("New");
    let count = |r: &Rig| {
        let files = list_backups(r.folder.path()).unwrap();
        let kept = files.iter().filter(|f| f.kept).count();
        (files.iter().filter(|f| f.manual).count() - kept, kept)
    };
    // They stay for as long as their day's file would, which is not longer than seven days.
    for day in 10..=16 {
        r.run(&clock(day, 9, 0));
        assert_eq!(count(&r), (10, if day < 16 { 12 } else { 0 }), "{day}");
    }
}

/// The app backs up through a second connection, on a worker.
#[test]
fn a_second_connection_writes_and_renews_under_the_librarys_id() {
    let mut r = rig(2);
    let read = Store::open_reader(r.data.path(), None).unwrap();
    assert_eq!(read.library_id(), None, "it makes no id");
    let id = r.store.library_id().unwrap();
    assert_eq!(read.library_id(), Some(id.clone()));
    let run = |h| run_if_due(&read, r.folder.path(), &clock(10, h, 0), 7, None).unwrap();
    run(9);
    text_item(&mut r.store, r.list, "New", "new");
    let (path, _) = renewed(run(10));
    assert!(path.to_str().unwrap().contains(&id));
    let summary = check_archive_path(&path, Depth::Everything).unwrap();
    assert_eq!((summary.items, summary.library_id), (3, Some(id)));
}

#[test]
fn a_rebuilt_library_and_one_with_all_new_items_are_still_the_same_one() {
    // A restore gives every item, list and board a new id.
    let old = rig(3);
    let id = old.store.library_id().unwrap();
    let BackupOutcome::Created { path, .. } = old.run(&clock(10, 9, 0)) else {
        panic!()
    };
    let mut r = rig(0);
    fs::write(r.data.path().join("library.id"), &id).unwrap();
    let options = ImportOptions {
        layout: BoardLayout::KeepBoards,
        ..ImportOptions::default()
    };
    import_archive_path(&mut r.store, &path, at(1_800_000_000), &options).unwrap();
    r.folder = old.folder;
    r.add("After the rebuild");
    for now in [clock(10, 16, 0), clock(11, 9, 0)] {
        r.run(&now);
        let (_, summary) = newest_readable(r.folder.path(), Some(&id)).unwrap();
        assert_eq!(summary.items, 4);
    }

    // The examples deleted, only one's own items left: that is the backup to go back to.
    let mut r = rig(0);
    let example = r.add("Example");
    r.run(&clock(10, 9, 0));
    r.trash(&example);
    r.add("Mine 1");
    r.add("Mine 2");
    r.run(&clock(10, 9, 30));
    let id = r.store.library_id();
    let (_, summary) = newest_readable(r.folder.path(), id.as_deref()).unwrap();
    assert_eq!(summary.items, 2);
}

/// No id to be had for a moment: nobody's backups are deleted.
#[test]
fn an_id_that_cannot_be_read_is_not_made_anew_and_prunes_no_owned_file() {
    let r = rig(2);
    let path = r.data.path().join("library.id");
    for day in 1..=3 {
        r.run(&clock(day, 9, 0));
    }
    let read = Store::open_reader(r.data.path(), None).unwrap();
    fs::remove_file(&path).unwrap();
    // A folder in its place: there, and not readable.
    fs::create_dir(&path).unwrap();
    assert_eq!((r.store.library_id(), read.library_id()), (None, None));
    run_if_due(&read, r.folder.path(), &clock(4, 9, 0), 1, None).unwrap();
    assert_eq!(r.names().len(), 4);
}

#[test]
fn a_new_library_in_the_folder_of_a_damaged_one_is_not_what_a_rebuild_takes() {
    for next in [clock(10, 15, 0), clock(13, 9, 0)] {
        let old = rig(3);
        let id = old.store.library_id().unwrap();
        old.run(&clock(10, 9, 0));
        // Dropped after the store: Windows deletes no folder with an open file in it.
        let dir = tempfile::tempdir().unwrap();
        let mut fresh = Store::open(dir.path()).unwrap();
        fs::write(dir.path().join("library.id"), &id).unwrap();
        let b = board(&mut fresh, "Starter");
        let l = list(&mut fresh, b.id, "Examples").id;
        for n in 0..4 {
            text_item(&mut fresh, l, &format!("Example {n}"), "text");
        }
        let folder = old.folder.path();
        // Keeping one file does not cost the old library its last one.
        run_if_due(&fresh, folder, &next, 1, None).unwrap();
        let (_, summary) = newest_readable(folder, Some(&id)).unwrap();
        assert_eq!(summary.items, 3, "{next}");
    }
}

#[test]
fn an_empty_library_never_takes_the_place_of_a_small_one() {
    let mut r = rig(0);
    let item = r.add("Only");
    r.run(&clock(10, 9, 0));
    r.trash(&item);
    let (path, parked) = renewed(r.run(&clock(10, 10, 0)));
    assert_eq!((items_in(&path), items_in(&parked.unwrap())), (0, 1));
}

#[test]
fn an_item_whose_attachment_was_lost_stays_in_the_older_file() {
    let mut r = rig(2);
    let pic = Item::new(r.list, "Screenshot".to_owned(), ItemKind::Image, at(12));
    let png = r.store.put(noise(80_000, 7)).unwrap();
    r.store
        .insert_item(
            &pic,
            &Formats::new(vec![Format::Png(png)]).unwrap(),
            Placement::Last,
        )
        .unwrap();
    r.run(&clock(10, 9, 0));
    remove_blobs(r.data.path());
    r.add("New");
    let (path, parked) = renewed(r.run(&clock(10, 10, 0)));
    assert_eq!((items_in(&path), items_in(&parked.unwrap())), (3, 3));
    // Still unreadable, and nothing else changed: the same content is not written again.
    let bytes = fs::read(&path).unwrap();
    let block = block_writes(&path);
    not_due(&r.run(&clock(10, 16, 0)));
    fs::remove_dir(block).unwrap();
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(r.names().len(), 2);
}

/// A folder with the partial file's name: any attempt to write a new copy fails.
fn block_writes(path: &Path) -> PathBuf {
    let part = PathBuf::from(format!("{}.part", path.display()));
    fs::create_dir(&part).unwrap();
    part
}

fn remove_blobs(dir: &Path) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            remove_blobs(&path);
        } else if path.components().any(|c| c.as_os_str() == "blobs") {
            fs::remove_file(path).unwrap();
        }
    }
}

#[test]
fn only_a_file_this_library_wrote_is_replaced() {
    let mut r = rig(2);
    let id = r.store.library_id().unwrap();
    // Another library's file, under this library's name.
    let other = rig(9);
    let BackupOutcome::Created { path: theirs, .. } = other.run(&clock(10, 8, 0)) else {
        panic!()
    };
    let mine = r
        .folder
        .path()
        .join(format!("snipdeck-backup-20261110_{id}.snipdeck"));
    fs::copy(&theirs, &mine).unwrap();
    let bytes = fs::read(&mine).unwrap();
    r.add("New");
    not_due(&r.run(&clock(10, 9, 0)));
    assert_eq!(fs::read(&mine).unwrap(), bytes);

    // A plain name from before the id: kept, and a file of its own is written beside it.
    let r = rig(3);
    let plain = r.folder.path().join(file_name(date(2026, 11, 10)));
    fs::copy(&theirs, &plain).unwrap();
    let out = r.run(&clock(10, 9, 0));
    assert!(matches!(out, BackupOutcome::Created { renewed: false, .. }));
    assert_eq!(fs::read(&plain).unwrap(), fs::read(&theirs).unwrap());
    assert_eq!(r.names().len(), 2);
}

#[test]
fn a_renewal_that_cannot_be_written_leaves_the_file_as_it_was() {
    let mut r = rig(3);
    let BackupOutcome::Created { path, .. } = r.run(&clock(10, 9, 0)) else {
        panic!()
    };
    let bytes = fs::read(&path).unwrap();
    // The partial file cannot be made: a folder has its name.
    let part = block_writes(&path);
    r.add("New");
    run_if_due(&r.store, r.folder.path(), &clock(10, 10, 0), 7, None).unwrap_err();
    assert_eq!(fs::read(&path).unwrap(), bytes);
    fs::remove_dir(&part).unwrap();
    renewed(r.run(&clock(10, 11, 0)));
}

#[test]
fn a_clock_set_back_does_not_replace_a_newer_file() {
    let mut r = rig(3);
    r.run(&clock(10, 20, 0));
    r.add("New");
    not_due(&r.run(&clock(10, 9, 0)));
    renewed(r.run(&clock(10, 21, 0)));
}

#[test]
fn two_midnights_are_two_files_and_the_first_day_is_left_alone() {
    let mut r = rig(3);
    r.run(&clock(10, 23, 50));
    r.add("New");
    let first = list_backups(r.folder.path()).unwrap()[0].path.clone();
    let bytes = fs::read(&first).unwrap();
    assert!(matches!(
        r.run(&clock(11, 0, 5)),
        BackupOutcome::Created { renewed: false, .. }
    ));
    r.add("Newer");
    assert!(matches!(
        r.run(&clock(12, 0, 5)),
        BackupOutcome::Created { renewed: false, .. }
    ));
    assert_eq!(fs::read(&first).unwrap(), bytes);
    assert_eq!(r.names().len(), 3);
}

#[test]
fn a_library_is_young_until_it_has_two_daily_backups() {
    let r = rig(3);
    let young = |out: &BackupOutcome| match out {
        BackupOutcome::Created { young, .. } | BackupOutcome::NotDue { young, .. } => *young,
    };
    assert!(young(&r.run(&clock(10, 9, 0))));
    assert!(young(&r.run(&clock(10, 10, 0))));
    run_manual(&r.store, r.folder.path(), &clock(10, 11, 0), None).unwrap();
    assert!(young(&r.run(&clock(10, 12, 0))), "a manual one is no day");
    assert!(!young(&r.run(&clock(11, 9, 0))));
}

#[test]
fn a_rebuild_takes_the_copy_made_last_not_the_one_named_last() {
    let mut r = rig(3);
    r.run(&clock(10, 8, 0));
    run_manual(&r.store, r.folder.path(), &clock(10, 9, 0), None).unwrap();
    r.add("New");
    let (path, _) = renewed(r.run(&clock(10, 15, 0)));
    let id = r.store.library_id();
    let (found, summary) = newest_readable(r.folder.path(), id.as_deref()).unwrap();
    assert_eq!((found.path, summary.items), (path, 4));
}

#[test]
fn a_locked_library_is_renewed_with_its_secrets_sealed_and_unlocking_is_no_change() {
    let provider = MemoryKeyProvider::new().unwrap();
    let ring =
        KeyRing::new(&provider).with_kdf_params(KdfParams::insecure_for_tests(64, 1, 1).unwrap());
    let mut r = rig(1);
    r.store.create_key_ring(&ring, Some("a password")).unwrap();
    let mut secret = Item::new(r.list, "Card".to_owned(), ItemKind::Text, at(1));
    secret.sensitive = true;
    r.store
        .insert_item(&secret, &text_formats("hidden"), Placement::Last)
        .unwrap();
    let run = |r: &Rig, h| {
        run_if_due(
            &r.store,
            r.folder.path(),
            &clock(10, h, 0),
            7,
            r.store.data_key(),
        )
        .unwrap()
    };
    let BackupOutcome::Created { path, .. } = run(&r, 9) else {
        panic!()
    };
    let block = block_writes(&path);
    not_due(&run(&r, 10));
    r.store.lock_key_ring();
    not_due(&run(&r, 11));
    fs::remove_dir(block).unwrap();
    r.add("New");
    let (path, parked) = renewed(run(&r, 12));
    assert_eq!((items_in(&path), parked), (3, None));

    // A new password seals the key anew: a backup has to open with the one in use.
    r.store.unlock_key_ring(&ring, Some("a password")).unwrap();
    r.store
        .change_master_password(&ring, Some("a password"), Some("another one"))
        .unwrap();
    renewed(run(&r, 13));
    not_due(&run(&r, 14));
}

#[test]
fn a_sensitive_item_whose_attachment_was_lost_stays_in_the_older_file() {
    let provider = MemoryKeyProvider::new().unwrap();
    let ring =
        KeyRing::new(&provider).with_kdf_params(KdfParams::insecure_for_tests(64, 1, 1).unwrap());
    let mut r = rig(4);
    r.store.create_key_ring(&ring, None).unwrap();
    let mut pic = Item::new(r.list, "Passport".to_owned(), ItemKind::Image, at(12));
    pic.sensitive = true;
    let png = r.store.put_sensitive(noise(80_000, 7)).unwrap();
    r.store
        .insert_item(
            &pic,
            &Formats::new(vec![Format::Png(png)]).unwrap(),
            Placement::Last,
        )
        .unwrap();
    let run = |r: &Rig, h| {
        run_if_due(
            &r.store,
            r.folder.path(),
            &clock(10, h, 0),
            7,
            r.store.data_key(),
        )
        .unwrap()
    };
    run(&r, 9);
    remove_blobs(r.data.path());
    r.add("New");
    let (_, parked) = renewed(run(&r, 10));
    assert_eq!(items_in(&parked.expect("the fuller file is kept")), 5);
}

/// The first start after the update that brought the id finds the library damaged.
#[test]
fn a_backup_from_before_the_id_is_offered_over_that_of_a_new_library() {
    let old = rig(3);
    fs::create_dir(old.data.path().join("library.id")).unwrap();
    old.run(&clock(10, 9, 0));
    assert_eq!(old.names(), ["snipdeck-backup-20261110.snipdeck"]);
    let mut fresh = Store::open(old.data.path().join("new")).unwrap();
    let b = board(&mut fresh, "Starter");
    let l = list(&mut fresh, b.id, "Examples").id;
    text_item(&mut fresh, l, "Example", "text");
    let folder = old.folder.path();
    let made = run_if_due(&fresh, folder, &clock(10, 9, 5), 1, None).unwrap();
    let BackupOutcome::Created { prune_held, .. } = made else {
        panic!()
    };
    assert!(prune_held);
    let id = fresh.library_id();
    let (_, summary) = newest_readable(folder, id.as_deref()).unwrap();
    assert_eq!(summary.items, 3);
}
