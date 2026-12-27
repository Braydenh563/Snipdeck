//! What the controller hands the window (`View` and its parts) and the effects it asks the host for.

use super::main_ctl::detail::ViewerView;
use std::collections::BTreeMap;

use snipdeck_core::{ItemId, UseMode, UseOutcome};
use snipdeck_platform::{edit_box::TextMark, system_look::HighContrast};

use crate::{
    accent::Accent,
    fill::{self},
    frame::{Edge, Rect},
    panel::{Footer, Row, Tab, UseLabel},
    picker::{self, Scope},
    settings::DockEdge,
    toast::{ToastKind, ToastMessage},
};

use super::{AppMenuEntry, HelpTopic, ItemMenuEntry, ListMenuEntry};

/// Which of Snipdeck's regular windows has the keyboard focus, as the Panel's stacking needs it.
/// The rule (owner report 2026-12-07): a shown Panel is never under the Main window; the
/// windows opened for a task (Settings, an editor, Help, a dialog) may cover it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OwnFocus {
    /// None of them: another app, or the Panel itself, has the focus.
    #[default]
    Elsewhere,
    /// The Main window. The Panel stays above it.
    Main,
    /// Another regular Snipdeck window. It may cover the Panel.
    Other,
}

/// Something the host (the window and the process) must do. The controller decides, the host
/// acts: nothing here touches a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Show the Panel without taking focus.
    ShowPanel,
    /// Open the Panel's quick shortcut sheet (the Panel menu's Keyboard shortcuts, Ctrl+/).
    ShowShortcutSheet,
    /// Put the shown Panel in front of the Main window, which just took the focus, without
    /// activating it (an unpinned Panel; a pinned one is topmost already).
    RaisePanel,
    /// Open the Panel's Symbols tab (after a `ShowPanel`; the palette's "Symbols").
    ShowSymbols,
    /// Open the Panel's Colours tab (after a `ShowPanel`; "Open in Colours", a colour picked from the screen).
    ShowColours,
    /// The Colours tab steps aside so the list under it shows.
    HideColours,
    /// "Export" in the palette menu: the host asks where to save this file of the shown palette
    /// (with no borrow of the controller held), then calls `finish_icon_save`.
    SavePalette(snipdeck_colour::PaletteFile),
    /// The eyedropper starts: the Main window, when it is on screen, steps aside too (it would
    /// be in the screenshot) and is remembered.
    HideMainForEyedropper,
    /// The eyedropper ended: the Main window comes back if it was hidden for the pick.
    RestoreMainAfterEyedropper,
    /// Hide the Panel.
    HidePanel,
    /// Move the Panel's window so that its top-left is here (physical pixels); its size
    /// stays. A drag step: the app moves the window itself.
    MoveWindow(i32, i32),
    /// Show the Main window, creating it the first time (the tray's "Open Snipdeck").
    OpenMainWindow,
    /// Switch the global hotkeys off (`true`) or back on (`false`), per the settings.
    SetHotkeysPaused(bool),
    /// Exit the app.
    Quit,
    /// Open the Settings window, creating it the first time (the Panel menu's "Settings").
    OpenSettings,
    /// Start a new snippet. The Panel's binding opens the item editor on it
    /// ([`Controller::open_new_item`](crate::controller::Controller::open_new_item)); the host has nothing more to do.
    NewItem,
    /// Show the Main window with the command palette open (the Panel's "Commands…" and Ctrl+K).
    OpenCommands,
    /// Open a help page (not built yet: the host logs it).
    OpenHelp(HelpTopic),
    /// Show the list editor the controller just opened, even if the Main window never was
    /// (the Panel's list menu and tab double-click).
    OpenListEditor,
    /// Open the item editor on an item. The Panel's binding does it
    /// ([`Controller::open_item_editor`](crate::controller::Controller::open_item_editor)); the host has nothing more to do.
    EditItem(ItemId),
    /// Open the item editor on an item with "More options" open and the keyboard in "New tag"
    /// (the Panel's Tags choice, "New tag…").
    EditItemTag(ItemId),
    /// Open the item editor with "More options" open and the keyboard in "Title" (the Panel's
    /// "Rename" row).
    EditItemTitle(ItemId),
    /// Start the OS resize of the Panel from an edge or corner.
    ResizeWindow(Edge),
    /// Move and size the Panel to this frame (a stored place restored, or a frame clamped).
    PlaceWindow(Rect),
    /// Show the window that asks for the master password (a locked sensitive item was needed).
    OpenUnlock,
    /// Open the optional Support Snipdeck page in the browser.
    OpenSupport,
    /// An Undo outside Settings put section `.0` back: apply what needs the machine.
    SettingsRestored(i32),
    /// Settings at "Backups and your data", where a backup is restored.
    OpenBackups,
    /// Show the data folder in the file manager.
    OpenDataFolder,
    /// Open Settings and start one of its backup actions (the palette's Import, Export, Back up).
    SettingsAction(SettingsAction),
}

