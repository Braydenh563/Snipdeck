//! Binds the Settings page to the [`Controller`]: copies the settings and the
//! backups into the window, and turns every callback into a change of the settings (stored by the
//! controller's quiet-time saver, see [`Controller::update_settings`]) or a call of one of the
//! controller's Settings methods (backup, restore, export, erase).
//!
//! Everything the page does to the machine goes through [`SettingsHost`], so tests run it against
//! fakes: registering the global shortcuts, the Windows start-up entry, opening a folder.
//!
//! The first half of this file is plain logic (what a shortcut may be, which program names are
//! accepted, what "DELETE" must look like, how a backup is described) and is tested without a
//! window; the second half is the Slint glue.

use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::{Rc, Weak},
};

use slint::{ComponentHandle, Global, SharedString};
use snipdeck_core::template::{FormatProblem, Lang, MAX_FORMAT_CHARS};
use snipdeck_platform::{
    chord::{Chord, ChordError, Reserved},
    clipboard_history::{self, ClipboardHistoryEntry, HistoryRead},
    command_line::AutostartStatus,
    handover::unc_server,
    pipeline::{Clipboard, Keyboard, Timing},
};
use snipdeck_portable::{
    HistoryEntry,
    backup::{self, BackupFile},
};
use snipdeck_store::Store;
use snipdeck_ui as ui;

use crate::{
    accent::AccentChoice,
    binding::{Loggable, Shown, arm_toast, model, redraw_all, register_redraw, to_i32},
    controller::{
        ArchiveEnd, Begun, Controller, HelpTopic, ImportKind, ImportPreview, ImportProblem,
        ImportSource, LeftOut, MasterProblem, MasterState, ToastPhase, ToastView, spawn_archive,
    },
    host::{self, ClipboardText, HotkeyBackend, HotkeyFailure, HotkeyProblem},
    hotkey_health::{self, HotkeyHealth},
    main_binding::{create_window, set_look},
    moment_format::{MomentChoice, MomentFormat, MomentKind},
    native_window::fit_when_settled,
    settings::{
        DockEdge, DockTrigger, HotkeyAction, Hotkeys, MainClick, PanelClick, PanelEnter,
        PanelLayout, PanelMiddleClick, PanelOpenAt, PanelSearch, PanelSwitcher, PickerSide,
        ProgramPaste, ProgramRule, RowDensity, Settings, TextSize, Theme, TrayClick,
    },
    toast::{Toast, ToastKind, ToastMessage},
    wording::{self, LANGUAGE_NAMES, LANGUAGE_TAGS},
};

// ---- What the machine is asked to do -----------------------------------------------------------

/// Why "Start with Windows" could not be changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AutostartError {
    /// The user switched Snipdeck off under Settings > Apps > Startup (the Store build): only
    /// they can switch it back on.
    #[error("Windows has the startup task switched off for this user")]
    SwitchedOff,
    /// The organisation's policy forbids it.
    #[error("policy keeps the startup task off")]
    Policy,
    /// Anything else (the log has the text).
    #[error("{0}")]
    Other(String),
}

/// What happens when [`SettingsHost::set_autostart`] is done.
pub type AutostartDone = Box<dyn FnOnce(Result<(), AutostartError>)>;

impl AutostartError {
    /// The toast that tells the user, in their language.
    #[must_use]
    pub const fn toast(&self) -> ToastMessage {
        match self {
            Self::SwitchedOff => ToastMessage::AutostartSwitchedOff,
            Self::Policy => ToastMessage::AutostartPolicy,
            Self::Other(_) => ToastMessage::AutostartFailed,
        }
    }
}

/// What Settings asks of the machine. [`SystemHost`] is the real one; tests bring a fake.
pub trait SettingsHost {
    /// The data folder, when this copy runs on a library that is not the usual one (`--data-dir`):
    /// it then changes Windows' entries only when switched on in its own Settings.
    fn other_library(&self) -> Option<String> {
        None
    }

    /// Makes `hotkeys` the registered global shortcuts: the empty ones are removed, the others
    /// registered. Returns the ones that could not be.
    fn apply_hotkeys(&self, hotkeys: &Hotkeys) -> Vec<HotkeyProblem>;

    /// The one-click alternatives for a failing shortcut: pool chords nothing holds, Snipdeck's
    /// own and other programs' alike. The real machine asks Windows; the default accepts every
    /// chord Snipdeck itself does not hold.
    fn free_alternatives(&self, hotkeys: &Hotkeys) -> Vec<String> {
        hotkey_health::alternatives(hotkeys, &mut |_| true)
    }

    /// Adds or removes the "Start with Windows" entry, then calls `done` with the outcome (or
    /// why it could not be changed) **on the UI thread**. It may call it at once, or later: the
    /// packaged build asks Windows, which can wait for the user's consent, and must not freeze
    /// the window meanwhile.
    fn set_autostart(&self, on: bool, hidden: bool, done: AutostartDone);

    /// What "Start with Windows" is now: the entry may be gone (removed outside Snipdeck) or
    /// switched off in Windows. Where there is no such entry the setting is only remembered, so
    /// it reads `On`. Never waits for Windows.
    fn autostart_status(&self) -> AutostartStatus;

    /// Gives the Panel a taskbar button, or takes it away, while the app runs.
    fn set_panel_in_taskbar(&self, on: bool);

    /// Adds Snipdeck's entries to Explorer's right-click menu (`on`) or removes them, in the
    /// words `labels`. Where there is no such menu this does nothing. `false`: the change could
    /// not be written (the registry refused it), so the menu is not as asked.
    fn set_explorer_menu(
        &self,
        on: bool,
        labels: &snipdeck_platform::explorer_menu::Labels,
    ) -> bool {
        let _ = (on, labels);
        true
    }

    /// Tells the tray icon whether a double click opens the Main window (off: a single click
    /// acts at once). Where there is no tray this does nothing.
    fn set_tray_double_click_opens(&self, on: bool) {
        let _ = on;
    }

    /// Gives the tray menu its words and the icon its hover text again after a live language
    /// change. Where there is no tray
    /// this does nothing.
    fn relabel_tray(&self, labels: snipdeck_platform::tray::TrayLabels, tooltip: &str) {
        let _ = (labels, tooltip);
    }

    /// Whether this is the Store (MSIX) build, whose library is deleted with the package
    /// ([`crate::store_data`]). The default is no.
    fn packaged(&self) -> bool {
        false
    }

    /// Shows `folder` in the file manager.
    ///
    /// # Errors
    ///
    /// The file manager could not be started.
    fn open_folder(&self, folder: &Path) -> Result<(), String>;

    /// Opens `url` (here, the Support Snipdeck page) in the default browser.
    ///
    /// # Errors
    ///
    /// The program could not be started.
    fn open_url(&self, url: &str) -> Result<(), String>;

    /// Where an export is saved when the machine has no folder dialog, if it has a Documents
    /// folder.
    fn documents_folder(&self) -> Option<PathBuf>;

    /// Asks the user for the folder an export is saved in (the file gets its dated name there).
    /// `owner` is the Settings window's native handle. The default is a machine without a
    /// dialog, which exports to [`documents_folder`](Self::documents_folder). The dialog does not
    /// block the UI: `done` gets the answer on the UI thread, later.
    fn pick_export_folder(&self, owner: Option<isize>, done: Box<dyn FnOnce(ExportFolder)>) {
        let _ = owner;
        done(ExportFolder::NoDialog);
    }

    /// Asks the user for the file (or, for [`ImportKind::Folder`], the folder) to import.
    /// `owner` is the Settings window's native handle: it is disabled while the dialog is open.
    /// `single_file` asks for one file where the source is usually a folder (an Espanso `.yml`
    /// file). `done` gets `None` when they cancelled or the machine has no dialog, on the UI
    /// thread, possibly later.
    fn pick_import(
        &self,
        kind: ImportKind,
        single_file: bool,
        owner: Option<isize>,
        done: Box<dyn FnOnce(Option<PathBuf>)>,
    );

    /// Whether this PC has a Windows clipboard history to offer as an import source (only
    /// Windows does). The source is left out of the "Import..." choices when it does not.
    fn clipboard_history_supported(&self) -> bool;

    /// Whether typed triggers can work here (they need the Windows keyboard hook). The Typing
    /// section turns its switches off and says so when this is false.
    fn typing_supported(&self) -> bool {
        cfg!(windows)
    }

    /// Reads the text entries of the Windows clipboard history. May block until Windows answers.
    fn read_clipboard_history(&self) -> HistoryRead;
}

/// What asking for the export folder came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportFolder {
    /// The user chose this folder.
    Chosen(PathBuf),
    /// The user cancelled: nothing is exported.
    Cancelled,
    /// The machine has no folder dialog (or it could not be shown): export to Documents.
    NoDialog,
}

/// Registers `hotkeys` with `backend`: a shortcut that is off is removed (which
/// [`host::register_all`] alone would leave registered), the others are registered. Returns the
/// ones that could not be.
pub fn apply_hotkeys(
    backend: &mut (impl HotkeyBackend + ?Sized),
    hotkeys: &Hotkeys,
) -> Vec<HotkeyProblem> {
    // Every id is freed first (PLATFORM-6): the service refuses a chord another id still holds,
    // so swapping two shortcuts registers one after the other only once both are free. Removing
    // one that is not there succeeds; a service that is down is reported by the registrations
    // that follow.
    for action in HotkeyAction::ALL {
        let _ = backend.unregister(host::id_of(action));
    }
    host::register_all(backend, hotkeys)
}

/// A shortcut field started (`on`) or stopped listening: Snipdeck's own shortcuts are released, and registered again
/// afterwards. Windows gives a registered chord to its owner alone, so without this a shortcut that is in use ran
/// instead of being named as taken (audit round 6, row 37). Safe to call when nothing is listening.
pub(crate) fn listen_for_hotkey<C, K, T>(
    controller: &RefCell<Controller<Store, C, K, T>>,
    host: &dyn SettingsHost,
    on: bool,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let (was, paused, hotkeys) = {
        let mut ctl = controller.borrow_mut();
        let was = ctl.hotkey_recording();
        ctl.set_hotkey_recording(on);
        (was, ctl.hotkeys_paused(), ctl.settings().hotkeys.clone())
    };
    if was == on || paused {
        return;
    }
    if on {
        // Nothing to register, so nothing can fail.
        let _ = host.apply_hotkeys(&no_hotkeys(&hotkeys));
    } else {
        let problems = host.apply_hotkeys(&hotkeys);
        controller.borrow_mut().set_hotkey_problems(&problems);
        redraw_all();
    }
}

/// The page closes with its owner: a waiting shortcut test ends, and the shortcuts a listening field released come back
/// as soon as the controller is free. True when it is free now.
fn end_shortcut_work<C, K, T>(
    controller: &Weak<RefCell<Controller<Store, C, K, T>>>,
    host: &Rc<dyn SettingsHost>,
) -> bool
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let free = controller
        .upgrade()
        .and_then(|c| c.try_borrow_mut().ok().map(|mut c| c.stop_hotkey_test()))
        .is_some();
    let (controller, host) = (controller.clone(), Rc::clone(host));
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        if let Some(ctl) = controller.upgrade() {
            listen_for_hotkey(&ctl, host.as_ref(), false);
        }
    });
    free
}

/// `hotkeys` with every shortcut off.
pub(crate) fn no_hotkeys(hotkeys: &Hotkeys) -> Hotkeys {
    HotkeyAction::ALL
        .into_iter()
        .fold(hotkeys.clone(), |h, action| without_hotkey(&h, action))
}

/// Gives the Panel's window a taskbar button or takes it away (set by the app's `main`, which
/// owns the Panel window).
pub type PanelTaskbar = Rc<dyn Fn(bool)>;

/// The real machine: the hotkey service the host started, the registry, the file manager, the
/// Panel's window.
pub struct SystemHost {
    hotkeys: Rc<RefCell<Box<dyn HotkeyBackend>>>,
    panel_taskbar: PanelTaskbar,
    tray: Option<SharedTray>,
    /// The alternatives found for one set of held chords: probing asks Windows, and the page is
    /// drawn often. Forgotten when the hotkeys are applied.
    alternatives: RefCell<Option<(Hotkeys, Vec<String>)>>,
    /// See [`SettingsHost::other_library`].
    other_library: Option<String>,
}

/// The tray the host shares (none off Windows or when it failed to start).
pub type SharedTray = Rc<RefCell<Option<Box<dyn snipdeck_platform::tray::Tray>>>>;

impl SystemHost {
    /// A host that registers shortcuts with `hotkeys` and changes the Panel's taskbar button
    /// with `panel_taskbar`.
    #[must_use]
    pub fn new(hotkeys: Rc<RefCell<Box<dyn HotkeyBackend>>>, panel_taskbar: PanelTaskbar) -> Self {
        #[cfg(windows)]
        if snipdeck_platform::windows::package::is_packaged() {
            // Read the startup task's state in the background, so the first look at Settings
            // knows it without waiting.
            snipdeck_platform::windows::package::refresh_startup_task();
        }
        Self {
            hotkeys,
            panel_taskbar,
            tray: None,
            alternatives: RefCell::new(None),
            other_library: None,
        }
    }

    /// The same host for a copy on `folder`, a library that is not the usual one (see
    /// [`crate::paths::other_library`]).
    #[must_use]
    pub fn on_library(mut self, folder: Option<String>) -> Self {
        self.other_library = folder;
        self
    }

    /// The same host that also tells `tray` about the double-click choice.
    #[must_use]
    pub fn with_tray(mut self, tray: SharedTray) -> Self {
        self.tray = Some(tray);
        self
    }
}

impl SettingsHost for SystemHost {
    fn other_library(&self) -> Option<String> {
        self.other_library.clone()
    }

    fn apply_hotkeys(&self, hotkeys: &Hotkeys) -> Vec<HotkeyProblem> {
        *self.alternatives.borrow_mut() = None;
        apply_hotkeys(&mut **self.hotkeys.borrow_mut(), hotkeys)
    }

    fn free_alternatives(&self, hotkeys: &Hotkeys) -> Vec<String> {
        if let Some((for_hotkeys, found)) = &*self.alternatives.borrow()
            && for_hotkeys == hotkeys
        {
            return found.clone();
        }
        let found = hotkey_health::alternatives(hotkeys, &mut |text| {
            text.parse::<Chord>()
                .is_ok_and(|chord| self.hotkeys.borrow_mut().probe(chord).is_ok())
        });
        *self.alternatives.borrow_mut() = Some((hotkeys.clone(), found.clone()));
        found
    }

    fn set_autostart(&self, on: bool, hidden: bool, done: AutostartDone) {
        #[cfg(windows)]
        {
            use snipdeck_platform::{startup_task::Blocked, windows::package};
            if package::is_packaged() {
                // The package's startup task cannot carry `--hidden`: `main` reads the saved
                // "When Windows starts" choice instead. Windows answers on its own thread,
                // possibly after a consent prompt: the answer is picked up on the UI thread.
                let _ = hidden;
                let back = crate::ui_thread::back_on_ui(done);
                package::request_startup_task(on, move |result| {
                    back(result.map_err(|e| match e {
                        package::TaskError::Blocked(Blocked::ByUser) => AutostartError::SwitchedOff,
                        package::TaskError::Blocked(Blocked::ByPolicy) => AutostartError::Policy,
                        package::TaskError::Os(e) => AutostartError::Other(e.to_string()),
                    }));
                });
                return;
            }
            let result = std::env::current_exe()
                .map_err(|e| AutostartError::Other(e.to_string()))
                .and_then(|exe| {
                    snipdeck_platform::windows::autostart::set_enabled(
                        &exe,
                        if hidden { "--hidden" } else { "" },
                        on,
                    )
                    .map_err(|e| AutostartError::Other(e.to_string()))
                });
            done(result);
        }
        #[cfg(not(windows))]
        {
            // Only Windows has the entry; elsewhere the setting is just remembered.
            let _ = (on, hidden);
            done(Ok(()));
        }
    }

    fn autostart_status(&self) -> AutostartStatus {
        #[cfg(windows)]
        {
            use snipdeck_platform::windows::package;
            if package::is_packaged() {
                // Whatever was read last; a fresh read (throttled) lands for the next look.
                package::refresh_startup_task();
                package::startup_task_status()
            } else {
                snipdeck_platform::windows::autostart::status()
            }
        }
        #[cfg(not(windows))]
        {
            AutostartStatus::On
        }
    }

    fn set_panel_in_taskbar(&self, on: bool) {
        (self.panel_taskbar)(on);
    }

    fn set_explorer_menu(
        &self,
        on: bool,
        labels: &snipdeck_platform::explorer_menu::Labels,
    ) -> bool {
        crate::platform::set_explorer_menu(on, labels)
    }

    fn set_tray_double_click_opens(&self, on: bool) {
        let Some(tray) = &self.tray else {
            return;
        };
        if let Ok(mut guard) = tray.try_borrow_mut()
            && let Some(tray) = guard.as_mut()
            && let Err(e) = tray.set_double_click_opens(on)
        {
            crate::trace!("tray double click: {e}");
        }
    }

    fn relabel_tray(&self, labels: snipdeck_platform::tray::TrayLabels, tooltip: &str) {
        let Some(tray) = &self.tray else {
            return;
        };
        if let Ok(mut guard) = tray.try_borrow_mut()
            && let Some(tray) = guard.as_mut()
            && let Err(e) = tray
                .set_labels(labels)
                .and_then(|()| tray.set_tooltip(tooltip))
        {
            crate::warn!("cannot relabel the tray menu: {e}");
        }
    }

    fn open_folder(&self, folder: &Path) -> Result<(), String> {
        crate::help_binding::launch(folder.as_os_str())
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        crate::help_binding::launch(std::ffi::OsStr::new(url))
    }

    fn documents_folder(&self) -> Option<PathBuf> {
        crate::paths::documents_folder()
    }

    fn packaged(&self) -> bool {
        crate::platform::is_packaged()
    }

    fn pick_export_folder(&self, owner: Option<isize>, done: Box<dyn FnOnce(ExportFolder)>) {
        #[cfg(windows)]
        {
            use snipdeck_platform::file_dialog::PickKind;
            let Some(picker) = crate::platform::file_picker() else {
                done(ExportFolder::NoDialog);
                return;
            };
            let back = crate::ui_thread::back_on_ui(done);
            picker.pick(
                PickKind::Folder,
                owner,
                Box::new(move |answer| {
                    back(match answer {
                        Ok(Some(folder)) => ExportFolder::Chosen(folder),
                        Ok(None) => ExportFolder::Cancelled,
                        Err(_) => ExportFolder::NoDialog,
                    });
                }),
            );
        }
        #[cfg(not(windows))]
        {
            // Only Windows has a file dialog.
            let _ = owner;
            done(ExportFolder::NoDialog);
        }
    }

