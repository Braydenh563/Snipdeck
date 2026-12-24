//! Groups in `.snipdeck` archives (v1.1 slice 3a): they round-trip, and archives without them
//! still import.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use std::io::Cursor;

use common::*;
use serde_json::json;
use snipdeck_core::{Group, ListAccent, Placement};
use snipdeck_portable::{BoardLayout, ExportOptions, ImportOptions, MergeStrategy, import_archive};
use snipdeck_store::{
    BoardRepo, GroupEnd, GroupRepo, ItemRepo, ListRepo, Store, TrashRepo, Trashable,
};

fn keep_boards() -> ImportOptions<'static> {
    ImportOptions {
        layout: BoardLayout::KeepBoards,
        ..ImportOptions::default()
    }
}

/// Work / Replies: A B C D E, "Pair" (B, C, collapsed), "Solo" (E).
fn grouped() -> Store {
    let mut s = store();
    let b = board(&mut s, "Work");
    let l = list(&mut s, b.id, "Replies");
    let ids: Vec<_> = ["A", "B", "C", "D", "E"]
        .iter()
        .map(|t| text_item(&mut s, l.id, t, t).id)
        .collect();
    let mut pair = Group::new(l.id, name("Pair"));
    pair.collapsed = true;
    s.create_group(&pair, &ids[1..3]).unwrap();
    s.create_group(&Group::new(l.id, name("Solo")), &ids[4..])
        .unwrap();
    s
}

/// (group name, collapsed, member titles) of the first list, top to bottom.
fn shape(s: &Store) -> Vec<(String, bool, Vec<String>)> {
    let board = &s.boards().unwrap()[0];
    let list = &s.lists(board.id).unwrap()[0];
    let items = s.items(list.id).unwrap();
    s.groups_of(list.id)
        .unwrap()
        .into_iter()
        .map(|run| {
            let titles = run
                .items
                .iter()
                .map(|id| items.iter().find(|i| i.id == *id).unwrap().title.clone())
                .collect();
            (run.group.name.to_string(), run.group.collapsed, titles)
        })
        .collect()
}

fn expected() -> Vec<(String, bool, Vec<String>)> {
    vec![
        (
            "Pair".to_owned(),
            true,
            vec!["B".to_owned(), "C".to_owned()],
        ),
        ("Solo".to_owned(), false, vec!["E".to_owned()]),
    ]
}

#[test]
fn groups_round_trip_through_export() {
    let original = grouped();
    assert_eq!(shape(&original), expected());
    let bytes = export_bytes(&original, &ExportOptions::default());
    let mut fresh = store();
    let report = import_archive(
        &mut fresh,
        Cursor::new(&bytes),
        "b",
        at(200),
        &keep_boards(),
    )
    .unwrap();
    assert!(!report.has_warnings(), "{:?}", report.warnings);
    assert_eq!(shape(&fresh), expected());
    assert_healthy(&fresh);

    // A second generation is byte-stable in meaning too.
    let again = export_bytes(&fresh, &ExportOptions::default());
    let mut third = store();
    import_archive(
        &mut third,
        Cursor::new(&again),
        "b",
        at(300),
        &keep_boards(),
    )
    .unwrap();
    assert_eq!(shape(&third), expected());
}

/// The colours of the first list's groups, top to bottom.
fn colours(s: &Store) -> Vec<Option<ListAccent>> {
    let board = &s.boards().unwrap()[0];
    let list = &s.lists(board.id).unwrap()[0];
    s.groups_of(list.id)
        .unwrap()
        .into_iter()
        .map(|r| r.group.colour)
        .collect()
}

#[test]
fn a_groups_colour_round_trips_and_an_unknown_key_is_refused() {
    let mut s = grouped();
    let b = s.boards().unwrap()[0].id;
    let l = s.lists(b).unwrap()[0].id;
    let mut pair = s.groups_of(l).unwrap().remove(0).group;
    pair.colour = Some(ListAccent::Rose);
    s.update_group(&pair).unwrap();
    let bytes = export_bytes(&s, &ExportOptions::default());
    let mut fresh = store();
    import_archive(
        &mut fresh,
        Cursor::new(&bytes),
        "b",
        at(200),
        &keep_boards(),
    )
    .unwrap();
    assert_eq!(colours(&fresh), [Some(ListAccent::Rose), None]);

    // An archive without the key (1.2 and older) imports with no colour.
    let plain = export_bytes(&grouped(), &ExportOptions::default());
    let items = edit_json(&plain, "items.json", |doc| {
        let first = &doc["boards"][0]["lists"][0]["groups"][0];
        assert_eq!(first.get("colour"), None, "no colour is not written");
    });
    let mut other = store();
    import_archive(
        &mut other,
        Cursor::new(&items),
        "b",
        at(200),
        &keep_boards(),
    )
    .unwrap();
    assert_eq!(colours(&other), [None, None]);

    let bad = edit_json(&bytes, "items.json", |doc| {
        doc["boards"][0]["lists"][0]["groups"][0]["colour"] = json!("pink");
    });
    let mut s2 = store();
    assert!(import_archive(&mut s2, Cursor::new(&bad), "b", at(1), &keep_boards()).is_err());
    assert_eq!(counts(&s2).2, 0, "nothing was written");
}

