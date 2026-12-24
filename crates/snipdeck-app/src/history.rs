//! The app-wide undo and redo history: what the Main window and the Panel share.
//!
//! One step is one user action (a bulk action over many items is still one step). A step holds
//! the changes it made, in order, each of them reversible: undoing a step applies the inverse
//! of every change in reverse order, redoing applies them again in the original order. This
//! module is pure data; the controller applies the changes to the library
//! (`controller::history_ctl`).
//!
//! Recorded: add, paste, drop, edit, delete, restore, move, reorder, colour, pin, tag and
//! duplicate of items; group changes and folds; the rename and delete of a tag; and the creation,
//! edit, move and delete of lists and boards. The text of a sensitive item is never kept here:
//! an edit that changes it is recorded as a [`Change::Barrier`] (Undo takes the marker off the
//! list and says why nothing changed; the steps before it are the next Undo), and when an item
//! becomes sensitive the text its older steps held is wiped and they become barriers too.
//!
//! The history lives in memory: it holds up to [`HISTORY_LIMIT`] steps, ends with the app (it is
//! not written to disk, because a step holds the text an edit replaced, and that text must go
//! when the item is deleted for good) and loses the steps a purge makes impossible
//! ([`History::forget_gone`]). A lock keeps it: the steps hold no sensitive text.

use std::collections::VecDeque;

use snipdeck_core::{
    Board, BoardId, Group, GroupId, Item, ItemId, List, ListId, Placement, Tag, TagId, Trigger,
};
use snipdeck_store::{Seat, Trashable};

/// How many steps are kept; the oldest goes first.
pub const HISTORY_LIMIT: usize = 100;

/// The most bytes the whole history (both stacks) keeps in memory: the blobs of undone
/// creations and the texts of edits. Past it the oldest steps are forgotten, whatever the count.
/// The newest step of a stack is always kept, even when it alone is bigger.
pub const HISTORY_BYTE_BUDGET: usize = 64 << 20;

/// A step smaller than this is never forgotten to make room: both stacks full of them still fit
/// the budget, so forgetting one would lose an Undo and free next to nothing.
const LIGHT_STEP: usize = HISTORY_BYTE_BUDGET / (2 * HISTORY_LIMIT);

/// What a step did, for the words of the Undo and Redo buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// A new item made in the editor or the quick-add.
    Add,
    /// An item made by pasting from the clipboard.
    Paste,
    /// An item made by dropping something on a window.
    Drop,
    /// An item changed in the editor.
    Edit,
    /// Items moved to the Trash.
    Delete,
    /// Items moved to another list.
    Move,
    /// An item moved within its list.
    Reorder,
    /// A colour label set or cleared.
    Colour,
    /// Items pinned or unpinned.
    Pin,
    /// A tag ticked or unticked.
    Tag,
    /// Items duplicated.
    Duplicate,
    /// A group made, renamed, folded or ungrouped.
    Group,
    /// Items (or a list or board) brought back from the Trash.
    Restore,
    /// A list made, edited, sorted, moved or deleted.
    List,
    /// A board made, renamed, moved or deleted.
    Board,
}

impl Action {
    /// Whether a creation of this kind names the items in the lists and boards it makes, so that
    /// Undo leaves a container with something else in it: an import, and a save that makes the
    /// list it saves to.
    #[must_use]
    pub fn names_contents(self) -> bool {
        matches!(self, Self::Restore | Self::Add)
    }

    /// The number `ToastTexts.action-word` takes.
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::Add => 0,
            Self::Paste => 1,
            Self::Drop => 2,
            Self::Edit => 3,
            Self::Delete => 4,
            Self::Move => 5,
            Self::Reorder => 6,
            Self::Colour => 7,
            Self::Pin => 8,
            Self::Tag => 9,
            Self::Duplicate => 10,
            Self::Group => 11,
            Self::Restore => 12,
            Self::List => 13,
            Self::Board => 14,
        }
    }
}

/// An item as it was (or will be) after a change: its fields, and its text when the change
/// touched the content.
#[derive(Debug, Clone, PartialEq)]
pub struct Snap {
    /// The item's fields. The preview is left blank (it is the item's text): whoever applies the
    /// snapshot makes it again.
    pub item: Item,
    /// The text content to write back; `None` leaves the content alone.
    pub text: Option<String>,
    /// The item's formats as they were before a text edit dropped some (HTML, RTF), to write
    /// back instead of `text` when their blobs are still there; `None` writes `text` alone.
    pub formats: Option<snipdeck_core::Formats>,
    /// The bytes of every blob in `formats` that the edit left without an owner, a replaced
    /// picture or file included: the store deletes such a file at once, so Undo needs its own
    /// copy. The text's bytes are in `text`.
    pub blobs: Vec<Vec<u8>>,
    /// The trigger to write back (`Some(None)` clears it); `None` leaves it alone.
    pub trigger: Option<Option<Trigger>>,
}

impl Snap {
    /// Whether this holds any of the item's content.
    const fn holds_content(&self) -> bool {
        self.text.is_some() || self.formats.is_some() || !self.blobs.is_empty()
    }

    /// Overwrites the content this holds before its memory is given back.
    fn wipe(&mut self) {
        use zeroize::Zeroize as _;
        self.text.zeroize();
        self.blobs.zeroize();
        self.formats = None;
    }
}

/// Where an item sits: its list and its place in it.
pub type Spot = (ListId, Placement<ItemId>);

/// The group an item is in, with the groups that hold that group (nearest first): what putting the
/// item back exactly needs when the group was emptied and pruned since.
#[derive(Debug, Clone, PartialEq)]
pub struct Membership {
    /// The item's innermost group.
    pub group: Group,
    /// The groups it is nested in, nearest first.
    pub up: Vec<Group>,
}

impl Membership {
    /// The membership of the members of group `id`, read from the list's `runs`.
    #[must_use]
    pub fn of(runs: &[snipdeck_store::GroupRun], id: GroupId) -> Option<Self> {
        let find = |id: GroupId| {
            runs.iter()
                .find(|r| r.group.id == id)
                .map(|r| r.group.clone())
        };
        let group = find(id)?;
        let mut up: Vec<Group> = Vec::new();
        let mut at = group.parent;
        while let Some(parent) = at.filter(|_| up.len() < snipdeck_core::MAX_GROUP_DEPTH) {
            let Some(found) = find(parent) else { break };
            at = found.parent;
            up.push(found);
        }
        Some(Self { group, up })
    }
}

/// A stored record the history can write back whole: a tag, a list or a board.
#[derive(Debug, Clone, PartialEq)]
pub enum Record {
    /// A tag (its name).
    Tag(Tag),
    /// A list (name, icon, accent, sort).
    List(List),
    /// A board (name).
    Board(Board),
}

impl Record {
    /// The list or board this is, for a purge that makes the step impossible.
    fn stored(&self) -> Option<Trashable> {
        match self {
            Self::Tag(_) => None,
            Self::List(l) => Some(Trashable::List(l.id)),
            Self::Board(b) => Some(Trashable::Board(b.id)),
        }
    }
}

/// An item as it was when it was made, whole: what Redo needs to make it again, with the same id,
/// after Undo erased it.
#[derive(Debug, Clone, PartialEq)]
pub struct MadeItem {
    /// The item's fields (its tags are the ones still stored when it is made again).
    pub item: Item,
    /// Its formats; the bytes of those held as blobs are in `blobs`.
    pub formats: snipdeck_core::Formats,
    /// The bytes of every blob the formats refer to.
    pub blobs: Vec<Vec<u8>>,
    /// Its trigger, if it has one.
    pub trigger: Option<Trigger>,
    /// Where it sat in its list.
    pub at: Placement<ItemId>,
    /// The group it was in.
    pub group: Option<Membership>,
}

/// A list as it was when it was made, with its items.
#[derive(Debug, Clone, PartialEq)]
pub struct MadeList {
    /// The list.
    pub list: List,
    /// Where it sat on its board.
    pub at: Placement<ListId>,
    /// Its items, top to bottom.
    pub items: Vec<MadeItem>,
}

/// Something that was made, kept whole so that Redo can make it again.
#[derive(Debug, Clone, PartialEq)]
pub enum Made {
    /// An item.
    Item(Box<MadeItem>),
    /// A list with its items.
    List(Box<MadeList>),
    /// A board with its lists.
    Board {
        /// The board.
        board: Board,
        /// Where it sat among the boards.
        at: Placement<BoardId>,
        /// Its lists, left to right.
        lists: Vec<MadeList>,
    },
}

impl Made {
    /// What this is, as the Trash names it.
    #[must_use]
    pub fn target(&self) -> Trashable {
        match self {
            Self::Item(i) => Trashable::Item(i.item.id),
            Self::List(l) => Trashable::List(l.list.id),
            Self::Board { board, .. } => Trashable::Board(board.id),
        }
    }
}

/// The [`Change::Create`] steps that stand for `Recreate` changes once they are redone: what was
/// made, then (with `parts`) every item in it.
fn created_again(changes: &[Change], parts: bool) -> Vec<Change> {
    let mut tops = Vec::new();
    let mut items = Vec::new();
    let list_items = |l: &MadeList, items: &mut Vec<Trashable>| {
        items.extend(l.items.iter().map(|i| Trashable::Item(i.item.id)));
    };
    for change in changes {
        let Change::Recreate(made) = change else {
            continue;
        };
        for m in made {
            tops.push(m.target());
            match m {
                Made::Item(i) => items.push(Trashable::Item(i.item.id)),
                Made::List(l) => list_items(l, &mut items),
                Made::Board { lists, .. } => lists.iter().for_each(|l| {
                    items.push(Trashable::List(l.list.id));
                    list_items(l, &mut items);
                }),
            }
        }
    }
    let mut out = vec![Change::Create(tops)];
    if parts && !items.is_empty() {
        out.push(Change::Create(items));
    }
    out
}

