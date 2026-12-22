//! Repository traits: the storage contract the app and UI build on.
//!
//! Rules shared by every trait:
//! - **Live only.** Reads return live records; anything trashed, or inside a trashed list or
//!   board, is invisible until restored (see [`TrashRepo`]).
//! - **Order belongs to storage.** Collections come back in the user's manual order, and
//!   [`Placement`] says where an insert or move goes.
//! - **Whole writes.** `update_*` overwrites every field of the record with what it is given,
//!   except an item's usage (`use_count`, `last_used_at`), which only
//!   [`ItemRepo::record_use`] changes after the insert. If the parent id changed (an item's
//!   `list_id`, a list's `board_id`), the record moves to the end of the new parent; use
//!   `move_*` to choose the position.
//! - **Missing ids** fail with [`Error::NotFound`](crate::Error::NotFound), including a
//!   [`Placement::After`] sibling that is not in the target container, and the parent of a
//!   listing ([`ListRepo::lists`], [`ItemRepo::items`]) that is missing or in the trash.
//! - **Sensitive items** ([`Item::sensitive`](snipdeck_core::Item::sensitive)) are indexed by
//!   title only. Once encryption is set up
//!   ([`Store::create_key_ring`](crate::Store::create_key_ring)), their content is stored
//!   encrypted and read back decrypted while the key ring is unlocked; while it is locked,
//!   reading that content, writing new content of a sensitive item, marking an item
//!   sensitive or clearing the flag fails with
//!   [`Error::EncryptionLocked`](crate::Error::EncryptionLocked).

use snipdeck_core::search::{BodyMatches, Query};
use snipdeck_core::{
    Board, BoardId, Format, Formats, Group, GroupId, Item, ItemId, ItemKind, List, ListId, Name,
    Placement, Tag, TagId, Timestamp, Trigger,
};

use crate::Result;
use crate::groups::{GroupDelete, GroupEnd, GroupRun, HiddenParts, RunPlace};

/// Boards.
pub trait BoardRepo {
    /// Live boards, in manual order.
    fn boards(&self) -> Result<Vec<Board>>;

    /// One live board.
    fn board(&self, id: BoardId) -> Result<Board>;

    /// Adds a new board at `at`. There is no limit on boards.
    fn insert_board(&mut self, board: &Board, at: Placement<BoardId>) -> Result<()>;

    /// Overwrites a board.
    fn update_board(&mut self, board: &Board) -> Result<()>;

    /// Reorders a board.
    fn move_board(&mut self, id: BoardId, at: Placement<BoardId>) -> Result<()>;
}

/// Lists.
pub trait ListRepo {
    /// The board's live lists, in manual order.
    fn lists(&self, board: BoardId) -> Result<Vec<List>>;

    /// One live list.
    fn list(&self, id: ListId) -> Result<List>;

    /// Adds a new list to `list.board_id` at `at`.
    fn insert_list(&mut self, list: &List, at: Placement<ListId>) -> Result<()>;

    /// Overwrites a list.
    fn update_list(&mut self, list: &List) -> Result<()>;

    /// Moves a list to `at` within `board`, which may be its current board.
    fn move_list(&mut self, id: ListId, board: BoardId, at: Placement<ListId>) -> Result<()>;
}

/// Groups: named, collapsible runs of contiguous items inside a list.
///
/// A group exists while it has a member; the members are read with [`GroupRepo::groups_of`],
/// not from [`Item`]. See `groups.rs` for how moves and inserts decide membership.
pub trait GroupRepo {
    /// The list's groups that have a live member, with those members, top to bottom.
    fn groups_of(&self, list: ListId) -> Result<Vec<GroupRun>>;

    /// Adds `group` (its `list_id` names the list, its `parent` the group it is nested in, whose
    /// own members `members` must then be) with `members`, which must be live items
    /// of that list; they gather directly below the topmost one, keeping list order.
    /// Members of other groups leave them. Fails if `members` is empty.
    fn create_group(&mut self, group: &Group, members: &[ItemId]) -> Result<()>;

    /// Makes the group again where it was (for undo): `members` become its own members and
    /// `children` are nested in it again, without moving any row. It may have no member of its
    /// own. `hidden` goes back in as [`GroupRepo::rejoin`] has it. Fails if the result would split
    /// a run or hold a row of another list, or if nothing is left of the group.
    fn restore_group(
        &mut self,
        group: &Group,
        members: &[ItemId],
        children: &[GroupId],
        hidden: &HiddenParts,
    ) -> Result<()>;

