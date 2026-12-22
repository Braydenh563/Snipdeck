//! The app-wide undo and redo: recording what an action changed, and applying a step back or
//! forward. The Main window and the Panel share one history (Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z and
//! the two header buttons); the toast's Undo button takes back the step it was shown for.

use snipdeck_core::{BoardId, Group, Item, ItemId, List, ListId, Placement, Tag, Timestamp};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_store::{
    Batch, BoardRepo, GroupDelete, GroupEnd, GroupRepo, ItemRepo, ListRepo, TagRepo, TrashRepo,
    Trashable, TriggerRepo,
};

use super::{Controller, Library, Toast, ToastKind, ToastMessage, failed};
use crate::{
    history::{
        Action, Change, Made, MadeItem, MadeList, Membership, Record, Snap, Spot, Step, contents,
    },
    host::ClipboardText,
};

/// What the Undo and Redo buttons show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HistoryView {
    /// What Undo would take back; `None` disables the button.
    pub undo: Option<Action>,
    /// What Redo would bring back; `None` disables the button.
    pub redo: Option<Action>,
}

/// An item's fields as a history snapshot (the content is left alone, and its preview, which is
/// content too, is not copied).
#[must_use]
pub(super) fn snap(item: &Item) -> Snap {
    Snap {
        item: Item {
            preview: String::new(),
            ..item.clone()
        },
        text: None,
        formats: None,
        blobs: Vec::new(),
        trigger: None,
    }
}

/// Whether the bytes of every text, HTML, RTF and picture format in `formats` are still stored
/// (blob files go when nothing refers to them for long enough). Checks the files' lengths only:
/// reading and hashing every blob would stall the UI thread at an undo.
fn readable(b: &impl snipdeck_store::BlobStore, formats: &snipdeck_core::Formats) -> bool {
    use snipdeck_core::Format;
    formats.iter().all(|format| match format {
        Format::Text(c) | Format::Html(c) | Format::Rtf(c) | Format::Png(c) => b.is_stored(c),
        Format::Files(files) => files.iter().all(|f| b.is_stored(f.content())),
    })
}

/// Where item `id` sits now: its list and the sibling before it.
///
/// # Errors
///
/// The item or its list could not be read.
pub(super) fn spot_of<R: ItemRepo>(repo: &R, id: ItemId) -> snipdeck_store::Result<Spot> {
    let list = repo.item(id)?.list_id;
    let items = repo.items(list)?;
    let at = items.iter().position(|i| i.id == id);
    let placement = match at.and_then(|n| n.checked_sub(1)).and_then(|n| items.get(n)) {
        Some(before) => Placement::After(before.id),
        None => Placement::First,
    };
    Ok((list, placement))
}

/// Moves `id` to `to` and records the changes that go with it: the exact seats before and
/// after, so Undo and Redo put the row back at its rank, not next to a neighbour that may have
/// a trashed row between; and, when it leaves its group, that group whole, because the last
/// member to leave takes the group with it.
///
/// # Errors
///
/// The move failed (nothing is recorded).
pub(super) fn move_recorded<R: ItemRepo + GroupRepo>(
    repo: &mut R,
    id: ItemId,
    list: ListId,
    at: Placement<ItemId>,
    changes: &mut Vec<Change>,
) -> snipdeck_store::Result<()> {
    let from = repo.seat(id)?;
    let was = match from.group {
        Some(group) => membership(repo, from.list, group, changes)?,
        None => None,
    };
    repo.move_item(id, list, at)?;
    let to = repo.seat(id)?;
    // Before the move, so Undo (which runs the changes backwards) puts the group back last.
    if was.is_some() && to.group != from.group {
        changes.push(Change::Regroup {
            item: id,
            group: was,
        });
    }
    changes.push(Change::Place { id, from, to });
    Ok(())
}

/// Group `id` of `list` with the groups it is nested in: from an earlier change of the same step
/// (which read it before the moves emptied it), else from the library.
fn membership<R: GroupRepo>(
    repo: &R,
    list: ListId,
    id: snipdeck_core::GroupId,
    changes: &[Change],
) -> snipdeck_store::Result<Option<Membership>> {
    let read = changes.iter().rev().find_map(|c| match c {
        Change::Regroup {
            group: Some(member),
            ..
        } if member.group.id == id => Some(member.clone()),
        _ => None,
    });
    match read {
        Some(member) => Ok(Some(member)),
        None => Ok(Membership::of(&repo.groups_of(list)?, id)),
    }
}

/// Writes `after` over the stored item (with `item` as it was) and records the change, when
/// anything differs.
///
/// # Errors
///
/// The write failed.
pub(super) fn update_recorded<R: ItemRepo>(
    repo: &mut R,
    before: &Item,
    after: &Item,
    changes: &mut Vec<Change>,
) -> snipdeck_store::Result<()> {
    repo.update_item(after, None)?;
    changes.push(Change::Update {
        before: Box::new(snap(before)),
        after: Box::new(snap(after)),
    });
    Ok(())
}

/// Removes the live `target` for good. One that is in the Trash stays there: the person put it
/// there, and only they delete it for good. Already gone is fine.
pub(super) fn erase(
    b: &mut Batch<'_>,
    target: Trashable,
    now: Timestamp,
) -> snipdeck_store::Result<()> {
    let not_found = |e: &snipdeck_store::Error| matches!(e, snipdeck_store::Error::NotFound { .. });
    match b.trash(target, now) {
        Ok(()) => b.purge_entry(target),
        Err(e) if not_found(&e) => Ok(()),
        Err(e) => Err(e),
    }
}

/// The most bytes of contents one creation step keeps for Redo; a bigger one cannot be redone.
const KEEP_LIMIT: usize = 16 << 20;

