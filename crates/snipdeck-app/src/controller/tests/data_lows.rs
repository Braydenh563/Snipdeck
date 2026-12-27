//! Small ways the Trash, Undo and drafts lost or kept something they should not have: a list
//! restored twice, a list deleted in the Panel, a drag of many rows, the drafts of items that are
//! gone for good, and a shortcut a new item took from one in the Trash.

use super::undo_lock::{live, paste, pasting};
use super::*;
use crate::controller::ListMenuEntry;
use crate::controller::MainAction;
use crate::controller::main_ctl::boards::ListContents;
use crate::drafts::{DraftKey, Drafts};
use crate::item_editor::Origin;
use crate::main_window::{Key, Section, SelectMode};
use snipdeck_core::{ItemId, ListId};
use snipdeck_store::{ItemRepo as _, TrashRepo as _, Trashable, TriggerRepo as _};

fn drafting() -> (World, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("dir");
    let mut w = world();
    w.ctl.set_drafts(Drafts::in_data_dir(dir.path()));
    (w, dir)
}

fn items_in(w: &World, list: ListId) -> Vec<ItemId> {
    let items = w.ctl.store.items(list).expect("items");
    items.iter().map(|i| i.id).collect()
}

fn restore(w: &mut World, target: Key) {
    w.ctl.main_open(Section::Trash);
    let screen = w.ctl.main_screen();
    let at = screen.rows.iter().position(|r| r.key == target);
    w.ctl
        .main_action(MainAction::Restore, at.expect("in the Trash"));
}

fn delete_in_panel(w: &mut World, list: ListId) {
    w.ctl.menu = crate::controller::PanelMenu::List(list);
    let row = crate::controller::LIST_MENU
        .iter()
        .position(|e| *e == ListMenuEntry::Delete)
        .expect("the row");
    w.ctl.choose_list_menu(row);
}

/// Gives `id` the shortcut `code` in the item editor.
fn give_code(w: &mut World, id: ItemId, code: &str) {
    w.ctl.open_item_editor(id);
    w.ctl.item_editor_set_trigger(code);
    let input = w.ctl.item_editor_view().expect("editor").fields;
    w.ctl.item_editor_save(&input);
    assert!(w.ctl.item_editor_view().is_none(), "saved");
}

fn code_of(w: &World, id: ItemId) -> Option<String> {
    let code = w.ctl.store.trigger_of(id).expect("live");
    code.map(|t| t.as_str().to_owned())
}

/// Leaves a half-typed edit of `id` as a draft on the disk.
fn park_draft(w: &mut World, id: ItemId) {
    w.ctl.open_item_editor(id);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.content = "half typed".to_owned();
    w.ctl.item_editor_park(&input);
    assert!(w.ctl.has_draft(DraftKey::Item(id)), "a draft was written");
}

// ---- A list deleted without its items -----------------------------------------------------------

#[test]
fn a_list_restored_again_after_an_undo_brings_its_items_back_again() {
    let mut w = world();
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let own = items_in(&w, list);
    w.ctl
        .main_delete_list(list, ListContents::MoveTo(w.links_list));
    restore(&mut w, Key::List(list));
    assert_eq!(items_in(&w, list), own);
    w.ctl.undo();
    assert!(w.ctl.store.list(list).is_err(), "in the Trash again");
    restore(&mut w, Key::List(list));
    assert_eq!(items_in(&w, list), own, "the second time too");
}

#[test]
fn a_list_deleted_with_its_items_in_the_panel_takes_none_back_that_moved_on() {
    let mut w = world();
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let other = w.links_list;
    w.ctl.main_delete_list(list, ListContents::MoveTo(other));
    restore(&mut w, Key::List(list));
    let moved = w.ids[0];
    w.ctl
        .store
        .move_item(moved, other, snipdeck_core::Placement::Last)
        .expect("moved");
    delete_in_panel(&mut w, list);
    restore(&mut w, Key::List(list));
    assert_eq!(
        w.ctl.store.item(moved).expect("item").list_id,
        other,
        "it was moved by hand after the first delete"
    );
}