#[test]
fn a_group_whose_members_were_all_left_out_is_not_written() {
    let mut s = grouped();
    let b = s.boards().unwrap()[0].id;
    let l = s.lists(b).unwrap()[0].id;
    let all = s.items(l).unwrap();
    let mut secret = all[4].clone(); // E, the only member of Solo
    secret.sensitive = true;
    secret.preview.clear();
    s.update_item(&secret, None).unwrap();
    let bytes = export_bytes(&s, &ExportOptions::default());
    let mut fresh = store();
    import_archive(
        &mut fresh,
        Cursor::new(&bytes),
        "b",
        at(200),
        &keep_boards(),
    )
    .unwrap();
    let got = shape(&fresh);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, "Pair");
}

#[test]
fn trashed_items_are_not_exported_with_their_group() {
    let mut s = grouped();
    let b = s.boards().unwrap()[0].id;
    let l = s.lists(b).unwrap()[0].id;
    let c = s.items(l).unwrap()[2].id;
    s.trash(Trashable::Item(c), at(5)).unwrap();
    let bytes = export_bytes(&s, &ExportOptions::default());
    let mut fresh = store();
    import_archive(
        &mut fresh,
        Cursor::new(&bytes),
        "b",
        at(200),
        &keep_boards(),
    )
    .unwrap();
    assert_eq!(shape(&fresh)[0].2, ["B"]);
}

#[test]
fn an_older_archive_imports_without_groups() {
    let bytes = export_bytes(&grouped(), &ExportOptions::default());
    let old = edit_json(&bytes, "items.json", |doc| {
        for board in doc["boards"].as_array_mut().unwrap() {
            for list in board["lists"].as_array_mut().unwrap() {
                list.as_object_mut().unwrap().remove("groups");
                for item in list["items"].as_array_mut().unwrap() {
                    item.as_object_mut().unwrap().remove("group");
                }
            }
        }
    });
    let old = edit_json(&old, "manifest.json", |m| {
        m["format_version"] = json!("1.1");
    });
    let mut fresh = store();
    let report =
        import_archive(&mut fresh, Cursor::new(&old), "b", at(200), &keep_boards()).unwrap();
    assert!(!report.has_warnings(), "{:?}", report.warnings);
    assert_eq!(
        shape(&fresh),
        [] as [(
            std::string::String,
            bool,
            std::vec::Vec<std::string::String>
        ); 0]
    );
    assert_eq!(counts(&fresh).2, 5);
}

#[test]
fn a_dangling_or_duplicate_group_reference_is_refused() {
    let bytes = export_bytes(&grouped(), &ExportOptions::default());
    let dangling = edit_json(&bytes, "items.json", |doc| {
        doc["boards"][0]["lists"][0]["items"][0]["group"] = json!("not-a-listed-group");
    });
    let mut s = store();
    assert!(import_archive(&mut s, Cursor::new(&dangling), "b", at(1), &keep_boards()).is_err());
    let dup = edit_json(&bytes, "items.json", |doc| {
        let g = doc["boards"][0]["lists"][0]["groups"][0].clone();
        doc["boards"][0]["lists"][0]["groups"]
            .as_array_mut()
            .unwrap()
            .push(g);
    });
    assert!(import_archive(&mut s, Cursor::new(&dup), "b", at(1), &keep_boards()).is_err());
    assert_eq!(counts(&s).2, 0, "nothing was written");
}

/// Members that are not next to each other in an archive are gathered on import (normalised,
/// not refused): the group keeps all its members and the list order otherwise holds.
#[test]
fn non_contiguous_members_are_gathered_on_import() {
    let bytes = export_bytes(&grouped(), &ExportOptions::default());
    let edited = edit_json(&bytes, "items.json", |doc| {
        let list = &mut doc["boards"][0]["lists"][0];
        let pair = list["groups"][0]["id"].clone();
        let solo = list["groups"][1]["id"].clone();
        list["items"][4]["group"] = pair; // B C [D] E
        list["groups"].as_array_mut().unwrap().remove(1);
        let _ = solo;
    });
    let mut fresh = store();
    import_archive(
        &mut fresh,
        Cursor::new(&edited),
        "b",
        at(200),
        &keep_boards(),
    )
    .unwrap();
    let got = shape(&fresh);
    assert_eq!(
        got,
        [(
            "Pair".to_owned(),
            true,
            vec!["B".into(), "C".into(), "E".into()]
        )]
    );
    let b = fresh.boards().unwrap()[0].id;
    let l = fresh.lists(b).unwrap()[0].id;
    let order: Vec<String> = fresh
        .items(l)
        .unwrap()
        .into_iter()
        .map(|i| i.title)
        .collect();
    assert_eq!(order, ["A", "B", "C", "E", "D"]);
    assert_healthy(&fresh);
}

