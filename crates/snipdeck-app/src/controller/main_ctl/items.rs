//! Item actions and the Trash with its Undo.

use crate::history::{Action, Change, Membership, Record};
use snipdeck_core::template::{
    learn::{MAX_BYTES, Refusal, Words, learn},
    transform::Transform,
};
use snipdeck_core::{Item, ItemId, ItemKind, ListId, Name, Placement, Tag, TagId};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_store::{GroupRepo, ItemRepo, TagRepo, TrashRepo, Trashable};

use super::super::editor_ctl::open_failed;
use super::super::history_ctl::{erase, item_targets, move_recorded, update_recorded};
use super::super::{
    Controller, Library, Toast, ToastKind, ToastMessage, UseResult, change_failed, delete_failed,
    failed, success,
};
use super::{Asked, Confirm, MainAction, TagRenameError, neutral_toast};
use crate::{
    host::ClipboardText,
    main_window::{Key, NameError, Section},
    toast::NoTemplate,
};

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    // ---- Item actions --------------------------------------------------------------------------

    /// The window is asking before it deletes: what row `index` stands for is kept, so the answer acts on it even when
    /// the rows changed under the question.
    pub fn main_confirm_asked(&mut self, about: Confirm, index: usize) {
        self.main_asked = match about {
            Confirm::DeleteList => self.main.lists().get(index).map(|l| Asked::List(l.id)),
            Confirm::DeleteTag => self.main.tags().get(index).map(|t| Asked::Tag(t.id)),
            Confirm::DeleteForever => Some(Asked::Entries(self.main.targets(index))),
        };
    }

    /// The window's question about row `index` was answered yes. `delete_items` is the list dialog's switch.
    /// Acts on what [`Self::main_confirm_asked`] kept, or on the row when nothing was asked.
    pub fn main_confirmed(&mut self, about: Confirm, index: usize, delete_items: bool) {
        self.main_fresh();
        match (about, self.main_asked.take()) {
            (Confirm::DeleteList, Some(Asked::List(id))) => {
                self.main_delete_list_by(id, delete_items);
            }
            (Confirm::DeleteList, _) => self.main_delete_list_at(index, delete_items),
            (Confirm::DeleteTag, Some(Asked::Tag(id))) => self.main_delete_tag_by(id),
            (Confirm::DeleteTag, _) => self.main_delete_tag(index),
            (Confirm::DeleteForever, Some(Asked::Entries(entries))) => {
                if !entries.is_empty() {
                    self.delete_forever(&entries);
                }
            }
            (Confirm::DeleteForever, _) => {
                self.main_action(MainAction::DeleteForever, index);
            }
        }
    }

    /// Runs `action` on the selection (when more than one row is selected) or on row `index`.
    pub fn main_action(&mut self, action: MainAction, index: usize) -> Option<UseResult> {
        self.main_fresh();
        let targets = self.main.targets(index);
        if targets.is_empty() {
            return None;
        }
        let items: Vec<ItemId> = targets
            .iter()
            .filter_map(|k| match k {
                Key::Item(id) => Some(*id),
                _ => None,
            })
            .collect();
        // A use pastes one item: the row it was asked on (the cursor row for Enter), even when
        // several rows are selected (audit3 main 10).
        let one = match self.main.keys().get(index) {
            Some(Key::Item(id)) if items.contains(id) => Some(*id),
            _ => items.first().copied(),
        };
        match action {
            MainAction::Use => {
                return Some(self.use_item(one?, snipdeck_core::UseMode::Paste));
            }
            MainAction::UsePlain => {
                return Some(self.use_item(one?, snipdeck_core::UseMode::PastePlain));
            }
            // Every selected row, joined as `copy_items` does for Ctrl+C and the Panel's bulk bar.
            MainAction::Copy => return self.copy_items(&items),
            MainAction::Edit => {
                if let Some(id) = items.first() {
                    self.open_item_editor(*id);
                }
            }
            MainAction::OpenLink => {
                if let Some(id) = items.first() {
                    self.open_link(*id);
                }
            }
            MainAction::Pin => self.pin(&items),
            MainAction::Stack => self.add_to_stack(&items),
            MainAction::Duplicate => self.duplicate(&items),
            MainAction::MakeTemplate => self.make_template(&items),
            MainAction::Move | MainAction::Tag | MainAction::PasteAs => {
                self.group_move.clear();
                self.main.set_chooser(targets);
            }
            MainAction::Delete => self.trash_items(&items),
            MainAction::Restore => self.restore(&targets),
            MainAction::DeleteForever => self.delete_forever(&targets),
        }
        None
    }

    /// The *Paste as…* chooser picked choice `index` (in the order of [`Transform::ALL`]): the
    /// item it was opened for is pasted through it, as plain text with the caret at the end.
    pub fn main_paste_as(&mut self, index: usize) -> Option<UseResult> {
        self.main_fresh();
        let id = self.main.chooser().iter().find_map(|k| match k {
            Key::Item(id) => Some(*id),
            _ => None,
        });
        self.main.set_chooser(Vec::new());
        let transform = Transform::ALL.get(index).copied()?;
        Some(self.use_item_as(id?, transform))
    }

    /// Ctrl+C on the Main list: the selection (when more than one row is selected) or row
    /// `index`, copied by `copy_items`.
    pub fn main_copy_selection(&mut self, index: usize) -> Option<UseResult> {
        self.main_fresh();
        let ids: Vec<ItemId> = self
            .main
            .targets(index)
            .iter()
            .filter_map(|k| match k {
                Key::Item(id) => Some(*id),
                _ => None,
            })
            .collect();
        if ids.is_empty() {
            return None;
        }
        self.copy_items(&ids)
    }

    /// Opens Link item `id` in the system's handler. Only `link_open::ALLOWED_SCHEMES` are opened,
    /// whatever the item holds; anything else (or an address the system cannot open) is a toast.
    fn open_link(&mut self, id: ItemId) {
        let is_link = self
            .main
            .item(id)
            .is_some_and(|i| i.kind == snipdeck_core::ItemKind::Link);
        if !is_link {
            return;
        }
        let text = crate::usecase::item_text(&self.store, id).ok().flatten();
        let opened = match (&text, self.editor_env.link_opener.clone()) {
            (Some(text), Some(opener)) => {
                crate::link_open::open_with(text, |target| opener(target)).is_ok()
            }
            _ => false,
        };
        if !opened {
            self.show_toast(Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::LinkNotOpened,
            });
        }
    }

    pub(in crate::controller) fn pin(&mut self, items: &[ItemId]) {
        let now = self.clock.now();
        let pin = !items
            .iter()
            .all(|id| self.main.item(*id).is_some_and(|i| i.pinned));
        let mut changes = Vec::new();
        let done = self.store.atomically(|b| {
            changes.clear();
            for id in items {
                let before = b.item(*id)?;
                let mut item = before.clone();
                item.pinned = pin;
                item.updated_at = now;
                update_recorded(b, &before, &item, &mut changes)?;
            }
            Ok(())
        });
        if done.is_ok() {
            self.record_step(Action::Pin, changes);
        }
        self.finish(
            &done,
            Some(success(ToastMessage::Pinned {
                on: pin,
                count: items.len(),
            })),
        );
    }

    /// Each item again, directly after itself: same title, content, tags and flags; pinned off and
    /// use history cleared, like a new item.
    /// A sensitive item behind a locked library is not copied: the unlock window is asked for and
    /// the toast says why nothing was done, like a copy of the whole library.
    pub(in super::super) fn duplicate(&mut self, items: &[ItemId]) {
        let now = self.clock.now();
        let locked = self.library_locked();
        let mut made = Vec::new();
        let format = self.copy_title.clone();
        let copy_title = |title: &str| crate::starter::copy_title(&format, title);
        let done = self.store.atomically(|b| {
            made.clear();
            for id in items {
                let original = b.item(*id)?;
                if locked && original.sensitive {
                    return Err(snipdeck_store::Error::EncryptionLocked);
                }
                let formats = b.formats(*id)?;
                let mut copy = Item::new(
                    original.list_id,
                    copy_title(&original.title),
                    original.kind,
                    now,
                );
                copy.preview = original.preview;
                copy.tags = original.tags;
                copy.sensitive = original.sensitive;
                copy.always_plain = original.always_plain;
                copy.label = original.label;
                copy.source_app = original.source_app;
                b.insert_item(&copy, &formats, Placement::After(*id))?;
                made.push(copy.id);
            }
            Ok(())
        });
        if done.is_ok() && !made.is_empty() {
            self.record_step(Action::Duplicate, vec![Change::Create(item_targets(&made))]);
        }
        if matches!(done, Err(snipdeck_store::Error::EncryptionLocked)) {
            self.request_unlock();
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::UnlockFirst,
            });
            return;
        }
        self.finish(
            &done,
            (!made.is_empty()).then(|| success(ToastMessage::Duplicated)),
        );
        // The cursor moves to the copy, so Enter or F2 acts on it.
        if let Some(copy) = made.first() {
            self.main_fresh();
            self.follow_moved_row(*copy);
        }
    }

    /// "Make a template from these…": what the texts of `items` share becomes the text of one new
    /// template and what differs becomes its blanks ([`learn`]). It opens in the editor, so it is
    /// read and named before anything is saved, and the items stay as they are. From a sensitive
    /// item it comes out sensitive.
    fn make_template(&mut self, items: &[ItemId]) {
        let refuse = |why| neutral_toast(ToastMessage::NoTemplate(why));
        if self.raise_item_editor() {
            self.show_toast(refuse(NoTemplate::EditorOpen));
            return;
        }
        let made = match self.texts_of(items) {
            Ok((texts, sensitive, list)) => {
                let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
                let words = Words {
                    name: &self.starter.blank_name,
                    date: &self.starter.blank_date,
                    blank: &self.starter.blank,
                };
                let locale = crate::usecase::template_locale(&self.settings.language);
                learn(&texts, &words, locale)
                    .map(|learned| (learned, sensitive, list))
                    .map_err(|why| {
                        refuse(match why {
                            Refusal::TooFew => NoTemplate::NotText,
                            Refusal::Same => NoTemplate::Same,
                            Refusal::TooDifferent => NoTemplate::TooDifferent,
                            Refusal::TooLong => NoTemplate::TooLong,
                        })
                    })
            }
            Err(toast) => Err(toast),
        };
        match made {
            Ok((made, sensitive, list)) => {
                self.open_learned_template(list, &made.text, &made.title, sensitive);
            }
            Err(toast) => self.show_toast(toast),
        }
    }

    /// The texts of `items`, whether one of them is sensitive, and the list of the first; else the
    /// toast that says why they cannot be read together.
    fn texts_of(&mut self, items: &[ItemId]) -> Result<(Vec<String>, bool, ListId), Toast> {
        let refuse = |why| neutral_toast(ToastMessage::NoTemplate(why));
        let mut sensitive = false;
        let mut list = None;
        for id in items {
            let item = self.store.item(*id).map_err(|e| open_failed(&e))?;
            if !matches!(item.kind, ItemKind::Text | ItemKind::Code | ItemKind::Link) {
                return Err(refuse(NoTemplate::NotText));
            }
            sensitive |= item.sensitive;
            list.get_or_insert(item.list_id);
        }
        let list = list.ok_or_else(|| refuse(NoTemplate::NotText))?;
        if sensitive {
            // Reading decrypts the text: the key first.
            self.ensure_key(false).map_err(|e| open_failed(&e))?;
            self.note_activity();
        }
        let mut texts = Vec::with_capacity(items.len());
        let mut bytes = 0;
        for id in items {
            let text = match crate::usecase::item_text(&self.store, *id) {
                Ok(Some(text)) if !text.trim().is_empty() => text,
                Ok(_) => return Err(refuse(NoTemplate::NotText)),
                Err(crate::usecase::UseError::Store(e)) => return Err(open_failed(&e)),
                Err(_) => {
                    return Err(Toast {
                        kind: ToastKind::Danger,
                        message: ToastMessage::NotOpened,
                    });
                }
            };
            bytes += text.len();
            if bytes > MAX_BYTES {
                return Err(refuse(NoTemplate::TooLong));
            }
            texts.push(text);
        }
        Ok((texts, sensitive, list))
    }

    pub(in super::super) fn trash_items(&mut self, items: &[ItemId]) {
        self.trash_items_with(items, |count| ToastMessage::ItemsTrashed { count });
    }

    /// Moves `items` to the Trash as one step; the Undo toast says `message(count)`.
    pub(in super::super) fn trash_items_with(
        &mut self,
        items: &[ItemId],
        message: impl FnOnce(usize) -> ToastMessage,
    ) {
        if items.is_empty() {
            return;
        }
        let now = self.clock.now();
        let done = self
            .index_cache
            .remove_items(&mut self.store, items, |store| {
                store.atomically(|b| {
                    for id in items {
                        b.trash(Trashable::Item(*id), now)?;
                    }
                    Ok(())
                })
            });
        if done.is_ok() {
            // One row deleted from under the highlight: the row that moved up takes it. A bulk delete leaves none.
            let highlighted = items.len() == 1 && self.main.highlights(items);
            let step = self.record_step(Action::Delete, vec![Change::Trash(item_targets(items))]);
            self.show_undo_toast(
                Toast {
                    kind: ToastKind::Neutral,
                    message: message(items.len()),
                },
                step,
            );
            self.library_changed();
            if highlighted {
                self.main_fresh();
                self.main.highlight_cursor();
            }
        } else {
            self.show_toast(failed());
        }
    }

    /// Brings `targets` back from the Trash, as a step Undo can put back.
    pub(super) fn restore(&mut self, targets: &[Key]) {
        let entries: Vec<Trashable> = targets.iter().filter_map(|k| k.trashable()).collect();
        // A restored list takes back the items its delete handed to another list, the ones still
        // there: what is left of each list's record is (back, total).
        let mut changes = Vec::new();
        let mut kept: Vec<(usize, usize)> = Vec::new();
        // Everything that came back: a picked item inside a trashed list or board brings the
        // parents with it, and Undo has to put those back too (M3).
        let mut revived: Vec<Trashable> = Vec::new();
        let done = self.store.atomically(|b| {
            for entry in &entries {
                for record in b.restore_reporting(*entry)? {
                    if !revived.contains(&record) {
                        revived.push(record);
                    }
                }
                if let Trashable::List(list) = entry {
                    let record = b.list_kept_items(*list)?;
                    let mut back = 0;
                    for (item, kept_in) in &record {
                        if b.item(*item).is_ok_and(|i| i.list_id == *kept_in) {
                            move_recorded(b, *item, *list, Placement::Last, &mut changes)?;
                            back += 1;
                        }
                    }
                    kept.push((back, record.len()));
                    // Spent: a later delete writes its own, never this one again.
                    b.keep_list_items(*list, *list, &[])?;
                }
            }
            Ok(())
        });
        if done.is_ok() {
            let count = entries.len();
            // One list back: say how many of its items came with it, or (a list deleted before
            // that was recorded) where they stayed.
            let message = match (entries.as_slice(), kept.as_slice()) {
                ([Trashable::List(id)], recorded) => self.store.list(*id).ok().map(|list| {
                    let name = list.name.as_str().to_owned();
                    if let Some(&(back, total)) = recorded.first().filter(|(_, total)| *total > 0) {
                        return ToastMessage::ListRestoredItems { name, back, total };
                    }
                    let kept_by = self
                        .history
                        .list_kept_by(*id)
                        .and_then(|k| self.store.list(k).ok())
                        .map(|k| k.name.as_str().to_owned());
                    ToastMessage::ListRestored { name, kept_by }
                }),
                ([Trashable::Board(id)], _) => {
                    self.store
                        .board(*id)
                        .ok()
                        .map(|board| ToastMessage::BoardRestored {
                            name: board.name.as_str().to_owned(),
                        })
                }
                _ => None,
            }
            .unwrap_or_else(|| self.restored_message(count, &entries, &revived));
            // Trashed again in this order (items, lists, boards): a list of a trashed board
            // cannot be trashed.
            revived.sort_by_key(|t| match t {
                Trashable::Item(_) => 0,
                Trashable::List(_) => 1,
                Trashable::Board(_) => 2,
            });
            changes.insert(0, Change::Restore(revived));
            let step = self.record_step(Action::Restore, changes);
            self.show_undo_toast(
                Toast {
                    kind: ToastKind::Success,
                    message,
                },
                step,
            );
            self.library_changed();
        } else {
            self.show_toast(failed());
            self.refresh_logged("a failed restore");
        }
    }

    /// "Restored 2 items", or, when a picked item brought its trashed board or list back with it
    /// (the item cannot be live inside a trashed parent), the same naming that container.
    fn restored_message(
        &self,
        count: usize,
        picked: &[Trashable],
        revived: &[Trashable],
    ) -> ToastMessage {
        let board = revived.iter().find_map(|t| match t {
            Trashable::Board(id) if !picked.contains(t) => self
                .store
                .board(*id)
                .ok()
                .map(|b| b.name.as_str().to_owned()),
            _ => None,
        });
        let list = || {
            revived.iter().find_map(|t| match t {
                Trashable::List(id) if !picked.contains(t) => self
                    .store
                    .list(*id)
                    .ok()
                    .map(|l| l.name.as_str().to_owned()),
                _ => None,
            })
        };
        match board {
            Some(name) => ToastMessage::RestoredWith {
                count,
                name,
                board: true,
            },
            None => list().map_or(ToastMessage::Restored { count }, |name| {
                ToastMessage::RestoredWith {
                    count,
                    name,
                    board: false,
                }
            }),
        }
    }

    pub(super) fn delete_forever(&mut self, targets: &[Key]) {
        let entries: Vec<Trashable> = targets.iter().filter_map(|k| k.trashable()).collect();
        self.purge_entries(&entries);
    }

    /// Removes `entries` from the Trash for good. The history forgets only the steps that needed
    /// them; the rest stays.
    pub(in crate::controller) fn purge_entries(&mut self, entries: &[Trashable]) {
        // Items, then lists, then boards: purging a board takes its items with it, so an item
        // of it that is listed on its own must go first (M2).
        let mut ordered = entries.to_vec();
        ordered.sort_by_key(|t| match t {
            Trashable::Item(_) => 0,
            Trashable::List(_) => 1,
            Trashable::Board(_) => 2,
        });
        let done = self.store.atomically(|b| {
            for entry in &ordered {
                b.purge_entry(*entry)?;
            }
            Ok(())
        });
        match done {
            Ok(()) => {
                self.prune_history();
                self.show_toast(neutral_toast(ToastMessage::DeletedForever {
                    count: entries.len(),
                }));
                self.library_changed();
            }
            // Nothing was removed (one transaction); the toast says so and names why.
            Err(e) => {
                self.show_toast(delete_failed(&e));
                self.refresh_logged("a failed delete");
            }
        }
    }

    /// Ends an action: a failure is a toast; a success shows `confirmation` (if any) and then
    /// reads the library again, so a refresh that fails has the last word.
    pub(super) fn finish(
        &mut self,
        done: &snipdeck_store::Result<()>,
        confirmation: Option<Toast>,
    ) {
        match done {
            Ok(()) => {
                if let Some(toast) = confirmation {
                    self.show_toast(toast);
                }
                self.library_changed();
            }
            Err(e) => self.show_toast(change_failed(e)),
        }
    }

    /// The *Move to list* chooser picked list `index`: the rows it was opened for go to its end.
    pub fn main_move_to(&mut self, index: usize) {
        self.main_fresh();
        let Some(target) = self.main.move_targets().into_iter().nth(index) else {
            return;
        };
        let (list, name) = (target.list, target.label);
        let carried = std::mem::take(&mut self.group_move);
        let items: Vec<ItemId> = self
            .main
            .chooser()
            .iter()
            .filter_map(|k| match k {
                Key::Item(id) => Some(*id),
                _ => None,
            })
            .collect();
        if items.is_empty() {
            return;
        }
        // Each item's group now, recorded first so Undo (which runs the steps backwards) puts the
        // membership back last, whatever the moves did to it.
        let regroups: Vec<Change> = items
            .iter()
            .filter_map(|id| {
                let from = self.store.item(*id).ok()?.list_id;
                let runs = self.store.groups_of(from).ok()?;
                let run = runs.iter().find(|r| r.items.contains(id))?;
                Some(Change::Regroup {
                    item: *id,
                    group: Membership::of(&runs, run.group.id),
                })
            })
            .collect();
        let mut changes = Vec::new();
        let done = self.store.atomically(|b| {
            changes.clear();
            changes.extend(regroups.iter().cloned());
            for id in &items {
                move_recorded(b, *id, list, Placement::Last, &mut changes)?;
            }
            // A moved group stays a group, with the groups nested in it: made again in the new
            // list with the same names, folds and colours. The outermost holds every item, each
            // nested one its own.
            let mut made: Vec<(snipdeck_core::GroupId, snipdeck_core::GroupId)> = Vec::new();
            for old in &carried {
                let mut group = snipdeck_core::Group::new(list, old.group.name.clone());
                group.collapsed = old.group.collapsed;
                group.colour = old.group.colour;
                group.parent = old
                    .group
                    .parent
                    .and_then(|p| made.iter().find(|(o, _)| *o == p).map(|(_, n)| *n));
                let members = if group.parent.is_some() {
                    old.items.clone()
                } else {
                    items.clone()
                };
                b.create_group(&group, &members)?;
                made.push((old.group.id, group.id));
                changes.push(Change::Group {
                    group,
                    members,
                    children: Vec::new(),
                });
            }
            Ok(())
        });
        self.main.set_chooser(Vec::new());
        match done {
            Ok(()) => {
                let step = self.record_step(Action::Move, changes);
                self.show_undo_toast(
                    neutral_toast(ToastMessage::ItemsMoved {
                        count: items.len(),
                        list: name,
                    }),
                    step,
                );
                self.library_changed();
            }
            Err(e) => self.show_toast(change_failed(&e)),
        }
    }

    /// The *Tags* chooser ticked (`on`) or unticked tag `index` for the rows it was opened for.
    pub fn main_toggle_tag(&mut self, index: usize, on: bool) {
        self.main_fresh();
        let Some(tag) = self.main.tags().get(index).map(|t| t.id) else {
            return;
        };
        let items: Vec<ItemId> = self
            .main
            .chooser()
            .iter()
            .filter_map(|k| match k {
                Key::Item(id) => Some(*id),
                _ => None,
            })
            .collect();
        self.tag_items(&items, tag, on, false);
    }

    /// A drag of row `row` (with the rest of the selection, when it is one of several) ended on
    /// the sidebar's Trash: the items go to the Trash, with its Undo toast. Dropping in the Trash
    /// itself does nothing.
    pub fn main_drop_on_trash(&mut self, row: usize) {
        self.main_fresh();
        if self.main.section() == Section::Trash {
            return;
        }
        let items = self.main.dragged_items(row);
        self.trash_items(&items);
    }

    /// A drag of row `row` (with the rest of the selection) ended on sidebar tag `tag` (an index
    /// of the tags): the items get the tag, and a toast says how many were reached.
    pub fn main_drop_on_tag(&mut self, row: usize, tag: usize) {
        self.main_fresh();
        if self.main.section() == Section::Trash {
            return;
        }
        let Some(id) = self.main.tags().get(tag).map(|t| t.id) else {
            return;
        };
        let items = self.main.dragged_items(row);
        self.tag_items(&items, id, true, true);
    }

    /// Adds (`on`) or removes `tag` on `items` as one Undo step. `always_say` shows the toast for a
    /// single item too (a drop has no tick to show it).
    pub(in crate::controller) fn tag_items(
        &mut self,
        items: &[ItemId],
        tag: snipdeck_core::TagId,
        on: bool,
        always_say: bool,
    ) {
        let now = self.clock.now();
        let mut changes = Vec::new();
        let done = self.store.atomically(|b| {
            changes.clear();
            for id in items {
                let before = b.item(*id)?;
                let mut item = before.clone();
                let touched = if on {
                    item.tags.insert(tag)
                } else {
                    item.tags.remove(&tag)
                };
                if touched {
                    item.updated_at = now;
                    update_recorded(b, &before, &item, &mut changes)?;
                }
            }
            Ok(())
        });
        // A change to several items says how many it reached (MAIN-24); one item shows its tick.
        let confirmation = (changes.len() > 1 || (always_say && !changes.is_empty())).then(|| {
            neutral_toast(ToastMessage::ItemsTagged {
                count: changes.len(),
                added: on,
            })
        });
        if done.is_ok() {
            self.record_step(Action::Tag, changes);
        }
        self.finish(&done, confirmation);
    }

    /// The Main window's close button. Returns whether Snipdeck should quit with it: when
    /// "Keep running in the tray" is off, or when nothing could bring a window back (no tray
    /// icon and the Panel hidden). Otherwise the window just hides.
    #[must_use]
    pub fn main_window_closed(&self) -> bool {
        !self.settings.close_to_tray || (!self.session.tray_available && !self.visible)
    }

    /// Renames tag `index` (in the order of [`MainScreen::tags`](crate::controller::MainScreen::tags)) to `name`. A name another tag
    /// has is refused with [`TagRenameError::Exists`] and no toast: the Tag manager shows the
    /// reason beside the field and offers [`Self::main_merge_tag`]. A tag that is no longer there
    /// is left alone.
    ///
    /// # Errors
    ///
    /// Why the name was refused, or [`TagRenameError::Failed`] when the library could not be
    /// written.
    pub fn main_rename_tag(&mut self, index: usize, name: &str) -> Result<(), TagRenameError> {
        self.main_fresh();
        let name = Name::new(name).map_err(|error| {
            NameError::of(&error).map_or(TagRenameError::Failed, TagRenameError::Name)
        })?;
        let Some(tag) = self.main.tags().get(index).map(|t| t.id) else {
            return Ok(());
        };
        let before = self.stored_tag(tag);
        let after = Tag {
            id: tag,
            name,
            colour: before.as_ref().and_then(|b| b.colour),
            parent: before.as_ref().and_then(|b| b.parent),
        };
        match self.store.update_tag(&after) {
            Ok(()) => {
                if let Some(before) = before.filter(|b| *b != after) {
                    self.record_step(
                        Action::Tag,
                        vec![Change::Rewrite {
                            before: Record::Tag(before),
                            after: Record::Tag(after),
                        }],
                    );
                }
                self.library_changed();
                Ok(())
            }
            Err(snipdeck_store::Error::TagExists(_)) => Err(TagRenameError::Exists),
            Err(_) => {
                self.show_toast(failed());
                Err(TagRenameError::Failed)
            }
        }
    }

    /// Adds a tag no item carries yet, from the Tag manager's "New tag" field.
    ///
    /// # Errors
    ///
    /// [`TagRenameError::Name`] for a bad name, [`TagRenameError::Exists`] when a tag has the name
    /// (ignoring case), [`TagRenameError::Failed`] when the library could not be written.
    pub fn main_new_tag(&mut self, name: &str) -> Result<(), TagRenameError> {
        self.main_new_tag_with(name, None, None)
    }

    /// Adds a tag with its colour and its place in one step (the New tag form): `colour` is
    /// one of the eight item colours, `under` the row of the tag it is nested under (in the order of
    /// [`MainScreen::tags`](crate::controller::MainScreen::tags); a row that is gone makes a
    /// top-level tag).
    ///
    /// # Errors
    ///
    /// The errors of [`Controller::main_new_tag`].
    pub fn main_new_tag_with(
        &mut self,
        name: &str,
        colour: Option<snipdeck_core::ItemLabel>,
        under: Option<usize>,
    ) -> Result<(), TagRenameError> {
        let name = Name::new(name).map_err(|error| {
            NameError::of(&error).map_or(TagRenameError::Failed, TagRenameError::Name)
        })?;
        self.main_fresh();
        let parent = under.and_then(|i| self.main.tags().get(i).map(|t| t.id));
        let tag = Tag {
            colour,
            parent,
            ..Tag::new(name)
        };
        match self.store.insert_tag(&tag) {
            Ok(()) => {
                self.record_step(
                    Action::Tag,
                    vec![Change::MakeTag {
                        tag,
                        items: Vec::new(),
                    }],
                );
                self.library_changed();
                Ok(())
            }
            Err(snipdeck_store::Error::TagExists(_)) => Err(TagRenameError::Exists),
            Err(_) => {
                self.show_toast(failed());
                Err(TagRenameError::Failed)
            }
        }
    }

    /// The chooser's *New tag* row: makes the tag `name` and puts it on the items the chooser acts on.
    ///
    /// # Errors
    /// The name is empty, too long or already taken, or the store failed (the tag manager's errors).
    pub fn main_new_tag_for_chooser(&mut self, name: &str) -> Result<(), TagRenameError> {
        self.main_new_tag(name)?;
        self.main_fresh();
        let name = name.trim();
        let at = self
            .main
            .side_tags()
            .iter()
            .position(|side| side.name.eq_ignore_ascii_case(name));
        if let Some(at) = at {
            self.main_toggle_tag(at, true);
        }
        Ok(())
    }

    /// Colours tag `index` (`None` takes the colour off): one of the eight item colours, shown as
    /// a dot beside the tag wherever it is listed.
    pub fn main_set_tag_colour(&mut self, index: usize, colour: Option<snipdeck_core::ItemLabel>) {
        self.main_fresh();
        let Some(tag) = self.main.tags().get(index).map(|t| t.id) else {
            return;
        };
        let Some(before) = self.stored_tag(tag) else {
            return;
        };
        let after = Tag {
            colour,
            ..before.clone()
        };
        if after == before {
            return;
        }
        match self.store.update_tag(&after) {
            Ok(()) => {
                self.record_step(
                    Action::Tag,
                    vec![Change::Rewrite {
                        before: Record::Tag(before),
                        after: Record::Tag(after),
                    }],
                );
                self.library_changed();
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    /// Nests tag `index` under tag `under` (both in the order of
    /// [`MainScreen::tags`](crate::controller::MainScreen::tags)), or takes it back to the top
    /// level with `None`. Its own nested tags go with it. One history step. A tag cannot go
    /// under itself or under one of its own nested tags; that is left alone.
    pub fn main_nest_tag(&mut self, index: usize, under: Option<usize>) {
        self.main_fresh();
        let Some(tag) = self.main.tags().get(index).map(|t| t.id) else {
            return;
        };
        let parent = match under {
            None => None,
            Some(i) => {
                let Some(parent) = self.main.tags().get(i).map(|t| t.id) else {
                    return;
                };
                if !self.main.tag_tree().can_nest(tag, parent) {
                    return;
                }
                Some(parent)
            }
        };
        let Some(before) = self.stored_tag(tag) else {
            return;
        };
        let after = Tag {
            parent,
            ..before.clone()
        };
        if after == before {
            return;
        }
        match self.store.update_tag(&after) {
            Ok(()) => {
                self.record_step(
                    Action::Tag,
                    vec![Change::Rewrite {
                        before: Record::Tag(before),
                        after: Record::Tag(after),
                    }],
                );
                self.library_changed();
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    /// Merges tag `index` into the tag named `into` (the clash a rename met): every item that
    /// carried the first carries the second, and the first is deleted. One history step, so Undo
    /// brings the tag back on exactly the items it was on.
    ///
    /// # Errors
    ///
    /// [`TagRenameError::Failed`] when no other tag has that name or the library could not be
    /// written.
    pub fn main_merge_tag(&mut self, index: usize, into: &str) -> Result<(), TagRenameError> {
        self.main_fresh();
        let key = snipdeck_store::name_key(into.trim());
        let Some(source) = self.main.tags().get(index).map(|t| t.id) else {
            return Ok(());
        };
        let Some(target) = self
            .main
            .tags()
            .iter()
            .find(|t| t.id != source && snipdeck_store::name_key(t.name.as_str()) == key)
            .map(|t| (t.id, t.name.as_str().to_owned()))
        else {
            return Err(TagRenameError::Failed);
        };
        let Some(stored) = self.stored_tag(source) else {
            return Ok(());
        };
        let from = stored.name.as_str().to_owned();
        let now = self.clock.now();
        let carriers = self.store.tag_items(source).unwrap_or_default();
        let already = self.store.tag_items(target.0).unwrap_or_default();
        let tree = self.main.tag_tree().clone();
        let mut changes = Vec::new();
        let done = self.store.atomically(|b| {
            changes.clear();
            // The items in the Trash are not rewritten: they gain the target by a link of their own
            // (so a restore keeps the merged tag), and Undo takes it off again and brings the
            // source back on them.
            let mut kept = Vec::new();
            for id in &carriers {
                match b.item(*id) {
                    Ok(before) => {
                        let mut item = before.clone();
                        item.tags.remove(&source);
                        item.tags.insert(target.0);
                        item.updated_at = now;
                        update_recorded(b, &before, &item, &mut changes)?;
                    }
                    Err(snipdeck_store::Error::NotFound { .. }) => kept.push(*id),
                    Err(e) => return Err(e),
                }
            }
            let gain: Vec<_> = kept
                .iter()
                .copied()
                .filter(|id| !already.contains(id))
                .collect();
            if !gain.is_empty() {
                b.link_tag(target.0, &gain)?;
                changes.push(Change::LinkTag {
                    tag: target.0,
                    items: gain,
                });
            }
            // The tags nested under it follow the merge: they go under the target, except the
            // target itself and the tags above it, which go where the merged tag was.
            lift_children(b, &stored, &mut changes, |child| {
                if child == target.0 || tree.is_under(target.0, child) {
                    stored.parent
                } else {
                    Some(target.0)
                }
            })?;
            b.delete_tag(source)?;
            changes.push(Change::DropTag {
                tag: stored.clone(),
                items: kept,
            });
            Ok(())
        });
        if done.is_err() {
            self.show_toast(failed());
            return Err(TagRenameError::Failed);
        }
        let step = self.record_step(Action::Tag, changes);
        self.show_undo_toast(
            neutral_toast(ToastMessage::TagMerged {
                from,
                into: target.1,
            }),
            step,
        );
        self.library_changed();
        Ok(())
    }

    /// Deletes tag `index` after the window's confirmation (its items stay).
    pub fn main_delete_tag(&mut self, index: usize) {
        self.main_fresh();
        if let Some(tag) = self.main.tags().get(index).map(|t| t.id) {
            self.main_delete_tag_by(tag);
        }
    }

    fn main_delete_tag_by(&mut self, tag: TagId) {
        let Some(stored) = self.stored_tag(tag) else {
            return;
        };
        let items = self.store.tag_items(tag).unwrap_or_default();
        // The tags nested under it move up to where it was; Undo puts them back under it.
        let mut changes = Vec::new();
        let done = self.store.atomically(|b| {
            changes.clear();
            lift_children(b, &stored, &mut changes, |_| stored.parent)?;
            b.delete_tag(tag)?;
            changes.push(Change::DropTag {
                tag: stored.clone(),
                items: items.clone(),
            });
            Ok(())
        });
        match done {
            Ok(()) => {
                let name = stored.name.as_str().to_owned();
                let step = self.record_step(Action::Tag, changes);
                self.show_undo_toast(neutral_toast(ToastMessage::TagDeleted { name }), step);
                self.library_changed();
            }
            Err(e) => self.show_toast(change_failed(&e)),
        }
    }

    /// Tag `id` as stored.
    fn stored_tag(&self, id: snipdeck_core::TagId) -> Option<Tag> {
        self.store.tags().ok()?.into_iter().find(|t| t.id == id)
    }

    // ---- The Trash and Undo --------------------------------------------------------------------

    /// The toast's Undo: brings back what the delete moved to the Trash.
    pub fn main_undo(&mut self) {
        let Some(undo) = self.undo.take() else {
            return;
        };
        if self.toast.as_ref().is_none_or(|t| t.seq != undo.seq) {
            return;
        }
        // A step is taken back with the history; an add without one (a quick-add, or a step the
        // history has since forgotten) goes to the Trash.
        if let Some(step) = undo.step.filter(|s| self.history.can_undo(*s)) {
            // The old toast goes, a new one replaces it.
            self.undo_step(Some(step));
        } else if let Some(id) = undo.adds {
            let now = self.clock.now();
            let made = undo.list;
            // A new item is removed outright, not left in the Trash (a secret pasted by mistake
            // must not stay on disk for 30 days); the history forgets the step that made it.
            let done = self.store.atomically(|b| {
                erase(b, Trashable::Item(id), now)?;
                made.map_or(Ok(()), |list| erase(b, Trashable::List(list), now))
            });
            if let Some(list) = made {
                let gone = list.to_string();
                if self.settings.colour_save_list.as_deref() == Some(gone.as_str()) {
                    self.update_settings(|s| s.colour_save_list = None);
                }
            }
            self.clear_toast();
            if done.is_err() {
                self.show_toast(failed());
                self.refresh_logged("a failed undo");
            } else {
                self.prune_history();
                self.show_toast(Toast {
                    kind: ToastKind::Success,
                    message: ToastMessage::Undone {
                        action: Action::Add,
                    },
                });
                self.library_changed();
            }
        }
    }

    /// "Empty Trash" after the window's confirmation.
    pub fn main_empty_trash(&mut self) {
        // Everything, whatever its stamp: after the clock is set back an entry can be stamped
        // later than now, and "Empty" must not leave it listed (audit A2-8). The cutoff is the
        // last second storage can hold.
        let Ok(cutoff) = snipdeck_core::Timestamp::from_second(i64::MAX / 1_000_000_000) else {
            return;
        };
        match self.store.purge(cutoff) {
            Ok(_) => {
                self.prune_history();
                self.show_toast(neutral_toast(ToastMessage::TrashEmptied));
                self.library_changed();
            }
            Err(e) => self.show_toast(delete_failed(&e)),
        }
    }

    /// Deletes what has been in the Trash longer than the `trash_days` setting
    /// (the maintenance run calls this). Returns how many entries went.
    ///
    /// # Errors
    ///
    /// Why the Trash could not be purged (the maintenance run tells the user).
    pub fn purge_expired_trash(&mut self) -> Result<usize, snipdeck_store::Error> {
        let Some(cutoff) = self.trash_cutoff(i64::from(self.settings.trash_days)) else {
            return Ok(0);
        };
        let purged = self.store.purge(cutoff)?;
        if purged > 0 {
            self.prune_history();
            self.library_changed();
        }
        Ok(purged)
    }

    pub(super) fn trash_cutoff(&self, days: i64) -> Option<snipdeck_core::Timestamp> {
        let now = self.clock.now().as_second();
        snipdeck_core::Timestamp::from_second(now.checked_sub(days.checked_mul(86_400)?)?).ok()
    }
}

/// Moves the tags nested directly under `source` to the parent `to` names for each, recording
/// every move as a step change so Undo can put it back.
fn lift_children(
    b: &mut snipdeck_store::Batch<'_>,
    source: &Tag,
    changes: &mut Vec<Change>,
    to: impl Fn(snipdeck_core::TagId) -> Option<snipdeck_core::TagId>,
) -> snipdeck_store::Result<()> {
    for before in b
        .tags()?
        .into_iter()
        .filter(|t| t.parent == Some(source.id))
    {
        let after = Tag {
            parent: to(before.id),
            ..before.clone()
        };
        b.update_tag(&after)?;
        changes.push(Change::Rewrite {
            before: Record::Tag(before),
            after: Record::Tag(after),
        });
    }
    Ok(())
}
