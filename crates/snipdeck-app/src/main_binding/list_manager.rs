//! The Manage lists window's host side: shows, updates and hides it to match
//! `screen.list_rows`, and wires its callbacks to the controller (the same shape as the Manage
//! boards window).

use std::rc::Rc;

use slint::{CloseRequestResponse, ComponentHandle, Global};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_ui as ui;

use super::{MainCore, apply_look, create_window};
use crate::{
    binding::{index, model, to_i32},
    controller::{Controller, HelpTopic, Library, ListContents, ListRow, MainScreen},
    host::ClipboardText,
    native_window::{fit_when_settled, place_over_owner},
};

/// Where the delete dialog may move the items of the list in row `of`, as `(target, name)`: every
/// other list, those of its own board first. A target is a row, or -2 for "a new list on this
/// board" (`keep`), which comes first when the list is its board's only one so that its items do
/// not leave the board unasked. Empty when the list is the only one there is.
fn move_choices(rows: &[ListRow], of: usize, keep: &str) -> Vec<(i32, String)> {
    let Some(board) = rows.get(of).map(|r| r.board) else {
        return Vec::new();
    };
    let others = || rows.iter().enumerate().filter(|(n, _)| *n != of);
    let own = others().filter(|(_, r)| r.board == board);
    let elsewhere = others().filter(|(_, r)| r.board != board);
    let alone = own.clone().next().is_none();
    let choices: Vec<(i32, String)> = own
        .chain(elsewhere)
        .map(|(n, r)| (to_i32(n), r.name.clone()))
        .collect();
    if alone && !choices.is_empty() {
        let mut with_keep = vec![(-2, keep.to_owned())];
        with_keep.extend(choices);
        return with_keep;
    }
    choices
}

/// The first and last row of the board each row is on (rows of a board are next to each other).
fn board_runs(rows: &[ListRow]) -> Vec<(i32, i32)> {
    rows.iter()
        .map(|r| {
            let same = |x: &&ListRow| x.board == r.board;
            let start = rows.iter().position(|x| same(&x)).unwrap_or(0);
            let end = rows.iter().rposition(|x| same(&x)).unwrap_or(0);
            (to_i32(start), to_i32(end))
        })
        .collect()
}

