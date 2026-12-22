//! The Panel's own menu, its row actions and its window frame: what the kebab offers, what
//! edit / rename / delete do to a row, and how a resize or a move is clamped and remembered per
//! monitor (DESIGN.md §5 Panel). Part of the [`Controller`]; the window is the host's.

use snipdeck_core::{ItemId, ListId, UseMode, template::transform::Transform};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_store::ItemRepo;

use super::{Controller, Effect, Library, PanelMenu, UseResult, failed, success};
use crate::{
    frame::{self, Edge, Monitor, Rect},
    host::ClipboardText,
    settings::PanelGeometry,
    toast::ToastMessage,
};

/// A page the Help entries open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpTopic {
    /// The troubleshooting window ("Troubleshoot…").
    Troubleshoot,
    /// The user guide.
    Guide,
    /// The About box.
    About,
    /// The Help window on its Shortcuts tab (Ctrl+/, "Keyboard shortcuts").
    Shortcuts,
    /// The Help window on its Tips tab (the tray's "Tips", the tour's last page).
    Tips,
}

/// A group of rows in the kebab menu that folds away under its head (the Panel's `Menu` has no
/// sub-menus, so the group opens in place).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppGroup {
    /// Dock, Keep on top, Reset size and position.
    Window,
    /// Shortcuts, Troubleshoot, the guide and About.
    Help,
}

/// One row of the Panel's kebab menu, in the order it is drawn. The menu is flat: a row's
/// index in [`APP_MENU`] is the index the window reports, whether the row is folded away or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMenuEntry {
    /// The head of a group: choosing it opens or folds the group's rows, and the menu stays open.
    Group(AppGroup),
    /// Take back the latest step of the history (Ctrl+Z); disabled while there is none.
    Undo,
    /// Redo the step taken back (Ctrl+Y); disabled while there is none.
    Redo,
    /// Start the paste stack of the marked items, or end it while it runs (checked while it
    /// runs; disabled while nothing is marked).
    PasteStack,
    /// Open the Main window.
    Open,
    /// Open the Main window on its command palette ("Commands…", Ctrl+K).
    Commands,
    /// Make a new snippet.
    NewSnippet,
    /// Take a screenshot: the Panel steps aside while the snipping overlay is up.
    Screenshot,
    /// Open Settings.
    Settings,
    /// Dock the Panel to the edge nearest to it, or undock it when it is docked (the row's
    /// words follow [`View::dock_edge`](super::View::dock_edge)).
    Dock,
    /// Switch the global hotkeys off and on (checked while they are off).
    PauseHotkeys,
    /// Lock the sensitive items now (shown only while a master password is set and they are
    /// unlocked; the same path as the Lock command).
    LockNow,
    /// Keep the Panel on top of other windows (checked while it is). The header button does the same;
    /// at large text sizes the button leaves the header and this row is the only way (audit 2, item 1).
    KeepOnTop,
    /// Open the header's Select / Delete strip in Select mode ("Clear list…" lives there).
    SelectOrDelete,
    /// Move a floating Panel with the arrow keys (Enter keeps the place, Esc gives the old one back).
    MoveFrame,
    /// Size a floating Panel with the arrow keys (Enter keeps the size, Esc gives the old one back).
    SizeFrame,
    /// Forget the remembered size and position on this monitor and put the Panel back at the default.
    ResetGeometry,
    /// A line between groups.
    Separator,
    /// Help: the troubleshooting window.
    Troubleshoot,
    /// Help: the user guide.
    UserGuide,
    /// The quick shortcut sheet over the Panel (Ctrl+/), just after Commands.
    Shortcuts,
    /// Help: the Tips tab.
    Tips,
    /// Help: About Snipdeck.
    About,
    /// Exit the app.
    Quit,
}

/// One row of the context menu of an item's card or pinned chip, in the order it is drawn
/// (the Main window's item menu, less its list chooser).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemMenuEntry {
    /// Use the item (paste, or copy where it cannot paste).
    Use,
    /// Copy the item.
    Copy,
    /// Open the "Paste as..." choices (plain text, UPPERCASE, ...) for the item.
    PasteAs,
    /// Show the item's colour in the Colours tab (a colour item only).
    OpenInColours,
    /// Open the palette menu (Copy all as …, Export …); only on a colour of a palette list.
    Palette,
    /// Edit the item in the item editor.
    Edit,
    /// Name the card: the item editor opens on its Title field.
    Rename,
    /// Pin the item, or unpin it when `pinned`.
    Pin {
        /// The item is pinned now (the row reads "Unpin").
        pinned: bool,
    },
    /// Add the item to the paste stack, or take it out when `marked`.
    Stack {
        /// The item is marked now (the row reads "Remove from paste stack").
        marked: bool,
    },
    /// Put a copy of the item right after it.
    Duplicate,
    /// Open the lists to move the item (or the marked items) to.
    MoveTo,
    /// Open the colour labels to give the item (or the marked items).
    Colour,
    /// Open the tags to put on the item (or the marked items) or take off.
    Tags,
    /// Turn the Sensitive flag of the item on or off.
    Sensitive {
        /// The item is sensitive now (the row is checked).
        on: bool,
        /// Only text, code, link and template items can be sensitive.
        enabled: bool,
    },
    /// Move the item to the Trash, with an Undo toast.
    Trash,
    /// Group the marked items (or this one) under a new header.
    Group,
    /// On a group header: rename it in place.
    RenameGroup,
    /// On a group header: fold the group, or open it when `folded` (the keys are Left, Right, Enter, Space).
    ToggleGroup {
        /// The group is folded now (the row reads "Unfold group").
        folded: bool,
    },
    /// On a group header: move the group one place up (Alt+Up).
    GroupUp {
        /// The list is in manual order, no search runs and the group is not first.
        enabled: bool,
    },
    /// On a group header: move the group one place down (Alt+Down).
    GroupDown {
        /// The list is in manual order, no search runs and the group is not last.
        enabled: bool,
    },
    /// On a group header: remove the header, keep the items.
    Ungroup,
    /// On a group header: move the header and its items to the Trash.
    DeleteGroup,
    /// A line between groups.
    Separator,
}

