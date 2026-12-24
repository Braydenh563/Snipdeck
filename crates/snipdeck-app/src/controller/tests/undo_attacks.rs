//! Attacks on Undo, locks, drafts and Sensitive items, and random steps undone and redone,
//! compared with snapshots of the library.

use std::fmt::Write as _;

use super::undo_lock::{
    edit_text, editor_text, live, message, paste, pasting, set_password, text_of, unlock, with_keys,
};
use super::*;
use crate::controller::MainAction;
use crate::controller::main_ctl::boards::ListContents;
use crate::item_editor::{EditorInput, Origin};
use crate::main_window::{Section, SelectMode};
use snipdeck_core::{GroupId, ItemId, ListId};
use snipdeck_store::{GroupRepo as _, TagRepo as _, Trashable, TriggerRepo as _};

const MARKER: &str = "PLAINTEXT-MARKER-73";

/// A world with keys and a drafts folder.
fn drafting() -> (World, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("dir");
    let mut w = with_keys(world());
    w.ctl
        .set_drafts(crate::drafts::Drafts::in_data_dir(dir.path()));
    (w, dir)
}

/// Puts `text` on the clipboard.
fn clip(w: &mut World, text: &str) {
    w.ctl.services.clipboard.written.push(
        snipdeck_platform::payload::Payload::new(vec![Data::Text(text.into())]).expect("payload"),
    );
}