/// One reversible change to the library.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// These are (or become) trashed.
    Trash(Vec<Trashable>),
    /// These are (or become) live again (brought back from the Trash).
    Restore(Vec<Trashable>),
    /// These were just made (a new item, a duplicate, an import). Undoing it is
    /// [`Change::Erase`]: they are removed outright, not left in the Trash. Undo keeps them whole
    /// as [`Change::Recreate`], which is what Redo applies.
    Create(Vec<Trashable>),
    /// These are removed outright, with no Trash entry left. Only the inverse of
    /// [`Change::Create`] and [`Change::Recreate`].
    Erase(Vec<Trashable>),
    /// These were made, then erased by Undo; Redo makes them again, the same ids and content.
    Recreate(Vec<Made>),
    /// An item's fields went from `before` to `after`.
    Update {
        /// The state undo returns to.
        before: Box<Snap>,
        /// The state redo returns to.
        after: Box<Snap>,
    },
    /// An item went from one seat to another: its list, group and exact rank, so Undo puts it
    /// back where it was whatever stands around it now (a trashed neighbour that keeps its rank
    /// included). Names only the item and the two lists, no sibling.
    Place {
        /// The item.
        id: ItemId,
        /// Where undo puts it.
        from: Seat,
        /// Where redo puts it.
        to: Seat,
    },
    /// A group exists, holding these items (they gather under the topmost). Undoing a
    /// creation is [`Change::Ungroup`]; undoing an ungroup is this.
    Group {
        /// The group, with the name, collapsed flag and parent it has.
        group: Group,
        /// Its own members, top to bottom (those of the groups nested in it are theirs).
        members: Vec<ItemId>,
        /// The groups nested in it (made again, they sit in it).
        children: Vec<GroupId>,
    },
    /// The group is gone; its members and the groups nested in it go up to its parent (or stay
    /// in the list ungrouped).
    Ungroup {
        /// The group as it was.
        group: Group,
        /// Its own members, top to bottom.
        members: Vec<ItemId>,
        /// The groups that were nested in it.
        children: Vec<GroupId>,
    },
    /// A group (with everything in it) was nested under another, or taken out to the top level,
    /// and went from one place in its list to another.
    Reparent {
        /// The group.
        group: GroupId,
        /// The list it is in.
        list: ListId,
        /// What undo restores: the group it was in, and where its run was.
        from: (Option<GroupId>, Placement<ItemId>),
        /// What redo restores.
        to: (Option<GroupId>, Placement<ItemId>),
    },
    /// A whole group went from one place in its list to another (members stay together).
    MoveRun {
        /// The group.
        group: GroupId,
        /// The list it is in.
        list: ListId,
        /// Where undo puts it.
        from: Placement<ItemId>,
        /// Where redo puts it.
        to: Placement<ItemId>,
    },
    /// An item's group is set to exactly this one (`None`: no group), wherever it sits. Recorded
    /// before moves that would otherwise re-derive the membership from the row above; it
    /// is its own inverse, because the state it restores is the state that preceded the step.
    Regroup {
        /// The item.
        item: ItemId,
        /// The group it belongs to (made again if it was emptied since), or none.
        group: Option<Membership>,
    },
    /// A group was renamed or folded.
    Rename {
        /// The group before.
        before: Group,
        /// The group after.
        after: Group,
    },
    /// A tag, list or board went from one state to another (a rename, an icon, a sort).
    Rewrite {
        /// The state undo returns to.
        before: Record,
        /// The state redo returns to.
        after: Record,
    },
    /// A list went from one place among the lists to another (maybe on another board).
    MoveList {
        /// The list.
        id: ListId,
        /// Where undo puts it.
        from: (BoardId, Placement<ListId>),
        /// Where redo puts it.
        to: (BoardId, Placement<ListId>),
    },
    /// A board went from one place among the boards to another.
    MoveBoard {
        /// The board.
        id: BoardId,
        /// Where undo puts it.
        from: Placement<BoardId>,
        /// Where redo puts it.
        to: Placement<BoardId>,
    },
    /// The tag is deleted; `items` are the ones that carried it (the Trash's too). Undoing a
    /// deletion is [`Change::MakeTag`].
    DropTag {
        /// The tag as it was.
        tag: Tag,
        /// The items that carried it.
        items: Vec<ItemId>,
    },
    /// The tag exists and is on `items`.
    MakeTag {
        /// The tag.
        tag: Tag,
        /// The items that carry it.
        items: Vec<ItemId>,
    },
    /// Tag `tag` is put on `items`, which sit in the Trash (live items change with
    /// [`Change::Update`]). Undoing it is [`Change::UnlinkTag`].
    LinkTag {
        /// The tag.
        tag: TagId,
        /// The items that gain it.
        items: Vec<ItemId>,
    },
    /// Tag `tag` is taken off `items` in the Trash; the inverse of [`Change::LinkTag`].
    UnlinkTag {
        /// The tag.
        tag: TagId,
        /// The items that lose it.
        items: Vec<ItemId>,
    },
    /// An edit of this sensitive item that cannot be undone: its text is not kept. Undo takes the
    /// marker off the list and says so; it changes nothing else.
    Barrier(ItemId),
}

impl Change {
    /// Whether this puts rows or groups in a place of their list.
    const fn places(&self) -> bool {
        matches!(
            self,
            Self::Place { .. }
                | Self::Group { .. }
                | Self::Ungroup { .. }
                | Self::Reparent { .. }
                | Self::MoveRun { .. }
                | Self::Regroup { .. }
        )
    }

    /// The change that undoes this one.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one arm per kind of change")]
    pub fn inverse(&self) -> Self {
        match self {
            Self::Trash(t) => Self::Restore(t.clone()),
            Self::Restore(t) => Self::Trash(t.clone()),
            Self::Create(t) => Self::Erase(t.clone()),
            Self::Erase(t) => Self::Create(t.clone()),
            Self::Recreate(made) => Self::Erase(made.iter().map(Made::target).collect()),
            Self::Update { before, after } => Self::Update {
                before: after.clone(),
                after: before.clone(),
            },
            Self::Place { id, from, to } => Self::Place {
                id: *id,
                from: *to,
                to: *from,
            },
            Self::Group {
                group,
                members,
                children,
            } => Self::Ungroup {
                group: group.clone(),
                members: members.clone(),
                children: children.clone(),
            },
            Self::Ungroup {
                group,
                members,
                children,
            } => Self::Group {
                group: group.clone(),
                members: members.clone(),
                children: children.clone(),
            },
            Self::Reparent {
                group,
                list,
                from,
                to,
            } => Self::Reparent {
                group: *group,
                list: *list,
                from: *to,
                to: *from,
            },
            Self::MoveRun {
                group,
                list,
                from,
                to,
            } => Self::MoveRun {
                group: *group,
                list: *list,
                from: *to,
                to: *from,
            },
            Self::Regroup { item, group } => Self::Regroup {
                item: *item,
                group: group.clone(),
            },
            Self::Rename { before, after } => Self::Rename {
                before: after.clone(),
                after: before.clone(),
            },
            Self::Rewrite { before, after } => Self::Rewrite {
                before: after.clone(),
                after: before.clone(),
            },
            Self::MoveList { id, from, to } => Self::MoveList {
                id: *id,
                from: *to,
                to: *from,
            },
            Self::MoveBoard { id, from, to } => Self::MoveBoard {
                id: *id,
                from: *to,
                to: *from,
            },
            Self::DropTag { .. }
            | Self::MakeTag { .. }
            | Self::LinkTag { .. }
            | Self::UnlinkTag { .. } => self.tag_inverse(),
            Self::Barrier(id) => Self::Barrier(*id),
        }
    }

    /// The inverse of a change to a tag: a deletion and a creation, a link and an unlink, swap.
    fn tag_inverse(&self) -> Self {
        match self {
            Self::DropTag { tag, items } => Self::MakeTag {
                tag: tag.clone(),
                items: items.clone(),
            },
            Self::MakeTag { tag, items } => Self::DropTag {
                tag: tag.clone(),
                items: items.clone(),
            },
            Self::LinkTag { tag, items } => Self::UnlinkTag {
                tag: *tag,
                items: items.clone(),
            },
            Self::UnlinkTag { tag, items } => Self::LinkTag {
                tag: *tag,
                items: items.clone(),
            },
            other => other.clone(),
        }
    }

    /// The items, lists and boards this change names (and the siblings it places next to): what
    /// a later step must not touch for this one to be taken back alone, and what a purge must
    /// not have removed for it to be applied.
    fn names(&self, out: &mut Names) {
        let after = |out: &mut Names, at: &Placement<ItemId>| {
            if let Placement::After(id) = at {
                out.items.push(*id);
            }
        };
        match self {
            Self::Trash(t) | Self::Restore(t) | Self::Create(t) | Self::Erase(t) => {
                for target in t {
                    out.stored.push(*target);
                    if let Trashable::Item(id) = target {
                        out.items.push(*id);
                    }
                }
            }
            // Made again from what it holds: only the names matter, not that they are stored.
            Self::Recreate(made) => {
                for m in made {
                    match m {
                        Made::Item(i) => {
                            out.items.push(i.item.id);
                            out.inside.push(Trashable::List(i.item.list_id));
                        }
                        Made::List(l) => out.list_made(l),
                        Made::Board { board, lists, .. } => {
                            out.made.push(Trashable::Board(board.id));
                            for l in lists {
                                out.list_made(l);
                            }
                        }
                    }
                }
            }
            Self::Update { before, after } => {
                out.items.extend([before.item.id, after.item.id]);
            }
            Self::Place { id, from, to } => {
                out.items.push(*id);
                out.stored.push(Trashable::List(from.list));
                out.stored.push(Trashable::List(to.list));
            }
            Self::Group { members, .. } | Self::Ungroup { members, .. } => {
                out.items.extend(members);
            }
            Self::MoveRun { from, to, .. } => {
                after(out, from);
                after(out, to);
            }
            Self::Reparent { from, to, .. } => {
                after(out, &from.1);
                after(out, &to.1);
            }
            Self::Regroup { item, .. } | Self::Barrier(item) => out.items.push(*item),
            Self::Rename { .. }
            | Self::DropTag { .. }
            | Self::MakeTag { .. }
            | Self::LinkTag { .. }
            | Self::UnlinkTag { .. } => {}
            Self::Rewrite { before, after } => {
                out.stored.extend(before.stored());
                out.stored.extend(after.stored());
            }
            Self::MoveList { id, .. } => out.stored.push(Trashable::List(*id)),
            Self::MoveBoard { id, .. } => out.stored.push(Trashable::Board(*id)),
        }
        if let Self::DropTag { items, .. }
        | Self::MakeTag { items, .. }
        | Self::LinkTag { items, .. }
        | Self::UnlinkTag { items, .. } = self
        {
            // Tag links are applied to the items still stored: a purged one is not needed.
            out.carriers.extend(items);
        }
    }
}