#[test]
fn deleting_a_boards_only_list_in_the_panel_leaves_the_board_with_one() {
    let mut w = world();
    let board = w.ctl.store.boards().expect("boards")[0].id;
    let lists = w.ctl.store.lists(board).expect("lists");
    let lists: Vec<ListId> = lists.iter().map(|l| l.id).collect();
    for list in &lists {
        delete_in_panel(&mut w, *list);
    }
    let left = w.ctl.store.lists(board).expect("lists");
    assert_eq!(left.len(), 1, "a new one took the last one's place");
    assert!(!lists.contains(&left[0].id));
    w.ctl.undo();
    let left = w.ctl.store.lists(board).expect("lists");
    assert_eq!(left.len(), 1, "one step puts the old one back");
    assert_eq!(Some(&left[0].id), lists.last());
}

// ---- A drag of many rows ------------------------------------------------------------------------

/// A drag of so many rows into one gap renumbers the list part-way through the step.
#[test]
fn a_drag_of_twenty_rows_is_taken_back_and_repeated_exactly() {
    let mut w = world();
    let list = w.links_list;
    for n in 0..40 {
        let _ = add(
            &mut w.ctl.store,
            list,
            ItemKind::Text,
            &format!("Row {n}"),
            &format!("text {n}"),
        );
    }
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    let before = items_in(&w, list);
    let first = before.len() - 20;
    w.ctl.main_select(first, SelectMode::Replace);
    w.ctl.main_select(before.len() - 1, SelectMode::Extend);
    w.ctl.main_drop_row(first, 1);
    let moved = items_in(&w, list);
    let mut want = before.clone();
    want.rotate_right(20);
    want[..21].rotate_right(1);
    assert_eq!(moved, want, "the twenty rows land after the first one");
    for _ in 0..2 {
        w.ctl.undo();
        assert_eq!(items_in(&w, list), before);
        w.ctl.redo();
        assert_eq!(items_in(&w, list), moved);
    }
}

// ---- Drafts of items that are gone --------------------------------------------------------------

#[test]
fn emptying_the_trash_removes_the_drafts_of_its_items_only() {
    let (mut w, _dir) = drafting();
    let (gone, kept) = (w.ids[0], w.ids[1]);
    park_draft(&mut w, gone);
    park_draft(&mut w, kept);
    w.ctl.trash_items(&[gone]);
    assert!(w.ctl.has_draft(DraftKey::Item(gone)), "it can come back");
    w.ctl.main_empty_trash();
    assert!(!w.ctl.has_draft(DraftKey::Item(gone)));
    assert!(w.ctl.has_draft(DraftKey::Item(kept)));
}

#[test]
fn deleting_a_list_for_good_removes_the_drafts_of_the_items_in_it() {
    let (mut w, _dir) = drafting();
    let id = w.ids[0];
    park_draft(&mut w, id);
    let list = w.ctl.store.item(id).expect("item").list_id;
    w.ctl.main_delete_list(list, ListContents::Delete);
    w.ctl.purge_entries(&[Trashable::List(list)]);
    assert!(!w.ctl.has_draft(DraftKey::Item(id)));
}

#[test]
fn an_item_that_expires_in_the_trash_takes_its_draft_with_it() {
    let (mut w, _dir) = drafting();
    let id = w.ids[0];
    park_draft(&mut w, id);
    w.ctl.trash_items(&[id]);
    let later = w.clock.now().as_second() + 400 * 86_400;
    w.clock
        .set(snipdeck_core::Timestamp::from_second(later).expect("a time"));
    assert_eq!(w.ctl.purge_expired_trash().expect("purged"), 1);
    assert!(!w.ctl.has_draft(DraftKey::Item(id)));
}

/// The toast's Undo of an add the history has forgotten moves the item to the Trash: its draft stays
/// with it, and goes when the item is deleted for good.
#[test]
fn the_draft_of_an_undone_add_goes_with_its_item_for_good() {
    let dir = tempfile::tempdir().expect("dir");
    let mut w = pasting("pasted by mistake");
    w.ctl.set_drafts(Drafts::in_data_dir(dir.path()));
    let id = paste(&mut w);
    w.ctl.clear_history();
    park_draft(&mut w, id);
    w.ctl.main_undo();
    assert!(!live(&w, id), "undone");
    assert!(w.ctl.store.is_stored(Trashable::Item(id)).expect("read"));
    assert!(w.ctl.has_draft(DraftKey::Item(id)), "in the Trash with it");
    w.ctl.main_empty_trash();
    assert!(!w.ctl.store.is_stored(Trashable::Item(id)).expect("read"));
    assert!(!w.ctl.has_draft(DraftKey::Item(id)));
}

