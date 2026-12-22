//! Groups inside a list (v1.1 slice 3a): a named run of contiguous items.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]
#![allow(
    clippy::many_single_char_names,
    reason = "items A..E are named a..e in the tests"
)]

mod common;

use common::*;
use snipdeck_core::{Group, ItemId, ListAccent, ListId, Placement};
use snipdeck_store::{
    BoardRepo, GroupDelete, GroupEnd, GroupRepo, ItemRepo, ListRepo, Store, TrashRepo, Trashable,
};

const FIXTURE_V7: &[u8] = include_bytes!("fixtures/v7.db");

/// A list with items A..E; returns the list and the ids in order.
fn five(s: &mut Store) -> (ListId, Vec<ItemId>) {
    let b = board(s, "Work");
    let l = list(s, b.id, "Replies");
    let ids = ["A", "B", "C", "D", "E"]
        .iter()
        .map(|t| item(s, l.id, t, t).id)
        .collect();
    (l.id, ids)
}

fn runs(s: &Store, list: ListId) -> Vec<(String, Vec<ItemId>)> {
    s.groups_of(list)
        .unwrap()
        .into_iter()
        .map(|r| (r.group.name.to_string(), r.items))
        .collect()
}

#[test]
fn v8_keeps_items_and_adds_no_groups() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("snipdeck.db"), FIXTURE_V7).unwrap();
    let s = Store::open(dir.path()).unwrap();
    assert_eq!(s.schema_version().unwrap(), snipdeck_store::SCHEMA_VERSION);
    assert!(dir.path().join("snipdeck.db.pre-v7.bak").exists());
    let board = s.boards().unwrap().remove(0);
    let list = s.lists(board.id).unwrap().remove(0);
    assert_eq!(titles(&s, list.id), ["Greeting", "Wifi"]);
    assert_eq!(
        s.groups_of(list.id).unwrap(),
        [] as [snipdeck_store::GroupRun; 0]
    );
    assert_eq!(s.trashed().unwrap().len(), 1, "the trashed item survives");
    assert_healthy(&s);
}

#[test]
fn a_group_keeps_its_members_contiguous() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let [a, b, c, d, e] = ids[..] else { panic!() };
    let g = Group::new(l, name("Greetings"));
    // Members given out of order and apart: they gather at the first one's place, list order.
    s.create_group(&g, &[c, a]).unwrap();
    assert_eq!(titles(&s, l), ["A", "C", "B", "D", "E"]);
    assert_eq!(runs(&s, l), [("Greetings".to_owned(), vec![a, c])]);

    // After a member: joins. First/Last or after a non-member: leaves (or stays out).
    s.move_item(b, l, Placement::After(a)).unwrap();
    assert_eq!(runs(&s, l)[0].1, [a, b, c]);
    s.move_item(d, l, Placement::After(e)).unwrap();
    s.move_item(b, l, Placement::Last).unwrap();
    assert_eq!(titles(&s, l), ["A", "C", "E", "D", "B"]);
    assert_eq!(runs(&s, l)[0].1, [a, c]);
    s.move_item(e, l, Placement::First).unwrap();
    assert_eq!(runs(&s, l)[0].1, [a, c]);
    assert_healthy(&s);
}

#[test]
fn an_emptied_group_goes() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let g = Group::new(l, name("Pair"));
    s.create_group(&g, &ids[..2]).unwrap();
    s.move_item(ids[0], l, Placement::Last).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[1]]);
    s.trash(Trashable::Item(ids[1]), at(5)).unwrap();
    assert!(runs(&s, l).is_empty(), "no live member, no header");
    s.restore(Trashable::Item(ids[1])).unwrap();
    assert_eq!(
        runs(&s, l).len(),
        1,
        "restored member brings the group back"
    );
}

#[test]
fn moving_to_another_list_leaves_the_group() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let bid = s.boards().unwrap()[0].id;
    let other = list(&mut s, bid, "Other");
    s.create_group(&Group::new(l, name("G")), &ids[..2])
        .unwrap();
    s.move_item(ids[0], other.id, Placement::Last).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[1]]);
    assert_eq!(
        runs(&s, other.id),
        [] as [(std::string::String, std::vec::Vec<snipdeck_core::ItemId>); 0]
    );
    assert_healthy(&s);
}