/// What a step names, for [`Step::names`].
#[derive(Debug, Default)]
struct Names {
    items: Vec<ItemId>,
    carriers: Vec<ItemId>,
    stored: Vec<Trashable>,
    /// The boards, lists and items Redo makes again with a list: a later step on one needs it.
    made: Vec<Trashable>,
    /// The lists an item made again on its own goes into.
    inside: Vec<Trashable>,
}

impl Names {
    fn list_made(&mut self, list: &MadeList) {
        self.made.push(Trashable::List(list.list.id));
        self.made
            .extend(list.items.iter().map(|i| Trashable::Item(i.item.id)));
    }

    /// Every item the step names or makes.
    fn all_items(&self) -> Vec<ItemId> {
        let made = self.made.iter().filter_map(|t| match t {
            Trashable::Item(id) => Some(*id),
            _ => None,
        });
        self.items
            .iter()
            .chain(&self.carriers)
            .copied()
            .chain(made)
            .collect()
    }
}

/// One user action: what it was and the changes it made, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// Identifies the step (the toast's Undo names it).
    pub id: u64,
    /// What the user did.
    pub action: Action,
    /// The changes, as they were made.
    pub changes: Vec<Change>,
}

impl Step {
    /// The changes that take this step back, in the order to apply them.
    #[must_use]
    pub fn undo_changes(&self) -> Vec<Change> {
        self.changes.iter().rev().map(Change::inverse).collect()
    }

    /// The bytes this step keeps in memory: blobs and inline contents held for Redo, the texts
    /// and formats of edits, and the pictures and files an edit replaced.
    #[must_use]
    pub fn bytes(&self) -> usize {
        fn snap(s: &Snap) -> usize {
            s.text.as_ref().map_or(0, String::len)
                + s.formats.as_ref().map_or(0, inline_bytes)
                + s.blobs.iter().map(Vec::len).sum::<usize>()
        }
        fn item(m: &MadeItem) -> usize {
            m.blobs.iter().map(Vec::len).sum::<usize>() + inline_bytes(&m.formats)
        }
        fn list(m: &MadeList) -> usize {
            m.items.iter().map(item).sum()
        }
        self.changes
            .iter()
            .map(|c| match c {
                Change::Update { before, after } => snap(before) + snap(after),
                Change::Recreate(made) => made
                    .iter()
                    .map(|m| match m {
                        Made::Item(i) => item(i),
                        Made::List(l) => list(l),
                        Made::Board { lists, .. } => lists.iter().map(list).sum(),
                    })
                    .sum(),
                _ => 0,
            })
            .sum()
    }

    /// Forgets what this step does to the items of `barrier`; `false` when nothing usable is left.
    fn outlives(&mut self, barrier: &Self) -> bool {
        let named = barrier.items();
        if !self.leave_tags_of(&named) {
            return false;
        }
        if !self.overlaps(barrier) {
            return true;
        }
        self.forget_gone(&mut |t| matches!(t, Trashable::Item(id) if named.contains(&id)))
            && !self.overlaps(barrier)
            && !self.is_hollow_add()
    }

    /// An add that names no item any more, only the list or board it made for them. That container
    /// still holds an item this step no longer names, so taking the step back would do nothing.
    fn is_hollow_add(&self) -> bool {
        let names_item = |c: &Change| match c {
            Change::Create(made) => made.iter().any(|t| matches!(t, Trashable::Item(_))),
            _ => false,
        };
        self.action.names_contents() && self.is_creation() && !self.changes.iter().any(names_item)
    }

    /// This step with only what tells which other steps it belongs with: its edits hold no text.
    fn without_texts(&self) -> Self {
        let bare = |snap: &Snap| {
            Box::new(Snap {
                item: snap.item.clone(),
                text: None,
                formats: None,
                blobs: Vec::new(),
                trigger: None,
            })
        };
        let changes = self.changes.iter().map(|change| match change {
            Change::Update { before, after } => Change::Update {
                before: bare(before),
                after: bare(after),
            },
            change => change.clone(),
        });
        Self {
            changes: changes.collect(),
            ..*self
        }
    }

    /// An edit that cannot be taken back (see [`Change::Barrier`]).
    #[must_use]
    pub fn is_barrier(&self) -> bool {
        !self.changes.is_empty() && self.changes.iter().all(|c| matches!(c, Change::Barrier(_)))
    }

    /// A creation: every change makes something new, so taking it back removes it outright.
    #[must_use]
    pub fn is_creation(&self) -> bool {
        !self.changes.is_empty() && self.changes.iter().all(|c| matches!(c, Change::Create(_)))
    }

    /// The items this step made sensitive, or whose sensitive text it changed: no other step may
    /// hold their text from now on.
    fn made_secret(&self) -> Vec<ItemId> {
        self.changes
            .iter()
            .filter_map(|c| match c {
                Change::Barrier(id) => Some(*id),
                Change::Update { after, .. } if after.item.sensitive => Some(after.item.id),
                _ => None,
            })
            .collect()
    }

    /// Whether the step holds content of item `id`.
    fn holds_content_of(&self, id: ItemId) -> bool {
        let made = |m: &MadeItem| m.item.id == id;
        self.changes.iter().any(|c| match c {
            Change::Update { before, after } => {
                after.item.id == id && (before.holds_content() || after.holds_content())
            }
            Change::Recreate(all) => all.iter().any(|m| match m {
                Made::Item(i) => made(i),
                Made::List(l) => l.items.iter().any(made),
                Made::Board { lists, .. } => lists.iter().flat_map(|l| &l.items).any(made),
            }),
            _ => false,
        })
    }

    /// Wipes the content of item `id` from the step. What the step did to the item can no longer
    /// be taken back, so its changes become one [`Change::Barrier`]; what it did to others stays.
    fn forget_content_of(&mut self, id: ItemId) {
        self.wipe_content_of(id);
        self.changes.retain(|c| {
            !matches!(c, Change::Update { after, .. } if after.item.id == id)
                && !matches!(c, Change::Place { id: item, .. } | Change::Regroup { item, .. }
                    if *item == id)
        });
        if self.changes.is_empty() {
            self.changes.push(Change::Barrier(id));
        }
    }

    /// Wipes the content of item `id` from the step's edits, which stay in place.
    fn wipe_content_of(&mut self, id: ItemId) {
        for change in &mut self.changes {
            if let Change::Update { before, after } = change
                && after.item.id == id
            {
                before.wipe();
                after.wipe();
            }
        }
    }

    fn names(&self) -> Names {
        let mut names = Names::default();
        for change in &self.changes {
            change.names(&mut names);
        }
        names
    }

    /// The items this step names.
    #[must_use]
    pub fn items(&self) -> Vec<ItemId> {
        self.names().items
    }