    fn pick_import(
        &self,
        kind: ImportKind,
        single_file: bool,
        owner: Option<isize>,
        done: Box<dyn FnOnce(Option<PathBuf>)>,
    ) {
        #[cfg(windows)]
        {
            let Some(picker) = crate::platform::file_picker() else {
                done(None);
                return;
            };
            let back = crate::ui_thread::back_on_ui(done);
            picker.pick(
                pick_kind(kind, single_file),
                owner,
                Box::new(move |answer| back(answer.ok().flatten())),
            );
        }
        #[cfg(not(windows))]
        {
            // Only Windows has a file dialog.
            let _ = (kind, single_file, owner);
            done(None);
        }
    }

    fn clipboard_history_supported(&self) -> bool {
        cfg!(windows)
    }

    fn read_clipboard_history(&self) -> HistoryRead {
        // The WinRT call runs on a worker thread and the wait is capped at two seconds (audit 5
        // M22); an error, a timeout included, is the history being unreadable, which the preview
        // words like a refusal.
        clipboard_history::read_current_session().unwrap_or(HistoryRead::AccessDenied)
    }
}

/// The platform layer's history entries as the importer takes them.
fn history_entries(entries: Vec<ClipboardHistoryEntry>) -> Vec<HistoryEntry> {
    entries
        .into_iter()
        .map(|e| HistoryEntry {
            // Windows keeps marked passwords out of the history; an unmarked one must not
            // become an ordinary item.
            looks_secret: crate::paste_create::looks_secret(&e.text).is_some(),
            text: e.text,
            timestamp: e.timestamp,
        })
        .collect()
}

/// The dialog an import choice opens: files filtered by the source's extension, or the folder
/// picker. `single_file` is the Espanso choice that takes one `.yml` file instead of a folder.
#[must_use]
pub const fn pick_kind(
    kind: ImportKind,
    single_file: bool,
) -> snipdeck_platform::file_dialog::PickKind {
    use snipdeck_platform::file_dialog::PickKind;
    match kind {
        ImportKind::Espanso if single_file => PickKind::Yaml,
        ImportKind::Snipdeck => PickKind::Snipdeck,
        ImportKind::Ditto => PickKind::Ditto,
        ImportKind::CopyQ => PickKind::CopyQ,
        ImportKind::Folder | ImportKind::Espanso => PickKind::Folder,
        ImportKind::Beeftext => PickKind::Beeftext,
        ImportKind::TextExpander | ImportKind::PhraseExpress => PickKind::Csv,
    }
}

// ---- Logic -------------------------------------------------------------------------------------

/// What the user must type to erase the library, exactly (the page shows the same word).
pub const ERASE_WORD: &str = "DELETE";

/// Whether `typed` is the confirmation for "Erase library": exactly [`ERASE_WORD`], nothing else
/// (no other case, no spaces around it).
#[must_use]
pub fn erase_confirmed(typed: &str) -> bool {
    typed == ERASE_WORD
}

/// Why a recorded shortcut was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyRefusal {
    /// The text is not a shortcut Windows can register.
    NotAShortcut,
    /// Another Snipdeck action has it already.
    UsedBy(HotkeyAction),
    /// Windows or another program refused it.
    Refused(HotkeyFailure),
    /// A chord every program or Windows itself relies on (copy, paste, `Alt+Tab`).
    Reserved(Reserved),
}

/// `current` with `action` set to `combo` ("Ctrl+Alt+V").
///
/// # Errors
///
/// [`HotkeyRefusal::NotAShortcut`] for text that is not a valid shortcut, and
/// [`HotkeyRefusal::UsedBy`] when another action has the same one.
pub fn with_hotkey(
    current: &Hotkeys,
    action: HotkeyAction,
    combo: &str,
) -> Result<Hotkeys, HotkeyRefusal> {
    let chord: Chord = combo.parse().map_err(|e| match e {
        ChordError::Reserved(why) => HotkeyRefusal::Reserved(why),
        _ => HotkeyRefusal::NotAShortcut,
    })?;
    if let Some(other) = HotkeyAction::ALL
        .into_iter()
        .find(|a| *a != action && current.chord(*a) == Some(chord))
    {
        return Err(HotkeyRefusal::UsedBy(other));
    }
    let mut next = current.clone();
    *next.slot(action) = chord.to_string();
    Ok(next)
}

/// `current` with `action` switched off.
#[must_use]
pub fn without_hotkey(current: &Hotkeys, action: HotkeyAction) -> Hotkeys {
    let mut next = current.clone();
    next.slot(action).clear();
    next
}

/// The longest program file name the lists take.
pub const MAX_PROGRAM_NAME: usize = 64;
/// The most programs one list holds.
pub const MAX_PROGRAMS: usize = 100;

/// Why a program name was not added to "Never paste into" or "Never keep copies from".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramRefusal {
    /// Nothing was typed.
    Empty,
    /// A path, not a file name.
    HasPath,
    /// Already in the list (the list ignores case).
    Listed(String),
    /// Longer than [`MAX_PROGRAM_NAME`] characters.
    TooLong,
    /// The list already holds [`MAX_PROGRAMS`].
    Full,
}

/// `apps` with `typed` added, in the form the list keeps (trimmed, lower case).
///
/// # Errors
///
/// See [`ProgramRefusal`].
pub fn with_program(apps: &[String], typed: &str) -> Result<Vec<String>, ProgramRefusal> {
    let name = typed.trim().to_ascii_lowercase();
    if name.is_empty() {
        return Err(ProgramRefusal::Empty);
    }
    if name.contains(['/', '\\', ':']) {
        return Err(ProgramRefusal::HasPath);
    }
    if name.chars().count() > MAX_PROGRAM_NAME {
        return Err(ProgramRefusal::TooLong);
    }
    if apps.contains(&name) {
        return Err(ProgramRefusal::Listed(name));
    }
    if apps.len() >= MAX_PROGRAMS {
        return Err(ProgramRefusal::Full);
    }
    let mut next = apps.to_vec();
    next.push(name);
    Ok(next)
}

/// A backup row's `kind` for a file another library wrote (listed so it can be restored).
const KIND_OTHER_LIBRARY: i32 = 5;

/// A backup row's tag as the page takes it: 0 none, 1 daily, 2 weekly, 3 monthly, 4 manual.
fn kind_code(kind: Option<backup::Kind>) -> i32 {
    match kind {
        None => 0,
        Some(backup::Kind::Daily) => 1,
        Some(backup::Kind::Weekly) => 2,
        Some(backup::Kind::Monthly) => 3,
        Some(backup::Kind::Manual) => 4,
    }
}

/// A backup row's name: its date, and the time of day with seconds when it has one (a manual backup), so two backups
/// of one day, even of one minute, are told apart.
fn backup_label(date: jiff::civil::Date, time: Option<backup::TimeOfDay>) -> String {
    match time {
        Some((hour, minute, second)) => format!("{date} {hour:02}:{minute:02}:{second:02}"),
        None => date.to_string(),
    }
}

/// A size for a list: "812 B", "34 KB", "1.4 MB".
#[must_use]
pub fn human_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    if bytes < KB {
        format!("{bytes} B")
    } else if bytes < MB {
        format!("{} KB", bytes.div_ceil(KB))
    } else {
        let tenths = bytes.saturating_mul(10) / MB;
        format!("{}.{} MB", tenths / 10, tenths % 10)
    }
}

/// The chips of a shortcut's text: `Ctrl+Alt+V` is `Ctrl`, `Alt`, `V` (and `Ctrl++` is `Ctrl`, `+`).
#[must_use]
pub fn key_chips(value: &str) -> Vec<String> {
    if value.is_empty() {
        return Vec::new();
    }
    // As the user's keyboard prints it (a German layout shows `Ü` for the `;` key).
    let label = value
        .parse::<Chord>()
        .map_or_else(|_| value.to_owned(), |chord| chord.label());
    let value = label.as_str();
    let (rest, plus) = value
        .strip_suffix("++")
        .map_or((value, false), |rest| (rest, true));
    let mut chips: Vec<String> = rest.split('+').map(str::to_owned).collect();
    if plus {
        chips.push("+".to_owned());
    }
    chips
}

/// What [`try_register`] found.
pub(crate) enum Registered {
    /// "Pause shortcuts" is on: nothing was registered; the chords in force are at resume.
    Paused,
    /// `next` is registered. These are the shortcuts that are still (or newly) refused, `action`'s
    /// not among them: every chord is freed and registered again, so a row that failed before may
    /// work now and another may have started to fail (audit 5 bindings 5).
    Done(Vec<HotkeyProblem>),
    /// `action`'s shortcut was refused: the old ones are back and this is why.
    Refused(HotkeyFailure),
}

/// Registers `next` with the system (unless "Pause shortcuts" is on, `paused`, when the chords in
/// force are registered at resume). If `action`'s shortcut is refused the old ones are put back
/// and the reason is returned. Shared by Settings and the welcome tour.
pub(crate) fn try_register(
    host: &dyn SettingsHost,
    paused: bool,
    action: HotkeyAction,
    current: &Hotkeys,
    next: &Hotkeys,
) -> Registered {
    if paused {
        return Registered::Paused;
    }
    let problems = host.apply_hotkeys(next);
    if let Some(problem) = problems.iter().find(|p| p.action == action) {
        let failure = problem.failure;
        let _ = host.apply_hotkeys(current);
        return Registered::Refused(failure);
    }
    Registered::Done(problems)
}

/// Keeps one timer running while changed settings wait for their quiet time: when it fires
/// the controller writes them if they are due (its clock decides) and the timer is armed again
/// (by the redraw that follows) for whatever is still waiting. `armed` is the window's flag that
/// a timer is running. Shared by Settings and the welcome tour.
pub(crate) fn arm_settings_save<C, K, T>(
    controller: &Rc<RefCell<Controller<Store, C, K, T>>>,
    armed: &Rc<Cell<bool>>,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    if armed.get() {
        return;
    }
    let Some(wait) = controller.borrow().settings_wait() else {
        return;
    };
    armed.set(true);
    let (controller, armed) = (Rc::downgrade(controller), Rc::clone(armed));
    slint::Timer::single_shot(wait, move || {
        armed.set(false);
        let Some(controller) = controller.upgrade() else {
            return;
        };
        controller.borrow_mut().save_settings_if_due();
        redraw_all();
    });
}

/// Names of the actions in English, for the diagnostic report and the headless demo, which are
/// English by design. The words a person sees come from [`action_text`].
pub(crate) const fn action_name(action: HotkeyAction) -> &'static str {
    match action {
        HotkeyAction::TogglePanel => "Show or hide the Panel",
        HotkeyAction::Picker => "Open the Picker",
        HotkeyAction::Capture => "Quick capture",
        HotkeyAction::PasteNext => "Paste next",
        HotkeyAction::PasteBack => "Paste previous",
        HotkeyAction::PasteRestart => "Paste from the first",
    }
}

/// The name of an action in the language selected for the UI, for the message when two share a
/// shortcut. `window` is any window of the UI.
pub(crate) fn action_text<C>(window: &C, action: HotkeyAction) -> String
where
    for<'a> ui::FormTexts<'a>: slint::Global<'a, C>,
{
    let t = ui::FormTexts::get(window);
    match action {
        HotkeyAction::TogglePanel => t.invoke_action_toggle_panel(),
        HotkeyAction::Picker => t.invoke_action_picker(),
        HotkeyAction::Capture => t.invoke_action_capture(),
        HotkeyAction::PasteNext => t.invoke_action_paste_next(),
        HotkeyAction::PasteBack => t.invoke_action_paste_back(),
        HotkeyAction::PasteRestart => t.invoke_action_paste_restart(),
    }
    .into()
}

/// The slot of `kind` in the page's three-entry arrays.
fn moment_slot(kind: MomentKind) -> usize {
    MomentKind::ALL
        .iter()
        .position(|k| *k == kind)
        .unwrap_or_default()
}

fn moment_kind(index: i32) -> Option<MomentKind> {
    usize::try_from(index)
        .ok()
        .and_then(|i| MomentKind::ALL.get(i).copied())
}

/// Why a custom date or time pattern was refused, in the language selected for the UI.
fn moment_problem_text<C>(window: &C, problem: FormatProblem) -> String
where
    for<'a> ui::FormTexts<'a>: slint::Global<'a, C>,
{
    let t = ui::FormTexts::get(window);
    match problem {
        FormatProblem::Empty => t.invoke_moment_empty(),
        FormatProblem::TooLong => t.invoke_moment_too_long(to_i32(MAX_FORMAT_CHARS)),
        FormatProblem::TrailingPercent => t.invoke_moment_trailing_percent(),
        FormatProblem::UnknownSpecifier(c) => t.invoke_moment_unknown(c.to_string().into()),
    }
    .into()
}

pub(crate) fn hotkey_refusal_text<C>(window: &C, refusal: HotkeyRefusal, combo: &str) -> String
where
    for<'a> ui::FormTexts<'a>: slint::Global<'a, C>,
{
    let t = ui::FormTexts::get(window);
    match refusal {
        HotkeyRefusal::NotAShortcut => t.invoke_hotkey_not_a_shortcut(),
        HotkeyRefusal::UsedBy(other) => {
            t.invoke_hotkey_used_by(combo.into(), action_text(window, other).into())
        }
        HotkeyRefusal::Refused(HotkeyFailure::InUse) => t.invoke_hotkey_in_use(combo.into()),
        HotkeyRefusal::Refused(HotkeyFailure::OwnAction) => {
            t.invoke_hotkey_own_action(combo.into())
        }
        HotkeyRefusal::Refused(HotkeyFailure::Invalid) => t.invoke_hotkey_invalid(combo.into()),
        HotkeyRefusal::Refused(HotkeyFailure::Refused(code)) => {
            t.invoke_hotkey_refused(combo.into(), i32::try_from(code).unwrap_or(i32::MAX))
        }
        HotkeyRefusal::Refused(HotkeyFailure::Unavailable) => t.invoke_hotkey_unavailable(),
        HotkeyRefusal::Reserved(Reserved::Clipboard) => {
            t.invoke_hotkey_reserved_clipboard(combo.into())
        }
        HotkeyRefusal::Reserved(Reserved::BareFunctionKey) => {
            t.invoke_hotkey_reserved_bare_function_key(combo.into())
        }
        HotkeyRefusal::Reserved(Reserved::Menu) => t.invoke_hotkey_reserved_menu(combo.into()),
        HotkeyRefusal::Reserved(Reserved::System) => t.invoke_hotkey_reserved_system(combo.into()),
    }
    .into()
}

/// The words for a row's [`RowNote`]; empty for none.
fn note_text<C>(window: &C, note: Option<RowNote>, combo: &str) -> String
where
    for<'a> ui::FormTexts<'a>: slint::Global<'a, C>,
{
    match note {
        None => String::new(),
        Some(RowNote::Failed(failure)) => {
            hotkey_refusal_text(window, HotkeyRefusal::Refused(failure), combo)
        }
    }
}

fn program_refusal_text<C>(window: &C, refusal: &ProgramRefusal) -> String
where
    for<'a> ui::FormTexts<'a>: slint::Global<'a, C>,
{
    let t = ui::FormTexts::get(window);
    match refusal {
        ProgramRefusal::Empty => return String::new(),
        ProgramRefusal::HasPath => t.invoke_program_has_path(),
        ProgramRefusal::Listed(name) => t.invoke_program_listed(name.as_str().into()),
        ProgramRefusal::TooLong => {
            t.invoke_program_too_long(i32::try_from(MAX_PROGRAM_NAME).unwrap_or(i32::MAX))
        }
        ProgramRefusal::Full => {
            t.invoke_program_full(i32::try_from(MAX_PROGRAMS).unwrap_or(i32::MAX))
        }
    }
    .into()
}

// ---- What the page shows -----------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct HotkeyRow {
    keys: Vec<String>,
    value: String,
    conflict: String,
    /// Shown when `conflict` is empty: why the chord in force does nothing.
    note: Option<RowNote>,
    /// What the health line says (see `HotkeySetting.state` in the page).
    state: i32,
    /// Chords offered one click away while the shortcut fails or a new one was refused.
    alternatives: Vec<String>,
}

/// Why a stored shortcut does nothing, shown on its Settings row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowNote {
    /// Windows refused it at the last registration (start-up or resume).
    Failed(HotkeyFailure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BackupLine {
    date: String,
    size: String,
    /// Why it is kept: 0 none, 1 daily, 2 weekly, 3 monthly, 4 manual.
    kind: i32,
}

/// An import waiting for the user's answer: what was chosen and what a dry run said about it.
#[derive(Debug, Clone)]
struct PendingImport {
    source: ImportSource,
    /// A backup being restored, not a file imported: the confirm button says Restore.
    restore: bool,
    /// The file or folder name, or the backup's date: what the page's title names.
    name: String,
    outcome: Result<ImportPreview, ImportProblem>,
}

/// The preview as the page draws it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct ImportLines {
    open: bool,
    name: String,
    restore: bool,
    /// Why the import cannot go ahead; worded when drawn, in the UI's language.
    problem: Option<ImportProblem>,
    boards: i32,
    lists: i32,
    items: i32,
    duplicates: i32,
    in_trash: i32,
    triggers: i32,
    trigger_list: String,
    warnings: Vec<snipdeck_portable::Warning>,
    more: i32,
    left_out: Option<LeftOut>,
}

/// The first triggers, as one line; `, ...` when there are more.
fn trigger_line(codes: &[String], total: usize) -> String {
    let shown = codes.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
    if total > codes.len().min(8) {
        format!("{shown}, ...")
    } else {
        shown
    }
}

/// How many warnings the preview lists; the rest are counted.
const WARNINGS_SHOWN: usize = 6;

/// Unreadable items the master password form names; more are counted.
const MASTER_UNREADABLE_SHOWN: usize = 5;

impl ImportLines {
    fn of(pending: Option<&PendingImport>) -> Self {
        let Some(pending) = pending else {
            return Self::default();
        };
        let mut lines = Self {
            open: true,
            name: pending.name.clone(),
            restore: pending.restore,
            ..Self::default()
        };
        match &pending.outcome {
            Err(problem) => lines.problem = Some(*problem),
            Ok(p) => {
                lines.boards = to_i32(p.boards);
                lines.lists = to_i32(p.lists);
                lines.items = to_i32(p.items);
                lines.duplicates = to_i32(p.duplicates);
                lines.in_trash = to_i32(p.in_trash);
                lines.triggers = to_i32(p.triggers_total);
                lines.trigger_list = trigger_line(&p.triggers, p.triggers_total);
                lines.warnings = p.warnings.iter().take(WARNINGS_SHOWN).cloned().collect();
                lines.left_out = p.left_out;
                lines.more =
                    to_i32(p.warnings.len().saturating_sub(WARNINGS_SHOWN) + p.warnings_dropped);
            }
        }
        lines
    }
}