/// Work / Replies: A B C D E, "Outer" (A B C D) with "Inner" (B C) in it, "Solo" (E).
fn nested_groups() -> Store {
    let mut s = store();
    let b = board(&mut s, "Work");
    let l = list(&mut s, b.id, "Replies");
    let ids: Vec<_> = ["A", "B", "C", "D", "E"]
        .iter()
        .map(|t| text_item(&mut s, l.id, t, t).id)
        .collect();
    let outer = Group::new(l.id, name("Outer"));
    s.create_group(&outer, &ids[..4]).unwrap();
    let inner = Group {
        parent: Some(outer.id),
        ..Group::new(l.id, name("Inner"))
    };
    s.create_group(&inner, &ids[1..3]).unwrap();
    s.create_group(&Group::new(l.id, name("Solo")), &ids[4..])
        .unwrap();
    s
}

/// (name, depth, whole run as titles) of the first list's groups.
fn nesting(s: &Store) -> Vec<(String, usize, Vec<String>)> {
    let board = &s.boards().unwrap()[0];
    let list = &s.lists(board.id).unwrap()[0];
    let items = s.items(list.id).unwrap();
    s.groups_of(list.id)
        .unwrap()
        .into_iter()
        .map(|run| {
            let titles = run
                .run
                .iter()
                .map(|id| items.iter().find(|i| i.id == *id).unwrap().title.clone())
                .collect();
            (run.group.name.to_string(), run.depth, titles)
        })
        .collect()
}

fn nesting_expected() -> Vec<(String, usize, Vec<String>)> {
    let t = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    vec![
        ("Outer".to_owned(), 0, t(&["A", "B", "C", "D"])),
        ("Inner".to_owned(), 1, t(&["B", "C"])),
        ("Solo".to_owned(), 0, t(&["E"])),
    ]
}

#[test]
fn nested_groups_round_trip_with_their_parent() {
    let original = nested_groups();
    assert_eq!(nesting(&original), nesting_expected());
    let bytes = export_bytes(&original, &ExportOptions::default());
    let doc = edit_json(&bytes, "items.json", |doc| {
        let groups = &doc["boards"][0]["lists"][0]["groups"];
        assert_eq!(
            groups[0].get("parent"),
            None,
            "a top-level group writes none"
        );
        assert_eq!(groups[1]["parent"], groups[0]["id"]);
    });
    let mut fresh = store();
    let report =
        import_archive(&mut fresh, Cursor::new(&doc), "b", at(200), &keep_boards()).unwrap();
    assert!(!report.has_warnings(), "{:?}", report.warnings);
    assert_eq!(nesting(&fresh), nesting_expected());
    assert_healthy(&fresh);
}

#[test]
fn a_parent_with_no_member_of_its_own_and_one_whose_children_were_left_out_both_travel() {
    let mut s = nested_groups();
    let b = s.boards().unwrap()[0].id;
    let l = s.lists(b).unwrap()[0].id;
    let items = s.items(l).unwrap();
    // A and D leave Outer: only Inner's B and C remain in it.
    s.set_item_group(items[0].id, None).unwrap();
    s.set_item_group(items[3].id, None).unwrap();
    let bytes = export_bytes(&s, &ExportOptions::default());
    let mut fresh = store();
    import_archive(
        &mut fresh,
        Cursor::new(&bytes),
        "b",
        at(200),
        &keep_boards(),
    )
    .unwrap();
    let got = nesting(&fresh);
    assert_eq!(
        got[0],
        ("Outer".to_owned(), 0, vec!["B".to_owned(), "C".to_owned()])
    );
    assert_eq!(got[1].1, 1);
    // A sensitive B and C are left out: both groups have nothing to write.
    for i in [1, 2] {
        let mut secret = items[i].clone();
        secret.sensitive = true;
        secret.preview.clear();
        s.update_item(&secret, None).unwrap();
    }
    let bytes = export_bytes(&s, &ExportOptions::default());
    let mut fresh = store();
    import_archive(
        &mut fresh,
        Cursor::new(&bytes),
        "b",
        at(200),
        &keep_boards(),
    )
    .unwrap();
    assert_eq!(nesting(&fresh).len(), 1, "only Solo is left");
}

