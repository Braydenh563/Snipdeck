//! Restoring a Snipdeck backup (DATA-1, DATA-2): items are matched by where they are and what
//! they are, never by content alone, and each goes back into its own board and list.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use std::io::Cursor;

use common::*;
use snipdeck_core::{Board, Item, Placement, Trigger};
use snipdeck_portable::{
    BoardLayout, ExportOptions, ImportOptions, MergeStrategy, decode_archive, export_to_writer,
    import_archive,
};
use snipdeck_store::{
    BoardRepo, ItemRepo, ListRepo, Store, TagRepo, TrashRepo, Trashable, TriggerRepo,
};

fn backup_of(store: &Store) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    export_to_writer(store, at(0), &ExportOptions::default(), &mut out).unwrap();
    out.into_inner()
}

fn restore(store: &mut Store, bytes: &[u8]) -> snipdeck_portable::ImportReport {
    let options = ImportOptions {
        layout: BoardLayout::KeepBoards,
        merge: MergeStrategy::Restore,
        ..ImportOptions::default()
    };
    import_archive(
        store,
        Cursor::new(bytes.to_vec()),
        "backup",
        at(50),
        &options,
    )
    .unwrap()
}

fn board_names(s: &Store) -> Vec<String> {
    s.boards()
        .unwrap()
        .iter()
        .map(|b| b.name.to_string())
        .collect()
}

fn live_items(s: &Store) -> usize {
    s.boards()
        .unwrap()
        .iter()
        .flat_map(|b| s.lists(b.id).unwrap())
        .map(|l| s.items(l.id).unwrap().len())
        .sum()
}

#[test]
fn two_items_with_the_same_text_both_come_back_with_their_triggers() {
    let mut s = store();
    let b = board(&mut s, "Work");
    let a = list(&mut s, b.id, "A");
    let c = list(&mut s, b.id, "C");
    let first = text_item(&mut s, a.id, "Signature", "Best regards");
    let second = text_item(&mut s, c.id, "Sign-off", "Best regards");
    s.set_trigger(first.id, Some(&Trigger::new(";br").unwrap()))
        .unwrap();
    s.set_trigger(second.id, Some(&Trigger::new(";ty").unwrap()))
        .unwrap();
    let bytes = backup_of(&s);

    let mut fresh = store();
    let report = restore(&mut fresh, &bytes);
    assert_eq!(report.items_added, 2);
    assert_eq!(report.duplicates_skipped, 0);
    assert_eq!(live_items(&fresh), 2);
    assert_eq!(fresh.triggers().unwrap().len(), 2);
}

#[test]
fn a_missing_item_goes_back_into_its_own_list_and_no_board_is_added() {
    let mut s = sample_store();
    let bytes = backup_of(&s);
    let boards_before = board_names(&s);
    let lists_before: usize = s
        .boards()
        .unwrap()
        .iter()
        .map(|b| s.lists(b.id).unwrap().len())
        .sum();
    let wifi = first_by_title(&s, "Wifi");
    s.trash(Trashable::Item(wifi), at(100)).unwrap();
    let items_before = live_items(&s);

    let report = restore(&mut s, &bytes);
    assert_eq!(report.items_added, 1, "{report:?}");
    assert_eq!((report.boards_added, report.lists_added), (0, 0));
    assert_eq!(board_names(&s), boards_before, "no second Home board");
    let lists_after: usize = s
        .boards()
        .unwrap()
        .iter()
        .map(|b| s.lists(b.id).unwrap().len())
        .sum();
    assert_eq!(lists_after, lists_before);
    assert_eq!(live_items(&s), items_before + 1);
    let home = s
        .boards()
        .unwrap()
        .into_iter()
        .find(|b| b.name.as_str() == "Home")
        .unwrap();
    let misc = s
        .lists(home.id)
        .unwrap()
        .into_iter()
        .find(|l| l.name.as_str() == "Misc")
        .unwrap();
    assert_eq!(s.items(misc.id).unwrap().len(), 1, "back in Home / Misc");
}

#[test]
fn restoring_into_an_unchanged_library_adds_nothing() {
    let mut s = sample_store();
    let bytes = backup_of(&s);
    let report = restore(&mut s, &bytes);
    assert_eq!(
        (
            report.items_added,
            report.boards_added,
            report.lists_added,
            report.tags_added
        ),
        (0, 0, 0, 0)
    );
}

#[test]
fn identical_items_in_one_list_are_matched_one_for_one() {
    let mut s = store();
    let b = board(&mut s, "Work");
    let l = list(&mut s, b.id, "A");
    text_item(&mut s, l.id, "Same", "same text");
    let second = text_item(&mut s, l.id, "Same", "same text");
    let bytes = backup_of(&s);
    s.trash(Trashable::Item(second.id), at(100)).unwrap();
    let report = restore(&mut s, &bytes);
    assert_eq!(report.items_added, 1);
    assert_eq!(live_items(&s), 2);
}

