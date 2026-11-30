//! A stored trigger row that does not read back as a valid trigger is skipped and counted, so
//! the app can write one line to its log instead of a message nobody sees.
//! One test only: the count is process-wide.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use common::*;
use snipdeck_core::Trigger;
use snipdeck_store::{Store, TriggerRepo, take_skipped_triggers};

#[test]
fn an_invalid_stored_trigger_is_skipped_and_counted_once() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut s = Store::open(dir.path()).unwrap();
        let b = board(&mut s, "Work");
        let l = list(&mut s, b.id, "Replies");
        let a = item(&mut s, l.id, "A", "aa");
        let c = item(&mut s, l.id, "C", "cc");
        s.set_trigger(a.id, Some(&Trigger::new(";ok").unwrap()))
            .unwrap();
        s.set_trigger(c.id, Some(&Trigger::new(";bad").unwrap()))
            .unwrap();
    }
    let raw = rusqlite::Connection::open(dir.path().join("snipdeck.db")).unwrap();
    raw.execute(
        "UPDATE triggers SET trigger = char(7, 7) WHERE trigger = ';bad'",
        [],
    )
    .unwrap();
    drop(raw);
    let s = Store::open(dir.path()).unwrap();
    assert_eq!(s.triggers().unwrap().len(), 1);
    assert_eq!(take_skipped_triggers(), 1);
    assert_eq!(take_skipped_triggers(), 0, "reading the count resets it");
}
