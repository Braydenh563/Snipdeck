//! Soft delete, restore and purge. Cascade rules (also in docs/store.md):
//!
//! - Trashing marks only the record you name; what is inside it is hidden because its parent is.
//! - Restoring a record restores its trashed ancestors too; things trashed on their own earlier
//!   stay in the trash.
//! - Purging a list or board permanently deletes everything inside it.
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

use common::*;
use snipdeck_core::{Format, Formats, INLINE_LIMIT, Item, ItemId, ItemKind, Placement};
use snipdeck_store::{
    BlobStore, BoardRepo, Error, ItemRepo, ListRepo, Store, TrashEntry, TrashRepo, Trashable,
};

fn tree() -> (Store, snipdeck_core::Board, snipdeck_core::List, Vec<Item>) {
    let mut s = store();
    board(&mut s, "Home"); // the oldest live board is the home board: never trashed
    let b = board(&mut s, "Work");
    let l = list(&mut s, b.id, "Replies");
    let items = ["one", "two", "three"]
        .map(|t| item(&mut s, l.id, t, t))
        .to_vec();
    (s, b, l, items)
}

#[test]
fn a_trashed_item_disappears_everywhere_and_comes_back_in_place() {
    let (mut s, _b, l, it) = tree();
    s.trash(Trashable::Item(it[1].id), at(100)).unwrap();
    assert_eq!(titles(&s, l.id), ["one", "three"]);
    assert_eq!(s.all_items().unwrap().len(), 2);
    assert!(matches!(
        s.item(it[1].id),
        Err(Error::NotFound { entity: "item", .. })
    ));
    assert!(matches!(s.formats(it[1].id), Err(Error::NotFound { .. })));
    assert_eq!(found(&s, "two").len(), 0);

    s.restore(Trashable::Item(it[1].id)).unwrap();
    assert_eq!(titles(&s, l.id), ["one", "two", "three"]);
    assert_eq!(found(&s, "two"), [it[1].id]);
    assert_healthy(&s);
}

#[test]
fn trashed_things_cannot_be_changed_or_used_as_targets() {
    let (mut s, b, l, it) = tree();
    s.trash(Trashable::Item(it[0].id), at(1)).unwrap();
    assert!(matches!(
        s.update_item(&it[0], None),
        Err(Error::NotFound { .. })
    ));
    assert!(matches!(
        s.record_use(it[0].id, at(2)),
        Err(Error::NotFound { .. })
    ));
    assert!(matches!(
        s.move_item(it[1].id, l.id, Placement::After(it[0].id)),
        Err(Error::NotFound { entity: "item", .. })
    ));
    assert!(matches!(
        s.trash(Trashable::Item(it[0].id), at(3)),
        Err(Error::NotFound { .. })
    ));

    let other = list(&mut s, b.id, "other");
    s.trash(Trashable::List(other.id), at(4)).unwrap();
    let mut fresh = Item::new(other.id, "late".to_owned(), ItemKind::Text, at(5));
    fresh.preview = String::new();
    assert!(matches!(
        s.insert_item(&fresh, &text_formats("x"), Placement::Last),
        Err(Error::NotFound { entity: "list", .. })
    ));
    assert!(matches!(
        s.move_item(it[1].id, other.id, Placement::Last),
        Err(Error::NotFound { entity: "list", .. })
    ));
    assert!(matches!(s.list(other.id), Err(Error::NotFound { .. })));
}

/// Blind-1 M18: an item trashed on its own before its list keeps its own Trash entry; the
/// list's other items are inside the list's entry.
#[test]
fn trashing_a_list_hides_its_items_and_keeps_the_ones_trashed_earlier_listed() {
    let (mut s, b, l, it) = tree();
    s.trash(Trashable::Item(it[0].id), at(10)).unwrap(); // trashed earlier, on its own
    s.trash(Trashable::List(l.id), at(20)).unwrap();
    assert_eq!(s.lists(b.id).unwrap().len(), 0);
    assert_eq!(s.all_items().unwrap().len(), 0);
    assert!(matches!(s.item(it[1].id), Err(Error::NotFound { .. })));
    assert_eq!(
        s.trashed().unwrap(),
        [
            TrashEntry {
                target: Trashable::List(l.id),
                label: "Replies".to_owned(),
                preview: String::new(),
                kind: None,
                sensitive: false,
                lists: 0,
                items: 3,
                deleted_at: at(20)
            },
            TrashEntry {
                target: Trashable::Item(it[0].id),
                label: "one".to_owned(),
                preview: "one".to_owned(),
                kind: Some(ItemKind::Text),
                sensitive: false,
                lists: 0,
                items: 0,
                deleted_at: at(10)
            }
        ]
    );

    s.restore(Trashable::List(l.id)).unwrap();
    assert_eq!(
        titles(&s, l.id),
        ["two", "three"],
        "the item trashed on its own stays in the trash"
    );
    assert_eq!(
        s.trashed().unwrap(),
        [TrashEntry {
            target: Trashable::Item(it[0].id),
            label: "one".to_owned(),
            preview: "one".to_owned(),
            kind: Some(ItemKind::Text),
            sensitive: false,
            lists: 0,
            items: 0,
            deleted_at: at(10)
        }]
    );
}