#[test]
fn an_archive_without_parents_imports_flat_and_a_bad_parent_is_refused() {
    let bytes = export_bytes(&nested_groups(), &ExportOptions::default());
    let flat = edit_json(&bytes, "items.json", |doc| {
        for g in doc["boards"][0]["lists"][0]["groups"]
            .as_array_mut()
            .unwrap()
        {
            g.as_object_mut().unwrap().remove("parent");
        }
    });
    let mut s = store();
    import_archive(&mut s, Cursor::new(&flat), "b", at(1), &keep_boards()).unwrap();
    let got = nesting(&s);
    assert_eq!(got.len(), 3);
    assert_eq!(
        got.iter().map(|g| g.1).sum::<usize>(),
        0,
        "every group is top level"
    );
    assert_healthy(&s);

    for bad in [
        // a parent the list does not hold
        json!("0198f3b0-0000-7000-8000-000000000001"),
        // the group in itself
        json!("self"),
        // a group in the group listed after it
        json!("later"),
    ] {
        let doc = edit_json(&bytes, "items.json", |doc| {
            let groups = doc["boards"][0]["lists"][0]["groups"]
                .as_array_mut()
                .unwrap();
            let value = match bad.as_str().unwrap() {
                "self" => groups[0]["id"].clone(),
                "later" => groups[1]["id"].clone(),
                other => json!(other),
            };
            groups[0]["parent"] = value;
        });
        let mut s = store();
        assert!(import_archive(&mut s, Cursor::new(&doc), "b", at(1), &keep_boards()).is_err());
        assert_eq!(counts(&s).2, 0, "nothing was written");
    }
}

#[test]
fn groups_nested_deeper_than_three_levels_are_refused() {
    let bytes = export_bytes(&nested_groups(), &ExportOptions::default());
    let doc = edit_json(&bytes, "items.json", |doc| {
        let groups = doc["boards"][0]["lists"][0]["groups"]
            .as_array_mut()
            .unwrap();
        let (outer, inner) = (groups[0]["id"].clone(), groups[1]["id"].clone());
        let mut third = groups[1].clone();
        third["id"] = json!("0198f3b0-0000-7000-8000-0000000000a3");
        third["parent"] = inner;
        let mut fourth = third.clone();
        fourth["id"] = json!("0198f3b0-0000-7000-8000-0000000000a4");
        fourth["parent"] = third["id"].clone();
        let _ = outer;
        groups.push(third);
        groups.push(fourth);
    });
    let mut s = store();
    assert!(import_archive(&mut s, Cursor::new(&doc), "b", at(1), &keep_boards()).is_err());
}

fn restoring() -> ImportOptions<'static> {
    ImportOptions {
        merge: MergeStrategy::Restore,
        ..keep_boards()
    }
}

fn first_list(s: &Store) -> snipdeck_core::ListId {
    let board = &s.boards().unwrap()[0];
    s.lists(board.id).unwrap()[0].id
}

/// Deletes the items titled `titles` of the first list for good.
fn delete_for_good(s: &mut Store, titles: &[&str]) {
    let items = s.items(first_list(s)).unwrap();
    for item in items.iter().filter(|i| titles.contains(&i.title.as_str())) {
        s.trash(Trashable::Item(item.id), at(150)).unwrap();
    }
    s.purge(at(160)).unwrap();
}

/// (depth, group name, titles of its own members, sorted) of the first list, top to bottom.
fn tree(s: &Store) -> Vec<(usize, String, Vec<String>)> {
    tree_of(s, first_list(s))
}

fn tree_of(s: &Store, list: snipdeck_core::ListId) -> Vec<(usize, String, Vec<String>)> {
    let items = s.items(list).unwrap();
    s.groups_of(list)
        .unwrap()
        .into_iter()
        .map(|run| {
            let mut titles: Vec<String> = run
                .items
                .iter()
                .map(|id| items.iter().find(|i| i.id == *id).unwrap().title.clone())
                .collect();
            titles.sort();
            (run.depth, run.group.name.to_string(), titles)
        })
        .collect()
}

fn row(depth: usize, group: &str, titles: &[&str]) -> (usize, String, Vec<String>) {
    (
        depth,
        group.to_owned(),
        titles.iter().map(|t| (*t).to_owned()).collect(),
    )
}

fn import_again(s: &mut Store, bytes: &[u8], options: &ImportOptions<'_>) {
    let report = import_archive(s, Cursor::new(bytes), "b", at(200), options).unwrap();
    assert!(!report.has_warnings(), "{:?}", report.warnings);
}