/// Everything the page shows, built from the controller and the page's own state. Compared with
/// the last one drawn so a redraw sets only what changed (re-setting a model would reset the
/// page's scroll and a recorder that is waiting for keys).
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one field per switch the page shows; they are independent settings, not a state"
)]
struct PageView {
    look: snipdeck_platform::system_look::SystemLook,
    accent: Option<crate::accent::Accent>,
    accent_index: i32,
    text_size_index: i32,
    hotkeys: Vec<HotkeyRow>,
    theme_index: i32,
    row_density_index: i32,
    /// For `{date}`, `{time}` and `{datetime}` (`MomentKind::ALL` order): the chosen row, the
    /// custom pattern shown, why it was refused, and the live preview of each choice.
    moment_index: [i32; 3],
    moment_custom: [String; 3],
    moment_error: [String; 3],
    moment_previews: [Vec<String>; 3],
    picker_side_index: i32,
    panel_layout_index: i32,
    panel_search_index: i32,
    panel_switcher_index: i32,
    show_numbers: bool,
    show_symbols_tab: bool,
    show_colours_tab: bool,
    colour_copy_on_pick: bool,
    tray_click_index: i32,
    tray_double_click_opens: bool,
    panel_open_at_index: i32,
    panel_open_at_enabled: bool,
    panel_hide_after_use_index: i32,
    panel_click_index: i32,
    panel_middle_click_index: i32,
    panel_enter_index: i32,
    main_click_index: i32,
    panel_start_visible_index: i32,
    language_index: i32,
    autostart: bool,
    /// Registered, but switched off in Windows (Task Manager, Settings > Apps > Startup).
    autostart_off_in_windows: bool,
    other_library: bool,
    close_to_tray: bool,
    explorer_menu: bool,
    panel_in_taskbar: bool,
    panel_hide_on_blur: bool,
    screenshot_keep_panel: bool,
    picker_app_first: bool,
    dock_full_edge: bool,
    recent_history: bool,
    recent_keep_unknown_source: bool,
    expand_triggers: bool,
    suggest_triggers: bool,
    reduce_motion: bool,
    panel_width: i32,
    dock_edge_index: i32,
    dock_trigger_index: i32,
    dock_hover_delay: i32,
    dock_leave_delay: i32,
    backups_keep: i32,
    trash_days: i32,
    clipboard_clear_secs: i32,
    recent_max_entries: i32,
    recent_max_days: i32,
    /// How many entries Recent holds now (what a switch-off would offer to clear).
    recent_count: i32,
    idle_lock_minutes: i32,
    paste_rules: Vec<(String, i32)>,
    paste_rule_error: String,
    no_history_apps: Vec<String>,
    no_history_error: String,
    /// 0 = no key protection on this machine, 1 = no master password, 2 = one is set.
    master_state: i32,
    master_locked: bool,
    hello_offered: bool,
    hello_unlock: bool,
    has_data_folder: bool,
    backups: Vec<BackupLine>,
    last_backup: String,
    last_backup_size: String,
    last_backup_items: i32,
    backup_folder: String,
    backup_folder_default: bool,
    backup_folder_network: bool,
    backup_folder_sync: String,
    backups_removed: i32,
    import: ImportLines,
    toast: Option<ToastView>,
}

thread_local! {
    /// How many backup files the page has opened to count their items (a test reads it).
    static ARCHIVE_CHECKS: Cell<usize> = const { Cell::new(0) };
}

/// How many backup files this thread's Settings page has opened so far (for the regression test
/// that a page opens each backup once).
#[must_use]
pub fn archive_checks() -> usize {
    ARCHIVE_CHECKS.with(Cell::get)
}

/// What a scan of the backup folder found (built on a worker).
struct BackupScan {
    /// This library's backups, newest first.
    found: Vec<BackupFile>,
    /// Another library's (a new install has a new id, so a kept folder's files are all "foreign"):
    /// listed after `found` so they can be restored, but never counted, kept or pruned with it.
    foreign: Vec<BackupFile>,
    kinds: Vec<Option<backup::Kind>>,
    last: Option<(BackupFile, usize)>,
    checked: Vec<(BackupFile, Option<usize>)>,
    /// How many archives were opened (the test counter's step).
    opened: usize,
}

/// Backup files whose delete is queued for the next worker (see `rescan_backups`).
static BACKUP_DELETES: std::sync::Mutex<Vec<(std::path::PathBuf, BackupFile)>> =
    std::sync::Mutex::new(Vec::new());

fn lock_deletes() -> std::sync::MutexGuard<'static, Vec<(std::path::PathBuf, BackupFile)>> {
    BACKUP_DELETES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Lists `folder` (`listed` is false without a data folder: nothing is listed) and finds the
/// newest file that opens. Each file is opened once: `checked` holds the ones read before.
fn scan_backups(
    folder: &std::path::Path,
    listed: bool,
    library: Option<&str>,
    mut checked: Vec<(BackupFile, Option<usize>)>,
    keep: usize,
    today: jiff::civil::Date,
) -> BackupScan {
    let (found, foreign) = if listed {
        // Another library's backups in a shared folder are not this library's: they are set apart
        // (retention, the last-backup line and the policy rows never see them), but still listed.
        let all = backup::list_backups(folder).unwrap_or_default();
        all.into_iter().partition(|f| !f.is_foreign_to(library))
    } else {
        (Vec::new(), Vec::new())
    };
    // The newest file that opens: its size and item count are the "last backup" line's, and a
    // cut-off newest file never stands for a good one.
    let mut last = None;
    let mut opened = 0;
    for file in &found {
        let items = if let Some((_, items)) = checked.iter().find(|(f, _)| f == file) {
            *items
        } else {
            opened += 1;
            let items =
                snipdeck_portable::check_archive_path(&file.path, snipdeck_portable::Depth::Counts)
                    .ok()
                    .map(|s| s.items);
            checked.push((file.clone(), items));
            items
        };
        if let Some(items) = items {
            last = Some((file.clone(), items));
            break;
        }
    }
    checked.retain(|(f, _)| found.contains(f));
    BackupScan {
        kinds: backup::kinds(&found, keep, today),
        found,
        foreign,
        last,
        checked,
        opened,
    }
}

/// What the page remembers between redraws: the reasons things were refused, and the backups on disk.
#[derive(Default)]
struct PageState {
    hotkey_conflicts: [String; HotkeyAction::ALL.len()],
    paste_rule_error: String,
    no_history_error: String,
    /// Why the custom pattern typed for `{date}`, `{time}` and `{datetime}` was refused; empty
    /// when it was taken.
    moment_error: [String; 3],
    /// What was typed in a custom pattern box that was refused (the saved pattern stays).
    moment_draft: [Option<String>; 3],
    /// This library's backups, then another library's (from `own_backups` on).
    backups: Vec<BackupFile>,
    own_backups: usize,
    /// Why each of `backups` is kept (same order).
    backup_kinds: Vec<Option<backup::Kind>>,
    /// The newest readable backup and its item count (read from its manifest), when there is one:
    /// the "last backup" line's date, size and count all come from this one file.
    last_backup: Option<(BackupFile, usize)>,
    /// Backups already opened to count their items, with the count (`None`: unreadable). A file is
    /// the same file while its name and size agree, so the page opens each one once, not at every
    /// bind, open and redraw.
    checked: Vec<(BackupFile, Option<usize>)>,
    /// How many older backups the last change of "keep" deleted.
    backups_removed: usize,
    import: Option<PendingImport>,
    /// A file on a network share that waits for the user's yes.
    network_file: Option<PathBuf>,
}

fn accent_index(accent: AccentChoice) -> i32 {
    AccentChoice::ALL
        .iter()
        .position(|a| *a == accent)
        .map_or(0, crate::binding::to_i32)
}

/// The "Text size" choice for `size`: 0 follows Windows, then the sizes in [`TextSize::ALL`] order.
fn text_size_index(size: TextSize) -> i32 {
    TextSize::ALL
        .iter()
        .position(|s| *s == size)
        .map_or(0, crate::binding::to_i32)
}

/// The Programs choice for `paste`: its place in [`ProgramPaste::ALL`] (Ctrl+V, Ctrl+Shift+V,
/// Shift+Insert, Never paste).
fn paste_choice_index(paste: ProgramPaste) -> i32 {
    ProgramPaste::ALL
        .iter()
        .position(|p| *p == paste)
        .map_or(0, crate::binding::to_i32)
}

/// The paste choice a Programs row's dropdown index names.
fn paste_choice_of(index: i32) -> Option<ProgramPaste> {
    usize::try_from(index)
        .ok()
        .and_then(|at| ProgramPaste::ALL.get(at))
        .copied()
}

/// What a program added in Settings > Programs starts with: the key most terminals that need a
/// different one use. The user picks the real one in the row's dropdown.
const NEW_PROGRAM_PASTE: ProgramPaste = ProgramPaste::CtrlShiftV;

/// `rules` with a rule for `typed` added (named as `with_program` words it: trimmed, lower
/// case, no repeats, no path).
///
/// # Errors
///
/// See [`ProgramRefusal`].
pub fn with_rule(rules: &[ProgramRule], typed: &str) -> Result<Vec<ProgramRule>, ProgramRefusal> {
    let names: Vec<String> = rules.iter().map(|r| r.exe.clone()).collect();
    let with = with_program(&names, typed)?;
    let mut next = rules.to_vec();
    if let Some(exe) = with.into_iter().last() {
        next.push(ProgramRule {
            exe,
            paste: NEW_PROGRAM_PASTE,
            later: crate::settings::Later::new(),
        });
    }
    Ok(next)
}

fn theme_index(theme: Theme) -> i32 {
    match theme {
        Theme::System => 0,
        Theme::Light => 1,
        Theme::Dark => 2,
    }
}

/// The "Dock to" choice for `edge`: 0 is floating, then the edges in [`DockEdge::ALL`] order.
pub(crate) fn dock_edge_index(edge: Option<DockEdge>) -> i32 {
    edge.and_then(|e| DockEdge::ALL.iter().position(|a| *a == e))
        .map_or(0, |i| to_i32(i + 1))
}

/// The edge the "Dock to" choice `index` names; `None` is floating.
pub(crate) fn dock_edge_of(index: i32) -> Option<DockEdge> {
    usize::try_from(index - 1)
        .ok()
        .and_then(|at| DockEdge::ALL.get(at))
        .copied()
}

fn dock_trigger_index(trigger: DockTrigger) -> i32 {
    DockTrigger::ALL
        .iter()
        .position(|t| *t == trigger)
        .map_or(0, to_i32)
}

/// The trigger the segment `index` names; anything else is off.
fn dock_trigger_of(index: i32) -> DockTrigger {
    usize::try_from(index)
        .ok()
        .and_then(|at| DockTrigger::ALL.get(at))
        .copied()
        .unwrap_or_default()
}

fn language_index(tag: &str) -> i32 {
    LANGUAGE_TAGS
        .iter()
        .position(|t| t.eq_ignore_ascii_case(tag))
        .map_or(0, |i| to_i32(i + 1))
}

/// Whether `text` holds the Settings search `query`: case-insensitive, every word of the query must appear.
pub(crate) fn settings_match(text: &str, query: &str) -> bool {
    let text = text.to_lowercase();
    query
        .split_whitespace()
        .all(|word| text.contains(&word.to_lowercase()))
}

/// The health line's state number (see `HotkeySetting.state` in the page).
pub(crate) fn health_state(health: Option<HotkeyHealth>, testing: bool) -> i32 {
    match health {
        None | Some(HotkeyHealth::Off) => 0,
        Some(HotkeyHealth::Paused) => 1,
        Some(HotkeyHealth::Failed(_)) => 2,
        Some(HotkeyHealth::Ready) if testing => 4,
        Some(HotkeyHealth::Ready) => 3,
        Some(HotkeyHealth::Heard) => 5,
    }
}

fn hotkey_rows<C, K, T>(
    controller: &Controller<Store, C, K, T>,
    state: &PageState,
    host: &dyn SettingsHost,
) -> Vec<HotkeyRow>
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    let settings: &Settings = controller.settings();
    HotkeyAction::ALL
        .into_iter()
        .enumerate()
        .map(|(i, action)| {
            let value = match action {
                HotkeyAction::TogglePanel => &settings.hotkeys.toggle_panel,
                HotkeyAction::Picker => &settings.hotkeys.picker,
                HotkeyAction::Capture => &settings.hotkeys.capture,
                HotkeyAction::PasteNext => &settings.hotkeys.paste_next,
                HotkeyAction::PasteBack => &settings.hotkeys.paste_back,
                HotkeyAction::PasteRestart => &settings.hotkeys.paste_restart,
            };
            let note = if value.is_empty() || controller.hotkeys_paused() {
                None
            } else {
                controller
                    .hotkey_problem(action)
                    .map(|p| RowNote::Failed(p.failure))
            };
            let conflict = state.hotkey_conflicts[i].clone();
            let health = Some(controller.hotkey_health(action));
            let alternatives = if !value.is_empty()
                && (!conflict.is_empty() || matches!(health, Some(HotkeyHealth::Failed(_))))
            {
                host.free_alternatives(&settings.hotkeys)
            } else {
                Vec::new()
            };
            HotkeyRow {
                keys: key_chips(value),
                value: value.clone(),
                conflict,
                note,
                state: health_state(health, controller.hotkey_test() == Some(action)),
                alternatives,
            }
        })
        .collect()
}

#[allow(
    clippy::too_many_lines,
    reason = "one struct literal, a line per setting; splitting it would only scatter them"
)]
fn page_view<C, K, T>(
    controller: &Controller<Store, C, K, T>,
    state: &PageState,
    has_data_folder: bool,
    host: &dyn SettingsHost,
    backup_folder: &Path,
) -> PageView
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    let settings: &Settings = controller.settings();
    let hotkeys = hotkey_rows(controller, state, host);
    let risks = snipdeck_portable::folder_risks(backup_folder);
    PageView {
        look: controller.settings_look(),
        accent: controller.accent(),
        accent_index: accent_index(settings.accent),
        text_size_index: text_size_index(settings.text_size),
        hotkeys,
        theme_index: theme_index(settings.theme),
        row_density_index: i32::from(settings.row_density == RowDensity::Compact),
        moment_index: MomentKind::ALL.map(|kind| {
            let choice = settings.moment_format(kind).choice;
            kind.choices()
                .iter()
                .position(|c| *c == choice)
                .map_or(0, to_i32)
        }),
        moment_custom: MomentKind::ALL.map(|kind| {
            state.moment_draft[moment_slot(kind)]
                .clone()
                .unwrap_or_else(|| settings.moment_format(kind).custom.clone())
        }),
        moment_error: state.moment_error.clone(),
        moment_previews: MomentKind::ALL.map(|kind| {
            let format = settings.moment_format(kind);
            kind.choices()
                .iter()
                .map(|&choice| {
                    let shown = if choice == MomentChoice::Custom {
                        format.choose(
                            kind,
                            choice,
                            Lang::of_tag(&crate::language::effective(&settings.language)),
                        )
                    } else {
                        MomentFormat {
                            choice,
                            custom: String::new(),
                        }
                    };
                    controller.moment_preview(kind, &shown)
                })
                .collect()
        }),
        picker_side_index: match settings.picker_side {
            PickerSide::Below => 0,
            PickerSide::Above => 1,
            PickerSide::Right => 2,
            PickerSide::Left => 3,
        },
        panel_layout_index: match settings.panel_layout {
            PanelLayout::List => 0,
            PanelLayout::Cards => 1,
            PanelLayout::Compact => 2,
        },
        panel_search_index: i32::from(settings.panel_search == PanelSearch::Always),
        panel_switcher_index: i32::from(settings.panel_switcher == PanelSwitcher::Menu),
        show_numbers: settings.show_numbers,
        show_symbols_tab: settings.show_symbols_tab,
        show_colours_tab: settings.show_colours_tab,
        colour_copy_on_pick: settings.colour_copy_on_pick,
        tray_click_index: i32::from(settings.tray_click == TrayClick::Main),
        tray_double_click_opens: settings.tray_double_click_opens,
        panel_open_at_index: match settings.panel_open_at {
            PanelOpenAt::Last => 0,
            PanelOpenAt::Mouse => 1,
            PanelOpenAt::Caret => 2,
        },
        // A docked Panel opens at its edge: the choice has nothing to say there.
        panel_open_at_enabled: controller.dock_edge().is_none(),
        panel_hide_after_use_index: i32::from(!settings.panel_hide_after_use),
        panel_click_index: match settings.panel_click {
            PanelClick::Single => 0,
            PanelClick::Double => 1,
            PanelClick::Paste => 2,
        },
        panel_middle_click_index: match settings.panel_middle_click {
            PanelMiddleClick::Pin => 0,
            PanelMiddleClick::Open => 1,
            PanelMiddleClick::Nothing => 2,
        },
        panel_enter_index: i32::from(settings.panel_enter == PanelEnter::Copy),
        main_click_index: i32::from(settings.main_click == MainClick::Single),
        panel_start_visible_index: i32::from(settings.panel_start_visible),
        language_index: language_index(&settings.language),
        autostart: crate::paths::windows_entry(
            settings.autostart,
            host.other_library().as_deref(),
            &settings.autostart_here,
        ) == Some(true),
        other_library: host.other_library().is_some(),
        autostart_off_in_windows: false,
        close_to_tray: settings.close_to_tray,
        explorer_menu: crate::paths::windows_entry(
            settings.explorer_menu,
            host.other_library().as_deref(),
            &settings.explorer_menu_here,
        ) == Some(true),
        panel_in_taskbar: settings.panel_in_taskbar,
        panel_hide_on_blur: settings.panel_hide_on_blur,
        screenshot_keep_panel: settings.screenshot_keep_panel,
        picker_app_first: settings.picker_app_first,
        dock_full_edge: settings.dock.full_edge,
        recent_history: settings.recent_history,
        recent_keep_unknown_source: settings.recent_keep_unknown_source,
        expand_triggers: settings.expand_triggers,
        suggest_triggers: settings.suggest_triggers,
        reduce_motion: settings.reduce_motion,
        panel_width: i32::try_from(settings.panel_width).unwrap_or(320),
        dock_edge_index: dock_edge_index(controller.dock_edge()),
        dock_trigger_index: dock_trigger_index(settings.dock.trigger),
        dock_hover_delay: i32::try_from(settings.dock.hover_delay_ms).unwrap_or(150),
        dock_leave_delay: i32::try_from(settings.dock.leave_delay_ms).unwrap_or(400),
        backups_keep: i32::try_from(settings.backups_keep).unwrap_or(7),
        trash_days: i32::try_from(settings.trash_days).unwrap_or(30),
        clipboard_clear_secs: i32::try_from(settings.clipboard_clear_secs).unwrap_or(30),
        recent_max_entries: i32::try_from(settings.recent_max_entries).unwrap_or(200),
        recent_max_days: i32::try_from(settings.recent_max_days).unwrap_or(7),
        recent_count: i32::try_from(controller.recent_entries().len()).unwrap_or(i32::MAX),
        idle_lock_minutes: i32::try_from(settings.idle_lock_minutes).unwrap_or(15),
        paste_rules: settings
            .programs
            .iter()
            .map(|r| (r.exe.clone(), paste_choice_index(r.paste)))
            .collect(),
        paste_rule_error: state.paste_rule_error.clone(),
        no_history_apps: settings.no_history_apps.clone(),
        no_history_error: state.no_history_error.clone(),
        master_state: match controller.master_password_state() {
            MasterState::Unavailable => 0,
            MasterState::NotSet => 1,
            MasterState::Set => 2,
            MasterState::KeyUnavailable => 3,
        },
        master_locked: controller.library_locked(),
        hello_offered: controller.hello_offered(),
        hello_unlock: controller.hello_enabled(),
        has_data_folder,
        backups: state
            .backups
            .iter()
            .enumerate()
            .map(|(i, b)| BackupLine {
                date: backup_label(b.date, b.time),
                size: human_size(b.bytes),
                kind: if i >= state.own_backups {
                    KIND_OTHER_LIBRARY
                } else {
                    kind_code(state.backup_kinds.get(i).copied().flatten())
                },
            })
            .collect(),
        // Date, size and count all come from the newest file that opens (recent 8).
        last_backup: state
            .last_backup
            .as_ref()
            .map(|(b, _)| b)
            .or_else(|| state.backups.get(..state.own_backups)?.first())
            .map(|b| b.date.to_string())
            .unwrap_or_default(),
        last_backup_size: state
            .last_backup
            .as_ref()
            .map(|(b, _)| human_size(b.bytes))
            .or_else(|| {
                state
                    .backups
                    .get(..state.own_backups)?
                    .first()
                    .map(|b| human_size(b.bytes))
            })
            .unwrap_or_default(),
        last_backup_items: state
            .last_backup
            .as_ref()
            .map_or(-1, |(_, items)| to_i32(*items)),
        backup_folder: backup_folder.display().to_string(),
        backup_folder_default: controller.settings().backup_folder.is_empty(),
        backup_folder_network: risks.contains(&snipdeck_portable::FolderRisk::Network),
        backup_folder_sync: risks
            .iter()
            .find_map(|r| match r {
                snipdeck_portable::FolderRisk::Synced(name) => Some((*name).to_owned()),
                snipdeck_portable::FolderRisk::Network => None,
            })
            .unwrap_or_default(),
        backups_removed: to_i32(state.backups_removed),
        import: ImportLines::of(state.import.as_ref()),
        toast: controller.settings_toast(),
    }
}

