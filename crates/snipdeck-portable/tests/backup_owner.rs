//! Two libraries that share one backup folder (audit 3, M4): each backup carries the id of its
//! library, and "today's backup exists", the shrink check and retention look at one library's
//! files only. Backups from before the id (no id in the name or the manifest) still count as the
//! library's own.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use std::fs;
use std::path::Path;

use common::*;
use jiff::Zoned;
use jiff::civil::date;
use jiff::tz::{Offset, TimeZone};
use snipdeck_portable::backup::{
    BackupOutcome, apply_retention, list_backups, parse_backup_name, run_if_due, run_manual,
};
use snipdeck_portable::{Depth, check_archive_path};
use snipdeck_store::Store;

fn day(d: i8) -> Zoned {
    date(2026, 11, d)
        .at(8, 0, 0, 0)
        .to_zoned(TimeZone::fixed(Offset::from_hours(2).unwrap()))
        .unwrap()
}

/// A library in its own folder, with `boards` boards.
fn library(boards: usize) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path()).unwrap();
    for n in 0..boards {
        board(&mut s, &format!("Board {n}"));
    }
    (dir, s)
}

fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    out.sort();
    out
}

fn created(out: BackupOutcome) -> std::path::PathBuf {
    match out {
        BackupOutcome::Created { path, .. } => path,
        other @ BackupOutcome::NotDue { .. } => panic!("a backup is made: {other:?}"),
    }
}

#[test]
fn a_new_backup_records_the_library_id_in_its_name_and_manifest() {
    let (_keep, s) = library(1);
    let id = s.library_id().unwrap();
    let backups = tempfile::tempdir().unwrap();
    let path = created(run_if_due(&s, backups.path(), &day(10), 7, None).unwrap());
    assert!(
        path.ends_with(format!("snipdeck-backup-20261110_{id}.snipdeck")),
        "{path:?}"
    );
    let summary = check_archive_path(&path, Depth::Counts).unwrap();
    assert_eq!(summary.library_id.as_deref(), Some(id.as_str()));
    let listed = list_backups(backups.path()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].owner.as_deref(), Some(id.as_str()));
    assert!(!listed[0].is_foreign_to(Some(&id)));
    assert!(listed[0].is_foreign_to(Some("0123456789abcdef")));
    let manual = created(run_manual(&s, backups.path(), &day(10), None).unwrap());
    assert!(
        manual.ends_with(format!("snipdeck-backup-20261110-080000_{id}.snipdeck")),
        "{manual:?}"
    );
    assert_eq!(
        parse_backup_name(manual.file_name().unwrap().to_str().unwrap())
            .unwrap()
            .1,
        Some((8, 0, 0))
    );
}

#[test]
fn the_second_library_of_the_day_still_gets_its_backup() {
    let (_a_dir, a) = library(1);
    let (_b_dir, b) = library(2);
    let shared = tempfile::tempdir().unwrap();
    created(run_if_due(&a, shared.path(), &day(10), 7, None).unwrap());
    // The other PC's file is valid and from today, and is not this library's backup.
    created(run_if_due(&b, shared.path(), &day(10), 7, None).unwrap());
    assert_eq!(names(shared.path()).len(), 2);
    // Each now finds its own.
    assert!(matches!(
        run_if_due(&a, shared.path(), &day(10), 7, None).unwrap(),
        BackupOutcome::NotDue { .. }
    ));
    assert!(matches!(
        run_if_due(&b, shared.path(), &day(10), 7, None).unwrap(),
        BackupOutcome::NotDue { .. }
    ));
}

