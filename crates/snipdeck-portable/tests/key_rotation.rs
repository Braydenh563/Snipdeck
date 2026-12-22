//! Backups against the master password (audits A2-1, A2-2, A1-1; `docs/crypto.md`, "Backups
//! across a key rotation"): a backup made before a password change restores, a backup restores
//! into a library that lost its database, a wrong password opens nothing, and a locked library
//! is still backed up.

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
use snipdeck_core::{FileEntry, Format, Formats, Item, ItemKind, Placement};
use snipdeck_portable::backup::{BackupOutcome, run_if_due};
use snipdeck_portable::{
    BoardLayout, ImportOptions, ImportReport, KeySource, MergeStrategy, Warning,
    archive_key_material, import_archive_path, sensitive_not_among,
};
use snipdeck_store::crypto::{CryptoError, KdfParams, KeyRecord, KeyRing, MemoryKeyProvider};
use snipdeck_store::{BlobStore, ItemRepo, Store, TrashRepo, Trashable};

const SECRET: &str = "ROTATION-SECRET-8841";
const PASSWORD: &str = "correct horse battery";

fn ring(provider: &MemoryKeyProvider) -> KeyRing<'_> {
    KeyRing::new(provider).with_kdf_params(KdfParams::insecure_for_tests(64, 1, 1).unwrap())
}

/// A fixed local day (UTC), so no test reads the clock.
fn day(d: i8) -> Zoned {
    date(2026, 10, d)
        .at(1, 0, 0, 0)
        .to_zoned(TimeZone::fixed(Offset::UTC))
        .unwrap()
}

/// A library with one plain item and one sensitive one (text, a large text that lives in the
/// blob store, and a file), encrypted under a key ring with no password yet.
fn vault(provider: &MemoryKeyProvider) -> (Store, Item) {
    let mut s = store();
    let b = board(&mut s, "Vault");
    let l = list(&mut s, b.id, "L");
    text_item(&mut s, l.id, "public", "public text");
    s.create_key_ring(&ring(provider), None).unwrap();
    let mut secret = Item::new(l.id, "Card".to_owned(), ItemKind::Text, at(1));
    secret.sensitive = true;
    let big = s.put_sensitive(noise(200_000, 7)).unwrap();
    let file = FileEntry::new("id.txt", inline(SECRET)).unwrap();
    let formats = Formats::new(vec![
        Format::Text(inline(SECRET)),
        Format::Png(big),
        Format::Files(vec![file]),
    ])
    .unwrap();
    s.insert_item(&secret, &formats, Placement::Last).unwrap();
    (s, secret)
}

fn backup(s: &Store, folder: &Path, d: i8) -> PathBuf {
    let out = run_if_due(s, folder, &day(d), 7, s.data_key()).unwrap();
    match out {
        BackupOutcome::Created { path, .. } => path,
        BackupOutcome::NotDue { .. } => panic!("expected a backup"),
    }
}

fn restore(lib: &mut Store, file: &Path) -> ImportReport {
    let options = ImportOptions {
        layout: BoardLayout::KeepBoards,
        merge: MergeStrategy::Restore,
        key: KeySource::Library,
        ..ImportOptions::default()
    };
    import_archive_path(lib, file, at(50), &options).unwrap()
}

fn has(bytes: &[u8], needle: &str) -> bool {
    let n = needle.as_bytes();
    bytes.windows(n.len()).any(|w| w == n)
        || entries(bytes)
            .values()
            .any(|v| v.windows(n.len()).any(|w| w == n))
}

/// The plain text of every item titled "Card", and the size of its image.
fn cards(s: &Store) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for id in item_ids(s) {
        if s.item(id).unwrap().title != "Card" {
            continue;
        }
        let formats = s.formats(id).unwrap();
        let mut text = String::new();
        let mut image = 0;
        for format in &formats {
            match format {
                Format::Text(c) => text = String::from_utf8(s.read(c).unwrap().to_vec()).unwrap(),
                Format::Png(c) => image = s.read(c).unwrap().len(),
                _ => {}
            }
        }
        out.push((text, image));
    }
    out
}

