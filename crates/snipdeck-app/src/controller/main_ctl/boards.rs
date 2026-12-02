//! The Manage boards window's operations, and deleting a board or a list without being on it.
//!
//! A board or list delete asks what becomes of its contents (the owner's choice): they move to a
//! board or list the person names, or go to the Trash with it. Either way it is one Undo step.

use snipdeck_core::{
    BoardId, ItemId, List, ListAccent, ListIcon, ListId, Name, Placement, Timestamp,
};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_store::{Batch, ItemRepo as _, ListRepo as _, TrashRepo as _, Trashable};

use super::super::{Controller, Library, ToastMessage, failed, history_ctl::move_recorded};
use super::neutral_toast;
use crate::history::{Action, Change};
use crate::host::ClipboardText;
use crate::main_window::{place_of, reorder};

/// A board in the Manage boards window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardRow {
    /// The board.
    pub id: BoardId,
    /// Its name.
    pub name: String,
    /// Its colour, if it has one.
    pub accent: Option<ListAccent>,
    /// Its icon, if it has one.
    pub icon: Option<ListIcon>,
    /// How many lists it holds.
    pub lists: usize,
    /// How many items its lists hold.
    pub items: usize,
    /// It is the board Snipdeck opens on.
    pub start: bool,
    /// It is the board open in the Main window.
    pub open: bool,
}

/// What becomes of a board's lists (and their items) when the board is deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardContents {
    /// The lists move to the end of this board; only the board goes to the Trash.
    MoveTo(BoardId),
    /// The lists and their items go to the Trash with the board.
    Delete,
}

