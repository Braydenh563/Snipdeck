//! Every way of adding an item is one Undo step, and Undo of a delete puts the items back into
//! the paste stack (blind round 7, R6 and R9).

use super::undo_lock::{live, message, text_of};
use super::*;
use crate::controller::colour_ctl::SaveTarget;
use crate::controller::main_ctl::boards::ListContents;
use crate::item_editor::Origin;
use crate::main_window::Section;
use snipdeck_colour::Rgba8;
use snipdeck_core::{ListId, Sort};
use snipdeck_store::Trashable;

const SECRET: &str = "hunter2 of the vault";

fn quick(w: &mut World, text: &str, origin: Origin) -> ItemId {
    let before = w.ctl.store().all_items().expect("items");
    assert!(w.ctl.quick_add_taken(text, "", None, false, origin));
    new_item(w, &before)
}

/// The one item that is not in `before`.
fn new_item(w: &World, before: &[Item]) -> ItemId {
    let now = w.ctl.store().all_items().expect("items");
    let new: Vec<_> = now
        .iter()
        .filter(|i| before.iter().all(|b| b.id != i.id))
        .collect();
    assert_eq!(new.len(), 1, "one new item");
    new[0].id
}

/// A new board with no list, open in the Main window: a save there makes its first list.
fn on_an_empty_board(w: &mut World) -> snipdeck_core::BoardId {
    let board = snipdeck_core::Board::new(Name::new("Fresh").expect("name"), w.clock.now());
    w.ctl
        .store
        .insert_board(&board, snipdeck_core::Placement::Last)
        .expect("board");
    w.ctl.library_changed();
    w.ctl.main_screen();
    w.ctl.open_board(board.id);
    assert_eq!(w.ctl.main.board(), Some(board.id), "the setup");
    board.id
}

fn new_list(w: &mut World, name: &str) -> ListId {
    w.ctl.main_new_list();
    w.ctl.main_editor_save(name, None, None, Sort::MANUAL);
    let store = w.ctl.store();
    store
        .boards()
        .expect("boards")
        .iter()
        .flat_map(|b| store.lists(b.id).expect("lists"))
        .find(|l| l.name.as_str() == name)
        .expect("the new list")
        .id
}

// ---- R6: an add is one step ----------------------------------------------------------------

/// The tester's row (a): Delete AAA, add CCC in the Panel, Ctrl+Z.
#[test]
fn ctrl_z_after_an_add_in_the_panel_takes_the_add_back_not_the_older_delete() {
    let mut w = world();
    let aaa = w.ids[0];
    w.ctl.trash_items(&[aaa]);
    let ccc = quick(&mut w, "CCC", Origin::Panel);

    w.ctl.panel_undo_key();
    assert!(!live(&w, ccc), "the add is taken back");
    assert!(!live(&w, aaa), "the older delete is left alone");

    w.ctl.redo();
    assert_eq!(text_of(&w, ccc), "CCC", "Redo brings the card back");

    w.ctl.panel_undo_key();
    w.ctl.panel_undo_key();
    assert!(live(&w, aaa), "the delete is the step before it");
}

/// The tester's row (b): new list "Work", four cards in the quick add box, Ctrl+Z.
#[test]
fn ctrl_z_after_four_quick_adds_in_a_new_list_takes_back_the_last_card_only() {
    let mut w = world();
    let work = new_list(&mut w, "Work");
    w.ctl.main_open(Section::List(work));
    for text in ["one card", "two card", "three card", "four card"] {
        quick(&mut w, text, Origin::Main);
    }
    let left = |w: &World| {
        let store = w.ctl.store();
        store.list(work).ok().map(|_| {
            let items = store.items(work).expect("items");
            items.iter().map(|i| text_of(w, i.id)).collect::<Vec<_>>()
        })
    };
    w.ctl.main_undo_key();
    let three = ["one card", "two card", "three card"].map(str::to_owned);
    assert_eq!(left(&w), Some(three.to_vec()), "the list and three stay");

    for _ in 0..3 {
        w.ctl.main_undo_key();
    }
    assert_eq!(left(&w), Some(Vec::new()));
    w.ctl.main_undo_key();
    assert_eq!(left(&w), None, "the list is the oldest step");

    for _ in 0..5 {
        w.ctl.redo();
    }
    let four = ["one card", "two card", "three card", "four card"].map(str::to_owned);
    assert_eq!(left(&w), Some(four.to_vec()), "Redo brings back all of it");
}

