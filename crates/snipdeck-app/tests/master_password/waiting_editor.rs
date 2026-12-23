//! What was typed in an editor is never tied to the wrong item or held back in silence when the
//! item behind it cannot be read (its file is lost, damaged or busy, or a tag of it was deleted).

use std::path::{Path, PathBuf};

use snipdeck_app::item_editor::EditorProblem;

use super::*;
use snipdeck_store::ListRepo as _;

/// How the file of an item stops being readable.
#[derive(Debug, Clone, Copy)]
enum Broken {
    Missing,
    Damaged,
    /// It is there and does not open, as while another program holds it.
    Busy,
}

const BROKEN: [Broken; 3] = [Broken::Missing, Broken::Damaged, Broken::Busy];

fn break_file(file: &Path, how: Broken) {
    match how {
        Broken::Missing => std::fs::remove_file(file).expect("removed"),
        Broken::Damaged => std::fs::write(file, b"damaged").expect("written"),
        Broken::Busy => {
            std::fs::remove_file(file).expect("removed");
            // A link to itself does not open, and is not "no such file".
            #[cfg(unix)]
            std::os::unix::fs::symlink(file, file).expect("link");
            #[cfg(not(unix))]
            std::fs::create_dir(file).expect("folder");
        }
    }
}

/// A text too long to be kept in the database.
fn long(what: &str) -> String {
    what.repeat(snipdeck_core::INLINE_LIMIT / what.len() + 2)
}

/// Saves `content` as a new item; its id and its file.
fn add(r: &mut Rig, title: &str, content: &str, sensitive: bool) -> (ItemId, PathBuf) {
    let blobs = r.data.path().join("blobs");
    let before = files_under(&blobs);
    r.ctl.open_new_item(Origin::Main);
    let v = r.ctl.item_editor_view().expect("editor");
    r.ctl.item_editor_save(&EditorInput {
        sensitive,
        title: title.into(),
        content: content.into(),
        ..v.fields
    });
    assert!(!r.ctl.item_editor_open(), "saved");
    let items = r.ctl.store().all_items().expect("items");
    let id = items.iter().find(|i| i.title == title).expect("item").id;
    let file = files_under(&blobs)
        .into_iter()
        .find(|f| !before.contains(f))
        .expect("its file");
    (id, file)
}

fn text_of(r: &Rig, id: ItemId) -> Option<String> {
    snipdeck_app::usecase::item_text(r.ctl.store(), id)
        .ok()
        .flatten()
}

fn editor_text(r: &Rig) -> Option<String> {
    r.ctl.item_editor_view().map(|v| v.fields.content)
}

fn type_text(r: &mut Rig, text: &str) {
    let mut input = r.ctl.item_editor_view().expect("editor").fields;
    input.content = text.into();
    r.ctl.item_editor_autosave(&input);
}

fn save(r: &mut Rig) {
    let input = r.ctl.item_editor_view().expect("editor").fields;
    r.ctl.item_editor_save(&input);
}

/// Save with `text` in the text field.
fn save_text(r: &mut Rig, text: &str) {
    let mut input = r.ctl.item_editor_view().expect("editor").fields;
    input.content = text.into();
    r.ctl.item_editor_save(&input);
}

fn count(r: &Rig) -> usize {
    r.ctl.store().all_items().expect("items").len()
}

/// The editor comes back for its own item, and Save puts the text into that item.
#[test]
fn typed_text_comes_back_for_its_item_when_the_items_file_cannot_be_read() {
    for how in BROKEN {
        let mut r = with_password();
        let (id, file) = add(&mut r, "Long secret", &long("old "), true);
        let items = count(&r);
        r.ctl.open_item_editor(id);
        let typed = long("typed ");
        type_text(&mut r, &typed);
        r.ctl.lock_now();
        break_file(&file, how);
        r.ctl.unlock_with_password(password()).expect("opened");
        assert_eq!(editor_text(&r).as_ref(), Some(&typed), "{how:?}");
        assert_eq!(
            r.ctl.item_editor_view().expect("editor").banner,
            Some(EditorProblem::SavedTextUnreadable),
            "{how:?}"
        );
        r.ctl.item_editor_edited();
        assert_eq!(
            r.ctl.item_editor_view().expect("editor").banner,
            Some(EditorProblem::SavedTextUnreadable),
            "{how:?}: typing on does not take the warning away"
        );
        save(&mut r);
        assert!(!r.ctl.item_editor_open(), "{how:?}: {:?}", r.toast());
        assert_eq!(count(&r), items, "{how:?}: no second item");
        assert_eq!(text_of(&r, id), Some(typed), "{how:?}");
    }
}

/// The warning goes when the file can be read again at a later unlock.
#[test]
fn the_warning_goes_when_the_item_can_be_read_again() {
    let mut r = with_password();
    let (id, file) = add(&mut r, "Long secret", &long("old "), true);
    r.ctl.open_item_editor(id);
    type_text(&mut r, "typed");
    r.ctl.lock_now();
    let bytes = std::fs::read(&file).expect("read");
    break_file(&file, Broken::Damaged);
    r.ctl.unlock_with_password(password()).expect("opened");
    let banner = |r: &Rig| r.ctl.item_editor_view().expect("editor").banner;
    assert_eq!(banner(&r), Some(EditorProblem::SavedTextUnreadable));
    r.ctl.lock_now();
    std::fs::write(&file, bytes).expect("written");
    r.ctl.unlock_with_password(password()).expect("opened");
    assert_eq!(banner(&r), None);
    assert_eq!(editor_text(&r).as_deref(), Some("typed"));
}

