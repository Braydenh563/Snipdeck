//! Manage lists: the open board's lists (every board's with "All boards") with their counts, edit,
//! reorder and delete, each change one Undo step.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use snipdeck_app::{
    controller::{Controller, ListContents, ListRow, Services},
    demo,
    host::{FakeTargets, FixedClock},
    main_window::EditorKind,
    settings::Settings,
};
use snipdeck_core::Timestamp;
use snipdeck_platform::testing::{FakeClipboard, FakeKeyboard, FakeTiming};
use snipdeck_store::{ItemRepo, ListRepo, Store};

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

fn rows(ctl: &mut Ctl) -> Vec<ListRow> {
    ctl.main_manage_lists_open();
    ctl.main_screen().list_rows.expect("rows while open")
}

fn names(ctl: &mut Ctl) -> Vec<String> {
    rows(ctl).into_iter().map(|r| r.name).collect()
}

fn open_all_boards(ctl: &mut Ctl) {
    ctl.main_board_menu_open();
    ctl.main_board_menu_activate(2);
}

#[test]
fn the_window_lists_the_open_boards_lists_with_their_item_counts() {
    let mut ctl = seeded();
    assert!(ctl.main_screen().list_rows.is_none(), "closed by default");
    let rows = rows(&mut ctl);
    let sidebar = ctl.main_screen().lists;
    assert_eq!(rows.len(), sidebar.len());
    for (row, side) in rows.iter().zip(&sidebar) {
        assert_eq!(row.id, side.id);
        assert_eq!(row.items, ctl.store().items(row.id).unwrap().len());
        assert_eq!(row.items, side.count);
    }
    assert!(!rows[0].can_up && rows[0].can_down);
    assert!(rows[rows.len() - 1].can_up && !rows[rows.len() - 1].can_down);
    ctl.main_manage_lists_close();
    assert!(ctl.main_screen().list_rows.is_none());
}

#[test]
fn with_all_boards_every_boards_lists_are_named_with_their_board() {
    let mut ctl = seeded();
    open_all_boards(&mut ctl);
    let names = names(&mut ctl);
    assert_eq!(names.len(), 4);
    assert!(names.iter().all(|n| n.contains(" \u{b7} ")), "{names:?}");
    assert!(names[0].starts_with("Work \u{b7} "));
    assert!(names[3].starts_with("Personal \u{b7} "));
}

#[test]
fn a_list_moves_down_and_up_and_one_undo_puts_it_back() {
    let mut ctl = seeded();
    let before = names(&mut ctl);
    let first = rows(&mut ctl)[0].id;
    ctl.main_move_list_by_id(first, 1);
    let after = names(&mut ctl);
    assert_eq!(after[1], before[0]);
    assert_eq!(after[0], before[1]);
    ctl.undo();
    assert_eq!(names(&mut ctl), before);
    // Moving the first list up lands on itself: nothing changes.
    ctl.main_move_list_by_id(first, -1);
    assert_eq!(names(&mut ctl), before);
}

#[test]
fn with_all_boards_a_list_never_leaves_its_board() {
    let mut ctl = seeded();
    open_all_boards(&mut ctl);
    let before = names(&mut ctl);
    let rows = rows(&mut ctl);
    let first_of_personal = rows.iter().find(|r| r.board != rows[0].board).unwrap();
    assert!(
        !first_of_personal.can_up,
        "its neighbour above is another board's"
    );
    ctl.main_move_list_by_id(first_of_personal.id, -1);
    assert_eq!(names(&mut ctl), before);
    let last_of_work = rows
        .iter()
        .rev()
        .find(|r| r.board == rows[0].board)
        .unwrap();
    assert!(!last_of_work.can_down);
}

#[test]
fn edit_opens_the_list_editor_on_that_list() {
    let mut ctl = seeded();
    let second = rows(&mut ctl)[1].clone();
    ctl.main_edit_list_by_id(second.id);
    let editor = ctl.main_screen().editor.expect("the list editor");
    assert_eq!(editor.kind, EditorKind::List);
    assert_eq!(
        editor.name,
        ctl.store().list(second.id).unwrap().name.as_str()
    );
}

#[test]
fn deleting_a_list_updates_the_rows_and_undo_brings_it_back() {
    let mut ctl = seeded();
    let before = rows(&mut ctl);
    let gone = before[0].id;
    ctl.main_delete_list(gone, ListContents::Keep);
    let after = rows(&mut ctl);
    assert_eq!(after.len(), before.len() - 1);
    assert!(after.iter().all(|r| r.id != gone));
    assert_eq!(
        after[0].items,
        before[1].items + before[0].items,
        "kept items join the next list"
    );
    ctl.undo();
    assert_eq!(rows(&mut ctl), before);
}
