//! Property tests for the `.snipdeck` round trip: a random library exported and imported into an
//! empty library comes back equal, and importing the same export a second time adds nothing.
//!
//! 48 cases: each builds an in-memory library of up to 3 boards x 3 lists x 4 items and does two
//! zip round trips, which is a few milliseconds a case.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use std::io::Cursor;

use common::*;
use proptest::prelude::*;
use snipdeck_core::{Format, Formats, Item, ItemKind, Placement, Tag};
use snipdeck_portable::{BoardLayout, ImportOptions, MergeStrategy, import_archive};
use snipdeck_store::{ItemRepo, Store};

#[derive(Debug, Clone)]
struct ItemSpec {
    title: String,
    body: String,
    html: Option<String>,
    pinned: bool,
    tags: Vec<usize>,
    use_count: u32,
}

#[derive(Debug, Clone)]
struct ListSpec {
    items: Vec<ItemSpec>,
}

type BoardSpec = Vec<ListSpec>;

const TAG_POOL: [&str; 3] = ["mail", "Urgent", "ideas"];

fn item_spec() -> impl Strategy<Value = ItemSpec> {
    (
        // Printable text including non-ASCII; titles may repeat and may be empty.
        "\\PC{0,16}",
        "\\PC{0,40}",
        proptest::option::of("<b>\\PC{0,12}</b>"),
        any::<bool>(),
        proptest::collection::vec(0..TAG_POOL.len(), 0..3),
        0u32..50,
    )
        .prop_map(|(title, body, html, pinned, tags, use_count)| ItemSpec {
            title,
            body,
            html,
            pinned,
            tags,
            use_count,
        })
}

fn library() -> impl Strategy<Value = Vec<BoardSpec>> {
    let list = proptest::collection::vec(item_spec(), 0..4).prop_map(|items| ListSpec { items });
    let board = proptest::collection::vec(list, 0..4);
    proptest::collection::vec(board, 0..4)
}

/// Builds the library. Board names and list names within a board are unique (`B0`, `L1`, ...):
/// a restore reuses boards and lists by name, so two with one name would merge by design.
fn build(spec: &[BoardSpec]) -> Store {
    let mut s = store();
    let tags: Vec<Tag> = TAG_POOL.iter().map(|t| tag(&mut s, t)).collect();
    for (bi, lists) in spec.iter().enumerate() {
        let b = board(&mut s, &format!("B{bi}"));
        for (li, l) in lists.iter().enumerate() {
            let list = list(&mut s, b.id, &format!("L{li}"));
            for (ii, it) in l.items.iter().enumerate() {
                let mut item = Item::new(
                    list.id,
                    it.title.clone(),
                    ItemKind::Text,
                    at(10 + i64::try_from(ii).unwrap()),
                );
                item.preview = Item::preview_of(&it.body, false);
                item.pinned = it.pinned;
                item.use_count = it.use_count;
                item.tags = it.tags.iter().map(|&t| tags[t].id).collect();
                let mut formats = vec![Format::Text(inline(&it.body))];
                if let Some(h) = &it.html {
                    formats.insert(0, Format::Html(inline(h)));
                }
                s.insert_item(&item, &Formats::new(formats).unwrap(), Placement::Last)
                    .unwrap();
            }
        }
    }
    s
}

fn restore() -> ImportOptions<'static> {
    ImportOptions {
        layout: BoardLayout::KeepBoards,
        merge: MergeStrategy::Restore,
        ..ImportOptions::default()
    }
}

fn run_import(
    s: &mut Store,
    bytes: &[u8],
    opts: &ImportOptions<'_>,
) -> snipdeck_portable::ImportReport {
    import_archive(s, Cursor::new(bytes), "p", at(10_000), opts).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// Export then import into an empty library equals the original library.
    #[test]
    fn export_then_import_into_an_empty_library_is_the_original(spec in library()) {
        let original = build(&spec);
        let bytes = export_bytes(&original, &snipdeck_portable::ExportOptions::default());
        let mut fresh = store();
        let report = run_import(&mut fresh, &bytes, &restore());
        prop_assert!(!report.has_warnings(), "{:?}", report.warnings);
        assert_same(&snapshot(&fresh), &snapshot(&original));
        // Tags are by name: the ones items use come back (unused ones need not).
        assert_healthy(&fresh);
    }

    /// Importing the same export a second time (a restore) adds nothing and changes nothing.
    #[test]
    fn importing_the_same_export_twice_adds_nothing(spec in library()) {
        let original = build(&spec);
        let bytes = export_bytes(&original, &snipdeck_portable::ExportOptions::default());
        let mut lib = store();
        run_import(&mut lib, &bytes, &restore());
        let once = snapshot(&lib);
        let counts_once = counts(&lib);
        let report = run_import(&mut lib, &bytes, &restore());
        prop_assert_eq!(report.items_added, 0);
        prop_assert_eq!(report.boards_added, 0);
        prop_assert_eq!(report.lists_added, 0);
        prop_assert_eq!(counts(&lib), counts_once);
        assert_same(&snapshot(&lib), &once);
        assert_healthy(&lib);
    }

    /// The skip-duplicates merge is idempotent too: the second pass adds no item.
    #[test]
    fn skip_duplicates_twice_adds_nothing(spec in library()) {
        let original = build(&spec);
        let bytes = export_bytes(&original, &snipdeck_portable::ExportOptions::default());
        let opts = ImportOptions {
            layout: BoardLayout::KeepBoards,
            merge: MergeStrategy::SkipDuplicates,
            ..ImportOptions::default()
        };
        let mut lib = store();
        run_import(&mut lib, &bytes, &opts);
        let counts_once = counts(&lib);
        let report = run_import(&mut lib, &bytes, &opts);
        prop_assert_eq!(report.items_added, 0);
        prop_assert_eq!(counts(&lib).2, counts_once.2);
        assert_healthy(&lib);
    }
}
