//! Undo never destroys content and never says it restored something it did not; a lock leaves no
//! readable sensitive text behind, and nothing typed is lost by a lock, an Undo or a change to
//! another field.

use super::*;
use crate::history::{Action, Change, HISTORY_BYTE_BUDGET};
use crate::item_editor::Origin;
use crate::main_window::{Section, SelectMode};
use snipdeck_core::FormatKind;
use snipdeck_store::{GroupRepo as _, Trashable};

pub(super) fn pasting(text: &'static str) -> World {
    build(Opts {
        clipboard: Some(text),
        ..Opts::default()
    })
}

/// Pastes the clipboard into the shown list; the item it made.
pub(super) fn paste(w: &mut World) -> ItemId {
    w.ctl.paste_create(Origin::Panel);
    w.ctl.view().rows[0].id
}

/// Moves `items` to the Trash as one recorded step, as a bulk delete does.
fn delete(w: &mut World, items: &[ItemId]) {
    let targets: Vec<Trashable> = items.iter().map(|id| Trashable::Item(*id)).collect();
    let now = w.clock.now();
    for t in &targets {
        w.ctl.store.trash(*t, now).expect("trash");
    }
    w.ctl
        .record_step(Action::Delete, vec![Change::Trash(targets)]);
}

fn stored(w: &World, id: ItemId) -> bool {
    w.ctl
        .store
        .is_stored(Trashable::Item(id))
        .expect("is stored")
}

pub(super) fn live(w: &World, id: ItemId) -> bool {
    w.ctl.store.item(id).is_ok()
}

pub(super) fn message(w: &World) -> ToastMessage {
    w.ctl.toast.as_ref().expect("a toast").toast.message.clone()
}

pub(super) fn text_of(w: &World, id: ItemId) -> String {
    crate::usecase::item_text(&w.ctl.store, id)
        .expect("read")
        .expect("text")
}

fn kinds(w: &World, id: ItemId) -> Vec<FormatKind> {
    let formats = w.ctl.store.formats(id).expect("formats");
    formats.iter().map(snipdeck_core::Format::kind).collect()
}

/// Changes only the text of `id` in the editor.
pub(super) fn edit_text(w: &mut World, id: ItemId, text: &str) {
    w.ctl.open_item_editor(id);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.content = text.to_owned();
    w.ctl.item_editor_save(&input);
    assert!(
        w.ctl.item_editor_view().is_none(),
        "saved: {:?} {:?}",
        w.ctl.item_editor_view(),
        w.ctl.toast.as_ref().map(|t| &t.toast.message)
    );
}

// ---- Row 29: Undo of an Add must not erase what sits in the Trash --------------------------------

#[test]
fn undo_after_a_purge_brings_the_other_item_of_a_bulk_delete_back() {
    let mut w = pasting("a fresh note");
    let kept = paste(&mut w);
    let gone = paste(&mut w);
    delete(&mut w, &[kept, gone]);
    w.ctl.purge_entries(&[Trashable::Item(gone)]);
    w.ctl.undo();
    assert!(
        live(&w, kept),
        "Undo of the delete brings back what is left"
    );
    assert_eq!(message(&w), ToastMessage::Restored { count: 1 });
    w.ctl.redo();
    assert!(
        !live(&w, kept) && stored(&w, kept),
        "and Redo trashes it again"
    );
}

#[test]
fn undoing_an_add_whose_item_is_in_the_trash_leaves_it_there_and_says_so() {
    let mut w = pasting("a fresh note");
    let id = paste(&mut w);
    // Deleted without a step (the expiry of another window, a step the history has dropped).
    let now = w.clock.now();
    w.ctl.store.trash(Trashable::Item(id), now).expect("trash");
    w.ctl.undo();
    assert!(stored(&w, id), "still in the Trash");
    assert_eq!(message(&w), ToastMessage::AddAlreadyTrashed);
    assert!(w.ctl.history_view().redo.is_none());
}

#[test]
fn a_second_undo_of_a_redone_add_is_as_careful_as_the_first() {
    let mut w = pasting("a fresh note");
    let id = paste(&mut w);
    w.ctl.undo();
    assert!(!stored(&w, id));
    w.ctl.redo();
    assert!(live(&w, id));
    let now = w.clock.now();
    w.ctl.store.trash(Trashable::Item(id), now).expect("trash");
    w.ctl.undo();
    assert!(stored(&w, id), "the second Undo leaves it in the Trash too");
}

#[test]
fn undoing_two_adds_when_one_is_in_the_trash_takes_only_the_live_one() {
    let dir = tempfile::tempdir().expect("dir");
    let mut w = world();
    let files: Vec<_> = ["a.txt", "b.txt"]
        .iter()
        .map(|n| {
            let path = dir.path().join(n);
            std::fs::write(&path, n).expect("write");
            path.display().to_string()
        })
        .collect();
    w.ctl.services.clipboard.held_files = files;
    let first = paste(&mut w);
    let second = w.ctl.view().rows[1].id;
    let now = w.clock.now();
    w.ctl
        .store
        .trash(Trashable::Item(first), now)
        .expect("trash");
    w.ctl.undo();
    assert!(stored(&w, first), "the trashed one stays in the Trash");
    assert!(!stored(&w, second), "the live one is taken back");
}

// ---- Row 24: formatting bigger than 64 KiB comes back with Undo ----------------------------------

