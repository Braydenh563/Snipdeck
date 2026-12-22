//! Undo and Redo put the rows of a group back in their exact places: next to trashed rows, after a
//! row was restored from its toast, and after one was erased for good.

use super::*;
use crate::controller::MainAction;
use crate::main_window::{Section, SelectMode};
use snipdeck_store::{GroupRepo as _, Trashable};

fn open() -> (World, snipdeck_core::ListId) {
    let mut w = world();
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    add(&mut w.ctl.store, list, ItemKind::Text, "Five", "fifth");
    w.ctl.main_open(Section::List(list));
    (w, list)
}

fn titles(w: &World, list: snipdeck_core::ListId) -> Vec<String> {
    let items = w.ctl.store.items(list).expect("items");
    items.into_iter().map(|i| i.title).collect()
}

/// How many items each group has in its run, in list order.
fn runs(w: &World, list: snipdeck_core::ListId) -> Vec<usize> {
    let runs = w.ctl.store.groups_of(list).expect("groups");
    runs.iter().map(|r| r.run.len()).collect()
}

fn group(w: &mut World, rows: &[usize]) {
    w.ctl.main_select(rows[0], SelectMode::Replace);
    for r in &rows[1..] {
        w.ctl.main_select(*r, SelectMode::Toggle);
    }
    w.ctl.main_group_marked(rows[0]);
    w.ctl.main_group_rename_ended();
    w.ctl.main_clear_selection();
}

const ALL: [&str; 5] = ["One", "Two", "Three", "Greeting", "Five"];

/// Only live rows are compared after one Undo.
#[test]
fn undo_of_a_group_move_from_the_top_keeps_the_members_order() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1, 2, 3]);
    // Rows: [Group] One Two Three Greeting Five. Delete Three, drag the header below Five.
    w.ctl.main_action(MainAction::Delete, 3);
    let before = titles(&w, list);
    assert_eq!(before, ["One", "Two", "Greeting", "Five"]);
    w.ctl.main_drop_row(0, 4);
    assert_eq!(titles(&w, list), ["Five", "One", "Two", "Greeting"]);
    w.ctl.undo();
    assert_eq!(titles(&w, list), before, "one Undo");
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL, "both undone");
}

/// The delete is undone from its toast, then Ctrl+Z takes the group move back.
#[test]
fn undo_of_a_group_move_after_the_toast_restored_the_row_above() {
    let (mut w, list) = open();
    group(&mut w, &[2]);
    // Rows: One Two [Group] Three Greeting Five.
    w.ctl.main_action(MainAction::Delete, 1);
    w.ctl.main_drop_row(1, 4);
    assert_eq!(titles(&w, list), ["One", "Greeting", "Five", "Three"]);
    assert!(w.ctl.undo.is_some(), "the delete's toast still offers Undo");
    w.ctl.main_undo();
    assert_eq!(
        titles(&w, list),
        ["One", "Two", "Greeting", "Five", "Three"]
    );
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL);
}

/// The same with a new group, then Redo and Undo again.
#[test]
fn redo_of_a_group_made_around_a_row_the_toast_restored() {
    let (mut w, list) = open();
    w.ctl.main_action(MainAction::Delete, 1);
    group(&mut w, &[0, 1]);
    assert!(w.ctl.undo.is_some(), "the delete's toast still offers Undo");
    w.ctl.main_undo();
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL, "both undone");
    w.ctl.redo();
    w.ctl.redo();
    w.ctl.undo();
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL, "redone and undone again");
}

/// The group taken out was all its parent held.
#[test]
fn undo_of_an_unnest_that_empties_the_parent() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1]);
    // Rows: [Outer] One Two ...: both make a group inside Outer.
    group(&mut w, &[1, 2]);
    assert_eq!(runs(&w, list), [2, 2]);
    w.ctl.main_group_nest_start(1);
    w.ctl.main_group_nest_chosen(0);
    assert_eq!(runs(&w, list), [2], "Outer went");
    w.ctl.undo();
    assert_eq!(
        runs(&w, list),
        [2, 2],
        "toast {:?}",
        w.ctl.toast.as_ref().map(|t| &t.toast.message)
    );
}

/// The parent still exists but holds only a trashed row.
#[test]
fn undo_of_a_move_out_of_a_nested_group_whose_parent_has_only_trash() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1]);
    group(&mut w, &[2]);
    // Rows: [Outer] One [Inner] Two Three ...
    w.ctl.main_action(MainAction::Delete, 1);
    assert_eq!(runs(&w, list), [1, 1]);
    // Rows: [Outer] [Inner] Two Three Greeting Five: Two goes below Greeting.
    w.ctl.main_drop_row(2, 4);
    assert_eq!(runs(&w, list), [] as [usize; 0]);
    w.ctl.undo();
    assert_eq!(
        runs(&w, list),
        [1, 1],
        "toast {:?}",
        w.ctl.toast.as_ref().map(|t| &t.toast.message)
    );
}