#[test]
fn every_way_of_adding_is_one_step_that_leaves_the_older_one_alone() {
    type Add = fn(&mut World);
    let ways: [(&str, Add); 7] = [
        ("quick add in the Panel", |w| {
            quick(w, "added", Origin::Panel);
        }),
        ("quick add in Main", |w| {
            w.ctl.main_open(Section::List(w.links_list));
            quick(w, "added", Origin::Main);
        }),
        ("Save from clipboard", |w| {
            w.ctl.services.clipboard.copy_arrives = Some((0, "added".to_owned()));
            w.ctl.quick_capture_main();
        }),
        ("the capture shortcut", |w| {
            w.ctl.services.clipboard.copy_arrives = Some((0, "added".to_owned()));
            w.ctl.quick_capture();
        }),
        ("a drop on the Panel", |w| w.ctl.panel_drop_text("added")),
        ("Save to… in Recent", |w| {
            w.ctl.on_clipboard_change(&super::recent::copied("added"));
            let id = w.ctl.recent_entries()[0].id;
            w.ctl.recent_promote(id, w.links_list);
        }),
        ("Save to… in Recent, sensitive", |w| {
            w.ctl.on_clipboard_change(&super::recent::copied("added"));
            let id = w.ctl.recent_entries()[0].id;
            w.ctl.recent_promote_sensitive(id, w.links_list);
        }),
    ];
    for (way, add) in ways {
        for by_toast in [false, true] {
            let mut w = super::recent::recent_world();
            let old = w.ids[0];
            w.ctl.trash_items(&[old]);
            let before = w.ctl.store().all_items().expect("items");
            add(&mut w);
            let made = new_item(&w, &before);
            assert_eq!(text_of(&w, made), "added", "{way}");
            let toast = w.ctl.view().toast.expect("a toast");
            assert!(toast.undo, "{way}: the toast offers Undo");
            assert!(toast.edit, "{way}: and Edit");

            if by_toast {
                w.ctl.toast_action();
            } else {
                w.ctl.undo();
            }
            assert!(!live(&w, made), "{way}: taken back");
            assert!(!live(&w, old), "{way}: the older delete is left alone");
            let kept = w.ctl.store().is_stored(Trashable::Item(made));
            assert!(
                w.ctl.history_view().redo.is_some() || kept.expect("stored"),
                "{way}: Redo or the Trash still has the text"
            );
        }
    }
}

/// A file copy with several files makes several items, all one step.
#[test]
fn undo_of_files_saved_from_recent_takes_every_one_of_them_back() {
    let dir = tempfile::tempdir().expect("dir");
    let files = ["one.bin", "two.bin", "three.bin"].map(|name| {
        let path = dir.path().join(name);
        std::fs::write(&path, [0, 1, 2]).expect("write");
        path.to_string_lossy().into_owned()
    });
    let mut w = super::recent::recent_world();
    let before = w.ctl.store().all_items().expect("items").len();
    w.ctl
        .on_clipboard_change(&crate::recent::ClipboardObservation {
            files: files.to_vec(),
            ..super::recent::copied("")
        });
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.recent_promote(id, w.links_list);
    let count = |w: &World| w.ctl.store().all_items().expect("items").len();
    assert_eq!(count(&w), before + 3);
    w.ctl.toast_action();
    assert_eq!(count(&w), before, "all three");
    w.ctl.redo();
    assert_eq!(count(&w), before + 3);
}