#[test]
fn undoing_a_text_edit_brings_big_formatting_back() {
    use FormatKind as K;
    let mut w = pasting("bold words");
    let html = format!("<b>bold words</b><!--{}-->", "x".repeat(70_000));
    w.ctl.services.clipboard.held_html = Some(html);
    let id = paste(&mut w);
    let was = w.ctl.store.formats(id).expect("formats");
    edit_text(&mut w, id, "other words");
    assert_eq!(kinds(&w, id), [K::Text]);
    w.ctl.undo();
    assert_eq!(w.ctl.store.formats(id).expect("formats"), was);
    for format in &was {
        let (K::Text | K::Html) = format.kind() else {
            continue;
        };
        let (snipdeck_core::Format::Text(c) | snipdeck_core::Format::Html(c)) = format else {
            continue;
        };
        snipdeck_store::BlobStore::read(&w.ctl.store, c).expect("the bytes are back too");
    }
    assert!(matches!(message(&w), ToastMessage::Undone { .. }));
    w.ctl.redo();
    assert_eq!(text_of(&w, id), "other words");
    w.ctl.undo();
    assert_eq!(w.ctl.store.formats(id).expect("formats"), was);
}

#[test]
fn undoing_a_big_text_edit_brings_the_text_back() {
    let long: &'static str = Box::leak("long line\n".repeat(8_000).into_boxed_str());
    let mut w = pasting(long);
    let id = paste(&mut w);
    edit_text(&mut w, id, "short");
    w.ctl.undo();
    assert_eq!(text_of(&w, id), long);
    assert!(matches!(message(&w), ToastMessage::Undone { .. }));
}

#[test]
fn the_formatting_an_edit_drops_counts_towards_the_history_limit() {
    let mut w = pasting("bold words");
    w.ctl.services.clipboard.held_html = Some("x".repeat(70_000));
    let id = paste(&mut w);
    let before = w.ctl.history.bytes();
    edit_text(&mut w, id, "other words");
    let kept = w.ctl.history.bytes() - before;
    assert!(
        (70_000..HISTORY_BYTE_BUDGET).contains(&kept),
        "{kept} bytes counted"
    );
}

// ---- Row 12: Undo of a move brings the group back ------------------------------------------------

/// The items of the group named `name` in the shown world, wherever it is.
fn group_named(w: &World, name: &str) -> Option<Vec<ItemId>> {
    let board = w.ctl.store.boards().expect("boards")[0].id;
    w.ctl
        .store
        .lists(board)
        .expect("lists")
        .iter()
        .flat_map(|l| w.ctl.store.groups_of(l.id).expect("groups"))
        .find(|r| r.group.name.as_str() == name)
        .map(|r| r.items)
}

/// The Main window on Replies with its first `n` items in a group named "Kept".
fn grouped(n: usize) -> (World, Vec<ItemId>) {
    let mut w = world();
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    w.ctl.main_open(Section::List(list));
    w.ctl.main_select(0, SelectMode::Replace);
    for i in 1..n {
        w.ctl.main_select(i, SelectMode::Toggle);
    }
    w.ctl.main_group_marked(0);
    w.ctl.main_group_rename(0, "Kept");
    let ids = group_named(&w, "Kept").expect("the group");
    assert_eq!(ids.len(), n);
    (w, ids)
}

/// Undo brings the group back whole; Redo and a second Undo still work.
fn assert_group_back(w: &mut World, ids: &[ItemId], what: &str) {
    assert_eq!(group_named(w, "Kept"), None, "{what} empties the group");
    w.ctl.undo();
    assert_eq!(group_named(w, "Kept").as_deref(), Some(ids), "{what}: Undo");
    w.ctl.redo();
    assert_eq!(group_named(w, "Kept"), None, "{what}: Redo");
    w.ctl.undo();
    assert_eq!(
        group_named(w, "Kept").as_deref(),
        Some(ids),
        "{what}: the second Undo"
    );
}

#[test]
fn undoing_a_drag_that_empties_a_group_brings_the_group_back() {
    let (mut w, ids) = grouped(1);
    w.ctl.main_drop_row(1, 3);
    assert_group_back(&mut w, &ids, "a drag in the Main window");

    let (mut w, ids) = grouped(2);
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.main_select(2, SelectMode::Toggle);
    w.ctl.main_drop_on_list(1, 1);
    assert_group_back(&mut w, &ids, "a drag onto a list");

    let (mut w, ids) = grouped(1);
    w.ctl.panel_move_item(ids[0], 1);
    assert_group_back(&mut w, &ids, "Alt+Down in the Panel");

    let (mut w, ids) = grouped(1);
    let row = |w: &World, id| w.ctl.view().rows.iter().position(|r| r.id == id);
    let from = row(&w, ids[0]).expect("row");
    w.ctl.panel_drop_on_tab(from, 1);
    assert_group_back(&mut w, &ids, "a drag onto a Panel tab");

    let (mut w, ids) = grouped(1);
    let (from, onto) = (row(&w, ids[0]).expect("row"), w.ids[2]);
    let onto = row(&w, onto).expect("row");
    w.ctl.panel_drop_row(from, onto);
    assert_group_back(&mut w, &ids, "a drag in the Panel");
}

#[test]
fn undoing_a_list_delete_that_moved_its_items_brings_the_group_back() {
    let (mut w, ids) = grouped(2);
    let list = w.ctl.store.item(ids[0]).expect("item").list_id;
    w.ctl.main_delete_list(
        list,
        crate::controller::main_ctl::boards::ListContents::MoveTo(w.links_list),
    );
    assert_eq!(group_named(&w, "Kept"), None);
    w.ctl.undo();
    assert_eq!(group_named(&w, "Kept"), Some(ids));
}

// ---- Rows 8 and 6: what a lock keeps, and what it must not keep ----------------------------------

const MARKER: &str = "PLAINTEXT-MARKER-73";
const PASSWORD: &str = "seven grey boats at noon";
const NEXT: &str = "eight green kites at dawn";