#[test]
fn trashing_a_board_hides_lists_and_items() {
    let (mut s, b, l, _) = tree();
    s.trash(Trashable::Board(b.id), at(5)).unwrap();
    assert_eq!(s.boards().unwrap().len(), 1);
    assert!(matches!(
        s.lists(b.id),
        Err(Error::NotFound {
            entity: "board",
            ..
        })
    ));
    assert!(matches!(s.list(l.id), Err(Error::NotFound { .. })));
    assert_eq!(s.all_items().unwrap().len(), 0);
    assert_eq!(s.trashed().unwrap().len(), 1);
    s.restore(Trashable::Board(b.id)).unwrap();
    assert_eq!(board_names(&s), ["Home", "Work"]);
    assert_eq!(titles(&s, l.id).len(), 3);
}

#[test]
fn restoring_an_item_whose_list_is_trashed_restores_the_list_too() {
    let (mut s, b, l, it) = tree();
    s.trash(Trashable::Item(it[0].id), at(10)).unwrap();
    s.trash(Trashable::Item(it[1].id), at(11)).unwrap();
    s.trash(Trashable::List(l.id), at(20)).unwrap();

    s.restore(Trashable::Item(it[0].id)).unwrap();
    assert_eq!(list_names(&s, b.id), ["Replies"]);
    assert_eq!(
        titles(&s, l.id),
        ["one", "three"],
        "the sibling trashed on its own stays trashed"
    );
    let left: Vec<_> = s.trashed().unwrap().into_iter().map(|e| e.target).collect();
    assert_eq!(left, [Trashable::Item(it[1].id)]);
}

#[test]
fn restoring_through_a_trashed_board_restores_the_whole_chain() {
    let (mut s, b, l, it) = tree();
    s.trash(Trashable::Board(b.id), at(20)).unwrap();
    s.restore(Trashable::Item(it[2].id)).unwrap();
    assert_eq!(board_names(&s), ["Home", "Work"]);
    assert_eq!(list_names(&s, b.id), ["Replies"]);
    assert_eq!(titles(&s, l.id).len(), 3);
    assert_eq!(s.trashed().unwrap().len(), 0);
}

#[test]
fn restoring_a_list_whose_board_is_trashed_restores_the_board() {
    let (mut s, b, l, _) = tree();
    s.trash(Trashable::List(l.id), at(10)).unwrap();
    s.trash(Trashable::Board(b.id), at(20)).unwrap();
    s.restore(Trashable::List(l.id)).unwrap();
    assert_eq!(board_names(&s), ["Home", "Work"]);
    assert_eq!(list_names(&s, b.id), ["Replies"]);
}

/// Blind-1 M18 for boards: a list or item trashed before its board stays listed; one trashed
/// at the same moment as the board (deleted with it) is inside the board's entry.
#[test]
fn trashing_a_board_keeps_what_was_trashed_before_it_listed() {
    let (mut s, b, l, it) = tree();
    let other = list(&mut s, b.id, "Other");
    s.trash(Trashable::Item(it[0].id), at(10)).unwrap();
    s.trash(Trashable::List(other.id), at(15)).unwrap();
    s.trash(Trashable::Item(it[1].id), at(20)).unwrap();
    s.trash(Trashable::Board(b.id), at(20)).unwrap();
    let targets: Vec<Trashable> = s.trashed().unwrap().into_iter().map(|e| e.target).collect();
    assert_eq!(
        targets,
        [
            Trashable::Board(b.id),
            Trashable::List(other.id),
            Trashable::Item(it[0].id)
        ]
    );
    let _ = l;
}

#[test]
fn a_restored_board_keeps_its_lists_that_were_trashed_on_their_own_in_the_trash() {
    let (mut s, b, l, _) = tree();
    let keep = list(&mut s, b.id, "Keep");
    s.trash(Trashable::List(l.id), at(10)).unwrap();
    s.trash(Trashable::Board(b.id), at(20)).unwrap();
    s.restore(Trashable::Board(b.id)).unwrap();
    assert_eq!(list_names(&s, b.id), ["Keep"]);
    assert!(
        s.trashed()
            .unwrap()
            .iter()
            .any(|e| e.target == Trashable::List(l.id))
    );
    let _ = keep;
}

