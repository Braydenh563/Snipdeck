//! The Main window's half of the [`Controller`]: sections, search, selection, the item actions,
//! the Trash with its 5 s Undo, list and board editing and reordering. Slint-free like the rest
//! of the controller: `main_binding` copies a [`MainScreen`] into the window and calls these
//! methods from its callbacks.
//!
//! Every method that changes the library ends in [`Controller::library_changed`], which marks
//! the Main window's model stale (it reads the library again before the next
//! [`main_screen`](Controller::main_screen)) and refreshes the Panel, which shows the same
//! library.

use snipdeck_core::{BoardId, Item, ItemId, ItemLabel, ListId, TagId};
use snipdeck_platform::{
    pipeline::{Clipboard, Keyboard, Timing},
    system_look::HighContrast,
};

use super::{Controller, Library, Toast, ToastKind, ToastMessage, ToastView, failed};
use crate::{
    host::ClipboardText,
    main_window::{
        Counts, EditorView, Key, LabelChip, NameError, Row, Section, SelectMode, SideList, SideTag,
        ViewMode,
    },
    panel::UseLabel,
    settings::{HotkeyAction, RowDensity, Theme},
    usecase,
};

pub(crate) mod boards;
pub(crate) mod detail;
mod editors;
mod items;
pub(crate) mod list_manager;
mod lists;

/// Why a tag could not be renamed in the Tag manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagRenameError {
    /// The new name is not a valid name (blank, too long, a control character).
    Name(NameError),
    /// Another tag already has that name (compared ignoring case): a rename is refused (the
    /// Tag manager offers the merge) and so is a new tag.
    Exists,
    /// The library could not be written; a toast says so.
    Failed,
}

/// A question the Main window asks before it deletes something named by a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    /// A list, from the sidebar.
    DeleteList,
    /// A tag, from the sidebar.
    DeleteTag,
    /// Entries in the Trash, for good.
    DeleteForever,
}

/// What the question on screen is about, by id: the rows may change under it.
pub(super) enum Asked {
    List(ListId),
    Tag(TagId),
    Entries(Vec<crate::main_window::Key>),
}

/// What the context menu, the bulk bar and the shortcuts of the Main window ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainAction {
    /// Paste (or copy) the item.
    Use,
    /// Paste the item as plain text (`Alt+Enter`, `Alt`+click).
    UsePlain,
    /// Copy the item.
    Copy,
    /// Edit the item in the item editor.
    Edit,
    /// Pin, or unpin when every target is pinned.
    Pin,
    /// Mark the targets for the paste stack.
    Stack,
    /// Copy each item, directly after it in its list.
    Duplicate,
    /// Work out one template from the texts of the targets and open it in the editor.
    MakeTemplate,
    /// Open the *Move to list* chooser for the targets.
    Move,
    /// Open the *Tags* chooser for the targets.
    Tag,
    /// Open the *Paste as…* chooser for the item.
    PasteAs,
    /// Open a Link item's address in the browser (only http, https, mailto and tel; `link_open`).
    OpenLink,
    /// Move the targets to the Trash, with an Undo toast.
    Delete,
    /// Bring the targets back from the Trash.
    Restore,
    /// Delete the targets from the Trash for good.
    DeleteForever,
}

/// An entry of the board menu, before wording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardMenuEntry {
    /// Switch to this board.
    Board {
        /// Its name.
        name: String,
        /// It is the open one.
        current: bool,
        /// Its colour, if it has one.
        accent: Option<snipdeck_core::ListAccent>,
        /// Its icon, if it has one.
        icon: Option<snipdeck_core::ListIcon>,
    },
    /// "All boards": every board's lists and items at once (Main, with two boards or more).
    AllBoards {
        /// It is open.
        current: bool,
    },
    /// A divider.
    Separator,
    /// "New board…".
    New,
    /// "Clear board": every item of the open board to the Trash (Main, with one board open).
    Clear {
        /// The board holds no item: the entry is disabled.
        empty: bool,
    },
    /// "Manage boards…": the window that renames, recolours, reorders and deletes boards.
    Manage,
}