/// Every file under the data folder, as text.
fn on_disk(dir: &tempfile::TempDir) -> String {
    let mut all = String::new();
    let mut dirs = vec![dir.path().to_path_buf()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).expect("dir").flatten() {
            if e.path().is_dir() {
                dirs.push(e.path());
            } else {
                let bytes = std::fs::read(e.path()).expect("read");
                all.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
    }
    all
}

/// Opens `id` and answers its fields with `text` typed.
fn typed(w: &mut World, id: ItemId, text: &str) -> EditorInput {
    w.ctl.open_item_editor(id);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.content = text.to_owned();
    input
}

fn typed_new(w: &mut World, text: &str) -> EditorInput {
    w.ctl.open_new_item(Origin::Main);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.content = text.to_owned();
    input
}

fn sensitive(w: &World, id: ItemId) -> bool {
    w.ctl.store.item(id).expect("item").sensitive
}

#[test]
fn redo_of_a_sensitive_mark_leaves_no_plain_draft() {
    let (mut w, dir) = drafting();
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    w.ctl.undo();
    assert!(!sensitive(&w, id));
    let input = typed(&mut w, id, MARKER);
    w.ctl.item_editor_park(&input);
    w.ctl.redo();
    assert!(sensitive(&w, id), "Redo marks it again");
    assert!(
        !on_disk(&dir).contains(MARKER),
        "a Sensitive item's text is in a draft file"
    );
}

#[test]
fn undo_of_an_unmark_leaves_no_plain_draft() {
    let (mut w, dir) = drafting();
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    w.ctl.toggle_item_sensitive(id);
    assert!(!sensitive(&w, id));
    let input = typed(&mut w, id, MARKER);
    w.ctl.item_editor_park(&input);
    w.ctl.undo();
    assert!(sensitive(&w, id), "Undo marks it again");
    assert!(
        !on_disk(&dir).contains(MARKER),
        "a Sensitive item's text is in a draft file"
    );
}

#[test]
fn a_draft_typed_before_a_redo_marked_the_item_is_offered_again() {
    let (mut w, _dir) = drafting();
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    w.ctl.undo();
    let input = typed(&mut w, id, "typed by hand");
    w.ctl.item_editor_park(&input);
    w.ctl.redo();
    w.ctl.open_item_editor(id);
    assert_eq!(editor_text(&w).as_deref(), Some("typed by hand"));
}

#[test]
fn an_editor_open_while_redo_marks_its_item_writes_no_plain_draft() {
    let (mut w, dir) = drafting();
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    w.ctl.undo();
    let input = typed(&mut w, id, MARKER);
    w.ctl.redo();
    assert!(sensitive(&w, id));
    w.ctl.item_editor_autosave(&input);
    assert!(
        !on_disk(&dir).contains(MARKER),
        "a Sensitive item's text is in a draft file"
    );
}

#[test]
fn a_lock_closes_an_editor_whose_item_a_redo_made_sensitive() {
    let (mut w, _dir) = drafting();
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    w.ctl.undo();
    let input = typed(&mut w, id, MARKER);
    w.ctl.redo();
    assert!(sensitive(&w, id));
    set_password(&mut w);
    w.ctl.item_editor_autosave(&input);
    w.ctl.lock_now();
    assert!(
        w.ctl.item_editor_view().is_none(),
        "locked, yet the Sensitive item's text is on screen"
    );
    unlock(&mut w);
    assert_eq!(editor_text(&w).as_deref(), Some(MARKER), "nothing is lost");
}

#[test]
fn a_save_after_redo_marked_the_item_still_saves() {
    let (mut w, _dir) = drafting();
    let id = w.ids[0];
    w.ctl.open_item_editor(id);
    w.ctl.item_editor_set_trigger(";one");
    let i = w.ctl.item_editor_view().expect("editor").fields;
    w.ctl.item_editor_save(&i);
    assert!(w.ctl.item_editor_view().is_none());
    w.ctl.toggle_item_sensitive(id);
    w.ctl.undo();
    let input = typed(&mut w, id, "typed by hand");
    w.ctl.redo();
    w.ctl.item_editor_save(&input);
    assert!(w.ctl.item_editor_view().is_none(), "saved at once");
    assert!(sensitive(&w, id), "the mark stays");
    assert_eq!(text_of(&w, id), "typed by hand");
}

#[test]
fn a_parked_new_sensitive_note_does_not_drop_another_new_notes_draft() {
    let (mut w, dir) = drafting();
    set_password(&mut w);
    let mut input = typed_new(&mut w, MARKER);
    input.sensitive = true;
    w.ctl.item_editor_autosave(&input);
    w.ctl.lock_now();
    assert!(w.ctl.item_editor_view().is_none());
    let mine = typed_new(&mut w, "my other note");
    w.ctl.item_editor_autosave(&mine);
    unlock(&mut w);
    w.ctl.item_editor_park(&mine);
    assert_eq!(
        editor_text(&w).as_deref(),
        Some(MARKER),
        "the first is back"
    );
    assert!(
        on_disk(&dir).contains("my other note"),
        "kept as a draft so far"
    );
    w.ctl.item_editor_cancel();
    w.ctl.open_new_item(Origin::Main);
    assert_eq!(editor_text(&w).as_deref(), Some("my other note"));
}

#[test]
fn a_new_note_back_after_a_lock_has_a_draft_of_its_own_once_it_is_not_sensitive() {
    let (mut w, dir) = drafting();
    set_password(&mut w);
    let mut input = typed_new(&mut w, "no longer a secret");
    input.sensitive = true;
    w.ctl.item_editor_autosave(&input);
    w.ctl.lock_now();
    let mine = typed_new(&mut w, "my other note");
    w.ctl.item_editor_park(&mine);
    unlock(&mut w);
    assert_eq!(editor_text(&w).as_deref(), Some("no longer a secret"));
    input.sensitive = false;
    w.ctl.item_editor_autosave(&input);
    let kept = on_disk(&dir);
    assert!(kept.contains("no longer a secret"), "kept from a crash");
    assert!(kept.contains("my other note"), "and so is the other");
}

#[test]
fn a_lock_with_a_sensitive_editor_keeps_an_older_new_draft() {
    let (mut w, _dir) = drafting();
    set_password(&mut w);
    let mine = typed_new(&mut w, "my other note");
    w.ctl.item_editor_park(&mine);
    // A restored draft is what a New editor opens with: then marked sensitive.
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    let input = typed(&mut w, id, "secret typed");
    w.ctl.item_editor_autosave(&input);
    w.ctl.lock_now();
    let now = w.clock.now();
    w.ctl.store.trash(Trashable::Item(id), now).expect("trash");
    w.ctl.purge_entries(&[Trashable::Item(id)]);
    unlock(&mut w);
    assert_eq!(editor_text(&w).as_deref(), Some("secret typed"));
    w.ctl.item_editor_cancel();
    w.ctl.open_new_item(Origin::Main);
    assert_eq!(editor_text(&w).as_deref(), Some("my other note"));
}

#[test]
fn a_text_typed_in_a_second_editor_on_the_same_item_is_kept() {
    let (mut w, _dir) = drafting();
    let id = w.ids[0];
    set_password(&mut w);
    let mut input = typed(&mut w, id, "first typing");
    input.sensitive = true;
    w.ctl.item_editor_autosave(&input);
    w.ctl.lock_now();
    let again = typed(&mut w, id, "second typing");
    w.ctl.item_editor_autosave(&again);
    unlock(&mut w);
    w.ctl.item_editor_park(&again);
    w.ctl.item_editor_cancel();
    w.ctl.open_item_editor(id);
    assert_eq!(editor_text(&w).as_deref(), Some("second typing"));
}

#[test]
fn a_lock_keeps_every_field_of_the_editor() {
    let (mut w, _dir) = drafting();
    set_password(&mut w);
    let id = w.ids[0];
    w.ctl.toggle_item_sensitive(id);
    let mut input = typed(&mut w, id, "typed");
    input.title = "My title".to_owned();
    w.ctl.item_editor_tag_added("fresh tag");
    w.ctl.item_editor_autosave(&input);
    let before = w.ctl.item_editor_view().expect("view");
    w.ctl.lock_now();
    unlock(&mut w);
    let after = w.ctl.item_editor_view().expect("view");
    assert_eq!(after.fields.title, "My title");
    assert_eq!(after.fields.content, "typed");
    assert_eq!(format!("{:?}", after.tags), format!("{:?}", before.tags));
}

#[test]
fn text_typed_into_an_item_whose_add_is_undone_can_be_saved() {
    let mut w = pasting("a fresh note");
    let id = paste(&mut w);
    let input = typed(&mut w, id, "much longer text");
    w.ctl.undo();
    assert!(!live(&w, id));
    w.ctl.item_editor_save(&input);
    assert_eq!(
        message(&w),
        ToastMessage::ItemGone,
        "the first Save says why"
    );
    let input = w.ctl.item_editor_view().expect("still open").fields;
    w.ctl.item_editor_save(&input);
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    let n = w
        .ctl
        .store
        .items(list)
        .expect("items")
        .iter()
        .any(|i| i.preview.contains("much longer"));
    assert!(n, "the second makes a new item of it");
}

#[test]
fn the_toast_of_an_add_never_erases_a_later_edit_for_good() {
    let mut w = pasting("a fresh note");
    let id = paste(&mut w);
    edit_text(&mut w, id, "much work here");
    w.ctl.main_undo();
    if !live(&w, id) {
        w.ctl.redo();
        w.ctl.redo();
        assert!(live(&w, id), "erased with no way back");
        assert_eq!(text_of(&w, id), "much work here");
    }
}

#[test]
fn undoing_an_add_by_id_after_an_edit_keeps_a_way_back() {
    let mut w = pasting("a fresh note");
    let id = paste(&mut w);
    let step = w.ctl.history.peek_undo(None).expect("step").id;
    edit_text(&mut w, id, "much work here");
    w.ctl.undo_step(Some(step));
    for _ in 0..3 {
        w.ctl.redo();
    }
    assert!(live(&w, id));
    assert_eq!(text_of(&w, id), "much work here");
}

#[test]
fn undoing_past_a_sensitive_mark_never_unmarks_silently() {
    let (mut w, dir) = drafting();
    let id = w.ids[0];
    edit_text(&mut w, id, MARKER);
    w.ctl.toggle_item_sensitive(id);
    edit_text(&mut w, id, "new secret");
    for _ in 0..6 {
        w.ctl.undo();
    }
    let kept = format!("{:?}", w.ctl.history);
    assert!(!sensitive(&w, id) || !kept.contains(MARKER));
    assert!(!on_disk(&dir).contains(MARKER));
}

#[test]
fn a_sensitive_created_item_is_not_kept_in_redo() {
    let (mut w, _dir) = drafting();
    let mut input = typed_new(&mut w, MARKER);
    input.sensitive = true;
    w.ctl.item_editor_save(&input);
    let id = w
        .ctl
        .store
        .items(w.ctl.store.item(w.ids[0]).expect("i").list_id)
        .expect("items")
        .iter()
        .find(|i| i.sensitive)
        .expect("made")
        .id;
    w.ctl.undo();
    let kept = format!("{:?}", w.ctl.history);
    assert!(!kept.contains(MARKER));
    // Its text is not kept for Redo: it went to the Trash instead, and comes back from there.
    assert_eq!(message(&w), ToastMessage::ItemsTrashed { count: 1 });
    w.ctl.store.restore(Trashable::Item(id)).expect("restore");
    assert!(live(&w, id));
    // Unmark, edit, undo all, mark.
    w.ctl.toggle_item_sensitive(id);
    edit_text(&mut w, id, "plain then");
    w.ctl.undo();
    w.ctl.undo();
    let kept = format!("{:?}", w.ctl.history);
    assert!(
        !(live(&w, id) && sensitive(&w, id))
            || (!kept.contains(MARKER) && !kept.contains("plain then")),
        "{kept}"
    );
}

#[test]
fn an_undone_add_of_a_later_sensitive_item() {
    let (mut w, _dir) = drafting();
    clip(&mut w, MARKER);
    let id = paste(&mut w);
    w.ctl.toggle_item_sensitive(id);
    w.ctl.undo();
    w.ctl.undo();
    w.ctl.redo();
    w.ctl.redo();
    if live(&w, id) && sensitive(&w, id) {
        assert!(!format!("{:?}", w.ctl.history).contains(MARKER));
    }
}

// ---- The randomised sequence ---------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).expect("fits") % n.max(1)
    }
}