#[test]
fn restore_of_a_live_record_is_a_no_op_and_of_a_missing_one_is_not_found() {
    let (mut s, _b, l, it) = tree();
    s.restore(Trashable::Item(it[0].id)).unwrap();
    assert_eq!(titles(&s, l.id).len(), 3);
    assert!(matches!(
        s.restore(Trashable::Item(ItemId::generate())),
        Err(Error::NotFound { .. })
    ));
    assert!(matches!(
        s.trash(Trashable::Board(snipdeck_core::BoardId::generate()), at(1)),
        Err(Error::NotFound {
            entity: "board",
            ..
        })
    ));
}

#[test]
fn a_trashed_sibling_is_not_a_valid_anchor_but_keeps_its_slot() {
    let (mut s, _b, l, it) = tree();
    s.trash(Trashable::Item(it[1].id), at(1)).unwrap();
    assert!(matches!(
        s.move_item(it[2].id, l.id, Placement::After(it[1].id)),
        Err(Error::NotFound { .. })
    ));
    // An item put right after "one" lands before the trashed "two", and "two" still comes back
    // between its old neighbours.
    item_at(&mut s, l.id, "new", "n", Placement::After(it[0].id));
    s.restore(Trashable::Item(it[1].id)).unwrap();
    assert_eq!(titles(&s, l.id), ["one", "new", "two", "three"]);
}

#[test]
fn trashed_lists_most_recent_first_with_labels() {
    let (mut s, b, l, it) = tree();
    let untitled = {
        let mut i = Item::new(l.id, String::new(), ItemKind::Text, at(0));
        i.preview = "from the preview".to_owned();
        s.insert_item(&i, &text_formats("from the preview"), Placement::Last)
            .unwrap();
        i
    };
    s.trash(Trashable::Item(it[0].id), at(10)).unwrap();
    s.trash(Trashable::Item(untitled.id), at(30)).unwrap();
    let other = board(&mut s, "Other");
    s.trash(Trashable::Board(other.id), at(20)).unwrap();
    let entries = s.trashed().unwrap();
    let summary: Vec<_> = entries
        .iter()
        .map(|e| (e.label.as_str(), e.deleted_at))
        .collect();
    assert_eq!(
        summary,
        [
            ("from the preview", at(30)),
            ("Other", at(20)),
            ("one", at(10))
        ]
    );
    let _ = b;
}

#[test]
fn purge_deletes_only_what_was_trashed_before_the_cutoff() {
    let (mut s, b, l, it) = tree();
    s.trash(Trashable::Item(it[0].id), at(10)).unwrap();
    s.trash(Trashable::Item(it[1].id), at(20)).unwrap();
    s.trash(Trashable::Item(it[2].id), at(30)).unwrap();
    assert_eq!(s.purge(at(20)).unwrap(), 1, "strictly before the cutoff");
    let left: Vec<_> = s.trashed().unwrap().into_iter().map(|e| e.label).collect();
    assert_eq!(left, ["three", "two"]);
    assert_eq!(s.purge(at(1000)).unwrap(), 2);
    assert_eq!(s.trashed().unwrap().len(), 0);
    assert_eq!(s.purge(at(1000)).unwrap(), 0);
    assert_eq!(titles(&s, l.id).len(), 0);
    assert_eq!(list_names(&s, b.id), ["Replies"]);
    assert_healthy(&s);
}

#[test]
fn purging_a_list_or_board_deletes_everything_inside_and_its_index_entries() {
    let (mut s, b, l, _) = tree();
    let extra = list(&mut s, b.id, "Other");
    item(&mut s, extra.id, "survivor", "survivor");
    s.trash(Trashable::List(l.id), at(10)).unwrap();
    assert_eq!(s.purge(at(11)).unwrap(), 1);
    assert_eq!(s.all_items().unwrap().len(), 1);
    assert_eq!(found(&s, "one").len(), 0);
    assert_eq!(found(&s, "survivor").len(), 1);

    s.trash(Trashable::Board(b.id), at(20)).unwrap();
    assert_eq!(s.purge(at(21)).unwrap(), 1);
    assert_eq!(s.boards().unwrap().len(), 1);
    assert_eq!(s.trashed().unwrap().len(), 0);
    assert_healthy(&s);
}

#[test]
fn purge_counts_entries_not_hidden_children() {
    let (mut s, _b, l, it) = tree();
    s.trash(Trashable::Item(it[0].id), at(1)).unwrap();
    s.trash(Trashable::List(l.id), at(2)).unwrap();
    assert_eq!(
        s.purge(at(100)).unwrap(),
        2,
        "the list and the item trashed before it are the entries the trash view showed"
    );
    assert_healthy(&s);
}