/// What becomes of a list's items when the list is deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListContents {
    /// The items stay on the board: they move to its first other list, or to a new list named
    /// like a new library's first list when this was the board's only one.
    Keep,
    /// The items move to the end of this list (on any board); only the list goes to the Trash.
    MoveTo(ListId),
    /// The items go to the Trash with the list.
    Delete,
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Opens the Manage boards window (Main shows it on its next redraw).
    pub fn main_manage_boards_open(&mut self) {
        self.main_fresh();
        self.main.set_board_menu(false);
        self.boards_manager = true;
    }

    /// The Manage boards window closed.
    pub fn main_manage_boards_close(&mut self) {
        self.boards_manager = false;
    }

    /// Every board with its counts, while the Manage boards window is wanted.
    pub(super) fn board_rows(&self) -> Option<Vec<BoardRow>> {
        if !self.boards_manager {
            return None;
        }
        let start = self.start_board();
        let open = self.main.board();
        let rows = self
            .main
            .boards()
            .iter()
            .map(|b| {
                let lists = self.store.lists(b.id).unwrap_or_default();
                let items = lists
                    .iter()
                    .map(|l| self.store.items(l.id).map_or(0, |i| i.len()))
                    .sum();
                BoardRow {
                    id: b.id,
                    name: b.name.as_str().to_owned(),
                    accent: b.accent,
                    icon: b.icon,
                    lists: lists.len(),
                    items,
                    start: Some(b.id) == start,
                    open: Some(b.id) == open,
                }
            })
            .collect();
        Some(rows)
    }

    /// The board Snipdeck opens on: the one chosen in the manager, else the first.
    #[must_use]
    pub fn start_board(&self) -> Option<BoardId> {
        let chosen = self.settings.start_board.parse::<BoardId>().ok();
        chosen
            .filter(|id| self.main.boards().iter().any(|b| b.id == *id))
            .or_else(|| self.main.boards().first().map(|b| b.id))
    }

    /// Makes board `id` the one Snipdeck opens on.
    pub fn main_set_start_board(&mut self, id: BoardId) {
        self.main_fresh();
        if self.main.boards().iter().any(|b| b.id == id) {
            self.update_settings(|s| s.start_board = id.to_string());
        }
    }

    /// Opens board `id` in the Main window from the manager.
    pub fn main_manage_boards_open_board(&mut self, id: BoardId) {
        self.main_fresh();
        self.open_board(id);
        self.revealed = None;
    }

    /// Moves board `id` one place up (-1) or down (+1), wherever the open board is.
    pub fn main_move_board(&mut self, id: BoardId, delta: isize) {
        self.main_fresh();
        let order: Vec<BoardId> = self.main.boards().iter().map(|b| b.id).collect();
        let Some(from) = order.iter().position(|b| *b == id) else {
            return;
        };
        let Some((to, placement)) = reorder(&order, from, delta) else {
            return;
        };
        let done = self.store.move_board(id, placement);
        if done.is_ok() {
            self.record_step(
                Action::Reorder,
                vec![Change::MoveBoard {
                    id,
                    from: place_of(&order, from),
                    to: placement,
                }],
            );
        }
        self.finish(&done, None);
        if done.is_ok() {
            self.announce_placed(to + 1, order.len());
        }
    }

    /// Every live item of board `id`, list by list.
    pub(super) fn board_item_ids(&self, id: BoardId) -> Vec<ItemId> {
        self.store
            .lists(id)
            .unwrap_or_default()
            .iter()
            .flat_map(|l| self.store.items(l.id).unwrap_or_default())
            .map(|i| i.id)
            .collect()
    }

    /// Moves every item of board `id` to the Trash as one Undo step. The board and its lists stay.
    /// No confirmation (the toast's Undo is the way back); nothing happens for an empty board.
    pub fn main_clear_board(&mut self, id: BoardId) {
        self.main_fresh();
        let Some(name) = self
            .main
            .boards()
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.name.as_str().to_owned())
        else {
            return;
        };
        let items = self.board_item_ids(id);
        let message = ToastMessage::BoardCleared {
            name,
            count: items.len(),
        };
        self.trash_items_saying(&items, message);
    }

    /// Deletes board `id` (it need not be the open one) with `contents` choosing what becomes of
    /// its lists. One Undo step: the toast's Undo brings back the board and the lists.
    pub fn main_delete_board(&mut self, id: BoardId, contents: BoardContents) {
        self.main_fresh();
        let boards = self.main.boards();
        if boards.len() < 2 {
            return;
        }
        let Some(board) = boards.iter().find(|b| b.id == id) else {
            return;
        };
        let name = board.name.as_str().to_owned();
        if let BoardContents::MoveTo(target) = contents
            && (target == id || !boards.iter().any(|b| b.id == target))
        {
            return;
        }
        let mut changes = Vec::new();
        let mut done = Ok(());
        if let BoardContents::MoveTo(target) = contents {
            done = self.move_lists_to(id, target, &mut changes);
        }
        if done.is_ok() {
            let now = self.clock.now();
            done = self.store.trash(Trashable::Board(id), now);
            if done.is_ok() {
                changes.push(Change::Trash(vec![Trashable::Board(id)]));
            }
        }
        let step = (!changes.is_empty()).then(|| self.record_step(Action::Delete, changes));
        if let Ok(()) = done {
            self.show_undo_toast(
                neutral_toast(ToastMessage::BoardTrashed { name }),
                step.flatten(),
            );
        } else {
            self.show_toast(failed());
        }
        self.library_changed();
    }

    fn move_lists_to(
        &mut self,
        from: BoardId,
        to: BoardId,
        changes: &mut Vec<Change>,
    ) -> snipdeck_store::Result<()> {
        let mut order: Vec<ListId> = self.store.lists(from)?.iter().map(|l| l.id).collect();
        while let Some(id) = order.first().copied() {
            self.store.move_list(id, to, Placement::Last)?;
            changes.push(Change::MoveList {
                id,
                from: (from, Placement::First),
                to: (to, Placement::Last),
            });
            order.remove(0);
        }
        Ok(())
    }

    /// Deletes list `id` (it need not be the open one) with `contents` choosing what becomes of
    /// its items. A board is never left with no list: if it was the last one, a list named like
    /// a new library's first list takes its place (and holds the kept items).
    pub fn main_delete_list(&mut self, id: ListId, contents: ListContents) {
        self.main_fresh();
        let Ok(list) = self.store.list(id) else {
            return;
        };
        let name = list.name.as_str().to_owned();
        if let ListContents::MoveTo(target) = contents
            && (target == id || self.store.list(target).is_err())
        {
            return;
        }
        let now = self.clock.now();
        let starter = self.starter.list.clone();
        let mut changes = Vec::new();
        // All or nothing: a failure part-way leaves the library as it was, so no Undo step.
        let done = self.store.atomically(|b| {
            let mut made = Vec::new();
            delete_list_steps(b, &list, contents, &starter, now, &mut made)?;
            Ok(made)
        });
        let done = done.map(|made| changes = made);
        let step = (!changes.is_empty()).then(|| self.record_step(Action::Delete, changes));
        match done {
            Ok(()) => {
                self.show_undo_toast(
                    neutral_toast(ToastMessage::ListTrashed { name }),
                    step.flatten(),
                );
            }
            Err(_) => self.show_toast(failed()),
        }
        self.library_changed();
    }

    /// "Move to board…" on sidebar list `index` (the list menu, or the palette's command): the
    /// chooser the window opens next lists every other board.
    pub fn main_list_board_start(&mut self, index: usize) {
        self.main_fresh();
        self.list_board = self.main.lists().get(index).map(|l| l.id).and_then(|id| {
            let from = self.store.list(id).ok()?.board_id;
            let options: Vec<BoardId> = self
                .main
                .boards()
                .iter()
                .map(|b| b.id)
                .filter(|b| *b != from)
                .collect();
            Some((id, options))
        });
    }

    /// The "Move to board…" chooser's entries (empty while it is not open).
    pub(super) fn list_board_choices(&self) -> Vec<String> {
        let Some((_, options)) = &self.list_board else {
            return Vec::new();
        };
        options
            .iter()
            .filter_map(|id| self.main.boards().iter().find(|b| b.id == *id))
            .map(|b| b.name.as_str().to_owned())
            .collect()
    }

    /// The chooser picked board `index`: the list goes to its end and is shown there, the same
    /// move and Undo step as the list editor's Board combo.
    pub fn main_list_board_chosen(&mut self, index: usize) {
        self.main_fresh();
        let Some((id, options)) = self.list_board.take() else {
            return;
        };
        let Some(to) = options.get(index).copied() else {
            return;
        };
        match self.move_list_to_board(id, to, Vec::new()) {
            Ok(()) => {
                self.main.mark_stale();
                self.main_fresh();
                self.open_board(to);
                self.main.open(crate::main_window::Section::List(id));
                self.show_toast(super::super::success(ToastMessage::ListSaved));
                self.library_changed();
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    /// The chooser closed without a pick.
    pub fn main_list_board_cancel(&mut self) {
        self.list_board = None;
    }

    /// Opens the board editor for board `id` (the manager's Edit button): name, colour and icon.
    pub fn main_edit_board_by_id(&mut self, id: BoardId) {
        self.main_fresh();
        self.panel_edit_board(id);
    }
}

/// The steps of deleting `list`, through `store` (one transaction): the other lists' items it
/// hands over, the record of where they went (replaced, or cleared when none went anywhere), and
/// the trashing itself.
fn delete_list_steps(
    store: &mut Batch<'_>,
    list: &List,
    contents: ListContents,
    starter_list: &str,
    now: Timestamp,
    changes: &mut Vec<Change>,
) -> snipdeck_store::Result<()> {
    let siblings = store.lists(list.board_id)?;
    let other = siblings.iter().find(|l| l.id != list.id).map(|l| l.id);
    let mut target = match contents {
        ListContents::MoveTo(target) => Some(target),
        ListContents::Keep => other,
        ListContents::Delete => None,
    };
    if other.is_none() {
        // The board's only list: a new one takes its place, so the board always has one.
        let name = Name::new(starter_list).or_else(|_| Name::new("Default"))?;
        let fresh = List::new(list.board_id, name, now);
        store.insert_list(&fresh, Placement::Last)?;
        changes.push(Change::Restore(vec![Trashable::List(fresh.id)]));
        if contents == ListContents::Keep {
            target = Some(fresh.id);
        }
    }
    let mut kept = (list.id, Vec::new());
    if let Some(target) = target {
        let items: Vec<ItemId> = store.items(list.id)?.iter().map(|i| i.id).collect();
        for id in &items {
            move_recorded(store, *id, target, Placement::Last, changes)?;
        }
        kept = (target, items);
    }
    // Where they went, for a restore from the Trash to bring them back; always replaced, so a
    // record from an earlier delete never outlives this one.
    store.keep_list_items(list.id, kept.0, &kept.1)?;
    store.trash(Trashable::List(list.id), now)?;
    changes.push(Change::Trash(vec![Trashable::List(list.id)]));
    Ok(())
}