// ---- The binding -------------------------------------------------------------------------------

struct SettingsCore<C: Clipboard, K, T> {
    controller: Rc<RefCell<Controller<Store, C, K, T>>>,
    window: slint::Weak<ui::SettingsPage>,
    /// The data folder; `None` in the demo, which keeps nothing on disk.
    data_dir: Option<PathBuf>,
    host: Rc<dyn SettingsHost>,
    state: RefCell<PageState>,
    /// The latest backup scan started; an older one's answer is dropped.
    scan_ticket: Cell<u64>,
    /// What the window shows now.
    shown: RefCell<Option<PageView>>,
    /// Redraws this window (registered with `binding::register_redraw`).
    redraw: Rc<dyn Fn()>,
    /// Redraws the window when only the toast changed (registered with
    /// [`register_toast_redraw`](crate::binding::register_toast_redraw)).
    toast_redraw: Rc<dyn Fn()>,
    /// A timer is waiting to write changed settings.
    save_timer: Rc<Cell<bool>>,
    /// Whether Windows holds the start-up entry, read when the page opens and after the toggle
    /// changes it (the read can be a blocking call), not on each redraw.
    autostart_status: Cell<AutostartStatus>,
    /// A change to "Start with Windows" is waiting for Windows' answer (the packaged build can
    /// wait for the user's consent): a second flip is ignored until it is answered.
    autostart_pending: Cell<bool>,
}

/// A bound Settings page. Dropping it does not unbind the window; the window's callbacks keep the
/// binding alive.
pub struct SettingsBinding<C: Clipboard, K, T> {
    core: Rc<SettingsCore<C, K, T>>,
}

impl<C: Clipboard, K, T> std::fmt::Debug for SettingsBinding<C, K, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsBinding").finish_non_exhaustive()
    }
}

impl<C, K, T> SettingsBinding<C, K, T>
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// Reads the backups folder and redraws the window from the controller.
    pub fn redraw(&self) {
        self.core.refresh_backups();
        self.core.sync();
    }

    /// Rereads what Windows holds for "Start with Windows", then redraws: for when the page is
    /// shown (the entry may have changed outside Snipdeck since the last look).
    pub fn opened(&self) {
        self.core.refresh_autostart();
        self.core.clear_stale_messages();
        self.redraw();
    }

    /// A `.snipdeck` file was opened from the shell: shows its Import preview, as if it had been
    /// picked under "Import...". Nothing is written until the user confirms there. A file on a
    /// network share is not touched before the user says to open it.
    pub fn import_file(&self, path: PathBuf) {
        match path.to_str().and_then(unc_server).map(SharedString::from) {
            Some(server) => {
                let shown = SharedString::from(path.to_string_lossy().as_ref());
                self.core.state.borrow_mut().network_file = Some(path);
                if let Some(window) = self.core.window.upgrade() {
                    window.set_network_file_path(shown);
                    window.set_network_file_server(server);
                }
            }
            None => self.core.preview_opened_file(path),
        }
    }
}

