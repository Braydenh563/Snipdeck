//! A restore beside items the library can no longer read: which of them count as lost (a damaged
//! one, or one whose file is not there) and are brought back, and which stop the restore (a file
//! that is there and cannot be read just now).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

use std::io::Cursor;
use std::path::{Path, PathBuf};

use snipdeck_core::{
    Board, FileEntry, Format, Formats, Item, ItemId, ItemKind, List, Placement, Trigger,
};
use snipdeck_portable::{
    BoardLayout, ExportOptions, ImportOptions, ImportReport, KeySource, MergeStrategy, Note,
    SensitivePolicy, Warning, decode_archive, import_archive,
};
use snipdeck_store::crypto::{KdfParams, KeyRing, MemoryKeyProvider};
use snipdeck_store::{
    BlobStore, BoardRepo, ItemRepo, ListRepo, Store, TrashRepo, Trashable, TriggerRepo,
};

mod common;
use common::{at, export_bytes, name};

struct Library {
    dir: tempfile::TempDir,
    store: Store,
    list: snipdeck_core::ListId,
}

fn library() -> Library {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let board = Board::new(name("B"), at(0));
    store.insert_board(&board, Placement::Last).unwrap();
    let list = List::new(board.id, name("L"), at(0));
    store.insert_list(&list, Placement::Last).unwrap();
    Library {
        dir,
        store,
        list: list.id,
    }
}

/// Larger than the inline limit, so it is kept in a file of its own.
fn big(seed: char) -> String {
    seed.to_string().repeat(300_000)
}

impl Library {
    fn add(&mut self, title: &str, text: &str, sensitive: bool) -> ItemId {
        let mut item = Item::new(self.list, title.to_owned(), ItemKind::Text, at(1));
        item.sensitive = sensitive;
        let content = if sensitive {
            self.store.put_sensitive(text.as_bytes().to_vec()).unwrap()
        } else {
            self.store.put(text.as_bytes().to_vec()).unwrap()
        };
        let formats = Formats::new(vec![Format::Text(content)]).unwrap();
        self.store
            .insert_item(&item, &formats, Placement::Last)
            .unwrap();
        item.id
    }

    fn encrypt_at_rest(&mut self) {
        let provider = MemoryKeyProvider::new().unwrap();
        self.store
            .create_key_ring(
                &KeyRing::new(&provider)
                    .with_kdf_params(KdfParams::insecure_for_tests(64, 1, 1).unwrap()),
                None,
            )
            .unwrap();
    }

    fn mark_sensitive(&mut self, id: ItemId) {
        let mut item = self.store.item(id).unwrap();
        item.sensitive = true;
        item.preview.clear();
        self.store.update_item(&item, None).unwrap();
    }

    fn backup(&self) -> Vec<u8> {
        let sensitive = match self.store.data_key() {
            Some(key) => SensitivePolicy::Encrypt(key),
            None => SensitivePolicy::Skip,
        };
        export_bytes(
            &self.store,
            &ExportOptions {
                sensitive,
                ..ExportOptions::default()
            },
        )
    }

    fn restore(&mut self, bytes: &[u8]) -> snipdeck_portable::Result<ImportReport> {
        import_archive(&mut self.store, Cursor::new(bytes), "x", at(2), &options())
    }

    fn preview(&self, bytes: &[u8]) -> snipdeck_portable::Result<ImportReport> {
        let key = self.store.data_key();
        let options = ImportOptions {
            key: key.map_or(KeySource::None, KeySource::Given),
            ..options()
        };
        decode_archive(Cursor::new(bytes.to_vec()), "x", at(2), &options)?
            .preview(&self.store, None)
    }

    fn sql(&self, statement: &str) {
        let db = rusqlite::Connection::open(self.dir.path().join("snipdeck.db")).unwrap();
        db.pragma_update(None, "ignore_check_constraints", true)
            .unwrap();
        assert_eq!(db.execute(statement, []).unwrap(), 1, "{statement}");
    }

    fn count(&self) -> usize {
        self.store.all_items().unwrap().len()
    }
}

