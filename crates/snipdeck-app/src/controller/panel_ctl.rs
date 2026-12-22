//! The Panel's settings, gestures (tabs, drops, moves, the board menu) and row activation.

use std::time::Duration;

use snipdeck_core::{BoardId, ItemId, Placement, UseMode};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};

use super::{
    BoardMenuEntry, Controller, Effect, Library, OwnFocus, PanelMenu, UseResult, failed, neutral,
    policy_of,
};
use crate::{
    host::ClipboardText,
    main_window::{reorder, reorder_many},
    panel::UseLabel,
    settings::{PanelClick, PanelEnter, PanelMiddleClick, Settings, Theme},
    settings_store::{Poll, SettingsSaver},
    toast::{Toast, ToastKind, ToastMessage},
};

#[cfg(test)]
thread_local! {
    /// Makes [`refresh_panel`](Controller::refresh_panel) fail, to test what each caller does then.
    pub(super) static FAIL_REFRESH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    // ---- Settings ----------------------------------------------------------------------------

    /// Resets Settings section `section` to a new install's values and shows "Settings reset" with
    /// Undo; nothing is shown when the section already held them.
    pub fn reset_settings_section(&mut self, section: i32) {
        let before = self.settings.clone();
        self.update_settings(|s| s.reset_section(section));
        if self.settings != before {
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::SettingsReset,
            });
            // After the toast: showing a toast drops an older reset's undo.
            self.settings_reset_undo = Some((section, before));
        }
    }

    /// Takes what the last Reset replaced (the section and its old values) and puts that section
    /// back in the stored settings; the caller applies what needs the host. `None` when there is
    /// nothing to undo.
    pub fn undo_settings_reset(&mut self) -> Option<(i32, Settings)> {
        // Only while its own toast is on screen: a stale reset must not undo over newer changes.
        let on_screen = self
            .toast
            .as_ref()
            .is_some_and(|t| t.toast.message == ToastMessage::SettingsReset);
        if !on_screen {
            return None;
        }
        let (section, before) = self.settings_reset_undo.take()?;
        let restore = before.clone();
        self.update_settings(|s| s.restore_section(section, restore));
        self.clear_toast();
        Some((section, before))
    }

    /// Changes the settings with `change` (then sanitised). A real change is applied now and
    /// scheduled to be written (see [`settings_wait`](Self::settings_wait)). Hotkey changes are
    /// not re-registered here: the host does that when a Settings window exists.
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut next = self.settings.clone();
        change(&mut next);
        next.sanitize();
        if next == self.settings {
            return;
        }
        let width_changed = next.panel_width != self.settings.panel_width;
        let chords_changed = next.hotkeys != self.settings.hotkeys;
        // Whichever path changes the row density (a reset and its undo included), Main shows it.
        if next.row_density != self.settings.row_density {
            self.main
                .set_view_mode(crate::main_window::ViewMode::from(next.row_density));
        }
        self.settings = next;
        if chords_changed && let Some(sink) = &self.tray_chords {
            sink(&self.settings.hotkeys);
        }
        self.model.set_policy(policy_of(&self.settings));
        self.model.set_paste_rules(self.settings.paste_rules());
        let now = self.clock.now();
        if let Some(saver) = &mut self.saver {
            saver.changed(&self.settings, now);
        }
        self.dock_resync();
        if width_changed {
            let resized = self.apply_panel_width();
            self.pending.extend(resized);
        }
        self.sync_recent_gate();
        self.sync_typing(true);
    }

    /// The Main window was moved, resized, maximised or restored: remembers where it is, to
    /// be written after the quiet time and restored the next time it opens.
    pub fn remember_main_window(&mut self, place: &crate::settings::WindowPlace) {
        self.update_settings(|s| s.main_window = Some(place.clone()));
    }

    /// The Main sidebar was dragged to `width` (logical pixels at 100 % text size; clamped).
    pub fn set_main_sidebar_width(&mut self, width: u32) {
        self.update_settings(|s| s.main_sidebar_width = width);
    }

    /// The Main Detail pane was dragged to `width` (logical pixels at 100 % text size; clamped).
    pub fn set_main_detail_width(&mut self, width: u32) {
        self.update_settings(|s| s.main_detail_width = width);
    }

    /// The Detail pane was switched on or off in the Main window's View menu.
    pub fn set_main_detail_open(&mut self, open: bool) {
        self.update_settings(|s| s.main_detail_open = open);
    }

    /// The Main sidebar was collapsed to its rail or opened again (Ctrl+B, the collapse button).
    pub fn set_main_sidebar_collapsed(&mut self, collapsed: bool) {
        self.update_settings(|s| s.main_sidebar_collapsed = collapsed);
    }

    /// The item editor's "More options" was opened or closed: remembered across editors and runs.
    pub fn set_editor_more_open(&mut self, open: bool) {
        self.update_settings(|s| s.editor_more_open = open);
    }

    /// The theme setting (`system`, `light`, `dark`).
    pub fn set_theme(&mut self, theme: Theme) {
        self.update_settings(|s| s.theme = theme);
    }

    /// The user picked a theme (the Main window's View menu, the command palette, Settings): the
    /// setting changes, is saved after the quiet time, and a toast says which theme is on.
    pub fn choose_theme(&mut self, theme: Theme) {
        self.set_theme(theme);
        self.show_toast(neutral(ToastMessage::ThemeSet(theme)));
    }

    /// How long until a changed setting is due to be written, if one waits. The host arms a
    /// timer for this and then calls [`save_settings_if_due`](Self::save_settings_if_due).
    #[must_use]
    pub fn settings_wait(&self) -> Option<Duration> {
        self.saver.as_ref()?.wait(self.clock.now())
    }

    /// Writes the changed settings if they are due. A failed write shows a toast (once until a
    /// write succeeds) and is retried by the saver.
    pub fn save_settings_if_due(&mut self) {
        let now = self.clock.now();
        let Some(saver) = &mut self.saver else {
            return;
        };
        match saver.poll(now) {
            Poll::Saved => self.session.save_failed = false,
            Poll::Failed(_) if !self.session.save_failed => {
                self.session.save_failed = true;
                self.show_toast(Toast {
                    kind: ToastKind::Danger,
                    message: ToastMessage::SettingsNotSaved,
                });
            }
            Poll::Idle | Poll::Waiting(_) | Poll::Failed(_) => {}
        }
    }

    /// Writes any changed settings now (at exit).
    ///
    /// # Errors
    ///
    /// The write error; the settings stay in memory only.
    pub fn flush_settings(&mut self) -> std::io::Result<()> {
        self.saver.as_mut().map_or(Ok(()), SettingsSaver::flush)
    }

    /// The pin button: keep the Panel on top or not. Remembered in the settings (U8).
    pub fn set_on_top(&mut self, on_top: bool) {
        self.on_top = on_top;
        self.update_settings(|s| s.panel_pinned = on_top);
    }

    /// The user switched the pin (the button, the palette): [`set_on_top`](Self::set_on_top)
    /// and a toast saying what the Panel does now. Nothing happens when it is already so.
    pub fn choose_on_top(&mut self, on_top: bool) {
        if self.on_top == on_top {
            return;
        }
        self.set_on_top(on_top);
        self.show_toast(neutral(ToastMessage::PanelOnTop(on_top)));
    }

    /// Sets the words a new library starts with and a new list's and a new board's editor name
    /// starts from ("New list" gives "New list 1"), translated by the window layer: the
    /// controller has no `@tr`.
    pub fn set_starter_words(&mut self, words: &crate::starter::StarterWords) {
        self.starter.clone_from(words);
    }

    /// Sets how a duplicate is titled: `format` holds `{title}` where the original's title goes
    /// ("{title} copy"), translated by the window layer.
    pub fn set_copy_title(&mut self, format: &str) {
        format.clone_into(&mut self.copy_title);
    }

    /// The focus moved among the regular Snipdeck windows (Main, Settings, an editor, Help) or
    /// left them all. While one other than Main has it a pinned Panel is not topmost, so that
    /// window can cover it. Main never covers a shown Panel: a pinned one stays topmost, and an
    /// unpinned one is raised above Main as Main takes the focus ([`Effect::RaisePanel`]).
    pub fn set_own_focus(&mut self, focus: OwnFocus) -> Vec<Effect> {
        let was = self.own_focus;
        self.own_focus = focus;
        if focus != OwnFocus::Elsewhere {
            // The Panel lost the focus to a Snipdeck window: no key release will reach it.
            self.panel_revealed = None;
            self.panel_viewer = None;
            self.panel_grid = false;
        }
        if focus == OwnFocus::Main && was != OwnFocus::Main && self.visible && !self.topmost() {
            vec![Effect::RaisePanel]
        } else {
            Vec::new()
        }
    }

    /// The Main window was raised without getting the focus (Windows refused it the foreground):
    /// a shown Panel that is not topmost goes back over it, as when Main takes the focus.
    pub fn main_raised(&self) -> Vec<Effect> {
        if self.visible && !self.topmost() {
            vec![Effect::RaisePanel]
        } else {
            Vec::new()
        }
    }

    // ---- Gestures ----------------------------------------------------------------------------

    /// The suggestions for the word at `caret` in the Panel's search `query`.
    #[must_use]
    pub fn panel_suggestions(
        &self,
        query: &str,
        caret: usize,
    ) -> Vec<crate::search_suggest::Suggestion> {
        crate::search_suggest::suggest(query, caret, &self.model.suggest_index())
    }

    /// The search text changed.
    pub fn set_query(&mut self, query: &str) {
        if self.model.set_query(&self.store, query).is_err() {
            self.show_toast(failed());
        }
    }

    /// The keyboard selection moved by `delta` rows.
    pub fn move_selection(&mut self, delta: isize) {
        self.model.move_selection(delta);
    }

    /// The pointer put the cursor on shown row `index`. A row that is not there is ignored.
    pub fn point_row(&mut self, index: usize) {
        if index < self.model.rows().len() {
            self.model.select_row(index);
        }
    }

    /// The user picked tab `index`: shows that list and ends the search.
    pub fn select_tab(&mut self, index: usize) {
        let Some(tab) = self.model.tabs().into_iter().nth(index) else {
            return;
        };
        if self.model.select_list(&self.store, tab.id).is_err() {
            self.show_toast(failed());
        }
        self.guard_modes();
        self.remember_panel_list();
    }

    /// The list the Panel shows is what it opens on the next time, also after a restart.
    pub(super) fn remember_panel_list(&mut self) {
        if let Some(list) = self.model.list().map(|l| l.id.to_string()) {
            self.update_settings(|s| s.panel_list = list);
        }
    }

    /// Row `row` of the Panel was dropped on tab `tab`: the item goes to the end of that list.
    /// When the row is one of several marked, every marked item goes, in their current order,
    /// as one history step.
    pub fn panel_drop_on_tab(&mut self, row: usize, tab: usize) {
        let Some(target) = self.model.tabs().into_iter().nth(tab) else {
            return;
        };
        let moved: Vec<ItemId> = self
            .drag_targets(row)
            .into_iter()
            .filter(|id| self.store.item(*id).is_ok_and(|i| i.list_id != target.id))
            .collect();
        if moved.is_empty() {
            return;
        }
        let mut changes = Vec::new();
        let mut done = Ok(());
        for id in &moved {
            done = super::history_ctl::move_recorded(
                &mut self.store,
                *id,
                target.id,
                Placement::Last,
                &mut changes,
            );
            if done.is_err() {
                break;
            }
        }
        let step = if changes.is_empty() {
            None
        } else {
            self.record_step(crate::history::Action::Move, changes)
        };
        match done {
            Ok(()) => {
                self.show_undo_toast(
                    neutral(ToastMessage::ItemsMoved {
                        count: moved.len(),
                        list: target.name,
                    }),
                    step,
                );
                self.library_changed();
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    /// What a drag that starts on row `row` carries: the marked rows when `row` is one of them,
    /// else just that row; a row collapsed to "Deleted · Undo" never goes along.
    fn drag_targets(&self, row: usize) -> Vec<ItemId> {
        let live: Vec<ItemId> = self
            .model
            .rows()
            .iter()
            .filter(|r| !r.deleted_pending)
            .map(|r| r.id)
            .collect();
        self.model
            .targets(row)
            .into_iter()
            .filter(|id| live.contains(id))
            .collect()
    }

    /// A drag of row `from` ended on the top half of row `onto`: an item dropped there on a group's
    /// header lands above the group instead of joining it; any other row takes it as a plain drop.
    pub fn panel_drop_row_above(&mut self, from: usize, onto: usize) {
        if !self.drop_above_group(super::group_ctl::Surface::Panel, from, onto) {
            self.panel_drop_row(from, onto);
        }
    }

    /// A drag of Panel row `from` ended on row `onto`: the item takes that row's place; when `from`
    /// is one of several marked rows, every marked item moves there together, in their current
    /// order, as one history step. Like the Main window, only a list in manual order, with no
    /// search running, can be arranged.
    pub fn panel_drop_row(&mut self, from: usize, onto: usize) {
        if self.group_drop(from, onto) {
            return;
        }
        let (Some(first), Some(target)) = (
            self.live_row(from).map(|r| r.id),
            self.live_row(onto).map(|r| r.id),
        ) else {
            return;
        };
        if !self.model.reorderable() {
            self.offer_manual_for_panel();
            return;
        }
        let Some(list) = self.model.list().map(|l| l.id) else {
            return;
        };
        let order = self.model.manual_order();
        let Some(placements) = reorder_many(&order, &self.drag_targets(from), target) else {
            return;
        };
        let mut changes = Vec::new();
        let mut done = Ok(());
        for (id, placement) in placements {
            done = super::history_ctl::move_recorded(
                &mut self.store,
                id,
                list,
                placement,
                &mut changes,
            );
            if done.is_err() {
                break;
            }
        }
        if !changes.is_empty() {
            self.record_step(crate::history::Action::Reorder, changes);
        }
        match done {
            Ok(()) => {
                if !self.library_changed() {
                    return;
                }
                self.model.select_item(first);
                let at = self.model.manual_order().iter().position(|i| *i == first);
                self.announce_placed(at.map_or(1, |a| a + 1), order.len());
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    /// A move was refused in the Panel: when the shown list sorts itself (and no search runs), a
    /// toast offers to switch it to manual order.
    pub(super) fn offer_manual_for_panel(&mut self) {
        if self.model.searching() {
            return;
        }
        if let Some(list) = self.model.list()
            && !list.sort.is_manual()
        {
            let id = list.id;
            self.offer_manual_order(id);
        }
    }

    /// Alt+Up / Alt+Down in the Panel: moves the selected row one place.
    pub fn panel_move_selected(&mut self, delta: isize) {
        if let Some(id) = self.model.selected() {
            self.panel_move_item(id, delta);
        } else if let Some(at) = self.model.selected_position() {
            // A group header: the whole group moves.
            self.group_move(at, delta);
        }
    }

    /// Whether item `id` can move by `delta` places in the shown list: it is in manual order,
    /// no search runs and the place exists.
    pub(crate) fn can_move_item(&self, id: ItemId, delta: isize) -> bool {
        if !self.model.reorderable() {
            return false;
        }
        let order = self.model.manual_order();
        order
            .iter()
            .position(|i| *i == id)
            .is_some_and(|at| reorder(&order, at, delta).is_some())
    }

    /// Moves item `moved` by `delta` places in the shown list, keeps it selected and says where
    /// it went (the keys and a drag alike).
    pub(crate) fn panel_move_item(&mut self, moved: ItemId, delta: isize) {
        if !self.model.reorderable() {
            self.offer_manual_for_panel();
            return;
        }
        let Some(list) = self.model.list().map(|l| l.id) else {
            return;
        };
        let order = self.model.manual_order();
        let Some(a) = order.iter().position(|i| *i == moved) else {
            return;
        };
        let Some((to, placement)) = reorder(&order, a, delta) else {
            return;
        };
        let mut changes = Vec::new();
        match super::history_ctl::move_recorded(
            &mut self.store,
            moved,
            list,
            placement,
            &mut changes,
        ) {
            Ok(()) => {
                self.record_step(crate::history::Action::Reorder, changes);
                if !self.library_changed() {
                    return;
                }
                self.model.select_item(moved);
                self.announce_placed(to + 1, order.len());
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    /// Enter or a click on row `index`: uses it with `mode`.
    pub fn activate_row(&mut self, index: usize, mode: UseMode) -> UseResult {
        self.select_live_row(index);
        let Some(id) = self.live_row(index).map(|r| r.id) else {
            return UseResult::Failed;
        };
        self.use_item(id, mode)
    }

    /// A pointer gesture or Enter on row `index`, as the click settings read it. The row becomes
    /// the model's selection first; a gesture the settings do not act on returns no effects.
    pub fn click_row(&mut self, index: usize, kind: ClickKind) -> Vec<Effect> {
        self.select_live_row(index);
        match click_action(
            &self.settings,
            kind,
            self.model.use_label() == UseLabel::Paste,
        ) {
            ClickAction::Nothing => Vec::new(),
            ClickAction::Use(mode) => {
                let used = self.activate_row(index, mode);
                self.after_use(&used)
            }
            ClickAction::Pin => {
                self.pin_row(index);
                Vec::new()
            }
            ClickAction::Edit => self.edit_row(index),
        }
    }

    /// A click, a double click or Enter on the Recent entry `id`: the same settings as an item
    /// row. A middle click pins or opens an item, which a clipboard entry cannot be: nothing.
    pub fn recent_click(&mut self, id: i64, kind: ClickKind) -> Vec<Effect> {
        match click_action(
            &self.settings,
            kind,
            self.model.use_label() == UseLabel::Paste,
        ) {
            ClickAction::Use(mode) => {
                let used = self.recent_use(id, mode);
                self.after_use(&used)
            }
            ClickAction::Nothing | ClickAction::Pin | ClickAction::Edit => Vec::new(),
        }
    }

    /// A digit 1 to 9 on an empty search.
    pub fn quick_use(&mut self, n: u8) -> UseResult {
        match self.model.quick_use(n) {
            Some(id) => self.use_item(id, UseMode::Paste),
            None => UseResult::Failed,
        }
    }

    /// A click on pinned chip `index`: uses it with `mode`.
    pub fn activate_pinned(&mut self, index: usize, mode: UseMode) -> UseResult {
        let Some(id) = self.model.pinned().get(index).map(|r| r.id) else {
            return UseResult::Failed;
        };
        self.use_item(id, mode)
    }

    /// Opens the board menu.
    pub fn open_board_menu(&mut self) {
        self.menu = PanelMenu::Board;
    }

    /// Closes the board menu without a choice.
    pub fn close_board_menu(&mut self) {
        if self.menu == PanelMenu::Board {
            self.menu = PanelMenu::None;
        }
    }

    /// The board menu's rows: the boards, a divider, then New and Manage boards.
    pub(super) fn panel_board_menu_entries(&self) -> Vec<BoardMenuEntry> {
        let current = self.model.board();
        let boards = self.model.boards();
        let mut entries: Vec<BoardMenuEntry> = boards
            .iter()
            .map(|b| BoardMenuEntry::Board {
                name: b.name.as_str().to_owned(),
                current: Some(b.id) == current,
                accent: b.accent,
                icon: b.icon,
            })
            .collect();
        entries.push(BoardMenuEntry::Separator);
        entries.push(BoardMenuEntry::New);
        entries.push(BoardMenuEntry::Manage);
        entries
    }

    /// The user chose row `index` of the board menu: a board to switch to, or an action. New and
    /// Rename open the board editor (its own window, shared with the Main window); Delete moves
    /// the board to the Trash at once, with an Undo toast.
    pub fn choose_board(&mut self, index: usize) -> Vec<Effect> {
        self.menu = PanelMenu::None;
        let Some(entry) = self.panel_board_menu_entries().into_iter().nth(index) else {
            return Vec::new();
        };
        match entry {
            BoardMenuEntry::Board { .. } => {
                if let Some(id) = self.model.boards().get(index).map(|b| b.id) {
                    self.switch_board(id);
                }
                Vec::new()
            }
            BoardMenuEntry::New => {
                self.panel_new_board();
                vec![Effect::OpenListEditor]
            }
            BoardMenuEntry::Manage => {
                self.main_manage_boards_open();
                vec![Effect::OpenListEditor]
            }
            BoardMenuEntry::AllBoards { .. }
            | BoardMenuEntry::Clear { .. }
            | BoardMenuEntry::Separator => Vec::new(),
        }
    }

    /// The `+` tab and the "New list" button of an empty board: adds a list to the shown board
    /// (or, in a library without boards, makes the starter board) and shows it.
    pub fn add_list(&mut self) {
        let now = self.clock.now();
        self.main.mark_stale();
        let added =
            crate::starter::add_list(&mut self.store, self.model.board(), &self.starter, now);
        let shown = added.and_then(|(board, list)| {
            self.model.select_board(&self.store, board)?;
            self.model.select_list(&self.store, list)
        });
        self.guard_modes();
        match shown {
            Ok(()) => self.show_toast(super::success(ToastMessage::ListAdded)),
            Err(_) => self.show_toast(failed()),
        }
    }

    /// Reads the library again into the Panel (and tells the Main window to).
    pub(super) fn refresh_panel(&mut self) -> snipdeck_store::Result<()> {
        self.clear_colour_caches();
        self.prune_answers();
        self.main.mark_stale();
        self.sync_typing(false);
        #[cfg(test)]
        if FAIL_REFRESH.get() {
            return Err(snipdeck_store::Error::NotFound {
                entity: "list",
                id: "a test".into(),
            });
        }
        let done = self.model.refresh(&self.store);
        self.guard_modes();
        self.prune_stack();
        done
    }

    /// [`refresh_panel`](Self::refresh_panel) for a change that has already worked (a lock, an
    /// import, a setting): a failure is logged and the user is told that the list on screen may
    /// be out of date, instead of the failure going unseen. Returns whether the refresh worked.
    /// `what` names the caller in the log.
    pub(super) fn refresh_or_notice(&mut self, what: &str) -> bool {
        match self.refresh_panel() {
            Ok(()) => true,
            Err(error) => {
                crate::trace!("refresh after {what} failed: {error}");
                self.show_toast(Toast {
                    kind: ToastKind::Danger,
                    message: ToastMessage::NotRefreshed,
                });
                false
            }
        }
    }

    /// Like [`refresh_or_notice`](Self::refresh_or_notice) but only logs: the caller has a
    /// success of its own to show, and the next refresh puts the rows right.
    pub(super) fn refresh_logged(&mut self, what: &str) {
        if let Err(error) = self.refresh_panel() {
            crate::trace!("refresh after {what} failed: {error}");
        }
    }

    pub(super) fn switch_board(&mut self, board: BoardId) {
        if self.model.select_board(&self.store, board).is_err() {
            self.show_toast(failed());
        }
        self.guard_modes();
        self.remember_panel_list();
    }
}

/// The gesture on a Panel row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickKind {
    /// A left click.
    Click,
    /// The second press of a double click (the first was a [`ClickKind::Click`]).
    DoubleClick,
    /// A middle click.
    Middle,
    /// Enter on the selected row.
    Enter,
}

/// What a gesture does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    /// Nothing beyond the selection the view already made.
    Nothing,
    /// Uses the item.
    Use(UseMode),
    /// Pins or unpins it.
    Pin,
    /// Opens its editor.
    Edit,
}

/// What `kind` does under `settings`; `can_paste` is whether a click would paste (a Target is known).
#[must_use]
pub fn click_action(settings: &Settings, kind: ClickKind, can_paste: bool) -> ClickAction {
    match (
        kind,
        settings.panel_click,
        settings.panel_middle_click,
        settings.panel_enter,
    ) {
        (ClickKind::Click, PanelClick::Single, ..)
        | (ClickKind::DoubleClick, PanelClick::Double, ..)
        | (ClickKind::Enter, _, _, PanelEnter::Paste) => ClickAction::Use(UseMode::Paste),
        (ClickKind::Click, PanelClick::Paste, ..) if can_paste => ClickAction::Use(UseMode::Paste),
        (ClickKind::Middle, _, PanelMiddleClick::Pin, _) => ClickAction::Pin,
        (ClickKind::Middle, _, PanelMiddleClick::Open, _) => ClickAction::Edit,
        (ClickKind::Enter, _, _, PanelEnter::Copy) => ClickAction::Use(UseMode::Copy),
        _ => ClickAction::Nothing,
    }
}