    /// Nests the group in `parent` (`None`: at the top level) and moves its whole run to `at`,
    /// corrected to a place inside the parent's run. Fails with `Error::GroupParent` for a
    /// parent that is the group itself, one of its own, gone, empty, or too deep.
    fn reparent_group(
        &mut self,
        id: GroupId,
        parent: Option<GroupId>,
        at: Placement<ItemId>,
    ) -> Result<()>;

    /// Where the group's run lies now, for [`GroupRepo::put_run`].
    fn run_place(&self, id: GroupId) -> Result<RunPlace>;

    /// Puts the group's run back where it was, as one block, for undo. The rows it lay between
    /// need not all be there still: the nearest that is decides. A live row that lies between two
    /// of the run joins it. Fails if any group of the list would end up split, or with a row of
    /// another list.
    fn put_run(&mut self, id: GroupId, place: &RunPlace) -> Result<()>;

    /// Nests the group in the last of `up` (outermost first; the ones that are gone are made again)
    /// or takes it out to the top level, and puts its run back ([`GroupRepo::put_run`]), for undo.
    fn renest(&mut self, id: GroupId, up: &[Group], place: &RunPlace) -> Result<()>;

    /// Puts the item, where it lies, in the last of `groups` (outermost first); the ones that are
    /// gone are made again. For undo.
    fn rejoin_made(&mut self, item: ItemId, groups: &[Group]) -> Result<()>;

    /// After undo put `items` back one by one: one that would split a group's run leaves that
    /// group, and one that lies between two rows of a group joins it, as on a restore. Changes
    /// nothing in a list whose groups are all whole. Fails if no such arrangement is found.
    fn settle(&mut self, items: &[ItemId]) -> Result<()>;

    /// The group with the ones it is nested in, the outermost first and the group itself last,
    /// also when all its rows are in the Trash.
    fn group_path(&self, id: GroupId) -> Result<Vec<Group>>;

    /// What dissolving the group changes that [`GroupRepo::groups_of`] does not show.
    fn hidden_parts(&self, id: GroupId) -> Result<HiddenParts>;

    /// Makes `parts`, which the group had when it was dissolved, its own again: the ones in the
    /// Trash, and the ones restored since that lie in or next to its run. The others are left alone.
    fn rejoin(&mut self, id: GroupId, parts: &HiddenParts) -> Result<()>;

    /// Overwrites the group's name, collapsed flag and colour (not its place in the nesting).
    fn update_group(&mut self, group: &Group) -> Result<()>;

    /// Deletes the group: its items stay ungrouped or go to the trash, in one transaction.
    fn delete_group(&mut self, id: GroupId, what: GroupDelete) -> Result<()>;

    /// Moves the whole run to `at`. After a member of another group means after that group.
    fn move_run(&mut self, id: GroupId, at: Placement<ItemId>) -> Result<()>;

    /// Moves a live item of the group's list to the start or end of the group and makes it a
    /// member (`First` is what undoing the move of a group's first item needs).
    fn join_group(&mut self, item: ItemId, group: GroupId, end: GroupEnd) -> Result<()>;

    /// Sets the group of the item, live or trashed, to exactly `group` (`None` leaves its group)
    /// and leaves its position alone. The group must be one of the item's list. For undo, which must restore a
    /// membership that a move would otherwise re-derive from the neighbour above.
    fn set_item_group(&mut self, item: ItemId, group: Option<GroupId>) -> Result<()>;
}

/// Typed triggers: short codes such as `;sig` that stand for items.
///
/// A code belongs to one item and is case-sensitive. An item in the trash (or whose list or
/// board is) keeps its code but is left out of [`TriggerRepo::triggers`] and can lose the code
/// to another item; restoring it gives the code back if nobody took it meanwhile (check
/// [`TriggerRepo::trigger_of`] after a restore). Purging removes it. A Sensitive item has none.
pub trait TriggerRepo {
    /// Every code of a live item and its item, sorted by code.
    fn triggers(&self) -> Result<Vec<(Trigger, ItemId)>>;

    /// The item's code, if it has one. Fails if the item is not live.
    fn trigger_of(&self, item: ItemId) -> Result<Option<Trigger>>;