/// A save that fails takes the list it made for itself away again.
#[test]
fn a_save_from_clipboard_that_fails_leaves_no_new_list() {
    let mut w = world();
    let board = on_an_empty_board(&mut w);
    let huge = "a".repeat(crate::capture::MAX_TEXT_BYTES + 1);
    w.ctl.services.clipboard.copy_arrives = Some((0, huge));
    w.ctl.quick_capture_main();
    assert_eq!(message(&w), ToastMessage::TooLargeToSave);
    assert_eq!(w.ctl.store().lists(board).expect("lists"), []);
}

#[test]
fn undo_of_a_sensitive_quick_add_moves_it_to_the_trash_with_its_text() {
    let mut w = super::undo_lock::with_keys(world());
    let before = w.ctl.store().all_items().expect("items");
    assert!(w.ctl.quick_add_taken(SECRET, "", None, true, Origin::Panel));
    let id = new_item(&w, &before);
    w.ctl.toast_action();
    assert!(!live(&w, id));
    assert_eq!(message(&w), ToastMessage::ItemsTrashed { count: 1 });
    w.ctl.store.restore(Trashable::Item(id)).expect("restore");
    assert_eq!(text_of(&w, id), SECRET);
}

/// The first colour saved makes its list: one step for both, and what was put into that list
/// afterwards is not taken with it, the second time round either.
#[test]
fn undo_of_a_save_that_made_a_list_leaves_what_was_added_to_the_list_since() {
    let mut w = world();
    let blue = Rgba8::rgb(0, 0, 255);
    assert!(w.ctl.save_colour(blue, SaveTarget::Home));
    let list: ListId = {
        let id = w.ctl.settings().colour_save_list.clone().expect("a list");
        id.parse().expect("an id")
    };
    let swatch = w.ctl.store().items(list).expect("items")[0].id;
    w.ctl.undo();
    assert!(w.ctl.store().list(list).is_err(), "list and colour go");
    assert_eq!(w.ctl.settings().colour_save_list, None);
    w.ctl.redo();
    assert!(live(&w, swatch), "and come back");

    // Put there with no step of its own, as an import or another window would.
    let mine = w.ids[0];
    w.ctl
        .store
        .move_item(mine, list, snipdeck_core::Placement::Last)
        .expect("move");
    w.ctl.undo();
    assert!(!live(&w, swatch));
    assert!(live(&w, mine), "what the person put there stays");
    assert!(w.ctl.store().list(list).is_ok(), "in its list");
}

// ---- R9: the paste stack -------------------------------------------------------------------

fn stack(w: &mut World) -> Vec<ItemId> {
    w.ctl.view().stack.map_or(Vec::new(), |s| s.items)
}

/// The tester's row: mark BBB and CCC, Add to paste stack, Delete, Ctrl+Z.
#[test]
fn undo_of_a_delete_puts_the_cards_back_into_the_paste_stack() {
    let mut w = world();
    let (bbb, ccc) = (w.ids[1], w.ids[2]);
    w.ctl.add_to_stack(&[bbb, ccc]);
    w.ctl.trash_items(&[bbb, ccc]);
    assert_eq!(stack(&mut w), []);
    w.ctl.undo();
    assert_eq!(stack(&mut w), [bbb, ccc]);
    // Redo takes them out again, and a second Undo puts them back again.
    w.ctl.redo();
    assert_eq!(stack(&mut w), []);
    w.ctl.undo();
    assert_eq!(stack(&mut w), [bbb, ccc]);
    w.ctl.paste_next();
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["second", "third"]);
}

#[test]
fn a_card_comes_back_to_its_old_place_in_the_stack() {
    for n in 0..3 {
        let mut w = world();
        let all = w.ids[..3].to_vec();
        w.ctl.add_to_stack(&all);
        w.ctl.trash_items(&[all[n]]);
        assert_eq!(stack(&mut w).len(), 2);
        w.ctl.undo();
        assert_eq!(stack(&mut w), all, "card {n}");
    }
}