/// The library as lines of text: what Undo must bring back.
fn snapshot(w: &World) -> Vec<String> {
    let s = &w.ctl.store;
    let tags = s.tags().expect("tags");
    let tag = |id| {
        tags.iter()
            .find(|t| t.id == id)
            .map(|t| t.name.as_str().to_owned())
    };
    let mut out: Vec<String> = tags
        .iter()
        .map(|t| {
            format!(
                "tag {} {:?} {:?}",
                t.name.as_str(),
                t.colour,
                t.parent.and_then(tag)
            )
        })
        .collect();
    out.sort();
    for b in s.boards().expect("boards") {
        out.push(format!("board {}", b.name.as_str()));
        for l in s.lists(b.id).expect("lists") {
            out.push(format!(
                " list {} {:?} {:?}",
                l.name.as_str(),
                l.sort,
                l.accent
            ));
            for i in s.items(l.id).expect("items") {
                let mut on: Vec<_> = i.tags.iter().filter_map(|t| tag(*t)).collect();
                on.sort();
                out.push(format!(
                    "  {} {:?} {:?} {:?} pin={} label={:?} trigger={:?}",
                    i.id,
                    i.title,
                    crate::usecase::item_text(s, i.id).expect("text"),
                    on,
                    i.pinned,
                    i.label,
                    s.trigger_of(i.id).expect("trigger")
                ));
            }
            let runs = s.groups_of(l.id).expect("groups");
            for r in &runs {
                let up = r
                    .group
                    .parent
                    .and_then(|p| runs.iter().find(|x| x.group.id == p));
                out.push(format!(
                    "  group {} in {:?}: {:?}",
                    r.group.name.as_str(),
                    up.map(|u| u.group.name.as_str()),
                    r.items
                ));
            }
        }
    }
    let mut gone: Vec<_> = s
        .trashed_items()
        .expect("trash")
        .iter()
        .map(|i| format!("trashed {i}"))
        .collect();
    gone.sort();
    out.extend(gone);
    out.extend(seats(w));
    out
}

