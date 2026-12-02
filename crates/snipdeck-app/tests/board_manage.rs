//! Manage boards: counts, reorder, start board, and deleting a board or list (not necessarily the
//! open one) with its contents kept, moved or deleted, each one Undo step.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use snipdeck_app::{
    controller::{BoardContents, Controller, ListContents, MainScreen, Services},
    demo,
    host::{FakeTargets, FixedClock},
    main_window::Section,
    settings::Settings,
    toast::ToastMessage,
};
use snipdeck_core::Timestamp;
use snipdeck_platform::testing::{FakeClipboard, FakeKeyboard, FakeTiming};
use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store, TrashRepo};

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;

fn now() -> Timestamp {
    "2026-10-17T10:30:00Z".parse().expect("timestamp")
}

fn seeded() -> Ctl {
    Controller::new(
        demo::store(now()).expect("demo store"),
        Services {
            clipboard: FakeClipboard::default(),
            keyboard: FakeKeyboard::default(),
            timing: FakeTiming::default(),
        },
        Box::new(FakeTargets::new(Some(demo::target()))),
        Box::new(FixedClock::new(now())),
        Settings::default(),
    )
    .expect("controller")
}

fn rows(ctl: &mut Ctl) -> Vec<snipdeck_app::controller::BoardRow> {
    ctl.main_manage_boards_open();
    ctl.main_screen().board_rows.expect("rows while open")
}

fn message(screen: &MainScreen) -> ToastMessage {
    screen.toast.as_ref().expect("a toast").message.clone()
}

fn total_items(ctl: &Ctl) -> usize {
    ctl.store()
        .boards()
        .unwrap()
        .iter()
        .flat_map(|b| ctl.store().lists(b.id).unwrap())
        .map(|l| ctl.store().items(l.id).unwrap().len())
        .sum()
}

#[test]
fn the_manager_lists_every_board_with_list_and_item_counts() {
    let mut ctl = seeded();
    assert!(ctl.main_screen().board_rows.is_none(), "closed by default");
    let rows = rows(&mut ctl);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name, "Work");
    assert!(rows[0].open && rows[0].start);
    assert!(rows[0].lists >= 1 && rows[0].items >= 1);
    assert_eq!(
        rows.iter().map(|r| r.items).sum::<usize>(),
        total_items(&ctl)
    );
    ctl.main_manage_boards_close();
    assert!(ctl.main_screen().board_rows.is_none());
}

#[test]
fn a_board_moves_up_and_down_without_being_the_open_one() {
    let mut ctl = seeded();
    let personal = rows(&mut ctl)[1].id;
    ctl.main_move_board(personal, -1);
    let names: Vec<_> = rows(&mut ctl).into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Personal", "Work"]);
    assert_eq!(ctl.main_screen().board_name, "Work", "the open board stays");
    ctl.undo();
    let names: Vec<_> = rows(&mut ctl).into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Work", "Personal"]);
}

#[test]
fn the_start_board_is_remembered_and_marked() {
    let mut ctl = seeded();
    let personal = rows(&mut ctl)[1].id;
    ctl.main_set_start_board(personal);
    let rows = rows(&mut ctl);
    assert!(!rows[0].start && rows[1].start);
    assert_eq!(ctl.settings().start_board, personal.to_string());
}

#[test]
fn deleting_a_board_that_is_not_open_can_move_its_lists_to_another_board() {
    let mut ctl = seeded();
    let before = total_items(&ctl);
    let r = rows(&mut ctl);
    let (work, personal) = (r[0].id, r[1].id);
    let personal_lists = r[1].lists;
    ctl.main_delete_board(personal, BoardContents::MoveTo(work));
    assert_eq!(ctl.store().boards().unwrap().len(), 1);
    assert_eq!(total_items(&ctl), before, "nothing was trashed with it");
    assert_eq!(
        ctl.store().lists(work).unwrap().len(),
        r[0].lists + personal_lists
    );
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::BoardTrashed {
            name: "Personal".into()
        }
    );
    ctl.main_undo();
    assert_eq!(ctl.store().boards().unwrap().len(), 2);
    assert_eq!(ctl.store().lists(personal).unwrap().len(), personal_lists);
    assert_eq!(ctl.store().lists(work).unwrap().len(), r[0].lists);
    assert_eq!(total_items(&ctl), before);
}

#[test]
fn deleting_a_board_with_its_contents_trashes_them_and_undo_brings_them_back() {
    let mut ctl = seeded();
    let before = total_items(&ctl);
    let r = rows(&mut ctl);
    ctl.main_delete_board(r[1].id, BoardContents::Delete);
    assert_eq!(total_items(&ctl), before - r[1].items);
    ctl.main_undo();
    assert_eq!(total_items(&ctl), before);
}

#[test]
fn the_last_board_and_a_move_onto_itself_are_refused() {
    let mut ctl = seeded();
    let r = rows(&mut ctl);
    ctl.main_delete_board(r[0].id, BoardContents::MoveTo(r[0].id));
    assert_eq!(ctl.store().boards().unwrap().len(), 2);
    ctl.main_delete_board(r[1].id, BoardContents::Delete);
    ctl.main_delete_board(r[0].id, BoardContents::Delete);
    assert_eq!(ctl.store().boards().unwrap().len(), 1);
}

fn lists_of_open_board(ctl: &mut Ctl) -> Vec<snipdeck_core::List> {
    let board = ctl.main_screen().lists[0].id;
    let board = ctl.store().list(board).unwrap().board_id;
    ctl.store().lists(board).unwrap()
}