pub(super) fn with_keys(mut w: World) -> World {
    w.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    w.ctl.set_kdf_params(
        snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("cheap params"),
    );
    w
}

/// Everything the app keeps in memory that could hold an item's text, as readable text.
fn kept_in_memory(w: &World) -> String {
    format!("{:?} {:?}", w.ctl.history, w.ctl.parked_sensitive)
}

fn assert_marker_gone(w: &World, when: &str) {
    let kept = kept_in_memory(w);
    let bytes = format!("{:?}", MARKER.as_bytes());
    let bytes = bytes.trim_matches(['[', ']']);
    assert!(!kept.contains(MARKER), "{when}: text in {kept}");
    assert!(!kept.contains(bytes), "{when}: bytes in {kept}");
}

/// A master password, set as the settings page does.
pub(super) fn set_password(w: &mut World) {
    let job = w
        .ctl
        .begin_set_master_password(PASSWORD, PASSWORD)
        .expect("checked");
    assert_eq!(w.ctl.finish_master(job.run()), Ok(()));
}

pub(super) fn unlock(w: &mut World) {
    let job = w
        .ctl
        .begin_unlock_with_password(PASSWORD)
        .expect("checked")
        .expect("locked");
    assert_eq!(w.ctl.finish_master(job.run()), Ok(()));
}

#[test]
fn the_history_forgets_an_items_text_when_the_item_becomes_sensitive() {
    let mut w = with_keys(pasting("bold words"));
    w.ctl.services.clipboard.held_html = Some(format!("{MARKER}{}", "x".repeat(70_000)));
    let id = paste(&mut w);
    edit_text(&mut w, id, &format!("one {MARKER}"));
    edit_text(&mut w, id, &format!("two {MARKER}"));
    edit_text(&mut w, id, &format!("three {MARKER}"));
    let other = w.ids[0];
    edit_text(&mut w, other, "another item's text");
    assert!(kept_in_memory(&w).contains(MARKER), "Undo needs it so far");
    w.ctl.toggle_item_sensitive(id);
    assert!(w.ctl.store.item(id).expect("item").sensitive);
    assert_marker_gone(&w, "after marking");
    assert!(
        kept_in_memory(&w).contains("another item's text"),
        "the other item's step still works"
    );
    set_password(&mut w);
    w.ctl.lock_now();
    assert_marker_gone(&w, "after the lock");
}

#[test]
fn a_redo_waiting_for_an_item_that_becomes_sensitive_holds_no_text() {
    let mut w = with_keys(world());
    let id = w.ids[0];
    edit_text(&mut w, id, &format!("one {MARKER}"));
    w.ctl.undo();
    // Marked behind the history's back is not possible: any recorded step empties Redo.
    w.ctl.toggle_item_sensitive(id);
    assert_marker_gone(&w, "after marking");
    w.ctl.redo();
    assert_eq!(text_of(&w, id), "first");
}

#[test]
fn undo_passes_the_steps_of_a_now_sensitive_item_and_says_why() {
    let mut w = with_keys(world());
    let (id, other) = (w.ids[0], w.ids[1]);
    edit_text(&mut w, other, "other new");
    edit_text(&mut w, id, "one new");
    w.ctl.toggle_item_sensitive(id);
    w.ctl.undo();
    let item = w.ctl.store.item(id).expect("item");
    assert!(!item.sensitive, "the mark itself can be undone");
    assert_eq!(item.preview, "one new", "and the card shows its text again");
    w.ctl.redo();
    assert!(w.ctl.store.item(id).expect("item").sensitive);
    w.ctl.undo();
    w.ctl.undo();
    assert_eq!(text_of(&w, id), "one new", "the text edit is passed");
    assert_eq!(message(&w), ToastMessage::UndoStopped);
    w.ctl.undo();
    assert_eq!(text_of(&w, other), "second", "the older step is reached");
}

#[test]
fn undo_does_not_offer_an_edit_of_a_sensitive_item() {
    let mut w = with_keys(world());
    let (id, other) = (w.ids[0], w.ids[1]);
    w.ctl.toggle_item_sensitive(id);
    w.ctl.clear_history();
    edit_text(&mut w, id, "one new");
    assert_eq!(w.ctl.history_view().undo, None, "nothing it could undo");
    w.ctl.undo_named();
    assert!(w.ctl.history.peek_undo(None).is_some(), "no row, no use");

    // With an older step the button names that one, and takes back just that.
    w.ctl.clear_history();
    w.ctl.pin(&[other]);
    let pin = w.ctl.history_view().undo;
    assert!(pin.is_some() && pin != Some(crate::history::Action::Edit));
    edit_text(&mut w, id, "one newer");
    assert_eq!(w.ctl.history_view().undo, pin);
    w.ctl.undo_named();
    assert!(!w.ctl.store.item(other).expect("item").pinned);
    assert_eq!(text_of(&w, id), "one newer");
}

#[test]
fn ctrl_z_after_an_edit_of_a_sensitive_item_does_not_take_back_an_older_step() {
    let mut w = with_keys(world());
    let (id, other) = (w.ids[0], w.ids[1]);
    w.ctl.pin(&[other]);
    w.ctl.toggle_item_sensitive(id);
    edit_text(&mut w, id, "one new");
    w.ctl.undo();
    assert_eq!(message(&w), ToastMessage::UndoStopped);
    assert!(w.ctl.store.item(other).expect("item").pinned);
}

