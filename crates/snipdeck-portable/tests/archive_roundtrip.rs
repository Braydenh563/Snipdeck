//! Export then import: what comes back, in what order, and what the file contains.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]
#![allow(
    unknown_lints,
    clippy::assert_is_empty,
    reason = "`assert!(x.is_empty())` reads fine; the lint is newer than our pinned toolchain"
)]

mod common;

use std::io::Cursor;

use common::*;
use snipdeck_core::{
    CaseMode, FileEntry, Format, Formats, Item, ItemKind, List, ListAccent, ListIcon, Placement,
    Trigger, TriggerEnd, TriggerOptions,
};
use snipdeck_portable::{BoardLayout, ExportOptions, ImportOptions, MergeStrategy, import_archive};
use snipdeck_store::{BlobStore, BoardRepo, ItemRepo, ListRepo, TriggerRepo};

fn keep_boards() -> ImportOptions<'static> {
    ImportOptions {
        layout: BoardLayout::KeepBoards,
        ..ImportOptions::default()
    }
}

/// A restore: what a backup's own import does, so use counts and times carry over.
fn restore_boards() -> ImportOptions<'static> {
    ImportOptions {
        layout: BoardLayout::KeepBoards,
        merge: MergeStrategy::Restore,
        ..ImportOptions::default()
    }
}

fn import(
    store: &mut snipdeck_store::Store,
    bytes: &[u8],
    opts: &ImportOptions<'_>,
) -> snipdeck_portable::ImportReport {
    import_archive(store, Cursor::new(bytes), "backup", at(10_000), opts).unwrap()
}

#[test]
fn round_trip_into_a_fresh_store_is_equal() {
    let original = sample_store();
    let bytes = export_bytes(&original, &ExportOptions::default());

    let mut fresh = store();
    let report = import(&mut fresh, &bytes, &restore_boards());

    assert_same(&snapshot(&fresh), &snapshot(&original));
    assert_eq!(report.boards_added, 2);
    assert_eq!(report.lists_added, 5);
    assert_eq!(report.items_added, 6);
    assert_eq!(report.items_skipped, 0);
    assert!(!report.has_warnings(), "{:?}", report.warnings);
    assert_healthy(&fresh);
    assert_trash_empty(&fresh);
}

#[test]
fn a_triggers_end_and_case_mode_round_trip() {
    let mut original = sample_store();
    let work = original.boards().unwrap().remove(0);
    let replies = original.lists(work.id).unwrap().remove(0);
    let items = original.items(replies.id).unwrap();
    let options = |end, case| TriggerOptions { end, case };
    let kept = [
        ("sig", options(TriggerEnd::Delimiter, CaseMode::Adapt)),
        (";plain", TriggerOptions::default()),
        (";ci", options(TriggerEnd::Immediate, CaseMode::Ignore)),
    ];
    for (item, (text, o)) in items.iter().zip(kept) {
        let t = Trigger::new(text).unwrap().with_options(o);
        original.set_trigger(item.id, Some(&t)).unwrap();
    }
    let bytes = export_bytes(&original, &ExportOptions::default());
    let mut fresh = store();
    let report = import(&mut fresh, &bytes, &keep_boards());
    assert!(!report.has_warnings(), "{:?}", report.warnings);
    let read = |s: &snipdeck_store::Store| {
        let mut all: Vec<(String, TriggerOptions)> = s
            .triggers()
            .unwrap()
            .into_iter()
            .map(|(t, _)| (t.as_str().to_owned(), t.options()))
            .collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    };
    assert_eq!(read(&fresh), read(&original));
    assert_eq!(read(&fresh).len(), 3);
}

#[test]
fn order_is_the_users_order_not_creation_order() {
    let original = sample_store();
    let work = &original.boards().unwrap()[0];
    let replies = &original.lists(work.id).unwrap()[0];
    let titles: Vec<String> = original
        .items(replies.id)
        .unwrap()
        .into_iter()
        .map(|i| i.title)
        .collect();
    assert_eq!(
        titles,
        ["C third in creation", "B", "A"],
        "fixture: B was placed after C"
    );

    let mut fresh = store();
    import(
        &mut fresh,
        &export_bytes(&original, &ExportOptions::default()),
        &keep_boards(),
    );
    let board = &fresh.boards().unwrap()[0];
    let list = &fresh.lists(board.id).unwrap()[0];
    let imported: Vec<String> = fresh
        .items(list.id)
        .unwrap()
        .into_iter()
        .map(|i| i.title)
        .collect();
    assert_eq!(imported, titles);
}

