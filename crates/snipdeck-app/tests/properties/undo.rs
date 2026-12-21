//! Property test for the app-wide undo and redo over the demo library: after a random run of
//! edits, undoing some steps then redoing the same number restores the state, undoing every step
//! restores the starting library, and redoing every step restores the end state.
//!
//! 24 cases of up to 8 edits (a controller over the demo store is built per case, so the count
//! stays modest). The clock is frozen and the platform is the fakes.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

use proptest::prelude::*;
use snipdeck_app::{
    controller::{Controller, MainAction, Services},
    demo,
    host::{FakeTargets, FixedClock},
    main_window::Section,
    settings::Settings,
};
use snipdeck_core::Timestamp;
use snipdeck_platform::testing::{FakeClipboard, FakeKeyboard, FakeTiming};
use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store, TrashRepo};

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;

fn now() -> Timestamp {
    "2026-10-17T10:30:00Z".parse().expect("timestamp")
}

fn rig() -> Ctl {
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

#[derive(Debug, Clone, Copy)]
enum Edit {
    Pin(usize),
    Delete(usize),
    Duplicate(usize),
    /// Row, then the list (by index) it is moved to.
    Move(usize, usize),
    /// Open list `0` (by index) and drag its row `1` onto row `2`.
    Reorder(usize, usize, usize),
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        (0usize..40).prop_map(Edit::Pin),
        (0usize..40).prop_map(Edit::Delete),
        (0usize..40).prop_map(Edit::Duplicate),
        (0usize..40, 0usize..8).prop_map(|(r, l)| Edit::Move(r, l)),
        (0usize..8, 0usize..12, 0usize..12).prop_map(|(l, a, b)| Edit::Reorder(l, a, b)),
    ]
}

/// What a user can see of the library: per board and list, the items in order with the fields
/// edits change, and how many things are in the Trash. Ids are left out: a duplicate that is
/// redone may be a new record with the same content.
fn snapshot(ctl: &Ctl) -> Vec<String> {
    let store = ctl.store();
    let mut out = Vec::new();
    for board in store.boards().unwrap() {
        out.push(format!("board {}", board.name));
        for list in store.lists(board.id).unwrap() {
            out.push(format!("  list {}", list.name));
            for item in store.items(list.id).unwrap() {
                out.push(format!(
                    "    {} | pinned {} | {:?} | uses {} | tags {}",
                    item.title,
                    item.pinned,
                    item.label,
                    item.use_count,
                    item.tags.len()
                ));
            }
        }
    }
    out
}

/// How many things are in the Trash. Undoing the copy of a sensitive item puts the copy in the
/// Trash instead of erasing it (it has no Redo, a secret is not kept): by design. The property
/// never copies a sensitive row, so the count after Undo and Redo is the same as at the end.
fn trashed(ctl: &Ctl) -> usize {
    ctl.store().trashed().unwrap().len()
}

#[allow(
    clippy::many_single_char_names,
    reason = "the edit's own field names are short: row, list, from, onto"
)]
fn apply(ctl: &mut Ctl, e: Edit) {
    let screen = ctl.main_screen();
    let rows = screen.rows.len();
    let lists = screen.lists.len();
    match e {
        Edit::Pin(r) if rows > 0 => {
            ctl.main_action(MainAction::Pin, r % rows);
        }
        Edit::Delete(r) if rows > 0 => {
            ctl.main_action(MainAction::Delete, r % rows);
        }
        // A copy of a sensitive row is not kept whole (no copy of a secret is held): Undo puts it in
        // the Trash and forgets the step, so Redo has nothing to redo. That is by design (see
        // `a_copy_of_a_sensitive_row_goes_to_the_trash_and_has_no_redo`), not a model to compare.
        Edit::Duplicate(r) if rows > 0 && !screen.rows[r % rows].sensitive => {
            ctl.main_action(MainAction::Duplicate, r % rows);
        }
        Edit::Move(r, l) if rows > 0 && lists > 0 => {
            ctl.main_action(MainAction::Move, r % rows);
            ctl.main_move_to(l % lists);
        }
        Edit::Reorder(l, a, b) if lists > 0 => {
            ctl.main_open(Section::List(screen.lists[l % lists].id));
            let n = ctl.main_screen().rows.len();
            if n > 1 {
                ctl.main_drop_row(a % n, b % n);
            }
        }
        _ => {}
    }
}