/// One row of the context menu of a list tab, in the order it is drawn. The Panel draws the
/// words itself (they are `@tr` there), so the order here is the order in `panel.slint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMenuEntry {
    /// Rename, recolour or re-sort the list in the list editor.
    Edit,
    /// Delete the list: the Panel asks in its own confirmation; no editor opens.
    Delete,
    /// A line between groups.
    Separator,
    /// "Sort by": the list orders itself so. The Panel's `Menu` has no sub-menus, so the three
    /// orders are three rows under a line; the open list's own is checked.
    SortBy(snipdeck_core::Sort),
    /// "Copy as CSS variables": the list's colours as a `:root` block (disabled while it holds none).
    CopyCss,
    /// "Palette actions…": opens the palette menu (copy, export, shades, contrast) for the keyboard;
    /// on only for the palette that is shown.
    PaletteActions,
}

/// The list tab menu's rows.
pub const LIST_MENU: [ListMenuEntry; 10] = [
    ListMenuEntry::Edit,
    ListMenuEntry::Delete,
    ListMenuEntry::Separator,
    ListMenuEntry::SortBy(snipdeck_core::Sort::MANUAL),
    ListMenuEntry::SortBy(snipdeck_core::Sort::MOST_USED),
    ListMenuEntry::SortBy(snipdeck_core::Sort::RECENTLY_USED),
    ListMenuEntry::Separator,
    ListMenuEntry::CopyCss,
    ListMenuEntry::Separator,
    ListMenuEntry::PaletteActions,
];

/// What the arrow keys do to a floating Panel while the Window menu's Move or Size is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameMode {
    /// The arrows move the Panel.
    Move,
    /// The arrows resize it: left and right the width, up and down the height.
    Size,
}

/// The keyboard move or size under way: what it does, the frame it began with (Esc gives it back)
/// and the frame it stands at (the window reports back late, so it is kept here).
#[derive(Debug, Clone, Copy)]
pub(super) struct FrameKeys {
    pub(super) mode: FrameMode,
    pub(super) start: Rect,
    pub(super) now: Rect,
}

/// One arrow-key step of the keyboard move or size, in logical pixels; with Shift it is four times that.
const FRAME_STEP: u32 = 16;

/// The kebab menu's rows. Help is a group of three rows under a line, because the Panel's
/// `Menu` has no sub-menus.
pub const APP_MENU: [AppMenuEntry; 28] = [
    AppMenuEntry::Undo,
    AppMenuEntry::Redo,
    AppMenuEntry::Separator,
    AppMenuEntry::PasteStack,
    AppMenuEntry::Commands,
    AppMenuEntry::Shortcuts,
    AppMenuEntry::Settings,
    AppMenuEntry::Separator,
    AppMenuEntry::Open,
    AppMenuEntry::NewSnippet,
    AppMenuEntry::Screenshot,
    AppMenuEntry::PauseHotkeys,
    AppMenuEntry::LockNow,
    AppMenuEntry::SelectOrDelete,
    AppMenuEntry::Separator,
    AppMenuEntry::Group(AppGroup::Window),
    AppMenuEntry::Dock,
    AppMenuEntry::KeepOnTop,
    AppMenuEntry::MoveFrame,
    AppMenuEntry::SizeFrame,
    AppMenuEntry::ResetGeometry,
    AppMenuEntry::Group(AppGroup::Help),
    AppMenuEntry::Tips,
    AppMenuEntry::Troubleshoot,
    AppMenuEntry::UserGuide,
    AppMenuEntry::About,
    AppMenuEntry::Separator,
    AppMenuEntry::Quit,
];

/// Two presses on the same grip within this many milliseconds are a double-click.
const GRIP_DOUBLE_PRESS_MS: i64 = 500;

impl AppMenuEntry {
    /// The group this row sits in: it shows only while the group is open.
    #[must_use]
    pub const fn group(self) -> Option<AppGroup> {
        match self {
            Self::Dock
            | Self::KeepOnTop
            | Self::MoveFrame
            | Self::SizeFrame
            | Self::ResetGeometry => Some(AppGroup::Window),
            Self::Tips | Self::Troubleshoot | Self::UserGuide | Self::About => Some(AppGroup::Help),
            _ => None,
        }
    }
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    // ---- The kebab menu ------------------------------------------------------------------------

    /// The kebab button (or the Menu key on it): opens the Panel menu.
    pub fn open_app_menu(&mut self) {
        self.menu = PanelMenu::App;
        self.app_group = None;
    }

    /// Esc, or a click outside the menu: closes it without a choice.
    pub fn close_app_menu(&mut self) {
        if self.menu == PanelMenu::App {
            self.menu = PanelMenu::None;
        }
    }

    /// The footer's "Open Snipdeck" button: the Main window.
    pub fn open_main_window(&mut self) -> Vec<Effect> {
        self.menu = PanelMenu::None;
        vec![Effect::OpenMainWindow]
    }