    /// The item that uses this code, if any.
    fn trigger_holder(&self, trigger: &Trigger) -> Result<Option<ItemId>>;

    /// Gives the live item this code (`None` removes it), replacing any it had. Returns the
    /// codes of other live items that are a prefix of the new one or start with it: typing the
    /// longer fires the shorter first, so the caller should warn. Fails with
    /// [`Error::TriggerTaken`](crate::Error::TriggerTaken) if another item uses the code and
    /// [`Error::SensitiveTrigger`](crate::Error::SensitiveTrigger) for a Sensitive item; the
    /// item then keeps what it had.
    fn set_trigger(&mut self, item: ItemId, trigger: Option<&Trigger>) -> Result<Vec<Trigger>>;
}

/// Where an item sits: for [`ItemRepo::seat`] and [`ItemRepo::seat_item`].
///
/// The rank is absolute, and a renumber of the list (a long run of inserts into one gap)
/// changes every rank, so a stored rank can later name another place. The seat therefore also
/// names the row just above (`prev`): [`ItemRepo::seat_item`] goes right after it while it is
/// still in the list. The first row has none, and that row may be gone since: then it goes right
/// above the one that was below it (`next`). The stored rank decides only without either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seat {
    /// Its list.
    pub list: ListId,
    /// Its group, if any.
    pub group: Option<GroupId>,
    /// Its rank among the list's items (trashed ones included).
    pub rank: i64,
    /// The row just above it in the list (trashed ones included); `None` for the first row.
    pub prev: Option<ItemId>,
    /// The row just below it (trashed ones included); `None` for the last row.
    pub next: Option<ItemId>,
}

/// Items and their content.
pub trait ItemRepo {
    /// The list's live items, in manual order, without content.
    fn items(&self, list: ListId) -> Result<Vec<Item>>;

    /// Every live item, without content, for the picker's in-memory search index.
    fn all_items(&self) -> Result<Vec<Item>>;

    /// A number that grows whenever anything is written to the library, so a cache of what
    /// was read can tell that it may be stale: equal values mean nothing was written in
    /// between.
    ///
    /// It counts every row SQLite changed through this handle (boards, lists, items, tags,
    /// the trash, the search tables), in a [`Store`](crate::Store) and in a
    /// [`Batch`](crate::Batch) alike. It never decreases, and it is not undone by a rollback,
    /// so a failed write can at worst cost one needless refresh. Reads leave it alone. A counted use ([`ItemRepo::record_use`]) and every write to the Recent inbox are left
    /// out: they change nothing the search index covers. [`RecentRepo::recent_revision`](crate::RecentRepo::recent_revision) counts
    /// those too. It is only comparable with values from the same open handle (it starts at a
    /// small number on every open) and says nothing about writes by another process, which the single-writer
    /// lock rules out.
    fn change_counter(&self) -> u64;

    /// A number that grows whenever a use is counted ([`ItemRepo::record_use`]): the one
    /// write [`ItemRepo::change_counter`] ignores that still changes what an item list shows
    /// (`use_count`, `last_used_at`). A cache of items pairs the two.
    fn usage_counter(&self) -> u64;

    /// One live item, without content.
    fn item(&self, id: ItemId) -> Result<Item>;

    /// The stored content of every live item that is not stored encrypted, as
    /// `(item, formats)`, read in one pass over the tables instead of one
    /// [`formats`](Self::formats) call per item. Encrypted items are left out, so nothing is
    /// decrypted; an item with no stored format rows is left out too.
    ///
    /// The default asks item by item (and leaves out every sensitive item); [`Store`](crate::Store) and [`Batch`](crate::Batch) read
    /// the tables directly.
    fn plain_formats(&self) -> Result<Vec<(ItemId, Formats)>> {
        let mut out = Vec::new();
        for item in self.all_items()? {
            if !item.sensitive {
                out.push((item.id, self.formats(item.id)?));
            }
        }
        Ok(out)
    }

    /// The ids of the live, unencrypted items that hold an HTML or RTF format, found without
    /// reading any content (the Panel's "rich" marker needs only the kinds).
    ///
    /// The default derives it from [`plain_formats`](Self::plain_formats);
    /// [`Store`](crate::Store) and [`Batch`](crate::Batch) ask one query that reads no bytes.
    fn rich_item_ids(&self) -> Result<Vec<ItemId>> {
        Ok(self
            .plain_formats()?
            .into_iter()
            .filter(|(_, f)| {
                f.iter()
                    .any(|f| matches!(f, Format::Html(_) | Format::Rtf(_)))
            })
            .map(|(id, _)| id)
            .collect())
    }