    /// Whether `other` names an item this step names (or sits beside): then the two cannot be
    /// taken back in either order without one undoing part of the other. Also whether this step,
    /// the later one, moved or made a group in the list `other` takes an item out of.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.depends(other, false)
    }

    /// [`Step::overlaps`]; with `redo`, both steps wait to be redone, where an item made again
    /// also needs the list it goes into (in the undo stack it is simply there).
    fn depends(&self, other: &Self, redo: bool) -> bool {
        self.shares_rows(other, redo) || self.shares_lists(other, redo)
    }

    /// Whether `other` puts rows somewhere this step, the later one, counts on or changed: the
    /// same rows or neighbours, or a list where one of the two changed a group. Two drags of
    /// different rows outside groups have nothing to do with each other, though they name one list.
    fn moves_with(&self, other: &Self, redo: bool) -> bool {
        let mut both = self.changes.iter().chain(&other.changes);
        let groups = both.any(|change| match change {
            Change::Place { from, to, .. } => from.group.is_some() || to.group.is_some(),
            change => change.places(),
        });
        self.shares_rows(other, redo)
            || self.beside(other)
            || other.beside(self)
            || (groups && self.shares_lists(other, redo))
    }

    /// Whether this step puts a row next to one that `other` moves: a seat is found again by its
    /// neighbours.
    fn beside(&self, other: &Self) -> bool {
        let moved = other.names().all_items();
        self.changes.iter().any(|change| match change {
            Change::Place { from, to, .. } => [from.prev, from.next, to.prev, to.next]
                .iter()
                .flatten()
                .any(|id| moved.contains(id)),
            _ => false,
        })
    }

    fn shares_lists(&self, other: &Self, redo: bool) -> bool {
        let (mine, theirs) = (self.names(), other.names());
        let inside: &[Trashable] = if redo { &mine.inside } else { &[] };
        mine.stored.iter().chain(inside).any(|t| {
            matches!(t, Trashable::List(_) | Trashable::Board(_))
                && (theirs.stored.contains(t) || theirs.made.contains(t))
        })
    }

    fn shares_rows(&self, other: &Self, redo: bool) -> bool {
        let theirs_all = other.names().all_items();
        // Moving a group or a nest names only where it lands, not the rows it carries, and a
        // new group may take in the neighbours without moving one. Undo puts an item back by
        // its place in the old list, which the group may cover now.
        let group_where_it_was = self.changes.iter().any(|change| {
            let list = match change {
                Change::MoveRun { list, .. } | Change::Reparent { list, .. } => *list,
                Change::Group { group, .. } => group.list_id,
                _ => return false,
            };
            other
                .changes
                .iter()
                .any(|c| matches!(c, Change::Place { from, .. } if from.list == list))
        });
        // Undo of an older step makes an ungrouped group again, with its rows alone in it, when
        // they belonged to it or to a pruned group nested in it. A Redo makes no group that stays.
        let group_it_left = !redo
            && self.changes.iter().any(|change| match change {
                Change::Ungroup {
                    group, children, ..
                } => other.undo_may_make(group.id, children),
                _ => false,
            });
        let mine = self.names().all_items();
        group_where_it_was || group_it_left || mine.iter().any(|id| theirs_all.contains(id))
    }

    /// Takes the parts about what `gone` accepts out of the step. `false` when what is left
    /// cannot be applied (nothing is left, or a list or a neighbour it needs is gone), and for a
    /// step that places rows or groups: it goes whole, because the step that moved a group after
    /// it goes too when it stood by such a row, and a seat from before that move splits the group.
    fn forget_gone(&mut self, gone: &mut impl FnMut(Trashable) -> bool) -> bool {
        if !self.needs().into_iter().any(&mut *gone) {
            return true;
        }
        if self.changes.iter().any(Change::places) {
            return false;
        }
        self.changes.retain_mut(|change| match change {
            Change::Trash(t) | Change::Restore(t) | Change::Create(t) | Change::Erase(t) => {
                t.retain(|target| !gone(*target));
                !t.is_empty()
            }
            Change::Update { after, .. } => !gone(Trashable::Item(after.item.id)),
            Change::Barrier(item) => !gone(Trashable::Item(*item)),
            _ => true,
        });
        !self.changes.is_empty() && !self.needs().into_iter().any(gone)
    }

    /// Takes `items` out of what the step did to tags. `false` when that leaves nothing of it: a
    /// deleted tag comes back for the other items, a link of only these does not.
    fn leave_tags_of(&mut self, items: &[ItemId]) -> bool {
        self.changes.retain_mut(|change| match change {
            Change::DropTag { items: on, .. } | Change::MakeTag { items: on, .. } => {
                on.retain(|i| !items.contains(i));
                true
            }
            Change::LinkTag { items: on, .. } | Change::UnlinkTag { items: on, .. } => {
                on.retain(|i| !items.contains(i));
                !on.is_empty()
            }
            _ => true,
        });
        !self.changes.is_empty()
    }

    /// Whether undoing this step can make the ungrouped group `id` again. It must be in the
    /// membership chain an item ends up with (the first recorded for it, as Undo runs backwards),
    /// either innermost or above a group that was already gone: one in `children` was still
    /// there, so Undo only puts the item back into it. A move recording only seats makes none.
    // A later move that empties such a child is not tracked: its own toast replaces this one.
    fn undo_may_make(&self, id: GroupId, children: &[GroupId]) -> bool {
        let mut seen = Vec::new();
        self.changes.iter().any(|change| {
            let (item, member) = match change {
                Change::Regroup { item, group } => (*item, group),
                _ => return false,
            };
            if seen.contains(&item) {
                return false;
            }
            seen.push(item);
            member.as_ref().is_some_and(|m| {
                let mut below = None;
                std::iter::once(&m.group).chain(&m.up).any(|g| {
                    let child = below.replace(g.id);
                    g.id == id && child.is_none_or(|c| !children.contains(&c))
                })
            })
        })
    }

    /// Every item, list and board the step needs to still be in the library.
    #[must_use]
    pub fn needs(&self) -> Vec<Trashable> {
        let names = self.names();
        names
            .stored
            .into_iter()
            .chain(names.items.into_iter().map(Trashable::Item))
            .collect()
    }
}

/// The bytes `formats` holds itself: its inline contents (a blob is only named).
fn inline_bytes(formats: &snipdeck_core::Formats) -> usize {
    contents(formats)
        .iter()
        .map(|c| match c {
            snipdeck_core::Content::Inline(inline) => inline.as_bytes().len(),
            snipdeck_core::Content::Blob { .. } => 0,
        })
        .sum()
}

/// Every content of `formats`, in order.
pub(crate) fn contents(formats: &snipdeck_core::Formats) -> Vec<&snipdeck_core::Content> {
    use snipdeck_core::Format;
    formats
        .iter()
        .flat_map(|format| match format {
            Format::Text(c) | Format::Html(c) | Format::Rtf(c) | Format::Png(c) => vec![c],
            Format::Files(files) => files
                .iter()
                .map(snipdeck_core::FileEntry::content)
                .collect(),
        })
        .collect()
}

/// The oldest step of a stack (oldest first) that holds enough to be worth forgetting; never
/// the newest.
fn oldest_heavy<'a>(stack: impl ExactSizeIterator<Item = &'a Step>) -> Option<usize> {
    let newest = stack.len().checked_sub(1)?;
    stack.take(newest).position(|s| s.bytes() >= LIGHT_STEP)
}

/// The bytes of `stack`, bottom first, that eviction can reach: those of its heavy steps but
/// the newest.
fn freeable<'a>(stack: impl ExactSizeIterator<Item = &'a Step>) -> usize {
    let older = stack.len().saturating_sub(1);
    stack
        .take(older)
        .map(Step::bytes)
        .filter(|&bytes| bytes >= LIGHT_STEP)
        .sum()
}

/// The places of step `at` and of the steps below it in its stack that cannot be applied
/// without it or one already listed, last place first, so they can be removed in turn. Below
/// are the older actions in the undo stack and the newer ones in the redo stack (`redo`).
fn with_dependants<'a>(stack: impl Iterator<Item = &'a Step>, at: usize, redo: bool) -> Vec<usize> {
    let below: Vec<&Step> = stack.take(at + 1).collect();
    let mut gone = vec![at];
    for i in (0..at).rev() {
        // The later action is asked about the earlier one.
        if gone.iter().any(|&g| {
            if redo {
                below[i].depends(below[g], true)
            } else {
                below[g].overlaps(below[i])
            }
        }) {
            gone.push(i);
        }
    }
    gone
}

/// Which steps of a stack to forget (bottom first): those `lost` names, and the ones below that
/// placed rows or groups where a lost one placed them again. Without the later step, taking the
/// earlier one back would put a row inside a group that moved, or out of a list it went to.
fn with_older_places(stack: &[&Step], mut lost: Vec<bool>, redo: bool) -> Vec<bool> {
    let places = |s: &Step| s.changes.iter().any(Change::places);
    for i in (0..stack.len()).rev() {
        lost[i] = lost[i]
            || (places(stack[i])
                && (i + 1..stack.len()).any(|g| {
                    lost[g]
                        && places(stack[g])
                        && if redo {
                            stack[i].moves_with(stack[g], true)
                        } else {
                            stack[g].moves_with(stack[i], false)
                        }
                }));
    }
    lost
}

/// The undo and redo stacks.
#[derive(Debug, Default)]
pub struct History {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    next_id: u64,
    /// The codes a step took from items in the Trash, by its id: Undo hands them back.
    taken: Vec<(u64, Vec<(ItemId, Trigger)>)>,
}