    /// The user chose row `index` of [`APP_MENU`]. The menu closes (a line stays open).
    pub fn choose_app_menu(&mut self, index: usize) -> Vec<Effect> {
        let Some(entry) = APP_MENU.get(index).copied() else {
            self.menu = PanelMenu::None;
            return Vec::new();
        };
        if entry == AppMenuEntry::Separator {
            return Vec::new();
        }
        if let AppMenuEntry::Group(group) = entry {
            // The head opens its rows in place (and folds the other group); the menu stays open.
            self.app_group = (self.app_group != Some(group)).then_some(group);
            return Vec::new();
        }
        self.menu = PanelMenu::None;
        match entry {
            AppMenuEntry::Undo => {
                self.undo_named();
                Vec::new()
            }
            AppMenuEntry::Redo => {
                self.redo();
                Vec::new()
            }
            AppMenuEntry::PasteStack => {
                self.clear_stack();
                Vec::new()
            }
            AppMenuEntry::Open => vec![Effect::OpenMainWindow],
            AppMenuEntry::Commands => self.ask_commands(),
            AppMenuEntry::NewSnippet => vec![Effect::NewItem],
            AppMenuEntry::Screenshot => self.take_screenshot(),
            AppMenuEntry::Settings => vec![Effect::OpenSettings],
            AppMenuEntry::Dock => {
                self.dock_toggle();
                self.take_pending()
            }
            AppMenuEntry::PauseHotkeys => {
                self.set_hotkeys_paused(!self.session.hotkeys_paused);
                vec![Effect::SetHotkeysPaused(self.session.hotkeys_paused)]
            }
            AppMenuEntry::LockNow => {
                self.lock_now();
                Vec::new()
            }
            AppMenuEntry::KeepOnTop => {
                self.choose_on_top(!self.on_top);
                Vec::new()
            }
            AppMenuEntry::SelectOrDelete => {
                self.panel_select_mode(true);
                Vec::new()
            }
            AppMenuEntry::MoveFrame => self.begin_frame_mode(FrameMode::Move),
            AppMenuEntry::SizeFrame => self.begin_frame_mode(FrameMode::Size),
            AppMenuEntry::ResetGeometry => self.reset_panel_geometry(),
            AppMenuEntry::Troubleshoot => vec![Effect::OpenHelp(HelpTopic::Troubleshoot)],
            AppMenuEntry::UserGuide => vec![Effect::OpenHelp(HelpTopic::Guide)],
            AppMenuEntry::Shortcuts => vec![Effect::ShowShortcutSheet],
            AppMenuEntry::Tips => vec![Effect::OpenHelp(HelpTopic::Tips)],
            AppMenuEntry::About => vec![Effect::OpenHelp(HelpTopic::About)],
            AppMenuEntry::Quit => vec![Effect::Quit],
            AppMenuEntry::Separator | AppMenuEntry::Group(_) => Vec::new(),
        }
    }

    /// F1 in the Panel: asks the host for `topic` (the same effect as the kebab's Help rows).
    pub fn open_help(&mut self, topic: HelpTopic) -> Vec<Effect> {
        vec![Effect::OpenHelp(topic)]
    }

    // ---- The item menu -------------------------------------------------------------------------

    /// The row of item `id` in the list or the pinned strip.
    fn menu_row(&self, id: ItemId) -> Option<crate::panel::Row> {
        let rows = self.model.rows();
        rows.iter()
            .find(|r| r.id == id)
            .cloned()
            .or_else(|| self.model.pinned().into_iter().find(|r| r.id == id))
    }

    /// The rows of the item menu for `id`.
    pub(super) fn item_menu_entries(&self, id: ItemId) -> Vec<ItemMenuEntry> {
        let row = self.menu_row(id);
        if row.as_ref().is_some_and(|r| r.header.is_some()) {
            let at = self.model.rows().iter().position(|r| r.id == id);
            return vec![
                ItemMenuEntry::RenameGroup,
                ItemMenuEntry::ToggleGroup {
                    folded: at
                        .and_then(|at| self.model.group_at(at))
                        .is_some_and(|run| run.group.collapsed),
                },
                ItemMenuEntry::GroupUp {
                    enabled: at.is_some_and(|at| self.can_move_group(at, -1)),
                },
                ItemMenuEntry::GroupDown {
                    enabled: at.is_some_and(|at| self.can_move_group(at, 1)),
                },
                ItemMenuEntry::Ungroup,
                ItemMenuEntry::Separator,
                ItemMenuEntry::DeleteGroup,
            ];
        }
        // What several marked rows get at once shows the state they all have, as in the Main window.
        let several = self.menu_targets.len() > 1;
        let pinned = if several {
            self.menu_targets
                .iter()
                .all(|id| self.menu_row(*id).is_some_and(|r| r.pinned))
        } else {
            row.as_ref().is_some_and(|r| r.pinned)
        };
        let marked = if several {
            self.menu_targets.iter().all(|id| self.stack.contains(id))
        } else {
            self.stack.contains(&id)
        };
        let mut entries = vec![ItemMenuEntry::Use, ItemMenuEntry::Copy];
        // Only text can be transformed.
        if row
            .as_ref()
            .is_some_and(|r| crate::item_editor::is_text_kind(r.kind))
        {
            entries.push(ItemMenuEntry::PasteAs);
        }
        if self.settings.show_colours_tab && self.colour_of_item(id).is_some() {
            entries.push(ItemMenuEntry::OpenInColours);
        }
        if row.as_ref().is_some_and(|r| r.subtitle.is_some()) {
            entries.push(ItemMenuEntry::Palette);
        }
        entries.extend([
            ItemMenuEntry::Separator,
            ItemMenuEntry::Edit,
            ItemMenuEntry::Rename,
            ItemMenuEntry::Duplicate,
            ItemMenuEntry::MoveTo,
            ItemMenuEntry::Colour,
            ItemMenuEntry::Sensitive {
                on: row.as_ref().is_some_and(|r| r.sensitive),
                // It goes through the editor, which holds one item.
                enabled: !several
                    && row
                        .as_ref()
                        .is_some_and(|r| crate::item_editor::is_text_kind(r.kind)),
            },
            ItemMenuEntry::Pin { pinned },
            ItemMenuEntry::Stack { marked },
            ItemMenuEntry::Tags,
            ItemMenuEntry::Group,
            ItemMenuEntry::Separator,
            ItemMenuEntry::Trash,
        ]);
        entries
    }

