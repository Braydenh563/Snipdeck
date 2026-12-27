//! The controller: everything the Panel does that is not drawing. It owns the library, the
//! [`PanelModel`], the settings, the clock and the platform services, and turns gestures
//! (a row activated, a digit pressed, a hotkey, the Target changing) into model changes, uses
//! and toasts. It knows nothing about Slint: `binding` copies a [`View`] into the window and
//! wires the window's callbacks to the methods here, so nearly all behaviour is tested without
//! a window.

use std::time::Duration;

use snipdeck_core::{ItemId, ListId, Timestamp, template::TimeZone};
use snipdeck_platform::{
    pipeline::{Clipboard, Keyboard, Timing},
    system_look::SystemLook,
    tray::TrayEvent,
};

mod archive_ctl;
mod colour_ctl;
mod colour_main;
mod commands_ctl;
mod create_ctl;
mod dock_ctl;
mod editor_ctl;
mod eyedrop_ctl;
mod grab_ctl;
mod group_ctl;
mod hint_ctl;
mod history_ctl;
#[cfg(test)]
mod item_menu;
mod library;
mod lock_ctl;
mod main_ctl;
mod off_ui_ctl;
mod onboarding_ctl;
mod palette_ctl;
mod panel;
mod panel_ctl;
mod panel_select;
mod recent_ctl;
mod screen_clip_ctl;
mod settings_ctl;
pub use eyedrop_ctl::Wake as EyedropWake;
mod symbol_ctl;
#[cfg(test)]
mod tests;
mod toast_ctl;
mod trigger_ctl;
mod use_ctl;
mod views;

pub use archive_ctl::{ArchiveEnd, Begun, spawn as spawn_archive};
pub use colour_ctl::{ColourView, SaveList, SaveTarget};
pub use colour_main::{ColourBlock, colour_formats};
pub use create_ctl::DropRun;
pub use editor_ctl::{QuickTake, QuickText};
pub use history_ctl::HistoryView;
pub use library::Library;
pub use lock_ctl::{LeftOut, LeftOutWhy, MasterProblem, MasterState, QuitQuestion};
pub use main_ctl::boards::{BoardRow, ListContents};
pub use main_ctl::detail::ViewerView;
pub use main_ctl::list_manager::ListRow;
pub use main_ctl::{
    BoardMenuEntry, Confirm, FilterChip, MainAction, MainScreen, TagChoice, TagRenameError,
};
pub use panel::{
    APP_MENU, AppGroup, AppMenuEntry, FrameMode, HelpTopic, ItemMenuEntry, LIST_MENU, ListMenuEntry,
};
pub use panel_ctl::{ClickAction, ClickKind, click_action};
pub use settings_ctl::{ImportKind, ImportPreview, ImportProblem, ImportSource};
pub use symbol_ctl::{IconExport, IconSave, SaveOutcome, SymbolChoice, SymbolMenuEntry};
pub use trigger_ctl::{HintOutcome, SkipReason, TypedOutcome};
pub use views::{
    CalendarView, ChooseEntry, ChooseLabel, ChooseMenu, Closing, Effect, FillSubmission, FillView,
    OwnFocus, PaletteSwatchView, PickerDetail, PickerView, SettingsAction, SideView, StackView,
    ToastPhase, ToastView, UseResult, View,
};

/// The board and list the Panel opens on: the list saved in the settings (`saved`, an id text)
/// with its board, or nothing when there is none or it is gone (the first list then).
fn start_view<S: snipdeck_store::ListRepo>(
    store: &S,
    saved: &str,
) -> (Option<snipdeck_core::BoardId>, Option<ListId>) {
    saved
        .parse::<ListId>()
        .ok()
        .and_then(|id| store.list(id).ok())
        .map_or((None, None), |l| (Some(l.board_id), Some(l.id)))
}

use crate::{
    accent::Accent,
    dock::DockState,
    fill::FillModel,
    frame::Monitor,
    host::{ClipboardText, Clock, TargetSource},
    main_window::{MainModel, ViewMode},
    panel::PanelModel,
    paste_next::PasteQueue,
    picker::PickerModel,
    settings::{DockEdge, HotkeyAction, Settings, Theme, TrayClick},
    settings_store::SettingsSaver,
    toast::{Toast, ToastKind, ToastMessage},
    usecase::{self},
};

/// How long the Target gets to take the focus back before keys are injected (the M2 spike's
/// 50 ms; Windows restores the focused control asynchronously).
pub const REFOCUS_WAIT: Duration = Duration::from_millis(50);
/// How long a Target that was brought forward gets to arrive, past [`REFOCUS_WAIT`]: Windows
/// answers the switch before it has happened. A window not in front by then gets no keys.
pub const FRONT_WAIT: Duration = Duration::from_millis(250);
/// How often the foreground is looked at meanwhile.
const FRONT_LOOK: Duration = Duration::from_millis(10);
/// How often [`Controller::paste_tick`] looks at a paste that is waiting for its target.
pub const PASTE_TICK: Duration = snipdeck_platform::pipeline::POLL_INTERVAL;
/// A foreground change this soon after the Panel was shown does not hide it: showing the Panel
/// (a hotkey, the tray) can itself move the foreground around while Windows settles.
pub const BLUR_GRACE: Duration = Duration::from_millis(400);
/// How long a docked Panel the hotkey opened counts as having the keyboard before Windows says
/// so: a second press this soon puts it away. Longer than an activation takes, short enough that
/// a refused one does not turn the next press around.
pub const KEYS_GRACE: Duration = Duration::from_secs(1);
/// A toast fades in for this long (`Motion.quick`) before it counts as settled.
pub const TOAST_ENTER: Duration = Duration::from_millis(120);
/// A settled toast stays this long (`Toast.hold-duration`, DESIGN.md §4).
pub const TOAST_HOLD: Duration = Duration::from_millis(2500);
/// A settled error toast stays this long (WCAG 2.2.1: a message the user must read and act on
/// is not gone after 2.5 s; hover and focus extend it further).
pub const TOAST_ERROR_HOLD: Duration = Duration::from_secs(10);
/// An undoable toast (a delete) settles for this long, so that it is on screen for 5 s with its
/// fade-in (SPEC §5.7a).
pub const TOAST_UNDO_HOLD: Duration = Duration::from_millis(4880);
/// A toast whose text is long stays at least this long plus [`TOAST_READ_PER_CHAR`] for each character of it
/// (WCAG 2.2.1: about 17 characters a second, and a second to take it in), at most [`TOAST_READ_MAX`].
pub const TOAST_READ_BASE: Duration = Duration::from_secs(1);
/// The reading time of one character of a toast, see [`TOAST_READ_BASE`].
pub const TOAST_READ_PER_CHAR: Duration = Duration::from_millis(60);
/// The longest a toast is held for the length of its text.
pub const TOAST_READ_MAX: Duration = Duration::from_secs(20);
/// An error toast is not replaced by a plain message for this long (the message waits its turn; the error is
/// kept in the history for good).
pub const TOAST_ERROR_GUARD: Duration = Duration::from_secs(4);
/// How many toasts the message history keeps.
pub const TOAST_HISTORY: usize = 10;
/// A hovered toast looks again after this long to see whether the pointer has left.
pub const TOAST_HOVER_RECHECK: Duration = Duration::from_millis(500);
/// A toast is held for at most this many rechecks (a minute), so a missed pointer-leave (its
/// window hid under the pointer) cannot keep it on screen for good.
pub const TOAST_HOVER_RECHECKS: u32 = 120;
/// A toast fades out for this long (`Motion.fade`) before it is gone.
pub const TOAST_EXIT: Duration = Duration::from_millis(90);

/// The platform services a use needs (the traits of `snipdeck_platform::pipeline`).
#[derive(Debug)]
pub struct Services<C, K, T> {
    /// The clipboard.
    pub clipboard: C,
    /// The keyboard.
    pub keyboard: K,
    /// The clock the paste sequence sleeps on.
    pub timing: T,
}

/// What [`Controller::home_list_id`] knows about the colour home list.
#[derive(Clone, Copy)]
enum HomeCache {
    /// Not looked up since the library last changed.
    Unknown,
    /// Looked up: the list, or `None` when there is none.
    Known(Option<ListId>),
}

/// A keyed hash of a clipboard text: enough to tell whether the clipboard still holds it,
/// without keeping the text itself.
#[derive(Debug, Clone)]
pub(crate) struct ClipboardDigest {
    state: std::hash::RandomState,
    hash: u64,
}

impl ClipboardDigest {
    pub(crate) fn of(text: &str) -> Self {
        let state = std::hash::RandomState::new();
        let hash = std::hash::BuildHasher::hash_one(&state, text);
        Self { state, hash }
    }

    pub(crate) fn matches(&self, text: &str) -> bool {
        std::hash::BuildHasher::hash_one(&self.state, text) == self.hash
    }
}

/// A clear of a sensitive item's clipboard content that is waiting for its time.
#[derive(Debug, Clone)]
struct PendingClear {
    due: Timestamp,
    /// The copied text, when the item had one: cleared only if the clipboard still holds it.
    digest: Option<ClipboardDigest>,
    /// The clipboard sequence number right after our write. Covers every format (HTML, images,
    /// files): the clipboard is emptied only if nothing has changed it since.
    sequence: Option<u32>,
    /// How many times the clear has been tried and found the clipboard busy (A6).
    attempts: u8,
}