/// What closing the Panel or the Main window comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closing {
    /// The window goes and the app goes on.
    Hide,
    /// The window stays: an open editor came to the front.
    Stay,
    /// The app ends.
    Quit,
}

/// What the palette asks Settings to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    /// Show the import sources.
    Import,
    /// Export the library to a folder.
    Export,
    /// Make a backup now.
    BackUp,
}

/// How far a toast is through its life (the Slint `ToastPhase`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastPhase {
    /// Fading in.
    Enter,
    /// Settled.
    Hold,
    /// Fading out.
    Exit,
}

/// The paste stack strip of the Panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StackView {
    /// How many items are marked.
    pub count: usize,
    /// Something has been pasted from the stack: the bar then offers "End stack" and marking more
    /// is refused (the order is fixed once it walks).
    pub running: bool,
    /// How many have been pasted so far (the index of the next one).
    pub position: usize,
    /// The title of the item Paste next pastes next (empty when it has no title).
    pub next_title: String,
    /// The marked items, in the order they will be pasted.
    pub items: Vec<ItemId>,
    /// The Paste next chord as the user set it (trimmed), which pastes the next item into the app
    /// in use; empty when that shortcut is switched off.
    pub chord: String,
    /// The chord is set but its registration failed (taken by another program, unusable): it does
    /// nothing until another one is chosen in Settings.
    pub chord_failed: bool,
    /// The Paste previous and Paste from the first chords (trimmed; empty = none), for the
    /// tooltips of the bar's Back and Restart.
    pub back_chord: String,
    /// See [`back_chord`](Self::back_chord).
    pub restart_chord: String,
}

/// The toast on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per button the toast can show"
)]
pub struct ToastView {
    /// Changes with every new toast, so the host can tell a new one from a redraw.
    pub seq: u64,
    /// Style.
    pub kind: ToastKind,
    /// What it says, before wording.
    pub message: ToastMessage,
    /// Where it is in its life.
    pub phase: ToastPhase,
    /// It carries an Undo button ([`Controller::main_undo`](crate::controller::Controller::main_undo)).
    pub undo: bool,
    /// It carries an Edit button ([`Controller::toast_edit`](crate::controller::Controller::toast_edit)).
    pub edit: bool,
    /// It carries an "Open log" button ([`Controller::toast_action`](crate::controller::Controller::toast_action)).
    pub open_log: bool,
    /// It answers something done outside Snipdeck's windows (a paste into another app, the
    /// capture hotkey pressed in one, Explorer's menu). That app is in front, so the toast
    /// window shows it even while the Main window or Settings is open behind it.
    pub outside: bool,
}

/// The Picker window's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerView {
    /// The results, best first.
    pub rows: Vec<picker::Entry>,
    /// The sensitive row held revealed (Space held on it), as an index into `rows`.
    pub revealed: Option<usize>,
    /// What the search covers.
    pub scope: Scope,
    /// The results were cut at the limit.
    pub more: bool,
    /// The tag the tag scope covers (empty until one is chosen).
    pub tag: String,
    /// The search text.
    pub query: String,
    /// The keyboard-selected row.
    pub selected: usize,
    /// Where Enter goes ("Paste" or "Copy" in the window's footer).
    pub footer: Footer,
    /// The preview pane of the selected row, while it is open.
    pub detail: Option<PickerDetail>,
}

/// What the Picker's preview pane shows (F3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerDetail {
    /// The item's text, cut at `PICKER_DETAIL_CHARS` characters with a `…`; empty for a sensitive item
    /// and for one without text.
    pub text: String,
    /// The item is sensitive: the pane shows a mask, never the text.
    pub hidden: bool,
}

/// The most characters of an item the preview pane reads.
pub const PICKER_DETAIL_CHARS: usize = 1500;