#[test]
fn imported_records_get_new_ids_so_nothing_collides() {
    let original = sample_store();
    let bytes = export_bytes(&original, &ExportOptions::default());
    // Importing into the store it came from: every id would collide if ids were kept.
    let mut same = sample_store();
    let before = item_ids(&same);
    import(&mut same, &bytes, &keep_boards());
    let after = item_ids(&same);
    assert_eq!(after.len(), before.len() * 2);
    let unique: std::collections::HashSet<_> = after.iter().collect();
    assert_eq!(unique.len(), after.len());
    assert_healthy(&same);
}

#[test]
fn default_layout_is_one_new_board_named_after_the_file() {
    let original = sample_store();
    let bytes = export_bytes(&original, &ExportOptions::default());
    let mut fresh = store();
    let report = import_archive(
        &mut fresh,
        Cursor::new(&bytes),
        "my-snippets",
        at(200),
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(report.boards_added, 1);
    let boards = fresh.boards().unwrap();
    assert_eq!(boards.len(), 1);
    assert_eq!(boards[0].name.as_str(), "my-snippets");
    let lists: Vec<String> = fresh
        .lists(boards[0].id)
        .unwrap()
        .iter()
        .map(|l| l.name.to_string())
        .collect();
    // Two source boards, so the lists say where they came from.
    assert_eq!(
        lists,
        [
            "Work / Replies",
            "Work / Files",
            "Work / Empty",
            "Home / Misc",
            "Home / Nothing here"
        ]
    );
    assert_eq!(fresh.all_items().unwrap().len(), 6);
}

#[test]
fn a_single_board_archive_keeps_plain_list_names() {
    let mut one = store();
    let b = board(&mut one, "Only");
    let l = list(&mut one, b.id, "Notes");
    text_item(&mut one, l.id, "x", "y");
    let bytes = export_bytes(&one, &ExportOptions::default());
    let mut fresh = store();
    import(&mut fresh, &bytes, &ImportOptions::default());
    let board = &fresh.boards().unwrap()[0];
    assert_eq!(board.name.as_str(), "backup");
    assert_eq!(fresh.lists(board.id).unwrap()[0].name.as_str(), "Notes");
}

#[test]
fn board_name_option_wins() {
    let bytes = export_bytes(&sample_store(), &ExportOptions::default());
    let mut fresh = store();
    let opts = ImportOptions {
        board_name: Some("  From Alice\n".to_owned()),
        ..ImportOptions::default()
    };
    import(&mut fresh, &bytes, &opts);
    assert_eq!(fresh.boards().unwrap()[0].name.as_str(), "From Alice");
}

#[test]
fn skip_duplicates_skips_by_content_not_by_title() {
    let original = sample_store();
    let bytes = export_bytes(&original, &ExportOptions::default());

    let mut target = sample_store();
    let opts = ImportOptions {
        merge: MergeStrategy::SkipDuplicates,
        ..keep_boards()
    };
    let report = import(&mut target, &bytes, &opts);
    assert_eq!((report.items_added, report.items_skipped), (0, 6));
    assert_eq!(
        report.boards_added, 0,
        "an import with nothing new creates no board"
    );
    assert_eq!(counts(&target), counts(&original));

    // One item with the same title but new content is imported; one with new title and old
    // content is skipped.
    let mut changed = sample_store();
    let work = changed.boards().unwrap().remove(0);
    let replies = changed.lists(work.id).unwrap().remove(0);
    let wifi_board = changed.boards().unwrap().remove(1);
    let misc = changed.lists(wifi_board.id).unwrap().remove(0);
    text_item(
        &mut changed,
        replies.id,
        "C third in creation",
        "different body",
    );
    text_item(&mut changed, misc.id, "renamed wifi", "hunter-wifi-pass");
    let bytes = export_bytes(&changed, &ExportOptions::default());
    let report = import(&mut target, &bytes, &opts);
    assert_eq!((report.items_added, report.items_skipped), (1, 7));
    assert_eq!(report.boards_added, 1);
    assert_eq!(counts(&target).2, 7);
}

#[test]
fn skip_duplicates_keeps_repeats_inside_the_archive_and_adds_nothing_twice() {
    let mut s = store();
    let b = board(&mut s, "B");
    let l = list(&mut s, b.id, "L");
    text_item(&mut s, l.id, "one", "same");
    text_item(&mut s, l.id, "two", "same");
    text_item(&mut s, l.id, "three", "other");
    let bytes = export_bytes(&s, &ExportOptions::default());
    let mut fresh = store();
    let opts = ImportOptions {
        merge: MergeStrategy::SkipDuplicates,
        ..ImportOptions::default()
    };
    let report = import(&mut fresh, &bytes, &opts);
    assert_eq!((report.items_added, report.items_skipped), (3, 0));
    let again = import(&mut fresh, &bytes, &opts);
    assert_eq!((again.items_added, again.items_skipped), (0, 3));
}

/// There is no board cap: an import adds its boards to any number already there.
#[test]
fn an_import_is_never_refused_for_the_number_of_boards() {
    let bytes = export_bytes(&sample_store(), &ExportOptions::default());
    let mut target = store();
    for name in ["a", "b", "c", "d", "e"] {
        board(&mut target, name);
    }
    let report = import(&mut target, &bytes, &keep_boards());
    assert_eq!(report.boards_added, 2);
    assert_eq!(target.boards().unwrap().len(), 7);
    assert!(!report.has_warnings());
}

#[test]
fn the_archive_is_a_zip_with_the_documented_entries() {
    let bytes = export_bytes(&sample_store(), &ExportOptions::default());
    let map = entries(&bytes);
    assert!(map.contains_key("manifest.json"));
    assert!(map.contains_key("items.json"));
    let assets: Vec<&String> = map.keys().filter(|k| k.starts_with("assets/")).collect();
    assert_ne!(assets.len(), 0);
    for (name, content) in &map {
        if let Some(hash) = name.strip_prefix("assets/") {
            assert_eq!(hash.len(), 64);
            assert_eq!(
                blake3::hash(content).to_hex().as_str(),
                hash,
                "asset name is its hash"
            );
        }
    }
    let manifest: serde_json::Value = serde_json::from_slice(&map["manifest.json"]).unwrap();
    assert_eq!(manifest["format"], "snipdeck-archive");
    assert_eq!(manifest["format_version"], "1.4");
    assert_eq!(manifest["counts"]["boards"], 2);
    assert_eq!(manifest["counts"]["lists"], 5);
    assert_eq!(manifest["counts"]["items"], 6);
    assert_eq!(
        manifest["counts"]["tags"], 2,
        "the unused tag is not exported"
    );
    assert_eq!(manifest["counts"]["assets"], assets.len());
    assert!(
        manifest["created_at"]
            .as_str()
            .unwrap()
            .starts_with("2027-")
    );
    assert!(manifest.get("encryption").is_none());
}

#[test]
fn identical_payloads_share_one_asset() {
    let mut s = store();
    let b = board(&mut s, "B");
    let l = list(&mut s, b.id, "L");
    for i in 0..5 {
        text_item(&mut s, l.id, &format!("t{i}"), "same text");
    }
    let map = entries(&export_bytes(&s, &ExportOptions::default()));
    assert_eq!(map.keys().filter(|k| k.starts_with("assets/")).count(), 1);
}

#[test]
fn an_empty_library_round_trips() {
    let bytes = export_bytes(&store(), &ExportOptions::default());
    let mut fresh = store();
    let report = import(&mut fresh, &bytes, &ImportOptions::default());
    assert_eq!(
        report.boards_added, 1,
        "the default layout still creates its board"
    );
    assert_eq!(counts(&fresh), (1, 0, 0, 0));
    let mut kept = store();
    import(&mut kept, &bytes, &keep_boards());
    assert_eq!(counts(&kept), (0, 0, 0, 0));
}

#[test]
fn trashed_records_are_not_exported() {
    use snipdeck_core::Timestamp;
    use snipdeck_store::{TrashRepo, Trashable};
    let mut s = sample_store();
    let work = s.boards().unwrap().remove(0);
    let replies = s.lists(work.id).unwrap().remove(0);
    let gone = s.items(replies.id).unwrap().remove(0);
    s.trash(
        Trashable::Item(gone.id),
        Timestamp::from_second(1_800_000_050).unwrap(),
    )
    .unwrap();
    let mut fresh = store();
    import(
        &mut fresh,
        &export_bytes(&s, &ExportOptions::default()),
        &keep_boards(),
    );
    assert_eq!(counts(&fresh).2, 5);
    let titles: Vec<String> = snapshot(&fresh).boards[0].lists[0]
        .items
        .iter()
        .map(|i| i.title.clone())
        .collect();
    assert_eq!(titles, ["B", "A"]);
}

#[test]
fn export_to_path_is_atomic_and_replaces_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.snipdeck");
    std::fs::write(&path, b"old contents").unwrap();
    let s = sample_store();
    snipdeck_portable::export_to_path(&s, at(5), &ExportOptions::default(), &path).unwrap();
    let mut fresh = store();
    snipdeck_portable::import_archive_path(&mut fresh, &path, at(10_000), &restore_boards())
        .unwrap();
    assert_same(&snapshot(&fresh), &snapshot(&s));
    let leftovers: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(leftovers, [std::ffi::OsString::from("out.snipdeck")]);
    // The default board name comes from the file name.
    let mut named = store();
    snipdeck_portable::import_archive_path(&mut named, &path, at(6), &ImportOptions::default())
        .ok();
    assert!(
        named
            .boards()
            .unwrap()
            .iter()
            .any(|b| b.name.as_str() == "out")
    );
}