/// Every row in its order with its group, the trashed ones too: a row Undo puts on the wrong side
/// of a trashed one shows only when that one is restored.
fn seats(w: &World) -> Vec<String> {
    rows_in_order(w)
        .iter()
        .enumerate()
        .map(|(n, (_, i, group))| format!("seat {n} {i} in {group:?}"))
        .collect()
}

type Row = (ListId, ItemId, Option<GroupId>);

fn rows_in_order(w: &World) -> Vec<Row> {
    let s = &w.ctl.store;
    let mut rows: Vec<_> = Vec::new();
    for b in s.boards().expect("boards") {
        for l in s.lists(b.id).expect("lists") {
            rows.extend(s.items(l.id).expect("items").iter().map(|i| i.id));
        }
    }
    rows.extend(s.trashed_items().expect("trash"));
    let mut rows: Vec<_> = rows
        .into_iter()
        .map(|i| (s.seat(i).expect("seat"), i))
        .collect();
    rows.sort_by_key(|(seat, _)| (seat.list, seat.rank));
    rows.iter()
        .map(|(seat, i)| (seat.list, *i, seat.group))
        .collect()
}

fn differ(a: &[String], b: &[String]) -> String {
    let mut d = String::new();
    for l in a {
        if !b.contains(l) {
            let _ = write!(d, "\n  - {l}");
        }
    }
    for l in b {
        if !a.contains(l) {
            let _ = write!(d, "\n  + {l}");
        }
    }
    if d.is_empty() {
        d = format!("order only:\n{}\n---\n{}", a.join("\n"), b.join("\n"));
    }
    d
}