#[test]
fn purge_deletes_blob_files_that_nothing_else_uses() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path()).unwrap();
    let b = board(&mut s, "b");
    let l = list(&mut s, b.id, "l");
    let shared = s.put(vec![1; INLINE_LIMIT + 1]).unwrap();
    let own = s.put(vec![2; INLINE_LIMIT + 1]).unwrap();
    let keep = Item::new(l.id, "keep".to_owned(), ItemKind::Image, at(0));
    let gone = Item::new(l.id, "gone".to_owned(), ItemKind::Image, at(0));
    s.insert_item(
        &keep,
        &Formats::new(vec![Format::Png(shared.clone())]).unwrap(),
        Placement::Last,
    )
    .unwrap();
    s.insert_item(
        &gone,
        &Formats::new(vec![Format::Png(shared.clone()), Format::Rtf(own.clone())]).unwrap(),
        Placement::Last,
    )
    .unwrap();

    s.trash(Trashable::Item(gone.id), at(5)).unwrap();
    assert!(
        s.read(&own).is_ok(),
        "trashed items keep their blobs for the 30 days"
    );
    s.purge(at(6)).unwrap();
    assert!(matches!(
        s.read(&own),
        Err(Error::NotFound { entity: "blob", .. })
    ));
    assert!(s.read(&shared).is_ok());
    assert_healthy(&s);
}

#[test]
fn purge_entry_deletes_one_trashed_item_and_leaves_the_rest() {
    let (mut s, _b, l, it) = tree();
    s.trash(Trashable::Item(it[0].id), at(10)).unwrap();
    s.trash(Trashable::Item(it[1].id), at(20)).unwrap();
    s.purge_entry(Trashable::Item(it[0].id)).unwrap();
    let left: Vec<_> = s.trashed().unwrap().into_iter().map(|e| e.label).collect();
    assert_eq!(left, ["two"], "the other trash entry stays");
    assert_eq!(found(&s, "one").len(), 0, "its search row is gone");
    assert_eq!(titles(&s, l.id), ["three"]);
    assert!(matches!(
        s.restore(Trashable::Item(it[0].id)),
        Err(Error::NotFound { .. })
    ));
    assert_healthy(&s);
}

#[test]
fn purge_entry_takes_a_trashed_list_or_board_with_everything_inside() {
    let (mut s, b, l, _) = tree();
    let other = list(&mut s, b.id, "Other");
    item(&mut s, other.id, "survivor", "survivor");
    s.trash(Trashable::List(l.id), at(10)).unwrap();
    s.purge_entry(Trashable::List(l.id)).unwrap();
    assert_eq!(s.trashed().unwrap().len(), 0);
    assert_eq!(s.all_items().unwrap().len(), 1);
    assert_eq!(found(&s, "two").len(), 0);

    s.trash(Trashable::Board(b.id), at(20)).unwrap();
    s.purge_entry(Trashable::Board(b.id)).unwrap();
    assert_eq!(s.boards().unwrap().len(), 1);
    assert_eq!(s.trashed().unwrap().len(), 0);
    assert_healthy(&s);
}

#[test]
fn purge_entry_refuses_what_the_trash_does_not_list() {
    let (mut s, _b, l, it) = tree();
    // A live item.
    assert!(matches!(
        s.purge_entry(Trashable::Item(it[0].id)),
        Err(Error::NotFound { .. })
    ));
    // An item inside a trashed list is part of the list's entry, not an entry.
    s.trash(Trashable::List(l.id), at(10)).unwrap();
    assert!(matches!(
        s.purge_entry(Trashable::Item(it[1].id)),
        Err(Error::NotFound { .. })
    ));
    assert_eq!(s.trashed().unwrap().len(), 1);
    s.restore(Trashable::List(l.id)).unwrap();
    assert_eq!(titles(&s, l.id).len(), 3, "nothing was deleted");
}

#[test]
fn purge_entry_deletes_blob_files_that_nothing_else_uses() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path()).unwrap();
    let b = board(&mut s, "b");
    let l = list(&mut s, b.id, "l");
    let own = s.put(vec![2; INLINE_LIMIT + 1]).unwrap();
    let gone = Item::new(l.id, "gone".to_owned(), ItemKind::Image, at(0));
    s.insert_item(
        &gone,
        &Formats::new(vec![Format::Rtf(own.clone())]).unwrap(),
        Placement::Last,
    )
    .unwrap();
    s.trash(Trashable::Item(gone.id), at(5)).unwrap();
    assert!(s.read(&own).is_ok(), "still there for the 30 days");
    s.purge_entry(Trashable::Item(gone.id)).unwrap();
    assert!(matches!(
        s.read(&own),
        Err(Error::NotFound { entity: "blob", .. })
    ));
    assert_healthy(&s);
}