/// Keeps the items `only` names, or every item, of `list` whole (`None`: one is a secret or the
/// bytes are too many, so the step cannot be redone).
fn keep_items<S: Library>(
    store: &S,
    list: ListId,
    only: Option<&std::collections::HashSet<ItemId>>,
    budget: &mut usize,
) -> Option<Vec<(usize, MadeItem)>> {
    let items = store.items(list).ok()?;
    let runs = store.groups_of(list).ok()?;
    let mut kept = Vec::new();
    for (n, item) in items.iter().enumerate() {
        if only.is_some_and(|ids| !ids.contains(&item.id)) {
            continue;
        }
        if item.sensitive {
            return None;
        }
        let formats = store.formats(item.id).ok()?;
        let mut blobs = Vec::new();
        for content in contents(&formats) {
            match content {
                snipdeck_core::Content::Inline(inline) => {
                    *budget = budget.checked_sub(inline.as_bytes().len())?;
                }
                snipdeck_core::Content::Blob { .. } => {
                    let bytes = snipdeck_store::BlobStore::read(store, content).ok()?;
                    *budget = budget.checked_sub(bytes.len())?;
                    blobs.push(bytes.into_owned());
                }
            }
        }
        let at = n
            .checked_sub(1)
            .and_then(|p| items.get(p))
            .map_or(Placement::First, |before| Placement::After(before.id));
        let group = runs
            .iter()
            .find(|r| r.items.contains(&item.id))
            .and_then(|r| Membership::of(&runs, r.group.id));
        kept.push((
            n,
            MadeItem {
                item: item.clone(),
                formats,
                blobs,
                trigger: store.trigger_of(item.id).ok()?,
                at,
                group,
            },
        ));
    }
    Some(kept)
}

/// List `id` whole, with its items.
fn keep_list<S: Library>(store: &S, list: &List, budget: &mut usize) -> Option<MadeList> {
    let lists = store.lists(list.board_id).ok()?;
    let at = lists
        .iter()
        .position(|l| l.id == list.id)
        .and_then(|n| n.checked_sub(1))
        .and_then(|p| lists.get(p))
        .map_or(Placement::First, |before| Placement::After(before.id));
    let items = keep_items(store, list.id, None, budget)?
        .into_iter()
        .map(|(_, m)| m)
        .collect();
    Some(MadeList {
        list: list.clone(),
        at,
        items,
    })
}

/// What the creation `targets` made, kept whole before Undo erases it. `None` when it cannot be
/// kept: an item is a secret (no copy of it is held) or the bytes are too many.
fn keep_made<S: Library>(store: &S, targets: &[Trashable]) -> Option<Vec<Made>> {
    let mut budget = KEEP_LIMIT;
    let mut made = Vec::new();
    let mut items: Vec<(ListId, usize, MadeItem)> = Vec::new();
    // The item targets by list, so each list is read once however many of its items go.
    let mut by_list: Vec<(ListId, Vec<ItemId>)> = Vec::new();
    for target in targets {
        match *target {
            Trashable::Item(id) => {
                let list = store.item(id).ok()?.list_id;
                match by_list.iter_mut().find(|(l, _)| *l == list) {
                    Some((_, ids)) => ids.push(id),
                    None => by_list.push((list, vec![id])),
                }
            }
            Trashable::List(id) => {
                let list = store.list(id).ok()?;
                made.push(Made::List(Box::new(keep_list(store, &list, &mut budget)?)));
            }
            Trashable::Board(id) => {
                let board = store.board(id).ok()?;
                let boards = store.boards().ok()?;
                let at = boards
                    .iter()
                    .position(|b| b.id == id)
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|p| boards.get(p))
                    .map_or(Placement::First, |before| Placement::After(before.id));
                let lists = store
                    .lists(id)
                    .ok()?
                    .iter()
                    .map(|l| keep_list(store, l, &mut budget))
                    .collect::<Option<Vec<_>>>()?;
                made.push(Made::Board { board, at, lists });
            }
        }
    }
    for (list, ids) in by_list {
        for (n, m) in keep_items(store, list, Some(&ids.into_iter().collect()), &mut budget)? {
            items.push((list, n, m));
        }
    }
    // Boards, then lists, then items top to bottom: each is made after what it sits in or next to.
    made.sort_by_key(|m| u8::from(!matches!(m, Made::Board { .. })));
    items.sort_by_key(|(list, n, _)| (list.to_string(), *n));
    made.extend(items.into_iter().map(|(_, _, m)| Made::Item(Box::new(m))));
    Some(made)
}

/// Makes `made` again, as it was.
fn remake(b: &mut Batch<'_>, made: &Made) -> snipdeck_store::Result<()> {
    match made {
        Made::Item(m) => remake_item(b, m),
        Made::List(l) => remake_list(b, l),
        Made::Board { board, at, lists } => {
            or_first(b.insert_board(board, *at), || {
                b.insert_board(board, Placement::First)
            })?;
            for list in lists {
                remake_list(b, list)?;
            }
            Ok(())
        }
    }
}

fn remake_list(b: &mut Batch<'_>, made: &MadeList) -> snipdeck_store::Result<()> {
    or_first(b.insert_list(&made.list, made.at), || {
        b.insert_list(&made.list, Placement::First)
    })?;
    for item in &made.items {
        remake_item(b, item)?;
    }
    Ok(())
}