#[test]
fn a_foreign_import_still_skips_content_duplicates() {
    let mut s = store();
    let b = board(&mut s, "Work");
    let l = list(&mut s, b.id, "A");
    text_item(&mut s, l.id, "One", "same text");
    let mut other = store();
    let ob = board(&mut other, "X");
    let ol = list(&mut other, ob.id, "Y");
    text_item(&mut other, ol.id, "Different title", "same text");
    let bytes = backup_of(&other);
    let options = ImportOptions {
        merge: MergeStrategy::SkipDuplicates,
        ..ImportOptions::default()
    };
    let report = import_archive(&mut s, Cursor::new(bytes), "x", at(60), &options).unwrap();
    assert_eq!((report.items_added, report.duplicates_skipped), (0, 1));
}

/// M19: a restore ignores the Trash, so an item trashed since the backup comes back as a copy
/// and the Trash still holds the original. The report says how many of those there are.
#[test]
fn a_restored_item_that_is_also_in_the_trash_is_counted() {
    let mut s = sample_store();
    let bytes = backup_of(&s);
    let wifi = first_by_title(&s, "Wifi");
    s.trash(Trashable::Item(wifi), at(100)).unwrap();

    let options = ImportOptions {
        layout: BoardLayout::KeepBoards,
        merge: MergeStrategy::Restore,
        ..ImportOptions::default()
    };
    let decoded = decode_archive(Cursor::new(bytes.clone()), "backup", at(50), &options).unwrap();
    let previewed = decoded.preview(&s, None).unwrap();
    assert_eq!((previewed.items_added, previewed.in_trash), (1, 1));

    let report = restore(&mut s, &bytes);
    assert_eq!((report.items_added, report.in_trash), (1, 1), "{report:?}");
    // Nothing is left to add the second time, so there is nothing to say about the Trash.
    let again = restore(&mut s, &bytes);
    assert_eq!((again.items_added, again.in_trash), (0, 0));
}

/// An item inside a trashed list or board is in the Trash too, though the Trash lists only the
/// container: the count counts it.
#[test]
fn a_restored_item_inside_a_trashed_list_is_counted_as_in_the_trash() {
    let mut s = sample_store();
    let bytes = backup_of(&s);
    let wifi = first_by_title(&s, "Wifi");
    let list = s.item(wifi).unwrap().list_id;
    let inside = s.items(list).unwrap().len();
    s.trash(Trashable::List(list), at(100)).unwrap();

    let options = ImportOptions {
        layout: BoardLayout::KeepBoards,
        merge: MergeStrategy::Restore,
        ..ImportOptions::default()
    };
    let decoded = decode_archive(Cursor::new(bytes), "backup", at(50), &options).unwrap();
    let previewed = decoded.preview(&s, None).unwrap();
    assert_eq!(previewed.in_trash, inside, "{previewed:?}");
}

/// An import that skips duplicates names only the items it adds: one whose text is both live
/// and in the Trash is skipped, so it is not a twin worth naming.
#[test]
fn a_skipped_duplicate_is_not_counted_as_a_trash_twin() {
    let mut src = store();
    let sb = board(&mut src, "From");
    let sl = list(&mut src, sb.id, "L");
    text_item(&mut src, sl.id, "Live and trashed", "same as live");
    text_item(&mut src, sl.id, "Only trashed", "same as trashed");
    text_item(&mut src, sl.id, "Brand new", "nothing like it");
    let bytes = backup_of(&src);

    let mut s = store();
    let b = board(&mut s, "Mine");
    let l = list(&mut s, b.id, "L");
    text_item(&mut s, l.id, "Kept", "same as live");
    let copy = text_item(&mut s, l.id, "Copy", "same as live");
    let gone = text_item(&mut s, l.id, "Gone", "same as trashed");
    s.trash(Trashable::Item(copy.id), at(100)).unwrap();
    s.trash(Trashable::Item(gone.id), at(100)).unwrap();

    let options = ImportOptions {
        merge: MergeStrategy::SkipDuplicates,
        ..ImportOptions::default()
    };
    let report = import_archive(&mut s, Cursor::new(bytes), "x", at(60), &options).unwrap();
    assert_eq!(
        (
            report.items_added,
            report.duplicates_skipped,
            report.in_trash
        ),
        (2, 1, 1),
        "{report:?}"
    );
}

#[test]
fn a_restore_into_a_library_with_an_empty_trash_says_nothing_about_it() {
    let s = sample_store();
    let bytes = backup_of(&s);
    let mut fresh = store();
    let report = restore(&mut fresh, &bytes);
    assert!(report.items_added > 0);
    assert_eq!(report.in_trash, 0);
}