fn options() -> ImportOptions<'static> {
    ImportOptions {
        layout: BoardLayout::KeepBoards,
        merge: MergeStrategy::Restore,
        key: KeySource::Library,
        ..ImportOptions::default()
    }
}

/// The attachment files of the library; callers that need one make only one.
fn blob_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for shard in std::fs::read_dir(dir.join("blobs")).unwrap() {
        let shard = shard.unwrap().path();
        if shard.is_dir() {
            out.extend(std::fs::read_dir(shard).unwrap().map(|f| f.unwrap().path()));
        }
    }
    out
}

/// Makes the file one that is there and cannot be read: a link to itself.
#[cfg(unix)]
fn make_unreadable(path: &Path) {
    std::fs::remove_file(path).unwrap();
    std::os::unix::fs::symlink(path, path).unwrap();
}

/// A plain item's rows still say what was in its file, so the backup's copy of those bytes is
/// the file again. An encrypted file cannot be made again, so its item comes back as a new one.
#[test]
fn an_item_whose_file_is_gone_is_mended_or_brought_back() {
    for sensitive in [false, true] {
        let mut lib = library();
        if sensitive {
            lib.encrypt_at_rest();
        }
        let old = lib.add("Big", &big('a'), sensitive);
        lib.add("Small", "still here", false);
        let bytes = lib.backup();
        let files = blob_files(lib.dir.path());
        assert_eq!(files.len(), 1);
        std::fs::remove_file(&files[0]).unwrap();

        let (added, mended) = if sensitive { (1, 0) } else { (0, 1) };
        for report in [lib.preview(&bytes).unwrap(), lib.restore(&bytes).unwrap()] {
            assert_eq!(
                (report.items_added, report.brought_back, report.mended),
                (added, added, mended),
                "sensitive {sensitive}"
            );
        }
        assert_eq!(lib.count(), 2 + added);
        if !sensitive {
            assert_eq!(text_of(&lib.store, old), big('a'));
        }
        let again = lib.restore(&bytes).unwrap();
        assert_eq!((again.items_added, again.mended), (0, 0), "only once");
    }
}

/// Items of the same bytes share one file: it is written again, and none is added.
#[test]
fn items_sharing_a_damaged_file_are_mended_and_not_doubled() {
    let mut lib = library();
    let ids = ["One", "Two", "Three"].map(|title| lib.add(title, &big('a'), false));
    // And one item that attaches the same bytes under a file name.
    let item = Item::new(lib.list, "Attached".to_owned(), ItemKind::File, at(1));
    let content = lib.store.put(big('a').into_bytes()).unwrap();
    let entry = FileEntry::new("a.txt", content).unwrap();
    let formats = Formats::new(vec![Format::Files(vec![entry])]).unwrap();
    lib.store
        .insert_item(&item, &formats, Placement::Last)
        .unwrap();
    let bytes = lib.backup();
    let file = blob_files(lib.dir.path()).remove(0);
    std::fs::write(&file, b"short").unwrap();

    for report in [lib.preview(&bytes).unwrap(), lib.restore(&bytes).unwrap()] {
        assert_eq!(
            (report.items_added, report.brought_back, report.mended),
            (0, 0, 4)
        );
    }
    assert_eq!(lib.count(), 4);
    for id in ids {
        assert_eq!(text_of(&lib.store, id), big('a'));
    }
}

/// A write that fails part of the way through (a full disk) adds nothing.
#[test]
fn a_restore_that_cannot_write_a_file_adds_nothing() {
    let mut from = library();
    from.add("First", &big('a'), false);
    from.add("Second", &big('b'), false);
    let bytes = from.backup();
    let second = blob_files(from.dir.path())
        .into_iter()
        .find(|f| std::fs::read(f).unwrap()[0] == b'b')
        .unwrap();
    let shard = second.parent().unwrap().file_name().unwrap();

    let mut lib = library();
    // A file where the second attachment's folder belongs.
    let blobs = lib.dir.path().join("blobs");
    std::fs::create_dir_all(&blobs).unwrap();
    std::fs::write(blobs.join(shard), b"in the way").unwrap();
    assert!(lib.restore(&bytes).is_err());
    assert_eq!(lib.count(), 0);
}