#[test]
fn undo_offers_what_is_left_of_a_step_that_also_changed_the_sensitive_item() {
    let mut w = with_keys(world());
    let (a, b) = (w.ids[0], w.ids[1]);
    w.ctl.toggle_item_sensitive(a);
    w.ctl.clear_history();
    w.ctl.pin(&[a]);
    edit_text(&mut w, a, "one new");
    assert_eq!(
        w.ctl.history_view().undo,
        None,
        "the pin was of that item only"
    );
    w.ctl.clear_history();
    w.ctl.pin(&[a]);
    w.ctl.pin(&[a, b]);
    let offered = w.ctl.history_view().undo;
    edit_text(&mut w, a, "one newer");
    assert_eq!(w.ctl.history_view().undo, offered);
    let before = w.ctl.store.item(b).expect("item").pinned;
    w.ctl.undo_named();
    assert_ne!(w.ctl.store.item(b).expect("item").pinned, before);
}

#[test]
fn undo_of_a_field_change_leaves_the_preview_of_the_text_alone() {
    let mut w = world();
    let id = w.ids[0];
    edit_text(&mut w, id, "one new");
    assert_eq!(w.ctl.store.item(id).expect("item").preview, "one new");
    w.ctl.open_item_editor(id);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.title = "Renamed".to_owned();
    w.ctl.item_editor_save(&input);
    w.ctl.undo();
    let item = w.ctl.store.item(id).expect("item");
    assert_eq!(
        (item.title.as_str(), item.preview.as_str()),
        ("One", "one new")
    );
    w.ctl.undo();
    assert_eq!(w.ctl.store.item(id).expect("item").preview, "first");
    w.ctl.redo();
    assert_eq!(w.ctl.store.item(id).expect("item").preview, "one new");
}

/// A world with a password, `ids[0]` sensitive and open in the editor with `typed` in it.
fn typing_a_secret(typed: &str) -> World {
    let mut w = with_keys(world());
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    set_password(&mut w);
    type_into(&mut w, id, typed);
    w
}

fn type_into(w: &mut World, id: ItemId, typed: &str) {
    w.ctl.open_item_editor(id);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.content = typed.to_owned();
    w.ctl.item_editor_autosave(&input);
}

pub(super) fn editor_text(w: &World) -> Option<String> {
    w.ctl.item_editor_view().map(|v| v.fields.content)
}

#[test]
fn an_editor_the_lock_closed_leaves_no_readable_text() {
    let mut w = typing_a_secret(MARKER);
    w.ctl.lock_now();
    assert_eq!(w.ctl.parked_sensitive.len(), 1);
    assert_marker_gone(&w, "after the lock");
    assert!(
        !kept_in_memory(&w).contains("first"),
        "nor the text that was saved"
    );
    unlock(&mut w);
    assert_eq!(editor_text(&w).as_deref(), Some(MARKER));
}

#[test]
fn a_sensitive_editor_waits_for_the_one_open_at_the_unlock_to_close() {
    let mut w = typing_a_secret("half typed");
    w.ctl.lock_now();
    w.ctl.open_new_item(Origin::Main);
    unlock(&mut w);
    assert_eq!(message(&w), ToastMessage::UnlockedEditorWaits);
    assert_eq!(editor_text(&w).as_deref(), Some(""), "the open one stays");
    w.ctl.item_editor_cancel();
    let view = w.ctl.item_editor_view().expect("the sensitive one is back");
    assert_eq!(view.fields.content, "half typed");
    assert!(view.restored, "marked as not saved");
}

#[test]
fn a_second_lock_does_not_drop_the_editor_that_still_waits() {
    let mut w = typing_a_secret("first secret");
    w.ctl.lock_now();
    w.ctl.open_new_item(Origin::Main);
    unlock(&mut w);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.sensitive = true;
    input.title = "Second".to_owned();
    input.content = "second secret".to_owned();
    w.ctl.item_editor_autosave(&input);
    w.ctl.lock_now();
    unlock(&mut w);
    assert_eq!(editor_text(&w).as_deref(), Some("second secret"));
    let input = w.ctl.item_editor_view().expect("editor").fields;
    w.ctl.item_editor_save(&input);
    assert_eq!(editor_text(&w).as_deref(), Some("first secret"));
}

#[test]
fn what_was_typed_outlives_the_item_deleted_while_locked() {
    let mut w = typing_a_secret("half typed");
    let id = w.ids[0];
    w.ctl.lock_now();
    let now = w.clock.now();
    w.ctl.store.trash(Trashable::Item(id), now).expect("trash");
    unlock(&mut w);
    let input = w.ctl.item_editor_view().expect("the text is back").fields;
    assert_eq!(input.content, "half typed");
    assert!(input.sensitive, "and still sensitive");
    w.ctl.item_editor_save(&input);
    assert!(w.ctl.item_editor_view().is_none(), "saved as a new item");
    assert!(stored(&w, id), "the deleted one is still in the Trash");
}

#[test]
fn a_lost_text_does_not_hide_the_password_change_or_an_older_editor() {
    let mut w = typing_a_secret("first secret");
    w.ctl.lock_now();
    w.ctl.open_new_item(Origin::Main);
    unlock(&mut w);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.sensitive = true;
    input.content = "second secret".to_owned();
    w.ctl.item_editor_autosave(&input);
    w.ctl.lock_now();
    let top = w.ctl.parked_sensitive.last_mut().expect("the second one");
    top.spoil();
    let job = w
        .ctl
        .begin_change_master_password(PASSWORD, NEXT, NEXT)
        .expect("checked");
    assert_eq!(w.ctl.finish_master(job.run()), Ok(()));
    assert_eq!(
        message(&w),
        ToastMessage::TypedTextLost {
            done: Some(Box::new(ToastMessage::MasterPasswordChanged))
        }
    );
    assert_eq!(editor_text(&w).as_deref(), Some("first secret"));
}

// ---- Row 16: Save after an Undo behind the open editor -------------------------------------------