fn remake_item(b: &mut Batch<'_>, made: &MadeItem) -> snipdeck_store::Result<()> {
    for bytes in &made.blobs {
        snipdeck_store::BlobStore::put(b, bytes.clone())?;
    }
    // A tag deleted since stays gone.
    let mut item = made.item.clone();
    let live: std::collections::BTreeSet<_> = b.tags()?.into_iter().map(|t| t.id).collect();
    item.tags.retain(|t| live.contains(t));
    or_first(b.insert_item(&item, &made.formats, made.at), || {
        // In its group, or it would split the group from the top of the list.
        let runs = b.groups_of(item.list_id)?;
        let member = made.group.iter();
        let mut chain = member.flat_map(|m| std::iter::once(&m.group).chain(&m.up));
        let last = chain.find_map(|g| runs.iter().find(|r| r.group.id == g.id)?.run.last());
        let at = last.map_or(Placement::First, |id| Placement::After(*id));
        b.insert_item(&item, &made.formats, at)
    })?;
    if let Some(trigger) = &made.trigger {
        // A code another item took in the meantime stays with that item.
        match b.set_trigger(item.id, Some(trigger)) {
            Ok(_)
            | Err(
                snipdeck_store::Error::TriggerTaken(_) | snipdeck_store::Error::SensitiveTrigger,
            ) => {}
            Err(e) => return Err(e),
        }
    }
    regroup(b, item.id, made.group.as_ref())
}

/// `first`, or `again` when what it was placed next to is gone since.
fn or_first(
    first: snipdeck_store::Result<()>,
    again: impl FnOnce() -> snipdeck_store::Result<()>,
) -> snipdeck_store::Result<()> {
    match first {
        Err(snipdeck_store::Error::NotFound { .. }) => again(),
        other => other,
    }
}

/// Applies one change inside a transaction. `plain` is set when the formats a change had to put
/// back were gone, so only the text could be written.
fn apply(
    b: &mut Batch<'_>,
    change: &Change,
    now: Timestamp,
    plain: &mut bool,
) -> snipdeck_store::Result<()> {
    match change {
        Change::Trash(targets) => {
            for t in targets {
                b.trash(*t, now)?;
            }
        }
        Change::Restore(targets) | Change::Create(targets) => {
            for t in targets {
                b.restore_reporting(*t)?;
            }
        }
        Change::Erase(targets) => {
            for t in targets {
                erase(b, *t, now)?;
            }
        }
        Change::Recreate(made) => made.iter().try_for_each(|m| remake(b, m))?,
        Change::Update { after, .. } => put_back(b, after, plain)?,
        Change::Place { id, to, .. } => b.seat_item(*id, *to)?,
        Change::Group {
            group,
            members,
            children,
        } => {
            // A plain top-level group is made as in the first place (its members gather); one
            // with a parent or children is made again exactly where it was, without moving a row.
            if group.parent.is_none() && children.is_empty() {
                b.create_group(group, members)?;
            } else {
                let mut group = group.clone();
                // The group it was nested under may be gone since: it comes back at the top.
                if group
                    .parent
                    .is_some_and(|p| !group_exists(b, group.list_id, p))
                {
                    group.parent = None;
                }
                b.restore_group(&group, members, children)?;
            }
        }
        Change::Ungroup { group, .. } => b.delete_group(group.id, GroupDelete::Keep)?,
        Change::Reparent { group, to, .. } => b.reparent_group(*group, to.0, to.1)?,
        Change::Rename { after, .. } => b.update_group(after)?,
        Change::MoveRun { group, to, .. } => b.move_run(*group, *to)?,
        Change::Join { item, group, .. } => b.join_group(*item, *group, GroupEnd::First)?,
        Change::Leave {
            item,
            from,
            from_group,
            ..
        } => {
            b.seat_item(*item, *from)?;
            regroup(b, *item, from_group.as_ref())?;
        }
        Change::Regroup { item, group } => regroup(b, *item, group.as_ref())?,
        Change::Rewrite { after, .. } => match after {
            Record::Tag(tag) => b.update_tag(tag)?,
            Record::List(list) => b.update_list(list)?,
            Record::Board(board) => b.update_board(board)?,
        },
        Change::MoveList { id, to, .. } => b.move_list(*id, to.0, to.1)?,
        Change::MoveBoard { id, to, .. } => b.move_board(*id, *to)?,
        Change::DropTag { tag, .. } => match b.delete_tag(tag.id) {
            Ok(()) | Err(snipdeck_store::Error::NotFound { .. }) => {}
            Err(e) => return Err(e),
        },
        Change::MakeTag { tag, items } => make_tag(b, tag, items)?,
        Change::LinkTag { tag, items } => b.link_tag(*tag, items)?,
        Change::UnlinkTag { tag, items } => match b.unlink_tag(*tag, items) {
            // The tag is gone since (a later step is undone first, so it normally is not).
            Ok(()) | Err(snipdeck_store::Error::NotFound { .. }) => {}
            Err(e) => return Err(e),
        },
        Change::Barrier(_) => {}
    }
    Ok(())
}