#[test]
fn move_run_moves_a_whole_group() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let [a, b, c, d, e] = ids[..] else { panic!() };
    s.create_group(&Group::new(l, name("BC")), &[b, c]).unwrap();
    s.move_run(s.groups_of(l).unwrap()[0].group.id, Placement::Last)
        .unwrap();
    assert_eq!(titles(&s, l), ["A", "D", "E", "B", "C"]);
    s.move_run(s.groups_of(l).unwrap()[0].group.id, Placement::First)
        .unwrap();
    assert_eq!(titles(&s, l), ["B", "C", "A", "D", "E"]);
    s.move_run(s.groups_of(l).unwrap()[0].group.id, Placement::After(d))
        .unwrap();
    assert_eq!(titles(&s, l), ["A", "D", "B", "C", "E"]);

    // After a member of another group lands after that group's end, never inside it.
    s.create_group(&Group::new(l, name("AD")), &[a, d]).unwrap();
    let bc = s
        .groups_of(l)
        .unwrap()
        .into_iter()
        .find(|r| r.items[0] == b)
        .unwrap();
    s.move_run(bc.group.id, Placement::After(a)).unwrap();
    assert_eq!(titles(&s, l), ["A", "D", "B", "C", "E"]);
    assert_eq!(runs(&s, l).len(), 2);
    let _ = e;
    assert_healthy(&s);
}

#[test]
fn deleting_a_group_keeps_or_trashes_its_items() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let g = Group::new(l, name("G"));
    s.create_group(&g, &ids[1..3]).unwrap();
    s.delete_group(g.id, GroupDelete::Keep).unwrap();
    assert_eq!(
        runs(&s, l),
        [] as [(std::string::String, std::vec::Vec<snipdeck_core::ItemId>); 0]
    );
    assert_eq!(titles(&s, l), ["A", "B", "C", "D", "E"]);

    let g2 = Group::new(l, name("G2"));
    s.create_group(&g2, &ids[1..3]).unwrap();
    s.delete_group(g2.id, GroupDelete::TrashItems(at(9)))
        .unwrap();
    assert_eq!(titles(&s, l), ["A", "D", "E"]);
    assert_eq!(s.trashed().unwrap().len(), 2);
    assert_eq!(s.groups_of(l).unwrap(), [] as [snipdeck_store::GroupRun; 0]);
}

#[test]
fn renaming_collapsing_and_joining() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let mut g = Group::new(l, name("Old"));
    s.create_group(&g, &ids[..2]).unwrap();
    g.name = name("New");
    g.collapsed = true;
    s.update_group(&g).unwrap();
    s.join_group(ids[4], g.id, GroupEnd::Last).unwrap();
    let r = s.groups_of(l).unwrap();
    assert_eq!(
        (r[0].group.name.as_str(), r[0].group.collapsed),
        ("New", true)
    );
    assert_eq!(r[0].items, [ids[0], ids[1], ids[4]]);
    assert_eq!(titles(&s, l), ["A", "B", "E", "C", "D"]);
    // A group needs a member and members of its own list.
    assert!(s.create_group(&Group::new(l, name("X")), &[]).is_err());
    let bid = s.boards().unwrap()[0].id;
    let other = list(&mut s, bid, "Other");
    let stray = item(&mut s, other.id, "Z", "Z").id;
    assert!(s.create_group(&Group::new(l, name("X")), &[stray]).is_err());
}

#[test]
fn a_group_keeps_a_colour_until_it_is_cleared() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let mut g = Group::new(l, name("Greetings"));
    assert_eq!(g.colour, None, "a new group has no colour");
    g.colour = Some(ListAccent::Teal);
    s.create_group(&g, &ids[..2]).unwrap();
    assert_eq!(
        s.groups_of(l).unwrap()[0].group.colour,
        Some(ListAccent::Teal)
    );

    g.colour = Some(ListAccent::Rose);
    s.update_group(&g).unwrap();
    assert_eq!(s.groups_of(l).unwrap()[0].group, g);

    g.colour = None;
    s.update_group(&g).unwrap();
    assert_eq!(s.groups_of(l).unwrap()[0].group.colour, None);
}

#[test]
fn a_batch_can_group_and_roll_back() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let done: Result<(), snipdeck_store::Error> = s.transaction(|b| {
        b.create_group(&Group::new(l, name("G")), &ids[..2])?;
        Err(snipdeck_store::Error::Corrupt("stop".to_owned()))
    });
    assert!(done.is_err());
    assert_eq!(s.groups_of(l).unwrap(), [] as [snipdeck_store::GroupRun; 0]);
}