/// Two editors wait: `r.id` with "older text", and on top of it the item returned.
fn two_waiting(r: &mut Rig) -> ItemId {
    let (top, _) = add(r, "Top", &long("top "), false);
    r.ctl.open_item_editor(r.id);
    type_text(r, "older text");
    r.ctl.lock_now();
    r.ctl.open_item_editor(top);
    r.ctl.unlock_with_password(password()).expect("opened");
    let mut input = r.ctl.item_editor_view().expect("editor").fields;
    input.sensitive = true;
    input.content = "newer text".into();
    r.ctl.item_editor_autosave(&input);
    r.ctl.lock_now();
    top
}

/// The library cannot read the row of the item on top: its text is on screen all the same, still
/// the item's own, and closing it brings back the older one.
#[test]
fn an_unreadable_item_does_not_hold_back_what_was_typed() {
    let mut r = with_password();
    let top = two_waiting(&mut r);
    let db = rusqlite::Connection::open(r.data.path().join("snipdeck.db")).expect("db");
    let id = top.to_string();
    db.pragma_update(None, "ignore_check_constraints", true)
        .expect("no checks");
    let set = |kind: &str| {
        let changed = db
            .execute(
                "UPDATE items SET kind = ?1 WHERE lower(hex(id)) = ?2",
                rusqlite::params![kind, id.replace('-', "")],
            )
            .expect("changed");
        assert_eq!(changed, 1);
    };
    let kind: String = db
        .query_row("SELECT kind FROM items WHERE title = 'Top'", [], |row| {
            row.get(0)
        })
        .expect("kind");
    set("no such kind");
    r.ctl.unlock_with_password(password()).expect("opened");
    assert_eq!(editor_text(&r).as_deref(), Some("newer text"));
    save(&mut r);
    assert!(r.ctl.item_editor_open(), "it cannot be written now");
    set(&kind);
    save(&mut r);
    assert_eq!(text_of(&r, top).as_deref(), Some("newer text"));
    assert_eq!(editor_text(&r).as_deref(), Some("older text"));
}

/// A plain item whose file cannot be read takes the text typed for it, and Undo brings back the
/// text the editor opened with.
#[test]
fn a_plain_item_with_an_unreadable_file_takes_a_new_text() {
    for how in BROKEN {
        let mut r = with_password();
        let old = long("old ");
        let (id, file) = add(&mut r, "Long", &old, false);
        let items = count(&r);
        r.ctl.open_item_editor(id);
        break_file(&file, how);
        save_text(&mut r, "typed");
        assert!(!r.ctl.item_editor_open(), "{how:?}: {:?}", r.toast());
        assert_eq!(count(&r), items, "{how:?}: no second item");
        assert_eq!(text_of(&r, id).as_deref(), Some("typed"), "{how:?}");
        if file.is_dir() || file.is_symlink() {
            // The file is free again.
            let _ = std::fs::remove_file(&file).or_else(|_| std::fs::remove_dir(&file));
        }
        r.ctl.undo();
        assert_eq!(text_of(&r, id), Some(old), "{how:?}: {:?}", r.toast());
    }
}

/// The message people see where the advice "open the item first" sends them.
#[test]
fn opening_an_item_with_a_lost_file_does_not_call_it_deleted() {
    let mut r = with_password();
    let (id, file) = add(&mut r, "Long secret", &long("old "), true);
    break_file(&file, Broken::Missing);
    r.ctl.toast_dismiss();
    r.ctl.open_item_editor(id);
    assert!(!r.ctl.item_editor_open());
    assert_eq!(r.toast(), Some(ToastMessage::ItemFileMissing));
}

/// A tag ticked in the editor and deleted before Save is left out; the item stays itself.
#[test]
fn a_tag_deleted_behind_the_editor_does_not_make_a_second_item() {
    let mut r = with_password();
    let items = count(&r);
    r.ctl.main_new_tag("Work").expect("tag");
    r.ctl.open_item_editor(r.id);
    let tags = r.ctl.item_editor_view().expect("editor").tags;
    let tag = tags.iter().position(|t| t.0 == "Work").expect("tag");
    r.ctl.item_editor_tag_toggled(tag);
    let index = r
        .ctl
        .main_screen()
        .tags
        .iter()
        .position(|t| t.name == "Work")
        .expect("tag");
    r.ctl.main_delete_tag(index);
    r.ctl.toast_dismiss();
    save_text(&mut r, "typed");
    assert!(!r.ctl.item_editor_open(), "{:?}", r.toast());
    let list = r.ctl.store().item(r.id).expect("item").list_id;
    let list = r.ctl.store().list(list).expect("list").name;
    assert_eq!(
        r.toast(),
        Some(ToastMessage::SavedWithoutTags {
            list: list.as_str().to_owned(),
            tags: vec!["Work".to_owned()],
        })
    );
    assert_eq!(count(&r), items, "no second item");
    assert_eq!(r.secret().as_deref(), Some("typed"));
}