#[test]
fn purging_leaves_tags_alone() {
    use snipdeck_core::Tag;
    use snipdeck_store::TagRepo;
    let (mut s, _b, _l, mut it) = tree();
    let tag = Tag::new(name("keep me"));
    s.insert_tag(&tag).unwrap();
    it[0].tags.insert(tag.id);
    s.update_item(&it[0], None).unwrap();
    s.trash(Trashable::Item(it[0].id), at(1)).unwrap();
    s.purge(at(2)).unwrap();
    assert_eq!(s.tags().unwrap(), [tag]);
    assert_healthy(&s);
}

/// There is no board limit: restoring a board with five others live gives six.
#[test]
fn restore_can_revive_a_board_past_five_live_boards() {
    let mut s = store();
    board(&mut s, "Home");
    let a = board(&mut s, "A");
    let a_list = list(&mut s, a.id, "inbox");
    let a_item = item(&mut s, a_list.id, "note", "note");
    for name in ["B", "C", "D", "E", "F"] {
        board(&mut s, name);
    }
    s.trash(Trashable::Board(a.id), at(1)).unwrap();
    assert_eq!(board_names(&s), ["Home", "B", "C", "D", "E", "F"]);
    let revived = s.restore_reporting(Trashable::Item(a_item.id)).unwrap();
    assert_eq!(revived, [Trashable::Board(a.id)]);
    assert_eq!(board_names(&s), ["Home", "A", "B", "C", "D", "E", "F"]);
}