fn purge(s: &mut Store, item: &Item) {
    s.trash(Trashable::Item(item.id), at(40)).unwrap();
    s.purge_entry(Trashable::Item(item.id)).unwrap();
    assert_eq!(cards(s), Vec::<(String, usize)>::new());
}

fn need_key(report: &ImportReport) -> bool {
    report
        .warnings
        .iter()
        .any(|w| matches!(w, Warning::SensitiveNeedKey { .. }))
}

/// Audit A2-1: backups from before the password was set, and from before it was changed, still
/// give their sensitive items back to the library they came from.
#[test]
fn a_backup_made_before_a_password_change_restores_afterwards() {
    let p = MemoryKeyProvider::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (mut s, _) = vault(&p);
    let before_password = backup(&s, dir.path(), 1);
    s.change_master_password(&ring(&p), None, Some(PASSWORD))
        .unwrap();
    let first_password = backup(&s, dir.path(), 2);
    s.change_master_password(&ring(&p), Some(PASSWORD), Some("another one"))
        .unwrap();

    for file in [&before_password, &first_password] {
        let current = secret_in(&s);
        purge(&mut s, &current);
        let report = restore(&mut s, file);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert_eq!(cards(&s), [(SECRET.to_owned(), 200_000)]);
    }
    assert_healthy(&s);
}

/// Audit A2-2: the database is gone. A fresh library takes the key record the backup carries,
/// stays locked until the password is typed, and then restores the sensitive items, also from a
/// backup older than the last password change. A wrong password opens nothing.
#[test]
fn a_backup_restores_into_a_fresh_library_with_the_password_and_not_without() {
    let p = MemoryKeyProvider::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (mut s, _) = vault(&p);
    let old = backup(&s, dir.path(), 1);
    s.change_master_password(&ring(&p), None, Some(PASSWORD))
        .unwrap();
    let newest = backup(&s, dir.path(), 2);
    drop(s);

    // Neither file gives the secret or the key to a reader without the OS binding and password.
    for file in [&old, &newest] {
        assert!(!has(&fs::read(file).unwrap(), SECRET));
    }
    let (record, history) = archive_key_material(&newest)
        .unwrap()
        .expect("a key record");
    let record = KeyRecord::from_bytes(record).unwrap();
    assert!(
        history.is_some(),
        "the key from before the password rides along"
    );
    let stranger = MemoryKeyProvider::new().unwrap();
    assert!(ring(&stranger).unlock(&record, Some(PASSWORD)).is_err());

    let mut fresh = store();
    fresh.adopt_key_record(&record, history.as_deref()).unwrap();
    // Locked: the plain item comes back, the sensitive one is named as waiting for the key.
    assert!(matches!(
        fresh.unlock_key_ring(&ring(&p), Some("a wrong password")),
        Err(snipdeck_store::Error::Crypto(CryptoError::WrongPassword))
    ));
    let report = restore(&mut fresh, &newest);
    assert!(need_key(&report));
    assert_eq!(cards(&fresh), Vec::<(String, usize)>::new());

    fresh.unlock_key_ring(&ring(&p), Some(PASSWORD)).unwrap();
    let report = restore(&mut fresh, &newest);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(cards(&fresh), [(SECRET.to_owned(), 200_000)]);

    // The older backup, sealed under the key from before the password, opens too.
    let restored = secret_in(&fresh);
    purge(&mut fresh, &restored);
    let report = restore(&mut fresh, &old);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(cards(&fresh), [(SECRET.to_owned(), 200_000)]);
    assert_healthy(&fresh);
}

fn secret_in(s: &Store) -> Item {
    item_ids(s)
        .into_iter()
        .map(|id| s.item(id).unwrap())
        .find(|i| i.title == "Card")
        .unwrap()
}

