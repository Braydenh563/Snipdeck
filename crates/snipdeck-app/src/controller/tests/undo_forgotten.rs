//! Undo after a step between was forgotten (a purge, the edit of a sensitive item).

use super::undo_lock::{edit_text, message, set_password, with_keys};
use super::*;
use crate::controller::MainAction;
use crate::main_window::{Section, SelectMode};
use snipdeck_core::{ItemId, ListId};
use snipdeck_store::{GroupRepo as _, TagRepo as _, Trashable};

fn titles(w: &World, list: ListId) -> Vec<String> {
    let items = w.ctl.store.items(list).expect("items");
    items.into_iter().map(|i| i.title).collect()
}

fn whole(w: &World, list: ListId) -> bool {
    let rows: Vec<ItemId> = w
        .ctl
        .store
        .items(list)
        .expect("items")
        .iter()
        .map(|i| i.id)
        .collect();
    w.ctl
        .store
        .groups_of(list)
        .expect("groups")
        .iter()
        .all(|g| rows.windows(g.run.len()).any(|part| part == g.run))
}

fn delete(w: &mut World, id: ItemId) {
    let row = w
        .ctl
        .main_screen()
        .rows
        .iter()
        .position(|r| r.key == crate::main_window::Key::Item(id))
        .expect("row");
    w.ctl.main_clear_selection();
    w.ctl.main_action(MainAction::Delete, row);
}

/// Group [Two, Three]; Two dragged below Greeting; then the group dragged below Five.
fn group_moved_after_drag(w: &mut World, sensitive: bool) -> (ListId, ItemId) {
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let five = add(&mut w.ctl.store, list, ItemKind::Text, "Five", "fifth");
    if sensitive {
        use_paste::make_sensitive(w, five);
    }
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.main_select(2, SelectMode::Toggle);
    w.ctl.main_group_marked(1);
    w.ctl.main_group_rename_ended();
    w.ctl.main_clear_selection();
    w.ctl.main_drop_row(2, 4);
    w.ctl.main_clear_selection();
    w.ctl.main_drop_row(1, 5);
    assert_eq!(
        titles(w, list),
        ["One", "Greeting", "Two", "Five", "Three"],
        "the setup"
    );
    (list, five)
}

#[test]
fn split_after_a_purge_of_the_row_the_group_was_moved_below() {
    let mut w = world();
    let (list, five) = group_moved_after_drag(&mut w, false);
    delete(&mut w, five);
    w.ctl.purge_entries(&[Trashable::Item(five)]);
    w.ctl.undo();
    assert!(whole(&w, list), "split {:?}", titles(&w, list));
}

#[test]
fn split_after_a_sensitive_edit_of_the_row_the_group_was_moved_below() {
    let mut w = with_keys(world());
    let (list, five) = group_moved_after_drag(&mut w, true);
    edit_text(&mut w, five, "another secret");
    w.ctl.undo();
    assert_eq!(message(&w), ToastMessage::UndoStopped);
    w.ctl.undo();
    assert!(whole(&w, list), "split {:?}", titles(&w, list));
}

#[test]
fn undo_of_a_pin_after_a_purge_does_not_move_the_item_to_another_list() {
    let mut w = world();
    let (one, two) = (w.ids[0], w.ids[1]);
    let list = w.ctl.store.item(one).expect("item").list_id;
    let links = w.links_list;
    w.ctl.pin(&[one, two]);
    w.ctl.main_open(Section::List(list));
    w.ctl.main_select(0, SelectMode::Replace);
    w.ctl.main_select(1, SelectMode::Toggle);
    w.ctl.main_drop_on_list(0, 1);
    assert_eq!(w.ctl.store.item(one).expect("item").list_id, links, "setup");
    assert_eq!(w.ctl.store.item(two).expect("item").list_id, links, "setup");
    w.ctl.main_open(Section::List(links));
    delete(&mut w, two);
    w.ctl.purge_entries(&[Trashable::Item(two)]);
    w.ctl.undo();
    let item = w.ctl.store.item(one).expect("item");
    assert_eq!(item.list_id, links, "Undo of the pin moved the item");
}

#[test]
fn a_tag_delete_is_still_undone_for_the_other_items_after_a_barrier() {
    let mut w = with_keys(world());
    let (one, two) = (w.ids[0], w.ids[1]);
    let list = w.ctl.store.item(one).expect("item").list_id;
    use_paste::make_sensitive(&mut w, one);
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    w.ctl.main_new_tag("keepme").expect("tag");
    w.ctl.main_select(0, SelectMode::Replace);
    w.ctl.main_select(1, SelectMode::Toggle);
    w.ctl.main_action(MainAction::Tag, 0);
    w.ctl.main_toggle_tag(0, true);
    w.ctl.main.set_chooser(Vec::new());
    w.ctl.main_clear_selection();
    assert_eq!(w.ctl.store.item(two).expect("item").tags.len(), 1, "setup");
    w.ctl.main_delete_tag(0);
    assert!(w.ctl.store.tags().expect("tags").is_empty(), "setup");
    edit_text(&mut w, one, "another secret");
    w.ctl.undo();
    assert_eq!(message(&w), ToastMessage::UndoStopped);
    w.ctl.undo();
    assert_eq!(
        w.ctl.store.tags().expect("tags").len(),
        1,
        "the deleted tag did not come back"
    );
}

#[test]
fn the_move_toasts_undo_after_a_reorder_never_splits_a_group() {
    let mut w = world();
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.main_select(2, SelectMode::Toggle);
    w.ctl.main_group_marked(1);
    w.ctl.main_group_rename_ended();
    w.ctl.main_clear_selection();
    // Rows: One [Group] Two Three Greeting. Two is dragged onto the other list.
    w.ctl.main_drop_on_list(2, 1);
    assert_eq!(titles(&w, list), ["One", "Three", "Greeting"], "setup");
    // Then One (the row that was above Two's place) is dragged below Greeting.
    w.ctl.main_drop_row(0, 3);
    w.ctl.main_undo();
    assert!(whole(&w, list), "split {:?}", titles(&w, list));
}
