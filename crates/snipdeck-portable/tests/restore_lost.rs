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

use snipdeck_core::{Board, FileEntry, Format, Formats, Item, ItemKind, List, Placement};
use snipdeck_portable::{
    BoardLayout, Error, ExportOptions, ImportOptions, ImportReport, KeySource, MergeStrategy,
    SensitivePolicy, decode_archive, import_archive,
};
use snipdeck_store::crypto::{KdfParams, KeyRing, MemoryKeyProvider};
use snipdeck_store::{BlobStore, BoardRepo, ItemRepo, ListRepo, Store, UnreadableWhy};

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
    fn add(&mut self, title: &str, text: &str, sensitive: bool) -> snipdeck_core::ItemId {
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

#[test]
fn an_item_whose_file_is_gone_is_brought_back_and_counted() {
    for sensitive in [false, true] {
        let mut lib = library();
        if sensitive {
            lib.encrypt_at_rest();
        }
        lib.add("Big", &big('a'), sensitive);
        lib.add("Small", "still here", false);
        let bytes = lib.backup();
        let files = blob_files(lib.dir.path());
        assert_eq!(files.len(), 1);
        std::fs::remove_file(&files[0]).unwrap();

        let preview = lib.preview(&bytes).unwrap();
        assert_eq!(preview.items_added, 1, "sensitive {sensitive}");
        assert_eq!(preview.brought_back, 1, "sensitive {sensitive}");
        let report = lib.restore(&bytes).unwrap();
        assert_eq!(report.items_added, 1, "sensitive {sensitive}");
        assert_eq!(report.brought_back, 1, "sensitive {sensitive}");
        assert_eq!(lib.count(), 3);
        assert_eq!(lib.restore(&bytes).unwrap().items_added, 0, "only once");
    }
}

/// A file in use, without permission or behind a broken link may be back in a moment: taking its
/// item for lost would leave a second copy for good.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_just_now_stops_the_restore() {
    for sensitive in [false, true] {
        let mut lib = library();
        if sensitive {
            lib.encrypt_at_rest();
        }
        lib.add("Big", &big('a'), sensitive);
        let bytes = lib.backup();
        make_unreadable(&blob_files(lib.dir.path())[0]);

        for refused in [lib.preview(&bytes), lib.restore(&bytes)] {
            let Err(Error::Store(e)) = refused else {
                panic!("sensitive {sensitive}: {refused:?}");
            };
            assert_eq!(e.of_unreadable_item(), Some(UnreadableWhy::File), "{e}");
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

/// A file that is cut short or holds other bytes will not mend by itself: its item is lost.
#[test]
fn an_item_whose_file_is_damaged_is_brought_back_once() {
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

            let preview = lib.preview(&bytes).expect(&why);
            assert_eq!((preview.items_added, preview.brought_back), (1, 1), "{why}");
            assert_eq!(std::fs::read(&file).unwrap(), damaged, "preview: {why}");
            let report = lib.restore(&bytes).expect(&why);
            assert_eq!((report.items_added, report.brought_back), (1, 1), "{why}");
            assert_eq!(
                std::fs::read(&kept).unwrap(),
                damaged,
                "written into: {why}"
            );
            // Encrypted again it is another file, and the old item's stays as it was. Stored
            // plain it has the same name, so the good file takes its place and mends the old one.
            if sensitive {
                assert_eq!(std::fs::read(&file).unwrap(), damaged, "{why}");
                assert!(lib.store.formats(old).is_err(), "{why}");
            } else {
                assert_eq!(text_of(&lib.store, old), big('a'), "{why}");
            }
            let new = lib
                .store
                .all_items()
                .unwrap()
                .into_iter()
                .find(|i| i.id != old)
                .unwrap();
            assert_eq!(text_of(&lib.store, new.id), big('a'), "{why}");
            assert_eq!(lib.restore(&bytes).expect(&why).items_added, 0, "{why}");
            assert_eq!(lib.count(), 2, "{why}");
        }
    }
}

fn text_of(store: &Store, id: snipdeck_core::ItemId) -> String {
    let formats = store.formats(id).unwrap();
    let Format::Text(content) = formats.primary() else {
        panic!("not text")
    };
    String::from_utf8(store.read(content).unwrap().into_owned()).unwrap()
}