impl<C, K, T> SettingsCore<C, K, T>
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// Runs `f` on the controller, then redraws every window.
    /// The Windows Hello switch. Turning it on asks Hello once to seal the open key; if that fails
    /// the switch goes back off and the password is untouched.
    fn hello_toggled(self: &Rc<Self>, on: bool) {
        let job = self.act(|ctl| ctl.set_hello_unlock(on));
        let Some(job) = job else {
            return;
        };
        let core = Rc::clone(self);
        crate::hello_job::run_job(
            job,
            Box::new(move |done| {
                // An outcome of a step that was given up on (locked, switched off, a newer step)
                // is dropped with its copy and must not undo the newer step.
                if core.act(|ctl| ctl.hello_stale(&done)) {
                    return;
                }
                // A switch-on that does not finish goes back off in the controller, with a message
                // unless the user cancelled.
                let _ = core.act(|ctl| ctl.finish_hello(done));
            }),
        );
    }

    fn act<R>(self: &Rc<Self>, f: impl FnOnce(&mut Controller<Store, C, K, T>) -> R) -> R {
        let result = f(&mut self.controller.borrow_mut());
        // "Start with Windows" is read where it can change (open, toggle, start mode), not per
        // action: the read can be a blocking call.
        redraw_all();
        result
    }

    /// A refusal or conflict line from the last visit is not shown again, and an import preview
    /// left open is dropped (SET-2, SET-3).
    fn clear_stale_messages(&self) {
        let mut state = self.state.borrow_mut();
        state.import = None;
        state.paste_rule_error = String::new();
        state.no_history_error = String::new();
        state.moment_error = Default::default();
        state.moment_draft = Default::default();
        state.hotkey_conflicts = Default::default();
    }

    fn refresh_autostart(&self) {
        self.autostart_status.set(self.host.autostart_status());
    }

    /// Where backups go: the chosen folder, or the default one inside the data folder (empty in
    /// the demo, which has no data folder).
    fn backup_folder(&self) -> PathBuf {
        self.data_dir
            .as_deref()
            .map(|dir| self.controller.borrow().settings().backup_folder(dir))
            .unwrap_or_default()
    }

    /// Lists the backup folder and opens the newest backup on a worker (the folder may be on a
    /// share that is slow or offline), then updates the page. A newer call supersedes an older
    /// one that is still running.
    fn refresh_backups(self: &Rc<Self>) {
        self.rescan_backups(None);
    }

    /// Reads the backup list on a worker, after deleting `doomed` there first: a folder on a
    /// slow or offline share must not hold the Settings window for either.
    fn rescan_backups(self: &Rc<Self>, doomed: Option<backup::BackupFile>) {
        let folder = self.backup_folder();
        let listed = self.data_dir.is_some();
        let library = self.controller.borrow().library_id();
        let (keep, today) = {
            let ctl = self.controller.borrow();
            (
                usize::try_from(ctl.settings().backups_keep).unwrap_or(backup::DEFAULT_KEEP),
                ctl.today(),
            )
        };
        let checked = std::mem::take(&mut self.state.borrow_mut().checked);
        let ticket = self.scan_ticket.get() + 1;
        self.scan_ticket.set(ticket);
        let this = Rc::clone(self);
        // Queued here, in the order of the clicks: whichever worker runs first deletes everything queued so far, so a
        // scan never lists a file an earlier click already deleted.
        if let Some(backup) = doomed {
            lock_deletes().push((folder.clone(), backup));
        }
        crate::ui_thread::off_ui(
            move || {
                let queued = std::mem::take(&mut *lock_deletes());
                for (dir, backup) in &queued {
                    let _ = backup::delete_backup(dir, backup);
                }
                scan_backups(&folder, listed, library.as_deref(), checked, keep, today)
            },
            move |scan| {
                // A newer scan took the cache, or has already answered.
                if this.scan_ticket.get() != ticket {
                    return;
                }
                ARCHIVE_CHECKS.with(|c| c.set(c.get() + scan.opened));
                {
                    let mut state = this.state.borrow_mut();
                    state.backup_kinds = scan.kinds;
                    state.own_backups = scan.found.len();
                    state.backups = scan.found;
                    state.backups.extend(scan.foreign);
                    state.last_backup = scan.last;
                    state.checked = scan.checked;
                }
                redraw_all();
            },
        );
    }

    /// A toast tick: draws only if the toast differs from the one the window shows.
    fn toast_changed(self: &Rc<Self>) {
        let now = self.controller.borrow().settings_toast();
        let same = self
            .shown
            .borrow()
            .as_ref()
            .is_some_and(|view| view.toast == now);
        if !same {
            (self.redraw)();
        }
    }

    /// Copies the controller's state into the window and keeps the toast and save timers running.
    fn sync(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        // A closed page is drawn again when it opens.
        if self.shown.borrow().is_some() && !window.window().is_visible() {
            self.arm_save();
            return;
        }
        let mut view = page_view(
            &self.controller.borrow(),
            &self.state.borrow(),
            self.data_dir.is_some(),
            self.host.as_ref(),
            &self.backup_folder(),
        );
        // The switch shows what Windows will do, not only what was chosen here: an entry removed
        // outside Snipdeck reads as off, and one Windows switched off (Task Manager, Settings >
        // Apps > Startup) reads as off with its own explanation.
        let status = self.autostart_status.get();
        view.autostart = view.autostart && status == AutostartStatus::On;
        view.autostart_off_in_windows = status == AutostartStatus::SwitchedOffInWindows;
        render(&window, self.shown.borrow().as_ref(), &view);
        if let Some(toast) = &view.toast
            && self.controller.borrow_mut().claim_toast_timer(
                toast.seq,
                wording::toast_text(&window, &toast.message).chars().count(),
            )
        {
            arm_toast(
                Rc::downgrade(&self.controller),
                toast.seq,
                crate::controller::TOAST_ENTER,
            );
        }
        *self.shown.borrow_mut() = Some(view);
        self.arm_save();
    }

    /// See [`arm_settings_save`].
    fn arm_save(self: &Rc<Self>) {
        arm_settings_save(&self.controller, &self.save_timer);
    }

    /// Draws everything again, also what the page would otherwise believe it already shows (a
    /// switch the user flipped that the host then refused).
    fn force_redraw(self: &Rc<Self>) {
        *self.shown.borrow_mut() = None;
        redraw_all();
    }

    fn toast(self: &Rc<Self>, kind: ToastKind, message: ToastMessage) {
        self.controller
            .borrow_mut()
            .show_toast(Toast { kind, message });
    }

    // ---- Shortcuts -------------------------------------------------------------------------

    /// Shows why `combo` was refused for the action at `index`, in the window's language.
    fn refuse_hotkey(&self, index: usize, refusal: HotkeyRefusal, combo: &str) {
        if let Some(window) = self.window.upgrade() {
            self.set_conflict(index, hotkey_refusal_text(&window, refusal, combo));
        }
    }

    fn program_refusal(&self, refusal: &ProgramRefusal) -> String {
        self.window
            .upgrade()
            .map(|window| program_refusal_text(&window, refusal))
            .unwrap_or_default()
    }

    fn set_conflict(&self, index: usize, text: String) {
        if let Some(slot) = self.state.borrow_mut().hotkey_conflicts.get_mut(index) {
            *slot = text;
        }
    }

    fn hotkey_recorded(self: &Rc<Self>, index: usize, combo: &str) {
        let Some(action) = HotkeyAction::ALL.get(index).copied() else {
            return;
        };
        let current = self.controller.borrow().settings().hotkeys.clone();
        let next = match with_hotkey(&current, action, combo) {
            Ok(next) => next,
            Err(refusal) => {
                self.refuse_hotkey(index, refusal, combo);
                redraw_all();
                return;
            }
        };
        let registered = self.try_register(action, &current, &next);
        if let Registered::Refused(failure) = registered {
            self.refuse_hotkey(index, HotkeyRefusal::Refused(failure), combo);
            redraw_all();
            return;
        }
        self.settled_hotkeys(index, action, registered);
        self.act(|ctl| ctl.update_settings(|s| s.hotkeys = next));
    }

    /// After a registration that was not refused: `action`'s row is clear, and the other rows say
    /// what the new registration found.
    fn settled_hotkeys(
        self: &Rc<Self>,
        index: usize,
        action: HotkeyAction,
        registered: Registered,
    ) {
        if let Registered::Done(problems) = registered {
            self.show_hotkey_problems(&problems);
            self.act(|ctl| ctl.set_hotkey_problems(&problems));
        } else {
            self.act(|ctl| ctl.clear_hotkey_problem(action));
        }
        self.set_conflict(index, String::new());
    }

    /// Puts each shortcut's refusal on its row and clears the rows that now work.
    fn show_hotkey_problems(&self, problems: &[HotkeyProblem]) {
        for index in 0..HotkeyAction::ALL.len() {
            self.set_conflict(index, String::new());
        }
        for p in problems {
            if let Some(index) = HotkeyAction::ALL.iter().position(|a| *a == p.action) {
                self.refuse_hotkey(index, HotkeyRefusal::Refused(p.failure), &p.chord);
            }
        }
    }

    /// See [`listen_for_hotkey`].
    fn hotkey_recording(&self, on: bool) {
        listen_for_hotkey(&self.controller, self.host.as_ref(), on);
    }

    /// "Test": the next press of the shortcut is only listened for; a second click cancels.
    fn hotkey_test(self: &Rc<Self>, index: usize) {
        let Some(action) = HotkeyAction::ALL.get(index).copied() else {
            return;
        };
        self.act(|ctl| {
            if ctl.hotkey_test() == Some(action) {
                ctl.stop_hotkey_test();
            } else {
                ctl.start_hotkey_test(action);
            }
        });
    }

    fn hotkey_cleared(self: &Rc<Self>, index: usize) {
        let Some(action) = HotkeyAction::ALL.get(index).copied() else {
            return;
        };
        let current = self.controller.borrow().settings().hotkeys.clone();
        let next = without_hotkey(&current, action);
        // Taking a shortcut away cannot clash; a service that is down is not the user's problem here.
        let registered = self.try_register(action, &current, &next);
        self.settled_hotkeys(index, action, registered);
        self.act(|ctl| ctl.update_settings(|s| s.hotkeys = next));
    }

    /// See [`try_register`].
    fn try_register(&self, action: HotkeyAction, current: &Hotkeys, next: &Hotkeys) -> Registered {
        let controller = self.controller.borrow();
        try_register(
            self.host.as_ref(),
            controller.hotkeys_paused(),
            action,
            current,
            next,
        )
    }

    // ---- Reset a section -----------------------------------------------------------------------

    /// "Reset" on a section: stores the defaults and also applies the ones that need the host
    /// (shortcuts, the taskbar button, the text size).
    fn section_reset(self: &Rc<Self>, section: i32) {
        if section == 6 {
            let mut state = self.state.borrow_mut();
            state.moment_error = Default::default();
            state.moment_draft = Default::default();
        }
        let reset = move |core: &Rc<Self>| {
            core.apply_section_to_host(section, &Settings::new_install());
            core.act(|ctl| ctl.reset_settings_section(section));
        };
        let visible = Settings::new_install().panel_start_visible;
        if section == 3 && visible != self.controller.borrow().settings().panel_start_visible {
            // First the part that can be refused, as for the choice itself: then nothing changes.
            self.rewrite_start_up_entry(visible, move |core, written| {
                if written {
                    reset(core);
                }
            });
        } else {
            reset(self);
        }
    }

    /// The toast's Undo: a reset's Undo restores the section and re-applies what needs the host;
    /// any other toast keeps its usual action.
    fn toast_undo(self: &Rc<Self>) {
        let visible = self.controller.borrow().settings().panel_start_visible;
        match self.act(Controller::undo_settings_reset) {
            Some((section, before)) => {
                self.apply_section_to_host(section, &before);
                self.start_choice_replaced(visible);
            }
            None => self.act(Controller::toast_action),
        }
    }

    /// Applies what section `section` of `values` needs from the host (shortcuts, the text size, the
    /// taskbar button); the stored settings are set by the caller.
    fn apply_section_to_host(self: &Rc<Self>, section: i32, values: &Settings) {
        if section == 0 && !self.controller.borrow().hotkeys_paused() {
            let problems = self.host.apply_hotkeys(&values.hotkeys);
            self.show_hotkey_problems(&problems);
            self.act(|ctl| ctl.set_hotkey_problems(&problems));
        }
        if section == 1 {
            crate::text_scale::configure(values.text_size);
        }
        if section == 3 {
            self.host.set_panel_in_taskbar(values.panel_in_taskbar);
            self.host
                .set_tray_double_click_opens(values.tray_double_click_opens);
        }
    }

    // ---- Text size -----------------------------------------------------------------------------

    fn text_size_chosen(self: &Rc<Self>, index: i32) {
        let size = usize::try_from(index)
            .ok()
            .and_then(|at| TextSize::ALL.get(at))
            .copied()
            .unwrap_or_default();
        // Before the redraw `act` runs, so every window is laid out with the new size at once.
        crate::text_scale::configure(size);
        self.act(|ctl| ctl.update_settings(|s| s.text_size = size));
    }

    // ---- The paste key of each program ---------------------------------------------------------

    fn paste_rule_added(self: &Rc<Self>, typed: &str) {
        let rules = self.controller.borrow().settings().programs.clone();
        match with_rule(&rules, typed) {
            Ok(next) => {
                self.state.borrow_mut().paste_rule_error.clear();
                self.act(|ctl| ctl.update_settings(|s| s.programs = next));
            }
            Err(refusal) => {
                self.state.borrow_mut().paste_rule_error = self.program_refusal(&refusal);
                redraw_all();
            }
        }
    }

    // ---- The default date and time formats -----------------------------------------------------

    fn moment_chosen(self: &Rc<Self>, kind: i32, index: i32) {
        let Some(kind) = moment_kind(kind) else {
            return;
        };
        let Some(choice) = usize::try_from(index)
            .ok()
            .and_then(|i| kind.choices().get(i).copied())
        else {
            return;
        };
        {
            let mut state = self.state.borrow_mut();
            state.moment_error[moment_slot(kind)].clear();
            state.moment_draft[moment_slot(kind)] = None;
        }
        self.act(|ctl| ctl.set_moment_choice(kind, choice));
    }

    /// A custom pattern was typed: a good one is saved as it is typed (the page applies every
    /// change at once); a bad one says why and the saved pattern stays.
    fn moment_custom_edited(self: &Rc<Self>, kind: i32, text: &str) {
        let Some(kind) = moment_kind(kind) else {
            return;
        };
        let slot = moment_slot(kind);
        match self.act(|ctl| ctl.set_moment_custom(kind, text)) {
            Ok(()) => {
                let mut state = self.state.borrow_mut();
                state.moment_error[slot].clear();
                state.moment_draft[slot] = None;
                drop(state);
                redraw_all();
            }
            Err(problem) => {
                let text_of = self.moment_problem(problem);
                let mut state = self.state.borrow_mut();
                state.moment_error[slot] = text_of;
                state.moment_draft[slot] = Some(text.to_owned());
                drop(state);
                redraw_all();
            }
        }
    }

    fn moment_problem(&self, problem: FormatProblem) -> String {
        self.window
            .upgrade()
            .map(|window| moment_problem_text(&window, problem))
            .unwrap_or_default()
    }

    fn paste_rule_chosen(self: &Rc<Self>, index: usize, choice: i32) {
        let Some(paste) = paste_choice_of(choice) else {
            return;
        };
        self.act(|ctl| {
            ctl.update_settings(|s| {
                if let Some(rule) = s.programs.get_mut(index) {
                    rule.paste = paste;
                }
            });
        });
    }

    fn paste_rule_removed(self: &Rc<Self>, index: usize) {
        self.state.borrow_mut().paste_rule_error.clear();
        self.act(|ctl| {
            ctl.update_settings(|s| {
                if index < s.programs.len() {
                    s.programs.remove(index);
                }
            });
        });
    }

    // ---- Programs the Recent inbox never keeps copies from -------------------------------------

    fn no_history_added(self: &Rc<Self>, typed: &str) {
        let apps = self.controller.borrow().settings().no_history_apps.clone();
        match with_program(&apps, typed) {
            Ok(next) => {
                self.state.borrow_mut().no_history_error.clear();
                self.act(|ctl| ctl.update_settings(|s| s.no_history_apps = next));
            }
            Err(refusal) => {
                self.state.borrow_mut().no_history_error = self.program_refusal(&refusal);
                redraw_all();
            }
        }
    }

    fn no_history_removed(self: &Rc<Self>, index: usize) {
        self.state.borrow_mut().no_history_error.clear();
        self.act(|ctl| {
            ctl.update_settings(|s| {
                if index < s.no_history_apps.len() {
                    s.no_history_apps.remove(index);
                }
            });
        });
    }

    // ---- Start with Windows ----------------------------------------------------------------

    /// "When Windows starts": Stay in the tray (0) or Show the Panel (1). The entry in the
    /// registry carries `--hidden` for the first, so with "Start with Windows" on it is
    /// rewritten, unless the user deleted it outside Snipdeck (then the choice is only stored, so
    /// it is not brought back); if the rewrite fails nothing changes.
    fn panel_start_visible_chosen(self: &Rc<Self>, index: i32) {
        let visible = index == 1;
        self.rewrite_start_up_entry(visible, move |core, written| {
            if written {
                core.act(|ctl| ctl.update_settings(|s| s.panel_start_visible = visible));
            }
        });
    }

    /// A reset's Undo stored another "When Windows starts" than `before`: the entry follows, and
    /// where it cannot be written the choice goes back to what the entry says.
    fn start_choice_replaced(self: &Rc<Self>, before: bool) {
        let visible = self.controller.borrow().settings().panel_start_visible;
        if visible == before {
            return;
        }
        self.rewrite_start_up_entry(visible, move |core, written| {
            if !written {
                core.act(|ctl| ctl.update_settings(|s| s.panel_start_visible = before));
            }
        });
    }

    /// Writes the start-up entry again for `visible` when there is one, and tells `done` whether
    /// the choice may stand (a refusal has its toast; while an earlier write runs it is just no).
    fn rewrite_start_up_entry(
        self: &Rc<Self>,
        visible: bool,
        done: impl FnOnce(&Rc<Self>, bool) + 'static,
    ) {
        self.refresh_autostart();
        let rewrite = self.keeps_autostart() && self.autostart_status.get() == AutostartStatus::On;
        if !rewrite {
            done(self, true);
            return;
        }
        if self.autostart_pending.replace(true) {
            done(self, false);
            self.force_redraw();
            return;
        }
        let core = Rc::clone(self);
        self.host.set_autostart(
            true,
            !visible,
            Box::new(move |result| {
                core.autostart_pending.set(false);
                match result {
                    Ok(()) => done(&core, true),
                    Err(error) => {
                        crate::trace!("autostart rewrite: {error}");
                        done(&core, false);
                        core.toast(ToastKind::Danger, error.toast());
                        core.force_redraw();
                    }
                }
            }),
        );
    }

    /// Whether "Start with Windows" is this copy's to rewrite.
    fn keeps_autostart(&self) -> bool {
        let other = self.host.other_library();
        let controller = self.controller.borrow();
        let settings = controller.settings();
        crate::paths::windows_entry(
            settings.autostart,
            other.as_deref(),
            &settings.autostart_here,
        ) == Some(true)
    }

    fn autostart_toggled(self: &Rc<Self>, on: bool) {
        if self.autostart_pending.replace(true) {
            self.force_redraw();
            return;
        }
        let hidden = !self.controller.borrow().settings().panel_start_visible;
        let core = Rc::clone(self);
        self.host.set_autostart(
            on,
            hidden,
            Box::new(move |result| {
                core.autostart_pending.set(false);
                match result {
                    Ok(()) => {
                        core.refresh_autostart();
                        let here = core.host.other_library().unwrap_or_default();
                        core.act(|ctl| {
                            ctl.update_settings(|s| {
                                s.autostart = on;
                                s.autostart_here = here;
                            });
                        });
                    }
                    Err(error) => {
                        crate::trace!("autostart {on}: {error}");
                        core.refresh_autostart();
                        core.toast(ToastKind::Danger, error.toast());
                        core.force_redraw();
                    }
                }
            }),
        );
    }

    /// The Explorer right-click switch. The setting is kept only when the registry took the change;
    /// a refusal puts the switch back and says so, so it never shows "on" while the menu is not.
    fn explorer_menu_toggled(self: &Rc<Self>, on: bool) {
        let applied = self.window.upgrade().is_none_or(|w| {
            self.host
                .set_explorer_menu(on, &crate::wording::explorer_labels(&w))
        });
        if applied {
            let here = self.host.other_library().unwrap_or_default();
            self.act(|ctl| {
                ctl.update_settings(|s| {
                    s.explorer_menu = on;
                    s.explorer_menu_here = here;
                });
            });
        } else {
            self.toast(ToastKind::Danger, ToastMessage::ExplorerMenuFailed);
            self.force_redraw();
        }
    }

    // ---- Backups, data ----------------------------------------------------------------------

    /// The master password form's action. The passwords exist only in these arguments: they go
    /// to the controller and are not stored. A refusal is written to the page so it can say
    /// which field to fix; success closes the form.
    fn master_submitted(
        self: &Rc<Self>,
        mode: ui::MasterMode,
        current: &str,
        new: &str,
        again: &str,
    ) {
        let begun = self.act(|ctl| match mode {
            ui::MasterMode::Set => ctl.begin_set_master_password(new, again).map(Some),
            ui::MasterMode::Change => ctl
                .begin_change_master_password(current, new, again)
                .map(Some),
            ui::MasterMode::Remove => ctl.begin_remove_master_password(current).map(Some),
            ui::MasterMode::Closed => Ok(None),
        });
        let Some(window) = self.window.upgrade() else {
            return;
        };
        // Cleared first, so the same refusal twice in a row is announced twice.
        window.set_master_problem(ui::MasterProblem::None);
        match begun {
            Ok(Some(job)) => {
                // The key derivation takes a moment on purpose: the form waits, on another thread
                // in the app, and `master_finished` carries on from here.
                window.set_master_busy(true);
                let core = Rc::clone(self);
                crate::master_job::offload()
                    .run(job, Box::new(move |done| core.master_finished(done)));
            }
            Ok(None) => window.invoke_close_master(),
            Err(problem) => {
                window.set_master_problem(crate::unlock_binding::slint_problem(&problem));
            }
        }
    }

    /// The outcome of the key derivation `master_submitted` started: applies it and tells the form.
    fn master_finished(self: &Rc<Self>, done: crate::master_job::MasterDone) {
        let (current, idle) =
            self.act(|ctl| (ctl.master_current(&done), ctl.master_busy().is_none()));
        if !current {
            // The library was locked while the key was being derived: nothing is applied (the
            // controller drops the outcome), and the form stops waiting unless a newer step runs.
            drop(done);
            if let Some(window) = self.window.upgrade()
                && idle
            {
                window.set_master_busy(false);
                // Say so: the form would otherwise sit open with nothing to show (audit 5 bindings 2).
                window.set_master_problem(ui::MasterProblem::Failed);
            }
            return;
        }
        let result = self.act(|ctl| ctl.finish_master(done));
        if result.is_ok() {
            // A changed password counts as an unlock: Hello (if on) seals a new copy, whether or
            // not the Settings window is still there.
            crate::unlock_binding::seal_open_key(&self.controller);
        }
        let Some(window) = self.window.upgrade() else {
            // Closed while the key was derived: a failure has no form to show it on.
            match result {
                Ok(()) => {}
                Err(problem) => self.act(|ctl| ctl.report_master_failed(problem)),
            }
            return;
        };
        window.set_master_busy(false);
        window.set_master_problem(ui::MasterProblem::None);
        match result {
            Ok(()) => window.invoke_close_master(),
            Err(problem) => {
                if let MasterProblem::Unreadable(items) = &problem {
                    window.set_master_unreadable(
                        wording::unreadable_items(&window, items, MASTER_UNREADABLE_SHOWN).into(),
                    );
                }
                window.set_master_problem(crate::unlock_binding::slint_problem(&problem));
            }
        }
    }

    fn backup_now(self: &Rc<Self>) {
        let Some(dir) = self.data_dir.clone() else {
            return;
        };
        let begun = self.act(|ctl| ctl.begin_backup_now(&dir));
        self.show_busy();
        let this = Rc::clone(self);
        spawn_archive(&self.controller, begun, move |_| {
            this.show_busy();
            this.refresh_backups();
            redraw_all();
        });
    }

    /// Greys out "Back up now" and "Export library" while an archive job runs.
    fn show_busy(&self) {
        let (busy, op) = {
            let controller = self.controller.borrow();
            (controller.archive_busy(), controller.archive_busy_op())
        };
        if let Some(window) = self.window.upgrade() {
            window.set_backup_busy(busy);
            window.set_backup_busy_op(op);
        }
    }

    /// "Restore" on a backup row: shows what the backup would add, the same preview as an import.
    fn restore(self: &Rc<Self>, index: usize) {
        let backup = self.state.borrow().backups.get(index).cloned();
        if let Some(backup) = backup {
            self.preview(
                ImportSource::Snipdeck(backup.path),
                true,
                backup_label(backup.date, backup.time),
            );
        }
    }

    /// "Delete" (pressed twice) on a backup row: that file goes, then the list is read again. A file that cannot be
    /// deleted stays in the list, which is the answer.
    fn delete_backup(self: &Rc<Self>, index: usize) {
        let backup = self.state.borrow().backups.get(index).cloned();
        if let Some(backup) = backup {
            self.rescan_backups(Some(backup));
            redraw_all();
        }
    }

    /// The "Import..." choice `kind`: asks for the file, then shows the preview.
    fn import_chosen(self: &Rc<Self>, kind: i32) {
        // 9 is Espanso again, as one file instead of a folder.
        let single_file = kind == 9;
        let kind = match kind {
            0 => ImportKind::Snipdeck,
            1 => ImportKind::Ditto,
            2 => ImportKind::CopyQ,
            3 => ImportKind::Folder,
            5 | 9 => ImportKind::Espanso,
            6 => ImportKind::Beeftext,
            7 => ImportKind::TextExpander,
            8 => ImportKind::PhraseExpress,
            _ => return self.import_clipboard_history(),
        };
        let owner = self
            .window
            .upgrade()
            .and_then(|w| crate::native_window::handle_of(w.window()));
        let this = Rc::clone(self);
        self.host.pick_import(
            kind,
            single_file,
            owner,
            Box::new(move |path| {
                let Some(path) = path else {
                    return;
                };
                let source = ImportSource::of(kind, path);
                let name = source.file_name();
                this.preview(source, false, name);
            }),
        );
    }

    /// The "Windows clipboard history" choice: reads the history, then shows the preview, or says
    /// in the preview why there is nothing to import (history off, refused, no text).
    fn import_clipboard_history(self: &Rc<Self>) {
        let name = self
            .window
            .upgrade()
            .map(|w| wording::history_source_name(&w))
            .unwrap_or_default();
        match self.host.read_clipboard_history() {
            HistoryRead::Entries(entries) if !entries.is_empty() => {
                let source = ImportSource::ClipboardHistory {
                    entries: history_entries(entries),
                    board: name.clone(),
                };
                self.preview(source, false, name);
            }
            other => {
                let problem = match other {
                    HistoryRead::HistoryDisabled => ImportProblem::HistoryOff,
                    HistoryRead::AccessDenied | HistoryRead::Unsupported => {
                        ImportProblem::HistoryUnavailable
                    }
                    HistoryRead::Entries(_) => ImportProblem::HistoryEmpty,
                };
                self.state.borrow_mut().import = Some(PendingImport {
                    source: ImportSource::ClipboardHistory {
                        entries: Vec::new(),
                        board: String::new(),
                    },
                    restore: false,
                    name,
                    outcome: Err(problem),
                });
                redraw_all();
            }
        }
    }

    /// Works out what `source` would do (nothing is written) and opens the preview on it.
    fn preview(self: &Rc<Self>, source: ImportSource, restore: bool, name: String) {
        let begun = self.act(|ctl| match source.path() {
            Some(path) if restore => ctl.begin_restore_preview(path),
            _ if restore => Begun::Refused,
            _ => ctl.begin_import_preview(&source),
        });
        self.show_busy();
        let this = Rc::clone(self);
        spawn_archive(&self.controller, begun, move |end| {
            this.show_busy();
            // Refused (busy, or locked): the toast has said so; no preview opens.
            if let ArchiveEnd::ImportPreview(outcome) = end {
                // Every preview starts with the choice off, in the controller and on the page.
                this.reset_install_triggers();
                this.state.borrow_mut().import = Some(PendingImport {
                    source,
                    restore,
                    name,
                    outcome,
                });
            }
            redraw_all();
        });
    }

    /// "Import" / "Restore" in the preview: does what was previewed.
    fn import_confirmed(self: &Rc<Self>) {
        let Some(pending) = self.state.borrow_mut().import.take() else {
            return;
        };
        if pending.outcome.is_ok() {
            let begun = self.act(|ctl| match pending.source.path() {
                Some(path) if pending.restore => ctl.begin_restore_backup(path),
                _ if pending.restore => Begun::Refused,
                _ => ctl.begin_apply_import(&pending.source),
            });
            self.show_busy();
            let this = Rc::clone(self);
            spawn_archive(&self.controller, begun, move |_| {
                // The import has read the choice; the next one asks again.
                this.reset_install_triggers();
                this.show_busy();
                this.refresh_backups();
                redraw_all();
            });
        }
        redraw_all();
    }

    /// "Backups to keep" changed: applied at once to the backups folder, and the count of copies
    /// it deleted is shown (DATA-17).
    fn backups_keep_chosen(self: &Rc<Self>, n: i32) {
        let removed = match self.data_dir.as_deref() {
            Some(dir) => self.act(|ctl| {
                ctl.set_backups_keep(u32::try_from(n).unwrap_or(0), dir)
                    .removed
                    .len()
            }),
            None => 0,
        };
        self.state.borrow_mut().backups_removed = removed;
        self.refresh_backups();
        redraw_all();
    }

    /// "Choose folder...": asks for a folder and keeps backups there from now on.
    fn backup_folder_choose(self: &Rc<Self>) {
        let owner = self
            .window
            .upgrade()
            .and_then(|w| crate::native_window::handle_of(w.window()));
        let this = Rc::clone(self);
        self.host.pick_export_folder(
            owner,
            Box::new(move |folder| {
                if let ExportFolder::Chosen(folder) = folder {
                    this.backup_folder_chosen(&folder.to_string_lossy());
                }
            }),
        );
    }

    fn backup_folder_chosen(self: &Rc<Self>, folder: &str) {
        self.act(|ctl| ctl.set_backup_folder(folder));
        self.state.borrow_mut().backups_removed = 0;
        self.refresh_backups();
        redraw_all();
    }

    fn import_triggers_toggled(self: &Rc<Self>, on: bool) {
        self.act(|ctl| ctl.set_install_triggers(on));
    }

    /// The "install these triggers" choice back to off, in the controller and on the page.
    fn reset_install_triggers(&self) {
        self.controller.borrow_mut().set_install_triggers(false);
        if let Some(window) = self.window.upgrade() {
            window.set_import_install_triggers(false);
        }
    }

    fn preview_opened_file(self: &Rc<Self>, path: PathBuf) {
        let source = ImportSource::of(ImportKind::Snipdeck, path);
        let name = source.file_name();
        self.preview(source, false, name);
    }

    /// The answer to "Open a file from <computer>?".
    fn network_file_answered(self: &Rc<Self>, open: bool) {
        let path = self.state.borrow_mut().network_file.take();
        if let Some(window) = self.window.upgrade() {
            window.set_network_file_server(SharedString::new());
        }
        if let Some(path) = path.filter(|_| open) {
            self.preview_opened_file(path);
        }
    }

    fn import_cancelled(self: &Rc<Self>) {
        self.reset_install_triggers();
        self.state.borrow_mut().import = None;
        redraw_all();
    }

    fn open_data_folder(self: &Rc<Self>) {
        let Some(dir) = self.data_dir.clone() else {
            return;
        };
        self.open_folder(&dir);
    }

    /// Opens the folder of the daily backups (made if no backup has been taken yet).
    fn open_backups_folder(self: &Rc<Self>) {
        if self.data_dir.is_none() {
            return;
        }
        let backups = self.backup_folder();
        let _ = std::fs::create_dir_all(&backups);
        self.open_folder(&backups);
    }

    /// Opens the optional Support Snipdeck page in the browser.
    fn open_support(self: &Rc<Self>) {
        if let Err(error) = self.host.open_url(crate::help_binding::SUPPORT_URL) {
            crate::trace!("support page: {error}");
            self.toast(ToastKind::Danger, ToastMessage::LinkNotOpened);
            redraw_all();
        }
    }

    fn open_folder(self: &Rc<Self>, folder: &Path) {
        if let Err(error) = self.host.open_folder(folder) {
            crate::trace!("open folder: {error}");
            self.toast(ToastKind::Danger, ToastMessage::FolderNotOpened);
            redraw_all();
        }
    }

    fn export(self: &Rc<Self>) {
        let Some(dir) = self.data_dir.clone() else {
            return;
        };
        let owner = self
            .window
            .upgrade()
            .and_then(|w| crate::native_window::handle_of(w.window()));
        let this = Rc::clone(self);
        self.host.pick_export_folder(
            owner,
            Box::new(move |folder| {
                let folder = match folder {
                    ExportFolder::Chosen(folder) => folder,
                    ExportFolder::Cancelled => return,
                    ExportFolder::NoDialog => this
                        .host
                        .documents_folder()
                        .unwrap_or_else(|| dir.join("exports")),
                };
                this.export_to(&folder);
            }),
        );
    }

    /// Exports into `folder` and, when it is done, shows the file in the file manager.
    fn export_to(self: &Rc<Self>, folder: &Path) {
        let begun = self.act(|ctl| ctl.begin_export(folder));
        self.show_busy();
        let this = Rc::clone(self);
        spawn_archive(&self.controller, begun, move |end| {
            this.show_busy();
            if let ArchiveEnd::Exported(Some(file)) = end
                && let Some(parent) = file.parent()
            {
                // A file manager that will not open must not replace the "Saved" message: the file is there.
                if let Err(error) = this.host.open_folder(parent) {
                    crate::trace!("open folder after export: {error}");
                }
            }
            redraw_all();
        });
    }

    fn erase(self: &Rc<Self>, typed: &str, forget_key: bool) {
        let Some(dir) = self.data_dir.clone() else {
            return;
        };
        // The page only enables the button for the exact word; this is the check that counts.
        if !erase_confirmed(typed) {
            return;
        }
        self.act(|ctl| ctl.erase_library(&dir, forget_key));
        self.refresh_backups();
        redraw_all();
    }
}