/// Only a restore has to know whether the library's files are whole; an import does not stop on
/// one it cannot read.
#[cfg(unix)]
#[test]
fn an_import_is_not_stopped_by_a_library_file_that_cannot_be_read() {
    let mut other = library();
    other.add("New", "from elsewhere", false);
    let bytes = other.backup();
    for sensitive in [false, true] {
        let mut lib = library();
        if sensitive {
            lib.encrypt_at_rest();
        }
        lib.add("Big", &big('a'), sensitive);
        make_unreadable(&blob_files(lib.dir.path())[0]);
        let report = import_archive(
            &mut lib.store,
            Cursor::new(&bytes),
            "x",
            at(2),
            &ImportOptions {
                merge: MergeStrategy::SkipDuplicates,
                ..ImportOptions::default()
            },
        )
        .expect("the import");
        assert_eq!(report.items_added, 1, "sensitive {sensitive}");
    }
}

/// The backup was taken before the item was marked Sensitive: what comes back from it is
/// Sensitive too, with no trigger and no preview, however the old one was lost.
#[test]
fn a_copy_of_an_item_marked_sensitive_since_the_backup_is_sensitive() {
    for lost in ["edited", "damaged", "trashed"] {
        let mut lib = library();
        lib.encrypt_at_rest();
        let old = lib.add("Token", &big('a'), false);
        let code = Trigger::new(";tk").unwrap();
        lib.store.set_trigger(old, Some(&code)).unwrap();
        let bytes = lib.backup();
        lib.mark_sensitive(old);
        match lost {
            "edited" => {
                let item = lib.store.item(old).unwrap();
                let content = lib.store.put_sensitive(big('b').into_bytes()).unwrap();
                let formats = Formats::new(vec![Format::Text(content)]).unwrap();
                lib.store.update_item(&item, Some(&formats)).unwrap();
            }
            "damaged" => {
                for file in blob_files(lib.dir.path()) {
                    std::fs::write(file, b"short").unwrap();
                }
            }
            _ => lib.store.trash(Trashable::Item(old), at(2)).unwrap(),
        }

        let preview = lib.preview(&bytes).unwrap();
        assert_eq!(preview.items_added, 1, "{lost}");
        assert!(
            preview.triggers.is_empty(),
            "{lost}: {:?}",
            preview.triggers
        );
        assert!(
            preview
                .warnings
                .iter()
                .any(|w| matches!(w, Warning::Note(Note::TriggerOnSensitive { .. }))),
            "{lost}: {:?}",
            preview.warnings
        );
        assert_eq!(lib.restore(&bytes).unwrap().items_added, 1, "{lost}");
        let new = lib
            .store
            .all_items()
            .unwrap()
            .into_iter()
            .find(|i| i.id != old)
            .unwrap();
        assert!(new.sensitive, "{lost}");
        assert!(new.preview.is_empty(), "{lost}: {}", new.preview);
        assert_eq!(lib.store.trigger_of(new.id).unwrap(), None, "{lost}");
        assert_eq!(text_of(&lib.store, new.id), big('a'), "{lost}");
        // Nothing of it lies in the folder in plain text.
        for file in blob_files(lib.dir.path()) {
            assert!(
                !std::fs::read(file).unwrap().starts_with(b"aaaa"),
                "{lost}: stored plain"
            );
        }
    }
}

/// The empty library a rebuild opens: the key of `old` and nothing else.
fn rebuilt(old: &Library) -> Library {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let record = old.store.key_record().unwrap().unwrap();
    store
        .adopt_key_ring(
            old.store.duplicate_data_key().unwrap(),
            &record,
            old.store.key_history().unwrap().as_deref(),
        )
        .unwrap();
    Library {
        dir,
        store,
        list: old.list,
    }
}