/// One criterion of the view filter, as a chip: the tag's name for a tag, else empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterChip {
    /// What it filters by.
    pub term: crate::main_window::FilterTerm,
    /// The tag's name (empty for the other criteria, whose words the window owns).
    pub name: String,
}

/// A tag in the *Tags* chooser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagChoice {
    /// The tag's name.
    pub name: String,
    /// How many items carry it.
    pub count: usize,
    /// Every item the chooser acts on carries it.
    pub checked: bool,
    /// Some of the items carry it, not all (a tick would be wrong, and so would a clear box).
    pub mixed: bool,
}

/// One entry of the *Nest under…* chooser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestChoice {
    /// The group's name; `None` is the top level.
    pub name: Option<String>,
    /// How many groups it is nested in.
    pub depth: usize,
    /// How many items it holds.
    pub count: usize,
}

/// Everything the Main window shows, as plain data.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one field per thing the window shows; they are independent flags, not a state"
)]
pub struct MainScreen {
    /// Dark theme.
    pub dark: bool,
    /// The high-contrast colours, while a Windows high-contrast theme is on.
    pub high_contrast: Option<HighContrast>,
    /// The user's accent, when it is not the built-in blue.
    pub accent: Option<crate::accent::Accent>,
    /// Animations are off.
    pub reduced_motion: bool,
    /// The one-time hint the Main window shows (a line above the list), if any.
    pub hint: Option<crate::hints::Hint>,
    /// The folder a library was moved aside to and whether there was a backup, until dismissed.
    pub set_aside: Option<(String, bool)>,
    /// The Colour block under the list: the cursor is on a colour item (colour-spec D6a).
    pub colour_block: Option<super::ColourBlock>,
    /// The Panel's Colours tab is switched on: "Open in Colours" has somewhere to go.
    pub colours_tab: bool,
    /// The open board's name.
    pub board_name: String,
    /// The open board's icon and colour, shown before its name (both `None` for a plain board).
    pub board_look: (
        Option<snipdeck_core::ListIcon>,
        Option<snipdeck_core::ListAccent>,
    ),
    /// "All boards" is open: the board button says so instead of `board_name`.
    pub all_boards: bool,
    /// The board menu while it is open.
    pub board_menu: Option<Vec<BoardMenuEntry>>,
    /// The Manage boards window's rows while it is wanted.
    pub board_rows: Option<Vec<boards::BoardRow>>,
    /// The Manage lists window's rows while it is wanted.
    pub list_rows: Option<Vec<list_manager::ListRow>>,
    /// The open board's lists.
    pub lists: Vec<SideList>,
    /// The Detail pane's item (the one under the cursor), when there is one.
    pub detail: Option<crate::main_window::DetailView>,
    /// The Detail pane is switched on in the View menu.
    pub detail_open: bool,
    /// The large read-only viewer, while it is open.
    pub viewer: Option<detail::ViewerView>,
    /// What the *Move to list* chooser offers: the open board's lists, then the other boards'.
    pub move_targets: Vec<crate::main_window::MoveTarget>,
    /// The tags.
    pub tags: Vec<SideTag>,
    /// The *Tags* chooser's entries.
    pub tag_choices: Vec<TagChoice>,
    /// The *Nest under…* chooser's entries.
    pub nest_choices: Vec<NestChoice>,
    /// The *Move to board…* chooser's entries: the names of the boards the list can go to (empty while it is closed).
    pub list_board_choices: Vec<String>,
    /// The numbers beside the system views.
    pub counts: Counts,
    /// The Recent inbox is on (its entries are listed in the Panel's clock tab).
    pub recent_on: bool,
    /// How many days Recent keeps an entry.
    pub recent_days: u32,
    /// The library is locked: the Recent section shows an unlock prompt instead of entries.
    pub recent_locked: bool,
    /// The Recent section's entries, newest first (the search box narrows them); empty while the
    /// inbox is off or another section is open.
    pub recent_rows: Vec<crate::recent::RecentRowView>,
    /// The lists "Save to…" offers for a Recent entry (empty unless the Recent section is open).
    pub recent_targets: Vec<crate::recent::SaveTarget>,
    /// What the sidebar has open.
    pub section: Section,
    /// The index into `lists` or `tags` that `section` names.
    pub section_index: usize,
    /// The row style.
    pub view_mode: ViewMode,
    /// The theme setting (the View menu marks the one in force).
    pub theme: Theme,
    /// The chips of the colour-label filter row.
    pub label_chips: Vec<LabelChip>,
    /// The colour label the rows are filtered by.
    pub label_filter: Option<ItemLabel>,
    /// The search text.
    pub query: String,
    /// The search stopped at its limit: more items match than the rows show (MAIN-2).
    pub search_capped: bool,
    /// The keyboard cursor.
    pub cursor: usize,
    /// Rows can be dragged into a new place: the open list is in manual order and no search is running.
    pub reorderable: bool,
    /// The sort of the open section (manual where it has none).
    pub sort: snipdeck_core::Sort,
    /// The section has a sort to choose: not the Recent inbox, the Trash or a search.
    pub sortable: bool,
    /// The criteria of the view filter, as the chips show them (each with the tag's name).
    pub filter_chips: Vec<FilterChip>,
    /// The chosen tags must all be on an item (else any one is enough).
    pub filter_match_all: bool,
    /// The tags the filter's Tags chooser offers, the chosen ones checked.
    pub filter_tag_choices: Vec<TagChoice>,
    /// The open list sorts itself and no search runs: a drop is refused but offers manual order.
    pub reorder_offer: bool,
    /// The sidebar's width in logical pixels at 100 % text size (a setting; 200 to 320).
    pub sidebar_width: u32,
    /// The Detail pane's width in logical pixels at 100 % text size (a setting; 240 to 560).
    pub detail_width: u32,
    /// The sidebar is folded to its rail by the user (a setting).
    pub sidebar_collapsed: bool,
    /// The rows.
    pub rows: Vec<Row>,
    /// The header whose name should open for editing in place, with the request count
    /// (a new request is a new `rename_seq`).
    pub rename_row: Option<usize>,
    /// The cursor is on a group's header: where that group can move (the palette offers the group commands).
    pub cursor_group: Option<crate::commands::CursorGroup>,
    /// Counts the rename requests.
    pub rename_seq: u64,
    /// How many rows are selected.
    pub selected_count: usize,
    /// Whether none, some or all of the selected items are pinned.
    pub selected_pins: crate::main_window::PinMix,
    /// "Use" or "Copy", by what a click can do now.
    pub use_label: UseLabel,
    /// A single click uses the item (Settings > Main window > Clicking an item); off, a click selects.
    pub click_uses: bool,
    /// The index of the sensitive row held revealed.
    pub revealed: Option<usize>,
    /// The toast, if one is showing.
    pub toast: Option<ToastView>,
    /// What the Undo and Redo buttons would do.
    pub history: super::HistoryView,
    /// The list or board editor, while one is open.
    pub editor: Option<EditorView>,
    /// The Show/hide Panel hotkey as the user would press it ("Ctrl+Alt+Space"); empty while it is off.
    pub panel_hotkey: String,
    /// The Panel is on screen now (not hidden, not folded to its dock handle): the toolbar button
    /// then hides it instead of showing it.
    pub panel_visible: bool,
}