#[test]
fn restore_reporting_reports_every_record_it_brought_back() {
    let (mut s, b, l, it) = tree();
    s.trash(Trashable::Item(it[0].id), at(1)).unwrap();
    s.trash(Trashable::List(l.id), at(2)).unwrap();
    s.trash(Trashable::Board(b.id), at(3)).unwrap();
    let revived = s.restore_reporting(Trashable::Item(it[0].id)).unwrap();
    assert_eq!(
        revived,
        [
            Trashable::Item(it[0].id),
            Trashable::List(l.id),
            Trashable::Board(b.id)
        ]
    );
    // Restoring something live revives nothing.
    assert!(
        s.restore_reporting(Trashable::Item(it[1].id))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_record_is_stored_until_it_is_purged() {
    let (mut s, b, l, it) = tree();
    let item = Trashable::Item(it[0].id);
    assert!(snipdeck_store::TrashRepo::is_stored(&s, item).unwrap());
    s.trash(item, at(100)).unwrap();
    assert!(
        snipdeck_store::TrashRepo::is_stored(&s, item).unwrap(),
        "the Trash still holds it"
    );
    s.purge_entry(item).unwrap();
    assert!(!snipdeck_store::TrashRepo::is_stored(&s, item).unwrap());
    s.trash(Trashable::List(l.id), at(200)).unwrap();
    s.purge_entry(Trashable::List(l.id)).unwrap();
    assert!(
        !snipdeck_store::TrashRepo::is_stored(&s, Trashable::Item(it[1].id)).unwrap(),
        "inside it"
    );
    assert!(!snipdeck_store::TrashRepo::is_stored(&s, Trashable::List(l.id)).unwrap());
    assert!(snipdeck_store::TrashRepo::is_stored(&s, Trashable::Board(b.id)).unwrap());
}

#[test]
fn a_trash_entry_carries_the_items_preview_so_the_trash_can_be_searched() {
    let (mut s, _b, l, it) = tree();
    let untitled = item(&mut s, l.id, "", "the quarterly figures");
    s.trash(Trashable::Item(it[0].id), at(10)).unwrap();
    s.trash(Trashable::Item(untitled.id), at(20)).unwrap();
    let previews: Vec<(String, String)> = s
        .trashed()
        .unwrap()
        .into_iter()
        .map(|e| (e.label, e.preview))
        .collect();
    assert_eq!(
        previews,
        [
            (
                "the quarterly figures".to_owned(),
                "the quarterly figures".to_owned()
            ),
            ("one".to_owned(), "one".to_owned()),
        ]
    );
    s.trash(Trashable::List(l.id), at(30)).unwrap();
    let list_entry = s.trashed().unwrap().remove(0);
    assert_eq!(list_entry.preview, "", "a list has no preview");
}

#[test]
fn a_deleted_lists_kept_items_are_recorded_in_order_with_the_list_that_took_them() {
    let (mut s, b, l, it) = tree();
    let other = list(&mut s, b.id, "Errands");
    let ids: Vec<ItemId> = it.iter().map(|i| i.id).collect();
    assert_eq!(s.list_kept_items(l.id).unwrap().len(), 0, "nothing yet");
    for id in &ids {
        s.move_item(*id, other.id, Placement::Last).unwrap();
    }
    s.keep_list_items(l.id, other.id, &ids).unwrap();
    s.trash(Trashable::List(l.id), at(5)).unwrap();
    let kept = s.list_kept_items(l.id).unwrap();
    assert_eq!(
        kept,
        ids.iter().map(|i| (*i, other.id)).collect::<Vec<_>>(),
        "in the order they had"
    );
    // The record outlives the restore (the move back checks each item itself) ...
    s.restore(Trashable::List(l.id)).unwrap();
    assert_eq!(s.list_kept_items(l.id).unwrap().len(), 3);
    // ... a second delete replaces it ...
    s.keep_list_items(l.id, other.id, &ids[..1]).unwrap();
    assert_eq!(s.list_kept_items(l.id).unwrap().len(), 1);
    // ... a purged item drops out of it, and a purged list takes the record with it.
    s.trash(Trashable::Item(ids[0]), at(6)).unwrap();
    s.purge_entry(Trashable::Item(ids[0])).unwrap();
    assert_eq!(s.list_kept_items(l.id).unwrap().len(), 0);
    s.keep_list_items(l.id, other.id, &ids[1..]).unwrap();
    s.trash(Trashable::List(l.id), at(7)).unwrap();
    s.purge_entry(Trashable::List(l.id)).unwrap();
    assert_eq!(s.list_kept_items(l.id).unwrap().len(), 0);
    assert_healthy(&s);
}

#[test]
fn the_only_live_board_cannot_be_trashed() {
    let mut s = store();
    let b = board(&mut s, "only");
    assert!(matches!(
        s.trash(Trashable::Board(b.id), at(1)),
        Err(Error::LastBoard)
    ));
    assert_eq!(s.boards().unwrap().len(), 1, "the board is still there");
    let second = board(&mut s, "second");
    s.trash(Trashable::Board(second.id), at(2)).unwrap();
    assert!(matches!(
        s.trash(Trashable::Board(b.id), at(3)),
        Err(Error::LastBoard)
    ));
}

/// The home board (the oldest live one) is refused by the store, so no path (palette, import,
/// a future command) can bypass the UI guard; every other board trashes with its lists and
/// items and restores whole, and the home board is untouched.
#[test]
fn the_home_board_cannot_be_trashed_and_another_board_restores_whole() {
    let mut s = store();
    let home = board(&mut s, "My snippets");
    let home_list = list(&mut s, home.id, "Snippets");
    item(&mut s, home_list.id, "mine", "mine");
    let work = board(&mut s, "Work");
    let work_list = list(&mut s, work.id, "Replies");
    item(&mut s, work_list.id, "reply", "reply");
    assert!(matches!(
        s.trash(Trashable::Board(home.id), at(1)),
        Err(Error::HomeBoard)
    ));
    assert_eq!(s.boards().unwrap().len(), 2, "nothing changed");
    s.trash(Trashable::Board(work.id), at(2)).unwrap();
    assert_eq!(board_names(&s), ["My snippets"]);
    assert_eq!(titles(&s, home_list.id), ["mine"], "home is untouched");
    s.restore(Trashable::Board(work.id)).unwrap();
    assert_eq!(board_names(&s), ["My snippets", "Work"]);
    assert_eq!(list_names(&s, work.id), ["Replies"]);
    assert_eq!(titles(&s, work_list.id), ["reply"]);
    assert_eq!(list_names(&s, home.id), ["Snippets"]);
    assert_eq!(s.trashed().unwrap().len(), 0);
}

/// A kind string this build does not know (a newer version's item) must not fail the whole Trash read.
#[test]
fn an_unknown_item_kind_does_not_fail_the_trash_read() {
    let dir = tempfile::tempdir().unwrap();
    let (kept, odd);
    {
        let mut s = Store::open(dir.path()).unwrap();
        let b = board(&mut s, "Work");
        let l = list(&mut s, b.id, "Replies");
        kept = item(&mut s, l.id, "known", "a");
        odd = item(&mut s, l.id, "odd", "b");
        s.trash(Trashable::Item(kept.id), at(1)).unwrap();
        s.trash(Trashable::Item(odd.id), at(2)).unwrap();
    }
    let raw = rusqlite::Connection::open(dir.path().join("snipdeck.db")).unwrap();
    // The schema's CHECK keeps this build from writing one; a newer build's file could hold it.
    raw.pragma_update(None, "ignore_check_constraints", true)
        .unwrap();
    raw.execute("UPDATE items SET kind = 'hologram' WHERE title = 'odd'", [])
        .unwrap();
    drop(raw);
    let s = Store::open(dir.path()).unwrap();
    let entries = s.trashed().unwrap();
    assert_eq!(entries.len(), 2, "both rows are listed");
    let odd_entry = entries
        .iter()
        .find(|e| e.target == Trashable::Item(odd.id))
        .unwrap();
    assert_eq!(odd_entry.kind, None, "an unknown kind reads as unknown");
}

#[test]
fn trashed_items_includes_those_inside_a_trashed_list_or_board() {
    let (mut s, b, l, it) = tree();
    assert_eq!(s.trashed_items().unwrap().len(), 0);
    s.trash(Trashable::Item(it[0].id), at(100)).unwrap();
    assert_eq!(s.trashed_items().unwrap(), vec![it[0].id]);
    s.trash(Trashable::List(l.id), at(200)).unwrap();
    let mut all: Vec<ItemId> = it.iter().map(|i| i.id).collect();
    all.sort();
    assert_eq!(s.trashed_items().unwrap(), all);
    // A board holding the list counts the same, and every one of them reads its formats.
    s.restore(Trashable::List(l.id)).unwrap();
    s.trash(Trashable::Board(b.id), at(300)).unwrap();
    assert_eq!(s.trashed_items().unwrap().len(), 3);
    assert!(s.trashed_formats(it[2].id).is_ok());
}

#[test]
fn a_trashed_board_entry_counts_its_lists_and_every_item_inside() {
    let (mut s, b, _l, it) = tree();
    list(&mut s, b.id, "Second");
    s.trash(Trashable::Item(it[0].id), at(10)).unwrap(); // trashed earlier, still inside
    s.trash(Trashable::Board(b.id), at(20)).unwrap();
    let entries = s.trashed().unwrap();
    let board = entries
        .iter()
        .find(|e| e.target == Trashable::Board(b.id))
        .unwrap();
    assert_eq!((board.lists, board.items), (2, 3));
}

#[test]
fn seat_item_puts_a_row_back_on_the_far_side_of_a_trashed_one() {
    let (mut s, b, l, it) = tree();
    let other = list(&mut s, b.id, "Links");
    // one, [two], three: take "three" away and back while "two" is in the Trash. A placement
    // after the live neighbour "one" would land before the trashed "two" and swap the pair.
    s.trash(Trashable::Item(it[1].id), at(1)).unwrap();
    let seat = s.seat(it[2].id).unwrap();
    s.move_item(it[2].id, other.id, Placement::Last).unwrap();
    s.seat_item(it[2].id, seat).unwrap();
    s.restore(Trashable::Item(it[1].id)).unwrap();
    assert_eq!(titles(&s, l.id), ["one", "two", "three"]);
}

#[test]
fn seat_item_goes_right_after_the_row_that_took_its_rank() {
    let (mut s, _b, l, it) = tree();
    let held = s.seat(it[1].id).unwrap();
    s.seat_item(it[0].id, held).unwrap();
    assert_eq!(titles(&s, l.id), ["two", "one", "three"]);
}

#[test]
fn seat_item_renumbers_when_no_rank_is_left_after_the_row_that_took_its_rank() {
    let (mut s, _b, l, it) = tree();
    // Each insert halves the gap after "one"; after 16 of them no integer is left.
    for n in 0..16 {
        item_at(
            &mut s,
            l.id,
            &format!("n{n}"),
            "n",
            Placement::After(it[0].id),
        );
    }
    let held = s.seat(it[0].id).unwrap();
    let x = item(&mut s, l.id, "x", "x");
    s.seat_item(x.id, held).unwrap();
    let order = titles(&s, l.id);
    assert_eq!(order[..3], ["one", "x", "n15"], "right after the holder");
    assert_eq!(order.len(), 20);
    assert_eq!(order[18..], ["two", "three"]);
}

#[test]
fn seat_item_keeps_its_neighbours_when_a_renumber_changed_every_rank() {
    let (mut s, b, l, it) = tree();
    let other = list(&mut s, b.id, "Links");
    // one, two, three: take "two" away, then 16 inserts after "one" halve its gap to nothing and
    // renumber the list. The stored rank of "two" now names a row in the middle of the new ones.
    let seat = s.seat(it[1].id).unwrap();
    s.move_item(it[1].id, other.id, Placement::Last).unwrap();
    for n in 0..16 {
        item_at(
            &mut s,
            l.id,
            &format!("n{n}"),
            "n",
            Placement::After(it[0].id),
        );
    }
    s.seat_item(it[1].id, seat).unwrap();
    let order = titles(&s, l.id);
    assert_eq!(
        order[..2],
        ["one", "two"],
        "right after its old upper neighbour"
    );
    assert_eq!(order[18..], ["three"].map(String::from)[..]);
}

#[test]
fn seat_item_restores_the_group_while_it_exists_and_drops_it_once_gone() {
    use snipdeck_store::GroupRepo;
    let (mut s, b, l, it) = tree();
    let other = list(&mut s, b.id, "Links");
    let g = snipdeck_core::Group::new(l.id, name("G"));
    s.create_group(&g, &[it[0].id, it[1].id]).unwrap();
    let seat = s.seat(it[1].id).unwrap();
    assert_eq!(seat.group, Some(g.id));
    s.move_item(it[1].id, other.id, Placement::Last).unwrap();
    s.seat_item(it[1].id, seat).unwrap();
    let runs = s.groups_of(l.id).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].items, [it[0].id, it[1].id]);

    // The group deleted since: the item comes back to its rank in no group.
    s.move_item(it[1].id, other.id, Placement::Last).unwrap();
    s.delete_group(g.id, snipdeck_store::GroupDelete::Keep)
        .unwrap();
    s.seat_item(it[1].id, seat).unwrap();
    assert!(s.groups_of(l.id).unwrap().is_empty());
    assert_eq!(titles(&s, l.id), ["one", "two", "three"]);
}