/// The template fill form's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FillView {
    /// Changes with every form that opens, so the window resets its fields for a new one and
    /// keeps what the user typed while the same form stays up.
    pub seq: u64,
    /// Changes when the form is asked for again while it is open: the window comes to the front
    /// as it is.
    pub raised: u64,
    /// The template item's name.
    pub title: String,
    /// One per prompt.
    pub fields: Vec<fill::Field>,
    /// The date format as letters in this user's order (`DD.MM.YYYY`), for date fields.
    pub date_hint: String,
    /// What the month grid of a date field needs: the words, the first day of the week and today.
    pub calendar: CalendarView,
    /// Per field: the day it holds, for a date field with a real day typed in.
    pub dates: Vec<Option<(i32, i32, i32)>>,
    /// The fields "Use last answers" would fill, with the answers.
    pub last_answers: Vec<(usize, String)>,
    /// The text as it would be pasted now; empty while `masked`.
    pub preview: String,
    /// The template item is sensitive: the preview would show its secret text, so it is left
    /// out and the window draws a mask instead.
    pub masked: bool,
}

/// The month grid's words and today, in the language and week of the user's locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarView {
    /// The twelve month names, January first.
    pub months: Vec<String>,
    /// The seven short weekday names, Monday first.
    pub weekdays: Vec<String>,
    /// The week starts on Sunday.
    pub week_starts_sunday: bool,
    /// Today as (year, month, day) in the user's time zone.
    pub today: (i32, i32, i32),
}

/// A filled-in form, ready to be used: see [`Controller::take_fill`](crate::controller::Controller::take_fill).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FillSubmission {
    pub(super) item: ItemId,
    pub(super) mode: UseMode,
    pub(super) answers: BTreeMap<String, String>,
    pub(super) transform: Option<snipdeck_core::template::transform::Transform>,
    /// The Target's selection, read before the form opened.
    pub(super) selection: Option<String>,
    /// A typed trigger to erase with the paste, once the form is confirmed.
    pub(super) erase: Option<FillErase>,
}

/// A typed trigger waiting for its fill form: how many characters to erase, and the app they were
/// typed into (the paste only goes there).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FillErase {
    pub(super) chars: usize,
    pub(super) mark: Option<TextMark>,
    pub(super) app: Option<String>,
    pub(super) window: usize,
    pub(super) retype: crate::usecase::Retype,
}

/// How a use ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UseResult {
    /// It happened (pasted or copied) and was counted.
    Done(UseOutcome),
    /// The template needs answers first: the fill form is open, see [`Controller::fill`](crate::controller::Controller::fill).
    NeedsAnswers,
    /// It did not happen; a toast says why.
    Failed,
    /// It was called off before any key went out (the user typed on, or changed window): nothing
    /// was sent or counted, and no toast.
    Cancelled,
    /// A paste is still putting the clipboard back, so this use waits for its end and starts on
    /// the timer tick that ends it (never sleeping on the UI thread). It will toast when it ran.
    Queued(UseMode),
}

/// What the Picker, the fill form and the toast windows read from the controller: their own
/// content and the look, without building the Panel's whole [`View`].
#[derive(Debug, Clone, PartialEq)]
pub struct SideView {
    /// The Picker, if open.
    pub picker: Option<PickerView>,
    /// The template fill form, if open.
    pub fill: Option<FillView>,
    /// The toast, if one is showing.
    pub toast: Option<ToastView>,
    /// What a paste would do now.
    pub footer: Footer,
    /// Dark theme.
    pub dark: bool,
    /// The high-contrast colours while a Windows high-contrast theme is on.
    pub high_contrast: Option<HighContrast>,
    /// The user's accent, when it is not the built-in blue.
    pub accent: Option<Accent>,
    /// Animations are off.
    pub reduced_motion: bool,
}