/// A clear that finds the clipboard busy is tried again after this long ...
pub const CLIPBOARD_CLEAR_RETRY: Duration = Duration::from_millis(500);
/// ... at most this many times, so a clipboard that stays busy cannot keep a timer alive.
pub const CLIPBOARD_CLEAR_ATTEMPTS: u8 = 6;

/// What pressing Undo on the toast `seq` brings back from the Trash.
#[derive(Debug, Clone)]
struct Undo {
    seq: u64,
    /// The history step the toast's button takes back.
    step: u64,
    /// The toast reports a new item (saved or quick-added): its Edit button opens it in the
    /// editor.
    adds: Option<ItemId>,
}

struct ActiveToast {
    toast: Toast,
    phase: ToastPhase,
    seq: u64,
    /// The pointer is on the toast (or the Undo button has focus): its hold does not end.
    hovered: bool,
    /// How many times the hold has been extended for `hovered`, at most [`TOAST_HOVER_RECHECKS`].
    extended: u32,
    /// The length of the words on screen, in characters; sets how long the toast is held.
    chars: usize,
    /// An error toast in its first seconds: a plain message that arrives waits (`pending_toast`).
    guard: bool,
    /// See [`ToastView::outside`].
    outside: bool,
}

/// The saved colours the strip shows (capped) and the count of every colour in the home list.
type SavedColours = (Vec<(ItemId, snipdeck_colour::Rgba8)>, usize);