/// A backup made before the format carried the key record (or a plain export) has none: a
/// fresh library is told the items need a key, as before.
#[test]
fn an_archive_without_a_key_record_has_no_key_material() {
    let p = MemoryKeyProvider::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (s, _) = vault(&p);
    let file = backup(&s, dir.path(), 1);
    let stripped = edit_json(&fs::read(&file).unwrap(), "manifest.json", |m| {
        m.as_object_mut().unwrap().remove("key_record");
    });
    let old_style = dir.path().join("old.snipdeck");
    fs::write(&old_style, stripped).unwrap();
    assert!(archive_key_material(&old_style).unwrap().is_none());
    let mut fresh = store();
    assert!(need_key(&restore(&mut fresh, &old_style)));
}

/// The report tells a key that opens nothing (ask for another) from a payload that does not open
/// (no other key would help), and a rebuild counts as left out only what its salvage lacks too.
#[test]
fn a_source_says_what_it_opened_and_what_it_left_out_that_another_source_has() {
    let p = MemoryKeyProvider::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (mut s, secret) = vault(&p);
    let mut twin = secret.clone();
    twin.id = snipdeck_core::ItemId::generate();
    let formats = Formats::new(vec![Format::Text(inline("the twin"))]).unwrap();
    s.insert_item(&twin, &formats, Placement::Last).unwrap();
    let both = backup(&s, dir.path(), 1);
    let read = |file: &Path, key: Option<&snipdeck_store::crypto::DataKey>| {
        let options = ImportOptions {
            layout: BoardLayout::KeepBoards,
            merge: MergeStrategy::Restore,
            key: key.map_or(KeySource::None, KeySource::Given),
            ..ImportOptions::default()
        };
        snipdeck_portable::decode_archive_path(file, at(50), &options).unwrap()
    };
    let opened = read(&both, s.data_key());
    assert_eq!(
        (
            opened.report().sensitive_opened,
            opened.report().sensitive_skipped
        ),
        (2, 0)
    );
    let sealed = read(&both, None);
    assert_eq!(
        (
            sealed.report().sensitive_opened,
            sealed.report().sensitive_skipped
        ),
        (0, 2)
    );
    assert_eq!(
        sensitive_not_among(sealed.left_out(), &sealed.sensitive()).len(),
        2,
        "sealed in both"
    );
    assert_eq!(
        sensitive_not_among(sealed.left_out(), &opened.sensitive()).len(),
        0,
        "the other has them"
    );

    // Only one of the two twins is left: one is missing, whichever id it has.
    s.trash(Trashable::Item(secret.id), at(40)).unwrap();
    s.purge_entry(Trashable::Item(secret.id)).unwrap();
    let one = read(&backup(&s, dir.path(), 2), s.data_key());
    let missing = sensitive_not_among(sealed.left_out(), &one.sensitive());
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].origin, Some(secret.id));

    // Restored elsewhere the items have new ids: they are known by their place and title.
    let mut again = store();
    again.create_key_ring(&ring(&p), None).unwrap();
    opened.apply(&mut again, None).unwrap();
    let renumbered = read(&backup(&again, dir.path(), 3), again.data_key());
    assert_eq!(
        sensitive_not_among(sealed.left_out(), &renumbered.sensitive()).len(),
        0
    );
}

/// Audit A1-1: a locked library is backed up all the same, its sensitive items as the stored
/// envelopes, and that backup restores them once the library is open.
#[test]
fn a_locked_library_is_backed_up_with_its_sensitive_items_sealed() {
    let p = MemoryKeyProvider::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (mut s, secret) = vault(&p);
    s.change_master_password(&ring(&p), None, Some(PASSWORD))
        .unwrap();
    s.lock_key_ring();
    assert!(s.data_key().is_none());

    let out = run_if_due(&s, dir.path(), &day(3), 7, None).unwrap();
    let BackupOutcome::Created { path, report, .. } = out else {
        panic!("expected a backup")
    };
    assert_eq!(
        (
            report.items,
            report.sensitive_encrypted,
            report.sensitive_omitted
        ),
        (2, 1, 0)
    );
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert!(!has(&fs::read(&path).unwrap(), SECRET));
    assert!(archive_key_material(&path).unwrap().is_some());

    s.unlock_key_ring(&ring(&p), Some(PASSWORD)).unwrap();
    purge(&mut s, &secret);
    let report = restore(&mut s, &path);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(cards(&s), [(SECRET.to_owned(), 200_000)]);
}

