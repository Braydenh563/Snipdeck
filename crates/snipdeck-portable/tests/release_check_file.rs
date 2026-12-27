//! The backup the Windows 1.0 check restores (`tools/windows-test/release/check.snipdeck`) is a
//! whole archive this build restores, and holds what the check's scripts look for.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use common::*;
use snipdeck_core::{Content, Format};
use snipdeck_portable::{BoardLayout, ImportOptions, MergeStrategy, import_archive};
use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, TriggerRepo};

fn check_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/windows-test")
}

#[test]
fn the_prepared_backup_restores_with_its_items_and_trigger() {
    let file = std::fs::File::open(check_dir().join("release/check.snipdeck")).unwrap();
    let mut library = store();
    let options = ImportOptions {
        layout: BoardLayout::KeepBoards,
        merge: MergeStrategy::Restore,
        ..ImportOptions::default()
    };
    let report = import_archive(&mut library, file, "check", at(200), &options).unwrap();
    assert!(!report.has_warnings(), "{:?}", report.warnings);
    assert_healthy(&library);

    let boards = library.boards().unwrap();
    assert_eq!(boards.len(), 1);
    assert_eq!(boards[0].name.as_str(), "Checks");
    let lists = library.lists(boards[0].id).unwrap();
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0].name.as_str(), "Checks");

    // The scripts compare what was pasted with these texts, so they must be the same in both.
    let script = std::fs::read_to_string(check_dir().join("auto/rc.ps1")).unwrap();
    let mut titles = Vec::new();
    for item in library.items(lists[0].id).unwrap() {
        let formats = library.formats(item.id).unwrap();
        let Some(Format::Text(Content::Inline(text))) = formats.iter().next() else {
            panic!("{}: not a short text", item.title);
        };
        let text = std::str::from_utf8(text.as_bytes()).unwrap();
        assert!(
            script.contains(&format!("'{}' = '{text}'", item.title)),
            "auto/rc.ps1 expects another text for {}",
            item.title
        );
        let trigger = library.trigger_of(item.id).unwrap().map(|t| t.to_string());
        titles.push((item.title, trigger, item.sensitive));
    }
    let expected = [
        ("Check one", None),
        ("Check two", Some(";rc".to_owned())),
        ("Check command", None),
        ("Check secret", None),
    ]
    .map(|(title, trigger)| (title.to_owned(), trigger, false));
    assert_eq!(titles, expected);
}