/// What a rebuild does with a backup: decoded, told what the old library had marked, written
/// into the empty one.
fn rebuild_from(
    old: &Library,
    new: &mut Library,
    bytes: &[u8],
) -> snipdeck_portable::Result<ImportReport> {
    let marked = old.store.sensitive_items().unwrap();
    let key = new.store.data_key();
    let options = ImportOptions {
        key: key.map_or(KeySource::None, KeySource::Given),
        ..options()
    };
    let mut decoded = decode_archive(Cursor::new(bytes.to_vec()), "x", at(2), &options)?;
    decoded.keep_secret(&marked);
    decoded.apply(&mut new.store, None)
}

fn assert_nothing_plain(lib: &Library, start: &[u8]) {
    // A library that took nothing may have no blob folder.
    if !lib.dir.path().join("blobs").exists() {
        return;
    }
    for file in blob_files(lib.dir.path()) {
        assert!(
            !std::fs::read(file).unwrap().starts_with(start),
            "stored plain"
        );
    }
}

/// "Rebuild from backup": an item marked Sensitive after the backup comes back Sensitive and
/// without its trigger, and the salvage copy of the old library adds it again only if its text
/// has changed.
#[test]
fn a_rebuild_keeps_an_item_marked_since_the_backup_sensitive() {
    for changed in [false, true] {
        let mut old = library();
        old.encrypt_at_rest();
        let id = old.add("Token", &big('a'), false);
        let code = Trigger::new(";tk").unwrap();
        old.store.set_trigger(id, Some(&code)).unwrap();
        let bytes = old.backup();
        old.mark_sensitive(id);
        if changed {
            let item = old.store.item(id).unwrap();
            let content = old.store.put_sensitive(big('b').into_bytes()).unwrap();
            let formats = Formats::new(vec![Format::Text(content)]).unwrap();
            old.store.update_item(&item, Some(&formats)).unwrap();
        }
        let salvage = old.backup();

        let mut new = rebuilt(&old);
        assert_eq!(rebuild_from(&old, &mut new, &bytes).unwrap().items_added, 1);
        let added = new.restore(&salvage).unwrap().items_added;

        assert_eq!(added, usize::from(changed), "changed {changed}");
        let items = new.store.all_items().unwrap();
        assert_eq!(items.len(), 1 + usize::from(changed), "changed {changed}");
        for item in items {
            assert!(item.sensitive, "changed {changed}");
            assert!(item.preview.is_empty(), "changed {changed}");
            assert_eq!(new.store.trigger_of(item.id).unwrap(), None);
        }
        assert_nothing_plain(&new, b"aaaa");
    }
}

/// The flag is readable and the content is not: the old library has no key, or the item's file is
/// damaged. What the backup has of it still does not come back plain. A damaged id elsewhere
/// does not hide the flag.
#[test]
fn a_rebuild_needs_only_the_flag_of_a_marked_item() {
    let mut old = library();
    old.encrypt_at_rest();
    let id = old.add("Token", &big('a'), false);
    let other = old.add("Other", "other", true);
    let bytes = old.backup();
    old.mark_sensitive(id);
    for file in blob_files(old.dir.path()) {
        std::fs::write(file, b"short").unwrap();
    }
    let hex = other.as_uuid().simple().to_string();
    let db = rusqlite::Connection::open(old.dir.path().join("snipdeck.db")).unwrap();
    db.execute_batch(&format!(
        "PRAGMA foreign_keys = OFF; PRAGMA ignore_check_constraints = ON;
         UPDATE items SET id = x'00' WHERE id = x'{hex}';"
    ))
    .unwrap();
    drop(db);

    let mut new = rebuilt(&old);
    new.store.lock_key_ring();
    assert!(rebuild_from(&old, &mut new, &bytes).is_err(), "no key");
    assert_eq!(new.count(), 0);
    assert_nothing_plain(&new, b"aaaa");

    let mut new = rebuilt(&old);
    rebuild_from(&old, &mut new, &bytes).unwrap();
    let token = (new.store.all_items().unwrap().into_iter())
        .find(|i| i.title == "Token")
        .unwrap();
    assert!(token.sensitive);
    assert_eq!(token.preview, "");
    assert_nothing_plain(&new, b"aaaa");
}

