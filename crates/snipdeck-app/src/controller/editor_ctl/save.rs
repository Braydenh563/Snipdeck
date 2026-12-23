//! Saving the item, and the library key made on the first sensitive item.

use std::collections::BTreeSet;

use snipdeck_core::{
    Content, Format, Formats, Item, ItemKind, ItemLabel, ListId, Name, Placement, Tag, TagId,
    Trigger,
};
use snipdeck_store::{
    BlobStore, GroupRepo, ItemRepo, Seat, TagRepo, Trashable, TriggerRepo,
    crypto::{CryptoError, KeyProviderError},
    name_key,
};

use super::super::{Controller, Library, Toast, ToastKind, ToastMessage, history_ctl::snap};
use super::{
    ItemEditorSlot, ItemTarget, Problems, ResolvedTags, Saved, build_formats, preview_of,
    save_failed_message,
};
use crate::{
    history::{Action, Change, Membership, Snap},
    host::ClipboardText,
    item_editor::{self, EditorInput, EditorProblem, SaveFailure, Source},
    off_ui::Job,
    usecase,
};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    // ---- Saving --------------------------------------------------------------------------------

    /// Save: checks the fields, makes the library key if a sensitive item needs one, writes the
    /// item and closes the editor. A refused field stays open with the reason; a failed write
    /// stays open with a banner and a toast that say what failed, and nothing is written.
    ///
    /// A picture named by its path is decoded by a worker first ([`Job::Picture`]); the editor
    /// stays open until it is back. Only the latest Save is stored, and only if nothing was
    /// edited after it; otherwise the editor stays as it is.
    pub fn item_editor_save(&mut self, input: &EditorInput) {
        let Some(slot) = self.item_editor.as_mut() else {
            return;
        };
        slot.awaiting = None;
        let picture = slot.kind_for(input) == ItemKind::Image
            && (slot.is_new() || !item_editor::typed_path(&input.source_path).is_empty());
        if picture {
            self.picture_ticket += 1;
            let ticket = self.picture_ticket;
            slot.awaiting = Some(ticket);
            self.off_ui(Job::Picture {
                ticket,
                input: input.clone(),
            });
        } else {
            self.save_editor(input, None);
        }
    }

    /// The picture a Save named has been read. It is stored if that Save still stands: the same
    /// editor, no later Save and no edit.
    pub(in crate::controller) fn picture_read(
        &mut self,
        ticket: u64,
        input: &EditorInput,
        read: Result<Source, EditorProblem>,
    ) {
        if self
            .item_editor
            .as_ref()
            .is_some_and(|s| s.awaiting == Some(ticket))
        {
            self.save_editor(input, Some(read));
        }
    }

    fn save_editor(&mut self, input: &EditorInput, read: Option<Result<Source, EditorProblem>>) {
        let Some(mut slot) = self.item_editor.take() else {
            return;
        };
        slot.problems = Problems::default();
        slot.awaiting = None;
        if let Ok(Saved {
            list,
            overlaps,
            dead_tags,
        }) = self.save_item(&mut slot, input, read)
        {
            self.clear_draft(&slot);
            self.show_toast(if let Some(other) = overlaps {
                Toast {
                    kind: ToastKind::Danger,
                    message: ToastMessage::TriggerOverlaps { other },
                }
            } else {
                Toast {
                    kind: ToastKind::Success,
                    message: if dead_tags.is_empty() {
                        ToastMessage::Saved { list }
                    } else {
                        ToastMessage::SavedWithoutTags {
                            list,
                            tags: dead_tags,
                        }
                    },
                }
            });
            // After the toast: a waiting editor that cannot be brought back says so over it.
            match slot.target {
                ItemTarget::Item(id) => self.protect_typed_text(&[id]),
                ItemTarget::New => self.parked_editor_next(),
            }
            self.library_changed();
            if let Some(id) = slot.made.filter(|_| slot.learned) {
                // The items it was made from give up the selection, so the next key uses it.
                self.main_fresh();
                self.main.select_item(id);
            }
        } else {
            // The item was deleted, or its Add undone, behind the editor: the next Save makes
            // a new item of what was typed.
            if slot.problems.banner == Some(EditorProblem::Save(SaveFailure::ItemGone))
                && item_editor::is_text_kind(slot.original_kind)
            {
                self.clear_draft(&slot);
                self.becomes_new(&mut slot);
                slot.fields = input.clone();
                self.item_editor_seq += 1;
                slot.seq = self.item_editor_seq;
            }
            self.item_editor = Some(slot);
        }
    }

    /// The checks and the write of [`item_editor_save`](Self::item_editor_save). On `Err` the
    /// reasons are in `slot.problems` and a toast is up where the user needs one. `Ok` says
    /// what the toast needs.
    #[allow(
        clippy::too_many_lines,
        reason = "one straight path: check each field, provision the key, write"
    )]
    pub(super) fn save_item(
        &mut self,
        slot: &mut ItemEditorSlot,
        input: &EditorInput,
        read: Option<Result<Source, EditorProblem>>,
    ) -> Result<Saved, ()> {
        let now = self.clock.now();
        let mut overlaps: Option<String> = None;
        let new = slot.is_new();
        let kind = slot.kind_for(input);
        let is_text = item_editor::is_text_kind(kind);
        // The switch is for text kinds: an Image or File (marked in an archive it came from) stays
        // as it was.
        let sensitive = if is_text {
            input.sensitive
        } else {
            slot.original_sensitive
        };
        let mut refused = false;

        let title = match item_editor::check_title(&input.title) {
            Ok(t) => t,
            Err(p) => {
                slot.problems.title = Some(p);
                refused = true;
                String::new()
            }
        };

        // The text to write, when it is new or changed; the file to keep, for a new Image or File.
        let mut text: Option<String> = None;
        let mut source: Option<Source> = None;
        if is_text {
            // A stored text over the usual cap may be kept or shortened, not grown.
            let stored = slot.original_text.as_ref().map(String::len);
            let cap = stored
                .or(slot.unreadable)
                .unwrap_or_default()
                .max(item_editor::MAX_TEXT_BYTES);
            let checked =
                item_editor::check_text_within(&input.content, cap).and_then(|()| match kind {
                    ItemKind::Link => item_editor::check_link(&input.content),
                    ItemKind::Template => item_editor::check_template(
                        &input.content,
                        &usecase::StoreSnippets::new(&self.store),
                    )
                    .map(|()| input.content.clone()),
                    _ => Ok(input.content.clone()),
                });
            match checked {
                Ok(t) => {
                    if new || slot.original_text.as_deref() != Some(t.as_str()) {
                        text = Some(t);
                    }
                }
                Err(p) => {
                    slot.problems.content = Some(p);
                    refused = true;
                }
            }
        } else if new || !item_editor::typed_path(&input.source_path).is_empty() {
            // A new item's file, or the one that replaces what an existing item holds.
            match read.unwrap_or_else(|| item_editor::read_source(kind, &input.source_path)) {
                Ok(s) => source = Some(s),
                Err(p) => {
                    slot.problems.source = Some(p);
                    refused = true;
                }
            }
        }
        // A Sensitive item has no trigger (a short code must not release a secret).
        let mut trigger: Option<Trigger> = None;
        if !sensitive && !slot.trigger.is_empty() {
            if let Some(t) = slot.trigger_code() {
                let unchanged = slot.original_code().as_ref() == Some(&t);
                let taken = !unchanged
                    && self.store.triggers().unwrap_or_default().into_iter().any(
                        |(other, holder)| {
                            other.same_code(&t) && slot.target != ItemTarget::Item(holder)
                        },
                    );
                if t.fires_in_words() && !unchanged {
                    slot.problems.trigger = Some(EditorProblem::TriggerTooShort);
                    refused = true;
                } else if taken {
                    slot.problems.trigger = Some(EditorProblem::TriggerTaken);
                    refused = true;
                } else {
                    trigger = Some(t);
                }
            } else {
                slot.problems.trigger = Some(EditorProblem::TriggerInvalid);
                refused = true;
            }
        }
        let list = slot.lists.get(input.list_index).cloned();
        if refused {
            return Err(());
        }
        let Some((list_id, list_name)) = list else {
            return self.save_failed(slot, SaveFailure::ListGone);
        };
        // The same text is already saved: ask before making a second copy.
        if new
            && !slot.allow_duplicate
            && !sensitive
            && let Some(found) = text
                .as_deref()
                .and_then(|t| crate::duplicate::find_text(&self.store, t))
        {
            slot.problems.duplicate = Some(found);
            return Err(());
        }

        // The key: made on the first sensitive item (on every plan: encryption is free), opened
        // whenever one exists.
        if (sensitive || slot.original_sensitive)
            && let Err(e) = self.ensure_key(sensitive)
        {
            return self.save_failed(slot, SaveFailure::of(&e));
        }

        // A saved colour's automatic name follows its value; a name the person gave stays. Never for a
        // sensitive item: a title is not encrypted.
        let title = renamed_colour(slot, input, text.as_deref())
            .filter(|_| !sensitive && !slot.original_sensitive)
            .unwrap_or(title);

        let tags = match self.resolve_tags(slot) {
            Ok(t) => t,
            Err(e) => return self.save_failed(slot, SaveFailure::of(&e)),
        };
        let mut recorded: Option<(Action, Vec<Change>)> = None;
        // The items in the Trash that held the code this one takes, for Undo.
        let mut taken = Vec::new();
        let wrote = match slot.target {
            ItemTarget::New => {
                let mut item = Item::new(list_id, title, kind, now);
                item.sensitive = sensitive;
                item.always_plain = input.always_plain;
                item.label = input.label;
                item.tags = tags.ticked;
                item.preview = preview_of(is_text, text.as_deref(), sensitive);
                let done = self.store.atomically(|b| {
                    for tag in &tags.created {
                        b.insert_tag(tag)?;
                    }
                    let formats = build_formats(b, sensitive, text.as_deref(), source.as_ref())?;
                    // After the row the cursor was on (inside its group); else the top.
                    let anchor = slot
                        .insert_after
                        .and_then(|a| b.item(a).ok())
                        .filter(|a| a.list_id == list_id);
                    let at = anchor
                        .as_ref()
                        .map_or(Placement::First, |a| Placement::After(a.id));
                    b.insert_item(&item, &formats, at)?;
                    if let Some(anchor) = &anchor
                        && let Some(run) = b
                            .groups_of(list_id)?
                            .into_iter()
                            .find(|r| r.items.contains(&anchor.id))
                    {
                        b.set_item_group(item.id, Some(run.group.id))?;
                    }
                    if let Some(code) = &trigger {
                        taken = b.trashed_trigger_holders(code)?;
                        let codes = b.set_trigger(item.id, trigger.as_ref())?;
                        overlaps = overlap_title(b, &codes)?;
                    }
                    Ok(())
                });
                if done.is_ok() {
                    slot.made = Some(item.id);
                    recorded = Some((
                        Action::Add,
                        vec![Change::Create(vec![Trashable::Item(item.id)])],
                    ));
                }
                done
            }
            ItemTarget::Item(id) => match self.store.item(id) {
                Ok(mut item) => {
                    let before = item.clone();
                    // Only what the person changed since the editor opened goes onto the item as
                    // it is now: a colour, tag or move done elsewhere meanwhile stays.
                    let edit = Fields {
                        title,
                        kind,
                        list_id,
                        tags: tags.ticked,
                        sensitive,
                        always_plain: input.always_plain,
                        label: input.label,
                    };
                    let opened = Fields::of(slot.opened.as_ref().unwrap_or(&item));
                    edit.merge_onto(&opened, &mut item);
                    // What is stored decides how the text is written.
                    let sensitive = item.sensitive;
                    item.updated_at = now;
                    // What is stored now, not what the editor opened with: the text may have
                    // changed since (a tray capture, an Undo), and Undo of this save brings back
                    // what it really replaced. A sensitive text is never read for that.
                    let stored_text = if is_text
                        && !before.sensitive
                        && text.is_some()
                        && slot.original_text.is_some()
                    {
                        // One that cannot be read now (its file is missing, damaged or in use)
                        // does not keep the typed text off the item: Undo brings back the text
                        // the editor opened with, unless the item was sensitive then.
                        usecase::item_text(&self.store, id).unwrap_or_else(|_| {
                            slot.original_text
                                .clone()
                                .filter(|_| !slot.original_sensitive)
                        })
                    } else {
                        None
                    };
                    // The preview is of the text the item ends up with: untouched with the text,
                    // read again when the item stops being sensitive.
                    if !is_text || sensitive {
                        item.preview = String::new();
                    } else if let Some(t) = text.as_deref() {
                        item.preview = preview_of(true, Some(t), false);
                    } else if before.sensitive {
                        item.preview = match usecase::item_text(&self.store, id) {
                            Ok(t) => preview_of(true, t.as_deref(), false),
                            Err(usecase::UseError::Store(e)) => {
                                return self.save_failed(slot, SaveFailure::of(&e));
                            }
                            Err(_) => String::new(),
                        };
                    }
                    // The same for the trigger: one the person did not touch stays as it is now.
                    let stored_trigger = if before.sensitive {
                        None
                    } else {
                        match self.store.trigger_of(id) {
                            Ok(t) => t,
                            Err(e) => return self.save_failed(slot, SaveFailure::of(&e)),
                        }
                    };
                    let trigger = if sensitive {
                        // Marked sensitive behind this editor, perhaps.
                        None
                    } else if trigger == slot.original_code() {
                        stored_trigger.clone()
                    } else {
                        trigger.clone()
                    };
                    // "Remove formatting" was pressed (and the text is not being rewritten, which
                    // drops them anyway).
                    let drop_rich = slot.drop_formats && slot.formatted && !before.sensitive;
                    // What the edit is about to drop (HTML, RTF) or replace (a picture or file),
                    // kept for Undo.
                    let old_formats = ((text.is_some() || drop_rich || source.is_some())
                        && !before.sensitive)
                        .then(|| self.store.formats(id).ok())
                        .flatten();
                    // The blobs of a replaced picture or file, read before the write removes them
                    // (`None`: one cannot be read, or nothing is replaced).
                    let replaced_blobs = old_formats
                        .as_ref()
                        .filter(|_| source.is_some())
                        .and_then(|f| blobs_of(&self.store, f));
                    let kept = match old_formats.as_ref().filter(|_| drop_rich && text.is_none()) {
                        Some(f) => match without_rich(f) {
                            Ok(k) => Some(k),
                            Err(e) => return self.save_failed(slot, SaveFailure::of(&e)),
                        },
                        None => None,
                    };
                    // The files of that formatting go with the edit (nothing names them any more),
                    // so Undo keeps their bytes.
                    let old_blobs = old_formats
                        .as_ref()
                        .filter(|_| source.is_none())
                        .map(|old| dropped_blobs(&self.store, old, kept.as_ref()))
                        .unwrap_or_default();
                    // A change of list takes the item out of its place and group: both are kept
                    // for Undo (audit A1-7).
                    let left = if item.list_id == before.list_id {
                        None
                    } else {
                        match left_place(&self.store, &before) {
                            Ok(place) => Some(place),
                            Err(e) => return self.save_failed(slot, SaveFailure::of(&e)),
                        }
                    };
                    let done = self.index_cache.edit_item(&mut self.store, id, |store| {
                        store.atomically(|b| {
                            for tag in &tags.created {
                                b.insert_tag(tag)?;
                            }
                            let formats = match (text.as_deref(), source.as_ref()) {
                                (None, None) => kept.clone(),
                                (t, s) => Some(build_formats(b, sensitive, t, s)?),
                            };
                            b.update_item(&item, formats.as_ref())?;
                            if let Some(code) = &trigger {
                                taken = b.trashed_trigger_holders(code)?;
                            }
                            if trigger.is_some() || stored_trigger.is_some() {
                                let codes = b.set_trigger(id, trigger.as_ref())?;
                                overlaps = overlap_title(b, &codes)?;
                            }
                            Ok(())
                        })
                    });
                    if done.is_ok() {
                        let triggers = (stored_trigger != trigger)
                            .then(|| (stored_trigger.clone(), trigger.clone()));
                        let (action, changes) = if source.is_some() {
                            replace_step(
                                &before,
                                &item,
                                old_formats.zip(replaced_blobs),
                                self.store
                                    .formats(id)
                                    .ok()
                                    .and_then(|f| blobs_of(&self.store, &f).map(|b| (f, b))),
                                triggers,
                            )
                        } else {
                            edit_step(
                                &before,
                                &item,
                                Replaced {
                                    text: stored_text.as_deref(),
                                    formats: old_formats,
                                    blobs: old_blobs,
                                },
                                text.as_deref(),
                                kept.as_ref(),
                                triggers,
                            )
                        };
                        // The seat the edit gave it: the end of the new list.
                        let to = left.as_ref().and_then(|_| self.store.seat(id).ok());
                        recorded = Some((
                            action,
                            match to {
                                Some(to) => with_place(left, &item, to, changes),
                                None => changes,
                            },
                        ));
                    }
                    done
                }
                Err(e) => Err(e),
            },
        };
        match wrote {
            Ok(()) => {
                if let Some((action, changes)) = recorded
                    && let Some(step) = self.record_step(action, changes)
                {
                    self.history.took_codes(step, taken);
                }
                Ok(Saved {
                    list: list_name,
                    overlaps,
                    dead_tags: tags.dead,
                })
            }
            Err(e) => self.save_failed(slot, SaveFailure::of(&e)),
        }
    }

    /// Records a failed save in the editor and as a toast, and ends the save.
    pub(super) fn save_failed(
        &mut self,
        slot: &mut ItemEditorSlot,
        failure: SaveFailure,
    ) -> Result<Saved, ()> {
        slot.problems.banner = Some(EditorProblem::Save(failure));
        self.show_toast(Toast {
            kind: ToastKind::Danger,
            message: save_failed_message(failure),
        });
        Err(())
    }

    /// The ids of the ticked tags, and the pending ones that must be made. A pending tag whose
    /// name exists by now (made elsewhere meanwhile) uses the existing tag. A ticked tag that was
    /// deleted meanwhile is left out.
    pub(super) fn resolve_tags(
        &self,
        slot: &ItemEditorSlot,
    ) -> snipdeck_store::Result<ResolvedTags> {
        let existing = self.store.tags()?;
        let mut out = ResolvedTags::default();
        for entry in slot.tags.iter().filter(|t| t.checked) {
            if !entry.pending {
                if existing.iter().any(|t| t.id == entry.id) {
                    out.ticked.insert(entry.id);
                } else if !slot
                    .opened
                    .as_ref()
                    .is_some_and(|i| i.tags.contains(&entry.id))
                {
                    // One the item had is gone from it with the tag: only a new tick is lost.
                    out.dead.push(entry.name.clone());
                }
                continue;
            }
            let key = name_key(&entry.name);
            if let Some(found) = existing.iter().find(|t| name_key(t.name.as_str()) == key) {
                out.ticked.insert(found.id);
            } else if let Ok(name) = Name::new(&entry.name) {
                out.ticked.insert(entry.id);
                out.created.push(Tag {
                    id: entry.id,
                    name,
                    colour: None,
                    parent: None,
                });
            }
        }
        Ok(out)
    }

    // ---- The library key -----------------------------------------------------------------------

    /// Makes the library key usable: nothing to do when it is open; opens it when it exists;
    /// makes it, with no master password, when `create` and it does not exist (the first
    /// sensitive item; the user is not asked).
    pub(in crate::controller) fn ensure_key(&mut self, create: bool) -> snipdeck_store::Result<()> {
        if self.store.is_unlocked() {
            return Ok(());
        }
        let exists = self.store.key_ring_exists()?;
        if !exists && !create {
            return Ok(());
        }
        let Some(provider) = self.editor_env.keys.as_deref() else {
            return Err(snipdeck_store::Error::Crypto(CryptoError::Provider(
                KeyProviderError::Unavailable("no key protection on this machine".to_owned()),
            )));
        };
        let ring = super::super::lock_ctl::ring_on(provider, self.lock.kdf);
        // A master password is never typed here: a library that has one stays locked until the
        // unlock window opens it (`begin_unlock_with_password`).
        if exists {
            self.store.unlock_key_ring(&ring, None)?;
        } else {
            self.store.create_key_ring(&ring, None)?;
        }
        let left = self.store.take_left_plain();
        if !left.is_empty() {
            self.show_toast(super::super::lock_ctl::not_encrypted(None, left));
        }
        Ok(())
    }
}