#[test]
fn a_save_after_an_undo_behind_the_editor_shows_what_is_stored() {
    let mut w = world();
    let id = w.ids[0];
    edit_text(&mut w, id, "text B");
    w.ctl.open_item_editor(id);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    assert_eq!(input.content, "text B");
    w.ctl.undo();
    input.title = "Renamed".to_owned();
    w.ctl.item_editor_save(&input);
    let item = w.ctl.store.item(id).expect("item");
    assert_eq!(item.title, "Renamed");
    assert_eq!(item.preview, text_of(&w, id), "the card shows what pastes");
}

#[test]
fn undo_of_a_save_brings_back_the_text_that_save_replaced() {
    let mut w = world();
    let id = w.ids[0];
    edit_text(&mut w, id, "text B");
    w.ctl.open_item_editor(id);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    w.ctl.undo();
    input.content = "text C".to_owned();
    w.ctl.item_editor_save(&input);
    assert_eq!(text_of(&w, id), "text C");
    w.ctl.undo();
    assert_eq!(
        text_of(&w, id),
        "first",
        "not the text the editor opened with"
    );
}

// ---- Row 17: a draft outlives a change to another field ------------------------------------------

/// A world with drafts, one of `ids[0]` left by a closed editor with `text` typed.
fn drafted(text: &str) -> (World, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("dir");
    let mut w = with_keys(world());
    w.ctl
        .set_drafts(crate::drafts::Drafts::in_data_dir(dir.path()));
    let id = w.ids[0];
    w.ctl.open_item_editor(id);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.content = text.to_owned();
    w.ctl.item_editor_park(&input);
    assert!(w.ctl.item_editor_view().is_none());
    (w, dir)
}

#[test]
fn a_draft_outlives_a_change_to_another_field() {
    let (mut w, _dir) = drafted("half typed");
    let id = w.ids[0];
    w.clock.set(at("2026-10-17T11:00:00Z"));
    let mut item = w.ctl.store.item(id).expect("item");
    item.title = "Renamed elsewhere".to_owned();
    item.label = Some(snipdeck_core::ItemLabel::Blue);
    item.updated_at = w.clock.now();
    w.ctl.store.update_item(&item, None).expect("update");
    w.ctl.open_item_editor(id);
    let view = w.ctl.item_editor_view().expect("editor");
    assert!(view.restored);
    assert_eq!(view.fields.content, "half typed");
    assert_eq!(view.fields.title, "Renamed elsewhere", "not typed: follows");
    assert_eq!(view.fields.label, Some(snipdeck_core::ItemLabel::Blue));
}

#[test]
fn marking_an_item_sensitive_keeps_its_draft_for_the_person_to_decide() {
    let (mut w, _dir) = drafted("half typed");
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    let view = w.ctl.item_editor_view().expect("the draft is shown");
    assert_eq!(view.fields.content, "half typed");
    assert!(view.fields.sensitive, "with the flag flipped");
    assert_eq!(text_of(&w, id), "first", "nothing saved unseen");
    w.ctl.item_editor_save(&view.fields);
    assert_eq!(text_of(&w, id), "half typed");
    assert!(w.ctl.store.item(id).expect("item").sensitive);
}

#[test]
fn a_draft_outlives_marking_sensitive_until_the_save_or_the_discard() {
    let (mut w, _dir) = drafted("half typed");
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    let input = w.ctl.item_editor_view().expect("the draft is shown").fields;
    w.ctl.item_editor_autosave(&input);
    w.ctl.item_editor_park(&input);
    assert!(w.ctl.item_editor_view().is_none(), "the window closed");
    w.ctl.open_item_editor(id);
    assert_eq!(editor_text(&w).as_deref(), Some("half typed"));
    // Saved as Sensitive: no plain draft is left.
    w.ctl.item_editor_cancel();
    w.ctl.open_item_editor(id);
    assert_eq!(editor_text(&w).as_deref(), Some("first"), "discarded");
}

#[test]
fn saving_a_draft_as_sensitive_leaves_no_draft_file() {
    let (mut w, dir) = drafted("half typed");
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    let input = w.ctl.item_editor_view().expect("the draft is shown").fields;
    w.ctl.item_editor_autosave(&input);
    w.ctl.item_editor_save(&input);
    assert!(w.ctl.store.item(id).expect("item").sensitive);
    let left = std::fs::read_dir(dir.path().join("drafts")).map_or(0, Iterator::count);
    assert_eq!(left, 0);
}

/// What was typed for an item deleted while locked comes back as a new item, beside the draft of
/// another new item that was half typed.
#[test]
fn an_editor_back_as_a_new_item_leaves_the_draft_of_another_new_item_alone() {
    let dir = tempfile::tempdir().expect("dir");
    for untick in [false, true] {
        let mut w = with_keys(world());
        w.ctl
            .set_drafts(crate::drafts::Drafts::in_data_dir(dir.path()));
        w.ctl.open_new_item(Origin::Main);
        let mut input = w.ctl.item_editor_view().expect("editor").fields;
        input.content = "a new item".to_owned();
        w.ctl.item_editor_park(&input);
        let id = w.ids[0];
        w.ctl.toggle_item_sensitive(id);
        set_password(&mut w);
        type_into(&mut w, id, "half typed");
        if untick {
            let mut input = w.ctl.item_editor_view().expect("editor").fields;
            input.content = "half typed".to_owned();
            input.sensitive = false;
            w.ctl.item_editor_autosave(&input);
        }
        w.ctl.lock_now();
        let now = w.clock.now();
        w.ctl.store.trash(Trashable::Item(id), now).expect("trash");
        unlock(&mut w);
        let mut input = w.ctl.item_editor_view().expect("back").fields;
        assert_eq!(input.content, "half typed");
        input.content = "half typed more".to_owned();
        w.ctl.item_editor_autosave(&input);
        // A second lock seals it again, whatever the switch says.
        w.ctl.lock_now();
        assert_eq!(w.ctl.parked_sensitive.len(), 1);
        unlock(&mut w);
        assert_eq!(editor_text(&w).as_deref(), Some("half typed more"));
        w.ctl.item_editor_cancel();
        w.ctl.open_new_item(Origin::Main);
        assert_eq!(editor_text(&w).as_deref(), Some("a new item"));
    }
}