/// The trashed member comes back into the group too.
#[test]
fn undo_of_ungroup_keeps_a_trashed_member_in_the_group() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1, 2]);
    w.ctl.main_action(MainAction::Delete, 3);
    w.ctl.main_group_ungroup(0);
    w.ctl.undo();
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL);
    assert_eq!(
        runs(&w, list),
        [3],
        "One, Two and Three are the group again"
    );
}

/// A member of the moved run was erased for good.
#[test]
fn undo_of_a_group_move_after_a_member_was_erased() {
    let (mut w, list) = open();
    add(&mut w.ctl.store, list, ItemKind::Text, "Six", "sixth");
    add(&mut w.ctl.store, list, ItemKind::Text, "Seven", "seventh");
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    group(&mut w, &[1, 2, 3, 4, 5]);
    // Rows: One [Group] Two Three Greeting Five Six Seven.
    w.ctl.main_drop_row(1, 7);
    assert_eq!(
        titles(&w, list),
        ["One", "Seven", "Two", "Three", "Greeting", "Five", "Six"]
    );
    let gone = Trashable::Item(w.ids[3]);
    let now = w.clock.now();
    w.ctl.store.trash(gone, now).expect("trash");
    w.ctl.purge_entries(&[gone]);
    w.ctl.undo();
    assert_eq!(
        titles(&w, list),
        ["One", "Two", "Three", "Five", "Six", "Seven"]
    );
}

/// A member restored from its toast while the group was elsewhere is a member again.
#[test]
fn undo_of_a_group_move_takes_a_restored_member_back_in() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1, 2]);
    w.ctl.main_action(MainAction::Delete, 2);
    // Rows: [Group] One Three Greeting Five.
    w.ctl.main_drop_row(0, 4);
    assert!(w.ctl.undo.is_some(), "the delete's toast still offers Undo");
    w.ctl.main_undo();
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL);
    assert_eq!(runs(&w, list), [3], "one block, with Two in it");
}

/// Undo stops at an edit of a sensitive member, and the older move of its group goes with it: the
/// group stays whole where it is.
#[test]
fn undo_past_a_sensitive_edit_leaves_the_whole_group_where_it_is() {
    let (w, list) = open();
    let mut w = undo_lock::with_keys(w);
    let two = w.ids[1];
    use_paste::make_sensitive(&mut w, two);
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    group(&mut w, &[0, 1, 2]);
    w.ctl.main_drop_row(0, 5);
    assert_eq!(
        titles(&w, list),
        ["Greeting", "Five", "One", "Two", "Three"]
    );
    undo_lock::edit_text(&mut w, two, "another secret");
    w.ctl.undo();
    let said = w.ctl.toast.as_ref().map(|t| &t.toast.message);
    assert_eq!(said, Some(&ToastMessage::UndoStopped));
    w.ctl.undo();
    assert_eq!(
        titles(&w, list),
        ["Greeting", "Five", "One", "Two", "Three"]
    );
    assert_eq!(runs(&w, list), [3]);
}

/// Erasing a member does not take the Undo of the ungrouping with it, so the move before it still
/// finds its group.
#[test]
fn undo_of_a_move_and_an_ungroup_after_a_member_was_erased() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1, 2]);
    w.ctl.main_drop_row(0, 5);
    w.ctl.main_group_ungroup(2);
    assert_eq!(runs(&w, list), [] as [usize; 0]);
    let gone = Trashable::Item(w.ids[1]);
    let now = w.clock.now();
    w.ctl.store.trash(gone, now).expect("trash");
    w.ctl.purge_entries(&[gone]);
    w.ctl.undo();
    assert_eq!(runs(&w, list), [2], "the group is back");
    w.ctl.undo();
    assert_eq!(titles(&w, list), ["One", "Three", "Greeting", "Five"]);
    assert_eq!(runs(&w, list), [2]);
}

/// A nested group with only trash in it goes back into the group that was dissolved.
#[test]
fn undo_of_ungroup_keeps_a_nested_group_that_holds_only_trash() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1]);
    group(&mut w, &[2]);
    assert_eq!(runs(&w, list), [2, 1]);
    // Rows: [Outer] One [Inner] Two ...
    w.ctl.main_action(MainAction::Delete, 3);
    w.ctl.main_group_ungroup(0);
    w.ctl.undo();
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL);
    assert_eq!(runs(&w, list), [2, 1]);
}