/// The run keeps its place: a card that was pasted is not pasted again, and one that was not
/// comes next even when the run has gone past its place since.
#[test]
fn a_running_stack_goes_on_where_it_was_after_undo_of_a_delete() {
    // Pasted: first. Deleted: first and second.
    let mut w = world();
    let all = w.ids[..3].to_vec();
    w.ctl.add_to_stack(&all);
    w.ctl.paste_next();
    w.ctl.drain_paste();
    w.ctl.trash_items(&all[..2]);
    w.ctl.undo();
    let view = w.ctl.view().stack.expect("stack");
    assert_eq!((view.items, view.position), (all, 1));
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first", "second"]);

    // Pasted: first; deleted: second; pasted: third; then the delete is undone.
    let mut w = world();
    let all = w.ids[..3].to_vec();
    w.ctl.add_to_stack(&all);
    w.ctl.paste_next();
    w.ctl.drain_paste();
    w.ctl.trash_items(&all[1..2]);
    w.ctl.paste_next();
    w.ctl.drain_paste();
    w.ctl.undo();
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(
        pasted(&w),
        ["first", "third", "second"],
        "no card is skipped"
    );
}

/// Restart begins the run again, so a card that comes back into it is pasted like the others.
#[test]
fn a_card_that_comes_back_after_a_restart_is_not_skipped() {
    let mut w = world();
    let all = w.ids[..3].to_vec();
    w.ctl.add_to_stack(&all);
    w.ctl.paste_next();
    w.ctl.paste_next();
    w.ctl.drain_paste();
    w.ctl.trash_items(&all[..1]);
    w.ctl.paste_restart();
    w.ctl.undo();
    let view = w.ctl.view().stack.expect("stack");
    assert_eq!((view.items, view.position), (all, 0));
}

/// A template's form is open for the next card while an earlier one comes back: the form's card
/// is pasted once, and the one that came back is not skipped.
#[test]
fn an_undo_while_a_form_is_open_pastes_every_card_once() {
    let mut w = world();
    let (first, form, last) = (w.ids[0], w.ids[3], w.ids[2]);
    w.ctl.add_to_stack(&[first, form, last]);
    w.ctl.trash_items(&[first]);
    assert_eq!(w.ctl.paste_next(), Some(UseResult::NeedsAnswers));
    w.ctl.undo();
    w.ctl.submit_fill(&["Ada".to_owned()]);
    w.ctl.drain_paste();
    w.ctl.paste_next();
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["Hi Ada", "first", "third"]);
}

/// A new stack is a new one: the last one's deleted cards do not come into it.
#[test]
fn undo_puts_nothing_into_a_stack_begun_after_the_old_one_was_deleted() {
    let mut w = world();
    let all = w.ids[..3].to_vec();
    w.ctl.add_to_stack(&all[..2]);
    w.ctl.trash_items(&all[..2]);
    w.ctl.add_to_stack(&all[2..]);
    w.ctl.undo();
    assert_eq!(stack(&mut w), all[2..]);
}

#[test]
fn a_whole_running_stack_that_was_deleted_comes_back_with_its_place() {
    let mut w = world();
    let all = w.ids[..3].to_vec();
    w.ctl.add_to_stack(&all);
    w.ctl.paste_next();
    w.ctl.drain_paste();
    w.ctl.trash_items(&all);
    assert_eq!(w.ctl.view().stack, None);
    w.ctl.undo();
    let view = w.ctl.view().stack.expect("stack");
    assert_eq!((view.items, view.position), (all, 1));
}

#[test]
fn undo_of_a_deleted_list_puts_its_cards_back_into_the_stack() {
    let mut w = world();
    let (one, two) = (w.ids[0], w.ids[1]);
    let work = new_list(&mut w, "Work");
    for id in [one, two] {
        w.ctl
            .store
            .move_item(id, work, snipdeck_core::Placement::Last)
            .expect("move");
    }
    w.ctl.add_to_stack(&[two, one]);
    w.ctl.main_delete_list(work, ListContents::Delete);
    assert_eq!(stack(&mut w), []);
    w.ctl.undo();
    assert_eq!(stack(&mut w), [two, one]);
}