#[test]
fn a_restore_puts_an_item_back_into_the_group_it_came_from() {
    let mut s = grouped();
    let bytes = export_bytes(&s, &ExportOptions::default());
    delete_for_good(&mut s, &["C"]);
    import_again(&mut s, &bytes, &restoring());
    assert_eq!(
        tree(&s),
        [row(0, "Pair", &["B", "C"]), row(0, "Solo", &["E"])]
    );
    assert_healthy(&s);
}

/// Outer (A, then Inner (B, C)) and, in Inner, Core (D).
fn nested() -> Store {
    let mut s = store();
    let b = board(&mut s, "Work");
    let l = list(&mut s, b.id, "Replies");
    let ids: Vec<_> = ["A", "B", "C", "D", "E"]
        .iter()
        .map(|t| text_item(&mut s, l.id, t, t).id)
        .collect();
    let outer = Group::new(l.id, name("Outer"));
    s.create_group(&outer, &ids[..4]).unwrap();
    let inner = Group {
        parent: Some(outer.id),
        ..Group::new(l.id, name("Inner"))
    };
    s.create_group(&inner, &ids[1..4]).unwrap();
    let core = Group {
        parent: Some(inner.id),
        ..Group::new(l.id, name("Core"))
    };
    s.create_group(&core, &ids[3..4]).unwrap();
    s
}

fn whole_tree() -> Vec<(usize, String, Vec<String>)> {
    vec![
        row(0, "Outer", &["A"]),
        row(1, "Inner", &["B", "C"]),
        row(2, "Core", &["D"]),
    ]
}

#[test]
fn a_restore_joins_nested_groups_that_are_still_there() {
    let original = nested();
    assert_eq!(tree(&original), whole_tree());
    let bytes = export_bytes(&original, &ExportOptions::default());
    for gone in [
        &["A"][..],
        &["C"],
        &["A", "C"],
        &["D"],
        &["B", "C", "D"],
        &["A", "B", "D"],
    ] {
        let mut s = nested();
        delete_for_good(&mut s, gone);
        import_again(&mut s, &bytes, &restoring());
        assert_eq!(tree(&s), whole_tree(), "after losing {gone:?}");
        assert_healthy(&s);
    }
}

#[test]
fn a_restore_makes_again_only_the_groups_that_are_gone() {
    // Core lost its only item, so it went with it: it comes back inside the live Inner.
    let mut s = nested();
    let bytes = export_bytes(&s, &ExportOptions::default());
    delete_for_good(&mut s, &["D"]);
    assert_eq!(tree(&s).len(), 2);
    import_again(&mut s, &bytes, &restoring());
    assert_eq!(tree(&s), whole_tree());

    // Inner and Core both gone: both come back inside the live Outer.
    delete_for_good(&mut s, &["B", "C", "D"]);
    assert_eq!(tree(&s), [row(0, "Outer", &["A"])]);
    import_again(&mut s, &bytes, &restoring());
    assert_eq!(tree(&s), whole_tree());
    assert_healthy(&s);
}

#[test]
fn a_restore_does_not_merge_groups_of_one_name_in_different_parents_or_each_other() {
    // Two top-level "Twin" groups stay two, and a "Twin" inside "Box" is its own group.
    let build = || {
        let mut s = store();
        let b = board(&mut s, "Work");
        let l = list(&mut s, b.id, "Replies");
        let ids: Vec<_> = ["A", "B", "C", "D", "E", "F"]
            .iter()
            .map(|t| text_item(&mut s, l.id, t, t).id)
            .collect();
        s.create_group(&Group::new(l.id, name("Twin")), &ids[..2])
            .unwrap();
        let holder = Group::new(l.id, name("Box"));
        s.create_group(&holder, &ids[2..4]).unwrap();
        let inside = Group {
            parent: Some(holder.id),
            ..Group::new(l.id, name("Twin"))
        };
        s.create_group(&inside, &ids[3..4]).unwrap();
        s.create_group(&Group::new(l.id, name("Twin")), &ids[4..])
            .unwrap();
        s
    };
    let mut s = build();
    let before = tree(&s);
    let bytes = export_bytes(&s, &ExportOptions::default());
    delete_for_good(&mut s, &["B", "D", "F"]);
    import_again(&mut s, &bytes, &restoring());
    assert_eq!(tree(&s), before);
    assert_healthy(&s);
}

#[test]
fn a_plain_import_still_makes_its_own_groups() {
    let mut s = grouped();
    let bytes = export_bytes(&s, &ExportOptions::default());
    delete_for_good(&mut s, &["C"]);
    let skip = ImportOptions {
        merge: MergeStrategy::SkipDuplicates,
        ..keep_boards()
    };
    import_again(&mut s, &bytes, &skip);
    // A plain import does not reuse lists: its board and groups are its own, and the library's
    // group is left as it was.
    assert_eq!(tree(&s), [row(0, "Pair", &["B"]), row(0, "Solo", &["E"])]);
    let boards = s.boards().unwrap();
    assert_eq!(boards.len(), 2);
    let imported = s.lists(boards[1].id).unwrap()[0].id;
    // Only C was missing, so it is all the import brings, in its own "Pair".
    assert_eq!(tree_of(&s, imported), [row(0, "Pair", &["C"])]);
}