/// The same when the toast restored that row first: it lies between two members.
#[test]
fn undo_of_ungroup_around_a_restored_nested_row_moves_nothing() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1, 2]);
    group(&mut w, &[2]);
    assert_eq!(runs(&w, list), [3, 1]);
    w.ctl.main_action(MainAction::Delete, 3);
    w.ctl.main_group_ungroup(0);
    assert!(w.ctl.undo.is_some(), "the delete's toast still offers Undo");
    w.ctl.main_undo();
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL);
    assert_eq!(runs(&w, list), [3, 1]);
}

/// A first member restored after the group was dissolved is in it again too.
#[test]
fn undo_of_ungroup_takes_back_a_member_restored_at_the_edge() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1, 2]);
    w.ctl.main_action(MainAction::Delete, 1);
    w.ctl.main_group_ungroup(0);
    assert!(w.ctl.undo.is_some(), "the delete's toast still offers Undo");
    w.ctl.main_undo();
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL);
    assert_eq!(runs(&w, list), [3]);
}

// ---- Found by the review of 22 December ----------------------------------------------------------

/// What must hold after any step: no group is split by a row that is not in it, and every row of a
/// group is in the group's own list.
pub(super) fn sound(w: &World) -> Result<(), String> {
    let s = &w.ctl.store;
    let board = s.boards().expect("boards")[0].id;
    for l in s.lists(board).expect("lists") {
        let order: Vec<_> = s
            .items(l.id)
            .expect("items")
            .iter()
            .map(|i| (i.id, s.seat(i.id).expect("seat").group))
            .collect();
        let groups = s.groups_of(l.id).expect("groups");
        for g in &groups {
            let at: Vec<_> = g
                .run
                .iter()
                .map(|i| order.iter().position(|(o, _)| o == i))
                .collect();
            if at.windows(2).any(|w| w[1] != w[0].map(|n| n + 1)) {
                return Err(format!("{:?} is split: {at:?}", g.group.name));
            }
        }
        for (row, group) in order {
            if group.is_some_and(|id| groups.iter().all(|g| g.group.id != id)) {
                return Err(format!("{row} is in a group of another list"));
            }
        }
    }
    Ok(())
}

/// Presses Undo until nothing is left; the library must be sound after each.
fn undo_all(w: &mut World) {
    while w.ctl.history.undo_len() > 0 {
        let left = w.ctl.history.undo_len();
        w.ctl.undo();
        let said = w.ctl.toast.as_ref().map(|t| &t.toast.message);
        assert_eq!(sound(w), Ok(()), "{left} steps were left, toast {said:?}");
        assert!(w.ctl.history.undo_len() < left, "Undo did nothing");
    }
}

/// One, H(Two Three Greeting), Five, K(Six Seven), Eight.
fn two_groups() -> (World, snipdeck_core::ListId) {
    let (w, list) = open();
    let mut w = undo_lock::with_keys(w);
    for title in ["Six", "Seven", "Eight"] {
        add(&mut w.ctl.store, list, ItemKind::Text, title, title);
    }
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    group(&mut w, &[1, 2, 3]);
    group(&mut w, &[6, 7]);
    assert_eq!(runs(&w, list), [3, 2]);
    (w, list)
}

/// A sensitive row left the group that had moved, and went between the rows of another.
#[test]
fn undo_past_a_sensitive_row_that_went_to_another_group_splits_nothing() {
    let (mut w, list) = two_groups();
    let greeting = w.ids[3];
    use_paste::make_sensitive(&mut w, greeting);
    // Rows: One [H] Two Three Greeting Five [K] Six Seven Eight.
    w.ctl.main_drop_row(1, 5);
    // Rows: One Five [H] Two Three Greeting [K] Six Seven Eight.
    w.ctl.main_drop_row(5, 7);
    assert_eq!(runs(&w, list), [2, 3], "Greeting is in the other group");
    undo_lock::edit_text(&mut w, greeting, "another secret");
    undo_all(&mut w);
}

/// The same with a row that only stood beside the group that moved.
#[test]
fn undo_past_a_sensitive_neighbour_that_went_to_another_group_splits_nothing() {
    let (mut w, list) = two_groups();
    let one = w.ids[0];
    use_paste::make_sensitive(&mut w, one);
    w.ctl.main_drop_row(1, 5);
    // Rows: One Five [H] Two Three Greeting [K] Six Seven Eight.
    w.ctl.main_drop_row(0, 7);
    assert_eq!(runs(&w, list), [3, 3], "One is in the other group");
    undo_lock::edit_text(&mut w, one, "another secret");
    undo_all(&mut w);
}