impl History {
    /// An empty history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a new action: it becomes the next undo and the redo stack is cleared. A step
    /// with no changes is not recorded. Returns the step's id.
    pub fn record(&mut self, action: Action, changes: Vec<Change>) -> Option<u64> {
        if changes.is_empty() {
            return None;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.redo.clear();
        self.undo.push_back(Step {
            id,
            action,
            changes,
        });
        self.forget_secrets(id);
        self.trim();
        Some(id)
    }

    /// Step `id` gave an item a code that these items in the Trash held.
    pub fn took_codes(&mut self, id: u64, codes: Vec<(ItemId, Trigger)>) {
        // Those of steps that are forgotten go with this one.
        let (undo, redo) = (&self.undo, &self.redo);
        self.taken
            .retain(|(step, _)| undo.iter().chain(redo).any(|s| s.id == *step));
        if !codes.is_empty() {
            self.taken.push((id, codes));
        }
    }

    /// The codes step `id` took from items in the Trash ([`took_codes`](Self::took_codes)).
    #[must_use]
    pub fn codes_taken(&self, id: u64) -> &[(ItemId, Trigger)] {
        self.taken
            .iter()
            .find(|(step, _)| *step == id)
            .map_or(&[], |(_, codes)| codes)
    }

    /// After step `id` ran (or was taken back): the content of every item it left sensitive is
    /// wiped from the history. Steps waiting for Redo that held it are forgotten.
    fn forget_secrets(&mut self, id: u64) {
        let secret = self
            .undo
            .iter()
            .find(|s| s.id == id)
            .map(Step::made_secret)
            .unwrap_or_default();
        self.forget_content(&secret);
    }

    fn forget_content(&mut self, items: &[ItemId]) {
        for id in items {
            for step in self.undo.iter_mut().filter(|s| s.holds_content_of(*id)) {
                step.forget_content_of(*id);
            }
            let lost = self.redo.iter_mut().map(|s| {
                let held = s.holds_content_of(*id);
                if held {
                    s.wipe_content_of(*id);
                }
                held
            });
            let lost = lost.collect();
            self.forget_redo(lost);
        }
    }

    /// The list that took the items of list `id` when it was deleted without them: the target of
    /// the first item move in the step that trashed it. `None` when the history no longer holds
    /// that step (or the list went with its items).
    #[must_use]
    pub fn list_kept_by(&self, id: snipdeck_core::ListId) -> Option<snipdeck_core::ListId> {
        let step = self.undo.iter().rev().find(|s| {
            s.changes
                .iter()
                .any(|c| matches!(c, Change::Trash(t) if t.contains(&Trashable::List(id))))
        })?;
        step.changes.iter().find_map(|c| match c {
            Change::Place { to, .. } => Some(to.list),
            _ => None,
        })
    }

    /// The step the Undo button names: the one that would be on top once
    /// [`forget_top_barriers`](Self::forget_top_barriers) has run, which is what a click does. It
    /// runs on a copy here, because forgetting a barrier can take older steps along that do not
    /// touch its item (see `with_older_places`).
    #[must_use]
    pub fn next_undo(&self) -> Option<(u64, Action)> {
        let named = |step: &Step| (step.id, step.action);
        let top = self.undo.back()?;
        if !top.is_barrier() {
            return Some(named(top));
        }
        let mut left = Self {
            undo: self.undo.iter().map(Step::without_texts).collect(),
            ..Self::default()
        };
        left.forget_top_barriers();
        left.undo.back().map(named)
    }

    /// Forgets the edits on top that cannot be taken back (see
    /// [`forget_barrier`](Self::forget_barrier)).
    pub fn forget_top_barriers(&mut self) {
        while let Some(id) = self.undo.back().filter(|s| s.is_barrier()).map(|s| s.id) {
            self.forget_barrier(id);
        }
    }

    /// The action Redo would bring back.
    #[must_use]
    pub fn next_redo(&self) -> Option<Action> {
        self.redo.last().map(|s| s.action)
    }

    /// The step Undo would take back: the latest, or step `id` (the toast's). The step stays
    /// on the stack until [`History::undone`] or [`History::drop_undo`] says what became of it,
    /// so a failed undo loses nothing. A step that a later step overlaps (see
    /// [`Step::overlaps`]) is not offered by id: undoing it alone would undo part of the later
    /// one too.
    #[must_use]
    pub fn peek_undo(&self, id: Option<u64>) -> Option<&Step> {
        match id {
            None => self.undo.back(),
            Some(id) => {
                let at = self.undo.iter().position(|s| s.id == id)?;
                let step = self.undo.get(at)?;
                self.undo
                    .iter()
                    .skip(at + 1)
                    .all(|later| !later.overlaps(step))
                    .then_some(step)
            }
        }
    }

    /// Whether step `id` can still be undone alone: it is on the stack and no later step
    /// overlaps it.
    #[must_use]
    pub fn can_undo(&self, id: u64) -> bool {
        self.peek_undo(Some(id)).is_some()
    }

    /// The step Redo would bring back; it stays until [`History::redone`] or
    /// [`History::drop_redo`].
    #[must_use]
    pub fn peek_redo(&self) -> Option<&Step> {
        self.redo.last()
    }

    /// Step `id` was undone: it moves to the redo stack (a step that cannot be redone, an edit
    /// of a sensitive item, is forgotten). A creation is redone from `made`, what it made as it
    /// was when Undo erased it; with `None` (too big, or secret) it is forgotten too.
    pub fn undone(&mut self, id: u64, made: Option<Vec<Made>>) {
        if let Some(at) = self.undo.iter().position(|s| s.id == id)
            && let Some(mut step) = self.undo.remove(at)
            && !step.is_barrier()
        {
            if step.is_creation() {
                let Some(made) = made.filter(|m| !m.is_empty()) else {
                    return;
                };
                step.changes = vec![Change::Recreate(made)];
            }
            // Undoing "not sensitive any more" makes the item sensitive again.
            let secret: Vec<ItemId> = step
                .changes
                .iter()
                .filter_map(|c| match c {
                    Change::Update { before, .. } if before.item.sensitive => Some(before.item.id),
                    _ => None,
                })
                .collect();
            self.redo.push(step);
            self.forget_content(&secret);
            self.trim();
        }
    }

    /// The bytes both stacks keep (see [`HISTORY_BYTE_BUDGET`]).
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.undo.iter().chain(&self.redo).map(Step::bytes).sum()
    }

    /// Enforces the step count and the byte budget. Over the budget, the stack that could free
    /// more bytes gives up its oldest step that holds real memory (undo on a tie), with the steps of
    /// that stack that could not be applied without it: those can be light ones on the same
    /// items. No other light step is dropped for room, and the newest step of a stack stays.
    fn trim(&mut self) {
        while self.undo.len() > HISTORY_LIMIT {
            self.undo.pop_front();
        }
        let mut total = self.bytes();
        while total > HISTORY_BYTE_BUDGET {
            let undo_first = freeable(self.redo.iter()) <= freeable(self.undo.iter());
            let undo = oldest_heavy(self.undo.iter());
            let redo = oldest_heavy(self.redo.iter());
            match (undo, redo) {
                (Some(at), redo) if undo_first || redo.is_none() => {
                    for i in with_dependants(self.undo.iter(), at, false) {
                        total -= self.undo.remove(i).map_or(0, |s| s.bytes());
                    }
                }
                (_, Some(at)) => {
                    for i in with_dependants(self.redo.iter(), at, true) {
                        total -= self.redo.remove(i).bytes();
                    }
                }
                _ => break,
            }
        }
    }

    /// What the steps waiting in Redo will make again: not in the library until then.
    #[must_use]
    pub fn made_by_redo(&self) -> Vec<Trashable> {
        self.redo
            .iter()
            .flat_map(|s| &s.changes)
            .filter_map(|c| match c {
                Change::Recreate(made) => Some(made.iter().map(Made::target)),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// Step `id` can never be undone: forget it.
    pub fn drop_undo(&mut self, id: u64) {
        let lost = self.undo.iter().map(|s| s.id == id).collect();
        self.forget_undo(lost);
    }

    /// Forgets the undo steps `lost` names (bottom first), as [`with_older_places`] says.
    fn forget_undo(&mut self, lost: Vec<bool>) {
        let steps: Vec<&Step> = self.undo.iter().collect();
        let mut lost = with_older_places(&steps, lost, false).into_iter();
        self.undo.retain(|_| !lost.next().unwrap_or(false));
    }

    /// The same for the steps waiting in Redo.
    fn forget_redo(&mut self, lost: Vec<bool>) {
        let steps: Vec<&Step> = self.redo.iter().collect();
        let mut lost = with_older_places(&steps, lost, true).into_iter();
        self.redo.retain(|_| !lost.next().unwrap_or(false));
    }

    /// Undo reached the barrier step `id` (an edit of a sensitive item whose text is not kept):
    /// it is forgotten, and so is what every older step does to the same item, in both stacks.
    /// Such a step holds the item as it was before the edit (maybe not sensitive, maybe the old
    /// secret), and taking it back would overwrite or expose what the edit protected. What the
    /// step did to other items stays, except where it placed them.
    pub fn forget_barrier(&mut self, id: u64) {
        let Some(at) = self.undo.iter().position(|s| s.id == id) else {
            return;
        };
        let Some(barrier) = self.undo.remove(at) else {
            return;
        };
        let keep = |s: &mut Step| s.outlives(&barrier);
        let lost = self
            .undo
            .iter_mut()
            .enumerate()
            .map(|(i, s)| i < at && !keep(s))
            .collect();
        self.forget_undo(lost);
        let lost = self.redo.iter_mut().map(|s| !keep(s)).collect();
        self.forget_redo(lost);
    }

    /// The step on top of the redo stack was redone: Undo can take it back again.
    pub fn redone(&mut self) {
        if let Some(mut step) = self.redo.pop() {
            // A creation is a creation again, so a second Undo is as careful as the first with
            // what is in the Trash by then. An import or a save names its items too, so it
            // still leaves what the person added to its lists afterwards (audit 4 M4).
            if !step.changes.is_empty()
                && step
                    .changes
                    .iter()
                    .all(|c| matches!(c, Change::Recreate(_)))
            {
                step.changes = created_again(&step.changes, step.action.names_contents());
            }
            let id = step.id;
            self.undo.push_back(step);
            self.forget_secrets(id);
            self.trim();
        }
    }

    /// The step on top of the redo stack can never be redone: forget it.
    pub fn drop_redo(&mut self) {
        let mut lost = vec![false; self.redo.len()];
        if let Some(top) = lost.last_mut() {
            *top = true;
        }
        self.forget_redo(lost);
    }

    /// A purge removed what `gone` accepts: each step loses the parts that were about it, so a
    /// bulk delete still brings back the items that are left; a step that cannot be applied
    /// without it, or that placed it, is forgotten, in both stacks.
    pub fn forget_gone(&mut self, mut gone: impl FnMut(Trashable) -> bool) {
        let lost = self.undo.iter_mut().map(|s| !s.forget_gone(&mut gone));
        let lost = lost.collect();
        self.forget_undo(lost);
        let lost = self.redo.iter_mut().map(|s| !s.forget_gone(&mut gone));
        let lost = lost.collect();
        self.forget_redo(lost);
    }

    /// Forgets everything (the library changed under it: a restore from a backup).
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.taken.clear();
    }

    /// How many steps Undo can take back.
    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trash(n: usize) -> Vec<Change> {
        (0..n)
            .map(|_| Change::Trash(vec![Trashable::Item(ItemId::generate())]))
            .collect()
    }

    /// An edit step that holds `n` bytes of text (before and after together).
    fn edit_of(n: usize) -> Vec<Change> {
        use snipdeck_core::{Item, ItemKind, ListId, Timestamp};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let item = Item::new(ListId::generate(), "a".to_owned(), ItemKind::Text, now);
        let snap = |len| {
            Box::new(Snap {
                item: item.clone(),
                text: Some("x".repeat(len)),
                formats: None,
                blobs: Vec::new(),
                trigger: None,
            })
        };
        vec![Change::Update {
            before: snap(n / 2),
            after: snap(n - n / 2),
        }]
    }

    #[test]
    fn the_history_forgets_the_oldest_steps_past_its_byte_budget() {
        let mut h = History::new();
        let first = h.record(Action::Edit, edit_of(8 << 20)).unwrap();
        for _ in 0..9 {
            h.record(Action::Edit, edit_of(8 << 20));
        }
        // Ten 8 MiB steps are 80 MiB: the budget is 64 MiB, so the two oldest are gone.
        assert!(h.bytes() <= HISTORY_BYTE_BUDGET, "{} bytes", h.bytes());
        assert_eq!(h.undo_len(), 8);
        assert!(
            h.peek_undo(Some(first)).is_none(),
            "the oldest step went first"
        );
    }

    #[test]
    fn undone_and_redone_steps_count_toward_the_same_budget() {
        let mut h = History::new();
        for _ in 0..8 {
            h.record(Action::Edit, edit_of(8 << 20));
        }
        assert_eq!(h.bytes(), 64 << 20, "exactly the budget stays");
        for _ in 0..4 {
            let id = h.peek_undo(None).unwrap().id;
            h.undone(id, None);
        }
        assert_eq!(h.bytes(), 64 << 20, "redo steps are held too");
        h.record(Action::Edit, edit_of(8 << 20));
        assert!(h.bytes() <= HISTORY_BYTE_BUDGET);
    }

    #[test]
    fn one_step_bigger_than_the_budget_is_still_kept() {
        let mut h = History::new();
        h.record(Action::Edit, edit_of(1 << 20));
        h.record(Action::Edit, edit_of(HISTORY_BYTE_BUDGET + 1));
        assert_eq!(h.undo_len(), 1, "only the newest, which alone is over");
    }

    /// A creation undone, whose Redo holds `bytes` of blobs.
    fn undo_a_paste(h: &mut History, bytes: usize) {
        use snipdeck_core::{Item, ItemKind, ListId, Placement, Timestamp};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let item = Item::new(ListId::generate(), "p".to_owned(), ItemKind::Image, now);
        let id = h.peek_undo(None).unwrap().id;
        h.undone(
            id,
            Some(vec![Made::Item(Box::new(MadeItem {
                item,
                formats: text_formats(1),
                blobs: vec![vec![0; bytes]],
                trigger: None,
                at: Placement::Last,
                group: None,
            }))]),
        );
    }

    fn text_formats(len: usize) -> snipdeck_core::Formats {
        snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(
            snipdeck_core::Content::Inline(snipdeck_core::Inline::new(vec![b'x'; len]).unwrap()),
        )])
        .unwrap()
    }