/// Work / Replies holding A B C D, the first two and the last two in a group each.
fn two_groups(first: &str, second: &str) -> Store {
    let mut s = store();
    let b = board(&mut s, "Work");
    let l = list(&mut s, b.id, "Replies");
    let ids: Vec<_> = ["A", "B", "C", "D"]
        .iter()
        .map(|t| text_item(&mut s, l.id, t, t).id)
        .collect();
    s.create_group(&Group::new(l.id, name(first)), &ids[..2])
        .unwrap();
    s.create_group(&Group::new(l.id, name(second)), &ids[2..])
        .unwrap();
    s
}

/// The first list's group called `called`.
fn group_called(s: &Store, called: &str) -> Group {
    s.groups_of(first_list(s))
        .unwrap()
        .into_iter()
        .map(|run| run.group)
        .find(|g| g.name.as_str() == called)
        .unwrap()
}

/// [`tree`] in name order, for when only who is where matters.
fn sorted_tree(s: &Store) -> Vec<(usize, String, Vec<String>)> {
    let mut rows = tree(s);
    rows.sort();
    rows
}

#[test]
fn a_restore_does_not_give_a_gone_groups_items_to_another_of_its_name() {
    for (first, second) in [("Twin", "Twin"), ("Work", "WORK")] {
        let mut s = two_groups(first, second);
        let bytes = export_bytes(&s, &ExportOptions::default());
        delete_for_good(&mut s, &["A", "B"]);
        import_again(&mut s, &bytes, &restoring());
        let mut want = vec![row(0, first, &["A", "B"]), row(0, second, &["C", "D"])];
        want.sort();
        assert_eq!(sorted_tree(&s), want);
        assert_healthy(&s);
    }
}

#[test]
fn a_restore_finds_a_group_that_was_renamed_since_the_backup() {
    let mut s = grouped();
    let bytes = export_bytes(&s, &ExportOptions::default());
    let mut pair = group_called(&s, "Pair");
    pair.name = name("Couple");
    s.update_group(&pair).unwrap();
    delete_for_good(&mut s, &["C"]);
    import_again(&mut s, &bytes, &restoring());
    assert_eq!(
        tree(&s),
        [row(0, "Couple", &["B", "C"]), row(0, "Solo", &["E"])]
    );
}

#[test]
fn a_restore_finds_a_group_that_was_moved_under_another_since_the_backup() {
    let mut s = two_groups("Mail", "Home");
    let bytes = export_bytes(&s, &ExportOptions::default());
    let home = group_called(&s, "Home");
    let d = s.items(first_list(&s)).unwrap()[3].id;
    s.reparent_group(
        group_called(&s, "Mail").id,
        Some(home.id),
        Placement::After(d),
    )
    .unwrap();
    delete_for_good(&mut s, &["A"]);
    import_again(&mut s, &bytes, &restoring());
    assert_eq!(
        tree(&s),
        [row(0, "Home", &["C", "D"]), row(1, "Mail", &["A", "B"])]
    );
    assert_healthy(&s);
}

#[test]
fn a_group_made_again_where_there_is_no_room_for_it_stands_on_its_own() {
    // Outer / Inner / Core in the backup. Inner and Core are then lost, and Outer is put two
    // levels down, where nothing fits inside it.
    let mut s = nested();
    let bytes = export_bytes(&s, &ExportOptions::default());
    delete_for_good(&mut s, &["B", "C", "D"]);
    let l = first_list(&s);
    let items = s.items(l).unwrap();
    let e = items.iter().find(|i| i.title == "E").unwrap().id;
    let top = Group::new(l, name("Top"));
    s.create_group(&top, &[e]).unwrap();
    let extra = text_item(&mut s, l, "F", "F").id;
    s.join_group(extra, top.id, GroupEnd::Last).unwrap();
    let middle = Group {
        parent: Some(top.id),
        ..Group::new(l, name("Middle"))
    };
    s.create_group(&middle, &[extra]).unwrap();
    s.reparent_group(
        group_called(&s, "Outer").id,
        Some(middle.id),
        Placement::After(extra),
    )
    .unwrap();
    import_again(&mut s, &bytes, &restoring());
    assert!(
        tree(&s).contains(&row(2, "Outer", &["A"])),
        "{:?}",
        tree(&s)
    );
    assert!(
        tree(&s).contains(&row(0, "Inner", &["B", "C"])),
        "{:?}",
        tree(&s)
    );
    assert!(tree(&s).contains(&row(1, "Core", &["D"])), "{:?}", tree(&s));
    assert_healthy(&s);
}