/// What an open editor edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EditorTarget {
    NewList(BoardId),
    List(ListId),
    NewBoard,
    Board(BoardId),
}

/// What to show after an editor saved.
enum Opened {
    List(ListId),
    /// A list now on another board: open that board, then the list.
    MovedList(BoardId, ListId),
    Board(BoardId),
}

/// An open list or board editor.
#[derive(Debug, Clone)]
pub(super) struct EditorSlot {
    view: EditorView,
    target: EditorTarget,
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    // ---- Reading -------------------------------------------------------------------------------

    /// Shows the text of the sensitive row the user revealed, if it is listed.
    fn reveal_sensitive(&self, rows: &mut [Row]) -> Option<usize> {
        let id = self.revealed?;
        let at = rows
            .iter()
            .position(|r| r.key == Key::Item(id) && r.sensitive)?;
        if let Ok(Some(text)) = usecase::item_text(&self.store, id) {
            rows[at].preview = Item::preview_of(&text, false);
        }
        Some(at)
    }

    /// Everything the Main window shows now. Reads the library again first if it changed.
    pub fn main_screen(&mut self) -> MainScreen {
        self.main_fresh();
        let look = self.look();
        let mut rows = self.main.rows();
        let revealed = self.reveal_sensitive(&mut rows);
        let in_recent = self.main.section() == Section::Recent;
        let rename_row = self.rename_main.group.and_then(|g| {
            rows.iter()
                .position(|r| r.header.as_ref().is_some_and(|h| h.group == g))
        });
        self.fill_thumbs(&mut rows);
        let detail = if self.settings.main_detail_open {
            self.detail_view()
        } else {
            None
        };
        self.offer_main_hints(&rows);
        MainScreen {
            hint: self.hints.showing(crate::hints::HintWindow::Main),
            set_aside: self.set_aside(),
            detail,
            detail_open: self.settings.main_detail_open,
            viewer: self.viewer_view(),
            dark: look.dark,
            high_contrast: look.high_contrast,
            accent: self.accent(),
            reduced_motion: look.reduce_motion,
            colour_block: self.main_colour_block(),
            colours_tab: self.settings.show_colours_tab,
            board_name: self.main.board_name().to_owned(),
            board_look: self.main.board_look(),
            all_boards: self.main.all_boards(),
            board_menu: self
                .main
                .board_menu_open()
                .then(|| self.board_menu_entries()),
            board_rows: self.board_rows(),
            list_rows: self.list_rows(),
            lists: self.main.side_lists(),
            move_targets: self.main.move_targets(),
            tags: self.main.side_tags(),
            tag_choices: self.tag_choices(),
            nest_choices: self.nest_choices(),
            list_board_choices: self.list_board_choices(),
            counts: Counts {
                recent: self.recent_shared().len(),
                ..self.main.counts()
            },
            recent_on: self.settings.recent_history,
            recent_days: self.settings.recent_max_days,
            recent_locked: self.recent_locked(),
            recent_rows: if in_recent {
                self.main_recent_rows()
            } else {
                Vec::new()
            },
            recent_targets: if in_recent {
                self.save_targets()
            } else {
                Vec::new()
            },
            section: self.main.section(),
            section_index: self.main.section_index(),
            view_mode: self.main.view_mode(),
            theme: self.settings.theme,
            sidebar_width: self.settings.main_sidebar_width,
            detail_width: self.settings.main_detail_width,
            sidebar_collapsed: self.settings.main_sidebar_collapsed,
            label_chips: self.main.label_chips(),
            label_filter: self.main.label_filter(),
            query: self.main.query().to_owned(),
            search_capped: self.main.search_capped(),
            cursor: self.main.cursor(),
            reorderable: self.main.reorderable(),
            reorder_offer: !self.main.searching()
                && self.main.open_list().is_some_and(|l| !l.sort.is_manual()),
            sort: self.main.sort(),
            sortable: self.main.sortable(),
            filter_chips: self.filter_chips(),
            filter_match_all: self.main.filter().tag_match == snipdeck_core::TagMatch::All,
            filter_tag_choices: self.filter_tag_choices(),
            selected_count: self.main.selected_count(),
            selected_pins: self.main.selected_pins(),
            rows,
            rename_row,
            cursor_group: self.main_cursor_group(),
            rename_seq: self.rename_main.seq,
            use_label: self.model.use_label(),
            click_uses: self.settings.main_click == crate::settings::MainClick::Single,
            revealed,
            toast: self.toast_view(),
            history: self.history_view(),
            editor: self.editor.as_ref().map(|e| e.view.clone()),
            panel_hotkey: self
                .settings
                .hotkeys
                .chord(HotkeyAction::TogglePanel)
                .map(|chord| chord.label())
                .unwrap_or_default(),
            panel_visible: self.visible && !self.dock_collapsed(),
        }
    }