    /// Right-click, the Menu key or Shift+F10 on card `index` (or on pinned chip `index` when
    /// `in_strip`): opens the item menu.
    pub fn open_item_menu(&mut self, index: usize, in_strip: bool) {
        let rows = if in_strip {
            self.model.pinned()
        } else {
            self.model.rows().to_vec()
        };
        if let Some(row) = rows.get(index).filter(|r| !r.deleted_pending) {
            self.menu_targets = if in_strip {
                vec![row.id]
            } else {
                self.model.targets(index)
            };
            self.menu_parent = None;
            self.menu = PanelMenu::Item(row.id);
        }
    }

    /// Esc, or a click outside the menu: closes it without a choice.
    pub fn close_item_menu(&mut self) {
        if matches!(
            self.menu,
            PanelMenu::Item(_)
                | PanelMenu::Move
                | PanelMenu::Colour
                | PanelMenu::Tags(_)
                | PanelMenu::PasteAs(_)
                | PanelMenu::Palette
                | PanelMenu::PaletteShades
                | PanelMenu::Symbol
        ) {
            self.menu = PanelMenu::None;
            self.symbol_menu = None;
        }
    }

    /// Left or Esc in a second level of the item menu: back to the item menu it came from; a menu that
    /// was opened directly (no parent) closes.
    pub fn back_item_menu(&mut self) {
        if self.menu == PanelMenu::PaletteShades {
            self.menu = PanelMenu::Palette;
            return;
        }
        match self.menu_parent.take() {
            Some((level, id)) if level == self.menu => self.menu = PanelMenu::Item(id),
            _ => self.close_item_menu(),
        }
    }

    /// The user chose row `index` of the item menu. The menu closes (a line stays open).
    #[allow(clippy::too_many_lines, reason = "one arm per row of the item menu")]
    pub fn choose_item_menu(&mut self, index: usize) -> Vec<Effect> {
        self.choose_item_menu_as(index, false)
    }

    /// [`choose_item_menu`](Self::choose_item_menu) with Shift: a colour's "Paste as" copies the
    /// format to the clipboard instead of pasting it.
    #[allow(clippy::too_many_lines, reason = "one arm per second-level menu")]
    pub fn choose_item_menu_as(&mut self, index: usize, copy: bool) -> Vec<Effect> {
        if let PanelMenu::PasteAs(id) = self.menu {
            return self.choose_paste_as(id, index, copy);
        }
        if let PanelMenu::Tags(id) = self.menu {
            return self.choose_tag(id, index);
        }
        if self.menu == PanelMenu::Palette {
            return self.choose_palette(index);
        }
        if self.menu == PanelMenu::PaletteShades {
            return self.choose_palette_shades(index);
        }
        if matches!(self.menu, PanelMenu::Move | PanelMenu::Colour) {
            self.choose_second_level(index);
            return Vec::new();
        }
        let PanelMenu::Item(id) = self.menu else {
            return Vec::new();
        };
        let Some(entry) = self.item_menu_entries(id).get(index).copied() else {
            self.menu = PanelMenu::None;
            return Vec::new();
        };
        if entry == ItemMenuEntry::Separator
            || matches!(entry, ItemMenuEntry::Sensitive { enabled: false, .. })
        {
            return Vec::new();
        }
        // Move to, Colour, Tags and Paste as open the second level in the menu's place.
        if matches!(
            entry,
            ItemMenuEntry::MoveTo
                | ItemMenuEntry::Colour
                | ItemMenuEntry::Tags
                | ItemMenuEntry::PasteAs
                | ItemMenuEntry::Palette
        ) {
            self.menu = match entry {
                ItemMenuEntry::Palette => PanelMenu::Palette,
                ItemMenuEntry::MoveTo => PanelMenu::Move,
                ItemMenuEntry::PasteAs => PanelMenu::PasteAs(id),
                ItemMenuEntry::Tags => PanelMenu::Tags(id),
                _ => PanelMenu::Colour,
            };
            self.menu_parent = Some((self.menu, id));
            return Vec::new();
        }
        self.menu = PanelMenu::None;
        let targets = std::mem::take(&mut self.menu_targets);
        match entry {
            ItemMenuEntry::Sensitive { .. } => {
                self.toggle_item_sensitive(id);
                Vec::new()
            }
            ItemMenuEntry::Use => {
                let used: UseResult = self.use_item(id, UseMode::Paste);
                self.after_use(&used)
            }
            ItemMenuEntry::Copy => match self.copy_items(&targets) {
                Some(used) => self.after_use(&used),
                None => Vec::new(),
            },
            ItemMenuEntry::OpenInColours => self.open_item_in_colours(id),
            ItemMenuEntry::Edit => vec![Effect::EditItem(id)],
            ItemMenuEntry::Rename => vec![Effect::EditItemTitle(id)],
            ItemMenuEntry::Duplicate => {
                self.duplicate(&targets);
                Vec::new()
            }
            ItemMenuEntry::Pin { pinned } => {
                self.set_items_pinned(&targets, !pinned);
                Vec::new()
            }
            ItemMenuEntry::Stack { marked } => {
                if targets.len() > 1 && !marked {
                    self.add_to_stack(&targets);
                } else {
                    for id in targets {
                        self.toggle_stack_mark(id);
                    }
                }
                Vec::new()
            }
            ItemMenuEntry::Trash => {
                self.trash_with_undo(&targets);
                self.model.clear_marks();
                Vec::new()
            }
            ItemMenuEntry::Group => {
                if let Some(at) = self.model.rows().iter().position(|r| r.id == id) {
                    self.group_marked(at);
                }
                Vec::new()
            }
            ItemMenuEntry::RenameGroup
            | ItemMenuEntry::ToggleGroup { .. }
            | ItemMenuEntry::GroupUp { .. }
            | ItemMenuEntry::GroupDown { .. }
            | ItemMenuEntry::Ungroup
            | ItemMenuEntry::DeleteGroup => {
                self.choose_group_entry(id, entry);
                Vec::new()
            }
            ItemMenuEntry::MoveTo
            | ItemMenuEntry::Colour
            | ItemMenuEntry::Tags
            | ItemMenuEntry::PasteAs
            | ItemMenuEntry::Palette
            | ItemMenuEntry::Separator => Vec::new(),
        }
    }