#[test]
fn moving_from_another_list_after_a_member_joins_its_group() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let bid = s.boards().unwrap()[0].id;
    let other = list(&mut s, bid, "Other");
    let x = item(&mut s, other.id, "X", "X").id;
    s.create_group(&Group::new(l, name("G")), &ids[..3])
        .unwrap();
    s.move_item(x, l, Placement::After(ids[0])).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[0], x, ids[1], ids[2]]);
    // A move out of a group into another list's plain spot leaves no group behind.
    s.move_item(x, other.id, Placement::Last).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[0], ids[1], ids[2]]);
    assert_eq!(
        runs(&s, other.id),
        [] as [(std::string::String, std::vec::Vec<snipdeck_core::ItemId>); 0]
    );
}

#[test]
fn joining_at_the_start_keeps_a_firsts_membership_on_undo() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let g = Group::new(l, name("G"));
    s.create_group(&g, &ids[1..4]).unwrap(); // B C D
    // Move the first member out (as a drag would), then undo it: back at the start.
    s.move_item(ids[1], l, Placement::Last).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[2], ids[3]]);
    s.join_group(ids[1], g.id, GroupEnd::First).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[1], ids[2], ids[3]]);
    assert_eq!(titles(&s, l), ["A", "B", "C", "D", "E"]);
    // With nothing before the run it goes to the very top.
    s.move_item(ids[0], l, Placement::Last).unwrap();
    s.join_group(ids[4], g.id, GroupEnd::First).unwrap();
    assert_eq!(titles(&s, l), ["E", "B", "C", "D", "A"]);
    assert_healthy(&s);
}

#[test]
fn restoring_after_trash_items_brings_the_header_back() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let g = Group::new(l, name("G"));
    s.create_group(&g, &ids[1..3]).unwrap();
    s.delete_group(g.id, GroupDelete::TrashItems(at(9)))
        .unwrap();
    assert_eq!(
        runs(&s, l),
        [] as [(std::string::String, std::vec::Vec<snipdeck_core::ItemId>); 0]
    );
    s.restore(Trashable::Item(ids[1])).unwrap();
    s.restore(Trashable::Item(ids[2])).unwrap();
    assert_eq!(runs(&s, l), [("G".to_owned(), vec![ids[1], ids[2]])]);
}

fn group_rows(dir: &std::path::Path) -> i64 {
    rusqlite::Connection::open(dir.join("snipdeck.db"))
        .unwrap()
        .query_row("SELECT count(*) FROM item_groups", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn purging_the_last_members_removes_the_group() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut s = Store::open(dir.path()).unwrap();
        let (l, ids) = five(&mut s);
        s.create_group(&Group::new(l, name("G")), &ids[1..3])
            .unwrap();
        s.trash(Trashable::Item(ids[1]), at(1)).unwrap();
        s.trash(Trashable::Item(ids[2]), at(2)).unwrap();
        s.purge(at(10)).unwrap();
    }
    assert_eq!(group_rows(dir.path()), 0);
    {
        let mut s = Store::open(dir.path()).unwrap();
        let (l, ids) = five(&mut s);
        s.create_group(&Group::new(l, name("G")), &ids[..1])
            .unwrap();
        s.trash(Trashable::Item(ids[0]), at(1)).unwrap();
        s.purge_entry(Trashable::Item(ids[0])).unwrap();
    }
    assert_eq!(group_rows(dir.path()), 0);
}

/// A restored item whose rank lies inside another group's run (not reachable through the
/// store's own calls, but a damaged or hand-edited file could) never splits that run.
#[test]
fn a_restored_item_inside_a_run_never_splits_it() {
    let dir = tempfile::tempdir().unwrap();
    let (l, ids) = {
        let mut s = Store::open(dir.path()).unwrap();
        let (l, ids) = five(&mut s);
        s.create_group(&Group::new(l, name("G")), &ids[..2])
            .unwrap(); // A B
        s.trash(Trashable::Item(ids[3]), at(1)).unwrap(); // D, ungrouped
        (l, ids)
    };
    {
        // Put D's rank between A and B.
        let raw = rusqlite::Connection::open(dir.path().join("snipdeck.db")).unwrap();
        raw.execute(
            "UPDATE items SET rank = (SELECT (a.rank + b.rank) / 2 FROM items a, items b
                                       WHERE a.id = ?1 AND b.id = ?2) WHERE id = ?3",
            rusqlite::params![
                ids[0].as_uuid().as_bytes(),
                ids[1].as_uuid().as_bytes(),
                ids[3].as_uuid().as_bytes()
            ],
        )
        .unwrap();
    }
    let mut s = Store::open(dir.path()).unwrap();
    s.restore(Trashable::Item(ids[3])).unwrap();
    let r = runs(&s, l);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].1, [ids[0], ids[3], ids[1]], "joined rather than split");
}