#[test]
fn a_list_or_board_knows_whether_something_in_it_is_in_the_trash() {
    use snipdeck_store::TrashRepo as _;
    let (mut s, b, l, it) = tree();
    let (in_list, in_board) = (Trashable::List(l.id), Trashable::Board(b.id));
    assert!(!s.holds_trashed(in_list).unwrap());
    assert!(!s.holds_trashed(in_board).unwrap());
    s.trash(Trashable::Item(it[0].id), at(100)).unwrap();
    assert!(s.holds_trashed(in_list).unwrap());
    assert!(s.holds_trashed(in_board).unwrap());
    s.purge_entry(Trashable::Item(it[0].id)).unwrap();
    assert!(!s.holds_trashed(in_list).unwrap());
}

/// Nothing stood above the row, so only the one below it says where it was once a renumber has
/// changed every rank.
#[test]
fn seat_item_goes_back_to_the_top_when_a_renumber_changed_every_rank() {
    let (mut s, b, l, it) = tree();
    let other = list(&mut s, b.id, "Links");
    // A row far down the ranks: the old rank of "one" is above that of "two" after the renumber.
    for _ in 0..3 {
        s.move_item(it[0].id, l.id, Placement::Last).unwrap();
        s.move_item(it[1].id, l.id, Placement::Last).unwrap();
        s.move_item(it[2].id, l.id, Placement::Last).unwrap();
    }
    let seat = s.seat(it[0].id).unwrap();
    s.move_item(it[0].id, other.id, Placement::Last).unwrap();
    for n in 0..17 {
        item_at(
            &mut s,
            l.id,
            &format!("n{n}"),
            "n",
            Placement::After(it[1].id),
        );
    }
    s.seat_item(it[0].id, seat).unwrap();
    assert_eq!(titles(&s, l.id)[..2], ["one", "two"]);
}