    /// Entry `index` of item `id`'s "Paste as" menu: a colour's format (copied with Shift), or a text
    /// transform.
    fn choose_paste_as(&mut self, id: ItemId, index: usize, copy: bool) -> Vec<Effect> {
        self.menu = PanelMenu::None;
        self.menu_targets.clear();
        if let Some(c) = self.colour_of_item(id) {
            let Some(format) = snipdeck_colour::Format::ALL.get(index).copied() else {
                return Vec::new();
            };
            let mode = if copy { UseMode::Copy } else { UseMode::Paste };
            let used = self.use_colour_item(id, c, format, mode);
            return self.after_use(&used);
        }
        let Some(transform) = Transform::ALL.get(index).copied() else {
            return Vec::new();
        };
        let used = self.use_item_as(id, transform);
        self.after_use(&used)
    }

    // ---- The list tab menu ---------------------------------------------------------------------

    /// Right-click, the Menu key or Shift+F10 on list tab `index`: opens the list menu.
    pub fn open_list_menu(&mut self, index: usize) {
        if let Some(tab) = self.model.tabs().get(index) {
            self.menu = PanelMenu::List(tab.id);
        }
    }

    /// A double-click on list tab `index`: the list editor, without the menu.
    pub fn edit_list_tab(&mut self, index: usize) -> Vec<Effect> {
        let Some(id) = self.model.tabs().get(index).map(|t| t.id) else {
            return Vec::new();
        };
        self.menu = PanelMenu::None;
        self.panel_edit_list(id);
        vec![Effect::OpenListEditor]
    }

    /// Esc, or a click outside the menu: closes it without a choice.
    pub fn close_list_menu(&mut self) {
        if matches!(self.menu, PanelMenu::List(_)) {
            self.menu = PanelMenu::None;
        }
    }