impl<S, C, K, T> MainCore<S, C, K, T>
where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// Shows, updates or hides the Manage lists window to match `screen.list_rows`.
    pub(super) fn sync_list_manager(self: &Rc<Self>, screen: &MainScreen) {
        let Some(rows) = &screen.list_rows else {
            // Closed: let go of the window (blind test 3, M13: a hidden one stays in the
            // accessibility tree, "active, focused", with stale counts); it is made again on the
            // next open.
            crate::closed_window::release(&self.list_manager);
            return;
        };
        let Some(window) = self.list_manager_window() else {
            return;
        };
        let opening = !window.window().is_visible();
        // The rows changed under an open delete dialog (a board switch, an Undo, a delete elsewhere):
        // the dialog named rows of the old list, so it closes rather than act on another list.
        let rows_changed = self
            .shown
            .borrow()
            .as_ref()
            .is_some_and(|p| p.list_rows != screen.list_rows);
        let changed = opening
            || self
                .shown
                .borrow()
                .as_ref()
                .is_none_or(|p| p.list_rows != screen.list_rows || p.dark != screen.dark);
        if !changed {
            return;
        }
        let icons = ui::ListIcons::get(&window).get_all();
        let palette_glyph = ui::Icons::get(&window).get_palette();
        let runs = board_runs(rows);
        let entries = rows.iter().zip(runs).map(|(r, run)| ui::ListEntry {
            name: r.name.as_str().into(),
            items: to_i32(r.items),
            icon: crate::binding::list_glyph(
                &icons,
                r.icon
                    .or_else(|| (!r.palette).then_some(snipdeck_core::ListIcon::Folder)),
                r.palette,
                &palette_glyph,
            ),
            palette: r.palette,
            swatches: model(
                r.swatches
                    .iter()
                    .map(|[r, g, b, a]| slint::Color::from_argb_u8(*a, *r, *g, *b)),
            ),
            color: crate::palette::list_icon_tint(r.accent, screen.dark),
            tinted: r.accent.is_some(),
            can_up: r.can_up,
            can_down: r.can_down,
            run_start: run.0,
            run_end: run.1,
        });
        window.set_lists(model(entries));
        if rows_changed {
            window.set_delete_index(-1);
        }
        window.set_dark(screen.dark);
        apply_look(&window, screen);
        if opening {
            window.set_delete_index(-1);
            window.set_cursor(0);
            place_over_owner(window.window());
            let _ = window.show();
            crate::ownership::opened(crate::ownership::Win::ListManager);
            fit_when_settled(&window);
            crate::native_window::activate_regular(&window);
        }
    }

    /// The row `i` of the rows the window was last given.
    fn shown_list_rows(&self) -> Vec<ListRow> {
        self.shown
            .borrow()
            .as_ref()
            .and_then(|s| s.list_rows.clone())
            .unwrap_or_default()
    }

    /// The Manage lists window, made on first use (`None` if the windowing system cannot).
    fn list_manager_window(self: &Rc<Self>) -> Option<ui::ListManager> {
        if let Some(w) = self.list_manager.borrow().as_ref() {
            return Some(w.clone_strong());
        }
        let w = create_window(ui::ListManager::new).ok()?;
        crate::dropdown_window::serve_regular(&w);
        // A callback names a list by its row; the rows the window was last given say which list.
        let id_of = |core: &Rc<Self>, i: i32| core.shown_list_rows().get(index(i)).map(|r| r.id);
        let core = Rc::clone(self);
        w.on_edit_requested(move |i| {
            if let Some(id) = id_of(&core, i) {
                core.act(|ctl| ctl.main_edit_list_by_id(id));
            }
        });
        let core = Rc::clone(self);
        w.on_move_requested(move |i, d| {
            if let Some(id) = id_of(&core, i) {
                core.act(|ctl| ctl.main_move_list_by_id(id, d as isize));
            }
        });
        let (core, weak) = (Rc::clone(self), w.as_weak());
        w.on_choices_requested(move |i| {
            let Some(w) = weak.upgrade() else {
                return;
            };
            let keep = w.get_keep_label();
            let choices = move_choices(&core.shown_list_rows(), index(i), &keep);
            {
                w.set_choices(model(choices.iter().map(|c| c.1.as_str().into())));
                w.set_choice_lists(model(choices.iter().map(|c| c.0)));
            }
        });
        let core = Rc::clone(self);
        w.on_delete_requested(move |i, target| {
            let Some(id) = id_of(&core, i) else {
                return;
            };
            let contents = match target {
                -1 => ListContents::Delete,
                -2 => ListContents::Keep,
                t => match id_of(&core, t) {
                    Some(to) => ListContents::MoveTo(to),
                    None => return,
                },
            };
            core.act(|ctl| ctl.main_delete_list(id, contents));
        });
        let help = Rc::clone(self);
        w.on_help_requested(move || help.act(|ctl| ctl.main_open_help(HelpTopic::Guide)));
        let core = Rc::clone(self);
        w.on_undo_requested(move || core.act(Controller::undo));
        let core = Rc::clone(self);
        w.on_redo_requested(move || core.act(Controller::redo));
        let core = Rc::clone(self);
        w.on_close_requested(move || core.act(Controller::main_manage_lists_close));
        let core = Rc::clone(self);
        w.window().on_close_requested(move || {
            core.act(Controller::main_manage_lists_close);
            CloseRequestResponse::HideWindow
        });
        let core = Rc::downgrade(self);
        crate::ownership::register_closer(crate::ownership::Win::ListManager, move || {
            if let Some(core) = core.upgrade() {
                core.controller.borrow_mut().main_manage_lists_close();
                crate::closed_window::release(&core.list_manager);
            }
        });
        *self.list_manager.borrow_mut() = Some(w.clone_strong());
        Some(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipdeck_core::{BoardId, ListId};

    fn row(board: BoardId, name: &str) -> ListRow {
        ListRow {
            id: ListId::generate(),
            board,
            name: name.into(),
            accent: None,
            icon: None,
            items: 0,
            palette: false,
            swatches: Vec::new(),
            can_up: false,
            can_down: false,
        }
    }

    fn names(choices: &[(i32, String)]) -> Vec<(i32, &str)> {
        choices.iter().map(|c| (c.0, c.1.as_str())).collect()
    }

    #[test]
    fn a_list_offers_its_boards_lists_first_and_never_itself() {
        let (a, b) = (BoardId::generate(), BoardId::generate());
        let rows = [row(a, "A1"), row(a, "A2"), row(b, "B1"), row(a, "A3")];
        assert_eq!(
            names(&move_choices(&rows, 1, "keep")),
            [(0, "A1"), (3, "A3"), (2, "B1")]
        );
    }

    #[test]
    fn the_only_list_of_a_board_offers_a_new_list_first() {
        let (a, b) = (BoardId::generate(), BoardId::generate());
        let rows = [row(a, "A1"), row(b, "B1"), row(b, "B2")];
        assert_eq!(
            names(&move_choices(&rows, 0, "keep")),
            [(-2, "keep"), (1, "B1"), (2, "B2")]
        );
    }

    #[test]
    fn a_list_with_no_other_list_offers_nothing() {
        let rows = [row(BoardId::generate(), "Only")];
        assert_eq!(move_choices(&rows, 0, "keep").len(), 0);
        assert_eq!(move_choices(&rows, 5, "keep").len(), 0);
    }

    #[test]
    fn board_runs_span_each_boards_rows() {
        let (a, b) = (BoardId::generate(), BoardId::generate());
        let rows = [row(a, "A1"), row(a, "A2"), row(b, "B1")];
        assert_eq!(board_runs(&rows), [(0, 1), (0, 1), (2, 2)]);
    }
}
