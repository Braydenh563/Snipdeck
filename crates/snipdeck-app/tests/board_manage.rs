//! Manage boards: counts, reorder, start board, and deleting a board or list (not necessarily the
//! open one) with its contents kept, moved or deleted, each one Undo step.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use snipdeck_app::{
    controller::{Controller, ListContents, MainScreen, Services},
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

/// The first board ever made is the library's home ("My Snippets" in a new one): the other boards
/// group things, so it cannot be deleted.
#[test]
fn the_home_board_is_marked_and_cannot_be_deleted() {
    let mut ctl = seeded();
    let r = rows(&mut ctl);
    assert!(r[0].home && !r[1].home, "the first board made is home");
    ctl.main_delete_board(r[0].id);
    assert_eq!(ctl.store().boards().unwrap().len(), 2, "still there");
    assert!(ctl.main_screen().toast.is_none(), "and nothing was said");
}

/// Deleting a board takes its lists and items with it and never re-homes them on another board:
/// restoring it from the Trash (or Undo) brings the whole board back, and the other board is
/// untouched.
#[test]
fn a_deleted_board_takes_its_lists_with_it_and_restores_whole() {
    let mut ctl = seeded();
    let before = total_items(&ctl);
    let r = rows(&mut ctl);
    let (work, personal) = (r[0].id, r[1].id);
    let (work_lists, personal_lists) = (r[0].lists, r[1].lists);
    ctl.main_delete_board(personal);
    assert_eq!(
        ctl.store().lists(work).unwrap().len(),
        work_lists,
        "no lists moved"
    );
    assert_eq!(total_items(&ctl), before - r[1].items);
    ctl.main_open(Section::Trash);
    let screen = ctl.main_screen();
    let at = screen
        .rows
        .iter()
        .position(|row| row.title == "Personal")
        .expect("the board's row");
    assert!(
        matches!(
            screen.rows[at].key,
            snipdeck_app::main_window::Key::Board(_)
        ),
        "a board row, not an item"
    );
    ctl.main_action(snipdeck_app::controller::MainAction::Restore, at);
    assert_eq!(ctl.store().boards().unwrap().len(), 2);
    assert_eq!(ctl.store().lists(personal).unwrap().len(), personal_lists);
    assert_eq!(ctl.store().lists(work).unwrap().len(), work_lists);
    assert_eq!(total_items(&ctl), before);
}

#[test]
fn deleting_a_board_with_its_contents_trashes_them_and_undo_brings_them_back() {
    let mut ctl = seeded();
    let before = total_items(&ctl);
    let r = rows(&mut ctl);
    ctl.main_delete_board(r[1].id);
    assert_eq!(total_items(&ctl), before - r[1].items);
    ctl.main_undo();
    assert_eq!(total_items(&ctl), before);
}

#[test]
fn the_only_board_left_is_never_deleted() {
    let mut ctl = seeded();
    let r = rows(&mut ctl);
    ctl.main_delete_board(r[1].id);
    ctl.main_delete_board(r[0].id);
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
fn clearing_a_board_trashes_every_item_as_one_undo_step_and_keeps_board_and_lists() {
    let mut ctl = seeded();
    let before = total_items(&ctl);
    let r = rows(&mut ctl);
    let (work, personal) = (r[0].id, r[1].id);
    let lists = ctl.store().lists(personal).unwrap().len();
    assert!(r[1].items >= 1);
    ctl.main_clear_board(personal);
    assert_eq!(total_items(&ctl), before - r[1].items);
    assert_eq!(ctl.store().boards().unwrap().len(), 2);
    assert_eq!(ctl.store().lists(personal).unwrap().len(), lists);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::BoardCleared {
            count: r[1].items,
            name: "Personal".into()
        }
    );
    assert_eq!(
        rows(&mut ctl)[0].items,
        r[0].items,
        "other boards untouched"
    );
    ctl.main_undo();
    assert_eq!(total_items(&ctl), before);
    assert_eq!(ctl.store().lists(work).unwrap().len(), r[0].lists);
}

#[test]
fn clearing_an_empty_board_does_nothing() {
    let mut ctl = seeded();
    let personal = rows(&mut ctl)[1].id;
    ctl.main_clear_board(personal);
    let before = total_items(&ctl);
    let toast = ctl.main_screen().toast.clone();
    ctl.main_clear_board(personal);
    assert_eq!(total_items(&ctl), before);
    assert_eq!(ctl.main_screen().toast, toast, "no second toast");
}

#[test]
fn deleting_the_start_board_makes_the_home_board_the_start_board() {
    let mut ctl = seeded();
    let r = rows(&mut ctl);
    ctl.main_set_start_board(r[1].id);
    assert!(rows(&mut ctl)[1].start);
    ctl.main_delete_board(r[1].id);
    let rows = rows(&mut ctl);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].start && rows[0].home);
}

#[test]
fn the_home_board_stays_home_after_a_reorder_and_is_the_start_fallback() {
    let mut ctl = seeded();
    let r = rows(&mut ctl);
    let home = r.iter().find(|b| b.home).expect("a home board").id;
    ctl.main_move_board(home, 1);
    let moved = rows(&mut ctl);
    assert!(moved.iter().find(|b| b.id == home).unwrap().home);
    assert!(!moved[0].home, "home is not first after the move");
    let other = moved[0].id;
    ctl.main_set_start_board(other);
    ctl.main_delete_board(other);
    let _ = rows(&mut ctl);
    assert_eq!(ctl.start_board(), Some(home));
}