/// The history step for an edit that changed `before` into `after`, with the text it replaced
/// (`old_text`) and the text it wrote (`new_text`, `None` when the content stayed). `kept` is the
/// formats left when only "Remove formatting" was pressed. A text edit that undoing could not
/// reverse (a sensitive item's text is not kept in memory, or the editor never read the old
/// text) is a [`Change::Barrier`] step, so Undo says why it stops.
fn edit_step(
    before: &Item,
    after: &Item,
    replaced: Replaced<'_>,
    new_text: Option<&str>,
    kept: Option<&Formats>,
    triggers: Option<(Option<Trigger>, Option<Trigger>)>,
) -> (Action, Vec<Change>) {
    let (old_trigger, new_trigger) = match triggers {
        Some((old, new)) => (Some(old), Some(new)),
        None => (None, None),
    };
    let (old, new) = match new_text {
        // "Remove formatting" on an item that becomes sensitive: the formatting is its text.
        None if after.sensitive && kept.is_some() => {
            return (Action::Edit, vec![Change::Barrier(after.id)]);
        }
        None => (None, None),
        Some(new) => {
            if before.sensitive || after.sensitive {
                // The text is not kept (it would be plaintext in memory): the step only marks
                // the edit, so Undo says why it stops instead of undoing something older.
                return (Action::Edit, vec![Change::Barrier(after.id)]);
            }
            let Some(old) = replaced.text else {
                return (Action::Edit, vec![Change::Barrier(after.id)]);
            };
            (Some(old.to_owned()), Some(new.to_owned()))
        }
    };
    // The same fields apart from the colour label and the edit time: a colour change.
    let mut same = after.clone();
    same.label = before.label;
    same.updated_at = before.updated_at;
    let colour_only =
        new.is_none() && old_trigger.is_none() && same == *before && after.label != before.label;
    let action = if colour_only {
        Action::Colour
    } else {
        Action::Edit
    };
    (
        action,
        vec![Change::Update {
            before: Box::new(Snap {
                // The formats the edit drops come back with it.
                formats: replaced.formats,
                blobs: replaced.blobs,
                text: old,
                trigger: old_trigger,
                ..snap(before)
            }),
            after: Box::new(Snap {
                formats: kept.cloned(),
                text: new,
                trigger: new_trigger,
                ..snap(after)
            }),
        }],
    )
}

