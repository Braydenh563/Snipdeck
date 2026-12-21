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
/// trashed "Two" (which keeps its rank), so restoring "Two" swapped the pair.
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

/// Redo after both undos lands in the same state again: the placement it replays is exact too.
#[test]
fn redoing_a_delete_and_a_later_move_gives_the_same_rows() {
    let mut w = open_replies();
    w.ctl.main_action(MainAction::Delete, 1);
    w.ctl.main_action(MainAction::Move, 1);
    w.ctl.main_move_to(1);
    let after = titles(&mut w);
    w.ctl.undo();
    w.ctl.undo();
    w.ctl.redo();
    w.ctl.redo();
    assert_eq!(titles(&mut w), after, "both steps redone");
}