/// The Panel's brain. See the module documentation.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent UI states, not a hidden state machine"
)]
pub struct Controller<S, C: Clipboard, K, T> {
    store: S,
    services: Services<C, K, T>,
    target: Box<dyn TargetSource>,
    clock: Box<dyn Clock>,
    /// The zone `{date}` and `{time}` show; the system's, except in tests.
    tz: TimeZone,
    /// A sensitive item's text left on the clipboard by a copy, and when to take it off again
    /// (if the clipboard still holds exactly that text). Only a keyed hash of the text is kept,
    /// so the secret does not sit in memory for the wait.
    /// Mostly one: a second only while the clipboard cannot be read, and which of the two copies
    /// is on it is not known.
    clipboard_clears: Vec<PendingClear>,
    /// A paste whose key is out and whose tail (the target asking for the clipboard, the settle
    /// time, the restore) is polled by [`Controller::paste_tick`], never slept through on the UI
    /// thread (PANEL-13).
    paste: Option<use_ctl::PendingPaste<C>>,
    /// A timer chain is polling [`Self::paste`] (one chain, however many windows are bound).
    paste_timer: bool,
    /// The capture hotkey's selection grab, polled on the paste timer chain.
    grab: Option<grab_ctl::PendingGrab<C>>,
    /// Until when (the timing clock) the Recent gate stays shut after a grab got no answer: a slow
    /// Target may still copy.
    grab_grace: Option<Duration>,
    /// A tick of the timer chain finished a paste or a grab (something the windows show changed): the host
    /// redraws then, not only when the whole chain has ended.
    tick_changed: bool,
    /// A use that came while a paste was still restoring the clipboard: it starts on the tick that
    /// ends that paste (one slot; a further use waits as it always did).
    next_use: Option<use_ctl::QueuedUse>,
    /// Told when a paste starts waiting, from whichever entry point started it (the Panel, the
    /// Picker, a typed trigger), so the host arms the polling timer without waiting for a redraw.
    on_paste_waiting: Option<std::rc::Rc<dyn Fn()>>,
    /// Runs a [`Job`](crate::off_ui::Job) on a worker ([`off_ui`](Self::off_ui)).
    runner: Option<std::rc::Rc<dyn Fn(crate::off_ui::Job)>>,
    /// The sensitive Files items used, oldest first: their decrypted files wait in the temp folder
    /// until their time, the lock or the quit deletes them.
    secret_files: Vec<use_ctl::SecretFiles>,
    /// A background deletion of those files was started (the lock): the quit waits for it.
    secret_files_deleting: bool,
    /// The global hotkeys the last registration could not set up, for the Settings rows.
    hotkey_problems: Vec<crate::host::HotkeyProblem>,
    model: PanelModel,
    /// The search index shared by the Panel and the Picker, rebuilt only after a write.
    index_cache: crate::index_cache::IndexCache,
    settings: Settings,
    /// The section and the settings a Reset replaced, for the toast's Undo (audit 4 M7).
    settings_reset_undo: Option<(i32, Settings)>,
    /// The start-up entry's writes (see [`StartUpWrite`](settings_ctl::StartUpWrite)).
    pub(crate) start_up: settings_ctl::StartUpWrite,
    /// The marks and the place in the walk a Clear dropped, for the toast's Undo (audit 5 M11).
    stack_undo: Option<use_ctl::ClearedStack>,
    /// The recently used colours a Clear dropped, for the toast's Undo (owner playtest 2026-12-20, #17).
    colour_recents_undo: Option<Vec<snipdeck_colour::RecentColour>>,
    visible: bool,
    /// When the Panel was last shown (or created): the start of [`BLUR_GRACE`].
    shown_at: Timestamp,
    on_top: bool,
    /// Which regular Snipdeck window (not the Panel) holds the focus, if any.
    own_focus: OwnFocus,
    /// The last hide of the Panel was a blur-hide (focus went elsewhere), not a gesture to close it.
    blur_hide: bool,
    toast: Option<ActiveToast>,
    toast_seq: u64,
    /// Toasts waiting for the one on screen to go (`queue_toast`), in the order they came.
    toast_queue: std::collections::VecDeque<Toast>,
    /// A plain toast that arrived while a guarded error was on screen: it shows when the guard ends.
    pending_toast: Option<(Toast, bool)>,
    /// The action being handled was started outside Snipdeck's windows (the capture hotkey in
    /// another app, Explorer's menu): its toasts are [`ToastView::outside`].
    outside: bool,
    /// The last toasts shown, oldest first (the Help menu's "Recent messages").
    toast_history: std::collections::VecDeque<Toast>,
    /// The Picker, while it is open.
    picker: Option<PickerModel>,
    /// The scope the Picker was left on; the next summon starts there.
    picker_scope: crate::picker::Scope,
    /// The Picker's preview pane is open (F3); it stays as the user left it.
    picker_detail: bool,
    /// The tag the Picker's tag scope covered last, so it opens on it again.
    picker_tag: Option<snipdeck_core::TagId>,
    /// The template fill form, while it is open.
    fill: Option<FillModel>,
    fill_seq: u64,
    /// Counts the times the open form was asked for again (see [`FillView::raised`]).
    fill_raised: u64,
    /// Reading `{selection}` could not put the user's clipboard back: said after the use's own
    /// toast.
    clipboard_lost: bool,
    /// A typed trigger to erase once the fill form is confirmed.
    fill_erase: Option<views::FillErase>,
    /// The answers of the last few forms, for "Use last answers".
    last_answers: crate::last_answers::LastAnswers,
    /// The text selected in the Target, read before a fill form took the focus, for the use
    /// that follows the form (`{selection}`).
    selection_for_use: Option<String>,
    /// Where "paste next" is in its run.
    queue: PasteQueue,
    /// The items marked for a paste stack, in marking order.
    stack: Vec<ItemId>,
    /// What left the stack because it was deleted: an Undo of the delete puts it back.
    stack_lost: Vec<use_ctl::LostMark>,
    /// The one-time hint on screen, if any.
    hints: crate::hints::Hints,
    /// Whether the Main window can be seen: a hint is offered to it only then (see `set_main_on_screen`).
    main_on_screen: bool,
    /// The arrow keys move or size the floating Panel (the Window menu's Move and Size).
    frame_keys: Option<panel::FrameKeys>,
    /// Which of the Panel's two menus is open (never both).
    menu: PanelMenu,
    /// The symbol the open [`PanelMenu::Symbol`] is about.
    symbol_menu: Option<snipdeck_symbols::SymbolId>,
    /// What the open item menu, or its Move / Colour choice, acts on: the marked rows when the menu was
    /// opened on one of them, else the one row.
    menu_targets: Vec<ItemId>,
    /// The colours the open Colour choice lists, as last shown: a click resolves against what was on
    /// screen, not against the library as it is by then.
    shown_colours: std::cell::RefCell<Vec<snipdeck_core::Colour>>,
    /// The item menu a second level (Move to, Colour, Tags, Paste as) was opened from: Left and Esc go back to it.
    menu_parent: Option<(PanelMenu, ItemId)>,
    /// The header's Select mode is on: a click on a row marks it (the bulk bar acts on the marks).
    select_mode: bool,
    /// The header's Delete mode is on: each row has a delete button.
    delete_mode: bool,
    /// The list Delete mode began in (its "Deleted · Undo" rows live in the model).
    delete_list: Option<ListId>,
    /// After a delete in Delete mode: the shown row whose delete button takes the focus (`None`:
    /// the list), and a count that goes up with each delete.
    focus_row: Option<usize>,
    focus_seq: u64,
    /// The header row that should start its inline rename (a group just made), and a counter
    /// that tells the window it is a new request.
    rename_panel: group_ctl::Rename,
    /// The same for the Main window: each window has its own editor.
    rename_main: group_ctl::Rename,
    /// What a new group is called until the user renames it (the window's translated word).
    group_name: String,
    /// The Main window's state.
    main: MainModel,
    /// What the Main window's delete question is about.
    main_asked: Option<main_ctl::Asked>,
    /// The list or board editor, while one is open.
    editor: Option<main_ctl::EditorSlot>,
    editor_seq: u64,
    /// The group the *Move to list* chooser was opened for and the groups nested in it, parents first: they are made
    /// again, with their names, folds and colours, in the list the items land in. Empty: no group.
    group_move: Vec<snipdeck_store::GroupRun>,
    /// What the Main window's "Nest under…" chooser offers while it is open.
    nest: Option<group_ctl::NestChooser>,
    /// What the Main window's "Move to board…" chooser offers while it is open: the list and the boards it can go to.
    list_board: Option<(snipdeck_core::ListId, Vec<snipdeck_core::BoardId>)>,
    /// List and board editors closed with the window that opened them: what was typed in each,
    /// for the next time it opens (this app session only).
    parked_editors: Vec<(main_ctl::EditorTarget, crate::main_window::EditorView)>,
    /// The Manage boards window is wanted on screen.
    boards_manager: bool,
    /// The Manage lists window is wanted on screen.
    lists_manager: bool,
    /// Decoded thumbnails of the Main window's image rows (MAIN-21).
    thumbs: crate::thumb_cache::ThumbCache,
    /// What the Detail pane read for the item it shows last.
    detail_body: Option<main_ctl::detail::DetailBody>,
    /// The item the Main window's large viewer shows, while it is open.
    viewer: Option<ItemId>,
    /// The pictures the Main and Panel viewers last decoded, by item and change time: a sync
    /// with a viewer open re-sends the same picture, not a fresh decode (audit3 M20).
    viewer_pics: std::cell::RefCell<Vec<(ItemId, Timestamp, Option<crate::thumb_cache::Thumb>)>>,
    /// The item the Panel's preview shows, while it is open.
    panel_viewer: Option<ItemId>,
    /// The shown palette's contrast grid is open in the Panel's viewer.
    panel_grid: bool,
    /// The item editor, while one is open.
    item_editor: Option<editor_ctl::ItemEditorSlot>,
    /// A sensitive editor the lock took off the screen, sealed, until the unlock.
    parked_sensitive: Vec<editor_ctl::ParkedEditor>,
    item_editor_seq: u64,
    /// Numbers the Saves that wait for a picture to be read.
    picture_ticket: u64,
    /// What the item editor needs from the machine (drafts folder, key protection, file dialog).
    editor_env: editor_ctl::EditorEnv,
    /// Opens the folder of the crash reports (the "Open log" button of the crash toast).
    log_opener: Option<LogOpener>,
    /// What the toast on screen undoes.
    undo: Option<Undo>,
    /// The list files being dragged over a window would be added to (`create_ctl`).
    drop_hint: Option<ListId>,
    /// The app-wide undo and redo steps.
    history: crate::history::History,
    /// The toast whose timer chain a window has started.
    timer_seq: u64,
    /// A sensitive item held revealed in the Main window.
    revealed: Option<snipdeck_core::ItemId>,
    /// A sensitive item held revealed in the Panel (its own: the two windows hold separately).
    panel_revealed: Option<snipdeck_core::ItemId>,
    /// The Picker's sensitive row held revealed (Space held on it); only shown while the Picker is open.
    picker_revealed: Option<snipdeck_core::ItemId>,
    /// The newest undo step when the Picker opened: its Ctrl+Z takes back only later ones.
    picker_undo_floor: Option<u64>,
    /// What Windows says about light / dark and high contrast.
    os_look: SystemLook,
    /// The words a new library starts with and a new list's and board's editor name starts from,
    /// in the language shown (the windows' bindings set them; see
    /// [`Controller::set_starter_words`]).
    starter: crate::starter::StarterWords,
    /// What a duplicate is titled, `{title}` standing for the original's (translated by the
    /// window layer, see [`Controller::set_copy_title`]).
    copy_title: String,
    /// The Colours tab: the colour looked at, the second contrast colour, and the home list's
    /// name in the language shown.
    colour: snipdeck_colour::Rgba8,
    colour_other: snipdeck_colour::Rgba8,
    /// The colour before the last change, for the click that restores it.
    colour_previous: Option<snipdeck_colour::Rgba8>,
    /// The colour a drag began with, until it settles.
    colour_gesture_from: Option<snipdeck_colour::Rgba8>,
    colours_list_name: String,
    /// The name the home list was made under before it was "Saved colours": a library that still
    /// has that list keeps saving to it.
    colours_list_legacy_name: String,
    /// The title of an item made from a picture with no file name, in the language shown.
    pasted_image_title: String,
    /// The list `make_list_for_save` made last, taken by the save that asked for it.
    colour_made_list: Option<ListId>,
    /// The palette "Save to… New palette…" just made and its default name: the Colours tab offers
    /// an inline rename for it (taken once by the binding).
    palette_rename_offer: Option<(ListId, String)>,
    /// The colour items of the home list, kept until the library changes (every redraw of the
    /// Colours tab asks for them; a drag redraws on each pointer event).
    colour_saved_cache: std::cell::RefCell<Option<SavedColours>>,
    /// The lists the "Saved" section can show, dropped together with `colour_saved_cache`.
    colour_lists_cache: std::cell::RefCell<Option<Vec<colour_ctl::ColourList>>>,
    /// The colour home list found by [`Controller::home_list_id`], dropped together with
    /// `colour_saved_cache`: the colour view asks on every render.
    colour_home_cache: std::cell::Cell<HomeCache>,
    session: Session,
    saver: Option<SettingsSaver>,
    /// Where the edge dock is (see [`crate::dock`]).
    dock: DockState,
    /// The monitor the Panel is on, as the host last reported it.
    monitor: Option<Monitor>,
    /// The drag of the Panel under way, if any (see [`crate::dock::Drag`]).
    drag: Option<crate::dock::Drag>,
    /// The primary button was seen held down during this drag: only then does seeing it up
    /// end the drag (a host that cannot read it under an elevated window always says "up").
    drag_button_seen: bool,
    /// The Panel's window has the keyboard: a docked Panel then stays out.
    panel_focused: bool,
    /// When the Panel hotkey opened a docked Panel that Windows has not yet said has the
    /// keyboard: a press within [`KEYS_GRACE`] puts it away. Cleared by any focus report, a
    /// hide and a tuck.
    keys_asked: Option<Timestamp>,
    /// An OS resize of the Panel was started and is not known to be over: a docked Panel
    /// stays out meanwhile, wherever the pointer goes.
    resizing: bool,
    /// Nothing has placed the Panel's window yet: the first show does, where the window
    /// itself cannot say what monitor it is on (it does not exist before that show).
    unplaced: bool,
    /// The button was read as down during this resize: only then is "up" believed.
    resize_button_seen: bool,
    /// The system's size loop was seen running in this resize: its end is then the resize's.
    resize_loop_seen: bool,
    /// When this resize began, or the window last reported a new size in it.
    /// The last press on a resize grip, to tell a double-press (reset that size) from two resizes.
    last_grip: Option<(crate::frame::Edge, Timestamp)>,
    resize_at: Timestamp,
    /// The Panel was just docked from a menu or from Settings and the pointer has not been on
    /// it since: it stays out until it has, so that it does not tuck away under the hand that
    /// docked it.
    dock_fresh: bool,
    /// The pointer was near the tucked tab at the last tick: the dock polls at its fast pace.
    dock_near: bool,
    /// When the Panel was last docked from a menu or from Settings.
    docked_at: Timestamp,
    /// The work area the dock's timer last read for the Panel's monitor: a change in it (the
    /// taskbar moved) places the dock again.
    dock_area_seen: Option<(String, crate::frame::Rect)>,
    /// A full-screen app covered the Panel's monitor at the last dock tick: the docked Panel
    /// keeps out of its way (not topmost, no reveal under the pointer) unless it has the
    /// keyboard.
    fullscreen: bool,
    /// Placements decided outside a Panel gesture, waiting for the binding.
    pending: Vec<Effect>,
    /// The master password: whether one is set, whether its prompt is open, the idle clock.
    lock: lock_ctl::LockState,
    /// The archive step a worker is writing, if any.
    archive: archive_ctl::ArchiveState,
    /// Where each backup written is also copied (the Store build), if anywhere.
    backup_copy_to: Option<std::path::PathBuf>,
    /// Switches the clipboard listener of the Recent inbox (see `recent_ctl.rs`).
    recent_gate: Option<snipdeck_platform::clipboard_watch::WatchGate>,
    /// Whether the Main window is on screen, asked of the window itself.
    main_up: Option<Box<dyn Fn() -> bool>>,
    /// Something was deleted in Recent after the latest step of the history.
    recent_deleted: bool,
    /// The typed-trigger service (keyboard hook), once the host hands it over.
    typing: Option<Box<dyn crate::host::TypingControl>>,
    /// The trigger list last sent to the typing service, so an unchanged list is not sent again.
    typing_sent: Vec<(snipdeck_core::Trigger, snipdeck_core::ItemId)>,
    /// Whether the candidate list handed over was built with suggestions on.
    typing_suggest: bool,
    /// Why the last typed trigger did not expand (Troubleshoot).
    last_skip: Option<trigger_ctl::SkipReason>,
    /// The last typed expansion that was pasted, until a key or a few seconds take the undo away.
    last_expansion: Option<trigger_ctl::Expansion>,
    /// How many characters the use that just began puts into the Target (see `usecase::Used`).
    last_inserted: Option<crate::usecase::Inserted>,
    /// The group of the kebab menu that is open (the menu's other groups show only their head).
    app_group: Option<AppGroup>,
    /// The Panel row the user had selected when it asked for the palette, until the Main window opens it.
    palette_armed: Option<ItemId>,
    /// The Panel row the open palette acts on (the item commands run on it, not on Main's cursor).
    palette_item: Option<ItemId>,
    /// Whether the typing service was last told to run.
    typing_on: Option<bool>,
    /// Told whether clipboard history is on and whether it is paused, for the tray menu's
    /// "Pause history" entry (see `recent_ctl.rs`).
    tray_history: Option<recent_ctl::HistorySink>,
    /// Told whether "Lock now" is offered (a master password is set and the library is open).
    tray_lock: Option<Box<dyn Fn(bool)>>,
    /// Told when a global shortcut changes, so the tray menu and its hover text name the new one.
    tray_chords: Option<recent_ctl::ChordSink>,
    /// "Take screenshot": the timing (pure) and the machine it runs on (see `screen_clip_ctl.rs`).
    screen_clip: crate::screen_clip::ScreenClipFlow,
    screen_clip_host: Option<Box<dyn crate::screen_clip::ScreenClipHost>>,
    /// The next use came from the Picker or a fill form: it goes to the Target they opened
    /// over, so the use does not read the Target again (see `target_for_use`).
    target_held: bool,
    /// The screen eyedropper (Windows only), its words, and where its thread leaves the outcome.
    eyedropper: Option<Box<dyn snipdeck_platform::eyedrop::Eyedropper>>,
    eyedrop_texts: snipdeck_platform::eyedrop::EyedropTexts,
    eyedrop_mailbox: eyedrop_ctl::Mailbox,
    eyedrop_wake: Option<EyedropWake>,
    /// A pick is under way: the Panel is hidden for it and comes back when it ends, so neither
    /// the dock (the pointer is away, picking) nor a blur (the overlay takes the foreground)
    /// changes what the Panel is meanwhile.
    eyedropping: bool,
    /// The run in progress picks the contrast section's other colour, not the current one.
    eyedrop_for_other: bool,
}