/// A locked library cannot seal the copy, so it takes nothing rather than store it in plain.
#[test]
fn a_locked_library_never_takes_a_sensitive_item_back_in_plain() {
    let mut lib = library();
    lib.encrypt_at_rest();
    let old = lib.add("Token", &big('a'), false);
    let bytes = lib.backup();
    lib.mark_sensitive(old);
    lib.store.trash(Trashable::Item(old), at(2)).unwrap();
    lib.store.lock_key_ring();

    assert!(lib.restore(&bytes).is_err());
    assert_eq!(lib.count(), 0);
}

/// A damaged item was brought back and the copy renamed since: a later restore of the same backup
/// knows the copy by its content and does not add a third.
#[test]
fn a_copy_renamed_after_it_was_brought_back_is_not_added_again() {
    let mut lib = library();
    lib.encrypt_at_rest();
    let old = lib.add("Token", &big('a'), true);
    let bytes = lib.backup();
    std::fs::write(&blob_files(lib.dir.path())[0], b"short").unwrap();
    assert_eq!(lib.restore(&bytes).unwrap().items_added, 1);
    let mut new = lib
        .store
        .all_items()
        .unwrap()
        .into_iter()
        .find(|i| i.id != old)
        .unwrap();
    new.title = "Renamed".to_owned();
    lib.store.update_item(&new, None).unwrap();

    assert_eq!(lib.preview(&bytes).unwrap().items_added, 0);
    assert_eq!(lib.restore(&bytes).unwrap().items_added, 0);
    assert_eq!(lib.count(), 2);
}

/// Sensitive and still stored in plain text (no encryption set up): its file is checked like
/// any other, also when a damaged row elsewhere makes every item be read by itself.
#[test]
fn a_lost_sensitive_item_in_plain_storage_is_brought_back() {
    let mut lib = library();
    let secret = lib.add("Token", &big('a'), false);
    let other = lib.add("Other", "other", false);
    let bytes = lib.backup();
    lib.mark_sensitive(secret);
    std::fs::remove_file(&blob_files(lib.dir.path())[0]).unwrap();
    let hex = other.as_uuid().simple().to_string();
    lib.sql(&format!(
        "UPDATE item_formats SET kind = 'nonsense' WHERE item_id = x'{hex}'"
    ));

    let report = lib.restore(&bytes).unwrap();
    assert_eq!((report.items_added, report.brought_back), (2, 2));
}

/// A file in use, without permission or behind a broken link may be back in a moment: taking its
/// item for lost would leave a second copy for good.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_just_now_stops_the_restore() {
    use snipdeck_portable::Error;
    use snipdeck_store::UnreadableWhy;

    for sensitive in [false, true] {
        let mut lib = library();
        if sensitive {
            lib.encrypt_at_rest();
        }
        lib.add("Big", &big('a'), sensitive);
        let bytes = lib.backup();
        make_unreadable(&blob_files(lib.dir.path())[0]);

        for refused in [lib.preview(&bytes), lib.restore(&bytes)] {
            let Err(snipdeck_portable::Error::Store(e)) = refused else {
                panic!("sensitive {sensitive}: {refused:?}");
            };
            assert_eq!(
                e.of_unreadable_item(),
                Some(snipdeck_store::UnreadableWhy::File),
                "{e}"
            );
        }
        assert_eq!(lib.count(), 1, "nothing was added");
    }
}