/// Puts the item of an edit back as `after` has it (see [`apply`] for `plain`).
fn put_back(b: &mut Batch<'_>, after: &Snap, plain: &mut bool) -> snipdeck_store::Result<()> {
    // A tag deleted since stays gone: the item takes the rest of the snapshot.
    let mut item = after.item.clone();
    let live: std::collections::BTreeSet<_> = b.tags()?.into_iter().map(|t| t.id).collect();
    item.tags.retain(|t| live.contains(t));
    item.preview = preview_after(b, after)?;
    // The files the edit left without an owner were deleted with it: put back first.
    if after.formats.is_some() {
        let text = after.text.as_ref().map(|t| t.as_bytes().to_vec());
        for bytes in after.blobs.iter().cloned().chain(text) {
            snipdeck_store::BlobStore::put(b, bytes)?;
        }
    }
    let formats = match (after.formats.as_ref(), after.text.as_deref()) {
        // The formats the edit dropped, while all their bytes are still stored.
        (Some(kept), _) if readable(b, kept) => Some(kept.clone()),
        (kept, Some(text)) => {
            *plain |= kept.is_some();
            Some(snipdeck_core::Formats::new(vec![
                snipdeck_core::Format::Text(snipdeck_store::BlobStore::put(
                    b,
                    text.as_bytes().to_vec(),
                )?),
            ])?)
        }
        (kept, None) => {
            // The formatting is gone from the disk and was too big to keep.
            *plain |= kept.is_some();
            None
        }
    };
    b.update_item(&item, formats.as_ref())?;
    if let Some(trigger) = &after.trigger {
        // A code another item took in the meantime stays with that item.
        match b.set_trigger(after.item.id, trigger.as_ref()) {
            Ok(_)
            | Err(
                snipdeck_store::Error::TriggerTaken(_) | snipdeck_store::Error::SensitiveTrigger,
            ) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// The preview of the item `after` puts back: of the text it writes, else the one the library
/// has, unless the item goes from sensitive (which keeps none) to not sensitive.
fn preview_after(b: &Batch<'_>, after: &Snap) -> snipdeck_store::Result<String> {
    let item = &after.item;
    if item.sensitive {
        return Ok(String::new());
    }
    if let Some(text) = &after.text {
        return Ok(Item::preview_of(text, false));
    }
    let stored = b.item(item.id)?;
    if !stored.sensitive {
        return Ok(stored.preview);
    }
    Ok(match crate::usecase::item_text(b, item.id) {
        Ok(Some(text)) => Item::preview_of(&text, false),
        Err(crate::usecase::UseError::Store(e)) => return Err(e),
        Ok(None) | Err(_) => String::new(),
    })
}

/// Whether group `id` exists in `list` now.
fn group_exists(
    b: &mut Batch<'_>,
    list: snipdeck_core::ListId,
    id: snipdeck_core::GroupId,
) -> bool {
    b.groups_of(list)
        .is_ok_and(|runs| runs.iter().any(|r| r.group.id == id))
}

/// Brings `tag` back on `items` (the ones still stored). A tag another one took the name of in the
/// meantime is not made twice: the items take that one.
fn make_tag(b: &mut Batch<'_>, tag: &Tag, items: &[ItemId]) -> snipdeck_store::Result<()> {
    let mut tag = tag.clone();
    // The tag it was nested under may be gone since: it comes back at the top.
    if tag
        .parent
        .is_some_and(|p| !b.tags().is_ok_and(|all| all.iter().any(|t| t.id == p)))
    {
        tag.parent = None;
    }
    let tag = &tag;
    let id = match b.insert_tag(tag) {
        Ok(()) | Err(snipdeck_store::Error::AlreadyExists { .. }) => tag.id,
        Err(snipdeck_store::Error::TagExists(_)) => b
            .tags()?
            .into_iter()
            .find(|t| {
                t.id == tag.id
                    || snipdeck_store::name_key(t.name.as_str())
                        == snipdeck_store::name_key(tag.name.as_str())
            })
            .map_or(tag.id, |t| t.id),
        Err(e) => return Err(e),
    };
    b.link_tag(id, items)
}

/// Whether a store error will repeat however often the step is tried again (the thing it names is
/// gone), as opposed to a busy or full disk that may clear.
fn permanent(error: &snipdeck_store::Error) -> bool {
    use snipdeck_store::Error as E;
    matches!(
        error,
        E::NotFound { .. }
            | E::AlreadyExists { .. }
            | E::TagExists(_)
            | E::TagParent
            | E::GroupParent
            | E::Invalid(_)
            | E::Core(_)
            | E::BlobCorrupt { .. }
            // The store will refuse the same board every time (M4): the step can never be undone.
            | E::HomeBoard
            | E::LastBoard
    )
}

/// Whether `done` failed because something it names is gone. Any other error stays one.
fn gone(done: snipdeck_store::Result<()>) -> snipdeck_store::Result<bool> {
    match done {
        Ok(()) => Ok(false),
        Err(snipdeck_store::Error::NotFound { .. }) => Ok(true),
        Err(e) => Err(e),
    }
}

/// Puts `item` in exactly `member.group` (made again, with the item alone, if it was emptied and
/// pruned since, and the groups it was nested in with it) or in none, leaving its position alone.
fn regroup<B: GroupRepo>(
    b: &mut B,
    item: ItemId,
    member: Option<&Membership>,
) -> snipdeck_store::Result<()> {
    let Some(member) = member else {
        return b.set_item_group(item, None);
    };
    if !gone(b.set_item_group(item, Some(member.group.id)))? {
        return Ok(());
    }
    // The group is gone: make it again, outermost missing group first, each one around the item
    // alone (a group it was nested in that is gone too is made again as well). One that holds
    // only trashed rows is still there, though the list no longer shows it.
    let chain: Vec<&Group> = std::iter::once(&member.group).chain(&member.up).collect();
    let mut inside = None;
    for group in chain.into_iter().rev() {
        if gone(b.set_item_group(item, Some(group.id)))? {
            let mut group = group.clone();
            group.parent = inside;
            b.set_item_group(item, inside)?;
            b.create_group(&group, &[item])?;
        }
        inside = Some(group.id);
    }
    Ok(())
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// What the Undo and Redo buttons show now.
    #[must_use]
    pub fn history_view(&self) -> HistoryView {
        HistoryView {
            undo: self.history.next_undo(),
            redo: self.history.next_redo(),
        }
    }

    /// Records a finished action as one step. Returns the step's id.
    pub(super) fn record_step(&mut self, action: Action, changes: Vec<Change>) -> Option<u64> {
        self.recent_deleted = false;
        let id = self.history.record(action, changes);
        // A toast's Undo for an older step goes once this one touches the same things: taking
        // the older step back alone would take part of this one back with it.
        if self
            .undo
            .as_ref()
            .is_some_and(|undo| !self.history.can_undo(undo.step))
        {
            self.undo = None;
        }
        id
    }

    /// Records the new `items` of one save as one step, with `list` when the save made that too (the first
    /// colour saved makes "Saved colours"): Undo takes all of it. Returns the step's id.
    pub(super) fn record_add(&mut self, items: &[ItemId], list: Option<ListId>) -> Option<u64> {
        let made = list.map(|list| Change::Create(vec![Trashable::List(list)]));
        let changes = made
            .into_iter()
            .chain([Change::Create(item_targets(items))])
            .collect();
        self.record_step(Action::Add, changes)
    }

    /// Makes `moves` in one transaction (all of them or none). Returns the changes to record.
    ///
    /// # Errors
    ///
    /// A move failed; nothing moved.
    pub(super) fn move_items(
        &mut self,
        moves: &[(ItemId, ListId, Placement<ItemId>)],
    ) -> snipdeck_store::Result<Vec<Change>> {
        let mut changes = Vec::new();
        self.store.atomically(|b| {
            changes.clear();
            for (id, list, at) in moves {
                move_recorded(b, *id, *list, *at, &mut changes)?;
            }
            Ok(())
        })?;
        Ok(changes)
    }

    /// Forgets the whole history (the library changed in a way steps cannot follow).
    pub(super) fn clear_history(&mut self) {
        self.history.clear();
    }

    /// Ctrl+Z: takes back the latest step. An edit that cannot be undone stops it once and says so.
    pub fn undo(&mut self) {
        self.undo_step(None);
    }

    /// Ctrl+Z in the Main window: see `undo_unless_recent`.
    pub fn main_undo_key(&mut self) {
        self.undo_unless_recent(self.main.section() == crate::main_window::Section::Recent);
    }

    /// Ctrl+Z in the Panel: see `undo_unless_recent`.
    pub fn panel_undo_key(&mut self) {
        self.undo_unless_recent(self.session.recent_open);
    }

    /// [`undo`](Self::undo), but not while Recent is on screen (`shown`) and a delete there was
    /// the last thing done: that is what the user means, no copy of it is kept, and taking back
    /// an older step instead would change something they are not looking at.
    fn undo_unless_recent(&mut self, shown: bool) {
        if shown && self.recent_deleted {
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::RecentDeleteKept,
            });
        } else {
            self.undo();
        }
    }

    /// The Undo button or menu row, which names the step it takes back ([`History::next_undo`]):
    /// edits that cannot be undone are not named, so they are passed.
    ///
    /// [`History::next_undo`]: crate::history::History::next_undo
    pub fn undo_named(&mut self) {
        if self.history.next_undo().is_none() {
            return;
        }
        while let Some(id) = self
            .history
            .peek_undo(None)
            .filter(|s| s.is_barrier())
            .map(|s| s.id)
        {
            self.history.forget_barrier(id);
        }
        self.undo_step(None);
    }

    /// Ctrl+Y or Ctrl+Shift+Z, or the Redo button: brings back the step Undo took back last.
    pub fn redo(&mut self) {
        self.main_fresh();
        let Some(step) = self.history.peek_redo().cloned() else {
            return;
        };
        let now = self.clock.now();
        let marks = self.lost_marks();
        let done = self.store.atomically(|b| {
            for change in &step.changes {
                apply(b, change, now, &mut false)?;
            }
            Ok(())
        });
        if done.is_ok() {
            self.restore_marks(&marks);
        }
        self.library_changed();
        let action = step.action;
        match done {
            Ok(()) => {
                self.history.redone();
                self.recent_deleted = false;
                self.show_toast(Toast {
                    kind: ToastKind::Neutral,
                    message: ToastMessage::Redone { action },
                });
                self.protect_typed_text(&step.items());
            }
            Err(e) if permanent(&e) => {
                // What the step needs is gone for good: it cannot come back, and says so.
                self.history.drop_redo();
                self.show_toast(Toast {
                    kind: ToastKind::Danger,
                    message: ToastMessage::HistoryStepLost,
                });
            }
            // Busy, full disk and the like: the step stays for another try.
            Err(_) => self.show_toast(failed()),
        }
    }

    /// What an undone step says: "Restored board “Work”" for a lone board delete, "Restored 2
    /// items" for the other deletes, else "Undid …".
    fn undone_delete_message(&self, step: &Step) -> ToastMessage {
        if let Some(name) = lone_board(step)
            .and_then(|id| self.store.board(id).ok())
            .map(|board| board.name.as_str().to_owned())
        {
            return ToastMessage::BoardRestored { name };
        }
        restored_count(step).map_or(
            ToastMessage::Undone {
                action: step.action,
            },
            |count| ToastMessage::Restored { count },
        )
    }

    /// Puts the Panel's selection and the Main window's cursor on the restored item, when it is shown.
    fn select_restored(&mut self, id: ItemId) {
        self.model.select_item(id);
        let at = self
            .main
            .rows()
            .iter()
            .position(|r| r.key == crate::main_window::Key::Item(id));
        if let Some(at) = at {
            self.main.set_cursor(at);
        }
    }

    /// Takes back step `id` (the latest when `None`). The step leaves the stack only when it was
    /// taken back, or can never be (what it needs is gone); a failure that may pass keeps it.
    pub(super) fn undo_step(&mut self, id: Option<u64>) {
        self.recent_deleted = false;
        self.main_fresh();
        let Some(step) = self.history.peek_undo(id).cloned() else {
            return;
        };
        if step.is_barrier() {
            // The text of a sensitive item is not kept: the edit stays, and Undo says why it
            // stopped. Older steps of the same item go with the marker: they hold the item as
            // it was before the edit, and taking one back would overwrite or expose the secret.
            self.history.forget_barrier(step.id);
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::UndoStopped,
            });
            return;
        }
        let now = self.clock.now();
        // What a creation made and is still live: what the person put in the Trash stays there.
        let targets: Vec<Trashable> = undo_targets(&self.store, &step)
            .into_iter()
            .filter(|t| match *t {
                Trashable::Item(id) => self.store.item(id).is_ok(),
                Trashable::List(id) => self.store.list(id).is_ok(),
                Trashable::Board(id) => self.store.board(id).is_ok(),
            })
            .collect();
        if step.is_creation() && targets.is_empty() {
            self.history.drop_undo(step.id);
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::AddAlreadyTrashed,
            });
            return;
        }
        // A creation is kept whole before it is erased, so that Redo can make it again. One that
        // cannot be kept (a secret, too many bytes, or a list with something of its own in the
        // Trash) is not erased for good with no Redo and no word: it goes to the Trash, and the
        // toast says so (audit 4 M5).
        let holds_trashed = |t: &Trashable| self.store.holds_trashed(*t).unwrap_or(true);
        let made = (step.is_creation() && !targets.iter().any(holds_trashed))
            .then(|| keep_made(&self.store, &targets))
            .flatten();
        let to_trash = step.is_creation() && made.is_none();
        let changes = if to_trash {
            vec![Change::Trash(targets.clone())]
        } else {
            undo_changes_for(&step, &targets)
        };
        // Counted before the trash: a trashed list or board no longer answers for its items.
        let trashed_items = if to_trash {
            item_count(&self.store, &targets)
        } else {
            0
        };
        let mut plain = false;
        let marks = self.lost_marks();
        let done = self.store.atomically(|b| {
            for change in &changes {
                apply(b, change, now, &mut plain)?;
            }
            Ok(())
        });
        match done {
            Ok(()) => {
                let message = if to_trash {
                    ToastMessage::ItemsTrashed {
                        count: trashed_items,
                    }
                } else if plain {
                    // Not the usual "Undid …": the formatting did not come back.
                    ToastMessage::UndoneAsText {
                        action: step.action,
                    }
                } else {
                    self.undone_delete_message(&step)
                };
                self.history.undone(step.id, made);
                self.restore_marks(&marks);
                self.forget_colour_home(&targets);
                self.show_toast(Toast {
                    kind: ToastKind::Success,
                    message,
                });
                self.library_changed();
                self.protect_typed_text(&step.items());
                if !to_trash && let Some(id) = first_restored_item(&step) {
                    self.select_restored(id);
                }
            }
            Err(e) => {
                if permanent(&e) {
                    self.history.drop_undo(step.id);
                    self.show_toast(Toast {
                        kind: ToastKind::Danger,
                        message: ToastMessage::HistoryStepLost,
                    });
                } else {
                    self.show_toast(super::failed());
                }
                self.refresh_logged("a failed undo");
            }
        }
    }

    /// The home list of the colours went with the undone save that made it: the next save makes
    /// it again.
    fn forget_colour_home(&mut self, gone: &[Trashable]) {
        let home = self.settings.colour_save_list.as_deref();
        let went = gone.iter().any(|t| match t {
            Trashable::List(id) => home == Some(id.to_string().as_str()),
            _ => false,
        });
        if went {
            self.update_settings(|s| s.colour_save_list = None);
        }
    }

    /// Forgets what the history says about anything a purge removed (an item, a list or a
    /// board), in both stacks; the rest of the history stays.
    pub(super) fn prune_history(&mut self) {
        let store = &self.store;
        // What Redo will make again is not stored until then, and steps after it need it.
        let to_make = self.history.made_by_redo();
        self.history.forget_gone(|t| {
            !to_make.contains(&t) && !snipdeck_store::TrashRepo::is_stored(store, t).unwrap_or(true)
        });
    }
}