#[test]
fn deleting_a_list_can_keep_its_items_in_another_list_and_undo_restores_them() {
    let mut ctl = seeded();
    let lists = lists_of_open_board(&mut ctl);
    assert!(lists.len() >= 2);
    let (gone, other) = (lists[0].id, lists[1].id);
    let moved = ctl.store().items(gone).unwrap().len();
    let had = ctl.store().items(other).unwrap().len();
    ctl.main_delete_list(gone, ListContents::Keep);
    assert_eq!(ctl.store().items(other).unwrap().len(), had + moved);
    assert!(ctl.store().list(gone).is_err());
    ctl.main_undo();
    assert_eq!(ctl.store().items(gone).unwrap().len(), moved);
    assert_eq!(ctl.store().items(other).unwrap().len(), had);
}

#[test]
fn deleting_a_list_with_its_items_trashes_both() {
    let mut ctl = seeded();
    let before = total_items(&ctl);
    let gone = lists_of_open_board(&mut ctl)[0].id;
    let moved = ctl.store().items(gone).unwrap().len();
    ctl.main_delete_list(gone, ListContents::Delete);
    assert_eq!(total_items(&ctl), before - moved);
    ctl.main_undo();
    assert_eq!(total_items(&ctl), before);
}

#[test]
fn a_board_always_keeps_one_list() {
    let mut ctl = seeded();
    ctl.main_open(Section::All);
    let board = lists_of_open_board(&mut ctl)[0].board_id;
    let before = total_items(&ctl);
    // Delete every list but keep the items: they gather in the one list that is left behind.
    for _ in 0..8 {
        let lists = ctl.store().lists(board).unwrap();
        let first_is_fresh =
            lists.len() == 1 && !ctl.store().items(lists[0].id).unwrap().is_empty();
        if first_is_fresh && lists.len() == 1 {
            break;
        }
        ctl.main_delete_list(lists[0].id, ListContents::Keep);
    }
    let lists = ctl.store().lists(board).unwrap();
    assert_eq!(lists.len(), 1);
    assert_eq!(total_items(&ctl), before);
    // Deleting that last list with its items leaves a fresh empty one.
    ctl.main_delete_list(lists[0].id, ListContents::Delete);
    let lists = ctl.store().lists(board).unwrap();
    assert_eq!(lists.len(), 1);
    assert_eq!(ctl.store().items(lists[0].id).unwrap().len(), 0);
    assert_ne!(ctl.store().trashed().unwrap().len(), 0);
}

#[test]
fn a_board_name_another_board_has_is_refused_and_its_own_name_is_fine() {
    use snipdeck_app::main_window::NameError;
    let mut ctl = seeded();
    let r = rows(&mut ctl);
    let (work, personal) = (r[0].id, r[1].id);
    // A new board called "work" (any case) stays in the editor with the reason.
    ctl.main_new_board();
    ctl.main_editor_save("work", None, None, snipdeck_core::Sort::MANUAL);
    assert_eq!(
        ctl.main_screen().editor.expect("still open").name_error,
        Some(NameError::Taken)
    );
    assert_eq!(ctl.store().boards().unwrap().len(), 2);
    // Renaming Personal to Work is refused; keeping its own name (new colour) is not.
    ctl.main_edit_board_by_id(personal);
    ctl.main_editor_save("Work", None, None, snipdeck_core::Sort::MANUAL);
    assert_eq!(
        ctl.main_screen().editor.expect("still open").name_error,
        Some(NameError::Taken)
    );
    ctl.main_editor_save("Personal", None, None, snipdeck_core::Sort::MANUAL);
    assert!(ctl.main_screen().editor.is_none());
    assert_eq!(ctl.store().board(work).unwrap().name.as_str(), "Work");
}

#[test]
fn deleting_the_start_board_makes_another_board_the_start_board() {
    let mut ctl = seeded();
    let r = rows(&mut ctl);
    let (work, personal) = (r[0].id, r[1].id);
    ctl.main_set_start_board(personal);
    ctl.main_delete_board(personal, BoardContents::Delete);
    let r = rows(&mut ctl);
    assert_eq!(r.len(), 1);
    assert!(r[0].start && r[0].id == work, "the survivor starts");
    assert_eq!(ctl.start_board(), Some(work));
}

#[test]
fn clearing_a_board_trashes_every_item_in_one_undo_step_and_keeps_the_board_and_lists() {
    let mut ctl = seeded();
    let r = rows(&mut ctl);
    let (work, other) = (r[0].id, r[1].id);
    let (lists, items) = (r[0].lists, r[0].items);
    let elsewhere = r[1].items;
    assert!(items > 1, "the demo board has items to clear");
    ctl.main_clear_board(work);
    let after = rows(&mut ctl);
    assert_eq!(
        (after[0].lists, after[0].items),
        (lists, 0),
        "lists stay, items go"
    );
    assert_eq!(after[1].items, elsewhere, "another board is untouched");
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::BoardCleared {
            name: "Work".into(),
            count: items
        }
    );
    assert_eq!(ctl.store().boards().unwrap().len(), 2);
    // One Undo brings every item back.
    ctl.main_undo();
    let back = rows(&mut ctl);
    assert_eq!(back[0].items, items);
    assert_eq!(back[1].id, other);
    // A board with nothing in it: no step, no toast.
    ctl.main_clear_board(work);
    ctl.main_clear_board(work);
    let empty = rows(&mut ctl);
    assert_eq!(empty[0].items, 0);
    let toasts_before = ctl.main_screen().toast.clone();
    ctl.main_clear_board(work);
    assert_eq!(
        ctl.main_screen().toast,
        toasts_before,
        "nothing to clear: nothing said"
    );
}