/// Review of #228: set, change and remove the password in a row, the middle change from the
/// locked library, with a backup before each step (one of them written while locked). Every one
/// of them still restores into the library, and into a fresh one that adopts the key record and
/// history of the newest backup.
#[test]
fn backups_survive_a_set_a_locked_change_and_a_remove_in_a_row() {
    let p = MemoryKeyProvider::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (mut s, _) = vault(&p);
    let mut files = vec![backup(&s, dir.path(), 1)];
    s.change_master_password(&ring(&p), None, Some(PASSWORD))
        .unwrap();
    s.lock_key_ring();
    // Written while locked: the stored envelopes, under the key of the first password.
    let BackupOutcome::Created { path, .. } = run_if_due(&s, dir.path(), &day(2), 7, None).unwrap()
    else {
        panic!("expected a backup")
    };
    files.push(path);
    // Changed from the locked library.
    s.change_master_password(&ring(&p), Some(PASSWORD), Some("another one"))
        .unwrap();
    files.push(backup(&s, dir.path(), 3));
    s.change_master_password(&ring(&p), Some("another one"), None)
        .unwrap();
    files.push(backup(&s, dir.path(), 4));
    assert_eq!(s.older_keys().unwrap().len(), 3);

    for file in &files {
        assert!(!has(&fs::read(file).unwrap(), SECRET));
        let current = secret_in(&s);
        purge(&mut s, &current);
        let report = restore(&mut s, file);
        assert!(
            report.warnings.is_empty(),
            "{file:?}: {:?}",
            report.warnings
        );
        assert_eq!(cards(&s), [(SECRET.to_owned(), 200_000)], "{file:?}");
    }
    assert_healthy(&s);
    drop(s);

    let (record, history) = archive_key_material(&files[3]).unwrap().expect("a record");
    let mut fresh = store();
    fresh
        .adopt_key_record(&KeyRecord::from_bytes(record).unwrap(), history.as_deref())
        .unwrap();
    fresh.unlock_key_ring(&ring(&p), None).unwrap();
    for file in &files {
        let report = restore(&mut fresh, file);
        assert!(
            report.warnings.is_empty(),
            "{file:?}: {:?}",
            report.warnings
        );
        assert_eq!(cards(&fresh), [(SECRET.to_owned(), 200_000)], "{file:?}");
        let restored = secret_in(&fresh);
        purge(&mut fresh, &restored);
    }
    assert_healthy(&fresh);
}

/// Review of #228: the key record and history of an older backup (sealed with the password of
/// its time) open that backup and the ones before it, never a later one.
#[test]
fn the_key_material_of_an_old_backup_opens_nothing_newer() {
    let p = MemoryKeyProvider::new().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (mut s, _) = vault(&p);
    let old = backup(&s, dir.path(), 1);
    s.change_master_password(&ring(&p), None, Some(PASSWORD))
        .unwrap();
    let newer = backup(&s, dir.path(), 2);
    drop(s);

    let (record, history) = archive_key_material(&old).unwrap().expect("a record");
    assert!(history.is_none());
    let mut fresh = store();
    fresh
        .adopt_key_record(&KeyRecord::from_bytes(record).unwrap(), None)
        .unwrap();
    fresh.unlock_key_ring(&ring(&p), None).unwrap();
    let report = restore(&mut fresh, &newer);
    assert!(
        !report.warnings.is_empty(),
        "the newer backup needs its own key"
    );
    assert_eq!(cards(&fresh), Vec::<(String, usize)>::new());
    let report = restore(&mut fresh, &old);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(cards(&fresh), [(SECRET.to_owned(), 200_000)]);
}