/// What the changes of creation `step` made.
fn creation_targets(step: &Step) -> Vec<Trashable> {
    step.changes
        .iter()
        .flat_map(|c| match c {
            Change::Create(t) => t.clone(),
            _ => Vec::new(),
        })
        .collect()
}

/// What undoing creation step `step` removes. An import (audit 4 M4), or a save that made its
/// list, names the items it added: a board or list it made goes only when everything left in it
/// is one of those, so what was put there afterwards is not erased for good; the items of a
/// container that stays are removed one by one. Any other creation removes exactly what it made.
fn undo_targets<S: Library>(store: &S, step: &Step) -> Vec<Trashable> {
    let all = creation_targets(step);
    if !step.action.names_contents() || !step.is_creation() {
        return all;
    }
    let imported: std::collections::HashSet<ItemId> = all
        .iter()
        .filter_map(|t| match t {
            Trashable::Item(id) => Some(*id),
            _ => None,
        })
        .collect();
    // The lists the import made (named by the step): an empty one the person made in an
    // imported board is not among them.
    let made_lists: std::collections::HashSet<ListId> = all
        .iter()
        .filter_map(|t| match t {
            Trashable::List(id) => Some(*id),
            _ => None,
        })
        .collect();
    let boards: std::collections::HashSet<_> = all
        .iter()
        .filter_map(|t| match t {
            Trashable::Board(id) => Some(*id),
            _ => None,
        })
        .collect();
    let all_imported = |list: ListId| {
        made_lists.contains(&list)
            && store
                .items(list)
                .is_ok_and(|items| items.iter().all(|i| imported.contains(&i.id)))
    };
    let mut targets = Vec::new();
    let mut covered = std::collections::HashSet::new();
    let cover = |list: ListId, covered: &mut std::collections::HashSet<ItemId>| {
        for item in store.items(list).unwrap_or_default() {
            covered.insert(item.id);
        }
    };
    for target in &all {
        match *target {
            Trashable::Board(id) => {
                let lists = store.lists(id).unwrap_or_default();
                if lists.iter().all(|l| all_imported(l.id)) {
                    targets.push(Trashable::Board(id));
                    for l in &lists {
                        cover(l.id, &mut covered);
                    }
                } else {
                    for l in lists.iter().filter(|l| all_imported(l.id)) {
                        targets.push(Trashable::List(l.id));
                        cover(l.id, &mut covered);
                    }
                }
            }
            // A list of an imported board was handled with its board.
            Trashable::List(id)
                if all_imported(id)
                    && !store.list(id).is_ok_and(|l| boards.contains(&l.board_id)) =>
            {
                targets.push(Trashable::List(id));
                cover(id, &mut covered);
            }
            Trashable::List(_) | Trashable::Item(_) => {}
        }
    }
    targets.extend(
        imported
            .iter()
            .filter(|id| !covered.contains(*id))
            .map(|id| Trashable::Item(*id)),
    );
    targets
}