    /// The item's content, for using, editing or exporting it; decrypted if it is stored
    /// encrypted. Decrypted payloads too large to be inline are held in memory only and are
    /// read through [`BlobStore::read`](crate::BlobStore::read) like any blob.
    fn formats(&self, id: ItemId) -> Result<Formats>;

    /// Adds a new item with its content to `item.list_id` at `at`.
    fn insert_item(&mut self, item: &Item, formats: &Formats, at: Placement<ItemId>) -> Result<()>;

    /// Overwrites an item (not its usage), and its content too when `formats` is `Some`, in one
    /// transaction. Changing `sensitive` with `formats` `None` encrypts or decrypts the stored
    /// content as needed and updates the search index; other metadata edits do not read the
    /// content.
    fn update_item(&mut self, item: &Item, formats: Option<&Formats>) -> Result<()>;

    /// Moves an item to `at` within `list`, which may be its current list.
    fn move_item(&mut self, id: ItemId, list: ListId, at: Placement<ItemId>) -> Result<()>;

    /// Where the item sits, live or trashed: its list, group and exact rank. What
    /// [`seat_item`](Self::seat_item) takes back.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`](crate::Error::NotFound) if there is no such item.
    fn seat(&self, id: ItemId) -> Result<Seat>;

    /// Puts the item back in exactly `seat`: its list, its rank (so a trashed row that kept its
    /// rank still orders correctly) and its group, which it leaves if that group is gone or no
    /// longer in the list. If another child holds the rank, the item goes right after that one.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`](crate::Error::NotFound) if the item or the list is missing.
    fn seat_item(&mut self, id: ItemId, seat: Seat) -> Result<()>;

    /// Counts one use at `at`, as [`Item::record_use`] does, without loading the item.
    fn record_use(&mut self, id: ItemId, at: Timestamp) -> Result<()>;

    /// For each term of `query`, the live items whose title or content contains it (the
    /// full-text index, `None` for a term too short to look up). Sensitive items match on their
    /// title only. Ranking and the other fields are the shared
    /// [`SearchIndex`](snipdeck_core::search::SearchIndex)'s work.
    fn search(&self, query: &Query) -> Result<BodyMatches>;
}

/// Tags. Tags are not trashed: deleting one removes it from every item.
pub trait TagRepo {
    /// All tags, by name ignoring case.
    fn tags(&self) -> Result<Vec<Tag>>;

    /// Adds a tag; fails with [`Error::TagExists`](crate::Error::TagExists) on a name clash.
    fn insert_tag(&mut self, tag: &Tag) -> Result<()>;

    /// Renames a tag; same clash rule as [`TagRepo::insert_tag`].
    fn update_tag(&mut self, tag: &Tag) -> Result<()>;

    /// Deletes a tag and removes it from every item.
    fn delete_tag(&mut self, id: TagId) -> Result<()>;

    /// The tag whose name equals `name` the way [`TagRepo::insert_tag`] compares names (ignoring
    /// case and Unicode normalisation), if there is one.
    fn find_tag(&self, name: &Name) -> Result<Option<Tag>>;

    /// Merges tag `from` into `into`: every item that carries `from` carries `into` instead
    /// (once, if it had both), and `from` is deleted. Returns how many items gained `into`.
    /// Merging a tag into itself changes nothing; a missing tag is [`Error::NotFound`](crate::Error::NotFound).
    fn merge_tag(&mut self, from: TagId, into: TagId) -> Result<usize>;

    /// The items that carry tag `id`, live or in the Trash (what [`TagRepo::delete_tag`] would
    /// unlink), so a deletion can be taken back.
    fn tag_items(&self, id: TagId) -> Result<Vec<ItemId>>;

    /// Puts tag `id` back on `items` (live or in the Trash). An item that is gone, or already
    /// has the tag, is skipped; the tag must exist.
    fn link_tag(&mut self, id: TagId, items: &[ItemId]) -> Result<()>;

