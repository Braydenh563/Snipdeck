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
use snipdeck_core::{ListId, Timestamp};
use snipdeck_platform::testing::{FakeClipboard, FakeKeyboard, FakeTiming};
use snipdeck_store::{ItemRepo, ListRepo, Store, TrashRepo};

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

fn items_of(ctl: &Ctl, list: ListId) -> usize {
    ctl.store().items(list).unwrap().len()
}

#[test]
fn deleting_a_list_can_move_its_items_to_a_list_of_the_same_or_another_board_in_one_step() {
    let mut ctl = seeded();
    open_all_boards(&mut ctl);
    let before = rows(&mut ctl);
    let (gone, same, other) = (before[0].clone(), before[1].clone(), before[3].clone());
    assert_ne!(gone.board, other.board);
    assert!(gone.items > 0);
    for target in [&same, &other] {
        let had = items_of(&ctl, target.id);
        ctl.main_delete_list(gone.id, ListContents::MoveTo(target.id));
        assert_eq!(items_of(&ctl, target.id), had + gone.items);
        assert!(ctl.store().list(gone.id).is_err());
        ctl.undo();
        assert_eq!(
            items_of(&ctl, target.id),
            had,
            "one Undo puts the items back"
        );
        assert_eq!(items_of(&ctl, gone.id), gone.items);
        assert_eq!(rows(&mut ctl), before);
    }
}

#[test]
fn deleting_a_list_with_its_items_is_one_undo_step() {
    let mut ctl = seeded();
    let before = rows(&mut ctl);
    let gone = before[0].clone();
    ctl.main_delete_list(gone.id, ListContents::Delete);
    assert_eq!(rows(&mut ctl).len(), before.len() - 1);
    assert_ne!(ctl.store().trashed().unwrap().len(), 0);
    ctl.undo();
    assert_eq!(rows(&mut ctl), before);
}

#[test]
fn a_boards_only_list_deleted_leaves_a_list_and_one_undo_restores_everything() {
    // Personal has one list in the demo library.
    for which in 0..3 {
        let mut ctl = seeded();
        open_all_boards(&mut ctl);
        let before = rows(&mut ctl);
        let only = before.last().unwrap().clone();
        assert_eq!(before.iter().filter(|r| r.board == only.board).count(), 1);
        let target = before[0].clone();
        let contents = match which {
            0 => ListContents::Keep,
            1 => ListContents::Delete,
            _ => ListContents::MoveTo(target.id),
        };
        ctl.main_delete_list(only.id, contents);
        let after = rows(&mut ctl);
        let on_board: Vec<_> = after.iter().filter(|r| r.board == only.board).collect();
        assert_eq!(on_board.len(), 1, "the board always keeps a list");
        assert_ne!(on_board[0].id, only.id);
        match contents {
            ListContents::Keep => assert_eq!(on_board[0].items, only.items),
            ListContents::MoveTo(_) => {
                assert_eq!(on_board[0].items, 0);
                let moved = after.iter().find(|r| r.id == target.id).unwrap();
                assert_eq!(moved.items, target.items + only.items);
            }
            ListContents::Delete => assert_eq!(on_board[0].items, 0),
        }
        ctl.undo();
        assert_eq!(rows(&mut ctl), before, "{contents:?}: one Undo");
    }
}

#[test]
fn the_rows_follow_a_board_switch_while_the_window_is_open() {
    let mut ctl = seeded();
    let work = rows(&mut ctl);
    ctl.main_board_menu_activate(1);
    let personal = ctl.main_screen().list_rows.expect("still open");
    assert_ne!(personal.len(), work.len());
    assert!(personal.iter().all(|r| work.iter().all(|w| w.id != r.id)));
    assert!(!personal[0].can_up && !personal[personal.len() - 1].can_down);
}

#[test]
fn opening_the_window_closes_the_board_menu() {
    let mut ctl = seeded();
    ctl.main_board_menu_open();
    assert!(ctl.main_screen().board_menu.is_some());
    ctl.main_manage_lists_open();
    assert!(ctl.main_screen().board_menu.is_none());
}

// ---- Blind-2 M12: one name per list on a board, and the delete says where the items go ----------

#[test]
fn a_list_name_another_list_of_the_board_has_is_refused_and_its_own_name_is_fine() {
    use snipdeck_app::main_window::NameError;
    use snipdeck_core::Sort;
    let mut ctl = seeded();
    let r = rows(&mut ctl);
    let (first, second) = (r[0].clone(), r[1].clone());
    let before = ctl.store().list(second.id).unwrap().name;
    // A new list called like the first one (any letter case) stays in the editor with the reason.
    ctl.main_new_list();
    ctl.main_editor_save(&first.name.to_uppercase(), None, None, Sort::MANUAL);
    assert_eq!(
        ctl.main_screen().editor.expect("still open").name_error,
        Some(NameError::ListTaken)
    );
    // Renaming the second list to the first's name is refused; keeping its own name is not.
    ctl.main_edit_list_by_id(second.id);
    ctl.main_editor_save(&first.name, None, None, Sort::MANUAL);
    assert_eq!(
        ctl.main_screen().editor.expect("still open").name_error,
        Some(NameError::ListTaken)
    );
    ctl.main_editor_save(before.as_str(), None, None, Sort::MANUAL);
    assert!(ctl.main_screen().editor.is_none());
}

#[test]
fn the_sidebar_names_the_list_that_keeps_a_deleted_lists_items() {
    let mut ctl = seeded();
    let side = ctl.main_screen().lists;
    assert!(side.len() >= 2);
    assert_eq!(side[0].kept_by.as_deref(), Some(side[1].name.as_str()));
    assert_eq!(side[1].kept_by.as_deref(), Some(side[0].name.as_str()));
}