/// How many items `targets` hold (a list or board counts the items in it, not itself).
fn item_count<S: Library>(store: &S, targets: &[Trashable]) -> usize {
    let in_list = |list: ListId| store.items(list).map_or(0, |items| items.len());
    targets
        .iter()
        .map(|t| match *t {
            Trashable::Item(_) => 1,
            Trashable::List(id) => in_list(id),
            Trashable::Board(id) => store
                .lists(id)
                .unwrap_or_default()
                .iter()
                .map(|l| in_list(l.id))
                .sum(),
        })
        .sum()
}

/// The changes that undo `step`: its own inverse, or for a creation the removal of `targets`.
fn undo_changes_for(step: &Step, targets: &[Trashable]) -> Vec<Change> {
    if step.is_creation() {
        vec![Change::Erase(targets.to_vec())]
    } else {
        step.undo_changes()
    }
}

/// How many Trash entries a delete step took, so its undo says "Restored 3 items".
fn restored_count(step: &Step) -> Option<usize> {
    if step.action != Action::Delete {
        return None;
    }
    Some(
        step.changes
            .iter()
            .map(|c| match c {
                Change::Trash(t) => t.len(),
                _ => 0,
            })
            .sum(),
    )
}

/// The board a Delete step took to the Trash, when that was all it did (a board's own delete).
fn lone_board(step: &Step) -> Option<BoardId> {
    if step.action != Action::Delete {
        return None;
    }
    match step.changes.as_slice() {
        [Change::Trash(targets)] => match targets.as_slice() {
            [Trashable::Board(id)] => Some(*id),
            _ => None,
        },
        _ => None,
    }
}