/// What an edit replaced, for its Undo.
struct Replaced<'a> {
    /// The text it wrote over (`None`: the editor never read it).
    text: Option<&'a str>,
    /// The formats it dropped some of.
    formats: Option<Formats>,
    /// The bytes of the dropped formats that were stored as files.
    blobs: Vec<Vec<u8>>,
}

/// The bytes of the HTML and RTF files of `old` that `kept` no longer names. None when they are
/// more than the whole history may hold: Undo then brings the text back alone, and says so. (The
/// text's own bytes are kept as the step's text.)
fn dropped_blobs<S: Library>(store: &S, old: &Formats, kept: Option<&Formats>) -> Vec<Vec<u8>> {
    let mut left = crate::history::HISTORY_BYTE_BUDGET;
    let mut out = Vec::new();
    for format in old {
        let (Format::Html(content) | Format::Rtf(content)) = format else {
            continue;
        };
        if !matches!(content, Content::Blob { .. })
            || kept.is_some_and(|k| k.iter().any(|f| f == format))
        {
            continue;
        }
        let Ok(bytes) = snipdeck_store::BlobStore::read(store, content) else {
            continue;
        };
        let Some(rest) = left.checked_sub(bytes.len()) else {
            return Vec::new();
        };
        left = rest;
        out.push(bytes.into_owned());
    }
    out
}