    /// Shows `item` in the Main window: opens its list and selects it.
    pub(super) fn main_reveal_item(&mut self, item: ItemId) {
        let Ok(found) = self.store.item(item) else {
            return;
        };
        self.main_fresh();
        if self.main.open_list().map(|l| l.id) != Some(found.list_id) {
            self.main.open(Section::List(found.list_id));
            self.revealed = None;
        }
        self.main.select_item(item);
    }

    pub(super) fn main_fresh(&mut self) {
        self.main
            .set_start_board(self.settings.start_board.parse().ok());
        if self.main.is_stale() && self.main.reload(&self.store).is_err() {
            self.main.mark_fresh();
            self.show_toast(failed());
        }
    }

    fn filter_chips(&self) -> Vec<FilterChip> {
        self.main
            .filter_terms()
            .into_iter()
            .map(|term| FilterChip {
                name: match term {
                    crate::main_window::FilterTerm::Tag(id) => self
                        .main
                        .tags()
                        .iter()
                        .find(|t| t.id == id)
                        .map(|t| t.name.as_str().to_owned())
                        .unwrap_or_default(),
                    _ => String::new(),
                },
                term,
            })
            .collect()
    }

    /// The tags of the filter's Tags chooser: every tag, the chosen ones checked.
    fn filter_tag_choices(&self) -> Vec<TagChoice> {
        self.main
            .tags()
            .iter()
            .zip(self.main.side_tags())
            .map(|(tag, side)| TagChoice {
                name: side.name,
                count: side.count,
                checked: self.main.filter().tags.contains(&tag.id),
                mixed: false,
            })
            .collect()
    }

