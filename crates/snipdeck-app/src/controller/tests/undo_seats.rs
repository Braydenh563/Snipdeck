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

/// Undo stops at an edit of a sensitive member; the move of its group is still taken back whole.
#[test]
fn undo_past_a_sensitive_edit_moves_the_whole_group() {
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
    assert_eq!(titles(&w, list), ALL);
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
