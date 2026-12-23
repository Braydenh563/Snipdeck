//! The one-time hints' half of the [`Controller`] (learnability pass): which hint the Panel or the Main window shows
//! now, recorded in `Settings::hints_seen` the moment it shows. The rules are in [`crate::hints`].

use snipdeck_core::ItemKind;
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};

use super::{Controller, Library};
use crate::{
    hints::{Hint, HintWindow},
    host::ClipboardText,
    main_window::Section,
};

/// What the rows of a window say about which hints' surfaces are on screen: a group header, a sensitive item, a
/// template, and (two or more items in a plain list) the paste stack's marking.
pub(super) fn row_surfaces(
    rows: impl Iterator<Item = (bool, bool, ItemKind)>,
    can_mark: bool,
) -> Vec<Hint> {
    let (mut items, mut groups, mut sensitive, mut template) = (0, false, false, false);
    for (header, is_sensitive, kind) in rows {
        if header {
            groups = true;
            continue;
        }
        items += 1;
        sensitive |= is_sensitive;
        template |= kind == ItemKind::Template;
    }
    let mut out = Vec::new();
    if can_mark && items >= 2 {
        out.push(Hint::Marking);
    }
    if groups {
        out.push(Hint::Groups);
    }
    if sensitive {
        out.push(Hint::Sensitive);
    }
    if template {
        out.push(Hint::Placeholders);
    }
    out
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Whether a hint may show now: never before the welcome tour is finished or skipped, and never while it is open.
    fn hints_ready(&self) -> bool {
        if self.settings.onboarded {
            return true;
        }
        self.session.tour.is_none() && !self.tour_due()
    }

    /// The hint `window` shows now, if any.
    #[must_use]
    pub fn hint(&self, window: HintWindow) -> Option<Hint> {
        self.hints.showing(window)
    }

    /// `window` shows these `surfaces` now (the ones its rows and widgets say, see [`row_surfaces`]): brings the next
    /// unseen hint on screen, recording it as seen, or takes one away whose surface has left.
    pub(super) fn offer_hints(&mut self, window: HintWindow, surfaces: &[Hint]) {
        if self.hints_done_for(window) {
            return;
        }
        let surfaces = if self.hints_ready() { surfaces } else { &[] };
        if let Some(hint) = self
            .hints
            .offer(window, surfaces, &self.settings.hints_seen)
        {
            self.update_settings(|s| s.hints_seen.push(hint.id().to_owned()));
        }
    }

    /// The Main window shows these rows; called before each draw of it.
    pub(super) fn offer_main_hints(&mut self, rows: &[crate::main_window::Row]) {
        if !self.main_on_screen {
            return;
        }
        let section = self.main.section();
        let mut surfaces = row_surfaces(
            rows.iter()
                .map(|r| (r.header.is_some(), r.sensitive, r.kind)),
            section != Section::Trash && section != Section::Recent,
        );
        if self.main.board_menu_open() {
            surfaces.push(Hint::Boards);
        }
        self.offer_hints(HintWindow::Main, &surfaces);
    }

    /// The Panel shows its rows; `colours_open` is the Colours tab. Called before each draw of the Panel.
    pub fn offer_panel_hints(&mut self, colours_open: bool) {
        if self.hints_done_for(HintWindow::Panel) {
            return;
        }
        let rows = self.model.rows();
        let mut surfaces = row_surfaces(
            rows.iter()
                .map(|r| (r.header.is_some(), r.sensitive, r.kind)),
            self.stack.is_empty() && self.model.query().is_empty(),
        );
        if colours_open {
            surfaces.push(Hint::Palettes);
        }
        if self.menu == super::PanelMenu::Board {
            surfaces.push(Hint::Boards);
        }
        self.offer_hints(HintWindow::Panel, &surfaces);
    }

    /// The Panel is hidden: a hint it showed goes (it is already recorded as seen), so the Main window's can show.
    pub fn hide_panel_hint(&mut self) {
        if self.hints.showing(HintWindow::Panel).is_some() {
            let _ = self
                .hints
                .offer(HintWindow::Panel, &[], &self.settings.hints_seen);
        }
    }

    /// Whether the Main window can be seen, told before it is drawn. A hidden one is offered no hint (a hint nobody
    /// saw would be marked seen all the same) and the hint it showed goes, so the Panel's can show.
    pub fn set_main_on_screen(&mut self, on: bool) {
        self.main_on_screen = on;
        if !on {
            self.hints.leave(HintWindow::Main);
        }
    }

    /// Whether every hint is seen and none shows in `window`: nothing to compute.
    fn hints_done_for(&self, window: HintWindow) -> bool {
        self.hints.showing(window).is_none()
            && Hint::ALL
                .iter()
                .all(|h| self.settings.hints_seen.iter().any(|s| s == h.id()))
    }

    /// The user dismissed the hint on screen (its close button, or Esc on it).
    pub fn dismiss_hint(&mut self) {
        self.hints.dismiss();
    }

    /// Keeps the "library moved aside" notice of `message` until it is dismissed: a toast alone
    /// is gone before it is read. Other messages are ignored.
    pub fn keep_set_aside_notice(&mut self, message: &crate::toast::ToastMessage) {
        if let crate::toast::ToastMessage::LibrarySetAside { folder, has_backup } = message {
            let (folder, has_backup) = (folder.clone(), *has_backup);
            self.update_settings(|s| {
                s.set_aside_notice = folder;
                s.set_aside_has_backup = has_backup;
            });
        }
    }

    /// The notice to show, if any.
    pub(super) fn set_aside(&self) -> Option<(String, bool)> {
        let folder = &self.settings.set_aside_notice;
        (!folder.is_empty()).then(|| (folder.clone(), self.settings.set_aside_has_backup))
    }

    /// Closes the notice for good.
    pub fn dismiss_set_aside_notice(&mut self) {
        self.update_settings(|s| s.set_aside_notice.clear());
    }

    /// The notice's "Restore from a backup".
    pub fn main_restore_backup(&mut self) {
        self.pending.push(super::Effect::OpenBackups);
    }

    /// The notice's "Open folder": the data folder, which holds the folder it names.
    pub fn main_open_data_folder(&mut self) {
        self.pending.push(super::Effect::OpenDataFolder);
    }
}