    /// Takes tag `id` off `items` (live or in the Trash): the inverse of
    /// [`TagRepo::link_tag`]. An item that is gone, or does not have the tag, is skipped; the tag
    /// stays.
    fn unlink_tag(&mut self, id: TagId, items: &[ItemId]) -> Result<()>;
}

/// Something that can be put in the trash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trashable {
    /// A board, with its lists and items.
    Board(BoardId),
    /// A list, with its items.
    List(ListId),
    /// One item.
    Item(ItemId),
}

/// One record in the trash, for the main window's Trash view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashEntry {
    /// What was trashed.
    pub target: Trashable,
    /// Its name or title when it was trashed.
    pub label: String,
    /// An item's preview (empty for a list or board, and for a sensitive item, which keeps none),
    /// so the Trash can be searched by it.
    pub preview: String,
    /// An item's kind (`None` for a list or board), so the Trash can show its icon and name.
    pub kind: Option<ItemKind>,
    /// Whether an item is sensitive (`false` for a list or board): the Trash shows no picture of such an item.
    pub sensitive: bool,
    /// How many lists a board holds (0 for a list or item), whether trashed or not: deleting
    /// the entry for good removes them all.
    pub lists: usize,
    /// How many items a board or list holds (0 for an item), trashed or not, as `lists`.
    pub items: usize,
    /// When it was trashed.
    pub deleted_at: Timestamp,
}

/// The 30-day trash (SPEC §5.7a). Trashing is also how the 5-second Undo works.
pub trait TrashRepo {
    /// Moves a live record, and everything inside it, to the trash.
    fn trash(&mut self, target: Trashable, at: Timestamp) -> Result<()>;

    /// Brings a record back to where it was. Restoring something whose parent is trashed
    /// restores the parent too; siblings trashed on their own stay in the trash.
    ///
    /// To learn what was brought back, call
    /// [`Store::restore_reporting`](crate::Store::restore_reporting).
    fn restore(&mut self, target: Trashable) -> Result<()>;

    /// Everything in the trash, most recently trashed first. Records trashed together with
    /// their parent are not listed separately.
    fn trashed(&self) -> Result<Vec<TrashEntry>>;

    /// The stored formats of a trashed item, so the Trash can show a picture's thumbnail. An
    /// item inside a trashed list or board counts as trashed.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`](crate::Error::NotFound) if `item` is not trashed, or is sensitive (its
    /// content is never read for a list).
    fn trashed_formats(&self, item: ItemId) -> Result<Formats>;

    /// Every item in the Trash that is not sensitive, those inside a trashed list or board
    /// included (which [`trashed`](Self::trashed) does not list on their own), by id.
    fn trashed_items(&self) -> Result<Vec<ItemId>>;

    /// Permanently deletes everything trashed before `cutoff`, and blobs no longer referenced.
    /// Returns how many trash entries were deleted.
    fn purge(&mut self, cutoff: Timestamp) -> Result<usize>;

    /// Permanently deletes one trash entry (as [`trashed`](Self::trashed) lists it), with
    /// everything inside it and the blobs nothing else uses: the Trash view's "Delete
    /// forever".
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`](crate::Error::NotFound) if `target` is not a trash entry (it is
    /// live, inside a trashed parent, or already gone).
    fn purge_entry(&mut self, target: Trashable) -> Result<()>;

    /// Whether `target` is still in the library, live or in the Trash (it is not once purged).
    fn is_stored(&self, target: Trashable) -> Result<bool>;

    /// Whether a list or board holds something that is in the Trash on its own (`false` for an
    /// item): removing `target` for good would take that with it.
    fn holds_trashed(&self, target: Trashable) -> Result<bool>;

    /// Records that `items` (in list order) went to list `kept_in` when list `list` was deleted
    /// without them, replacing any earlier record for `list`. A restore from the Trash reads it
    /// with [`list_kept_items`](Self::list_kept_items) to bring them back.
    fn keep_list_items(&mut self, list: ListId, kept_in: ListId, items: &[ItemId]) -> Result<()>;

    /// What [`keep_list_items`](Self::keep_list_items) recorded for `list`: each item and the list
    /// it was handed to, in the order recorded. Empty for a list deleted before the record
    /// existed, or one that kept nothing apart. An item purged since is not listed; one that
    /// moved on since still is (the caller checks where it is now).
    fn list_kept_items(&self, list: ListId) -> Result<Vec<(ItemId, ListId)>>;
}