/// Everything the Panel window shows, as plain data.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one field per thing the window shows; they are independent flags, not a state"
)]
pub struct View {
    /// The preview over the Panel (Space on a row), while it is open.
    pub viewer: Option<ViewerView>,
    /// The board's name.
    pub board_name: String,
    /// The board's icon and colour, shown before its name (both `None` for a plain board).
    pub board_look: (
        Option<snipdeck_core::ListIcon>,
        Option<snipdeck_core::Colour>,
    ),
    /// The list tabs.
    pub tabs: Vec<Tab>,
    /// The active tab (0 when the board has no lists).
    pub current_tab: usize,
    /// The pinned strip.
    pub pinned: Vec<Row>,
    /// The item rows. A revealed sensitive row carries its real text in `preview`.
    pub rows: std::rc::Rc<Vec<Row>>,
    /// The index in `rows` of the sensitive row held revealed.
    pub revealed: Option<usize>,
    /// The search text.
    pub query: String,
    /// The keyboard-selected row.
    pub selected: usize,
    /// Where a click goes. The window derives its "Paste ↵" / "Copy ↵" label from it.
    pub footer: Footer,
    /// What a click does.
    pub use_label: UseLabel,
    /// Whether a drag can rearrange the rows (manual order, no search).
    pub rows_reorderable: bool,
    /// Keep on top (the pin button's state).
    pub on_top: bool,
    /// Whether the window is topmost now: pinned (or docked), and no Snipdeck window other than
    /// Main (Settings, an editor, Help, a dialog) is the active one. Such a window may cover the
    /// Panel; the Panel goes back to the top when the focus returns to Main or another app.
    pub topmost: bool,
    /// Which Snipdeck window has the focus: the host puts a Panel that steps down from topmost
    /// above Main, or behind any other active window.
    pub own_focus: OwnFocus,
    /// Only the dock's handle shows (the window is a thin strip, see [`crate::dock`]).
    pub dock_collapsed: bool,
    /// The handle runs up and down (the Panel is docked to the left or right edge).
    pub dock_vertical: bool,
    /// The edge the Panel is docked to (the kebab offers to undock it; the dock grips follow it).
    pub dock_edge: Option<DockEdge>,
    /// The arrow keys move or size the floating Panel (the Window menu's Move and Size).
    pub frame_mode: Option<super::FrameMode>,
    /// A side dock takes the whole edge: its ends do not resize and it does not slide.
    pub dock_full_edge: bool,
    /// The Panel is being dragged by its header.
    pub dragging: bool,
    /// The edge the kebab's "Dock" row would dock a floating Panel to (`None` while docked or
    /// before the monitor is known): the row names it.
    pub dock_target: Option<DockEdge>,
    /// The edge a drag under way would dock to if released now; the Panel marks that edge.
    pub dock_preview: Option<DockEdge>,
    /// Dark theme: the `theme` setting, or Windows' app mode when it is `system`.
    pub dark: bool,
    /// The high-contrast colours while a Windows high-contrast theme is on (it overrides the
    /// theme setting), else `None`.
    pub high_contrast: Option<HighContrast>,
    /// The user's accent, when it is not the built-in blue.
    pub accent: Option<Accent>,
    /// The paste stack, while items are marked or it runs.
    pub stack: Option<StackView>,
    /// The one-time hint the Panel shows (a line above the list), if any.
    pub hint: Option<crate::hints::Hint>,
    /// Animations are off: the `reduce_motion` setting, or Windows' "Animation effects" off.
    pub reduced_motion: bool,
    /// The toast, if one is showing.
    pub toast: Option<ToastView>,
    /// What the Undo and Redo buttons would do.
    pub history: super::HistoryView,
    /// The board menu's entries while it is open.
    pub board_menu: Option<Vec<super::BoardMenuEntry>>,
    /// The kebab menu's rows while it is open ([`APP_MENU`](crate::controller::APP_MENU)).
    pub app_menu: Option<Vec<AppMenuEntry>>,
    /// The group of the kebab menu that is open (the other groups show only their head).
    pub app_menu_group: Option<super::AppGroup>,
    /// The context menu of a card or pinned chip while it is open.
    pub item_menu: Option<Vec<ItemMenuEntry>>,
    /// The context menu of a Symbols cell while it is open.
    pub symbol_menu: Option<Vec<super::SymbolMenuEntry>>,
    /// The item menu's Move or Colour choice while it is open (it takes the menu's place).
    pub choose_menu: Option<ChooseMenu>,
    /// How many rows the multi-selection holds (the bulk bar shows from one).
    pub marked_count: usize,
    /// The shown list's colours when it is a palette (the swatch strip), in the list's order.
    pub palette: Vec<PaletteSwatchView>,
    /// After a delete in Delete mode: the shown row whose delete button takes the keyboard focus
    /// (`None`: the list), and a count that goes up with each delete.
    pub focus_row: Option<usize>,
    /// See `focus_row`.
    pub focus_seq: u64,
    /// The header row to open for rename (a group just made).
    pub rename_row: Option<usize>,
    /// See `rename_row`.
    pub rename_seq: u64,
    /// The header's Select mode is on (rows show a checkbox).
    pub select_mode: bool,
    /// The header's Delete mode is on (rows show a delete button).
    pub delete_mode: bool,
    /// The rows show their 1 to 9 numbers (the `show_numbers` setting).
    pub show_numbers: bool,
    /// The Symbols tab is offered (the `show_symbols_tab` setting).
    pub symbols_available: bool,
    /// The Colours tab is offered (the `show_colours_tab` setting).
    pub colours_available: bool,
    /// The Panel's layout (Settings > Panel > Layout).
    pub layout: crate::settings::PanelLayout,
    /// The search field is always shown (Settings > Panel > Search field).
    pub search_always: bool,
    /// The lists are chosen from a menu, not a tab row (Settings > Panel > Lists).
    pub lists_in_menu: bool,
    /// The Panel's "Clicking an item": 0 a click uses, 1 a double click uses, 2 a click pastes.
    pub click_mode: i32,
    /// The context menu of a list tab while it is open ([`LIST_MENU`](crate::controller::LIST_MENU)).
    pub list_menu: Option<Vec<ListMenuEntry>>,
    /// The sort of the list the list menu is open on (its "Sort by" row is checked).
    pub list_menu_sort: snipdeck_core::Sort,
    /// The list the list menu is open on holds a colour (its "Copy as CSS variables" row is on).
    pub list_menu_css: bool,
    /// The list menu is of the shown palette: its "Palette actions…" row is on.
    pub list_menu_palette: bool,
    /// The shown list sorts itself and no search runs: moves are refused but offer manual order.
    pub reorder_offer: bool,
    /// "Pause shortcuts" is on (its menu row is checked).
    pub hotkeys_paused: bool,
    /// The master password lock: `None` without a password, else whether sensitive items are
    /// locked now. Drives the kebab's "Lock now" row and the header's lock mark.
    pub library_lock: Option<bool>,
    /// The Picker, while it is open.
    pub picker: Option<PickerView>,
    /// The template fill form, while it is open.
    pub fill: Option<FillView>,
    /// The Recent inbox (clock tab), while it is on in the settings.
    pub recent: Option<crate::recent::RecentView>,
    /// The first-run question "Keep a Recent list of what you copy?" is due: unanswered, and
    /// the welcome tour is not running. Nothing is kept until the answer is Yes.
    pub recent_question: bool,
    /// The Recent limits in the settings, for the question's wording.
    pub recent_max_entries: u32,
    /// How many days Recent keeps an entry.
    pub recent_days: u32,
}