#[test]
fn passing_a_sensitive_items_marker_keeps_what_the_steps_did_to_other_items() {
    let mut w = with_keys(world());
    let (a, b) = (w.ids[0], w.ids[1]);
    w.ctl.pin(&[a, b]);
    let pinned = |w: &World, id| w.ctl.store.item(id).expect("item").pinned;
    assert!(pinned(&w, a) && pinned(&w, b));
    edit_text(&mut w, a, "one new");
    w.ctl.toggle_item_sensitive(a);
    w.ctl.undo(); // the mark
    w.ctl.undo(); // the edit, whose text was forgotten
    assert_eq!(message(&w), ToastMessage::UndoStopped);
    w.ctl.undo(); // the pin
    assert!(!pinned(&w, b), "the other item's pin is taken back");
    assert!(pinned(&w, a), "the item itself is left as it is");
}

#[test]
fn undo_says_when_formatting_too_big_to_keep_did_not_come_back() {
    let mut w = world();
    let id = w.ids[0];
    let formats = snipdeck_core::Formats::new(vec![
        snipdeck_core::Format::Text(
            snipdeck_store::BlobStore::put(&mut w.ctl.store, b"first".to_vec()).expect("text"),
        ),
        snipdeck_core::Format::Html(
            snipdeck_store::BlobStore::put(&mut w.ctl.store, vec![b'x'; HISTORY_BYTE_BUDGET + 1])
                .expect("html"),
        ),
    ])
    .expect("formats");
    let item = w.ctl.store.item(id).expect("item");
    w.ctl
        .store
        .update_item(&item, Some(&formats))
        .expect("update");
    w.ctl.open_item_editor(id);
    w.ctl.item_editor_remove_formatting();
    let input = w.ctl.item_editor_view().expect("editor").fields;
    w.ctl.item_editor_save(&input);
    assert_eq!(kinds(&w, id), [FormatKind::Text]);
    w.ctl.undo();
    assert!(
        matches!(message(&w), ToastMessage::UndoneAsText { .. }),
        "{:?}",
        message(&w)
    );
}

// ---- A step the history has dropped takes the seats that counted on it with it --------------------

/// Two and Five are dragged below Greeting (Two leaves the group of Two and Three), then the group
/// is dragged below Five: One, Greeting, Two, Five, [Three].
fn dragged_out_of_a_group_that_moved(
    w: &mut World,
    sensitive: bool,
) -> (snipdeck_core::ListId, ItemId) {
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
    // Rows: One [Group] Two Three Greeting Five.
    w.ctl.main_select(2, SelectMode::Replace);
    w.ctl.main_select(5, SelectMode::Toggle);
    w.ctl.main_drop_row(2, 4);
    w.ctl.main_clear_selection();
    // Rows: One [Group] Three Greeting Two Five.
    w.ctl.main_drop_row(1, 5);
    assert_eq!(
        titles(w, list),
        ["One", "Greeting", "Two", "Five", "Three"],
        "the setup"
    );
    (list, five)
}

fn titles(w: &World, list: snipdeck_core::ListId) -> Vec<String> {
    let items = w.ctl.store.items(list).expect("items");
    items.into_iter().map(|i| i.title).collect()
}

fn assert_groups_whole(w: &World, list: snipdeck_core::ListId) {
    let rows: Vec<ItemId> = w
        .ctl
        .store
        .items(list)
        .expect("items")
        .iter()
        .map(|i| i.id)
        .collect();
    for group in w.ctl.store.groups_of(list).expect("groups") {
        assert!(
            rows.windows(group.run.len()).any(|part| part == group.run),
            "a group is split: {:?}",
            titles(w, list)
        );
    }
}

#[test]
fn undo_after_a_purge_dropped_the_groups_move_never_splits_the_group() {
    let mut w = world();
    let (list, five) = dragged_out_of_a_group_that_moved(&mut w, false);
    delete(&mut w, &[five]);
    w.ctl.purge_entries(&[Trashable::Item(five)]);
    w.ctl.undo();
    assert_groups_whole(&w, list);
}

#[test]
fn undo_after_a_sensitive_edit_dropped_the_groups_move_never_splits_the_group() {
    let mut w = with_keys(world());
    let (list, five) = dragged_out_of_a_group_that_moved(&mut w, true);
    edit_text(&mut w, five, "another secret");
    w.ctl.undo();
    assert_eq!(message(&w), ToastMessage::UndoStopped);
    w.ctl.undo();
    assert_groups_whole(&w, list);
}

/// Two alone is dragged out of the group of Two and Three, below Greeting; then the group goes below
/// Five: One, Greeting, Two, Five, [Three]. Only the later step names Five.
fn dragged_alone_out_of_a_group_that_moved(
    w: &mut World,
    sensitive: bool,
) -> (snipdeck_core::ListId, ItemId) {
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
    // Rows: One [Group] Two Three Greeting Five.
    w.ctl.main_clear_selection();
    w.ctl.main_drop_row(2, 4);
    // Rows: One [Group] Three Greeting Two Five.
    w.ctl.main_drop_row(1, 5);
    assert_eq!(
        titles(w, list),
        ["One", "Greeting", "Two", "Five", "Three"],
        "the setup"
    );
    assert_eq!(w.ctl.store.groups_of(list).expect("groups").len(), 1);
    (list, five)
}

