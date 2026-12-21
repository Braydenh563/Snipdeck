//! Undo puts rows back in the order they had, even when a trashed row stood between them.

use super::*;
use crate::controller::MainAction;
use crate::main_window::Section;

/// Opens the Replies list (One, Two, Three, Greeting) in the Main window.
fn open_replies() -> World {
    let mut w = world();
    let board = w.ctl.store().boards().expect("boards")[0].id;
    let replies = w.ctl.store().lists(board).expect("lists")[0].id;
    w.ctl.main_open(Section::List(replies));
    w
}

fn titles(w: &mut World) -> Vec<String> {
    w.ctl
        .main_screen()
        .rows
        .iter()
        .map(|r| r.title.clone())
        .collect()
}

/// Delete "Two", then move "Three" (which followed it) to another list: undoing both must give
/// One, Two, Three, Greeting. The move's undo used to place "Three" right after "One", before the
/// trashed "Two" still sat between them, so restoring "Two" swapped the pair.
#[test]
fn undoing_a_delete_and_a_later_move_keeps_the_order_around_the_trashed_row() {
    let mut w = open_replies();
    let before = titles(&mut w);
    w.ctl.main_action(MainAction::Delete, 1);
    w.ctl.main_action(MainAction::Move, 1);
    w.ctl.main_move_to(1);
    assert_eq!(
        titles(&mut w),
        ["One", "Greeting"],
        "Two deleted, Three moved"
    );
    w.ctl.undo();
    w.ctl.undo();
    assert_eq!(titles(&mut w), before, "both steps undone");
}

/// The same with the row after the trashed one staying put: One, Two, Three where "Three" is
/// deleted and "Two" moved away.
#[test]
fn undoing_a_delete_and_a_move_of_the_row_before_it_keeps_the_order() {
    let mut w = open_replies();
    let before = titles(&mut w);
    w.ctl.main_action(MainAction::Delete, 2);
    w.ctl.main_action(MainAction::Move, 1);
    w.ctl.main_move_to(1);
    w.ctl.undo();
    w.ctl.undo();
    assert_eq!(titles(&mut w), before, "both steps undone");
}