/// Formats and the bytes of those of them held as blobs.
type Held = (Formats, Vec<Vec<u8>>);

/// The bytes of every blob `formats` refers to; `None` when one cannot be read.
fn blobs_of(store: &impl BlobStore, formats: &Formats) -> Option<Vec<Vec<u8>>> {
    crate::history::contents(formats)
        .into_iter()
        .filter(|c| matches!(c, Content::Blob { .. }))
        .map(|c| store.read(c).ok().map(std::borrow::Cow::into_owned))
        .collect()
}

/// The step of an edit that replaced an item's picture or file: the other fields as [`edit_step`]
/// records them, with the old and the new formats and their bytes. Undo stops, and says so, at a
/// content that could not be read and at a sensitive item's, which is never copied here.
fn replace_step(
    before: &Item,
    after: &Item,
    old: Option<Held>,
    new: Option<Held>,
    triggers: Option<(Option<Trigger>, Option<Trigger>)>,
) -> (Action, Vec<Change>) {
    if before.sensitive || after.sensitive {
        return (Action::Edit, vec![Change::Barrier(after.id)]);
    }
    // An Undo that could not put the old content back says so instead of keeping the new one.
    let (Some(old), Some(new)) = (old, new) else {
        return (Action::Edit, vec![Change::Barrier(after.id)]);
    };
    let (_, mut changes) = edit_step(
        before,
        after,
        Replaced {
            text: None,
            formats: None,
            blobs: Vec::new(),
        },
        None,
        None,
        triggers,
    );
    if let [Change::Update { before, after }] = changes.as_mut_slice() {
        (before.formats, before.blobs) = (Some(old.0), old.1);
        (after.formats, after.blobs) = (Some(new.0), new.1);
    }
    (Action::Edit, changes)
}