impl<C, K, T> Controller<Store, C, K, T>
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// Draws the settings in `window` and routes the page's gestures to the controller. A
    /// `data_dir` of `None` (the demo) switches the backups and the data tools off.
    #[allow(
        clippy::too_many_lines,
        reason = "one flat list of the page's callbacks, each a single line"
    )]
    pub fn bind_settings(
        this: &Rc<RefCell<Self>>,
        window: &ui::SettingsPage,
        data_dir: Option<PathBuf>,
        host: Rc<dyn SettingsHost>,
    ) -> SettingsBinding<C, K, T> {
        let core = Rc::new_cyclic(|weak: &Weak<SettingsCore<C, K, T>>| {
            let weak = weak.clone();
            let toast_weak = weak.clone();
            SettingsCore {
                controller: Rc::clone(this),
                window: window.as_weak(),
                data_dir,
                host,
                state: RefCell::new(PageState::default()),
                scan_ticket: Cell::new(0),
                shown: RefCell::new(None),
                toast_redraw: Rc::new(move || {
                    if let Some(core) = toast_weak.upgrade() {
                        core.toast_changed();
                    }
                }),
                redraw: Rc::new(move || {
                    if let Some(core) = weak.upgrade() {
                        core.show_busy();
                        core.sync();
                    }
                }),
                save_timer: Rc::default(),
                autostart_status: Cell::new(AutostartStatus::On),
                autostart_pending: Cell::new(false),
            }
        });
        register_redraw(&core.redraw);
        crate::binding::register_toast_redraw(&core.redraw, &core.toast_redraw);
        set_language_list(window);
        // The search field: Slint cannot test "contains", so the page asks here.
        ui::SettingsFilter::get(window).on_matches(|text, query| settings_match(&text, &query));
        // A jump to a section lands the keyboard on the section's first control.
        ui::SettingsFilter::get(window).on_land({
            let weak = window.as_weak();
            move || {
                if let Some(w) = weak.upgrade() {
                    let prefix = ui::SettingsFilter::get(&w).get_help_prefix();
                    ui::layout::land_on_first_control(w.window(), &prefix);
                }
            }
        });
        window.set_import_history_available(core.host.clipboard_history_supported());
        window.set_typing_available(core.host.typing_supported());
        core.refresh_autostart();
        core.refresh_backups();
        core.sync();

        macro_rules! wire {
            ($on:ident, |$core:ident $(, $arg:ident)*| $body:expr) => {{
                let $core = Rc::clone(&core);
                window.$on(move |$($arg),*| {
                    crate::trace!("callback settings {}{}", stringify!($on), Shown(&[$(&$arg as &dyn Loggable),*]));
                    $body;
                });
            }};
        }
        wire!(on_hotkey_recorded, |core, i, combo| core
            .hotkey_recorded(crate::binding::index(i), &combo));
        wire!(on_hotkey_cleared, |core, i| core
            .hotkey_cleared(crate::binding::index(i)));
        wire!(on_hotkey_recording, |core, on| core.hotkey_recording(on));
        wire!(on_hotkey_test_requested, |core, i| core
            .hotkey_test(crate::binding::index(i)));
        wire!(on_theme_chosen, |core, i| core.act(|ctl| ctl.choose_theme(
            match i {
                1 => Theme::Light,
                2 => Theme::Dark,
                _ => Theme::System,
            }
        )));
        wire!(on_row_density_chosen, |core, i| core.act(|ctl| ctl
            .set_row_density(if i == 1 {
                RowDensity::Compact
            } else {
                RowDensity::Comfortable
            })));
        wire!(on_moment_chosen, |core, kind, index| core
            .moment_chosen(kind, index));
        wire!(on_moment_custom_edited, |core, kind, text| core
            .moment_custom_edited(kind, text.as_str()));
        wire!(on_picker_side_chosen, |core, i| core.act(|ctl| ctl
            .update_settings(|s| {
                s.picker_side = match i {
                    1 => PickerSide::Above,
                    2 => PickerSide::Right,
                    3 => PickerSide::Left,
                    _ => PickerSide::Below,
                };
            })));
        wire!(on_panel_layout_chosen, |core, i| core.act(|ctl| ctl
            .update_settings(|s| {
                s.panel_layout = match i {
                    1 => PanelLayout::Cards,
                    2 => PanelLayout::Compact,
                    _ => PanelLayout::List,
                };
            })));
        wire!(on_panel_search_chosen, |core, i| core.act(|ctl| ctl
            .update_settings(|s| {
                s.panel_search = if i == 1 {
                    PanelSearch::Always
                } else {
                    PanelSearch::OnType
                };
            })));
        wire!(on_panel_switcher_chosen, |core, i| core.act(|ctl| ctl
            .update_settings(|s| {
                s.panel_switcher = if i == 1 {
                    PanelSwitcher::Menu
                } else {
                    PanelSwitcher::Tabs
                };
            })));
        wire!(on_show_numbers_toggled, |core, on| core
            .act(|ctl| ctl.update_settings(|s| s.show_numbers = on)));
        wire!(on_show_symbols_tab_toggled, |core, on| core
            .act(|ctl| ctl.update_settings(|s| s.show_symbols_tab = on)));
        wire!(on_show_colours_tab_toggled, |core, on| core
            .act(|ctl| ctl.update_settings(|s| s.show_colours_tab = on)));
        wire!(on_colour_copy_on_pick_toggled, |core, on| {
            core.act(|ctl| ctl.update_settings(|s| s.colour_copy_on_pick = on));
        });
        wire!(on_tray_click_chosen, |core, i| core.act(|ctl| ctl
            .update_settings(|s| {
                s.tray_click = if i == 1 {
                    TrayClick::Main
                } else {
                    TrayClick::Panel
                };
            })));
        wire!(on_tray_double_click_opens_toggled, |core, on| {
            core.host.set_tray_double_click_opens(on);
            core.act(|ctl| ctl.update_settings(|s| s.tray_double_click_opens = on));
        });
        wire!(on_panel_open_at_chosen, |core, i| core.act(|ctl| ctl
            .update_settings(|s| {
                s.panel_open_at = match i {
                    1 => PanelOpenAt::Mouse,
                    2 => PanelOpenAt::Caret,
                    _ => PanelOpenAt::Last,
                };
            })));
        wire!(on_panel_click_chosen, |core, i| core.act(|ctl| {
            ctl.update_settings(|s| {
                s.panel_click = match i {
                    1 => PanelClick::Double,
                    2 => PanelClick::Paste,
                    _ => PanelClick::Single,
                };
            });
        }));
        wire!(on_panel_middle_click_chosen, |core, i| core.act(|ctl| {
            ctl.update_settings(|s| {
                s.panel_middle_click = match i {
                    1 => PanelMiddleClick::Open,
                    2 => PanelMiddleClick::Nothing,
                    _ => PanelMiddleClick::Pin,
                };
            });
        }));
        wire!(on_panel_enter_chosen, |core, i| core.act(|ctl| {
            ctl.update_settings(|s| {
                s.panel_enter = if i == 1 {
                    PanelEnter::Copy
                } else {
                    PanelEnter::Paste
                };
            });
        }));
        wire!(on_main_click_chosen, |core, i| core.act(|ctl| {
            ctl.update_settings(|s| {
                s.main_click = if i == 1 {
                    MainClick::Single
                } else {
                    MainClick::Double
                };
            });
        }));
        wire!(on_panel_hide_after_use_chosen, |core, i| core.act(|ctl| {
            ctl.update_settings(|s| s.panel_hide_after_use = i != 1);
        }));
        wire!(on_panel_start_visible_chosen, |core, i| core
            .panel_start_visible_chosen(i));
        wire!(on_text_size_chosen, |core, i| core.text_size_chosen(i));
        wire!(on_accent_chosen, |core, i| core.act(|ctl| ctl
            .update_settings(|s| {
                s.accent = usize::try_from(i)
                    .ok()
                    .and_then(|at| AccentChoice::ALL.get(at))
                    .copied()
                    .unwrap_or_default();
            })));
        wire!(on_language_chosen, |core, i| {
            let tag = usize::try_from(i - 1)
                .ok()
                .and_then(|at| LANGUAGE_TAGS.get(at))
                .map(|tag| (*tag).to_owned())
                .unwrap_or_default();
            // A named language applies at once; "Follow Windows" waits for the next start.
            if let Err(e) = crate::language::apply(&tag) {
                crate::warn!("{e}");
            }
            // The tray menu is not a window: it is told its new words here.
            if let Some(w) = core.window.upgrade() {
                let hotkeys = core.act(|ctl| ctl.settings().hotkeys.clone());
                let (labels, tooltip) = crate::wording::tray_words(&w, &hotkeys);
                core.host.relabel_tray(labels, &tooltip);
                let other = core.host.other_library();
                if core.act(|ctl| {
                    let s = ctl.settings();
                    crate::paths::windows_entry(
                        s.explorer_menu,
                        other.as_deref(),
                        &s.explorer_menu_here,
                    ) == Some(true)
                }) {
                    // The words only: a failure is logged and the switch stays as it is.
                    let _ = core
                        .host
                        .set_explorer_menu(true, &crate::wording::explorer_labels(&w));
                }
                // Text worded in Rust is set only when it changes: reword the language list
                // ("Follow Windows") and draw every such line again in the new language.
                set_language_list(&w);
            }
            core.force_redraw();
            core.act(|ctl| ctl.update_settings(|s| s.language = tag));
        });
        wire!(on_autostart_toggled, |core, on| core.autostart_toggled(on));
        wire!(on_hello_unlock_toggled, |core, on| core.hello_toggled(on));
        wire!(on_close_to_tray_toggled, |core, on| core
            .act(|ctl| ctl.update_settings(|s| s.close_to_tray = on)));
        wire!(on_explorer_menu_toggled, |core, on| core
            .explorer_menu_toggled(on));
        wire!(on_panel_in_taskbar_toggled, |core, on| {
            core.host.set_panel_in_taskbar(on);
            core.act(|ctl| ctl.update_settings(|s| s.panel_in_taskbar = on));
        });
        wire!(on_panel_hide_on_blur_toggled, |core, on| core
            .act(|ctl| ctl.update_settings(|s| s.panel_hide_on_blur = on)));
        wire!(on_dock_full_edge_toggled, |core, on| core
            .act(|ctl| ctl.set_dock_full_edge(on)));
        wire!(on_picker_app_first_toggled, |core, on| core
            .act(|ctl| ctl.update_settings(|s| s.picker_app_first = on)));
        wire!(on_screenshot_keep_panel_toggled, |core, on| core.act(
            |ctl| ctl.update_settings(|s| s.screenshot_keep_panel = on)
        ));
        wire!(on_recent_history_toggled, |core, on| core
            .act(|ctl| ctl.set_recent_history(on)));
        wire!(on_recent_keep_unknown_source_toggled, |core, on| core.act(
            |ctl| ctl.update_settings(|s| s.recent_keep_unknown_source = on)
        ));
        wire!(on_expand_triggers_toggled, |core, on| core
            .act(|ctl| ctl.update_settings(|s| s.expand_triggers = on)));
        wire!(on_suggest_triggers_toggled, |core, on| core
            .act(|ctl| ctl.update_settings(|s| s.suggest_triggers = on)));
        wire!(on_recent_history_cleared, |core| {
            core.act(Controller::recent_clear);
        });
        wire!(on_picker_recents_cleared, |core| {
            core.act(Controller::picker_recents_clear);
        });
        wire!(on_section_reset_requested, |core, i| core.section_reset(i));
        wire!(on_reduce_motion_toggled, |core, on| core
            .act(|ctl| ctl.update_settings(|s| s.reduce_motion = on)));
        wire!(on_panel_width_chosen, |core, width| core
            .act(|ctl| ctl.update_settings(
                |s| s.panel_width = u32::try_from(width).unwrap_or(0)
            )));
        wire!(on_dock_edge_chosen, |core, i| core
            .act(|ctl| ctl.dock_to(dock_edge_of(i))));
        wire!(on_dock_trigger_chosen, |core, i| core.act(
            |ctl| ctl.update_settings(|s| s.dock.choose(dock_trigger_of(i)))
        ));
        wire!(on_dock_hover_delay_chosen, |core, ms| core
            .act(|ctl| ctl.update_settings(
                |s| s.dock.hover_delay_ms = u32::try_from(ms).unwrap_or(0)
            )));
        wire!(on_dock_leave_delay_chosen, |core, ms| core
            .act(|ctl| ctl.update_settings(
                |s| s.dock.leave_delay_ms = u32::try_from(ms).unwrap_or(0)
            )));
        wire!(on_backups_keep_chosen, |core, n| core
            .backups_keep_chosen(n));
        wire!(on_backup_folder_choose_requested, |core| core
            .backup_folder_choose());
        wire!(on_backup_folder_reset_requested, |core| core
            .backup_folder_chosen(""));
        wire!(on_trash_days_chosen, |core, n| core
            .act(|ctl| ctl.update_settings(
                |s| s.trash_days = u32::try_from(n).unwrap_or(0).max(1)
            )));
        wire!(on_clipboard_clear_secs_chosen, |core, n| core.act(|ctl| {
            ctl.update_settings(|s| s.clipboard_clear_secs = u32::try_from(n).unwrap_or(0).max(1));
        }));
        wire!(on_recent_max_entries_chosen, |core, n| core.act(|ctl| {
            ctl.update_settings(|s| s.recent_max_entries = u32::try_from(n).unwrap_or(0));
        }));
        wire!(on_recent_max_days_chosen, |core, n| core.act(|ctl| {
            ctl.update_settings(|s| s.recent_max_days = u32::try_from(n).unwrap_or(0));
        }));
        wire!(on_idle_lock_minutes_chosen, |core, n| core.act(|ctl| {
            ctl.update_settings(|s| s.idle_lock_minutes = u32::try_from(n).unwrap_or(0));
        }));
        wire!(on_recent_history_off_kept, |core| core
            .act(Controller::set_recent_history_off_keeping_entries));
        wire!(on_paste_rule_added, |core, name| core
            .paste_rule_added(&name));
        wire!(on_paste_rule_chosen, |core, i, choice| core
            .paste_rule_chosen(crate::binding::index(i), choice));
        wire!(on_paste_rule_removed, |core, i| core
            .paste_rule_removed(crate::binding::index(i)));
        // F1 and the Help link: the user guide, through the same effect the Panel's F1 queues.
        wire!(on_help_requested, |core| core
            .act(|ctl| ctl.main_open_help(HelpTopic::Guide)));
        wire!(on_no_history_app_added, |core, name| core
            .no_history_added(&name));
        wire!(on_no_history_app_removed, |core, i| core
            .no_history_removed(crate::binding::index(i)));
        {
            // Not through `wire!`: it traces every argument, and these are passwords.
            let core = Rc::clone(&core);
            window.on_master_submitted(move |mode, current, new, again| {
                crate::trace!("callback settings on_master_submitted (passwords not shown)");
                core.master_submitted(mode, &current, &new, &again);
            });
        }
        wire!(on_toast_dismissed, |core| core
            .act(Controller::toast_dismiss));
        wire!(on_toast_undo, |core| core.toast_undo());
        wire!(on_toast_hover_changed, |core, on| core
            .act(|ctl| ctl.toast_hover(on)));
        wire!(on_master_unlock_requested, |core| core
            .act(Controller::request_unlock));
        wire!(on_master_lock_requested, |core| core
            .act(Controller::lock_now));
        window.on_master_strength(|password| crate::master_password::strength(&password).level());
        window.set_master_min_length(to_i32(crate::master_password::MIN_LEN));
        {
            use crate::settings as s;
            window.set_panel_width_min(crate::binding::limit(*s::PANEL_WIDTH.start()));
            window.set_panel_width_max(crate::binding::limit(*s::PANEL_WIDTH.end()));
            window.set_dock_hover_delay_max(crate::binding::limit(*s::HOVER_DELAY_MS.end()));
            window.set_dock_leave_delay_max(crate::binding::limit(*s::LEAVE_DELAY_MS.end()));
            window.set_backups_keep_min(crate::binding::limit(*s::BACKUPS_KEEP.start()));
            window.set_backups_keep_max(crate::binding::limit(*s::BACKUPS_KEEP.end()));
            window.set_trash_days_min(crate::binding::limit(*s::TRASH_DAYS.start()));
            window.set_trash_days_max(crate::binding::limit(*s::TRASH_DAYS.end()));
            window.set_clipboard_clear_secs_max(crate::binding::limit(
                *s::CLIPBOARD_CLEAR_SECS.end(),
            ));
        }
        wire!(on_support_requested, |core| core.open_support());
        wire!(on_backup_now_requested, |core| core.backup_now());
        wire!(on_backup_restore_requested, |core, i| core
            .restore(crate::binding::index(i)));
        wire!(on_backup_delete_requested, |core, i| core
            .delete_backup(crate::binding::index(i)));
        wire!(on_open_data_folder_requested, |core| core
            .open_data_folder());
        wire!(on_open_backups_folder_requested, |core| core
            .open_backups_folder());
        wire!(on_export_requested, |core| core.export());
        wire!(on_import_source_chosen, |core, kind| core
            .import_chosen(kind));
        wire!(on_import_confirmed, |core| core.import_confirmed());
        wire!(on_import_triggers_toggled, |core, on| core
            .import_triggers_toggled(on));
        wire!(on_import_cancelled, |core| core.import_cancelled());
        wire!(on_network_file_open, |core| core
            .network_file_answered(true));
        wire!(on_network_file_cancel, |core| core
            .network_file_answered(false));
        wire!(on_erase_confirmed, |core, typed, forget| core
            .erase(&typed, forget));
        {
            let weak = window.as_weak();
            let core = Rc::clone(&core);
            window.on_close_requested(move || {
                // A test that was still waiting for its press ends with the page, and so does a recording.
                core.hotkey_recording(false);
                core.act(Controller::stop_hotkey_test);
                core.network_file_answered(false);
                if let Some(window) = weak.upgrade() {
                    window.invoke_finish_typing();
                    window.invoke_reset_asks();
                    crate::closed_window::hide(&window);
                }
            });
        }
        {
            // The title bar's X (and Alt+F4) reaches the window, not the page's own callback.
            let core = Rc::clone(&core);
            let weak = window.as_weak();
            window.window().on_close_requested(move || {
                core.hotkey_recording(false);
                core.act(Controller::stop_hotkey_test);
                core.network_file_answered(false);
                if let Some(window) = weak.upgrade() {
                    window.invoke_finish_typing();
                    window.invoke_reset_asks();
                    crate::closed_window::hide(&window);
                }
                slint::CloseRequestResponse::KeepWindowShown
            });
        }
        SettingsBinding { core }
    }
}