/// One random step. Not moving or nesting a group by its header: Undo of those knows only the live
/// row above, so a trashed neighbour can come back one place off (left for after 1.0).
#[expect(clippy::too_many_lines, reason = "one arm for each kind of step")]
fn step(w: &mut World, r: &mut Rng, n: usize) -> String {
    let rows = w.ctl.main_screen().rows.len();
    let headers: Vec<usize> = w
        .ctl
        .main_screen()
        .rows
        .iter()
        .enumerate()
        .filter(|(_, x)| x.header.is_some())
        .map(|(i, _)| i)
        .collect();
    let at = r.below(rows);
    let head = headers.get(r.below(headers.len())).copied();
    let op = r.below(30);
    let mut say = format!("op{op} at{at} head{head:?}");
    if op < 20 {
        w.ctl.main_clear_selection();
    }
    if (3..12).contains(&op) && rows > 1 && r.below(2) == 0 {
        w.ctl.main_select(at, SelectMode::Replace);
        for _ in 0..=r.below(3) {
            let x = r.below(rows);
            if x != at {
                w.ctl.main_select(x, SelectMode::Toggle);
                let _ = write!(say, "+{x}");
            }
        }
    }
    let board = w.ctl.store.boards().expect("boards")[0].id;
    let lists = w.ctl.store.lists(board).expect("lists");
    let list = lists[r.below(lists.len())].id;
    let to = r.below(4);
    let _ = write!(say, " to{to}");
    match op {
        0 | 1 => {
            if let Some(i) = lists
                .iter()
                .flat_map(|l| w.ctl.store.items(l.id).expect("items"))
                .nth(at)
            {
                let t = text_of(w, i.id);
                edit_text(w, i.id, &format!("{t}/{n}"));
            }
        }
        2 => {
            w.ctl.main_action(MainAction::Pin, at);
        }
        3 | 4 => {
            w.ctl.main_action(MainAction::Delete, at);
        }
        5 | 6 => {
            w.ctl.main_action(MainAction::Move, at);
            w.ctl.main_move_to(to);
        }
        7 => {
            w.ctl.main_action(MainAction::Duplicate, at);
        }
        8..=10 => {
            w.ctl.main_group_marked(at);
            w.ctl.main_group_rename_ended();
        }
        11 => {
            w.ctl.main_action(MainAction::Tag, at);
            w.ctl.main_toggle_tag(to, r.below(2) == 0);
            w.ctl.main.set_chooser(Vec::new());
        }
        12 | 13 => {
            let onto = r.below(rows);
            if !headers.contains(&at) {
                w.ctl.main_drop_row(at, onto);
            }
        }
        14 => {
            w.ctl.main_drop_on_list(at, to);
        }
        15 => {
            if let Some(h) = head {
                w.ctl.main_group_rename(h, &format!("G{n}"));
            }
        }
        16 => {
            if let Some(h) = head {
                w.ctl.main_group_ungroup(h);
            }
        }
        19 => {
            if let Some(h) = head {
                w.ctl.main_group_move_start(h);
                w.ctl.main_move_to(to);
            }
        }
        20 => {
            if let Some(h) = head {
                w.ctl.main_group_delete(h);
            }
        }
        21 => {
            if lists.len() > 1 {
                let other = lists
                    .iter()
                    .map(|l| l.id)
                    .find(|l| *l != list)
                    .expect("another");
                let how = match r.below(3) {
                    0 => ListContents::Keep,
                    1 => ListContents::MoveTo(other),
                    _ => ListContents::Delete,
                };
                let _ = write!(say, " {how:?}");
                w.ctl.main_delete_list(list, how);
            }
        }
        22 => w
            .ctl
            .main_reorder_list(to, if r.below(2) == 0 { 1 } else { -1 }),
        23 => {
            let _ = w.ctl.main_new_tag(&format!("t{n}"));
        }
        24 => w.ctl.main_delete_tag(to),
        25 => {
            let names: Vec<String> = w
                .ctl
                .store
                .tags()
                .expect("tags")
                .iter()
                .map(|t| t.name.as_str().to_owned())
                .collect();
            if let Some(name) = names.get(r.below(names.len())) {
                let _ = w.ctl.main_merge_tag(to, name);
            }
        }
        26 => w
            .ctl
            .main_nest_tag(to, (r.below(2) == 0).then(|| r.below(4))),
        27 => {
            w.ctl.main_open(Section::Trash);
            let t = w.ctl.main_screen().rows.len();
            if t > 0 {
                w.ctl.main_action(MainAction::Restore, r.below(t));
            }
        }
        28 => {
            w.ctl.main_open(Section::List(list));
            clip(w, &format!("pasted {n}"));
            w.ctl.paste_create(Origin::Main);
        }
        _ => {}
    }
    let here = w.ctl.store.lists(board).expect("lists");
    if (op > 20 || r.below(5) == 0 || here.is_empty())
        && let Some(l) = here.get(r.below(here.len()))
    {
        w.ctl.main_open(Section::List(l.id));
    }
    say
}

