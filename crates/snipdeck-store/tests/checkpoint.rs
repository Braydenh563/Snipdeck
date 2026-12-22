//! Folding the write-ahead log while another connection reads a snapshot (a backup, the
//! integrity check): the write must not wait for that reader, and the log is emptied once the
//! reader is gone.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use std::{
    path::Path,
    time::{Duration, Instant},
};

use common::*;
use snipdeck_core::ItemId;
use snipdeck_store::{ItemRepo, RecentContent, RecentRepo, Store, TrashRepo, Trashable};

const SECRET: &str = "log-secret-91c4";

fn wal_len(dir: &Path) -> u64 {
    std::fs::metadata(dir.join("snipdeck.db-wal")).map_or(0, |m| m.len())
}

fn held_reader(dir: &Path) -> Store {
    let reader = Store::open_reader(dir, None).unwrap();
    reader.begin_snapshot().unwrap();
    reader
}

/// Runs `write` with a reader holding its snapshot: it returns at once, the log keeps the
/// frames, and the next fold after the reader is gone empties it.
fn folds_later(write: fn(&mut Store, ItemId, i64)) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path()).unwrap();
    let b = board(&mut s, "b");
    let l = list(&mut s, b.id, "l");
    let it = item(&mut s, l.id, "t", SECRET);
    let recent = s
        .add_recent(RecentContent::text(SECRET), None, at(1))
        .unwrap();

    let reader = held_reader(dir.path());
    let start = Instant::now();
    write(&mut s, it.id, recent);
    let took = start.elapsed();
    // The connection's busy timeout is 5 s; waiting for the reader would use all of it.
    assert!(took < Duration::from_secs(4), "waited {took:?}");
    assert!(wal_len(dir.path()) > 0, "the reader still needs the log");

    drop(reader);
    s.checkpoint_if_owed();
    assert_eq!(wal_len(dir.path()), 0, "folded once the reader is gone");
}

#[test]
fn deleting_a_recent_entry_does_not_wait_for_a_reader() {
    folds_later(|s, _, id| s.delete_recent(id).unwrap());
}

#[test]
fn clearing_recent_does_not_wait_for_a_reader() {
    folds_later(|s, _, _| {
        s.clear_recent().unwrap();
    });
}

#[test]
fn deleting_for_good_does_not_wait_for_a_reader() {
    folds_later(|s, id, _| {
        s.trash(Trashable::Item(id), at(2)).unwrap();
        assert_eq!(s.purge(at(3)).unwrap(), 1);
    });
}

#[test]
fn marking_an_item_sensitive_does_not_wait_for_a_reader() {
    folds_later(|s, id, _| {
        let mut it = s.item(id).unwrap();
        it.sensitive = true;
        it.preview.clear();
        s.update_item(&it, None).unwrap();
    });
}

#[test]
fn a_write_after_the_wait_still_waits_for_another_writer() {
    // The 5 s busy timeout is back: a second writer's short transaction is waited out.
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path()).unwrap();
    let id = s
        .add_recent(RecentContent::text(SECRET), None, at(1))
        .unwrap();
    let reader = held_reader(dir.path());
    s.delete_recent(id).unwrap();
    drop(reader);

    let other = rusqlite::Connection::open(dir.path().join("snipdeck.db")).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        other.execute_batch("COMMIT").unwrap();
    });
    s.add_recent(RecentContent::text("b"), None, at(2)).unwrap();
    release.join().unwrap();
}

#[test]
fn opening_folds_a_log_left_by_a_quit_while_a_reader_was_reading() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path()).unwrap();
    let b = board(&mut s, "b");
    let l = list(&mut s, b.id, "l");
    let it = item(&mut s, l.id, "t", SECRET);
    let reader = held_reader(dir.path());
    s.trash(Trashable::Item(it.id), at(2)).unwrap();
    assert_eq!(s.purge(at(3)).unwrap(), 1);
    // The app quits first, then the worker: neither folds the log.
    drop(s);
    drop(reader);
    assert!(wal_len(dir.path()) > 0, "the case needs a log left behind");

    let _s = Store::open(dir.path()).unwrap();
    assert_eq!(wal_len(dir.path()), 0);
    let db = std::fs::read(dir.path().join("snipdeck.db")).unwrap();
    assert!(!db.windows(SECRET.len()).any(|w| w == SECRET.as_bytes()));
}