fn undo_all(ctl: &mut Ctl) -> usize {
    let mut n = 0;
    while ctl.history_view().undo.is_some() && n < 100 {
        ctl.undo();
        n += 1;
    }
    n
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    #[test]
    fn undo_then_redo_restores_the_state(edits in proptest::collection::vec(edit(), 1..8), cut in 0usize..9) {
        let mut ctl = rig();
        let start = snapshot(&ctl);
        for e in &edits {
            apply(&mut ctl, *e);
        }
        let end = snapshot(&ctl);
        let end_trash = trashed(&ctl);

        // Undo some steps, redo as many: back where it was.
        let mut undone = 0;
        while undone < cut && ctl.history_view().undo.is_some() {
            ctl.undo();
            undone += 1;
        }
        for _ in 0..undone {
            ctl.redo();
        }
        prop_assert_eq!(snapshot(&ctl), end.clone(), "undo {} then redo {}", undone, undone);
        prop_assert_eq!(trashed(&ctl), end_trash, "trash after undo {} then redo {}", undone, undone);

        // Undo every step: the starting library. Redo every step: the end state.
        let steps = undo_all(&mut ctl);
        prop_assert_eq!(snapshot(&ctl), start, "after undoing all {} steps", steps);
        for _ in 0..steps {
            ctl.redo();
        }
        prop_assert_eq!(snapshot(&ctl), end, "after redoing all {} steps", steps);
        prop_assert_eq!(trashed(&ctl), end_trash, "trash after redoing all {} steps", steps);
    }
}

/// The property above would pass if every edit did nothing, so pin down that the plain edits do
/// change the library and that one Undo then one Redo walks it back and forth.
#[test]
fn each_plain_edit_changes_the_library_and_round_trips() {
    for e in [Edit::Pin(0), Edit::Delete(0), Edit::Duplicate(0)] {
        let mut ctl = rig();
        let start = snapshot(&ctl);
        apply(&mut ctl, e);
        let end = snapshot(&ctl);
        assert_ne!(end, start, "{e:?} changed nothing");
        ctl.undo();
        assert_eq!(snapshot(&ctl), start, "{e:?} undone");
        ctl.redo();
        assert_eq!(snapshot(&ctl), end, "{e:?} redone");
    }
}

/// Regression: a shrunk proptest failure (delete a row, then move another row to the first list).
#[test]
fn delete_then_move_undoes_to_the_start() {
    let mut ctl = rig();
    let start = snapshot(&ctl);
    for e in [Edit::Reorder(3, 0, 0), Edit::Delete(27), Edit::Move(13, 0)] {
        apply(&mut ctl, e);
    }
    let steps = undo_all(&mut ctl);
    assert_eq!(snapshot(&ctl), start, "after undoing all {steps} steps");
}

/// Regression: a shrunk proptest failure (delete a row, duplicate row 4, pin twice). Row 4 was a
/// sensitive one, whose copy has no Redo by design; the edit is now skipped for such rows.
#[test]
fn delete_duplicate_pin_pin_redoes_to_the_end() {
    let mut ctl = rig();
    for e in [
        Edit::Delete(10),
        Edit::Duplicate(4),
        Edit::Pin(0),
        Edit::Pin(0),
    ] {
        apply(&mut ctl, e);
    }
    let end = snapshot(&ctl);
    let steps = undo_all(&mut ctl);
    for _ in 0..steps {
        ctl.redo();
    }
    assert_eq!(snapshot(&ctl), end, "after redoing all {steps} steps");
}

/// By design: the copy of a sensitive row is not erased with no way back and not kept for Redo
/// either: Undo puts it in the Trash and the step is forgotten.
#[test]
fn a_copy_of_a_sensitive_row_goes_to_the_trash_and_has_no_redo() {
    let mut ctl = rig();
    let screen = ctl.main_screen();
    let row = screen
        .rows
        .iter()
        .position(|r| r.sensitive)
        .expect("a sensitive row");
    let rows_before = screen.rows.len();
    let trash_before = trashed(&ctl);
    ctl.main_action(MainAction::Duplicate, row);
    assert_eq!(ctl.main_screen().rows.len(), rows_before + 1);
    ctl.undo();
    assert_eq!(ctl.main_screen().rows.len(), rows_before);
    assert_eq!(trashed(&ctl), trash_before + 1, "the copy is in the Trash");
    assert!(ctl.history_view().redo.is_none(), "and has no Redo");
}