/// One bad row of a plain item must not stop the restore of everything else.
#[test]
fn a_damaged_plain_row_is_brought_back_instead_of_failing_the_restore() {
    for damage in [
        "UPDATE item_formats SET kind = 'nonsense'",
        "UPDATE item_formats SET blob_hash = x'00'",
        "UPDATE item_files SET name = ''",
    ] {
        let mut lib = library();
        lib.add("Kept", "kept", false);
        let id = if damage.contains("item_files") {
            let item = Item::new(lib.list, "Files".to_owned(), ItemKind::File, at(1));
            let content = lib.store.put(big('f').into_bytes()).unwrap();
            let entry = FileEntry::new("a.txt", content).unwrap();
            let formats = Formats::new(vec![Format::Files(vec![entry])]).unwrap();
            lib.store
                .insert_item(&item, &formats, Placement::Last)
                .unwrap();
            item.id
        } else {
            lib.add("Big", &big('b'), false)
        };
        let bytes = lib.backup();
        let hex = id.as_uuid().simple().to_string();
        lib.sql(&format!("{damage} WHERE item_id = x'{hex}'"));
        assert!(lib.store.formats(id).is_err(), "{damage}");

        let preview = lib.preview(&bytes).expect(damage);
        assert_eq!(
            (preview.items_added, preview.brought_back),
            (1, 1),
            "{damage}"
        );
        let report = lib.restore(&bytes).expect(damage);
        assert_eq!(
            (report.items_added, report.brought_back),
            (1, 1),
            "{damage}"
        );
        assert_eq!(lib.count(), 3, "{damage}");
    }
}

/// A file that is cut short or holds other bytes will not mend by itself. A plain item's is
/// written again from the backup; an encrypted one cannot be, so its item comes back, once.
#[test]
fn an_item_whose_file_is_damaged_is_mended_or_brought_back_once() {
    type Damage = fn(&[u8]) -> Vec<u8>;
    let cut: Damage = |bytes| bytes[..bytes.len() / 2].to_vec();
    let other_bytes: Damage = |bytes| {
        let mut bytes = bytes.to_vec();
        bytes[0] ^= 1;
        bytes
    };
    for (what, damage) in [("cut short", cut), ("other bytes", other_bytes)] {
        for sensitive in [false, true] {
            let why = format!("{what}, sensitive {sensitive}");
            let mut lib = library();
            if sensitive {
                lib.encrypt_at_rest();
            }
            let old = lib.add("Big", &big('a'), sensitive);
            let bytes = lib.backup();
            let file = blob_files(lib.dir.path()).remove(0);
            let damaged = damage(&std::fs::read(&file).unwrap());
            std::fs::write(&file, &damaged).unwrap();
            // A second name for the damaged file sees anything written into it.
            let kept = lib.dir.path().join("kept");
            std::fs::hard_link(&file, &kept).unwrap();

            let (added, mended) = if sensitive { (1, 0) } else { (0, 1) };
            let counts = |r: &ImportReport| (r.items_added, r.brought_back, r.mended);
            let preview = lib.preview(&bytes).expect(&why);
            assert_eq!(counts(&preview), (added, added, mended), "{why}");
            assert_eq!(std::fs::read(&file).unwrap(), damaged, "preview: {why}");
            let report = lib.restore(&bytes).expect(&why);
            assert_eq!(counts(&report), (added, added, mended), "{why}");
            assert_eq!(
                std::fs::read(&kept).unwrap(),
                damaged,
                "written into: {why}"
            );
            if sensitive {
                assert_eq!(std::fs::read(&file).unwrap(), damaged, "{why}");
                assert!(lib.store.formats(old).is_err(), "{why}");
                let new = lib
                    .store
                    .all_items()
                    .unwrap()
                    .into_iter()
                    .find(|i| i.id != old)
                    .unwrap();
                assert_eq!(text_of(&lib.store, new.id), big('a'), "{why}");
            } else {
                assert_eq!(text_of(&lib.store, old), big('a'), "{why}");
            }
            assert_eq!(lib.restore(&bytes).expect(&why).items_added, 0, "{why}");
            assert_eq!(lib.count(), 1 + added, "{why}");
        }
    }
}

fn text_of(store: &Store, id: ItemId) -> String {
    let formats = store.formats(id).unwrap();
    let Format::Text(content) = formats.primary() else {
        panic!("not text")
    };
    String::from_utf8(store.read(content).unwrap().into_owned()).unwrap()
}