#[test]
fn undo_after_a_purge_dropped_the_groups_move_passes_the_drag_before_it() {
    let mut w = world();
    let (list, five) = dragged_alone_out_of_a_group_that_moved(&mut w, false);
    delete(&mut w, &[five]);
    w.ctl.purge_entries(&[Trashable::Item(five)]);
    w.ctl.undo();
    assert_groups_whole(&w, list);
}

#[test]
fn undo_after_a_sensitive_edit_dropped_the_groups_move_passes_the_drag_before_it() {
    let mut w = with_keys(world());
    let (list, five) = dragged_alone_out_of_a_group_that_moved(&mut w, true);
    edit_text(&mut w, five, "another secret");
    w.ctl.undo();
    assert_eq!(message(&w), ToastMessage::UndoStopped);
    w.ctl.undo();
    assert_groups_whole(&w, list);
}

/// Three's pin is changed, Greeting is dragged to the top, the sensitive Five into the group of Two
/// and Three, and then Five is edited. That edit takes the drag of Five out of the history, and
/// with it the older drag of Greeting, which moved rows of the same list.
#[test]
fn the_undo_button_undoes_the_step_it_names_and_no_other() {
    let mut w = with_keys(world());
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let five = add(&mut w.ctl.store, list, ItemKind::Text, "Five", "fifth");
    use_paste::make_sensitive(&mut w, five);
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.main_select(2, SelectMode::Toggle);
    w.ctl.main_group_marked(1);
    w.ctl.main_group_rename_ended();
    // Rows: One [Group] Two Three Greeting Five.
    let three = w.ids[2];
    let pinned = |w: &World| w.ctl.store.item(three).expect("Three").pinned;
    let before = pinned(&w);
    w.ctl.main_select(3, SelectMode::Replace);
    w.ctl.main_action(crate::controller::MainAction::Pin, 3);
    assert_ne!(pinned(&w), before, "the setup");
    w.ctl.main_clear_selection();
    w.ctl.main_drop_row(4, 0);
    // Rows: Greeting One [Group] Two Three Five.
    w.ctl.main_drop_row(5, 4);
    let order = titles(&w, list);
    let group = w.ctl.store.groups_of(list).expect("groups");
    assert!(group[0].run.contains(&five), "the setup: {order:?}");
    assert_eq!(order[0], "Greeting", "the setup");
    edit_text(&mut w, five, "another secret");

    let offered = w.ctl.history_view().undo;
    assert_eq!(offered, Some(Action::Pin));
    w.ctl.undo_named();
    assert_eq!(pinned(&w), before, "the step the button named");
    assert_eq!(titles(&w, list), order, "and no other");
    let said = message(&w);
    assert!(
        matches!(said, ToastMessage::Undone { action } if Some(action) == offered),
        "{said:?}"
    );
}

/// The step that moved Two and Five to another list went with Five. The older drag of Two would
/// take it back out of that list while its toast speaks of a move within the first one.
#[test]
fn undo_after_a_purge_dropped_a_bulk_move_leaves_the_other_row_in_its_new_list() {
    let mut w = world();
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let five = add(&mut w.ctl.store, list, ItemKind::Text, "Five", "fifth");
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    let two = w.ids[1];
    w.ctl.main_drop_row(1, 2);
    assert_eq!(
        titles(&w, list),
        ["One", "Three", "Two", "Greeting", "Five"]
    );
    let at = w
        .ctl
        .main_screen()
        .lists
        .iter()
        .position(|l| l.id != list)
        .expect("another list");
    w.ctl.main_select(2, SelectMode::Replace);
    w.ctl.main_select(4, SelectMode::Toggle);
    w.ctl.main_drop_on_list(2, at);
    let moved_to = w.ctl.store.item(two).expect("Two").list_id;
    assert_ne!(moved_to, list, "the setup");
    delete(&mut w, &[five]);
    w.ctl.purge_entries(&[Trashable::Item(five)]);
    w.ctl.undo();
    assert_eq!(w.ctl.store.item(two).expect("Two").list_id, moved_to);
}

/// Two drags in one list that have nothing to do with each other.
#[test]
fn undo_after_a_purge_dropped_one_drag_still_takes_back_another() {
    let mut w = world();
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let five = add(&mut w.ctl.store, list, ItemKind::Text, "Five", "fifth");
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    w.ctl.main_drop_row(0, 1);
    w.ctl.main_drop_row(4, 3);
    assert_eq!(
        titles(&w, list),
        ["Two", "One", "Three", "Five", "Greeting"]
    );
    delete(&mut w, &[five]);
    w.ctl.purge_entries(&[Trashable::Item(five)]);
    w.ctl.undo();
    assert_eq!(titles(&w, list), ["One", "Two", "Three", "Greeting"]);
}

#[test]
fn redo_of_a_copy_whose_original_is_gone_puts_it_with_its_group() {
    let mut w = world();
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let two = w.ids[1];
    w.ctl.main_open(Section::List(list));
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.main_select(2, SelectMode::Toggle);
    w.ctl.main_group_marked(1);
    w.ctl.main_group_rename_ended();
    w.ctl.duplicate(&[two]);
    let copy = titles(&w, list).remove(2);
    w.ctl.undo();
    assert_eq!(titles(&w, list), ["One", "Two", "Three", "Greeting"]);
    let now = w.clock.now();
    w.ctl.store.trash(Trashable::Item(two), now).expect("trash");
    w.ctl.purge_entries(&[Trashable::Item(two)]);
    w.ctl.redo();
    assert_eq!(
        titles(&w, list),
        ["One", "Three", copy.as_str(), "Greeting"]
    );
    let groups = w.ctl.store.groups_of(list).expect("groups");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].run.len(), 2, "Three and the copy");
}