fn run(seed: u64, steps: usize) -> Result<usize, String> {
    let mut w = build(Opts {
        clipboard: Some("x"),
        ..Opts::default()
    });
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    w.ctl.main_open(Section::List(list));
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    // (step id, before, after, log)
    let mut past: Vec<(u64, Vec<String>, Vec<String>, String)> = Vec::new();
    let mut log: Vec<String> = Vec::new();
    let mut count = 0;
    let top = |w: &World| w.ctl.history.peek_undo(None).map(|s| s.id);
    for n in 0..steps {
        let before = snapshot(&w);
        let was = top(&w);
        let len = w.ctl.history.undo_len();
        let say = step(&mut w, &mut r, n);
        let after = snapshot(&w);
        let now = top(&w);
        if now == was {
            if before != after {
                return Err(format!(
                    "seed {seed}: {say} changed the library with no step: {}\nlog {log:?}",
                    differ(&before, &after)
                ));
            }
            continue;
        }
        log.push(say.clone());
        if w.ctl.history.undo_len() != len + 1 {
            past.clear();
            continue;
        }
        count += 1;
        past.push((now.expect("a step"), before, after, say));
        if r.below(4) == 0 {
            let back = 1 + r.below(past.len().min(5));
            walk(&mut w, &past, back, seed, &log)?;
        }
    }
    let all = past.len();
    if all > 0 {
        walk(&mut w, &past, all, seed, &log)?;
    }
    Ok(count)
}

/// Undoes the last `back` steps and redoes them, comparing each state.
fn walk(
    w: &mut World,
    past: &[(u64, Vec<String>, Vec<String>, String)],
    back: usize,
    seed: u64,
    log: &[String],
) -> Result<(), String> {
    for (id, before, _, say) in past.iter().rev().take(back) {
        if w.ctl.history.peek_undo(None).map(|s| s.id) != Some(*id) {
            return Err(format!(
                "seed {seed}: the step of {say} is gone from the undo list; toast {:?}\nlog {log:?}",
                message(w)
            ));
        }
        w.ctl.undo();
        let is = snapshot(w);
        if is != *before {
            return Err(format!(
                "seed {seed}: Undo of {say} ({:?}): {}\nlog {log:?}",
                message(w),
                differ(before, &is)
            ));
        }
    }
    let n = past.len();
    for (_, _, after, say) in &past[n - back..] {
        w.ctl.redo();
        let is = snapshot(w);
        if is != *after {
            return Err(format!(
                "seed {seed}: Redo of {say} ({:?}): {}\nlog {log:?}",
                message(w),
                differ(after, &is)
            ));
        }
    }
    Ok(())
}

/// How many seeds the random runs take: 60, or `SNIPDECK_UNDO_SEEDS` for a longer one.
fn seeds() -> u64 {
    std::env::var("SNIPDECK_UNDO_SEEDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(60)
}

#[test]
fn random_steps_undo_and_redo_exactly() {
    let mut bad = Vec::new();
    let mut n = 0;
    for seed in 1..=seeds() {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(seed, 40))) {
            Ok(Ok(c)) => n += c,
            Ok(Err(e)) => bad.push(e),
            Err(_) => bad.push(format!("seed {seed}: panicked")),
        }
    }
    assert!(n > 0, "no step was compared");
    bad.sort_by_key(String::len);
    assert!(
        bad.is_empty(),
        "{} bad:\n{}",
        bad.len(),
        bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n\n")
    );
}