/// More distinct assets than a classic zip directory can count (65 535), which makes the writer
/// use zip64 records. Slow in a debug build, so run it on demand:
/// `cargo test -p snipdeck-portable -- --ignored` (about two minutes).
#[test]
#[ignore = "slow: writes 70 000 items"]
fn a_library_with_more_than_65535_assets_round_trips_through_zip64() {
    let mut s = store();
    let b = board(&mut s, "Big");
    let l = list(&mut s, b.id, "Big list");
    for i in 0..70_000 {
        text_item(
            &mut s,
            l.id,
            &format!("item {i}"),
            &format!("body number {i}"),
        );
    }
    let bytes = export_bytes(&s, &ExportOptions::default());
    let mut fresh = store();
    let report = import(&mut fresh, &bytes, &keep_boards());
    assert_eq!(report.items_added, 70_000);
    assert_eq!(counts(&fresh), (1, 1, 70_000, 0));
    assert_healthy(&fresh);
}

// audit 4 data 4: a list moved to another board since the backup is found by its id, not made again in the old board.
#[test]
fn a_restore_finds_a_list_that_moved_to_another_board() {
    let mut lib = sample_store();
    let bytes = export_bytes(&lib, &ExportOptions::default());
    let boards = lib.boards().unwrap();
    let (from, to) = (boards[0].id, boards[1].id);
    let moved = lib.lists(from).unwrap().remove(0);
    let at = snipdeck_core::Placement::Last;
    lib.move_list(moved.id, to, at).unwrap();
    let count = |s: &snipdeck_store::Store| {
        s.boards()
            .unwrap()
            .iter()
            .map(|b| s.lists(b.id).unwrap().len())
            .sum::<usize>()
    };
    let before = count(&lib);
    let report = import(&mut lib, &bytes, &restore_boards());
    assert_eq!(report.lists_added, 0, "{report:?}");
    assert_eq!(count(&lib), before, "no empty duplicate");
}