/// A stack the person ended stays ended, and a card brought back by hand from the Trash is not
/// put into it by the Undo of something else.
#[test]
fn undo_does_not_put_back_what_the_person_took_out_of_the_stack() {
    let mut w = world();
    let all = w.ids[..3].to_vec();
    w.ctl.add_to_stack(&all);
    w.ctl.trash_items(&all[..1]);
    w.ctl.clear_stack();
    w.ctl.undo();
    assert!(live(&w, all[0]));
    assert!(stack(&mut w).is_empty(), "cleared stays cleared");

    let mut w = world();
    let all = w.ids[..3].to_vec();
    w.ctl.add_to_stack(&all);
    w.ctl.trash_items(&all[..1]);
    w.ctl
        .store
        .restore(Trashable::Item(all[0]))
        .expect("restore");
    let added = quick(&mut w, "something else", Origin::Panel);
    w.ctl.undo();
    assert!(!live(&w, added));
    assert_eq!(
        stack(&mut w),
        all[1..],
        "only the delete's own Undo does it"
    );
}

#[test]
fn undo_of_a_cleared_stack_still_remembers_a_card_deleted_before() {
    let mut w = world();
    let all = w.ids[..3].to_vec();
    w.ctl.add_to_stack(&all);
    w.ctl.trash_items(&all[1..2]);
    w.ctl.clear_stack();
    w.ctl.toast_action();
    assert_eq!(stack(&mut w), [all[0], all[2]]);
    w.ctl.undo();
    assert_eq!(stack(&mut w), all);
}

/// The one card of the list that its save made is edited as a sensitive one: that edit cannot be
/// undone, so the save has nothing left to take back, and Undo does not offer it.
#[test]
fn a_save_whose_only_card_was_edited_since_is_not_offered_as_a_step_that_does_nothing() {
    let mut w = super::undo_lock::with_keys(world());
    let board = on_an_empty_board(&mut w);
    let before = w.ctl.store().all_items().expect("items");
    w.ctl.services.clipboard.copy_arrives = Some((0, "a note".to_owned()));
    w.ctl.quick_capture_main();
    let id = new_item(&w, &before);
    assert_eq!(w.ctl.store().lists(board).expect("lists").len(), 1);
    super::use_paste::make_sensitive(&mut w, id);
    super::undo_lock::edit_text(&mut w, id, "another note");

    assert_eq!(w.ctl.history_view().undo, None);
    w.ctl.undo();
    assert_eq!(message(&w), ToastMessage::UndoStopped);
    assert!(live(&w, id));
    assert_eq!(w.ctl.history_view().undo, None);
}

/// A form closed with Esc pastes nothing: its card is no longer on its way, so a card that comes
/// back goes before it, where it was.
#[test]
fn a_card_comes_back_before_a_form_that_was_cancelled() {
    let mut w = world();
    let (first, form) = (w.ids[0], w.ids[3]);
    w.ctl.add_to_stack(&[first, form]);
    w.ctl.trash_items(&[first]);
    assert_eq!(w.ctl.paste_next(), Some(UseResult::NeedsAnswers));
    w.ctl.cancel_fill();
    w.ctl.undo();
    assert_eq!(stack(&mut w), [first, form]);
}

/// Unmarking the last card ends the stack, as Clear does.
#[test]
fn undo_puts_nothing_into_a_stack_whose_last_card_was_unmarked() {
    let mut w = world();
    let (one, two) = (w.ids[0], w.ids[1]);
    w.ctl.add_to_stack(&[one, two]);
    w.ctl.trash_items(&[one]);
    w.ctl.toggle_stack_mark(two);
    w.ctl.undo();
    assert!(live(&w, one));
    assert_eq!(stack(&mut w), []);
}