#[test]
fn a_restore_keeps_the_same_named_groups_of_two_lists_apart() {
    let mut s = store();
    let b = board(&mut s, "Work");
    for label in ["One", "Two"] {
        let l = list(&mut s, b.id, label);
        let ids: Vec<_> = ["x", "y"]
            .iter()
            .map(|t| text_item(&mut s, l.id, &format!("{label} {t}"), t).id)
            .collect();
        s.create_group(&Group::new(l.id, name("Pair")), &ids)
            .unwrap();
    }
    let lists: Vec<_> = s.lists(b.id).unwrap().iter().map(|l| l.id).collect();
    let before: Vec<_> = lists.iter().map(|l| tree_of(&s, *l)).collect();
    let bytes = export_bytes(&s, &ExportOptions::default());
    for l in &lists {
        let y = s.items(*l).unwrap()[1].id;
        s.trash(Trashable::Item(y), at(150)).unwrap();
    }
    s.purge(at(160)).unwrap();
    import_again(&mut s, &bytes, &restoring());
    let after: Vec<_> = lists.iter().map(|l| tree_of(&s, *l)).collect();
    assert_eq!(after, before);
}

#[test]
fn a_restore_does_not_join_the_groups_it_has_just_made() {
    // Two lists of one name, each with a "Pair": the restore makes one list for both (as it
    // always has), and each keeps its own group.
    let mut s = store();
    let b = board(&mut s, "Work");
    for t in ["x", "y"] {
        let l = list(&mut s, b.id, "Replies");
        let id = text_item(&mut s, l.id, t, t).id;
        s.create_group(&Group::new(l.id, name("Pair")), &[id])
            .unwrap();
    }
    let bytes = export_bytes(&s, &ExportOptions::default());
    let mut fresh = store();
    import_again(&mut fresh, &bytes, &restoring());
    assert_eq!(
        tree(&fresh),
        [row(0, "Pair", &["x"]), row(0, "Pair", &["y"])]
    );
}

#[test]
fn a_restore_of_several_missing_items_and_subgroups_keeps_each_run_whole() {
    let mut s = nested();
    let bytes = export_bytes(&s, &ExportOptions::default());
    delete_for_good(&mut s, &["A", "C", "D"]);
    import_again(&mut s, &bytes, &restoring());
    assert_eq!(tree(&s), whole_tree());
    assert_healthy(&s);
}

/// "Replies" holds "Pair" (x) and "Notes" holds its own "Pair" (y). "Notes" is then deleted for
/// good and "Replies" takes its name, so the archive's two lists both land in that one list: one
/// by id, the other by name.
fn two_lists_into_one(lose_first_pair: bool) -> Vec<Vec<String>> {
    let mut s = store();
    let b = board(&mut s, "Work");
    let replies = list(&mut s, b.id, "Replies");
    let notes = list(&mut s, b.id, "Notes");
    let x = text_item(&mut s, replies.id, "X", "X").id;
    let y = text_item(&mut s, notes.id, "Y", "Y").id;
    let first = Group::new(replies.id, name("Pair"));
    s.create_group(&first, &[x]).unwrap();
    s.create_group(&Group::new(notes.id, name("Pair")), &[y])
        .unwrap();
    let bytes = export_bytes(&s, &ExportOptions::default());

    s.trash(Trashable::List(notes.id), at(150)).unwrap();
    s.purge(at(160)).unwrap();
    let mut renamed = s.lists(b.id).unwrap()[0].clone();
    renamed.name = name("Notes");
    s.update_list(&renamed).unwrap();
    if lose_first_pair {
        s.trash(Trashable::Item(x), at(161)).unwrap();
        s.purge(at(170)).unwrap();
    }
    import_again(
        &mut s,
        &bytes,
        &ImportOptions {
            merge: MergeStrategy::Restore,
            ..keep_boards()
        },
    );

    let items = s.items(replies.id).unwrap();
    s.groups_of(replies.id)
        .unwrap()
        .into_iter()
        .map(|run| {
            run.items
                .iter()
                .map(|id| items.iter().find(|i| i.id == *id).unwrap().title.clone())
                .collect()
        })
        .collect()
}

#[test]
fn a_group_of_one_archived_list_is_not_joined_by_another_lists_group_of_that_name() {
    assert_eq!(two_lists_into_one(false), [["X"], ["Y"]]);
}

#[test]
fn a_group_made_again_for_one_archived_list_is_not_joined_by_the_next() {
    assert_eq!(two_lists_into_one(true), [["X"], ["Y"]]);
}