/// A sensitive member went to another list after its group was dissolved.
#[test]
fn undo_of_ungroup_leaves_a_member_that_went_to_another_list() {
    let (w, list) = open();
    let mut w = undo_lock::with_keys(w);
    let one = w.ids[0];
    use_paste::make_sensitive(&mut w, one);
    group(&mut w, &[0, 1, 2]);
    group(&mut w, &[2]);
    w.ctl.main_group_ungroup(0);
    let board = w.ctl.store.list(list).expect("list").board_id;
    let lists = w.ctl.store.lists(board).expect("lists");
    let to = lists.iter().position(|l| l.id != list).expect("another");
    w.ctl.main_drop_on_list(0, to);
    assert_eq!(
        w.ctl.store.item(one).expect("item").list_id,
        lists[to].id,
        "One moved"
    );
    undo_lock::edit_text(&mut w, one, "another secret");
    undo_all(&mut w);
}

/// A nested group held only trash when its parent was dissolved, and the toast then restored it.
#[test]
fn undo_of_ungroup_and_a_move_after_the_toast_restored_the_nested_row() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1, 2]);
    group(&mut w, &[3]);
    assert_eq!(runs(&w, list), [3, 1]);
    // Rows: [Outer] One Two [Inner] Three Greeting Five.
    w.ctl.main_action(MainAction::Delete, 4);
    let end = w.ctl.main_screen().rows.len() - 1;
    w.ctl.main_drop_row(0, end);
    assert_eq!(titles(&w, list), ["Greeting", "Five", "One", "Two"]);
    w.ctl.main_group_ungroup(2);
    assert_eq!(runs(&w, list), [] as [usize; 0]);
    assert!(w.ctl.undo.is_some(), "the delete's toast still offers Undo");
    w.ctl.main_undo();
    w.ctl.undo();
    // Three is back at its old place, away from the group: it stays out of it.
    assert_eq!(
        titles(&w, list),
        ["Three", "Greeting", "Five", "One", "Two"]
    );
    assert_eq!(runs(&w, list), [1, 2], "the ungrouping is undone");
    w.ctl.undo();
    assert_eq!(titles(&w, list), ALL, "and the move");
}

/// A member's move to another list is taken back from its toast after the group was dissolved.
#[test]
fn undo_of_ungroup_after_the_toast_brought_a_member_back_from_another_list() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1, 2]);
    let board = w.ctl.store.list(list).expect("list").board_id;
    let lists = w.ctl.store.lists(board).expect("lists");
    let to = lists.iter().position(|l| l.id != list).expect("another");
    w.ctl.main_drop_on_list(2, to);
    assert_eq!(runs(&w, list), [2]);
    w.ctl.main_group_ungroup(0);
    // Whether the toast still offers it or not, the group comes back whole.
    w.ctl.main_undo();
    while w.ctl.history.undo_len() > 1 {
        w.ctl.undo();
    }
    assert_eq!(titles(&w, list), ALL);
    assert_eq!(runs(&w, list), [3]);
}

/// Every row near the group was in the Trash when it moved, and the Trash was emptied.
#[test]
fn undo_of_a_group_move_among_many_trashed_rows_after_the_trash_was_emptied() {
    let (mut w, list) = open();
    let now = w.clock.now();
    let mut gone = Vec::new();
    // One, 20 rows, Six Seven, 20 rows, Eight Nine.
    let mut fill = |w: &mut World| {
        for _ in 0..20 {
            let id = add(&mut w.ctl.store, list, ItemKind::Text, "gone", "gone");
            gone.push(Trashable::Item(id));
        }
    };
    fill(&mut w);
    for title in ["Six", "Seven"] {
        add(&mut w.ctl.store, list, ItemKind::Text, title, title);
    }
    fill(&mut w);
    for title in ["Eight", "Nine"] {
        add(&mut w.ctl.store, list, ItemKind::Text, title, title);
    }
    for id in &gone {
        w.ctl.store.trash(*id, now).expect("trash");
    }
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    let before = titles(&w, list);
    group(&mut w, &[5, 6]);
    // Rows: One Two Three Greeting Five [Group] Six Seven Eight Nine.
    w.ctl.main_drop_row(5, 9);
    assert_ne!(titles(&w, list), before);
    w.ctl.purge_entries(&gone);
    w.ctl.undo();
    assert_eq!(titles(&w, list), before);
}