#[test]
fn set_item_group_sets_the_exact_membership_without_moving_the_item() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let a = Group::new(l, name("A"));
    s.create_group(&a, &ids[0..2]).unwrap(); // A B
    // C sits right below the group: moving it back After B would make it a member.
    s.move_item(ids[2], l, Placement::After(ids[1])).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[0], ids[1], ids[2]]);
    s.set_item_group(ids[2], None).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[0], ids[1]], "C is out, in place");
    assert_eq!(titles(&s, l), ["A", "B", "C", "D", "E"]);
    s.set_item_group(ids[2], Some(a.id)).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[0], ids[1], ids[2]]);
    // A group of another list, or none at all, is refused and changes nothing.
    assert!(
        s.set_item_group(ids[3], Some(Group::new(l, name("X")).id))
            .is_err()
    );
    assert_healthy(&s);
}

#[test]
fn a_trashed_items_group_can_be_set_and_its_path_read() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let a = Group::new(l, name("A"));
    s.create_group(&a, &ids[0..1]).unwrap();
    s.trash(Trashable::Item(ids[0]), at(1)).unwrap();
    s.trash(Trashable::Item(ids[4]), at(1)).unwrap();
    let path: Vec<_> = s.group_path(a.id).unwrap().iter().map(|g| g.id).collect();
    assert_eq!(path, [a.id], "it holds only a row in the Trash");
    s.set_item_group(ids[4], Some(a.id)).unwrap();
    s.set_item_group(ids[0], None).unwrap();
    assert_eq!(s.seat(ids[0]).unwrap().group, None);
    s.restore(Trashable::Item(ids[4])).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[4]]);
    assert_healthy(&s);
}

/// A row set into a group from past its end leaves it again, in place.
#[test]
fn settle_leaves_no_group_split_and_changes_nothing_when_none_is() {
    let mut s = store();
    let (l, ids) = five(&mut s);
    let a = Group::new(l, name("A"));
    s.create_group(&a, &ids[0..2]).unwrap(); // A B
    s.settle(&ids).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[0], ids[1]]);
    s.set_item_group(ids[4], Some(a.id)).unwrap();
    s.settle(&[ids[3], ids[4]]).unwrap();
    assert_eq!(runs(&s, l)[0].1, [ids[0], ids[1]], "E left the group");
    assert_eq!(titles(&s, l), ["A", "B", "C", "D", "E"]);
    assert_healthy(&s);
}

/// Rows that are together already keep their place when they become a group, also past a trashed
/// row between them: that one goes back to where it was.
#[test]
fn grouping_two_rows_leaves_the_trashed_one_between_them_in_its_place() {
    let mut s = store();
    let (l, id) = five(&mut s);
    s.trash(Trashable::Item(id[1]), at(5)).unwrap();
    s.create_group(&Group::new(l, name("Group")), &[id[0], id[2]])
        .unwrap();
    let group = s.groups_of(l).unwrap()[0].group.id;
    s.delete_group(group, GroupDelete::Keep).unwrap();
    s.restore(Trashable::Item(id[1])).unwrap();
    assert_eq!(titles(&s, l), ["A", "B", "C", "D", "E"]);
}

/// A list with one item per letter of `names`, and a group of those in `grouped`.
fn lettered(s: &mut Store, names: &str, grouped: &str) -> (ListId, Vec<ItemId>, Group) {
    let b = board(s, "Work");
    let l = list(s, b.id, "Replies").id;
    let ids: Vec<ItemId> = names
        .chars()
        .map(|c| item(s, l, &c.to_string(), "x").id)
        .collect();
    let members: Vec<ItemId> = names
        .chars()
        .zip(&ids)
        .filter(|(c, _)| grouped.contains(*c))
        .map(|(_, id)| *id)
        .collect();
    let group = Group::new(l, name("G"));
    s.create_group(&group, &members).unwrap();
    (l, ids, group)
}

fn erase(s: &mut Store, id: ItemId) {
    s.trash(Trashable::Item(id), at(5)).unwrap();
    s.purge_entry(Trashable::Item(id)).unwrap();
}

#[test]
fn a_run_goes_back_in_order_after_one_of_its_rows_was_erased() {
    let mut s = store();
    let (l, ids, g) = lettered(&mut s, "ABTCY", "ABTC");
    s.trash(Trashable::Item(ids[2]), at(1)).unwrap();
    let was = s.run_place(g.id).unwrap();
    s.move_run(g.id, Placement::Last).unwrap();
    erase(&mut s, ids[1]);
    s.put_run(g.id, &was).unwrap();
    assert_eq!(titles(&s, l), ["A", "C", "Y"]);
    s.restore(Trashable::Item(ids[2])).unwrap();
    assert_eq!(titles(&s, l), ["A", "T", "C", "Y"]);
    assert_eq!(runs(&s, l)[0].1, [ids[0], ids[2], ids[3]]);
}