#[test]
fn a_very_compressible_file_comes_back_byte_for_byte() {
    let zeros = vec![0_u8; 8 * 1024 * 1024];
    let mut original = store();
    let work = board(&mut original, "Work");
    let files = list(&mut original, work.id, "Files");
    let item = Item::new(files.id, "Blank image".to_owned(), ItemKind::File, at(1));
    let content = original.put(zeros.clone()).unwrap();
    let entry = FileEntry::new("blank.bmp", content).unwrap();
    let formats = Formats::new(vec![Format::Files(vec![entry])]).unwrap();
    original
        .insert_item(&item, &formats, Placement::Last)
        .unwrap();
    let bytes = export_bytes(&original, &ExportOptions::default());

    let mut fresh = store();
    let report = import(&mut fresh, &bytes, &restore_boards());

    assert!(!report.has_warnings(), "{:?}", report.warnings);
    assert_eq!(report.items_added, 1);
    let stored = fresh.formats(first_item(&fresh).id).unwrap();
    let Some(Format::Files(entries)) = stored.iter().next() else {
        panic!("a File item");
    };
    let back = fresh.read(entries[0].content()).unwrap();
    assert!(back == zeros, "the bytes changed: {} of them", back.len());
}

/// Audit 6 row 67: boards made one keep their colour and icon, on the new board when there is one of
/// them and on their lists when there are several.
#[test]
fn merged_boards_keep_their_colour_and_icon() {
    let mut original = store();
    let mut work = board(&mut original, "Work");
    work.accent = Some(ListAccent::Red);
    work.icon = Some(ListIcon::Briefcase);
    original.update_board(&work).unwrap();
    list(&mut original, work.id, "Plain");
    let mut own = List::new(work.id, name("Own"), at(2));
    own.accent = Some(ListAccent::Blue);
    own.icon = Some(ListIcon::Folder);
    original.insert_list(&own, Placement::Last).unwrap();

    let look = |bytes: &[u8]| {
        let mut fresh = store();
        import(&mut fresh, bytes, &ImportOptions::default());
        let board = fresh.boards().unwrap().remove(0);
        let lists: Vec<_> = fresh
            .lists(board.id)
            .unwrap()
            .into_iter()
            .map(|l| (l.accent, l.icon))
            .collect();
        ((board.accent, board.icon), lists)
    };
    let red = (Some(ListAccent::Red), Some(ListIcon::Briefcase));
    let blue = (Some(ListAccent::Blue), Some(ListIcon::Folder));

    let one = export_bytes(&original, &ExportOptions::default());
    assert_eq!(look(&one), (red, vec![(None, None), blue]));

    let home = board(&mut original, "Home");
    list(&mut original, home.id, "Misc");
    let two = export_bytes(&original, &ExportOptions::default());
    assert_eq!(look(&two), ((None, None), vec![red, blue, (None, None)]));
}