/// Opens the folder of the crash reports in the file manager.
pub type LogOpener = Box<dyn Fn() -> std::io::Result<()>>;

/// The menu drawn inside the Panel, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanelMenu {
    None,
    /// The board switcher's.
    Board,
    /// The kebab's ([`APP_MENU`]).
    App,
    /// The context menu of an item's card or pinned chip.
    Item(ItemId),
    /// The context menu of a cell of the Symbols tab (`symbol_menu` says which).
    Symbol,
    /// The item menu's "Move to…": the lists to choose from.
    Move,
    /// The item menu's "Colour": the labels to choose from.
    Colour,
    /// The item menu's "Tags…": the tags to toggle on the targets, from item `0`'s menu
    /// ("New tag…" edits it).
    Tags(ItemId),
    /// The item menu's "Paste as...": the transforms to choose from, for this item.
    PasteAs(ItemId),
    /// The context menu of a list tab.
    List(ListId),
    /// The palette menu: Copy all as …, Export … (from the item menu's "Palette" row, or a right
    /// click on the swatch strip).
    Palette,
    /// The palette menu's "Shades of a colour…": the palette's colours, to open one's shades.
    PaletteShades,
}

/// Facts about the running app that are not settings and not on screen.
#[derive(Debug, Default, Clone, Copy)]
#[allow(clippy::struct_excessive_bools, reason = "independent session flags")]
struct Session {
    /// A real tray icon is in the notification area now (from `TrayEvent::IconPresent`):
    /// closing the Panel may hide it.
    tray_available: bool,
    /// Where the next `restore_frame` opens the Panel ("Panel opens": at the mouse or the text
    /// cursor), read by [`show`](Self::show) and used once.
    open_anchor: Option<crate::placement::Anchor>,
    /// "Pause shortcuts" is on.
    hotkeys_paused: bool,
    /// The shortcut the user was asked to press ("press it now"); its next press is swallowed and
    /// counted as heard instead of doing its job.
    hotkey_test: Option<HotkeyAction>,
    /// A shortcut field is listening for a new shortcut: Snipdeck's own shortcuts are released, and a press that was
    /// already on its way does nothing.
    hotkey_recording: bool,
    /// Which shortcuts were heard during a test, in the order of [`HotkeyAction::ALL`].
    /// A fingerprint of the chord each shortcut had when the "press it now" test heard it; a
    /// changed chord is untested again.
    hotkeys_heard: [Option<u64>; HotkeyAction::ALL.len()],
    /// The Panel's clock tab is the one selected.
    recent_open: bool,
    /// The last settings save failed and the user was told.
    save_failed: bool,
    /// The first-mark paste stack hint was shown: it comes once per session.
    stack_hint_shown: bool,
    /// The welcome tour's step while it is open.
    tour: Option<crate::tour::TourStep>,
}