/// Where `item` sits and the group it is in, read before an edit moves it to another list.
fn left_place<R: ItemRepo + GroupRepo>(
    repo: &R,
    item: &Item,
) -> snipdeck_store::Result<(Seat, Option<Membership>)> {
    let seat = repo.seat(item.id)?;
    let runs = repo.groups_of(item.list_id)?;
    let group = runs
        .iter()
        .find(|r| r.items.contains(&item.id))
        .and_then(|r| Membership::of(&runs, r.group.id));
    Ok((seat, group))
}

/// The changes of an edit that also moved `after` out of the place `left`: Undo writes the old
/// fields back (which returns the item to the end of its old list, in no group), then puts it in
/// its old place, then in its old group; Redo moves it to the end of the new list as the edit
/// did. An edit that cannot be undone ([`Change::Barrier`]) stays as it is.
fn with_place(
    left: Option<(Seat, Option<Membership>)>,
    after: &Item,
    to: Seat,
    changes: Vec<Change>,
) -> Vec<Change> {
    let Some((from, group)) = left else {
        return changes;
    };
    if !matches!(changes.as_slice(), [Change::Update { .. }]) {
        return changes;
    }
    let mut all = vec![
        Change::Regroup {
            item: after.id,
            group,
        },
        Change::Place {
            id: after.id,
            from,
            to,
        },
    ];
    all.extend(changes);
    all
}