/// A draft no item answers for (its item went while the editor wrote it, or an older version left
/// it) goes with the daily purge once that has been so for as long as the Trash keeps things. An
/// old draft whose item has only just gone missing stays: the library may have been lost and be
/// about to come back from a backup.
#[test]
fn a_draft_goes_when_its_item_has_been_missing_as_long_as_the_trash_keeps_things() {
    let (mut w, dir) = drafting();
    let (stray, back, kept) = (ItemId::generate(), ItemId::generate(), w.ids[1]);
    park_draft(&mut w, kept);
    let folder = dir.path().join(crate::drafts::FOLDER);
    let file = |id: ItemId| folder.join(format!("{id}.json"));
    std::fs::copy(file(kept), file(stray)).expect("copied");
    std::fs::copy(file(kept), file(back)).expect("copied");
    let foreign = folder.join("notes.json");
    std::fs::write(&foreign, "mine").expect("written");
    let days = i64::from(w.ctl.settings().trash_days);
    let start = w.clock.now().as_second();
    let purge_on_day = |w: &mut World, day: i64| {
        let at = snipdeck_core::Timestamp::from_second(start + day * 86_400);
        w.clock.set(at.expect("a time"));
        w.ctl.purge_expired_trash().expect("purged");
    };
    // The library is found without the items long after their drafts were written.
    purge_on_day(&mut w, 10 * days);
    assert!(file(stray).exists() && file(back).exists(), "first seen");
    // One of them comes back with a backup.
    let mut item = w.ctl.store.item(kept).expect("item");
    item.id = back;
    let formats = w.ctl.store.formats(kept).expect("formats");
    w.ctl
        .store
        .insert_item(&item, &formats, snipdeck_core::Placement::Last)
        .expect("restored");
    purge_on_day(&mut w, 11 * days - 1);
    assert!(file(stray).exists(), "not long enough");
    purge_on_day(&mut w, 11 * days + 1);
    assert!(!file(stray).exists());
    assert!(w.ctl.has_draft(DraftKey::Item(back)), "its item came back");
    assert!(w.ctl.has_draft(DraftKey::Item(kept)));
    assert!(foreign.exists(), "not a draft of ours");
    let left = std::fs::read_dir(&folder).expect("folder").count();
    assert_eq!(left, 3, "no note is left behind");
}

// ---- A shortcut taken from an item in the Trash -------------------------------------------------

#[test]
fn undo_gives_a_trashed_item_the_shortcut_a_new_item_took() {
    let mut w = world();
    let old = w.ids[0];
    give_code(&mut w, old, ";sig");
    w.ctl.trash_items(&[old]);
    w.ctl.open_new_item(Origin::Main);
    w.ctl.item_editor_set_trigger(";sig");
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.content = "the new signature".to_owned();
    w.ctl.item_editor_save(&input);
    let holder = |w: &World| {
        let code = snipdeck_core::Trigger::new(";sig").expect("code");
        w.ctl.store.trigger_holder(&code).expect("read")
    };
    let new = holder(&w).expect("the new item has it");
    assert_ne!(new, old);

    for _ in 0..2 {
        w.ctl.undo();
        assert!(!live(&w, new));
        w.ctl.undo();
        assert_eq!(code_of(&w, old).as_deref(), Some(";sig"));
        w.ctl.redo();
        w.ctl.redo();
        assert_eq!(holder(&w), Some(new), "Redo takes it again");
    }
}

#[test]
fn undo_gives_a_trashed_item_the_shortcut_an_edit_took() {
    let mut w = world();
    let (old, other) = (w.ids[0], w.ids[1]);
    give_code(&mut w, old, ";sig");
    w.ctl.trash_items(&[old]);
    give_code(&mut w, other, ";sig");
    for _ in 0..2 {
        w.ctl.undo();
        assert_eq!(code_of(&w, other), None);
        w.ctl.undo();
        assert_eq!(code_of(&w, old).as_deref(), Some(";sig"));
        w.ctl.redo();
        w.ctl.redo();
        assert_eq!(code_of(&w, other).as_deref(), Some(";sig"));
    }
}