    fn tag_choices(&self) -> Vec<TagChoice> {
        let targets: Vec<ItemId> = self
            .main
            .chooser()
            .iter()
            .filter_map(|k| match k {
                Key::Item(id) => Some(*id),
                _ => None,
            })
            .collect();
        self.main
            .tags()
            .iter()
            .zip(self.main.side_tags())
            .map(|(tag, side)| {
                let carrying = targets
                    .iter()
                    .filter(|id| {
                        self.main
                            .item(**id)
                            .is_some_and(|item| item.tags.contains(&tag.id))
                    })
                    .count();
                TagChoice {
                    name: side.name,
                    count: side.count,
                    checked: !targets.is_empty() && carrying == targets.len(),
                    mixed: carrying > 0 && carrying < targets.len(),
                }
            })
            .collect()
    }

    /// The library changed: the Main window reads it again and the Panel follows. When the
    /// Panel cannot be read again the "couldn't refresh" notice is shown, so call this AFTER the
    /// operation's own toast: the success first, the notice last. Returns whether it worked.
    pub(super) fn library_changed(&mut self) -> bool {
        self.refresh_or_notice("a library change")
    }

    // ---- Navigation, search, selection ---------------------------------------------------------

    /// The sidebar opened `section`: the search ends, the selection clears.
    pub fn main_open(&mut self, section: Section) {
        self.main_fresh();
        self.main.open(section);
        self.revealed = None;
    }

    /// The suggestions for the word at `caret` in the Main search `query`.
    #[must_use]
    pub fn main_suggestions(
        &self,
        query: &str,
        caret: usize,
    ) -> Vec<crate::search_suggest::Suggestion> {
        crate::search_suggest::suggest(query, caret, &self.main.suggest_index())
    }

    /// The search text changed.
    pub fn main_set_query(&mut self, query: &str) {
        self.main_fresh();
        if self.main.set_query(&self.store, query).is_err() {
            self.show_toast(failed());
        }
        self.revealed = None;
    }