/// `formats` without the HTML and RTF.
fn without_rich(formats: &Formats) -> snipdeck_store::Result<Formats> {
    let kept: Vec<Format> = formats
        .iter()
        .filter(|f| !matches!(f, Format::Html(_) | Format::Rtf(_)))
        .cloned()
        .collect();
    Ok(Formats::new(kept)?)
}

/// The fields of an item the editor owns.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Fields {
    title: String,
    kind: ItemKind,
    list_id: ListId,
    tags: BTreeSet<TagId>,
    sensitive: bool,
    always_plain: bool,
    label: Option<ItemLabel>,
}

impl Fields {
    fn of(item: &Item) -> Self {
        Self {
            title: item.title.clone(),
            kind: item.kind,
            list_id: item.list_id,
            tags: item.tags.clone(),
            sensitive: item.sensitive,
            always_plain: item.always_plain,
            label: item.label,
        }
    }

    /// Writes onto `item` each field of `self` that differs from `opened` (the fields when the
    /// editor opened); tags by what was ticked or unticked, so tags added elsewhere stay.
    fn merge_onto(&self, opened: &Self, item: &mut Item) {
        if self.title != opened.title {
            item.title.clone_from(&self.title);
        }
        if self.kind != opened.kind {
            item.kind = self.kind;
        }
        if self.list_id != opened.list_id {
            item.list_id = self.list_id;
        }
        if self.sensitive != opened.sensitive {
            item.sensitive = self.sensitive;
        }
        if self.always_plain != opened.always_plain {
            item.always_plain = self.always_plain;
        }
        if self.label != opened.label {
            item.label = self.label;
        }
        for tag in self.tags.difference(&opened.tags) {
            item.tags.insert(*tag);
        }
        for tag in opened.tags.difference(&self.tags) {
            item.tags.remove(tag);
        }
    }
}

