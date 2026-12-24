//! The Manage lists window's operations: the lists of the open board (every board's with "All
//! boards"), edited, reordered and deleted without being on them.
//!
//! A delete is [`main_delete_list`](Controller::main_delete_list) (the board manager's list
//! delete): its items are kept, moved or deleted, one Undo step.

use snipdeck_core::{BoardId, ListAccent, ListIcon, ListId};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};

use super::super::{Controller, Library};
use crate::host::ClipboardText;

/// A list in the Manage lists window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    /// The list.
    pub id: ListId,
    /// The board it lives on.
    pub board: BoardId,
    /// Its name, with its board in front while "All boards" is open.
    pub name: String,
    /// Its colour, if it has one.
    pub accent: Option<ListAccent>,
    /// Its icon, if it has one.
    pub icon: Option<ListIcon>,
    /// How many items it holds.
    pub items: usize,
    /// The list is a palette: it wears the palette icon (unless it has its own) and its colours.
    pub palette: bool,
    /// A palette's first colours (red, green, blue, alpha); none for any other list.
    pub swatches: Vec<[u8; 4]>,
    /// The list above it is on the same board (Move up does something).
    pub can_up: bool,
    /// The list below it is on the same board (Move down does something).
    pub can_down: bool,
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Opens the Manage lists window (Main shows it on its next redraw).
    pub fn main_manage_lists_open(&mut self) {
        self.main_fresh();
        self.main.set_board_menu(false);
        self.lists_manager = true;
    }

    /// The Manage lists window closed.
    pub fn main_manage_lists_close(&mut self) {
        self.lists_manager = false;
    }

    /// The sidebar's lists with their boards, while the Manage lists window is wanted.
    pub(super) fn list_rows(&self) -> Option<Vec<ListRow>> {
        if !self.lists_manager {
            return None;
        }
        let lists = self.main.lists();
        let rows = self
            .main
            .side_lists()
            .into_iter()
            .enumerate()
            .filter_map(|(i, side)| {
                let board = lists.get(i)?.board_id;
                let same = |j: Option<usize>| {
                    j.and_then(|j| lists.get(j))
                        .is_some_and(|l| l.board_id == board)
                };
                Some(ListRow {
                    id: side.id,
                    board,
                    name: side.name,
                    accent: side.accent,
                    icon: side.icon,
                    items: side.count,
                    palette: side.palette,
                    swatches: side.swatches,
                    can_up: same(i.checked_sub(1)),
                    can_down: same(Some(i + 1)),
                })
            })
            .collect();
        Some(rows)
    }

    /// Moves list `id` one place up (-1) or down (+1) among its board's lists: the same Undo step
    /// as Alt+Up / Alt+Down on the sidebar.
    pub fn main_move_list_by_id(&mut self, id: ListId, delta: isize) {
        self.main_fresh();
        if let Some(index) = self.main.lists().iter().position(|l| l.id == id) {
            self.main_reorder_list(index, delta);
        }
    }

    /// Opens the list editor for list `id` (the manager's Edit button).
    pub fn main_edit_list_by_id(&mut self, id: ListId) {
        self.main_fresh();
        self.panel_edit_list(id);
    }
}