/// One square of a palette's swatch strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteSwatchView {
    /// The colour as red, green, blue, alpha.
    pub colour: [u8; 4],
    /// What resting on the square says: the item's title and the colour's hex.
    pub tip: String,
}

/// What a row of the Move or Colour choice says, before wording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChooseLabel {
    /// Move up (`down` false) or Move down in the shown list, at the top of the Panel's "Move to…"
    /// (blind test 2 H13: as top-level rows they pushed "Move to Trash" below the menu's fold).
    /// `enabled`: the list is in manual order, no search runs and the item is not at that end.
    Order {
        /// Move down rather than up.
        down: bool,
        /// The move can be made.
        enabled: bool,
    },
    /// A list, by name.
    List(String),
    /// A colour label, or `None` for "No label".
    Colour(Option<snipdeck_core::Colour>),
    /// A "Paste as..." choice.
    Transform(snipdeck_core::template::transform::Transform),
    /// A "Paste as..." choice of a colour item: the format and the colour written in it (the
    /// window words the format; `Name` is translated there).
    ColourFormat(snipdeck_colour::Format, String),
    /// A tag, by its path (`work/invoices`).
    Tag(String),
    /// The Tags choice's last row: "New tag…".
    NewTag,
    /// The palette menu's "Copy all as …" rows.
    PaletteCopy(snipdeck_colour::PaletteCopy),
    /// The palette menu's "Export …" rows.
    PaletteFile(snipdeck_colour::PaletteFile),
    /// The palette menu's "Contrast grid" row.
    PaletteGrid,
    /// The palette menu's "Shades of a colour…" row (opens the list of its colours).
    PaletteShades,
    /// A colour of the "Shades of a colour…" list: its title and hex, as the strip's tip says them.
    PaletteColour(String),
}

/// One row of the Move or Colour choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChooseEntry {
    /// The words.
    pub label: ChooseLabel,
    /// Every target already has it (the row is checked).
    pub checked: bool,
}

/// The item menu's second level: where to move the targets, or which colour to give them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChooseMenu {
    /// The rows, in order.
    pub entries: Vec<ChooseEntry>,
}