/// A row that has come in at the top since stays there.
#[test]
fn seat_item_at_the_top_stays_below_a_newer_first_row() {
    let (mut s, _b, l, it) = tree();
    let seat = s.seat(it[0].id).unwrap();
    s.move_item(it[0].id, l.id, Placement::Last).unwrap();
    item_at(&mut s, l.id, "new", "n", Placement::First);
    s.seat_item(it[0].id, seat).unwrap();
    assert_eq!(titles(&s, l.id), ["new", "one", "two", "three"]);
}

/// The row above was erased for good and the list renumbered: the row below still says where.
#[test]
fn seat_item_uses_the_row_below_when_the_one_above_is_erased() {
    let (mut s, b, l, it) = tree();
    let other = list(&mut s, b.id, "Links");
    let seat = s.seat(it[1].id).unwrap();
    s.move_item(it[1].id, other.id, Placement::Last).unwrap();
    // Rows that come in below "one", above "three", until the gap is full.
    for n in 0..40 {
        item_at(
            &mut s,
            l.id,
            &format!("n{n}"),
            "n",
            Placement::After(it[0].id),
        );
    }
    s.trash(Trashable::Item(it[0].id), at(5)).unwrap();
    s.purge_entry(Trashable::Item(it[0].id)).unwrap();
    s.seat_item(it[1].id, seat).unwrap();
    let t = titles(&s, l.id);
    assert_eq!(t[t.len() - 2..], ["two", "three"], "{t:?}");
}