    /// A label chip was chosen (`None` clears the filter): the rows show only the items with that
    /// colour label.
    pub fn main_set_label_filter(&mut self, label: Option<ItemLabel>) {
        self.main_fresh();
        self.main.set_label_filter(label);
        self.revealed = None;
    }

    /// A criterion of the Filter menu (or its chip) was toggled.
    pub fn main_toggle_filter(&mut self, term: crate::main_window::FilterTerm) {
        self.main_fresh();
        self.main.toggle_filter(term);
        self.revealed = None;
    }

    /// The Tags chooser of the filter toggled the tag at `index` (the sidebar's tag order).
    pub fn main_toggle_filter_tag(&mut self, index: usize) {
        self.main_fresh();
        if let Some(tag) = self.main.tags().get(index).map(|t| t.id) {
            self.main_toggle_filter(crate::main_window::FilterTerm::Tag(tag));
        }
    }

    /// The Filter menu's "Match all tags" switch.
    pub fn main_set_filter_match_all(&mut self, all: bool) {
        self.main_fresh();
        self.main.edit_filter(|f| {
            f.tag_match = if all {
                snipdeck_core::TagMatch::All
            } else {
                snipdeck_core::TagMatch::Any
            };
        });
    }

    /// "Clear filters": every criterion goes, the colour label included.
    pub fn main_clear_filter(&mut self) {
        self.main_fresh();
        self.main
            .edit_filter(|f| *f = snipdeck_core::ViewFilter::none());
        self.revealed = None;
    }

    /// The row style changed.
    /// A list style is also the saved row density; tiles are not a density and change no setting.
    pub fn main_set_view(&mut self, view: ViewMode) {
        self.main.set_view_mode(view);
        if let Some(density) = view.density() {
            self.update_settings(|s| s.row_density = density);
        }
    }

    /// The row density was chosen (Settings > Appearance, the View menu, the command palette): it
    /// is saved, and the Main window shows the list at that density, leaving tiles if they were on.
    pub fn set_row_density(&mut self, density: RowDensity) {
        // `update_settings` sets the view mode when the density changed; tiles are left only then,
        // so a density chosen again while tiles are on still leaves them.
        self.update_settings(|s| s.row_density = density);
        self.main.set_view_mode(ViewMode::from(density));
    }

    /// A click or key on row `index`.
    pub fn main_select(&mut self, index: usize, mode: SelectMode) {
        self.main_fresh();
        self.revealed = None;
        self.main.select(index, mode);
    }

    /// Ctrl+A.
    pub fn main_select_all(&mut self) {
        self.main_fresh();
        self.main.select_all();
    }

    /// Esc.
    pub fn main_clear_selection(&mut self) {
        self.main.clear_selection();
    }

    /// Holding Space (or the pointer) on sensitive row `index` reveals its text; letting go
    /// hides it again.
    pub fn main_reveal(&mut self, index: usize, on: bool) {
        self.main_fresh();
        // A trashed item is not revealed: restore it to see it.
        let on = on && self.main.section() != Section::Trash;
        let id = on
            .then(|| {
                self.main
                    .rows()
                    .get(index)
                    .filter(|r| r.sensitive)
                    .and_then(|r| match r.key {
                        Key::Item(id) => Some(id),
                        _ => None,
                    })
            })
            .flatten();
        self.revealed = id.filter(|_| self.reveal_allowed());
    }
}

fn neutral_toast(message: ToastMessage) -> Toast {
    Toast {
        kind: ToastKind::Neutral,
        message,
    }
}

impl<C, K, T> Controller<snipdeck_store::Store, C, K, T>
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Sweeps blob files nothing uses that are older than `grace` (the daily maintenance job).
    /// Returns how many files went.
    ///
    /// # Errors
    ///
    /// The store failing to read.
    pub fn sweep_blobs(&mut self, grace: std::time::Duration) -> snipdeck_store::Result<usize> {
        let report = self.store.gc_blobs(grace)?;
        Ok(report.blobs + report.leftovers)
    }
}