/// The outer group of the one a drag empties is still there, but holds only a trashed row.
#[test]
fn undo_of_a_drag_out_of_a_group_whose_parent_holds_only_trash_brings_both_back() {
    let (mut w, _) = grouped(2);
    let list = w.ctl.store.item(w.ids[1]).expect("item").list_id;
    w.ctl.main_select(2, SelectMode::Replace);
    w.ctl.main_group_marked(2);
    w.ctl.main_group_rename_ended();
    // Rows: [Kept] One [Group] Two Three Greeting.
    let nested = |w: &World| -> Vec<(usize, Vec<ItemId>)> {
        let runs = w.ctl.store.groups_of(list).expect("groups");
        runs.into_iter().map(|r| (r.depth, r.run)).collect()
    };
    let (one, two) = (w.ids[0], w.ids[1]);
    assert_eq!(
        nested(&w),
        [(0, vec![one, two]), (1, vec![two])],
        "the setup"
    );
    delete(&mut w, &[one]);
    w.ctl.library_changed();
    // Rows: [Kept] [Group] Two Three Greeting.
    w.ctl.main_drop_row(2, 4);
    assert_eq!(nested(&w), [], "the drag empties both");
    w.ctl.undo();
    assert_eq!(nested(&w), [(0, vec![two]), (1, vec![two])]);
}

// ---- Delete list, keeping its items ---------------------------------------------------------------

/// Every row of the open list with its title, depth and fold, header rows included, and what each
/// group is coloured.
type Shape = (
    Vec<(String, bool, usize, bool)>,
    Vec<Option<snipdeck_core::ListAccent>>,
);

fn list_shape(w: &mut World, list: snipdeck_core::ListId) -> Shape {
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list));
    let rows = w.ctl.main_screen().rows;
    let groups = w.ctl.store.groups_of(list).expect("groups");
    (
        rows.iter()
            .map(|r| {
                let folded = r.header.as_ref().is_some_and(|h| h.collapsed);
                (r.title.clone(), r.header.is_some(), r.depth, folded)
            })
            .collect(),
        groups.iter().map(|g| g.group.colour).collect(),
    )
}

/// One, Outer[Inner[Two], Three], Greeting, Folded[Five, Six]: in an order made by hand.
fn list_with_groups(w: &mut World) -> snipdeck_core::ListId {
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let five = add(&mut w.ctl.store, list, ItemKind::Text, "Five", "fifth");
    let six = add(&mut w.ctl.store, list, ItemKind::Text, "Six", "sixth");
    let mut group = |name: &str, parent, collapsed, members: &[ItemId]| {
        let mut g = snipdeck_core::Group::new(list, snipdeck_core::Name::new(name).expect("name"));
        g.parent = parent;
        g.collapsed = collapsed;
        g.colour = Some(snipdeck_core::ListAccent::Blue);
        w.ctl.store.create_group(&g, members).expect("group");
        g.id
    };
    let outer = group("Outer", None, false, &[w.ids[1], w.ids[2]]);
    group("Inner", Some(outer), false, &[w.ids[1]]);
    group("Folded", None, true, &[five, six]);
    list
}

#[test]
fn undo_of_delete_list_keeping_its_items_brings_its_groups_back() {
    use crate::controller::main_ctl::boards::ListContents;
    for contents in 0..2 {
        let mut w = world();
        let list = list_with_groups(&mut w);
        let before = list_shape(&mut w, list);
        let contents = if contents == 0 {
            ListContents::Keep
        } else {
            ListContents::MoveTo(w.links_list)
        };
        w.ctl.main_delete_list(list, contents);
        assert!(w.ctl.store.list(list).is_err(), "deleted");
        for turn in 0..2 {
            w.ctl.undo();
            assert_eq!(
                list_shape(&mut w, list),
                before,
                "{contents:?}, turn {turn}"
            );
            w.ctl.redo();
            assert!(w.ctl.store.list(list).is_err(), "deleted again");
        }
    }
}

/// The drag that is kept seats Two after One, and the lost one had moved One.
#[test]
fn a_drag_beside_a_card_that_a_lost_drag_moved_is_lost_too() {
    let mut w = world();
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let five = add(&mut w.ctl.store, list, ItemKind::Text, "Five", "fifth");
    w.ctl.library_changed();
    w.ctl.main_open(Section::List(list)); // One Two Three Greeting Five
    w.ctl.main_drop_row(1, 0); // Two One Three Greeting Five
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.main_select(4, SelectMode::Toggle);
    w.ctl.main_drop_row(1, 2); // One and Five after Three
    let moved = ["Two", "Three", "One", "Greeting"];
    delete(&mut w, &[five]);
    w.ctl.purge_entries(&[Trashable::Item(five)]);
    assert_eq!(titles(&w, list), moved);
    w.ctl.undo();
    assert_eq!(
        titles(&w, list),
        moved,
        "Two never stood after One down here"
    );
}

#[test]
fn the_palettes_unlock_asks_for_the_password_and_the_typed_text_comes_back() {
    use crate::commands::Command;
    let mut w = typing_a_secret("first secret");
    w.ctl.lock_now();
    w.ctl.take_pending();
    w.ctl.run_command(Command::Unlock, 0);
    assert_eq!(w.ctl.take_pending(), [Effect::OpenUnlock]);
    unlock(&mut w);
    assert_eq!(editor_text(&w).as_deref(), Some("first secret"));
}