fn first_by_title(s: &Store, title: &str) -> snipdeck_core::ItemId {
    s.boards()
        .unwrap()
        .iter()
        .flat_map(|b| s.lists(b.id).unwrap())
        .flat_map(|l| s.items(l.id).unwrap())
        .find(|i| i.title == title)
        .unwrap()
        .id
}

/// DATA-3: a backup holds the whole library but the Trash: unused tags and empty boards and
/// lists too.
#[test]
fn a_backup_keeps_unused_tags_and_empty_boards_and_lists() {
    let mut s = store();
    let b = board(&mut s, "Work");
    let _empty_list = list(&mut s, b.id, "Nothing yet");
    let _empty_board = board(&mut s, "Archive");
    tag(&mut s, "unused");
    let options = snipdeck_portable::ExportOptions {
        every_tag: true,
        ..ExportOptions::default()
    };
    let mut out = Cursor::new(Vec::new());
    export_to_writer(&s, at(0), &options, &mut out).unwrap();

    let mut fresh = store();
    let report = restore(&mut fresh, &out.into_inner());
    assert_eq!(board_names(&fresh), ["Work", "Archive"]);
    assert_eq!(fresh.tags().unwrap().len(), 1);
    assert_eq!(report.tags_added, 1);
    let lists: usize = fresh
        .boards()
        .unwrap()
        .iter()
        .map(|b| fresh.lists(b.id).unwrap().len())
        .sum();
    assert_eq!(lists, 1);
}

#[test]
fn an_ordinary_export_still_leaves_unused_tags_out() {
    let mut s = store();
    board(&mut s, "Work");
    tag(&mut s, "unused");
    let bytes = backup_of(&s);
    let mut fresh = store();
    restore(&mut fresh, &bytes);
    assert_eq!(fresh.tags().unwrap(), []);
}

#[test]
fn an_item_renamed_and_moved_since_the_backup_is_not_added_again() {
    let mut s = store();
    let b = board(&mut s, "Work");
    let a = list(&mut s, b.id, "A");
    let c = list(&mut s, b.id, "C");
    let it = text_item(&mut s, a.id, "Signature", "Best regards");
    let bytes = backup_of(&s);

    let mut moved = s.item(it.id).unwrap();
    moved.title = "Sign-off".to_owned();
    s.update_item(&moved, None).unwrap();
    s.move_item(it.id, c.id, snipdeck_core::Placement::Last)
        .unwrap();
    let mut renamed = s.board(b.id).unwrap();
    renamed.name = name("Job");
    s.update_board(&renamed).unwrap();

    let report = restore(&mut s, &bytes);
    assert_eq!(report.items_added, 0);
    assert_eq!(live_items(&s), 1);
    assert_eq!(board_names(&s), vec!["Job".to_owned()]);
}

/// Audit 4 M3: an item whose text was overwritten since the backup is the same id but not the same
/// content, so the restore brings the backup's text back as a copy instead of calling it "already there".
#[test]
fn an_item_whose_text_changed_since_the_backup_comes_back_as_a_copy() {
    let mut s = store();
    let b = board(&mut s, "Work");
    let a = list(&mut s, b.id, "A");
    let it = text_item(&mut s, a.id, "Signature", "Best regards");
    let bytes = backup_of(&s);

    let mut edited = s.item(it.id).unwrap();
    edited.preview = Item::preview_of("Cheers", false);
    s.update_item(&edited, Some(&text_formats("Cheers")))
        .unwrap();

    let report = restore(&mut s, &bytes);
    assert_eq!(report.items_added, 1, "the old text is added back");
    assert_eq!(live_items(&s), 2);
}

/// The oldest live board: the home board, the one the store refuses to trash (M4).
fn home_of(s: &Store) -> snipdeck_core::Board {
    s.boards()
        .unwrap()
        .into_iter()
        .min_by_key(|b| (b.created_at, b.id))
        .unwrap()
}

#[test]
fn a_restored_older_board_does_not_become_the_home_board() {
    // The backup comes from a library whose "Work" board is older than the new install's home.
    let old = sample_store();
    let work = old
        .boards()
        .unwrap()
        .into_iter()
        .find(|b| b.name.as_str() == "Work")
        .unwrap();
    let bytes = backup_of(&old);

    let mut fresh = store();
    let home = Board::new(name("Home"), at(10_000));
    fresh.insert_board(&home, Placement::Last).unwrap();
    assert!(work.created_at < home.created_at);

    let report = restore(&mut fresh, &bytes);
    assert_eq!(report.boards_added, 1, "{report:?}");
    assert_eq!(home_of(&fresh).id, home.id, "the home board stays put");
    // The store agrees: the restored board can be trashed (it is not home), the home one not.
    let restored = fresh
        .boards()
        .unwrap()
        .into_iter()
        .find(|b| b.name.as_str() == "Work")
        .unwrap();
    assert!(restored.created_at > home.created_at);
    assert!(restored.updated_at >= restored.created_at);
    fresh
        .trash(Trashable::Board(restored.id), at(10_100))
        .unwrap();
}