impl<S, C: Clipboard, K, T> std::fmt::Debug for Controller<S, C, K, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Controller")
            .field("visible", &self.visible)
            .finish_non_exhaustive()
    }
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Builds the controller over `store`, showing the first board and list. The Panel starts
    /// visible; the Target is read now.
    ///
    /// # Errors
    ///
    /// Any store error from loading the Panel.
    #[expect(
        clippy::too_many_lines,
        reason = "one flat struct literal: every field of the controller starts here"
    )]
    pub fn new(
        store: S,
        services: Services<C, K, T>,
        target: Box<dyn TargetSource>,
        clock: Box<dyn Clock>,
        settings: Settings,
    ) -> snipdeck_store::Result<Self> {
        let index_cache = crate::index_cache::IndexCache::new();
        let (board, list) = start_view(&store, &settings.panel_list);
        let mut model = PanelModel::load_cached(&store, board, list, &index_cache)?;
        model.set_policy(policy_of(&settings));
        model.set_paste_rules(settings.paste_rules());
        model.set_target(target.current());
        let shown_at = clock.now();
        let idle_start = clock.elapsed();
        let pinned = settings.panel_pinned;
        let colour =
            colour_ctl::colour_or(&settings.colour_current, crate::settings::DEFAULT_COLOUR);
        let colour_other = colour_ctl::colour_or(&settings.colour_contrast_with, "#ffffff");
        let mut main = MainModel::with_cache(index_cache.clone());
        main.set_view_mode(ViewMode::from(settings.row_density));
        main.set_section_sorts(settings.section_sorts());
        Ok(Self {
            store,
            services,
            target,
            clock,
            tz: TimeZone::system(),
            clipboard_clears: Vec::new(),
            paste: None,
            paste_timer: false,
            grab: None,
            grab_grace: None,
            tick_changed: false,
            next_use: None,
            on_paste_waiting: None,
            runner: None,
            secret_files: Vec::new(),
            secret_files_deleting: false,
            model,
            index_cache,
            settings,
            settings_reset_undo: None,
            start_up: settings_ctl::StartUpWrite::default(),
            stack_undo: None,
            colour_recents_undo: None,
            visible: true,
            shown_at,
            on_top: pinned,
            own_focus: OwnFocus::Elsewhere,
            blur_hide: false,
            toast: None,
            toast_seq: 0,
            toast_queue: std::collections::VecDeque::new(),
            pending_toast: None,
            outside: false,
            toast_history: std::collections::VecDeque::new(),
            picker: None,
            picker_scope: crate::picker::Scope::default(),
            picker_detail: false,
            picker_tag: None,
            fill: None,
            fill_erase: None,
            last_answers: crate::last_answers::LastAnswers::default(),
            selection_for_use: None,
            fill_seq: 0,
            fill_raised: 0,
            clipboard_lost: false,
            queue: PasteQueue::default(),
            stack: Vec::new(),
            stack_lost: Vec::new(),
            hints: crate::hints::Hints::default(),
            main_on_screen: true,
            frame_keys: None,
            menu: PanelMenu::None,
            symbol_menu: None,
            menu_targets: Vec::new(),
            shown_colours: std::cell::RefCell::default(),
            menu_parent: None,
            select_mode: false,
            delete_mode: false,
            delete_list: None,
            focus_row: None,
            focus_seq: 0,
            rename_panel: group_ctl::Rename::default(),
            rename_main: group_ctl::Rename::default(),
            group_name: String::from("Group"),
            main,
            main_asked: None,
            editor: None,
            editor_seq: 0,
            group_move: Vec::new(),
            nest: None,
            list_board: None,
            parked_editors: Vec::new(),
            boards_manager: false,
            lists_manager: false,
            thumbs: crate::thumb_cache::ThumbCache::new(crate::thumb_cache::ROW_CAPACITY),
            detail_body: None,
            viewer: None,
            panel_viewer: None,
            panel_grid: false,
            viewer_pics: std::cell::RefCell::new(Vec::new()),
            item_editor: None,
            parked_sensitive: Vec::new(),
            item_editor_seq: 0,
            picture_ticket: 0,
            editor_env: editor_ctl::EditorEnv::default(),
            log_opener: None,
            undo: None,
            drop_hint: None,
            history: crate::history::History::new(),
            timer_seq: 0,
            revealed: None,
            panel_revealed: None,
            picker_revealed: None,
            picker_undo_floor: None,
            os_look: SystemLook::default(),
            starter: crate::starter::StarterWords::english(),
            copy_title: crate::starter::COPY_TITLE.to_owned(),
            colour,
            colour_other,
            colour_previous: None,
            colour_gesture_from: None,
            colours_list_name: String::from("Saved colours"),
            colours_list_legacy_name: String::from("Colours"),
            pasted_image_title: crate::capture::PASTED_IMAGE_TITLE.to_owned(),
            colour_made_list: None,
            palette_rename_offer: None,
            colour_saved_cache: std::cell::RefCell::new(None),
            colour_lists_cache: std::cell::RefCell::new(None),
            colour_home_cache: std::cell::Cell::new(HomeCache::Unknown),
            session: Session::default(),
            hotkey_problems: Vec::new(),
            saver: None,
            dock: DockState::default(),
            monitor: None,
            drag: None,
            drag_button_seen: false,
            panel_focused: false,
            keys_asked: None,
            resizing: false,
            unplaced: true,
            resize_button_seen: false,
            resize_loop_seen: false,
            last_grip: None,
            resize_at: shown_at,
            dock_fresh: false,
            dock_near: false,
            docked_at: shown_at,
            dock_area_seen: None,
            fullscreen: false,
            pending: Vec::new(),
            lock: lock_ctl::LockState::new(idle_start),
            archive: archive_ctl::ArchiveState::default(),
            backup_copy_to: None,
            recent_gate: None,
            main_up: None,
            recent_deleted: false,
            typing: None,
            typing_sent: Vec::new(),
            typing_suggest: false,
            last_skip: None,
            last_expansion: None,
            last_inserted: None,
            app_group: None,
            palette_armed: None,
            palette_item: None,
            typing_on: None,
            tray_history: None,
            tray_lock: None,
            tray_chords: None,
            screen_clip: crate::screen_clip::ScreenClipFlow::new(),
            screen_clip_host: None,
            eyedropper: None,
            target_held: false,
            eyedrop_texts: snipdeck_platform::eyedrop::EyedropTexts::default(),
            eyedrop_mailbox: std::sync::Arc::default(),
            eyedrop_wake: None,
            eyedropping: false,
            eyedrop_for_other: false,
        })
    }

    // ---- The machine around the Panel ----------------------------------------------------------

    /// Windows' light / dark and high-contrast state changed (or was read for the first time).
    /// The next [`view`](Self::view) follows it, unless the `theme` setting is not `system`.
    pub fn set_system_look(&mut self, look: SystemLook) {
        self.os_look = look;
    }

    /// Lets the crash toast's "Open log" button open the reports folder with `opener`.
    pub fn set_log_opener(&mut self, opener: LogOpener) {
        self.log_opener = Some(opener);
    }

    /// Writes setting changes to disk through `saver` from now on. Without one (the demo)
    /// changes stay in memory.
    pub fn set_settings_saver(&mut self, saver: SettingsSaver) {
        self.saver = Some(saver);
    }

    // ---- Reading -----------------------------------------------------------------------------

    /// The fill form's view, with a sensitive template's text masked (the Picker and the
    /// lists mask it the same way; an unreadable item masks too).
    fn fill_view(&self) -> Option<FillView> {
        self.fill.as_ref().map(|f| {
            let masked = self.store.item(f.item()).map_or(true, |i| i.sensitive);
            FillView {
                seq: self.fill_seq,
                raised: self.fill_raised,
                title: f.title().to_owned(),
                fields: f.fields().to_vec(),
                date_hint: f.date_hint(),
                calendar: {
                    let locale = f.locale();
                    let today = self.clock.now().to_zoned(self.tz.clone());
                    CalendarView {
                        months: locale.lang.months().map(str::to_owned).to_vec(),
                        weekdays: locale.lang.weekdays_abbr().map(str::to_owned).to_vec(),
                        week_starts_sunday: locale.week_starts_sunday,
                        today: (
                            i32::from(today.year()),
                            i32::from(today.month()),
                            i32::from(today.day()),
                        ),
                    }
                },
                last_answers: self.offered_answers(f),
                dates: (0..f.fields().len()).map(|i| f.date_parts(i)).collect(),
                preview: if masked {
                    String::new()
                } else {
                    f.preview(self.clock.now(), &self.tz)
                },
                masked,
            }
        })
    }

    /// What the Picker, fill form and toast windows show now (see [`SideView`]).
    #[must_use]
    pub fn side_view(&self) -> SideView {
        SideView {
            picker: self.picker.as_ref().map(|p| self.picker_view(p)),
            fill: self.fill_view(),
            toast: self.toast_view(),
            footer: self.model.footer(),
            dark: self.look().dark,
            high_contrast: self.look().high_contrast,
            accent: self.accent(),
            reduced_motion: self.look().reduce_motion,
        }
    }

    /// Everything the window shows now.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "one flat struct literal, a line per field of the view"
    )]
    pub fn view(&self) -> View {
        let tabs = self.model.tabs();
        let board_name = self
            .model
            .board()
            .and_then(|id| self.model.boards().iter().find(|b| b.id == id))
            .map(|b| b.name.as_str().to_owned())
            .unwrap_or_default();
        let board_look = self
            .model
            .board()
            .and_then(|id| self.model.boards().iter().find(|b| b.id == id))
            .map_or((None, None), |b| (b.icon, b.accent));
        let mut rows = self.model.rows();
        let mut revealed = None;
        if let Some(id) = self.panel_revealed
            && let Some(at) = rows.iter().position(|r| r.id == id && r.sensitive)
        {
            revealed = Some(at);
            if let Ok(Some(text)) = usecase::item_text(&self.store, id) {
                std::rc::Rc::make_mut(&mut rows)[at].preview =
                    snipdeck_core::Item::preview_of(&text, false);
            }
        }
        let rename_row = self.rename_panel.group.and_then(|g| {
            rows.iter()
                .position(|r| r.header.as_ref().is_some_and(|h| h.group == g))
        });
        View {
            viewer: self.panel_viewer_view(),
            board_name,
            board_look,
            current_tab: tabs.iter().position(|t| t.active).unwrap_or(0),
            tabs,
            pinned: self.model.pinned(),
            rows,
            revealed,
            query: self.model.query().to_owned(),
            selected: self.model.selected_position().unwrap_or(0),
            footer: self.model.footer(),
            use_label: self.model.use_label(),
            rows_reorderable: self.model.reorderable(),
            reorder_offer: self.model.sorts_itself(),
            on_top: self.on_top,
            // A docked Panel that tucks is topmost like a pinned one: its tab must stay
            // reachable over the other windows.
            topmost: self.topmost(),
            own_focus: self.own_focus,
            dock_collapsed: self.dock.is_collapsed(),
            dock_vertical: self.shown_edge().is_none_or(DockEdge::vertical),
            dock_edge: self.shown_edge(),
            frame_mode: self.frame_mode(),
            dock_full_edge: self.settings.dock.full_edge,
            dragging: self.drag.is_some(),
            dock_target: self.dock_target(),
            dock_preview: self.drag.and_then(|d| d.preview()),
            dark: self.look().dark,
            high_contrast: self.look().high_contrast,
            accent: self.accent(),
            stack: self.stack_view(),
            hint: self.hints.showing(crate::hints::HintWindow::Panel),
            reduced_motion: self.look().reduce_motion,
            toast: self.toast_view(),
            history: self.history_view(),
            board_menu: (self.menu == PanelMenu::Board).then(|| self.panel_board_menu_entries()),
            app_menu: (self.menu == PanelMenu::App).then(|| APP_MENU.to_vec()),
            app_menu_group: self.app_group,
            item_menu: match self.menu {
                PanelMenu::Item(id) => Some(self.item_menu_entries(id)),
                _ => None,
            },
            symbol_menu: self.symbol_menu_view(),
            choose_menu: self.choose_menu_view(),
            marked_count: self.model.marked_count(),
            palette: self.palette_swatches(),
            focus_row: self.focus_row,
            focus_seq: self.focus_seq,
            rename_row,
            rename_seq: self.rename_panel.seq,
            select_mode: self.select_mode,
            delete_mode: self.delete_mode,
            show_numbers: self.settings.show_numbers,
            symbols_available: self.settings.show_symbols_tab,
            colours_available: self.settings.show_colours_tab,
            layout: self.settings.panel_layout,
            search_always: self.settings.panel_search == crate::settings::PanelSearch::Always,
            lists_in_menu: self.settings.panel_switcher == crate::settings::PanelSwitcher::Menu,
            click_mode: match self.settings.panel_click {
                crate::settings::PanelClick::Single => 0,
                crate::settings::PanelClick::Double => 1,
                crate::settings::PanelClick::Paste => 2,
            },
            list_menu: matches!(self.menu, PanelMenu::List(_)).then(|| LIST_MENU.to_vec()),
            list_menu_sort: self.list_menu_sort(),
            list_menu_css: matches!(self.menu, PanelMenu::List(id) if self.list_has_colours(id)),
            list_menu_palette: self.list_menu_palette(),
            hotkeys_paused: self.session.hotkeys_paused,
            library_lock: self.lock.set.then(|| self.library_locked()),
            picker: self.picker.as_ref().map(|p| self.picker_view(p)),
            fill: self.fill_view(),
            recent: self.recent_view(),
            recent_question: self.recent_question_due(),
            recent_max_entries: self.settings.recent_max_entries,
            recent_days: self.settings.recent_max_days,
        }
    }

    /// Whether the open list menu is on the shown list and that list is a palette with colours: its
    /// menu then carries "Palette actions…".
    fn list_menu_palette(&self) -> bool {
        matches!(self.menu, PanelMenu::List(id)
            if self.model.list().is_some_and(|l| l.id == id)
                && !self.model.palette_items().is_empty())
    }

    /// The sort of the list the list menu is open on (manual while it is closed).
    fn list_menu_sort(&self) -> snipdeck_core::Sort {
        match self.menu {
            PanelMenu::List(id) => self
                .store
                .list(id)
                .map_or(snipdeck_core::Sort::MANUAL, |l| l.sort),
            _ => snipdeck_core::Sort::MANUAL,
        }
    }

    /// The toast on screen, if any.
    pub(crate) fn toast_view(&self) -> Option<ToastView> {
        self.toast.as_ref().map(|t| ToastView {
            seq: t.seq,
            kind: t.toast.kind,
            message: t.toast.message.clone(),
            phase: t.phase,
            undo: self.undo.as_ref().is_some_and(|u| u.seq == t.seq),
            edit: self
                .undo
                .as_ref()
                .is_some_and(|u| u.seq == t.seq && u.adds.is_some()),
            open_log: t.toast.message == ToastMessage::CrashedLastTime,
            outside: t.outside || t.toast.message.lands_elsewhere(),
        })
    }

    /// The user's accent: the preset they chose, or the Windows accent; `None` keeps the built-in blue.
    #[must_use]
    pub fn accent(&self) -> Option<Accent> {
        let system = self.os_look.accent.map(|c| [c.r, c.g, c.b]);
        crate::accent::resolve(self.settings.accent, system)
    }

    /// The look in force: the `theme` setting over what Windows says; high contrast always wins.
    fn look(&self) -> SystemLook {
        SystemLook {
            dark: match self.settings.theme {
                Theme::System => self.os_look.dark,
                Theme::Light => false,
                Theme::Dark => true,
            },
            high_contrast: self.os_look.high_contrast,
            accent: self.os_look.accent,
            reduce_motion: self.os_look.reduce_motion || self.settings.reduce_motion,
        }
    }

    /// Why the global hotkey for `action` is not working, if the last registration failed for it.
    #[must_use]
    pub fn hotkey_problem(&self, action: HotkeyAction) -> Option<&crate::host::HotkeyProblem> {
        self.hotkey_problems.iter().find(|p| p.action == action)
    }

    /// Replaces what is known about refused shortcuts, without a toast: the result of registering
    /// every chord again after one was changed in Settings or the tour.
    pub fn set_hotkey_problems(&mut self, problems: &[crate::host::HotkeyProblem]) {
        self.hotkey_problems = problems.to_vec();
    }

    /// The hotkey for `action` was registered again and works (a new chord from Settings, or
    /// cleared).
    pub fn clear_hotkey_problem(&mut self, action: HotkeyAction) {
        self.hotkey_problems.retain(|p| p.action != action);
    }

    /// What the shortcut for `action` is doing: unset, paused, failed to register, registered, or
    /// heard during the "press it now" test.
    #[must_use]
    pub fn hotkey_health(&self, action: HotkeyAction) -> crate::hotkey_health::HotkeyHealth {
        use crate::hotkey_health::{HotkeyHealth, chord_text};
        if chord_text(&self.settings.hotkeys, action).is_empty() {
            HotkeyHealth::Off
        } else if self.session.hotkeys_paused {
            HotkeyHealth::Paused
        } else if let Some(problem) = self.hotkey_problem(action) {
            HotkeyHealth::Failed(problem.failure)
        } else if self.session.hotkeys_heard[Self::heard_slot(action)]
            == Some(Self::chord_print(chord_text(
                &self.settings.hotkeys,
                action,
            )))
        {
            HotkeyHealth::Heard
        } else {
            HotkeyHealth::Ready
        }
    }

    fn chord_print(chord: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        chord.to_ascii_lowercase().hash(&mut hasher);
        hasher.finish()
    }

    fn heard_slot(action: HotkeyAction) -> usize {
        HotkeyAction::ALL
            .iter()
            .position(|a| *a == action)
            .unwrap_or(0)
    }

    /// "Press it now": the next press of `action`'s shortcut is counted as heard instead of doing
    /// its job (so testing the Panel shortcut does not hide the Panel, nor Capture save the
    /// clipboard). Starting a test forgets an earlier result for it.
    pub fn start_hotkey_test(&mut self, action: HotkeyAction) {
        self.session.hotkeys_heard[Self::heard_slot(action)] = None;
        self.session.hotkey_test = Some(action);
    }

    /// Ends a test without a press (the step closed, or another test began elsewhere).
    pub fn stop_hotkey_test(&mut self) {
        self.session.hotkey_test = None;
    }

    /// A shortcut field started (`true`) or stopped listening. The host releases Snipdeck's own shortcuts meanwhile, so
    /// pressing one that is in use names its owner instead of doing its job (audit round 6, row 37).
    pub(crate) fn set_hotkey_recording(&mut self, recording: bool) {
        self.session.hotkey_recording = recording;
    }

    /// Whether a shortcut field is listening.
    #[must_use]
    pub fn hotkey_recording(&self) -> bool {
        self.session.hotkey_recording
    }

    /// The shortcuts to register now: none while a field listens for a new one (they come back when it stops).
    #[must_use]
    pub fn hotkeys_in_force(&self) -> crate::settings::Hotkeys {
        let hotkeys = &self.settings().hotkeys;
        if self.session.hotkey_recording {
            crate::settings_binding::no_hotkeys(hotkeys)
        } else {
            hotkeys.clone()
        }
    }

    /// The shortcuts whose last registration failed and that are worth another try now: none while they are paused
    /// or a field listens.
    #[must_use]
    pub fn hotkeys_to_retry(&self) -> Vec<crate::host::HotkeyProblem> {
        if self.session.hotkeys_paused || self.session.hotkey_recording {
            Vec::new()
        } else {
            self.hotkey_problems.clone()
        }
    }

    /// Switches "Pause shortcuts". A test still waiting for its press ends: its press would
    /// arrive after the resume with nobody looking, and be swallowed.
    pub(crate) fn set_hotkeys_paused(&mut self, paused: bool) {
        self.session.hotkeys_paused = paused;
        self.session.hotkey_test = None;
    }

    /// The shortcut being tested, if any.
    #[must_use]
    pub fn hotkey_test(&self) -> Option<HotkeyAction> {
        self.session.hotkey_test
    }

    /// Whether "Pause shortcuts" is on.
    #[must_use]
    pub fn hotkeys_paused(&self) -> bool {
        self.session.hotkeys_paused
    }

    /// Whether the Panel is meant to be on screen.
    #[must_use]
    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Whether "Keep Panel open" is on (the Panel stays when another window is clicked).
    #[must_use]
    pub fn keeps_open(&self) -> bool {
        self.on_top
    }

    /// Whether the library has a master password (so it can be locked now).
    #[must_use]
    pub fn master_password_set(&self) -> bool {
        self.lock.set
    }

    /// The panel's model, for tests and the host.
    #[must_use]
    pub fn model(&self) -> &PanelModel {
        &self.model
    }

    /// The settings in force.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The library, for the host's start-up work and for tests.
    #[must_use]
    pub fn store(&self) -> &S {
        &self.store
    }

    /// The platform services, for tests that look at what a use did to them.
    #[must_use]
    pub fn services(&self) -> &Services<C, K, T> {
        &self.services
    }

    /// The platform services, for tests that move a fake clock by hand.
    pub fn services_mut(&mut self) -> &mut Services<C, K, T> {
        &mut self.services
    }

    // ---- Hotkeys, the Target and the window ---------------------------------------------------

    /// A global hotkey fired.
    pub fn on_hotkey(&mut self, action: HotkeyAction) -> Vec<Effect> {
        self.on_hotkey_presses(action, 1)
    }

    /// `presses` presses of a global hotkey reached the UI thread together: the ones that
    /// queued while it was busy ([`PressQueue`](crate::presses::PressQueue)). The Panel hotkey
    /// settles the whole run at once, as if each press had flipped the Panel in turn, so a
    /// spammed chord costs one show or hide, not a backlog of them. Any other hotkey acts once.
    pub fn on_hotkey_presses(&mut self, action: HotkeyAction, presses: u32) -> Vec<Effect> {
        crate::trace!(
            "hotkey {action:?} x{presses}{}",
            if self.session.hotkeys_paused {
                " (paused)"
            } else {
                ""
            }
        );
        if presses == 0 || self.session.hotkeys_paused {
            // A press that was already queued when the hotkeys were switched off.
            return Vec::new();
        }
        if self.session.hotkey_recording {
            return Vec::new();
        }
        // "Press it now": the press proves the chord arrives, and does nothing else.
        if self.session.hotkey_test == Some(action) {
            self.session.hotkey_test = None;
            self.session.hotkeys_heard[Self::heard_slot(action)] = Some(Self::chord_print(
                crate::hotkey_health::chord_text(&self.settings.hotkeys, action),
            ));
            return Vec::new();
        }
        match action {
            HotkeyAction::TogglePanel => self.toggle_presses(presses),
            HotkeyAction::Picker if self.picker.is_some() => {
                self.close_picker();
                Vec::new()
            }
            HotkeyAction::Picker => {
                self.open_picker();
                Vec::new()
            }
            HotkeyAction::Capture => {
                self.quick_capture();
                Vec::new()
            }
            HotkeyAction::PasteNext => {
                self.paste_next();
                Vec::new()
            }
            HotkeyAction::PasteBack => {
                self.paste_back();
                Vec::new()
            }
            HotkeyAction::PasteRestart => {
                self.paste_restart();
                Vec::new()
            }
        }
    }

    /// Whether the Panel's window is kept above the others: pinned, or docked with a tab that
    /// must stay reachable. It steps down while one of the app's own windows other than Main
    /// has the focus (Main never covers a shown Panel), and
    /// a docked one while a full-screen app covers its monitor (unless it has the keyboard: the
    /// hotkey still opens it there).
    #[must_use]
    pub fn topmost(&self) -> bool {
        // A dock that tucks is above the others whatever the pin says, and under a full-screen
        // app whatever the pin says: its tab has no business over a game.
        let above = if self.dock_active() {
            !self.dock_covered()
        } else {
            self.on_top
        };
        above && self.own_focus != OwnFocus::Other
    }

    /// Shows a Panel that is hidden or tucked, and puts an open one away: a docked Panel that
    /// tucks goes to its tab (the tab is the way back), any other hides. The tray's toggle.
    fn toggle(&mut self) -> Vec<Effect> {
        if self.dock_live() && !self.dock_collapsed() {
            self.dock_tuck()
        } else if self.visible && !self.dock_live() {
            self.hide()
        } else {
            self.show()
        }
    }

    /// `presses` Panel hotkey presses: each one opens a Panel that is not open and puts an open
    /// one away, the first from what is on screen now. Only where the run ends is acted on.
    ///
    /// With the dock on, the hotkey opens and tucks the Panel instead of hiding the window: the
    /// tab is what keeps the Panel reachable. Opened by the hotkey it takes the keyboard like any
    /// shown Panel; tucked, it gives it back. A Panel that only slid out under the pointer has
    /// not the keyboard yet: the hotkey gives it that, and tucks the Panel the next time.
    fn toggle_presses(&mut self, presses: u32) -> Vec<Effect> {
        let open = self.open_for_toggle();
        // Every press flips it: an odd run ends the other way round.
        let open_after = open != (presses % 2 == 1);
        if open_after {
            if open {
                return Vec::new();
            }
            let effects = self.show();
            if self.dock_live() {
                self.keys_asked = Some(self.clock.now());
            }
            effects
        } else if self.dock_live() {
            // Out (even under the pointer only): tucked. Already a tab: nothing to do.
            self.lock.set_panel_returns(false);
            self.dock_tuck()
        } else if self.visible {
            self.hide()
        } else {
            Vec::new()
        }
    }

    /// Whether the Panel hotkey would put the Panel away now. A docked Panel is open when it is
    /// out and has the keyboard, or the hotkey just asked for it (Windows reports the focus a
    /// moment later, and a quick second press means "away", not "open again"); any other Panel
    /// when it is shown.
    fn open_for_toggle(&self) -> bool {
        if self.dock_live() {
            let asked = self.keys_asked.is_some_and(|at| {
                Duration::try_from(self.clock.now().duration_since(at))
                    .is_ok_and(|since| since < KEYS_GRACE)
            });
            !self.dock_collapsed() && (self.panel_focused || asked)
        } else {
            self.visible
        }
    }

    /// The app started with the Panel not shown. A docked Panel that tucks starts as its tab,
    /// which is always there ([`visible`](Self::visible) stays true: the host shows the
    /// window); any other stays hidden. Nothing has said what monitor the Panel is on yet (it
    /// has no window): it is the one the Panel was last left on, where the host can find it.
    pub fn start_hidden(&mut self) -> Vec<Effect> {
        if self.monitor.is_none() {
            self.find_monitor();
        }
        if self.dock_live() {
            self.unplaced = false;
            self.dock_tuck()
        } else {
            self.hide()
        }
    }

    /// Shows the Panel (a second launch, the tray, the toggle hotkey). The Target is read
    /// first, while it still has the focus.
    pub fn show(&mut self) -> Vec<Effect> {
        self.on_target_changed();
        // Read the caret and the mouse now, while the Target still has the keyboard; a Panel
        // that is already up is not moved.
        if !self.visible {
            self.session.open_anchor = self.open_anchor_now();
        }
        self.reveal_panel()
    }

    /// Puts the Panel on screen, open, where it is meant to be: the part of [`show`](Self::show)
    /// that does not read the Target or the pointer (the eyedropper's return keeps both).
    pub(super) fn reveal_panel(&mut self) -> Vec<Effect> {
        self.visible = true;
        // A Panel shown again is open. A tucked dock is a 6 px tab until it is placed, so its
        // open frame goes first; any other Panel is placed by the host from the stored frame.
        let tucked = self.dock.is_collapsed();
        self.dock = DockState::Expanded;
        self.shown_at = self.clock.now();
        let mut effects: Vec<Effect> = if tucked {
            let open = self.monitor.as_ref().and_then(|m| self.placement(m));
            open.map(Effect::PlaceWindow).into_iter().collect()
        } else {
            Vec::new()
        };
        effects.push(Effect::ShowPanel);
        effects
    }

    /// The Panel's window is not on screen although the controller thinks it is (it was
    /// minimised from its taskbar button, or showing it failed): marks it hidden, so the next
    /// toggle shows it instead of "hiding" a window nobody can see.
    pub fn panel_window_gone(&mut self) {
        if self.visible {
            self.visible = false;
            self.blur_hide = false;
            self.panel_revealed = None;
            self.panel_viewer = None;
            self.panel_grid = false;
            self.menu = PanelMenu::None;
        }
    }

    /// A second launch of the app: shows a hidden Panel, and opens the Main window when the
    /// Panel is already up (the user ran Snipdeck again because they wanted something more).
    pub fn second_launch(&mut self) -> Vec<Effect> {
        if self.visible {
            vec![Effect::OpenMainWindow]
        } else {
            self.show()
        }
    }

    /// Hides the Panel (Esc with nothing to clear, the close button, the toggle hotkey).
    pub fn hide(&mut self) -> Vec<Effect> {
        self.visible = false;
        self.drag = None;
        self.frame_keys = None;
        self.panel_focused = false;
        self.keys_asked = None;
        self.panel_end_modes();
        self.blur_hide = false;
        self.panel_revealed = None;
        self.panel_viewer = None;
        self.panel_grid = false;
        self.menu = PanelMenu::None;
        // Put away on purpose: an unlock asked for from it no longer brings it back.
        self.lock.set_panel_returns(false);
        vec![Effect::HidePanel]
    }

    /// Whether the hide just reported was a blur-hide, which leaves the windows opened from the
    /// Panel up (focus moving to one of them is what caused it). Reading it resets it.
    pub fn take_blur_hide(&mut self) -> bool {
        std::mem::take(&mut self.blur_hide)
    }

    /// Hides the Panel because the user did not ask for it by the way back (the close button, a
    /// click elsewhere), and the first time ever says how to bring it back: a toast naming the
    /// hotkey and the tray click, remembered in the settings so it comes once. The toggle hotkey
    /// and the tray click hide without it: the user just used the way back.
    fn hide_with_hint(&mut self) -> Vec<Effect> {
        let effects = self.hide();
        if !self.settings.hide_hint_shown {
            self.update_settings(|s| s.hide_hint_shown = true);
            let chord = self.settings.hotkeys.toggle_panel.trim();
            let chord = (!chord.is_empty()).then(|| chord.to_owned());
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::PanelHidden { chord },
            });
        }
        effects
    }

    /// The Store build's one-time reminder that uninstalling removes the library, shown when the
    /// Panel first comes up (`store_data`). Remembered in the settings so it comes once.
    pub fn remind_store_data(&mut self, packaged: bool) {
        if !crate::store_data::reminder_due(packaged, self.settings.store_data_reminded) {
            return;
        }
        self.update_settings(|s| s.store_data_reminded = true);
        self.show_toast(Toast {
            kind: ToastKind::Neutral,
            message: ToastMessage::StoreDataReminder,
        });
    }

    /// How the controller sees whether the Main window is on screen.
    pub fn set_main_up(&mut self, main_up: impl Fn() -> bool + 'static) {
        self.main_up = Some(Box::new(main_up));
    }

    fn main_is_up(&self) -> bool {
        self.main_up.as_ref().is_some_and(|up| up())
    }

    /// Whether Snipdeck goes on in the tray with no window open.
    const fn tray_keeps(&self) -> bool {
        self.settings.close_to_tray && self.session.tray_available
    }

    /// Whether the Panel may hide without the user putting it away (a click elsewhere, a paste).
    /// Not when closing it would end the app: Snipdeck would run on with no window. An open editor
    /// does not count, because it can close while the Panel is hidden.
    pub(super) fn may_hide_by_itself(&self) -> bool {
        self.tray_keeps() || self.main_is_up()
    }

    /// What closing the Panel or the Main window does, the same rule for both. `other_up`: the
    /// other of the two is on screen. It only hides when "Keep running in the tray" is on and
    /// there is an icon to get it back from, or when the other window goes on. Otherwise it ends
    /// the app, but never over an open editor: that comes to the front instead.
    fn closing(&mut self, other_up: bool) -> Closing {
        if other_up || self.tray_keeps() {
            Closing::Hide
        } else if self.raise_item_editor() || self.raise_main_editor() {
            Closing::Stay
        } else {
            Closing::Quit
        }
    }

    /// The Main window's close button. A window that hides keeps the Panel as it is.
    pub fn close_main(&mut self) -> Closing {
        let closing = self.closing(self.visible);
        if closing == Closing::Quit {
            let effects = self.quit();
            if effects != [Effect::Quit] {
                self.pending.extend(effects);
                return Closing::Stay;
            }
        }
        closing
    }

    /// The close button or Esc on an empty search (see `closing`).
    pub fn close(&mut self) -> Vec<Effect> {
        if self.dock_live() {
            // A docked Panel that tucks is never in the way: closing it tucks it.
            return self.dock_tuck();
        }
        let main_up = self.main_is_up();
        match self.closing(main_up) {
            // The hint is about the tray, so it is not for a Panel that Main brings back.
            Closing::Hide if main_up => self.hide(),
            Closing::Hide => self.hide_with_hint(),
            Closing::Stay => Vec::new(),
            Closing::Quit => self.quit(),
        }
    }

    /// The user did something to the tray icon.
    pub fn on_tray(&mut self, event: TrayEvent) -> Vec<Effect> {
        match event {
            // "Tray icon click opens": the Main window leaves the Panel as it is.
            TrayEvent::TogglePanel if self.settings.tray_click == TrayClick::Main => {
                vec![Effect::OpenMainWindow]
            }
            // The click on the tray took the keyboard from the Panel, so unlike the hotkey it
            // cannot go by that: an open dock tucks, a tucked one opens.
            TrayEvent::TogglePanel => {
                let effects = self.toggle();
                self.teach_shortcut(HotkeyAction::TogglePanel);
                effects
            }
            TrayEvent::OpenPanel => {
                let effects = self.show();
                self.teach_shortcut(HotkeyAction::TogglePanel);
                effects
            }
            TrayEvent::OpenPicker => {
                self.open_picker();
                self.teach_shortcut(HotkeyAction::Picker);
                Vec::new()
            }
            TrayEvent::OpenSnipdeck => vec![Effect::OpenMainWindow],
            TrayEvent::Tips => vec![Effect::OpenHelp(HelpTopic::Tips)],
            TrayEvent::Settings => vec![Effect::OpenSettings],
            TrayEvent::Help => vec![Effect::OpenHelp(HelpTopic::Troubleshoot)],
            TrayEvent::HotkeysPaused(paused) => {
                self.set_hotkeys_paused(paused);
                vec![Effect::SetHotkeysPaused(paused)]
            }
            TrayEvent::HistoryPaused(paused) => {
                self.set_recent_paused(paused);
                Vec::new()
            }
            TrayEvent::Lock => {
                self.lock_now();
                Vec::new()
            }
            TrayEvent::TakeScreenshot => self.take_screenshot(),
            TrayEvent::Quit => self.quit(),
            // Flushed by the host on the tray thread before an event could reach here
            // (`session_end`); the controller has nothing to add.
            TrayEvent::SessionEnding => Vec::new(),
            TrayEvent::IconPresent(present) => {
                // With an icon in the notification area closing the Panel hides it (when
                // `close_to_tray` is on); without one nothing could bring it back, so closing
                // quits. The icon comes and goes (Explorer restarts), so this follows the tray.
                self.session.tray_available = present;
                Vec::new()
            }
        }
    }

    /// The foreground window changed: the footer and the use label follow it. While the Picker
    /// or the fill form is open the Target stays what it was when they opened: they take the
    /// foreground themselves, and the window they came from is where the result goes.
    pub fn on_target_changed(&mut self) {
        if self.picker.is_none() && self.fill.is_none() {
            self.model.set_target(self.target.current());
        }
    }

    /// [`on_target_changed`](Self::on_target_changed) with the probe already made: one foreground
    /// change asks the system for the Target once (each probe is a process query and, for some apps,
    /// a UI Automation call that may wait), not once for each decision it feeds.
    fn apply_target(&mut self, now: Option<snipdeck_platform::route::Target>) {
        if self.picker.is_none() && self.fill.is_none() {
            self.model.set_target(now);
        }
    }

    /// The foreground window changed: the Target follows it (see
    /// [`on_target_changed`](Self::on_target_changed)), and an unpinned Panel hides when
    /// "Hide the Panel when I click away" is on. Only the Panel does this: the Main window,
    /// Settings and the editors are ordinary windows that stay until closed.
    pub fn on_foreground_changed(&mut self) -> Vec<Effect> {
        // The eyedropper's overlay, then whatever was under the pick point, takes the foreground
        // for a moment: the Target stays where the user was and the Panel comes back on its own.
        if self.eyedropping {
            return Vec::new();
        }
        // A held reveal ends with the focus: the key release goes to the window that has the
        // focus now (Alt+Tab away from the Panel), so it never arrives here.
        self.panel_revealed = None;
        self.panel_viewer = None;
        self.panel_grid = false;
        // The user went to another app while the Picker or the fill form was open: they are
        // dismissed like any popup, without taking the focus back from where the user went (U6).
        // One probe for the whole event: the three decisions below all read it.
        let now = self.target.current();
        if (self.picker.is_some() || self.fill.is_some())
            && now
                .as_ref()
                .is_some_and(|now| self.model.target() != Some(now))
        {
            self.picker = None;
            // Often to look an answer up: what was typed so far is offered when a form opens again.
            self.remember_fill();
            self.fill = None;
            self.fill_erase = None;
        }
        let has_target = now.is_some();
        self.apply_target(now);
        if self.hides_on_blur(has_target) {
            // Not put away by the user (the unlock window taking the focus does this too): an
            // unlock asked for from the Panel still brings it back.
            let returns = self.lock.panel_returns();
            let effects = self.hide_with_hint();
            self.lock.set_panel_returns(returns);
            self.blur_hide = true;
            effects
        } else {
            Vec::new()
        }
    }

    /// Whether a foreground change now should hide the Panel.
    fn hides_on_blur(&self, has_target: bool) -> bool {
        self.visible
            && !self.on_top
            // A docked Panel tucks instead: its tab is how it comes back.
            && !self.dock_active()
            && self.settings.panel_hide_on_blur
            && self.may_hide_by_itself()
            // The snipping overlay takes the foreground itself; a Panel kept on screen for it stays.
            && !self.screen_clip.waiting()
            // The Picker and the fill form take the foreground themselves.
            && self.picker.is_none()
            && self.fill.is_none()
            // The tray, the desktop or the taskbar taking the foreground is no Target: the
            // user who just clicked the tray icon to open the Panel must not see it vanish.
            && has_target
            && Duration::try_from(self.clock.now().duration_since(self.shown_at))
                .is_ok_and(|since| since > BLUR_GRACE)
    }
}

fn neutral(message: ToastMessage) -> Toast {
    Toast {
        kind: ToastKind::Neutral,
        message,
    }
}

/// A short confirmation of something the user did.
fn success(message: ToastMessage) -> Toast {
    Toast {
        kind: ToastKind::Success,
        message,
    }
}

/// The toast for a move, reorder or other change the store refused: it names the cause.
fn change_failed(error: &snipdeck_store::Error) -> Toast {
    Toast {
        kind: ToastKind::Danger,
        message: ToastMessage::ChangeFailed(crate::failure::Cause::of_store(error)),
    }
}

/// A permanent delete that failed: it is one transaction, so nothing was removed.
fn delete_failed(error: &snipdeck_store::Error) -> Toast {
    Toast {
        kind: ToastKind::Danger,
        message: ToastMessage::DeleteFailed(crate::failure::Cause::of_store(error)),
    }
}

fn failed() -> Toast {
    Toast {
        kind: ToastKind::Danger,
        message: ToastMessage::Failed,
    }
}

fn policy_of(settings: &Settings) -> snipdeck_platform::route::Policy {
    snipdeck_platform::route::Policy {
        no_paste_apps: settings.no_paste_apps.clone(),
    }
}