/// Nothing is left of the dissolved group, so no toast may say that Undo brought it back.
#[test]
fn undo_of_ungroup_after_every_member_was_erased_claims_nothing() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1]);
    group(&mut w, &[2]);
    assert_eq!(runs(&w, list), [2, 1]);
    w.ctl.main_group_ungroup(0);
    let gone = [Trashable::Item(w.ids[0]), Trashable::Item(w.ids[1])];
    let now = w.clock.now();
    for g in gone {
        w.ctl.store.trash(g, now).expect("trash");
    }
    w.ctl.purge_entries(&gone);
    w.ctl.undo();
    assert_eq!(titles(&w, list), ["Three", "Greeting", "Five"]);
    assert_eq!(runs(&w, list), [] as [usize; 0]);
    let said = w.ctl.toast.as_ref().map(|t| &t.toast.message);
    assert!(
        !matches!(
            said,
            Some(ToastMessage::Undone {
                action: crate::history::Action::Group,
                ..
            })
        ),
        "{said:?}"
    );
}

// ---- Found by the random tests with 1000 seeds ---------------------------------------------------

/// A sensitive edit drops the group's move, and the older step then puts a member back where the
/// group was: it may not go into the group from there.
#[test]
fn undo_of_a_member_that_left_a_group_that_moved_since_splits_nothing() {
    let (mut w, list) = two_groups();
    let greeting = w.ids[3];
    use_paste::make_sensitive(&mut w, greeting);
    // Rows: One [H] Two Three Greeting Five [K] Six Seven Eight.
    w.ctl.main_drop_row(2, 9);
    // Rows: One [H] Three Greeting Five [K] Six Seven Eight Two.
    w.ctl.main_drop_row(1, 4);
    let moved = [
        "One", "Five", "Three", "Greeting", "Six", "Seven", "Eight", "Two",
    ];
    assert_eq!(titles(&w, list), moved);
    undo_lock::edit_text(&mut w, greeting, "another secret");
    w.ctl.undo();
    w.ctl.undo();
    assert_eq!(sound(&w), Ok(()));
    assert_eq!(
        titles(&w, list)[..4],
        ["One", "Two", "Five", "Three"],
        "Two is back in its place"
    );
    assert_eq!(runs(&w, list), [2, 2], "and in no group there");
    undo_all(&mut w);
}

/// A restore takes a member out of a group that moved; Undo of the restore puts that back too, or
/// the older steps bring the member back outside its group.
#[test]
fn undo_of_a_restore_remembers_the_group_the_row_was_in() {
    let (mut w, list) = open();
    group(&mut w, &[0, 1, 2]);
    // Rows: [Group] One Two Three Greeting Five.
    w.ctl.main_action(MainAction::Delete, 3);
    w.ctl.main_drop_row(0, 4);
    assert_eq!(titles(&w, list), ["Greeting", "Five", "One", "Two"]);
    w.ctl.main_open(Section::Trash);
    w.ctl.main_action(MainAction::Restore, 0);
    w.ctl.main_open(Section::List(list));
    assert_eq!(runs(&w, list), [2], "Three came back outside the group");
    for _ in 0..3 {
        w.ctl.undo();
    }
    assert_eq!(titles(&w, list), ALL);
    assert_eq!(runs(&w, list), [3]);
    for _ in 0..3 {
        w.ctl.redo();
    }
    assert_eq!(runs(&w, list), [2]);
    for _ in 0..3 {
        w.ctl.undo();
    }
    assert_eq!(
        (titles(&w, list), runs(&w, list)),
        (ALL.map(String::from).to_vec(), vec![3])
    );
}

/// The same when the group held nothing else and the row came back inside another one: its own group
/// is gone then.
#[test]
fn undo_of_a_restore_makes_a_group_again_that_held_only_the_row() {
    let (mut w, list) = open();
    group(&mut w, &[1]);
    let run = w.ctl.store.groups_of(list).expect("groups").remove(0);
    // Rows: One [Group] Two Three Greeting Five.
    w.ctl.main_action(MainAction::Delete, 2);
    group(&mut w, &[0, 1]);
    w.ctl.main_open(Section::Trash);
    w.ctl.main_action(MainAction::Restore, 0);
    w.ctl.main_open(Section::List(list));
    assert_eq!(runs(&w, list), [3], "Two came back between One and Three");
    for _ in 0..3 {
        w.ctl.undo();
    }
    assert_eq!(titles(&w, list), ALL);
    let back = w.ctl.store.groups_of(list).expect("groups").remove(0);
    assert_eq!((back.group, back.run), (run.group, run.run));
}