#[test]
fn a_restore_into_an_empty_library_keeps_the_archive_dates() {
    let mut old = sample_store();
    let bytes = backup_of(&old);
    let work = old
        .boards()
        .unwrap()
        .into_iter()
        .find(|b| b.name.as_str() == "Work")
        .unwrap();
    let mut fresh = store();
    restore(&mut fresh, &bytes);
    let restored = fresh.boards().unwrap().into_iter().next().unwrap();
    assert_eq!(restored.created_at, work.created_at);
    let _ = &mut old;
}

#[test]
fn restored_boards_older_than_home_keep_their_order_among_themselves() {
    let mut old = store();
    for (n, secs) in [("Alpha", 1), ("Beta", 2), ("Gamma", 3)] {
        old.insert_board(&Board::new(name(n), at(secs)), Placement::Last)
            .unwrap();
    }
    let bytes = backup_of(&old);

    let mut fresh = store();
    let home = Board::new(name("Home"), at(10_000));
    fresh.insert_board(&home, Placement::Last).unwrap();
    restore(&mut fresh, &bytes);

    let mut made: Vec<_> = fresh
        .boards()
        .unwrap()
        .into_iter()
        .filter(|b| b.id != home.id)
        .collect();
    made.sort_by_key(|b| (b.created_at, b.id));
    let names: Vec<_> = made.iter().map(|b| b.name.as_str().to_owned()).collect();
    assert_eq!(names, ["Alpha", "Beta", "Gamma"]);
    assert!(made[0].created_at > home.created_at);
    assert!(made[0].created_at < made[1].created_at);
    assert!(made[1].created_at < made[2].created_at);
    assert_eq!(home_of(&fresh).id, home.id);
}

// ---- Two equal items (audit round 7, D7-3) --------------------------------------------------

fn delete_for_good(s: &mut Store, id: snipdeck_core::ItemId) {
    s.trash(Trashable::Item(id), at(20)).unwrap();
    s.purge_entry(Trashable::Item(id)).unwrap();
}

/// Two items of one list with the same title and text; only their triggers, tags and labels
/// differ. Whichever is deleted for good comes back with its own, once.
#[test]
fn the_lost_one_of_two_equal_items_comes_back_with_its_trigger_tags_and_label() {
    use snipdeck_core::ItemLabel;

    for lost in [0, 1] {
        let mut s = store();
        let b = board(&mut s, "Work");
        let replies = list(&mut s, b.id, "Replies");
        let elsewhere = list(&mut s, b.id, "Elsewhere");
        let marks = [
            (";one", "first", ItemLabel::Blue),
            (";two", "second", ItemLabel::Green),
        ];
        let tags = marks.map(|(_, t, _)| tag(&mut s, t).id);
        let ids: Vec<_> = marks
            .iter()
            .zip(tags)
            .map(|((code, _, label), tag)| {
                let mut item = text_item(&mut s, replies.id, "Thanks", "Thank you!");
                item.label = Some(*label);
                item.tags.insert(tag);
                s.update_item(&item, None).unwrap();
                s.set_trigger(item.id, Some(&Trigger::new(code).unwrap()))
                    .unwrap();
                item.id
            })
            .collect();
        let bytes = backup_of(&s);
        delete_for_good(&mut s, ids[lost]);

        assert_eq!(restore(&mut s, &bytes).items_added, 1, "lost {lost}");
        let back = s
            .items(replies.id)
            .unwrap()
            .into_iter()
            .find(|i| i.id != ids[1 - lost])
            .unwrap();
        assert_eq!(back.label, Some(marks[lost].2), "lost {lost}");
        assert_eq!(back.tags, [tags[lost]].into(), "lost {lost}");
        let code = s
            .triggers()
            .unwrap()
            .into_iter()
            .find(|(_, id)| *id == back.id)
            .map(|(code, _)| code.as_str().to_owned());
        assert_eq!(code.as_deref(), Some(marks[lost].0), "lost {lost}");

        assert_eq!(restore(&mut s, &bytes).items_added, 0, "lost {lost}");
        // Nor after the one that kept its id has been moved: its place is where it is now.
        s.move_item(ids[1 - lost], elsewhere.id, Placement::Last)
            .unwrap();
        assert_eq!(restore(&mut s, &bytes).items_added, 0, "lost {lost}, moved");
    }
}