// ---- Page state -> window ----------------------------------------------------------------------

/// Copies the import preview into the window.
/// The language list: "Follow Windows" in the language now on screen, then each language's own
/// name.
fn set_language_list(window: &ui::SettingsPage) {
    let follow = window.invoke_follow_windows_text();
    window.set_languages(model(
        std::iter::once(follow).chain(LANGUAGE_NAMES.iter().map(|n| SharedString::from(*n))),
    ));
}

fn render_import(window: &ui::SettingsPage, i: &ImportLines) {
    window.set_import_open(i.open);
    window.set_import_name(i.name.as_str().into());
    window.set_import_restore(i.restore);
    window.set_import_problem(i.problem.map_or_else(SharedString::new, |p| {
        wording::import_problem_text(window, p).into()
    }));
    window.set_import_boards(i.boards);
    window.set_import_lists(i.lists);
    window.set_import_items(i.items);
    window.set_import_duplicates(i.duplicates);
    window.set_import_in_trash(i.in_trash);
    window.set_import_triggers(i.triggers);
    window.set_import_trigger_list(i.trigger_list.as_str().into());
    window.set_import_warnings(model(
        i.warnings
            .iter()
            .map(|w| SharedString::from(wording::import_warning_text(window, w))),
    ));
    window.set_import_warnings_more(i.more);
    window.set_import_left_out(i.left_out.map_or(0, |left| to_i32(left.count)));
    window.set_import_left_out_why(
        i.left_out
            .map_or(0, |left| wording::left_out_code(left.why)),
    );
}

/// Updates the hotkey rows in place: a new model would rebuild every recorder and drop the focus
/// from the one the user just set (blind test 1, L11).
fn show_hotkeys(window: &ui::SettingsPage, rows: Vec<ui::HotkeySetting>) {
    if let Some(fresh) = crate::binding::refreshed_model(&window.get_hotkeys(), rows) {
        window.set_hotkeys(fresh);
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one flat pass over the page, a few lines per property"
)]
fn render(window: &ui::SettingsPage, previous: Option<&PageView>, view: &PageView) {
    let differs = |same: &dyn Fn(&PageView) -> bool| previous.is_none_or(|p| !same(p));

    // Not behind `differs`: the text size in force is not part of the view.
    crate::text_scale::apply(&window.global::<ui::SystemLook<'_>>());
    if differs(&|p| p.look == view.look && p.accent == view.accent) {
        window.set_dark(view.look.dark);
        set_look(
            window,
            view.look.high_contrast.as_ref(),
            view.accent.as_ref(),
            view.look.reduce_motion,
        );
    }
    if differs(&|p| p.accent_index == view.accent_index) {
        window.set_accent_index(view.accent_index);
    }
    if differs(&|p| p.hotkeys == view.hotkeys) {
        let rows = view.hotkeys.iter().map(|h| ui::HotkeySetting {
            keys: model(h.keys.iter().map(|k| SharedString::from(k.as_str()))),
            value: h.value.as_str().into(),
            conflict: if h.conflict.is_empty() {
                note_text(window, h.note, &h.value).into()
            } else {
                h.conflict.as_str().into()
            },
            state: h.state,
            alternatives: model(
                h.alternatives
                    .iter()
                    .map(|c| SharedString::from(c.as_str())),
            ),
        });
        show_hotkeys(window, rows.collect());
    }
    if differs(&|p| p.theme_index == view.theme_index) {
        window.set_theme_index(view.theme_index);
    }
    if differs(&|p| p.picker_side_index == view.picker_side_index) {
        window.set_picker_side_index(view.picker_side_index);
    }
    if differs(&|p| p.panel_layout_index == view.panel_layout_index) {
        window.set_panel_layout_index(view.panel_layout_index);
    }
    if differs(&|p| p.panel_search_index == view.panel_search_index) {
        window.set_panel_search_index(view.panel_search_index);
    }
    if differs(&|p| p.panel_switcher_index == view.panel_switcher_index) {
        window.set_panel_switcher_index(view.panel_switcher_index);
    }
    if differs(&|p| p.show_numbers == view.show_numbers) {
        window.set_show_numbers(view.show_numbers);
    }
    if differs(&|p| p.show_symbols_tab == view.show_symbols_tab) {
        window.set_show_symbols_tab(view.show_symbols_tab);
    }
    if differs(&|p| p.show_colours_tab == view.show_colours_tab) {
        window.set_show_colours_tab(view.show_colours_tab);
    }
    if differs(&|p| p.colour_copy_on_pick == view.colour_copy_on_pick) {
        window.set_colour_copy_on_pick(view.colour_copy_on_pick);
    }
    if differs(&|p| p.tray_click_index == view.tray_click_index) {
        window.set_tray_click_index(view.tray_click_index);
    }
    if differs(&|p| p.tray_double_click_opens == view.tray_double_click_opens) {
        window.set_tray_double_click_opens(view.tray_double_click_opens);
    }
    if differs(&|p| p.panel_open_at_index == view.panel_open_at_index) {
        window.set_panel_open_at_index(view.panel_open_at_index);
    }
    if differs(&|p| p.panel_open_at_enabled == view.panel_open_at_enabled) {
        window.set_panel_open_at_enabled(view.panel_open_at_enabled);
    }
    if differs(&|p| p.panel_click_index == view.panel_click_index) {
        window.set_panel_click_index(view.panel_click_index);
    }
    if differs(&|p| p.panel_middle_click_index == view.panel_middle_click_index) {
        window.set_panel_middle_click_index(view.panel_middle_click_index);
    }
    if differs(&|p| p.panel_enter_index == view.panel_enter_index) {
        window.set_panel_enter_index(view.panel_enter_index);
    }
    if differs(&|p| p.main_click_index == view.main_click_index) {
        window.set_main_click_index(view.main_click_index);
    }
    if differs(&|p| p.panel_hide_after_use_index == view.panel_hide_after_use_index) {
        window.set_panel_hide_after_use_index(view.panel_hide_after_use_index);
    }
    if differs(&|p| p.panel_start_visible_index == view.panel_start_visible_index) {
        window.set_panel_start_visible_index(view.panel_start_visible_index);
    }
    // Only a Start with Windows entry has a command line to change.
    window.set_panel_start_visible_enabled(view.autostart);
    if differs(&|p| p.row_density_index == view.row_density_index) {
        window.set_row_density_index(view.row_density_index);
    }
    if differs(&|p| p.moment_index == view.moment_index) {
        window.set_moment_index(model(view.moment_index.iter().copied()));
    }
    if differs(&|p| p.moment_custom == view.moment_custom) {
        window.set_moment_custom(model(view.moment_custom.iter().map(|t| t.as_str().into())));
    }
    if differs(&|p| p.moment_error == view.moment_error) {
        window.set_moment_error(model(view.moment_error.iter().map(|t| t.as_str().into())));
    }
    if differs(&|p| p.moment_previews == view.moment_previews) {
        window.set_moment_previews(model(
            view.moment_previews
                .iter()
                .map(|list| model(list.iter().map(|t| SharedString::from(t.as_str())))),
        ));
    }
    if differs(&|p| p.language_index == view.language_index) {
        window.set_language_index(view.language_index);
    }
    window.set_autostart_off_in_windows(view.autostart_off_in_windows);
    if differs(&|p| p.autostart == view.autostart) {
        window.set_autostart(view.autostart);
    }
    if differs(&|p| p.close_to_tray == view.close_to_tray) {
        window.set_close_to_tray(view.close_to_tray);
    }
    if differs(&|p| p.other_library == view.other_library) {
        window.set_other_library(view.other_library);
    }
    if differs(&|p| p.explorer_menu == view.explorer_menu) {
        window.set_explorer_menu(view.explorer_menu);
    }
    if differs(&|p| p.panel_in_taskbar == view.panel_in_taskbar) {
        window.set_panel_in_taskbar(view.panel_in_taskbar);
    }
    if differs(&|p| p.panel_hide_on_blur == view.panel_hide_on_blur) {
        window.set_panel_hide_on_blur(view.panel_hide_on_blur);
    }
    if differs(&|p| p.dock_full_edge == view.dock_full_edge) {
        window.set_dock_full_edge(view.dock_full_edge);
    }
    if differs(&|p| p.picker_app_first == view.picker_app_first) {
        window.set_picker_app_first(view.picker_app_first);
    }
    if differs(&|p| p.screenshot_keep_panel == view.screenshot_keep_panel) {
        window.set_screenshot_keep_panel(view.screenshot_keep_panel);
    }
    if differs(&|p| p.recent_keep_unknown_source == view.recent_keep_unknown_source) {
        window.set_recent_keep_unknown_source(view.recent_keep_unknown_source);
    }
    if differs(&|p| p.expand_triggers == view.expand_triggers) {
        window.set_expand_triggers(view.expand_triggers);
    }
    if differs(&|p| p.suggest_triggers == view.suggest_triggers) {
        window.set_suggest_triggers(view.suggest_triggers);
    }
    if differs(&|p| p.recent_history == view.recent_history) {
        window.set_recent_history(view.recent_history);
    }
    if differs(&|p| p.recent_max_entries == view.recent_max_entries) {
        window.set_recent_max_entries(view.recent_max_entries);
    }
    if differs(&|p| p.recent_max_days == view.recent_max_days) {
        window.set_recent_max_days(view.recent_max_days);
    }
    if differs(&|p| p.recent_count == view.recent_count) {
        window.set_recent_count(view.recent_count);
    }
    if differs(&|p| p.idle_lock_minutes == view.idle_lock_minutes) {
        window.set_master_idle_minutes(view.idle_lock_minutes);
    }
    if differs(&|p| p.backups_keep == view.backups_keep) {
        window.set_backups_keep(view.backups_keep);
    }
    if differs(&|p| p.trash_days == view.trash_days) {
        window.set_trash_days(view.trash_days);
    }
    if differs(&|p| p.clipboard_clear_secs == view.clipboard_clear_secs) {
        window.set_clipboard_clear_secs(view.clipboard_clear_secs);
    }
    if differs(&|p| p.reduce_motion == view.reduce_motion) {
        window.set_reduce_motion(view.reduce_motion);
    }
    if differs(&|p| p.panel_width == view.panel_width) {
        window.set_panel_width(view.panel_width);
    }
    if differs(&|p| p.dock_edge_index == view.dock_edge_index) {
        window.set_dock_edge_index(view.dock_edge_index);
    }
    if differs(&|p| p.dock_trigger_index == view.dock_trigger_index) {
        window.set_dock_trigger_index(view.dock_trigger_index);
    }
    if differs(&|p| p.dock_hover_delay == view.dock_hover_delay) {
        window.set_dock_hover_delay(view.dock_hover_delay);
    }
    if differs(&|p| p.dock_leave_delay == view.dock_leave_delay) {
        window.set_dock_leave_delay(view.dock_leave_delay);
    }
    if differs(&|p| p.paste_rules == view.paste_rules) {
        window.set_paste_rules(model(view.paste_rules.iter().map(|(exe, choice)| {
            ui::PasteRuleRow {
                exe: exe.as_str().into(),
                choice: *choice,
            }
        })));
    }
    if differs(&|p| p.paste_rule_error == view.paste_rule_error) {
        window.set_paste_rule_error(view.paste_rule_error.as_str().into());
    }
    if differs(&|p| p.text_size_index == view.text_size_index) {
        window.set_text_size_index(view.text_size_index);
    }
    if differs(&|p| p.last_backup == view.last_backup) {
        window.set_last_backup(view.last_backup.as_str().into());
    }
    if differs(&|p| p.last_backup_size == view.last_backup_size) {
        window.set_last_backup_size(view.last_backup_size.as_str().into());
    }
    if differs(&|p| p.last_backup_items == view.last_backup_items) {
        window.set_last_backup_items(view.last_backup_items);
    }
    if differs(&|p| p.backup_folder == view.backup_folder) {
        window.set_backup_folder(view.backup_folder.as_str().into());
    }
    if differs(&|p| p.backup_folder_default == view.backup_folder_default) {
        window.set_backup_folder_default(view.backup_folder_default);
    }
    if differs(&|p| p.backup_folder_network == view.backup_folder_network) {
        window.set_backup_folder_network(view.backup_folder_network);
    }
    if differs(&|p| p.backup_folder_sync == view.backup_folder_sync) {
        window.set_backup_folder_sync(view.backup_folder_sync.as_str().into());
    }
    if differs(&|p| p.backups_removed == view.backups_removed) {
        window.set_backups_removed(view.backups_removed);
    }
    if differs(&|p| p.no_history_apps == view.no_history_apps) {
        window.set_no_history_apps(model(
            view.no_history_apps
                .iter()
                .map(|a| SharedString::from(a.as_str())),
        ));
    }
    if differs(&|p| p.no_history_error == view.no_history_error) {
        window.set_no_history_error(view.no_history_error.as_str().into());
    }
    if differs(&|p| p.master_state == view.master_state) {
        window.set_master_state(view.master_state);
    }
    if differs(&|p| p.master_locked == view.master_locked) {
        window.set_master_locked(view.master_locked);
    }
    if differs(&|p| p.hello_offered == view.hello_offered) {
        window.set_hello_offered(view.hello_offered);
    }
    if differs(&|p| p.hello_unlock == view.hello_unlock) {
        window.set_hello_unlock(view.hello_unlock);
    }
    if differs(&|p| p.has_data_folder == view.has_data_folder) {
        window.set_has_data_folder(view.has_data_folder);
    }
    if differs(&|p| p.backups == view.backups) {
        window.set_backups(model(view.backups.iter().map(|b| ui::BackupRow {
            date: b.date.as_str().into(),
            size: b.size.as_str().into(),
            kind: b.kind,
        })));
    }
    if differs(&|p| p.import == view.import) {
        render_import(window, &view.import);
    }
    if differs(&|p| p.toast == view.toast) {
        if let Some(toast) = &view.toast {
            window.set_toast_kind(match toast.kind {
                ToastKind::Neutral => ui::ToastKind::Neutral,
                ToastKind::Success => ui::ToastKind::Success,
                ToastKind::Danger => ui::ToastKind::Danger,
            });
            window.set_toast_phase(match toast.phase {
                ToastPhase::Enter => ui::ToastPhase::Enter,
                ToastPhase::Hold => ui::ToastPhase::Hold,
                ToastPhase::Exit => ui::ToastPhase::Exit,
            });
            window.set_toast_undo_label(wording::toast_button_text(window, toast).into());
            window.set_toast_text(wording::toast_text(window, &toast.message).into());
        } else {
            window.set_toast_text(SharedString::new());
            window.set_toast_undo_label(SharedString::new());
            window.set_toast_phase(ui::ToastPhase::Exit);
        }
    }
}

// ---- Opening the window on demand --------------------------------------------------------------

thread_local! {
    /// Opens the Settings page; set by [`SettingsUi::new`]. The Main window's Settings button
    /// reaches the page through [`request_open`] because it is created long before the host
    /// could hand it anything.
    static OPENER: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Opens the Settings page on the Import preview of a file.
type ImportOpener = Rc<dyn Fn(PathBuf)>;

thread_local! {
    /// Set by [`SettingsUi::new`].
    static IMPORT_OPENER: RefCell<Option<ImportOpener>> = const { RefCell::new(None) };
}

/// Opens the Settings page with the Import preview of the `.snipdeck` file `path` (a file
/// opened from the shell). Returns whether a host is there to do it. UI thread only.
pub fn request_import_file(path: PathBuf) -> bool {
    let opener = IMPORT_OPENER.with(|o| o.borrow().clone());
    opener.map(|opener| opener(path)).is_some()
}

/// Opens the Settings page (creating it the first time), if the host made one with
/// [`SettingsUi::new`]. UI thread only.
pub fn request_open() {
    let opener = OPENER.with(|o| o.borrow().clone());
    if let Some(opener) = opener {
        opener();
    }
}

thread_local! {
    /// The section the next open should scroll to (an index of the page's section links), set by
    /// [`request_open_section`].
    static PENDING_SECTION: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
}

/// The page's section links, by index: the Privacy section holds the Recent switch.
pub const SECTION_PRIVACY: i32 = 4;

/// Opens the Settings page scrolled to the section with this index (see the page's "Jump to a
/// section" list), for a link such as the Recent empty state's "Open Settings". UI thread only.
pub fn request_open_section(section: i32) {
    PENDING_SECTION.with(|p| p.set(Some(section)));
    request_open();
}

/// Creates the Settings page the first time it is asked for, binds it, and shows and raises it
/// every time. Not generic: the host keeps one of these.
pub struct SettingsUi {
    open: Box<dyn Fn() -> Result<(), slint::PlatformError>>,
    window: Rc<dyn Fn() -> Option<ui::SettingsPage>>,
}

impl std::fmt::Debug for SettingsUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsUi").finish_non_exhaustive()
    }
}

