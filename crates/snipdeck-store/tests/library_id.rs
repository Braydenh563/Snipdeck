//! The id that tells one library's backups from another's.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

use snipdeck_store::Store;

#[test]
fn a_library_has_one_id_that_stays_across_opens() {
    let dir = tempfile::tempdir().unwrap();
    let first = {
        let store = Store::open(dir.path()).unwrap();
        let id = store.library_id().expect("a folder library has an id");
        assert_eq!(id.len(), 16);
        assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(store.library_id().as_deref(), Some(id.as_str()));
        id
    };
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.library_id(), Some(first));
}

#[test]
fn two_libraries_have_two_ids() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (
        Store::open(a.path()).unwrap(),
        Store::open(b.path()).unwrap(),
    );
    assert_ne!(a.library_id(), b.library_id());
}

#[test]
fn a_damaged_id_file_is_replaced_and_an_in_memory_store_has_none() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("library.id"), "not an id").unwrap();
    let store = Store::open(dir.path()).unwrap();
    let id = store.library_id().unwrap();
    assert_eq!(id.len(), 16);
    assert_eq!(Store::open_in_memory().unwrap().library_id(), None);
}