    #[test]
    fn small_steps_are_not_dropped_when_redo_holds_the_bytes() {
        let mut h = History::new();
        for _ in 0..40 {
            h.record(Action::Edit, edit_of(100));
        }
        for _ in 0..6 {
            let id = ItemId::generate();
            h.record(Action::Add, vec![Change::Create(vec![Trashable::Item(id)])]);
        }
        for _ in 0..6 {
            undo_a_paste(&mut h, 12 << 20);
        }
        assert!(h.bytes() <= HISTORY_BYTE_BUDGET, "{} bytes", h.bytes());
        assert_eq!(h.undo_len(), 40, "dropping these would free nothing");
    }

    #[test]
    fn a_big_old_step_goes_without_the_small_ones_around_it() {
        let mut h = History::new();
        let small = h.record(Action::Edit, edit_of(100)).unwrap();
        let big = h.record(Action::Edit, edit_of(40 << 20)).unwrap();
        h.record(Action::Edit, edit_of(40 << 20));
        assert!(h.peek_undo(Some(big)).is_none());
        assert!(h.peek_undo(Some(small)).is_some());
        assert_eq!(h.undo_len(), 2);
    }

    #[test]
    fn inline_contents_count_toward_the_budget() {
        use snipdeck_core::{Item, ItemKind, ListId, Placement, Timestamp};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let item = Item::new(ListId::generate(), "a".to_owned(), ItemKind::Text, now);
        let made = MadeItem {
            item: item.clone(),
            formats: text_formats(1000),
            blobs: Vec::new(),
            trigger: None,
            at: Placement::Last,
            group: None,
        };
        let snap = Snap {
            item,
            text: None,
            formats: Some(text_formats(500)),
            blobs: vec![vec![0; 200]],
            trigger: None,
        };
        let step = Step {
            id: 1,
            action: Action::Edit,
            changes: vec![
                Change::Recreate(vec![Made::Item(Box::new(made))]),
                Change::Update {
                    before: Box::new(snap.clone()),
                    after: Box::new(snap),
                },
            ],
        };
        assert_eq!(step.bytes(), 2400);
    }

    #[test]
    fn a_run_moved_since_takes_the_older_move_s_button_away() {
        use snipdeck_core::ListId;
        let seat = |list, prev| snipdeck_store::Seat {
            list,
            group: None,
            rank: 5,
            prev,
            next: None,
        };
        let (from, to) = (ListId::generate(), ListId::generate());
        let mut h = History::new();
        let moved = h
            .record(
                Action::Move,
                vec![Change::Place {
                    id: ItemId::generate(),
                    from: seat(from, Some(ItemId::generate())),
                    to: seat(to, None),
                }],
            )
            .unwrap();
        assert!(h.can_undo(moved));
        // Moving a group names only where it went, not its members: the row above the moved
        // item may be one of them.
        h.record(
            Action::Reorder,
            vec![Change::MoveRun {
                group: snipdeck_core::GroupId::generate(),
                list: from,
                from: Placement::First,
                to: Placement::Last,
            }],
        );
        assert!(!h.can_undo(moved));
    }

    fn seat(list: ListId, prev: Option<ItemId>) -> Seat {
        Seat {
            list,
            group: None,
            rank: 5,
            prev,
            next: None,
        }
    }

    /// A move of an item from `from`, where it sat under `prev`, to another list.
    fn item_move(from: ListId, prev: Option<ItemId>) -> Vec<Change> {
        vec![Change::Place {
            id: ItemId::generate(),
            from: seat(from, prev),
            to: seat(ListId::generate(), None),
        }]
    }

    fn group_move(list: ListId) -> Vec<Change> {
        vec![Change::MoveRun {
            group: GroupId::generate(),
            list,
            from: Placement::First,
            to: Placement::Last,
        }]
    }

    #[test]
    fn a_group_moved_to_the_top_takes_the_first_row_s_undo_away() {
        let list = ListId::generate();
        let mut h = History::new();
        let moved = h.record(Action::Move, item_move(list, None)).unwrap();
        h.record(Action::Reorder, group_move(list));
        assert!(!h.can_undo(moved), "the group may sit where the row was");
    }

    #[test]
    fn a_step_that_moves_no_row_of_the_list_keeps_undo() {
        let (list, above) = (ListId::generate(), ItemId::generate());
        let mut h = History::new();
        let moved = h
            .record(Action::Move, item_move(list, Some(above)))
            .unwrap();
        h.record(Action::Reorder, group_move(ListId::generate()));
        assert!(h.can_undo(moved), "a group moved in another list");
        h.record(
            Action::Edit,
            vec![Change::Update {
                before: snap_of(above, 1),
                after: snap_of(above, 2),
            }],
        );
        assert!(h.can_undo(moved), "an edit of the row above moves nothing");
    }

    #[test]
    fn grouping_the_neighbours_takes_the_move_s_button_away() {
        let (list, p, q) = (ListId::generate(), ItemId::generate(), ItemId::generate());
        let mut h = History::new();
        let moved = h.record(Action::Move, item_move(list, Some(p))).unwrap();
        // P and Q sit side by side once the row between them left: grouping moves nothing.
        h.record(
            Action::Group,
            vec![Change::Group {
                group: Group::new(list, snipdeck_core::Name::new("g").unwrap()),
                members: vec![p, q],
                children: Vec::new(),
            }],
        );
        assert!(!h.can_undo(moved), "the row would land inside the group");
    }

    /// A step that makes an image of `bytes` again in `list`, and holds it. (A redone paste is a
    /// plain creation, which holds nothing.)
    fn heavy_paste(h: &mut History, list: ListId, bytes: usize) {
        use snipdeck_core::{Item, ItemKind, Placement, Timestamp};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let item = Item::new(list, "p".to_owned(), ItemKind::Image, now);
        h.record(
            Action::Add,
            vec![Change::Recreate(vec![Made::Item(Box::new(MadeItem {
                item,
                formats: text_formats(1),
                blobs: vec![vec![0; bytes]],
                trigger: None,
                at: Placement::Last,
                group: None,
            }))])],
        );
    }

    #[test]
    fn evicting_a_heavy_paste_keeps_the_older_moves_in_its_list() {
        let list = ListId::generate();
        let mut h = History::new();
        let moved = h.record(Action::Move, item_move(list, None)).unwrap();
        heavy_paste(&mut h, list, 2 << 20);
        h.record(Action::Edit, edit_of(63 << 20));
        assert_eq!(h.undo_len(), 2, "only the paste went");
        assert!(h.undo.iter().any(|s| s.id == moved));
    }

    #[test]
    fn bytes_that_cannot_be_evicted_do_not_pick_the_stack() {
        let (x, y) = (ItemId::generate(), ItemId::generate());
        let mut h = History::new();
        for _ in 0..40 {
            h.record(Action::Edit, edit_item(x, 100));
        }
        h.record(Action::Edit, edit_item(x, 400 << 10));
        h.record(Action::Edit, edit_item(y, 34 << 20));
        for _ in 0..2 {
            let id = ItemId::generate();
            h.record(Action::Add, vec![Change::Create(vec![Trashable::Item(id)])]);
        }
        undo_a_paste(&mut h, 15 << 20);
        undo_a_paste(&mut h, 16 << 20);
        assert!(h.bytes() <= HISTORY_BYTE_BUDGET, "{} bytes", h.bytes());
        assert_eq!(h.undo_len(), 42, "a redo step frees the room");
    }