/// The title of the item that owns the first of these overlapping codes, for the "Saved, but" toast.
fn overlap_title<B: TriggerRepo + ItemRepo>(
    b: &B,
    codes: &[Trigger],
) -> snipdeck_store::Result<Option<String>> {
    let Some(code) = codes.first() else {
        return Ok(None);
    };
    Ok(match b.trigger_holder(code)? {
        Some(id) => Some(b.item(id)?.title),
        None => Some(String::new()),
    })
}

/// The new automatic title of a saved colour whose text this edit changes, while its title is still the
/// automatic one and the person did not touch it.
fn renamed_colour(
    slot: &ItemEditorSlot,
    input: &EditorInput,
    text: Option<&str>,
) -> Option<String> {
    let colour = |t: &str| snipdeck_colour::parse(t.trim()).ok();
    let old = colour(slot.original_text.as_deref()?)?;
    let new = colour(text?)?;
    let title = &slot.opened.as_ref()?.title;
    (*title == input.title && *title == snipdeck_colour::title_for(old))
        .then(|| snipdeck_colour::title_for(new))
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipdeck_core::{ItemLabel, ListId, Timestamp};

    fn item() -> Item {
        let at: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        Item::new(
            ListId::generate(),
            "Greeting".to_owned(),
            ItemKind::Text,
            at,
        )
    }

    fn replaced(text: Option<&str>) -> Replaced<'_> {
        Replaced {
            text,
            formats: None,
            blobs: Vec::new(),
        }
    }

    #[test]
    fn a_label_only_change_is_a_colour_step() {
        let before = item();
        let mut after = before.clone();
        after.label = Some(ItemLabel::Blue);
        let (action, changes) = edit_step(&before, &after, replaced(Some("hi")), None, None, None);
        assert_eq!(action, Action::Colour);
        assert_eq!(changes.len(), 1);
    }

    #[test]
    fn a_text_change_keeps_both_texts() {
        let before = item();
        let after = before.clone();
        let (action, changes) = edit_step(
            &before,
            &after,
            replaced(Some("old")),
            Some("new"),
            None,
            None,
        );
        assert_eq!(action, Action::Edit);
        let Change::Update {
            before: b,
            after: a,
        } = &changes[0]
        else {
            panic!("an update");
        };
        assert_eq!(
            (b.text.as_deref(), a.text.as_deref()),
            (Some("old"), Some("new"))
        );
    }

    #[test]
    fn a_sensitive_or_unknown_text_edit_is_a_barrier_not_nothing() {
        let before = item();
        let mut secret = before.clone();
        secret.sensitive = true;
        for (b, a, old) in [
            (&before, &secret, Some("old")),
            (&secret, &before, Some("old")),
            (&before, &before, None),
        ] {
            let (action, changes) = edit_step(b, a, replaced(old), Some("new"), None, None);
            assert_eq!(action, Action::Edit);
            assert_eq!(changes, vec![Change::Barrier(a.id)]);
        }
    }

    #[test]
    fn only_the_fields_changed_since_opening_are_applied() {
        let opened = Fields::of(&item());
        let mut now = item();
        now.label = Some(ItemLabel::Red);
        now.tags.insert(TagId::generate());
        let elsewhere_tag = *now.tags.iter().next().unwrap();
        let mut edit = opened.clone();
        edit.title = "Renamed".into();
        let added = TagId::generate();
        edit.tags.insert(added);
        edit.merge_onto(&opened, &mut now);
        assert_eq!(now.title, "Renamed");
        assert_eq!(
            now.label,
            Some(ItemLabel::Red),
            "colour set meanwhile stays"
        );
        assert!(
            now.tags.contains(&elsewhere_tag),
            "tag added meanwhile stays"
        );
        assert!(now.tags.contains(&added));
    }

    #[test]
    fn an_unticked_tag_is_removed_and_nothing_else_is_touched() {
        let mut base = item();
        let t = TagId::generate();
        base.tags.insert(t);
        let opened = Fields::of(&base);
        let mut edit = opened.clone();
        edit.tags.remove(&t);
        let mut now = base.clone();
        now.sensitive = true;
        edit.merge_onto(&opened, &mut now);
        assert_eq!(now.tags.len(), 0);
        assert!(now.sensitive, "an untouched field keeps its current value");
    }

    #[test]
    fn formats_without_rich_drop_html_and_rtf() {
        let inline = |b: &[u8]| {
            snipdeck_core::Content::Inline(snipdeck_core::Inline::new(b.to_vec()).unwrap())
        };
        let f = Formats::new(vec![
            Format::Text(inline(b"a")),
            Format::Html(inline(b"<b>a</b>")),
        ])
        .unwrap();
        let k = without_rich(&f).unwrap();
        assert!(k.iter().all(|x| matches!(x, Format::Text(_))));
    }
}