#[test]
fn retention_and_the_shrink_check_leave_the_other_librarys_files_alone() {
    let (_a_dir, a) = library(5);
    let (_b_dir, b) = library(1);
    let shared = tempfile::tempdir().unwrap();
    for d in 1..=3 {
        created(run_if_due(&a, shared.path(), &day(d), 7, None).unwrap());
    }
    // B keeps one daily backup: A's three are not B's to delete, nor to compare with.
    let first = run_if_due(&b, shared.path(), &day(4), 1, None).unwrap();
    let BackupOutcome::Created {
        suspect, pruned, ..
    } = first
    else {
        panic!("a backup is made")
    };
    assert!(suspect.is_none(), "one board against five is not a shrink");
    assert!(pruned.is_empty(), "{pruned:?}");
    assert_eq!(names(shared.path()).len(), 4);
    let removed = apply_retention(
        shared.path(),
        1,
        day(10).date(),
        Some(b.library_id().unwrap().as_str()),
    );
    assert!(removed.removed.is_empty(), "{removed:?}");
    assert_eq!(names(shared.path()).len(), 4);
}

#[test]
fn a_backup_from_before_the_id_counts_as_the_librarys_own() {
    let shared = tempfile::tempdir().unwrap();
    // An in-memory library has no id: its backup has the old, plain name and no id in it.
    let old = sample_store();
    let legacy = created(run_if_due(&old, shared.path(), &day(10), 7, None).unwrap());
    assert!(
        legacy.ends_with("snipdeck-backup-20261110.snipdeck"),
        "{legacy:?}"
    );
    let summary = check_archive_path(&legacy, Depth::Counts).unwrap();
    assert_eq!(summary.library_id, None);
    assert!(!list_backups(shared.path()).unwrap()[0].is_foreign_to(Some("0123456789abcdef")));
    // The same library after an upgrade finds today's old file and does not write a second.
    let (_dir, mut upgraded) = library(1);
    let scratch = tempfile::tempdir().unwrap();
    let same = created(run_if_due(&upgraded, scratch.path(), &day(10), 7, None).unwrap());
    fs::copy(same, &legacy).unwrap();
    assert!(matches!(
        run_if_due(&upgraded, shared.path(), &day(10), 7, None).unwrap(),
        BackupOutcome::NotDue { .. }
    ));
    assert_eq!(names(shared.path()).len(), 1);
    // Once it changed, the old file no longer holds everything: a second one is written beside it.
    let bytes = fs::read(&legacy).unwrap();
    board(&mut upgraded, "New");
    let own = created(run_if_due(&upgraded, shared.path(), &day(10), 7, None).unwrap());
    assert_ne!(own, legacy);
    assert_eq!(fs::read(&legacy).unwrap(), bytes);
}

#[test]
fn newest_readable_skips_a_damaged_newer_backup() {
    let (_dir, s) = library(2);
    let folder = tempfile::tempdir().unwrap();
    let old = created(run_manual(&s, folder.path(), &day(1), None).unwrap());
    let newer = folder.path().join("snipdeck-backup-20261105.snipdeck");
    fs::write(&newer, b"not an archive").unwrap();
    let (file, summary) = snipdeck_portable::backup::newest_readable(folder.path(), None).unwrap();
    assert_eq!(file.path, old);
    assert_eq!(summary.boards, 2);
}

#[test]
fn a_new_install_with_another_id_still_finds_the_kept_backups_for_a_rebuild() {
    let (_dir, s) = library(2);
    let folder = tempfile::tempdir().unwrap();
    let made = created(run_manual(&s, folder.path(), &day(1), None).unwrap());
    let owner = list_backups(folder.path()).unwrap()[0].owner.clone();
    assert_eq!(made, list_backups(folder.path()).unwrap()[0].path);
    // A new install's own id differs from the one the file carries.
    let new_id = Some("ffffffffffffffff");
    assert_ne!(
        owner.as_deref(),
        new_id,
        "the file carries the old library's id"
    );
    assert!(snipdeck_portable::backup::newest_readable(folder.path(), new_id).is_none());
    let (file, _) =
        snipdeck_portable::backup::newest_readable_or_other(folder.path(), new_id).unwrap();
    assert_eq!(
        file.path, made,
        "a rebuild falls back to another library's backup"
    );
}