    #[test]
    fn light_steps_do_not_count_as_room_a_stack_can_free() {
        let mut h = History::new();
        let kept = h.record(Action::Edit, edit_of(1 << 20)).unwrap();
        for _ in 0..90 {
            h.record(Action::Edit, edit_of(300 << 10));
        }
        h.record(Action::Edit, edit_of(100));
        for _ in 0..2 {
            let id = ItemId::generate();
            h.record(Action::Add, vec![Change::Create(vec![Trashable::Item(id)])]);
        }
        undo_a_paste(&mut h, 19 << 20);
        undo_a_paste(&mut h, 20 << 20);
        assert!(h.bytes() <= HISTORY_BYTE_BUDGET, "{} bytes", h.bytes());
        assert!(
            h.peek_undo(Some(kept)).is_some(),
            "a redo step frees the room"
        );
    }

    fn group_in(list: ListId) -> Group {
        Group::new(list, snipdeck_core::Name::new("g").unwrap())
    }

    /// What a move by the list chooser records: the membership, then the seat.
    fn chooser_move(id: ItemId, group: &Group, up: &[&Group]) -> Vec<Change> {
        let from = Seat {
            group: Some(group.id),
            ..seat(group.list_id, None)
        };
        vec![
            Change::Regroup {
                item: id,
                group: Some(Membership {
                    group: group.clone(),
                    up: up.iter().map(|&g| g.clone()).collect(),
                }),
            },
            Change::Place {
                id,
                from,
                to: seat(ListId::generate(), None),
            },
        ]
    }

    fn ungroup_of(group: &Group, member: ItemId) -> Vec<Change> {
        vec![Change::Ungroup {
            group: group.clone(),
            members: vec![member],
            children: Vec::new(),
        }]
    }

    #[test]
    fn ungrouping_around_a_group_that_is_still_there_keeps_the_move_s_button() {
        let (list, m, n) = (ListId::generate(), ItemId::generate(), ItemId::generate());
        let (parent, sub) = (group_in(list), group_in(list));
        let mut h = History::new();
        let moved = h
            .record(Action::Move, chooser_move(m, &sub, &[&parent]))
            .unwrap();
        h.record(
            Action::Group,
            vec![Change::Ungroup {
                group: parent,
                members: vec![n],
                children: vec![sub.id],
            }],
        );
        assert!(
            h.can_undo(moved),
            "M goes back into it, and nothing is made"
        );
    }

    #[test]
    fn ungrouping_a_group_undo_would_make_again_takes_the_move_s_button_away() {
        let (list, m, n) = (ListId::generate(), ItemId::generate(), ItemId::generate());
        let (parent, sub, other) = (group_in(list), group_in(list), group_in(list));
        // The move emptied `sub`, so the Ungroup of `parent` records no nested group.
        for gone in [&sub, &parent] {
            let mut h = History::new();
            let moved = h
                .record(Action::Move, chooser_move(m, &sub, &[&parent]))
                .unwrap();
            h.record(Action::Group, ungroup_of(&other, n));
            assert!(h.can_undo(moved), "another group of the list");
            h.record(Action::Group, ungroup_of(gone, n));
            assert!(!h.can_undo(moved), "it would come back holding M alone");
        }
    }

    #[test]
    fn the_group_a_drag_put_the_row_in_is_not_made_again_by_undo() {
        let (list, m, n) = (ListId::generate(), ItemId::generate(), ItemId::generate());
        let (left, joined) = (group_in(list), group_in(list));
        let mut h = History::new();
        let mut changes = chooser_move(m, &left, &[]);
        changes.push(Change::Regroup {
            item: m,
            group: Some(Membership {
                group: joined.clone(),
                up: Vec::new(),
            }),
        });
        let moved = h.record(Action::Reorder, changes).unwrap();
        h.record(Action::Group, ungroup_of(&joined, n));
        assert!(
            h.can_undo(moved),
            "the first membership is what Undo ends on"
        );
    }

    #[test]
    fn a_move_that_records_only_the_seat_keeps_its_undo_through_an_ungroup() {
        let (list, m, n) = (ListId::generate(), ItemId::generate(), ItemId::generate());
        let left = group_in(list);
        let mut h = History::new();
        let by_tab = chooser_move(m, &left, &[]).split_off(1);
        let moved = h.record(Action::Move, by_tab).unwrap();
        h.record(Action::Group, ungroup_of(&left, n));
        assert!(h.can_undo(moved), "M goes back to its place, in no group");
        // Forgetting the edit of N takes the Ungroup with it, not the move.
        h.record(Action::Edit, edit_item(n, 40 << 20));
        h.record(Action::Edit, edit_of(40 << 20));
        h.record(Action::Edit, edit_of(100));
        assert!(h.peek_undo(Some(moved)).is_some());
    }

    #[test]
    fn an_evicted_group_move_keeps_the_older_move_it_never_needed() {
        let (list, big) = (ListId::generate(), ItemId::generate());
        let mut h = History::new();
        // A group move withdraws an earlier item move's Undo, not the other way round: here
        // the item move is the later one, so evicting it needs nothing of the group move.
        let group = h.record(Action::Reorder, group_move(list)).unwrap();
        let mut heavy = item_move(list, None);
        heavy.extend(edit_item(big, 40 << 20));
        h.record(Action::Move, heavy);
        h.record(Action::Edit, edit_of(40 << 20));
        assert_eq!(h.undo_len(), 2, "only the heavy step went");
        assert!(h.undo.iter().any(|s| s.id == group));
    }

    fn snap_of(id: ItemId, len: usize) -> Box<Snap> {
        use snipdeck_core::{Item, ItemKind, Timestamp};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let mut item = Item::new(ListId::generate(), "a".to_owned(), ItemKind::Text, now);
        item.id = id;
        Box::new(Snap {
            item,
            text: Some("x".repeat(len)),
            formats: None,
            blobs: Vec::new(),
            trigger: None,
        })
    }

    /// An edit of item `id` holding `n` bytes.
    fn edit_item(id: ItemId, n: usize) -> Vec<Change> {
        vec![Change::Update {
            before: snap_of(id, n / 2),
            after: snap_of(id, n - n / 2),
        }]
    }

    #[test]
    fn an_evicted_step_takes_the_older_steps_it_overlaps() {
        let (x, y) = (ItemId::generate(), ItemId::generate());
        let mut h = History::new();
        h.record(Action::Edit, edit_item(x, 100));
        h.record(Action::Edit, edit_item(x, 40 << 20));
        let other = h.record(Action::Edit, edit_item(y, 100)).unwrap();
        h.record(Action::Edit, edit_of(40 << 20));
        assert_eq!(h.undo_len(), 2, "both steps on x went");
        assert!(h.peek_undo(Some(other)).is_some());
    }

    #[test]
    fn redo_goes_first_when_it_holds_most_of_the_bytes() {
        let x = ItemId::generate();
        let mut h = History::new();
        for _ in 0..40 {
            h.record(Action::Edit, edit_item(x, 100));
        }
        h.record(Action::Edit, edit_item(x, 400 << 10));
        h.record(
            Action::Add,
            vec![Change::Create(vec![Trashable::Item(ItemId::generate())])],
        );
        for _ in 0..6 {
            let id = ItemId::generate();
            h.record(Action::Add, vec![Change::Create(vec![Trashable::Item(id)])]);
        }
        for _ in 0..6 {
            undo_a_paste(&mut h, 12 << 20);
        }
        assert!(h.bytes() <= HISTORY_BYTE_BUDGET, "{} bytes", h.bytes());
        assert_eq!(h.undo_len(), 42, "a redone paste frees the room");
    }

    #[test]
    fn a_recreated_list_takes_the_redo_steps_that_need_it() {
        use snipdeck_core::{BoardId, Item, ItemKind, List, Placement, Timestamp};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let list = List::new(
            BoardId::generate(),
            snipdeck_core::Name::new("l").unwrap(),
            now,
        );
        let item = Item::new(list.id, "p".to_owned(), ItemKind::Image, now);
        let mut h = History::new();
        h.record(Action::Delete, trash(1));
        let made = h
            .record(
                Action::Add,
                vec![Change::Create(vec![Trashable::List(list.id)])],
            )
            .unwrap();
        let moved_in = h
            .record(
                Action::Move,
                vec![Change::Place {
                    id: ItemId::generate(),
                    from: seat(ListId::generate(), None),
                    to: seat(list.id, None),
                }],
            )
            .unwrap();
        h.undone(moved_in, None);
        h.undone(
            made,
            Some(vec![Made::List(Box::new(MadeList {
                list,
                at: Placement::Last,
                items: vec![MadeItem {
                    item,
                    formats: text_formats(1),
                    blobs: vec![vec![0; 70 << 20]],
                    trigger: None,
                    at: Placement::Last,
                    group: None,
                }],
            }))]),
        );
        let first = h.peek_undo(None).unwrap().id;
        h.undone(first, None);
        assert_eq!(
            h.redo.len(),
            1,
            "the move into the list went with its creation"
        );
    }

    #[test]
    fn the_latest_step_is_the_first_undone_and_redo_returns_it() {
        let mut h = History::new();
        h.record(Action::Add, trash(1));
        h.record(Action::Delete, trash(1));
        assert_eq!(h.next_undo().map(|(_, a)| a), Some(Action::Delete));
        let step = h.peek_undo(None).unwrap().id;
        assert_eq!(
            h.next_undo().map(|(_, a)| a),
            Some(Action::Delete),
            "peeking takes nothing"
        );
        h.undone(step, None);
        assert_eq!(h.next_undo().map(|(_, a)| a), Some(Action::Add));
        assert_eq!(h.next_redo(), Some(Action::Delete));
        assert!(h.peek_redo().is_some());
        h.redone();
        assert_eq!(h.next_undo().map(|(_, a)| a), Some(Action::Delete));
        assert_eq!(h.next_redo(), None);
    }

