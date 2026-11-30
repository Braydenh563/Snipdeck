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

/// Where the delete dialog may move the items of the list in row `of`: every other list, those
/// of its own board first (as `(row, name)`).
fn move_choices(rows: &[ListRow], of: usize) -> Vec<(usize, String)> {
    let Some(board) = rows.get(of).map(|r| r.board) else {
        return Vec::new();
    };
    let others = || rows.iter().enumerate().filter(|(n, _)| *n != of);
    others()
        .filter(|(_, r)| r.board == board)
        .chain(others().filter(|(_, r)| r.board != board))
        .map(|(n, r)| (n, r.name.clone()))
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
            if let Some(w) = self.list_manager.borrow().as_ref() {
                let _ = w.hide();
            }
            return;
        };
        let Some(window) = self.list_manager_window() else {
            return;
        };
        let opening = !window.window().is_visible();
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
        let entries = rows.iter().map(|r| ui::ListEntry {
            name: r.name.as_str().into(),
            items: to_i32(r.items),
            icon: crate::binding::list_icon_image(
                &icons,
                r.icon.or(Some(snipdeck_core::ListIcon::Folder)),
            ),
            color: crate::palette::list_icon_tint(r.accent, screen.dark),
            tinted: r.accent.is_some(),
            can_up: r.can_up,
            can_down: r.can_down,
        });
        window.set_lists(model(entries));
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
            let choices = move_choices(&core.shown_list_rows(), index(i));
            if let Some(w) = weak.upgrade() {
                w.set_choices(model(choices.iter().map(|c| c.1.as_str().into())));
                w.set_choice_lists(model(choices.iter().map(|c| to_i32(c.0))));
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
        w.on_close_requested(move || core.act(Controller::main_manage_lists_close));
        let core = Rc::clone(self);
        w.window().on_close_requested(move || {
            core.act(Controller::main_manage_lists_close);
            CloseRequestResponse::HideWindow
        });
        let (core, weak) = (Rc::clone(self), w.as_weak());
        crate::ownership::register_closer(crate::ownership::Win::ListManager, move || {
            core.controller.borrow_mut().main_manage_lists_close();
            if let Some(w) = weak.upgrade() {
                let _ = w.hide();
            }
        });
        *self.list_manager.borrow_mut() = Some(w.clone_strong());
        Some(w)
    }
}