    /// The user chose row `index` of [`LIST_MENU`]. A line stays open. Sort by changes the sort of the list
    /// (the field the List editor edits). Edit opens the list editor (its own window,
    /// shared with the Main window). Delete moves the list and its items to the Trash at once,
    /// with an Undo toast.
    pub fn choose_list_menu(&mut self, index: usize) -> Vec<Effect> {
        let PanelMenu::List(id) = self.menu else {
            return Vec::new();
        };
        self.menu = PanelMenu::None;
        match LIST_MENU.get(index) {
            Some(ListMenuEntry::Edit) => {
                self.panel_edit_list(id);
                vec![Effect::OpenListEditor]
            }
            Some(ListMenuEntry::Delete) => {
                self.panel_delete_list(id);
                Vec::new()
            }
            Some(ListMenuEntry::SortBy(sort)) => {
                self.set_list_sort(id, *sort);
                Vec::new()
            }
            Some(ListMenuEntry::CopyCss) => {
                self.copy_list_as_css(id);
                Vec::new()
            }
            Some(ListMenuEntry::PaletteActions) => {
                // The same menu as a right click on the strip, for the keyboard (the list's menu
                // offers it only on the palette that is shown).
                if self.model.list().is_some_and(|l| l.id == id) {
                    self.open_palette_menu();
                }
                Vec::new()
            }
            Some(ListMenuEntry::Separator) => {
                self.menu = PanelMenu::List(id);
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    /// The list and its items move to the Trash, with an Undo toast.
    fn panel_delete_list(&mut self, id: ListId) {
        match self.store.list(id) {
            Ok(list) => self.trash_list(id, list.name.as_str().to_owned()),
            Err(_) => self.show_toast(failed()),
        }
    }

    /// Pins `ids`, or unpins them, as one step to undo.
    fn set_items_pinned(&mut self, ids: &[ItemId], pin: bool) {
        if let [id] = ids {
            self.set_item_pinned(*id, pin);
            return;
        }
        let now = self.clock.now();
        let mut changes = Vec::new();
        let done = self.store.atomically(|b| {
            changes.clear();
            for id in ids {
                let before = b.item(*id)?;
                let mut item = before.clone();
                item.pinned = pin;
                item.updated_at = now;
                super::history_ctl::update_recorded(b, &before, &item, &mut changes)?;
            }
            Ok(())
        });
        match done {
            Ok(()) => {
                self.record_step(crate::history::Action::Pin, changes);
                let count = ids.len();
                self.show_toast(success(ToastMessage::Pinned { on: pin, count }));
                self.library_changed();
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    pub(super) fn set_item_pinned(&mut self, id: ItemId, pin: bool) {
        let now = self.clock.now();
        let mut changes = Vec::new();
        let done = self
            .index_cache
            .edit_item_meta(&mut self.store, id, |store| {
                store.atomically(|b| {
                    changes.clear();
                    let before = b.item(id)?;
                    let mut item = before.clone();
                    item.pinned = pin;
                    item.updated_at = now;
                    super::history_ctl::update_recorded(b, &before, &item, &mut changes)
                })
            });
        match done {
            Ok(()) => {
                self.record_step(crate::history::Action::Pin, changes);
                self.show_toast(success(ToastMessage::Pinned { on: pin, count: 1 }));
                self.library_changed();
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    // ---- Row actions ---------------------------------------------------------------------------

    fn row_id(&self, index: usize) -> Option<ItemId> {
        self.live_row(index).map(|r| r.id)
    }

    /// Ctrl+E or a double-click on row `index`: the quick editor on that item.
    pub fn edit_row(&mut self, index: usize) -> Vec<Effect> {
        self.select_live_row(index);
        self.row_id(index)
            .map(Effect::EditItem)
            .into_iter()
            .collect()
    }

    /// Ctrl+D on row `index`: a copy of the item right after it.
    pub fn duplicate_row(&mut self, index: usize) {
        if let Some(id) = self.row_id(index) {
            self.duplicate(&[id]);
        }
    }

    /// Ctrl+P on row `index`: pins the item, or unpins it when it is pinned.
    pub fn pin_row(&mut self, index: usize) {
        if let Some(id) = self.row_id(index) {
            let pinned = self.menu_row(id).is_some_and(|r| r.pinned);
            self.set_item_pinned(id, !pinned);
        }
    }

    /// F2 on row `index`. The Panel has no inline title field, so this opens the editor on the
    /// Title.
    pub fn rename_row(&mut self, index: usize) -> Vec<Effect> {
        if let Some(run) = self.model.group_at(index) {
            self.start_group_rename(super::group_ctl::Surface::Panel, run.group.id);
            return Vec::new();
        }
        self.row_id(index)
            .map(Effect::EditItemTitle)
            .into_iter()
            .collect()
    }

    /// Delete on row `index`: moves the item to the Trash and offers Undo for 5 s (the same
    /// Trash and Undo as the Main window; [`main_undo`](Self::main_undo) brings it back).
    pub fn delete_row(&mut self, index: usize) {
        if self.model.marked_count() > 0 {
            self.bulk_delete();
        } else if let Some(id) = self.row_id(index) {
            self.trash_with_undo(&[id]);
        }
    }

    /// Holding Space (or the pointer) on sensitive row `index` reveals its text in the Panel;
    /// letting go hides it again. The same rule as [`main_reveal`](Self::main_reveal): only a
    /// sensitive row reveals.
    pub fn reveal_row(&mut self, index: usize, on: bool) {
        let id = on
            .then(|| {
                self.model
                    .rows()
                    .get(index)
                    .filter(|r| r.sensitive)
                    .map(|r| r.id)
            })
            .flatten();
        self.panel_revealed = id.filter(|_| self.reveal_allowed());
    }

    /// Space on row `index` opens the preview of its item over the Panel; a header row opens
    /// nothing.
    pub fn open_panel_viewer(&mut self, index: usize) {
        self.panel_viewer = self.row_id(index);
        self.panel_grid = false;
    }

    /// Closes the Panel's preview.
    pub fn close_panel_viewer(&mut self) {
        self.panel_viewer = None;
        self.panel_grid = false;
    }

    /// The Panel's preview, `None` while it is closed or its item is gone.
    pub(super) fn panel_viewer_view(&self) -> Option<crate::controller::ViewerView> {
        if self.panel_grid {
            return self.palette_grid_view();
        }
        let id = self.panel_viewer?;
        let item = self.store.item(id).ok()?;
        Some(self.viewer_content(&item, self.panel_revealed == Some(id)))
    }

    // ---- The window frame ----------------------------------------------------------------------

    /// Pointer down on a resize grip: the host starts the OS resize from `edge`. A docked Panel
    /// refuses its outer edge and that edge's corners ([`frame::dock_resize_allowed`], and with the full edge on, its ends too); the grips
    /// are not drawn there, this guards a stale press.
    pub fn resize(&mut self, edge: Edge) -> Vec<Effect> {
        if self
            .dock_edge()
            .is_some_and(|d| !frame::dock_resize_allowed(edge, d, self.settings.dock.full_edge))
        {
            return Vec::new();
        }
        // The pointer takes over from a keyboard Size or Move: the frame it leaves is the one kept.
        self.frame_keys = None;
        let now = self.clock.now();
        let double = self.last_grip.take().is_some_and(|(last, at)| {
            last == edge && now.as_millisecond() - at.as_millisecond() <= GRIP_DOUBLE_PRESS_MS
        });
        if double {
            // The second press of a double-click: reset that size instead of starting a resize.
            // (The first press started the OS resize, which ended with its button release.)
            return self.reset_edge(edge);
        }
        self.last_grip = Some((edge, now));
        self.resizing = true;
        self.resize_button_seen = false;
        self.resize_loop_seen = false;
        self.resize_at = self.clock.now();
        vec![Effect::ResizeWindow(edge)]
    }

    /// A double-click on a resize grip: the Panel's width goes back to the default width (Settings,
    /// Panel), the height to the default height when the top or bottom was hit. A docked Panel
    /// keeps to its edge, so only what the dock allows changes (its place is refitted).
    fn reset_edge(&mut self, edge: Edge) -> Vec<Effect> {
        use snipdeck_platform::edge_reset::reset_frame;
        let Some(monitor) = self.monitor.clone() else {
            return Vec::new();
        };
        let Some(current) = self.placement(&monitor) else {
            return Vec::new();
        };
        let default_w = frame::scaled(self.settings.panel_width, monitor.scale);
        let default_h = frame::scaled(super::dock_ctl::DEFAULT_HEIGHT, monitor.scale);
        let Some((x, y, w, h)) = reset_frame(
            (current.x, current.y, current.w, current.h),
            frame::sides_of(edge),
            default_w,
            Some(default_h),
        ) else {
            return Vec::new();
        };
        let _ = self.remember_frame(&monitor, Rect { x, y, w, h }, true);
        match self.placement(&monitor) {
            Some(place) if place != current => vec![Effect::PlaceWindow(place)],
            _ => Vec::new(),
        }
    }

    /// The Settings page chose a new default width: the Panel takes it now, as a double-click on
    /// a side grip would (a docked Panel keeps to its edge).
    pub(super) fn apply_panel_width(&mut self) -> Vec<Effect> {
        let Some(monitor) = self.monitor.clone() else {
            return Vec::new();
        };
        let Some(current) = self.placement(&monitor) else {
            return Vec::new();
        };
        let width = frame::scaled(self.settings.panel_width, monitor.scale);
        if current.w == width {
            return Vec::new();
        }
        let _ = self.remember_frame(
            &monitor,
            Rect {
                w: width,
                ..current
            },
            true,
        );
        match self.placement(&monitor) {
            Some(place) if place != current => vec![Effect::PlaceWindow(place)],
            _ => Vec::new(),
        }
    }

    /// The Window menu's Move or Size: the arrow keys now move or resize a floating Panel
    /// ([`frame_key`](Self::frame_key)) until Enter or Esc ([`end_frame_mode`](Self::end_frame_mode)).
    /// A docked Panel has none (it keeps to its edge).
    pub fn begin_frame_mode(&mut self, mode: FrameMode) -> Vec<Effect> {
        self.frame_keys = None;
        let Some(monitor) = self.monitor.clone() else {
            return Vec::new();
        };
        if self.dock_edge().is_some() || self.dock_collapsed() {
            return Vec::new();
        }
        let start = self.open_frame(&monitor);
        self.frame_keys = Some(FrameKeys {
            mode,
            start,
            now: start,
        });
        Vec::new()
    }

    /// What the arrow keys are doing to the Panel's frame, if anything.
    #[must_use]
    pub fn frame_mode(&self) -> Option<FrameMode> {
        self.frame_keys.map(|k| k.mode)
    }

    /// An arrow key (`dx`, `dy` each -1, 0 or 1) in the keyboard move or size; `coarse` is Shift.
    /// The new frame is held inside the limits ([`frame::clamp`]) and the window is placed there.
    pub fn frame_key(&mut self, dx: i32, dy: i32, coarse: bool) -> Vec<Effect> {
        let (Some(keys), Some(monitor)) = (self.frame_keys, self.monitor.clone()) else {
            return Vec::new();
        };
        let step = i32::try_from(frame::scaled(FRAME_STEP, monitor.scale)).unwrap_or(i32::MAX)
            * if coarse { 4 } else { 1 };
        let grown = |len: u32, by: i32| u32::try_from(i64::from(len) + i64::from(by)).unwrap_or(0);
        let moved = match keys.mode {
            FrameMode::Move => Rect {
                x: keys.now.x.saturating_add(dx.saturating_mul(step)),
                y: keys.now.y.saturating_add(dy.saturating_mul(step)),
                ..keys.now
            },
            FrameMode::Size => Rect {
                w: grown(keys.now.w, dx.saturating_mul(step)),
                h: grown(keys.now.h, dy.saturating_mul(step)),
                ..keys.now
            },
        };
        let now = frame::clamp(moved, &monitor);
        self.frame_keys = Some(FrameKeys { now, ..keys });
        vec![Effect::PlaceWindow(now)]
    }

    /// Enter (`keep`) or Esc in the keyboard move or size. Enter remembers the frame it stands at;
    /// Esc puts the window back where the mode began.
    pub fn end_frame_mode(&mut self, keep: bool) -> Vec<Effect> {
        let (Some(keys), Some(monitor)) = (self.frame_keys.take(), self.monitor.clone()) else {
            return Vec::new();
        };
        if keep {
            self.frame_changed(&monitor, keys.now)
        } else {
            vec![Effect::PlaceWindow(keys.start)]
        }
    }

    /// The Panel's frame is now `frame` on `monitor` (after a resize or a move; the host
    /// reports each change). The frame is clamped (width 260 to 480, height to the work
    /// area, inside it) and remembered for that monitor; the settings saver writes it after
    /// its quiet time. When the clamp changed the frame the host is told to place the window
    /// there.
    pub fn frame_changed(&mut self, monitor: &Monitor, frame: Rect) -> Vec<Effect> {
        self.remember_frame(monitor, frame, true)
    }

    /// The Panel was only moved to `frame` (by the system: the app's own drag reports nothing
    /// here). A floating Panel's place is remembered, but not pulled inside the work area and
    /// the host is not told to place the window: answering every `Moved` could loop on
    /// rounding. The place is fitted when it is restored ([`Self::placement`]).
    pub fn frame_moved(&mut self, monitor: &Monitor, frame: Rect) -> Vec<Effect> {
        self.remember_frame(monitor, frame, false)
    }

    fn remember_frame(&mut self, monitor: &Monitor, frame: Rect, resized: bool) -> Vec<Effect> {
        if frame.w == 0 || frame.h == 0 || frame::is_parked(frame) {
            // Minimised (Windows parks it far off screen), or not yet laid out: not a place
            // the user chose, and storing it would change the size the Panel comes back with.
            return Vec::new();
        }
        if resized && self.resizing {
            // A resize under way says so with each new size.
            self.resize_at = self.clock.now();
            // A size that changed under the grip makes the press a drag, not the first press of a
            // double-click: a quick second grab resizes again.
            if self
                .placement(monitor)
                .is_some_and(|p| (p.w, p.h) != (frame.w, frame.h))
            {
                self.last_grip = None;
            }
        }
        if self.dragging() {
            // A drag remembers its own end.
            return Vec::new();
        }
        // Only a docked one: a floating Panel is not told of a new resolution, so the user may have
        // moved it here themselves since.
        if self.dock_edge().is_some()
            && let Some(own) = self.own_display_now()
            && self.monitor.as_ref().is_some_and(|m| m.id != own.id)
        {
            // Its display changed resolution, and the system may have left or put the window on
            // the one beside it: it goes back to its own.
            self.frame_keys = None;
            return self.dock_on_monitor(&own);
        }
        if self.dock_collapsed() {
            // The dock's tab is not a frame the user chose. But the system may have moved it:
            // its monitor went away, or that monitor's work area changed. The dock then
            // follows what is remembered for where it is now.
            if self.monitor.as_ref() == Some(monitor) {
                return Vec::new();
            }
            return self.dock_on_monitor(monitor);
        }
        if self.monitor_gone(monitor) {
            // The system moved it here because its monitor went away or changed resolution: it
            // goes where this one remembers it, and that memory is not touched.
            self.frame_keys = None;
            return self.dock_on_monitor(monitor);
        }
        self.monitor = Some(monitor.clone());
        let stored = self.stored_geometry(monitor);
        let Some((edge, old)) = stored.as_ref().and_then(|g| Some((g.edge?, g))) else {
            let mut clamped = frame::clamp(frame, monitor);
            if !resized {
                clamped = Rect {
                    x: frame.x,
                    y: frame.y,
                    ..clamped
                };
            }
            let geometry = PanelGeometry {
                docked: stored.as_ref().and_then(|g| g.docked),
                docked_flat: stored.as_ref().and_then(|g| g.docked_flat),
                ..clamped.geometry(monitor, None)
            }
            .remembering(stored.as_ref());
            self.update_settings(|s| s.remember_panel_geometry(geometry));
            return if clamped == frame {
                Vec::new()
            } else {
                vec![Effect::PlaceWindow(clamped)]
            };
        };
        // Docked: only a resize changes anything, and only the docked size and where the Panel
        // sits along its edge. The floating frame is left alone.
        let across = if edge.vertical() { frame.w } else { frame.h };
        if !resized || across <= frame::scaled(frame::HANDLE_THICKNESS, monitor.scale) * 2 {
            // A move, or a late report of the tucked tab.
            return Vec::new();
        }
        let full = self.settings.dock.full_edge && edge.vertical();
        let dock = |full_edge| {
            frame::docked_rect(
                edge,
                monitor.work_area,
                (frame.w, frame.h),
                monitor.scale,
                Some(frame.along(edge).start),
                full_edge,
            )
        };
        let place = dock(self.settings.dock.full_edge);
        let mut geometry = self.geometry_on(monitor);
        if full {
            // A full-edge dock reports the work area's height back; the Panel's own height and
            // place along the edge stay remembered, so turning the full edge off gives them back.
            let (_, h) = self.dock_size(old, edge, monitor, old.along);
            geometry.set_docked_size(edge, (place.w, h));
        } else {
            geometry.set_docked_size(edge, (place.w, place.h));
            geometry.along = Some(place.along(edge).start);
        }
        self.update_settings(|s| s.remember_panel_geometry(geometry));
        if place == frame {
            Vec::new()
        } else {
            vec![Effect::PlaceWindow(place)]
        }
    }

    /// Where the Panel was last put on `monitor`, fitted to it (it may have changed size). A
    /// docked Panel is placed flush with its edge. A display that changed
    /// resolution keeps its place and its dock. A monitor the Panel was never left on (the
    /// one it was on is gone) gets the newest place stored anywhere,
    /// at its floating size and brought inside this monitor's work area.
    #[must_use]
    pub fn placement(&self, monitor: &Monitor) -> Option<Rect> {
        let Some(g) = self.stored_geometry(monitor) else {
            let mut last = self
                .settings
                .panel_geometry
                .last()?
                .clone()
                .read_on(monitor);
            // An older version's full-height dock is not as tall as this screen.
            super::dock_ctl::mend_full_height(&mut last, monitor);
            return Some(frame::clamp(Rect::of(&last), monitor));
        };
        Some(match g.edge {
            Some(edge) => self.dock_open(&g, edge, monitor),
            None => frame::clamp(Rect::of(&g), monitor),
        })
    }

    /// The Panel is about to be shown and its window cannot say what monitor it is on: it does
    /// not exist before the first show (the host makes it once its event loop runs). Places it
    /// at the anchor a [`show`](Self::show) read, once; else, the first time, where it was
    /// left on the monitor it was last left on (`find_monitor`), so that
    /// the window is made there and not wherever the system puts a new one.
    pub fn restore_anchor(&mut self) -> Vec<Effect> {
        let Some(anchor) = self.session.open_anchor.take() else {
            if !self.unplaced {
                return Vec::new();
            }
            // Asked now, not when the app started: a monitor may have gone since. With none
            // the Panel was ever on left, it opens on the one the pointer is on.
            let pointed = |ctl: &Self| {
                let (x, y) = ctl.target.cursor()?;
                ctl.target.monitor_at(x, y)
            };
            return match self.find_monitor().or_else(|| pointed(self)) {
                Some(monitor) => self.restore_on(&monitor),
                None => Vec::new(),
            };
        };
        self.unplaced = false;
        let (x, y) = anchor.point();
        let Some(fallback) = self
            .monitor
            .clone()
            .or_else(|| self.target.monitor_at(x, y))
        else {
            return Vec::new();
        };
        let (on, frame) = self.frame_at(anchor, &fallback);
        if self.stored_geometry(&on).is_some_and(|g| g.edge.is_some()) {
            // The Panel is docked on the monitor under the anchor: it opens at its edge there,
            // not floating at the anchor with that edge's dock still in force.
            return self.restore_on(&on);
        }
        self.monitor = Some(on);
        vec![Effect::PlaceWindow(frame)]
    }

    /// The Panel is about to be shown on `monitor`: put it where the user left it there.
    ///
    /// A [`show`](Self::show) that read an anchor ("Panel opens" at the mouse or the text
    /// cursor) places it there instead, once.
    pub fn restore_frame(&mut self, monitor: &Monitor) -> Vec<Effect> {
        if self.session.open_anchor.is_some() {
            return self.restore_anchor();
        }
        self.restore_on(monitor)
    }

    /// Puts the Panel where the user left it on `monitor`.
    fn restore_on(&mut self, monitor: &Monitor) -> Vec<Effect> {
        self.monitor = Some(monitor.clone());
        self.unplaced = false;
        self.dock_resync();
        self.placement(monitor)
            .map(Effect::PlaceWindow)
            .into_iter()
            .collect()
    }
}