#[test]
fn a_run_goes_back_after_a_renumber_and_the_loss_of_the_row_above() {
    let mut s = store();
    let (l, ids, g) = lettered(&mut s, "PQA", "A");
    // Fill the gap between P and Q, so moving the group there numbers the list again.
    for n in 0..20 {
        let at = Placement::After(ids[0]);
        item_at(&mut s, l, &format!("n{n}"), "x", at);
    }
    let was = s.run_place(g.id).unwrap();
    s.move_run(g.id, Placement::After(ids[0])).unwrap();
    erase(&mut s, ids[1]);
    s.put_run(g.id, &was).unwrap();
    assert_eq!(titles(&s, l).last().unwrap(), "A");
    assert_healthy(&s);
}

#[test]
fn a_run_needs_its_group() {
    let mut s = store();
    let (l, _, g) = lettered(&mut s, "ABC", "AB");
    let was = s.run_place(g.id).unwrap();
    s.move_run(g.id, Placement::Last).unwrap();
    s.delete_group(g.id, GroupDelete::Keep).unwrap();
    assert!(s.put_run(g.id, &was).is_err(), "nothing to put back");
    assert_eq!(titles(&s, l), ["C", "A", "B"]);
}

/// Random lists with trashed rows and full gaps: a run that moved goes back exactly, and when rows
/// were erased or restored in between, the rows left keep their order and the run stays whole.
#[test]
fn a_run_goes_back_whatever_happened_to_its_neighbours() {
    for seed in 1..=150_u64 {
        let mut x = seed;
        let mut pick = |n: usize| {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from((x >> 33) % u64::try_from(n).unwrap()).unwrap()
        };
        let mut s = store();
        let first = 1 + pick(4);
        let last = first + 1 + pick(4);
        let (l, mut ids, g) = {
            let names = "ABCDEFGHIJKL";
            lettered(&mut s, names, &names[first..=last])
        };
        if pick(2) == 0 {
            // Halve one gap until it is full.
            let anchor = pick(12);
            for _ in 0..17 {
                let new = item_at(&mut s, l, "n", "x", Placement::After(ids[anchor])).id;
                let below = ids.iter().position(|i| *i == ids[anchor]).unwrap() + 1;
                ids.insert(below, new);
            }
        }
        let whole = s.items(l).unwrap();
        let order: Vec<ItemId> = whole.iter().map(|i| i.id).collect();
        let mut hidden = Vec::new();
        for _ in 0..pick(4) {
            let id = order[pick(order.len())];
            if !hidden.contains(&id) && s.run_place(g.id).unwrap().rows != [id] {
                s.trash(Trashable::Item(id), at(1)).unwrap();
                hidden.push(id);
            }
        }
        let was = s.run_place(g.id).unwrap();
        let live = s.items(l).unwrap();
        let outside: Vec<ItemId> = live
            .iter()
            .map(|i| i.id)
            .filter(|i| !was.rows.contains(i))
            .collect();
        let to = match pick(outside.len() + 1) {
            0 => Placement::First,
            n => Placement::After(outside[n - 1]),
        };
        s.move_run(g.id, to).unwrap();
        let mut erased = Vec::new();
        for _ in 0..pick(3) {
            let id = order[pick(order.len())];
            let only = s.run_place(g.id).unwrap().rows == [id];
            if !hidden.contains(&id) && !erased.contains(&id) && !only {
                erase(&mut s, id);
                erased.push(id);
            }
        }
        let restored = hidden.pop().filter(|_| pick(2) == 0);
        if let Some(id) = restored {
            s.restore(Trashable::Item(id)).unwrap();
        }
        s.put_run(g.id, &was).unwrap();
        let expected: Vec<ItemId> = order
            .iter()
            .copied()
            .filter(|i| live.iter().any(|l| l.id == *i) || restored == Some(*i))
            .filter(|i| !erased.contains(i))
            .collect();
        let got: Vec<ItemId> = s.items(l).unwrap().iter().map(|i| i.id).collect();
        assert_eq!(got, expected, "seed {seed}");
        let run = s.groups_of(l).unwrap().remove(0).run;
        let start = got.iter().position(|i| *i == run[0]).unwrap();
        assert_eq!(got[start..start + run.len()], run, "seed {seed}: one block");
        assert_healthy(&s);
    }
}