/// The first item an undone Delete brought back (blind 4, L13).
fn first_restored_item(step: &Step) -> Option<ItemId> {
    if step.action != Action::Delete {
        return None;
    }
    step.changes.iter().find_map(|c| match c {
        Change::Trash(targets) => targets.iter().find_map(|t| match t {
            Trashable::Item(id) => Some(*id),
            _ => None,
        }),
        _ => None,
    })
}

/// The trash targets of items.
pub(super) fn item_targets(items: &[ItemId]) -> Vec<Trashable> {
    items.iter().map(|id| Trashable::Item(*id)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M4: a step the store refuses for good (the home board, the last board) is dropped, so it
    /// cannot sit on top of the history and fail every Ctrl+Z that follows.
    #[test]
    fn a_refusal_that_will_repeat_drops_the_step() {
        use snipdeck_store::Error as E;
        assert!(permanent(&E::HomeBoard));
        assert!(permanent(&E::LastBoard));
        assert!(!permanent(&E::Corrupt("busy".to_owned())));
    }

    #[test]
    fn a_delete_step_counts_its_trash_entries() {
        let step = Step {
            id: 1,
            action: Action::Delete,
            changes: vec![Change::Trash(item_targets(&[
                ItemId::generate(),
                ItemId::generate(),
            ]))],
        };
        assert_eq!(restored_count(&step), Some(2));
        let other = Step {
            action: Action::Pin,
            ..step
        };
        assert_eq!(restored_count(&other), None);
    }

    #[test]
    fn a_board_delete_step_is_a_lone_board() {
        let board = BoardId::generate();
        let step = Step {
            id: 1,
            action: Action::Delete,
            changes: vec![Change::Trash(vec![Trashable::Board(board)])],
        };
        assert_eq!(lone_board(&step), Some(board));
        let with_item = Step {
            changes: vec![Change::Trash(vec![
                Trashable::Board(board),
                Trashable::Item(ItemId::generate()),
            ])],
            ..step
        };
        assert_eq!(lone_board(&with_item), None, "an item with it: counted");
    }

    /// A tag that is made again after another took its name, as the store compares names
    /// (case folded, so "STRASSE" is "Straße"), goes on the items as that one.
    #[test]
    fn a_tag_whose_name_was_taken_is_found_by_the_stores_rule() {
        use snipdeck_core::{Board, Item, ItemKind, List, Name, Placement, Tag, Timestamp};
        use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store, TagRepo};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let name = |s: &str| Name::new(s).unwrap();
        let mut store = Store::open_in_memory().unwrap();
        let board = Board::new(name("B"), now);
        store.insert_board(&board, Placement::Last).unwrap();
        let list = List::new(board.id, name("L"), now);
        store.insert_list(&list, Placement::Last).unwrap();
        let item = Item::new(list.id, "a".to_owned(), ItemKind::Text, now);
        let formats = snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(
            snipdeck_core::Content::Inline(snipdeck_core::Inline::new(b"x".to_vec()).unwrap()),
        )])
        .unwrap();
        store.insert_item(&item, &formats, Placement::Last).unwrap();
        let taken = Tag::new(name("STRASSE"));
        store.insert_tag(&taken).unwrap();
        let gone = Tag::new(name("Straße"));
        store
            .atomically(|b| make_tag(b, &gone, &[item.id]))
            .unwrap();
        assert_eq!(
            store
                .item(item.id)
                .unwrap()
                .tags
                .into_iter()
                .collect::<Vec<_>>(),
            [taken.id]
        );
    }

    #[test]
    fn keeping_many_items_from_several_lists_keeps_each_list_s_order() {
        use snipdeck_core::{Board, Item, ItemKind, List, Name, Placement, Timestamp};
        use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let name = |s: &str| Name::new(s).unwrap();
        let mut store = Store::open_in_memory().unwrap();
        let board = Board::new(name("B"), now);
        store.insert_board(&board, Placement::Last).unwrap();
        let mut ids = Vec::new();
        for l in ["L", "M"] {
            let list = List::new(board.id, name(l), now);
            store.insert_list(&list, Placement::Last).unwrap();
            for n in 0..4 {
                let item = Item::new(list.id, format!("{l}{n}"), ItemKind::Text, now);
                let formats = snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(
                    snipdeck_core::Content::Inline(
                        snipdeck_core::Inline::new(b"x".to_vec()).unwrap(),
                    ),
                )])
                .unwrap();
                store.insert_item(&item, &formats, Placement::Last).unwrap();
                ids.push(Trashable::Item(item.id));
            }
        }
        // Targets out of order and across both lists.
        ids.reverse();
        let made = keep_made(&store, &ids).unwrap();
        let kept: Vec<String> = made
            .iter()
            .map(|m| match m {
                Made::Item(i) => i.item.title.clone(),
                _ => panic!("an item"),
            })
            .collect();
        assert_eq!(kept.len(), 8);
        for list in ["L", "M"] {
            let of: Vec<&String> = kept.iter().filter(|t| t.starts_with(list)).collect();
            assert_eq!(
                of,
                (0..4)
                    .map(|n| format!("{list}{n}"))
                    .collect::<Vec<_>>()
                    .iter()
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn inline_contents_count_toward_the_redo_limit() {
        use snipdeck_core::{Board, Item, ItemKind, List, Name, Placement, Timestamp};
        use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let name = |s: &str| Name::new(s).unwrap();
        let mut store = Store::open_in_memory().unwrap();
        let board = Board::new(name("B"), now);
        store.insert_board(&board, Placement::Last).unwrap();
        let list = List::new(board.id, name("L"), now);
        store.insert_list(&list, Placement::Last).unwrap();
        let text = snipdeck_core::Inline::new(vec![b'x'; 64 << 10]).unwrap();
        let formats = snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(
            snipdeck_core::Content::Inline(text),
        )])
        .unwrap();
        for n in 0..=KEEP_LIMIT / (64 << 10) {
            let item = Item::new(list.id, n.to_string(), ItemKind::Text, now);
            store.insert_item(&item, &formats, Placement::Last).unwrap();
        }
        assert_eq!(keep_made(&store, &[Trashable::List(list.id)]), None);
    }

    /// Audit 4 M4: an import's undo removes a list it made only when nothing else is in it; what
    /// was put in afterwards stays, and the imported items of that list go one by one.
    #[test]
    fn an_imports_undo_leaves_what_was_added_to_its_lists_afterwards() {
        use snipdeck_core::{Board, Item, ItemKind, List, Name, Placement, Timestamp};
        use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let name = |s: &str| Name::new(s).unwrap();
        let mut store = Store::open_in_memory().unwrap();
        let board = Board::new(name("B"), now);
        store.insert_board(&board, Placement::Last).unwrap();
        let list = List::new(board.id, name("L"), now);
        store.insert_list(&list, Placement::Last).unwrap();
        let text = |title: &str| {
            let item = Item::new(list.id, title.to_owned(), ItemKind::Text, now);
            let content =
                snipdeck_core::Content::Inline(snipdeck_core::Inline::new(b"x".to_vec()).unwrap());
            let formats =
                snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(content)]).unwrap();
            (item, formats)
        };
        let (imported, f) = text("imported");
        store.insert_item(&imported, &f, Placement::Last).unwrap();
        let step = Step {
            id: 1,
            action: Action::Restore,
            changes: vec![
                Change::Create(vec![Trashable::List(list.id)]),
                Change::Create(vec![Trashable::Item(imported.id)]),
            ],
        };
        assert_eq!(
            undo_targets(&store, &step),
            [Trashable::List(list.id)],
            "nothing else is in the list: it goes whole"
        );
        let (mine, f) = text("mine");
        store.insert_item(&mine, &f, Placement::Last).unwrap();
        assert_eq!(
            undo_targets(&store, &step),
            [Trashable::Item(imported.id)],
            "the person's item keeps the list; only the imported item goes"
        );
        assert_eq!(
            item_count(&store, &[Trashable::List(list.id)]),
            2,
            "a list counts its items"
        );
        assert_eq!(
            item_count(&store, &[Trashable::Board(board.id)]),
            2,
            "a board counts the items of its lists"
        );
        assert_eq!(item_count(&store, &[Trashable::Item(mine.id)]), 1);
    }

    /// An empty list the person made in an imported board is not the import's: the board stays
    /// and only the imported list goes (audit 4 M4).
    #[test]
    fn an_empty_list_the_person_made_keeps_the_imported_board() {
        use snipdeck_core::{Board, Item, ItemKind, List, Name, Placement, Timestamp};
        use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let name = |s: &str| Name::new(s).unwrap();
        let mut store = Store::open_in_memory().unwrap();
        let board = Board::new(name("B"), now);
        store.insert_board(&board, Placement::Last).unwrap();
        let list = List::new(board.id, name("L"), now);
        store.insert_list(&list, Placement::Last).unwrap();
        let item = Item::new(list.id, "imported".to_owned(), ItemKind::Text, now);
        let content =
            snipdeck_core::Content::Inline(snipdeck_core::Inline::new(b"x".to_vec()).unwrap());
        let formats =
            snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(content)]).unwrap();
        store.insert_item(&item, &formats, Placement::Last).unwrap();
        let step = Step {
            id: 1,
            action: Action::Restore,
            changes: vec![
                Change::Create(vec![Trashable::Board(board.id)]),
                Change::Create(vec![Trashable::List(list.id), Trashable::Item(item.id)]),
            ],
        };
        assert_eq!(
            undo_targets(&store, &step),
            [Trashable::Board(board.id)],
            "all of it is the import's: the board goes whole"
        );
        let mine = List::new(board.id, name("Mine"), now);
        store.insert_list(&mine, Placement::Last).unwrap();
        assert_eq!(
            undo_targets(&store, &step),
            [Trashable::List(list.id)],
            "the person's empty list keeps the board"
        );
    }
}