    #[test]
    fn a_redone_import_is_a_creation_naming_its_items_again() {
        use snipdeck_core::{BoardId, Item, ItemKind, List, Name, Placement, Timestamp};
        let now: Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let list = List::new(BoardId::generate(), Name::new("L").unwrap(), now);
        let item = Item::new(list.id, "a".to_owned(), ItemKind::Text, now);
        let made = MadeList {
            list: list.clone(),
            at: Placement::Last,
            items: vec![MadeItem {
                item: item.clone(),
                formats: snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(
                    snipdeck_core::Content::Inline(
                        snipdeck_core::Inline::new(b"x".to_vec()).unwrap(),
                    ),
                )])
                .unwrap(),
                blobs: Vec::new(),
                trigger: None,
                at: Placement::Last,
                group: None,
            }],
        };
        let mut h = History::new();
        h.record(
            Action::Restore,
            vec![
                Change::Create(vec![Trashable::List(list.id)]),
                Change::Create(vec![Trashable::Item(item.id)]),
            ],
        );
        let id = h.peek_undo(None).unwrap().id;
        h.undone(id, Some(vec![Made::List(Box::new(made))]));
        assert!(!h.peek_redo().unwrap().is_creation());
        h.redone();
        let step = h.peek_undo(None).unwrap();
        assert!(step.is_creation(), "a second Undo treats it as an import");
        assert_eq!(
            step.changes,
            [
                Change::Create(vec![Trashable::List(list.id)]),
                Change::Create(vec![Trashable::Item(item.id)]),
            ]
        );
    }

    #[test]
    fn a_new_action_clears_redo() {
        let mut h = History::new();
        h.record(Action::Add, trash(1));
        let step = h.peek_undo(None).unwrap().id;
        h.undone(step, None);
        assert!(h.next_redo().is_some());
        h.record(Action::Edit, trash(1));
        assert_eq!(h.next_redo(), None);
    }

    #[test]
    fn a_step_without_changes_is_not_recorded() {
        let mut h = History::new();
        assert_eq!(h.record(Action::Move, Vec::new()), None);
        assert_eq!(h.undo_len(), 0);
    }

    #[test]
    fn a_bulk_step_is_one_step_and_undoes_in_reverse_order() {
        let mut h = History::new();
        let (a, b) = (ItemId::generate(), ItemId::generate());
        h.record(
            Action::Delete,
            vec![
                Change::Trash(vec![Trashable::Item(a)]),
                Change::Trash(vec![Trashable::Item(b)]),
            ],
        );
        assert_eq!(h.undo_len(), 1);
        let step = h.peek_undo(None).unwrap();
        assert_eq!(
            step.undo_changes(),
            vec![
                Change::Restore(vec![Trashable::Item(b)]),
                Change::Restore(vec![Trashable::Item(a)]),
            ]
        );
    }

    #[test]
    fn the_history_keeps_the_newest_steps_up_to_its_limit() {
        let mut h = History::new();
        for _ in 0..HISTORY_LIMIT + 10 {
            h.record(Action::Pin, trash(1));
        }
        assert_eq!(h.undo_len(), HISTORY_LIMIT);
        const { assert!(HISTORY_LIMIT >= 50) };
    }

    #[test]
    fn a_step_can_be_taken_by_id_from_the_middle() {
        let mut h = History::new();
        let first = h.record(Action::Delete, trash(1)).unwrap();
        h.record(Action::Pin, trash(1));
        // The two steps touch different items, so the older one can be taken by its id.
        let step = h.peek_undo(Some(first)).unwrap();
        assert_eq!(step.action, Action::Delete);
        h.undone(first, None);
        assert_eq!(h.next_undo().map(|(_, a)| a), Some(Action::Pin));
        assert!(h.peek_undo(Some(first)).is_none());
    }

    #[test]
    fn a_step_a_later_step_overlaps_cannot_be_taken_alone() {
        let mut h = History::new();
        let item = ItemId::generate();
        let first = h
            .record(
                Action::Delete,
                vec![Change::Trash(vec![Trashable::Item(item)])],
            )
            .unwrap();
        let second = h
            .record(
                Action::Pin,
                vec![Change::Trash(vec![Trashable::Item(item)])],
            )
            .unwrap();
        assert!(!h.can_undo(first), "the later step touches the same item");
        assert!(h.can_undo(second));
        h.drop_undo(second);
        assert!(h.can_undo(first), "and it can again once that step is gone");
    }

    #[test]
    fn a_barrier_leaves_the_undo_list_without_reaching_redo() {
        let mut h = History::new();
        h.record(Action::Pin, trash(1));
        let barrier = h
            .record(Action::Edit, vec![Change::Barrier(ItemId::generate())])
            .unwrap();
        assert!(h.peek_undo(None).unwrap().is_barrier());
        h.undone(barrier, None);
        assert_eq!(h.next_redo(), None, "it cannot be redone");
        assert_eq!(
            h.next_undo().map(|(_, a)| a),
            Some(Action::Pin),
            "the older step is next"
        );
    }

    #[test]
    fn forgetting_a_barrier_also_forgets_older_steps_of_the_same_item() {
        let mut h = History::new();
        let secret = ItemId::generate();
        let other = ItemId::generate();
        let step = |id| vec![Change::Trash(vec![Trashable::Item(id)])];
        h.record(Action::Delete, step(secret));
        h.record(Action::Pin, step(other));
        let barrier = h
            .record(Action::Edit, vec![Change::Barrier(secret)])
            .unwrap();
        h.forget_barrier(barrier);
        assert_eq!(h.undo_len(), 1, "the older step of the secret is gone");
        assert_eq!(
            h.next_undo().map(|(_, a)| a),
            Some(Action::Pin),
            "another item's step stays"
        );
    }

    /// Undo makes an item sensitive again, so the waiting edit that held its text is forgotten. That
    /// edit also moved the item to another list: the drag there after it cannot be redone alone.
    #[test]
    fn a_redo_forgotten_for_a_secret_takes_the_later_move_of_the_item_with_it() {
        use snipdeck_core::{Item, ItemKind, ListId};
        let now: snipdeck_core::Timestamp = "2026-10-17T10:30:00Z".parse().unwrap();
        let item = Item::new(ListId::generate(), "a".to_owned(), ItemKind::Text, now);
        let snap = |sensitive, text: &str| {
            let mut item = item.clone();
            item.sensitive = sensitive;
            Box::new(Snap {
                item,
                text: Some(text.to_owned()),
                formats: None,
                blobs: Vec::new(),
                trigger: None,
            })
        };
        let seat = |list, rank| Seat {
            list,
            group: None,
            rank,
            prev: None,
            next: None,
        };
        let there = ListId::generate();
        let update = |before, after| Change::Update { before, after };
        let place = |from, to| Change::Place {
            id: item.id,
            from,
            to,
        };
        let mut h = History::new();
        let steps = [
            vec![update(snap(true, ""), snap(false, "a"))],
            vec![
                update(snap(false, "a"), snap(false, "b")),
                place(seat(item.list_id, 0), seat(there, 0)),
            ],
            vec![place(seat(there, 0), seat(there, 5))],
        ];
        let ids = steps.map(|changes| h.record(Action::Edit, changes).unwrap());
        for id in ids.into_iter().rev() {
            h.undone(id, None);
        }
        assert_eq!(h.next_redo(), None, "the last move waits alone");
    }

    #[test]
    fn inverting_twice_gives_the_change_back() {
        let id = ItemId::generate();
        let list = ListId::generate();
        let seat = |rank| Seat {
            list,
            group: None,
            rank,
            prev: None,
            next: None,
        };
        let change = Change::Place {
            id,
            from: seat(1),
            to: seat(2),
        };
        assert_eq!(change.inverse().inverse(), change);
    }

    #[test]
    fn a_nest_swaps_its_two_places_and_a_group_with_children_becomes_an_ungroup_with_them() {
        let (group, parent, child) = (
            GroupId::generate(),
            GroupId::generate(),
            GroupId::generate(),
        );
        let item = ItemId::generate();
        let list = ListId::generate();
        let nest = Change::Reparent {
            group,
            list,
            from: (None, Placement::First),
            to: (Some(parent), Placement::After(item)),
        };
        assert_eq!(
            nest.inverse(),
            Change::Reparent {
                group,
                list,
                from: (Some(parent), Placement::After(item)),
                to: (None, Placement::First),
            },
            "undo takes it out to where it was"
        );
        assert_eq!(nest.inverse().inverse(), nest);
        let made = Change::Group {
            group: Group::new(ListId::generate(), snipdeck_core::Name::new("G").unwrap()),
            members: vec![item],
            children: vec![child],
        };
        let Change::Ungroup {
            children, members, ..
        } = made.inverse()
        else {
            panic!("the inverse of Group is Ungroup");
        };
        assert_eq!((children, members), (vec![child], vec![item]));
        assert_eq!(made.inverse().inverse(), made);
    }

    #[test]
    fn the_oldest_steps_go_when_replaced_files_would_hold_too_much() {
        let step = |bytes: usize| {
            let item = Item::new(
                ListId::generate(),
                "Logo".into(),
                snipdeck_core::ItemKind::Image,
                snipdeck_core::Timestamp::UNIX_EPOCH,
            );
            let snap = |blobs: Vec<Vec<u8>>| {
                Box::new(Snap {
                    item: item.clone(),
                    text: None,
                    formats: None,
                    blobs,
                    trigger: None,
                })
            };
            vec![Change::Update {
                before: snap(vec![vec![0; bytes / 2]]),
                after: snap(vec![vec![0; bytes - bytes / 2]]),
            }]
        };
        let mut history = History::default();
        for _ in 0..3 {
            history.record(Action::Edit, step(HISTORY_BYTE_BUDGET / 3));
        }
        assert_eq!(history.undo_len(), 3, "exactly at the limit");
        history.record(Action::Edit, step(2));
        assert_eq!(history.undo_len(), 3, "the oldest went");
        history.record(Action::Edit, step(HISTORY_BYTE_BUDGET));
        assert_eq!(
            history.undo_len(),
            2,
            "the newest, and the light one, which is never forgotten"
        );
    }
}