/// How `window` closes with its owner.
fn register_settings_closer<C, K, T>(
    window: &ui::SettingsPage,
    controller: &Rc<RefCell<Controller<Store, C, K, T>>>,
    host: &Rc<dyn SettingsHost>,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let weak = window.as_weak();
    let owned = Rc::downgrade(controller);
    let shortcuts = Rc::clone(host);
    crate::ownership::register_closer(crate::ownership::Win::Settings, move || {
        // Closed with its owner: end a waiting test; a typed number needs a free controller.
        let free = end_shortcut_work(&owned, &shortcuts);
        if let Some(w) = weak.upgrade() {
            if free {
                w.invoke_finish_typing();
            }
            w.invoke_network_file_cancel();
            w.invoke_reset_asks();
            crate::closed_window::hide(&w);
        }
    });
}

impl SettingsUi {
    /// A Settings page for `controller`, not created yet. `data_dir` is the library's folder
    /// (`None` in the demo) and `host` does what the page asks of the machine.
    pub fn new<C, K, T>(
        controller: &Rc<RefCell<Controller<Store, C, K, T>>>,
        data_dir: Option<PathBuf>,
        host: Rc<dyn SettingsHost>,
    ) -> Self
    where
        C: Clipboard + ClipboardText + 'static,
        K: Keyboard + 'static,
        T: Timing + 'static,
    {
        type Slot<C, K, T> = Rc<RefCell<Option<(ui::SettingsPage, SettingsBinding<C, K, T>)>>>;
        let slot: Slot<C, K, T> = Rc::default();
        let open = {
            let slot_handle = Rc::clone(&slot);
            let slot = Rc::clone(&slot);
            let controller = Rc::clone(controller);
            Box::new(move || {
                let mut slot = slot.borrow_mut();
                if slot.is_none() {
                    let window = create_window(ui::SettingsPage::new)?;
                    crate::dropdown_window::serve_regular(&window);
                    crate::native_window::size_before_show(
                        window.window(),
                        (window.get_wanted_width(), window.get_wanted_height()),
                    );
                    let binding = Controller::bind_settings(
                        &controller,
                        &window,
                        data_dir.clone(),
                        Rc::clone(&host),
                    );
                    register_settings_closer(&window, &controller, &host);
                    // A hidden window keeps its accessibility tree (M16): a closed Settings page
                    // is let go of, and the next open makes it again.
                    crate::closed_window::release_on_hide(&window, Rc::downgrade(&slot_handle));
                    *slot = Some((window, binding));
                }
                let Some((window, binding)) = slot.as_ref() else {
                    return Ok(());
                };
                // Already up (a second click on a Settings entry): only bring it forward. An open
                // preview, password form or Erase form is not thrown away.
                let was_up = window.window().is_visible();
                if !was_up {
                    crate::native_window::place_over_owner(window.window());
                    window.invoke_reset_asks();
                    // A search typed last time must not filter the page on this look.
                    ui::SettingsFilter::get(window).set_query(SharedString::new());
                }
                window.show()?;
                if !was_up {
                    crate::ownership::opened(crate::ownership::Win::Settings);
                    fit_when_settled(window);
                    // A PIN added or removed since the last look shows in the Hello row.
                    crate::unlock_binding::refresh_hello(&controller);
                    // The page was hidden, so it skipped the redraws; draw it now that it is up.
                    binding.opened();
                }
                if let Some(section) = PENDING_SECTION.with(std::cell::Cell::take) {
                    // The search would hide the section; the jump runs on the next change of `jump-seq`.
                    let filter = ui::SettingsFilter::get(window);
                    filter.set_query(SharedString::new());
                    filter.set_jump_target(section);
                    filter.set_jump_seq(filter.get_jump_seq() + 1);
                    if !was_up {
                        // A page only just opened is still building rows and taking its size, so the first
                        // jump can miss its switch (round 7, M7): go again once it has settled.
                        let weak = window.as_weak();
                        slint::Timer::single_shot(
                            std::time::Duration::from_millis(120),
                            move || {
                                if let Some(window) = weak.upgrade() {
                                    let filter = ui::SettingsFilter::get(&window);
                                    filter.set_jump_seq(filter.get_jump_seq() + 1);
                                }
                            },
                        );
                    }
                }
                crate::native_window::activate_regular(window);
                Ok(())
            })
        };
        let window: Rc<dyn Fn() -> Option<ui::SettingsPage>> = {
            let slot = Rc::clone(&slot);
            Rc::new(move || {
                slot.borrow()
                    .as_ref()
                    .map(|(window, _)| window.clone_strong())
            })
        };
        let open: Rc<dyn Fn() -> Result<(), slint::PlatformError>> = Rc::new(open);
        IMPORT_OPENER.with(|o| {
            let (open, slot) = (Rc::clone(&open), Rc::clone(&slot));
            *o.borrow_mut() = Some(Rc::new(move |path| {
                if let Err(e) = open() {
                    crate::trace!("cannot open the settings: {e}");
                    return;
                }
                if let Some((_, binding)) = slot.borrow().as_ref() {
                    binding.import_file(path);
                }
            }));
        });
        OPENER.with(|o| {
            let open = Rc::clone(&open);
            *o.borrow_mut() = Some(Rc::new(move || {
                if let Err(e) = open() {
                    crate::trace!("cannot open the settings: {e}");
                }
            }));
        });
        Self {
            open: Box::new(move || open()),
            window,
        }
    }

    /// Creates the page if this is the first time, then shows it and brings it to the front.
    ///
    /// # Errors
    ///
    /// The windowing system failed to create or show it.
    pub fn open(&self) -> Result<(), slint::PlatformError> {
        (self.open)()
    }

    /// The page, once it has been created.
    #[must_use]
    pub fn window(&self) -> Option<ui::SettingsPage> {
        (self.window)()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn autostart_errors_pick_their_toast() {
        use super::AutostartError as E;
        assert_eq!(E::SwitchedOff.toast(), ToastMessage::AutostartSwitchedOff);
        assert_eq!(E::Policy.toast(), ToastMessage::AutostartPolicy);
        assert_eq!(E::Other("x".into()).toast(), ToastMessage::AutostartFailed);
    }

    use super::*;
    use crate::host::FakeHotkeys;

    /// Blind test 2, H12: two backups of one day were both named "2026-11-30"; a manual one carries its time.
    #[test]
    fn a_backup_row_names_its_time_when_it_has_one() {
        let date = jiff::civil::date(2026, 11, 30);
        assert_eq!(backup_label(date, None), "2026-11-30");
        // Blind test 3 M19: two manual backups in one minute were identical rows, so the label has seconds.
        assert_eq!(backup_label(date, Some((9, 5, 7))), "2026-11-30 09:05:07");
        assert_eq!(backup_label(date, Some((23, 59, 0))), "2026-11-30 23:59:00");
        assert_ne!(
            backup_label(date, Some((9, 5, 7))),
            backup_label(date, Some((9, 5, 8)))
        );
    }

    /// The refusals' sentences come from the page's text table: English here, the build's source
    /// language (headless backend, one per test thread).
    #[test]
    fn a_hotkey_change_updates_the_rows_in_place() {
        i_slint_backend_testing::init_no_event_loop();
        let page = ui::SettingsPage::new().expect("settings page");
        let row = |v: &str| ui::HotkeySetting {
            value: v.into(),
            ..Default::default()
        };
        show_hotkeys(&page, vec![row("Ctrl+Alt+V"), row("")]);
        let before = page.get_hotkeys();
        show_hotkeys(&page, vec![row("Ctrl+Alt+V"), row("Ctrl+Alt+C")]);
        assert!(
            page.get_hotkeys() == before,
            "the same model, so the recorders stay"
        );
        assert_eq!(
            slint::Model::row_data(&before, 1).unwrap().value,
            "Ctrl+Alt+C"
        );
    }

    #[test]
    fn the_refusal_sentences_read_in_english() {
        i_slint_backend_testing::init_no_event_loop();
        let page = ui::SettingsPage::new().expect("settings page");
        assert_eq!(
            hotkey_refusal_text(
                &page,
                HotkeyRefusal::Refused(HotkeyFailure::InUse),
                "Ctrl+Alt+V"
            ),
            "Another program already uses Ctrl+Alt+V."
        );
        assert_eq!(
            program_refusal_text(&page, &ProgramRefusal::Listed("putty.exe".to_owned())),
            "putty.exe is already in the list."
        );
        assert_eq!(
            program_refusal_text(&page, &ProgramRefusal::HasPath),
            "Use just the program’s file name, like notepad.exe."
        );
    }

    #[test]
    fn only_the_exact_word_confirms_the_erase() {
        assert!(erase_confirmed("DELETE"));
        for typed in [
            "",
            "delete",
            "Delete",
            "DELETE ",
            " DELETE",
            "DELET",
            "DELETEE",
            "DELETE\n",
            "\u{ff24}ELETE",
        ] {
            assert!(!erase_confirmed(typed), "{typed:?}");
        }
    }

    #[test]
    fn the_settings_search_ignores_case_and_wants_every_word() {
        assert!(settings_match("Keep running in the tray", "TRAY"));
        assert!(settings_match("Panel width", "width panel"));
        assert!(settings_match("Theme", "  "));
        assert!(!settings_match("Theme", "panel"));
    }

    #[test]
    fn a_new_shortcut_replaces_only_its_own_action() {
        let current = Hotkeys::new_install();
        let next = with_hotkey(&current, HotkeyAction::Capture, "ctrl+alt+k").expect("free");
        assert_eq!(next.capture, "Ctrl+Alt+K");
        assert_eq!(next.picker, current.picker);
        assert_eq!(next.toggle_panel, current.toggle_panel);
    }

    #[test]
    fn a_shortcut_another_action_has_is_refused_and_names_that_action() {
        let current = Hotkeys::new_install();
        let taken = current.picker.clone();
        assert_eq!(
            with_hotkey(&current, HotkeyAction::Capture, &taken),
            Err(HotkeyRefusal::UsedBy(HotkeyAction::Picker))
        );
        // Re-recording an action's own shortcut is not a clash.
        assert!(with_hotkey(&current, HotkeyAction::Picker, &taken).is_ok());
    }

    #[test]
    fn text_that_is_not_a_shortcut_is_refused() {
        for combo in ["", "Ctrl+", "Hyper+Q", "K"] {
            assert_eq!(
                with_hotkey(&Hotkeys::new_install(), HotkeyAction::Capture, combo),
                Err(HotkeyRefusal::NotAShortcut),
                "{combo:?}"
            );
        }
    }

    #[test]
    fn applying_the_hotkeys_removes_the_ones_that_are_off() {
        let mut backend = FakeHotkeys::default();
        // Capture has no chord until the user sets one.
        let all = Hotkeys {
            capture: "Ctrl+Alt+C".into(),
            ..Hotkeys::new_install()
        };
        assert_eq!(apply_hotkeys(&mut backend, &all), Vec::new());
        assert_eq!(backend.registered.len(), 4);

        let off = without_hotkey(&all, HotkeyAction::Capture);
        assert_eq!(apply_hotkeys(&mut backend, &off), Vec::new());
        let ids: Vec<u32> = backend.registered.iter().map(|(id, _)| *id).collect();
        assert!(!ids.contains(&host::id_of(HotkeyAction::Capture)));
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn a_reserved_chord_is_refused_with_its_reason_not_as_nonsense() {
        let now = Hotkeys::new_install();
        let refused = |combo| with_hotkey(&now, HotkeyAction::Capture, combo).unwrap_err();
        assert_eq!(
            refused("Ctrl+V"),
            HotkeyRefusal::Reserved(Reserved::Clipboard)
        );
        assert_eq!(
            refused("F5"),
            HotkeyRefusal::Reserved(Reserved::BareFunctionKey)
        );
        assert_eq!(refused("Alt+F"), HotkeyRefusal::Reserved(Reserved::Menu));
        assert_eq!(refused("Win+L"), HotkeyRefusal::Reserved(Reserved::System));
        assert_eq!(refused("banana"), HotkeyRefusal::NotAShortcut);
    }

    #[test]
    fn a_failed_hotkey_with_a_windows_code_or_an_own_conflict_is_kept_for_its_row() {
        let mut backend = FakeHotkeys::default();
        let clash = Hotkeys {
            toggle_panel: "Ctrl+Shift+Y".into(),
            picker: "Ctrl+Shift+Y".into(),
            capture: String::new(),
            paste_next: String::new(),
            paste_back: String::new(),
            paste_restart: String::new(),
            later: std::collections::BTreeMap::default(),
        };
        let problems = apply_hotkeys(&mut backend, &clash);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].failure, HotkeyFailure::OwnAction);
    }

    #[test]
    fn two_shortcuts_can_swap_chords_in_one_apply() {
        let mut backend = FakeHotkeys::default();
        let before = Hotkeys {
            toggle_panel: "Ctrl+Shift+Y".into(),
            picker: "Ctrl+Shift+U".into(),
            capture: String::new(),
            paste_next: String::new(),
            paste_back: String::new(),
            paste_restart: String::new(),
            later: std::collections::BTreeMap::default(),
        };
        assert_eq!(apply_hotkeys(&mut backend, &before), Vec::new());
        let swapped = Hotkeys {
            toggle_panel: "Ctrl+Shift+U".into(),
            picker: "Ctrl+Shift+Y".into(),
            ..before.clone()
        };
        assert_eq!(apply_hotkeys(&mut backend, &swapped), Vec::new());
        let of = |action| {
            backend
                .registered
                .iter()
                .find(|(id, _)| *id == host::id_of(action))
                .map(|(_, c)| c.to_string())
        };
        assert_eq!(
            of(HotkeyAction::TogglePanel).as_deref(),
            Some("Ctrl+Shift+U")
        );
        assert_eq!(of(HotkeyAction::Picker).as_deref(), Some("Ctrl+Shift+Y"));
    }

    #[test]
    fn a_shortcut_another_program_owns_is_reported_for_its_action() {
        let mut backend = FakeHotkeys {
            taken: vec!["Ctrl+Alt+K".into()],
            ..FakeHotkeys::default()
        };
        let next =
            with_hotkey(&Hotkeys::new_install(), HotkeyAction::Capture, "Ctrl+Alt+K").unwrap();
        let problems = apply_hotkeys(&mut backend, &next);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].action, HotkeyAction::Capture);
        assert_eq!(problems[0].failure, HotkeyFailure::InUse);
    }

    #[test]
    fn program_names_are_trimmed_lower_cased_and_not_repeated() {
        let none: Vec<String> = Vec::new();
        let one = with_program(&none, "  KeePass.EXE ").unwrap();
        assert_eq!(one, ["keepass.exe"]);
        assert_eq!(
            with_program(&one, "keepass.exe"),
            Err(ProgramRefusal::Listed("keepass.exe".into()))
        );
        assert_eq!(with_program(&one, "  "), Err(ProgramRefusal::Empty));
        assert_eq!(
            with_program(&one, r"C:\Program Files\KeePass\keepass.exe"),
            Err(ProgramRefusal::HasPath)
        );
        assert_eq!(
            with_program(&one, "putty.exe").unwrap(),
            ["keepass.exe", "putty.exe"]
        );
    }

    #[test]
    fn a_program_list_has_a_sane_name_length_and_count() {
        let long = "a".repeat(MAX_PROGRAM_NAME + 1);
        assert_eq!(with_program(&[], &long), Err(ProgramRefusal::TooLong));
        let longest = "b".repeat(MAX_PROGRAM_NAME);
        assert_eq!(
            with_program(&[], &longest).unwrap(),
            std::slice::from_ref(&longest)
        );
        let full: Vec<String> = (0..MAX_PROGRAMS).map(|i| format!("app{i}.exe")).collect();
        assert_eq!(
            with_program(&full, "one-more.exe"),
            Err(ProgramRefusal::Full)
        );
        // A repeat is reported as a repeat, even in a full list.
        assert_eq!(
            with_program(&full, "APP3.exe"),
            Err(ProgramRefusal::Listed("app3.exe".into()))
        );
    }

    #[test]
    fn sizes_read_in_the_unit_a_person_would_use() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(812), "812 B");
        assert_eq!(human_size(1024), "1 KB");
        assert_eq!(human_size(1025), "2 KB");
        assert_eq!(human_size(34 * 1024), "34 KB");
        assert_eq!(human_size(1024 * 1024), "1.0 MB");
        assert_eq!(human_size(1024 * 1024 * 3 / 2), "1.5 MB");
    }

    #[test]
    fn the_dock_to_choice_maps_to_an_edge_and_back() {
        assert_eq!(dock_edge_index(None), 0);
        for (i, edge) in DockEdge::ALL.into_iter().enumerate() {
            let index = to_i32(i + 1);
            assert_eq!(dock_edge_index(Some(edge)), index, "{edge:?}");
            assert_eq!(dock_edge_of(index), Some(edge), "{edge:?}");
        }
        assert_eq!(dock_edge_of(0), None, "floating");
        assert_eq!(dock_edge_of(-1), None);
        assert_eq!(dock_edge_of(99), None);
    }

    #[test]
    fn the_trigger_segments_map_to_a_trigger_and_back() {
        for (i, trigger) in DockTrigger::ALL.into_iter().enumerate() {
            assert_eq!(dock_trigger_index(trigger), to_i32(i), "{trigger:?}");
            assert_eq!(dock_trigger_of(to_i32(i)), trigger);
        }
        assert_eq!(dock_trigger_of(-3), DockTrigger::Off);
        assert_eq!(dock_trigger_of(42), DockTrigger::Off);
    }

    #[test]
    fn a_shortcut_splits_into_one_chip_per_key() {
        assert_eq!(key_chips("Ctrl+Alt+V"), ["Ctrl", "Alt", "V"]);
        assert_eq!(key_chips("Ctrl++"), ["Ctrl", "+"]);
        assert_eq!(key_chips(""), [] as [String; 0]);
    }

    #[test]
    fn every_language_has_a_name_and_a_tag() {
        assert_eq!(LANGUAGE_NAMES.len(), LANGUAGE_TAGS.len());
        assert_eq!(language_index(""), 0);
        assert_eq!(language_index("en"), 1);
        assert_eq!(language_index("PT-br"), 5);
        assert_eq!(language_index("tlh"), 0, "an unknown tag follows Windows");
    }
}