/// The database is made to refuse one write part way through a restore into groups that are
/// still there: nothing of the restore stays, not the items and not the groups already joined.
#[test]
fn a_restore_that_fails_while_joining_or_moving_groups_leaves_the_library_as_it_was() {
    let refusals = [
        // Joining the second group, after an item has joined the first.
        "BEFORE UPDATE OF group_id ON items
         WHEN NEW.group_id = (SELECT id FROM item_groups WHERE name = 'Inner')",
        // Putting the group made again back inside the one still there.
        "BEFORE UPDATE OF parent ON item_groups
         WHEN NEW.parent = (SELECT id FROM item_groups WHERE name = 'Inner')",
    ];
    for refusal in refusals {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path()).unwrap();
        let bytes = export_bytes(&nested(), &ExportOptions::default());
        import_again(&mut s, &bytes, &keep_boards());
        let bytes = export_bytes(&s, &ExportOptions::default());
        delete_for_good(&mut s, &["A", "C", "D"]);
        let before = (tree(&s), s.items(first_list(&s)).unwrap());

        let file = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().is_some_and(|x| x == "db"))
            .expect("the database file");
        rusqlite::Connection::open(file)
            .unwrap()
            .execute_batch(&format!(
                "CREATE TRIGGER refuse {refusal} BEGIN SELECT RAISE(ABORT, 'refused'); END;"
            ))
            .unwrap();
        let failed = import_archive(&mut s, Cursor::new(&bytes), "b", at(200), &restoring());
        let error = format!("{:?}", failed.expect_err("the write is refused"));
        assert!(error.contains("refused"), "{error}");
        assert_eq!((tree(&s), s.items(first_list(&s)).unwrap()), before);
        assert_healthy(&s);
    }
}

// ---- After one restore the groups have new ids: join by name only when it is certain ---------

/// Every group of the first list as its members' titles, sorted, so only who is with whom counts.
fn companies(s: &Store) -> Vec<Vec<String>> {
    let mut all: Vec<Vec<String>> = tree(s).into_iter().map(|row| row.2).collect();
    all.sort();
    all
}

/// Restores `original`'s export into an empty library, deletes `gone` for good there, restores
/// the same file again, and says who is with whom.
fn restored_twice(original: &Store, gone: &[&str]) -> Vec<Vec<String>> {
    let bytes = export_bytes(original, &ExportOptions::default());
    let mut s = store();
    import_again(&mut s, &bytes, &restoring());
    delete_for_good(&mut s, gone);
    import_again(&mut s, &bytes, &restoring());
    assert_healthy(&s);
    companies(&s)
}

/// Two lists both named "Replies", each with its own "Pair": x in one, y in the other.
fn two_replies() -> Store {
    let mut s = store();
    let b = board(&mut s, "Work");
    for title in ["x", "y"] {
        let l = list(&mut s, b.id, "Replies");
        let item = text_item(&mut s, l.id, title, title).id;
        s.create_group(&Group::new(l.id, name("Pair")), &[item])
            .unwrap();
    }
    s
}

#[test]
fn a_second_restore_keeps_two_lists_groups_apart_when_the_second_ones_item_is_gone() {
    assert_eq!(restored_twice(&two_replies(), &["y"]), [["x"], ["y"]]);
}

#[test]
fn a_second_restore_keeps_two_lists_groups_apart_when_the_first_ones_item_is_gone() {
    assert_eq!(restored_twice(&two_replies(), &["x"]), [["x"], ["y"]]);
}

#[test]
fn a_second_restore_keeps_two_groups_of_one_name_apart() {
    let mut s = store();
    let b = board(&mut s, "Work");
    let l = list(&mut s, b.id, "Replies");
    let ids: Vec<_> = ["a", "b", "c", "d"]
        .iter()
        .map(|t| text_item(&mut s, l.id, t, t).id)
        .collect();
    for pair in ids.chunks(2) {
        s.create_group(&Group::new(l.id, name("Twin")), pair)
            .unwrap();
    }
    assert_eq!(restored_twice(&s, &["a", "b"]), [["a", "b"], ["c", "d"]]);
}

#[test]
fn a_second_restore_still_joins_the_one_group_of_its_name() {
    let mut s = store();
    let b = board(&mut s, "Work");
    let l = list(&mut s, b.id, "Replies");
    let ids: Vec<_> = ["a", "b"]
        .iter()
        .map(|t| text_item(&mut s, l.id, t, t).id)
        .collect();
    s.create_group(&Group::new(l.id, name("Pair")), &ids)
        .unwrap();
    assert_eq!(restored_twice(&s, &["a"]), [["a", "b"]]);
}
