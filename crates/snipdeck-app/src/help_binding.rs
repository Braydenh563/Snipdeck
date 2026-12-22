//! Binds the Help window (Troubleshoot and About) to the [`Controller`]: runs the doctor's
//! checks ([`crate::doctor`]) on the real library, offers their fixes, opens folders and links,
//! and copies the diagnostic report.
//!
//! Everything the window does to the machine goes through [`HelpHost`], so tests can bring a
//! fake. The window is created the first time it is asked for and is single: asking again
//! raises it. Nothing is fetched from the network; "Check for updates" opens the releases page
//! in the browser.

use std::{
    cell::{Cell, RefCell},
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    rc::{Rc, Weak},
};

use jiff::civil::Date;
use slint::{ComponentHandle, Global, Model, SharedString};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_portable::backup;
use snipdeck_store::Store;
use snipdeck_ui as ui;

use crate::{
    binding::{arm_toast, model, redraw_all, register_redraw},
    controller::{ArchiveEnd, Controller, HelpTopic, ToastPhase, ToastView, spawn_archive},
    crash,
    doctor::{self, Check, DoctorHost, Fix, ReportInfo, Status},
    host::ClipboardText,
    main_binding::{create_window, set_look},
    native_window::fit_when_settled,
    settings::{HotkeyAction, Hotkeys},
    shortcuts::{self, Scope},
    tips,
    toast::{ShortcutState, ToastKind, ToastMessage},
    wording,
};

/// The project's home, shown under "Source code".
pub const REPO_URL: &str = "https://github.com/Braydenh563/Snipdeck";
/// "Check for updates" opens this page; the app fetches nothing itself.
pub const RELEASES_URL: &str = "https://github.com/Braydenh563/Snipdeck/releases";
/// The page "Check for updates" opens now: the Store's updates page in the packaged build (the
/// Store does the updating), [`RELEASES_URL`] otherwise.
fn updates_url() -> &'static str {
    snipdeck_platform::startup_task::updates_url(crate::platform::is_packaged(), RELEASES_URL)
}

/// The optional "Support Snipdeck" page (Buy Me a Coffee), opened in the browser. Giving is
/// voluntary: nothing in the app changes with it and the app handles no payment data.
pub const SUPPORT_URL: &str = "https://buymeacoffee.com/braydenh563";

/// The user guide, opened in the browser by [`HelpTopic::Guide`].
pub const GUIDE_URL: &str = "https://github.com/Braydenh563/Snipdeck/blob/main/docs/user-guide.md";

// ---- What the machine is asked to do -----------------------------------------------------------

/// What the Help window asks of the machine. [`SystemHelpHost`] is the real one.
pub trait HelpHost {
    /// Shows `folder` in the file manager.
    ///
    /// # Errors
    ///
    /// The file manager could not be started.
    fn open_folder(&self, folder: &Path) -> Result<(), String>;

    /// Opens `url` in the default browser.
    ///
    /// # Errors
    ///
    /// The browser could not be started.
    fn open_url(&self, url: &str) -> Result<(), String>;

    /// Opens `file` with the program the system associates with it.
    ///
    /// # Errors
    ///
    /// The program could not be started.
    fn open_file(&self, file: &Path) -> Result<(), String>;

    /// The operating system and its build, for the report.
    fn os_summary(&self) -> String;

    /// Writes the licence and third-party notices (compiled into the program) to a text file and
    /// returns where it is.
    ///
    /// # Errors
    ///
    /// The file could not be written.
    fn write_notices(&self) -> Result<PathBuf, String>;
}

/// Keeps a console child of this windows-subsystem program from opening a console window.
fn no_console_window(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// [`HelpHost`] on the real system.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemHelpHost;

pub(crate) fn launch(target: &OsStr) -> Result<(), String> {
    // Windows: `ShellExecuteW`, whose result says whether the page or folder was opened.
    #[cfg(windows)]
    {
        snipdeck_platform::windows::shell_open::open(target)
    }
    #[cfg(not(windows))]
    launch_command(target)
}

#[cfg(not(windows))]
fn launch_command(target: &OsStr) -> Result<(), String> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(target)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

impl HelpHost for SystemHelpHost {
    fn open_folder(&self, folder: &Path) -> Result<(), String> {
        launch(folder.as_os_str())
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        launch(OsStr::new(url))
    }

    fn open_file(&self, file: &Path) -> Result<(), String> {
        launch(file.as_os_str())
    }

    fn os_summary(&self) -> String {
        if cfg!(windows)
            && let Ok(out) = {
                let mut cmd = std::process::Command::new("cmd");
                cmd.args(["/c", "ver"]);
                no_console_window(&mut cmd);
                cmd.output()
            }
        {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !text.is_empty() {
                return text;
            }
        }
        std::env::consts::OS.to_owned()
    }

    fn write_notices(&self) -> Result<PathBuf, String> {
        crate::notices::write(&crate::notices::default_dir()).map_err(|e| e.to_string())
    }
}

// ---- The doctor on the real library ------------------------------------------------------------

/// The facts of [`DoctorHost`] for one run of the checks: what only the UI thread knows (the date,
/// the shortcuts, the tray icon) is copied in, and what touches the disk is read here, on the
/// worker thread, through a second read-only handle on the library.
struct WorkerDoctor {
    data_dir: PathBuf,
    /// Where the backups are kept (the setting, or the data folder's own).
    backup_dir: PathBuf,
    store: Result<Store, String>,
    today: Date,
    shortcuts_unset: Vec<HotkeyAction>,
    /// Set, but the system or another app did not let them register.
    shortcuts_failed: Vec<HotkeyAction>,
    tray_present: bool,
    /// Why the last typed trigger was not expanded, if one was not.
    skipped_trigger: Option<crate::controller::SkipReason>,
}

impl WorkerDoctor {
    fn new(
        data_dir: PathBuf,
        backup_dir: PathBuf,
        today: Date,
        hotkeys: &Hotkeys,
        failed: Vec<HotkeyAction>,
        tray_present: bool,
        skipped_trigger: Option<crate::controller::SkipReason>,
    ) -> Self {
        let store = Store::open_reader(&data_dir, None).map_err(|e| e.to_string());
        Self {
            data_dir,
            backup_dir,
            store,
            today,
            shortcuts_unset: unset_actions(hotkeys),
            shortcuts_failed: failed,
            tray_present,
            skipped_trigger,
        }
    }

    fn store(&self) -> Result<&Store, String> {
        self.store.as_ref().map_err(Clone::clone)
    }
}

/// The global shortcuts the user left empty.
pub(crate) fn unset_actions(hotkeys: &Hotkeys) -> Vec<HotkeyAction> {
    HotkeyAction::CORE
        .into_iter()
        .filter(|action| {
            let chord = match action {
                HotkeyAction::TogglePanel => &hotkeys.toggle_panel,
                HotkeyAction::Picker => &hotkeys.picker,
                HotkeyAction::Capture => &hotkeys.capture,
                HotkeyAction::PasteNext => &hotkeys.paste_next,
                HotkeyAction::PasteBack => &hotkeys.paste_back,
                HotkeyAction::PasteRestart => &hotkeys.paste_restart,
            };
            chord.is_empty()
        })
        .collect()
}

impl DoctorHost for WorkerDoctor {
    fn today(&self) -> Date {
        self.today
    }

    fn data_dir_writable(&self) -> Result<(), String> {
        let probe = self.data_dir.join(".snipdeck-write-test");
        fs::write(&probe, b"").map_err(|e| e.to_string())?;
        fs::remove_file(&probe).map_err(|e| e.to_string())
    }

    /// Not known: the standard library cannot ask a drive for its free space.
    fn free_bytes(&self) -> Option<u64> {
        None
    }

    fn data_folder_risks(&self) -> Vec<snipdeck_portable::FolderRisk> {
        snipdeck_portable::folder_risks(&self.data_dir)
    }

    fn attachment_bytes(&self) -> Option<u64> {
        crate::doctor::folder_bytes(&self.data_dir.join("blobs"))
    }

    fn item_count(&self) -> Option<usize> {
        use snipdeck_store::ItemRepo;
        Some(self.store().ok()?.all_items().ok()?.len())
    }

    fn integrity(&self) -> Result<Vec<String>, String> {
        self.store()?.check_integrity().map_err(|e| e.to_string())
    }

    fn backup_dates(&self) -> Result<Vec<Date>, String> {
        let id = self
            .store()
            .ok()
            .and_then(snipdeck_store::Store::library_id);
        backup::list_backups(&self.backup_dir)
            .map(|files| {
                files
                    .into_iter()
                    .filter(|f| !f.is_foreign_to(id.as_deref()))
                    .map(|f| f.date)
                    .collect()
            })
            .map_err(|e| e.to_string())
    }

    fn sensitive_items(&self) -> Result<usize, String> {
        self.store()?.count_sensitive().map_err(|e| e.to_string())
    }

    fn key_ring_exists(&self) -> Result<bool, String> {
        self.store()?.key_ring_exists().map_err(|e| e.to_string())
    }

    fn plain_sensitive(&self) -> Result<usize, String> {
        self.store()?
            .count_plain_sensitive()
            .map_err(|e| e.to_string())
    }

    /// A shortcut the user left empty. Whether the others registered is told by a toast when
    /// the app starts; the Help window cannot ask the keyboard service again.
    fn shortcuts_unset(&self) -> Vec<HotkeyAction> {
        self.shortcuts_unset.clone()
    }

    fn shortcuts_failed(&self) -> Vec<HotkeyAction> {
        self.shortcuts_failed.clone()
    }

    fn shortcuts_total(&self) -> usize {
        HotkeyAction::CORE.len()
    }

    fn tray_present(&self) -> bool {
        self.tray_present
    }

    fn newest_crash(&self) -> Option<String> {
        crash::newest(&self.data_dir)
    }

    fn last_skipped_trigger(&self) -> Option<crate::controller::SkipReason> {
        self.skipped_trigger
    }
}

// ---- Where the checks run ----------------------------------------------------------------------

/// The slow half of a run of the checks: reads the disk and the database.
pub type CheckWork = Box<dyn FnOnce() -> Vec<Check> + Send>;
/// What to do with the findings, on the UI thread.
pub type CheckFinish = Box<dyn FnOnce(Vec<Check>)>;

/// Where the Help window's checks run.
pub trait CheckOffload {
    /// Runs `work`, then calls `finish` with its findings on the UI thread.
    fn run(&self, work: CheckWork, finish: CheckFinish);
}

thread_local! {
    static CHECK_OFFLOAD: RefCell<Rc<dyn CheckOffload>> = RefCell::new(Rc::new(CheckInline));
    static CHECK_WAITING: RefCell<std::collections::HashMap<u64, CheckFinish>> =
        RefCell::new(std::collections::HashMap::new());
    static CHECK_TICKET: Cell<u64> = const { Cell::new(0) };
}

/// Uses `offload` for the checks of the Help windows of this thread. The app calls this once with
/// [`CheckThreads`]; a test may hold the work to look at the "Checking..." state.
pub fn set_check_offload(offload: Rc<dyn CheckOffload>) {
    CHECK_OFFLOAD.with(|o| *o.borrow_mut() = offload);
}

/// Runs the checks on the calling thread, so they are done when `run` returns.
#[derive(Debug, Clone, Copy, Default)]
pub struct CheckInline;

impl CheckOffload for CheckInline {
    fn run(&self, work: CheckWork, finish: CheckFinish) {
        finish(work());
    }
}

/// Runs the checks on a worker thread and hands the findings to the Slint event loop, which calls
/// `finish`. Must be used from the UI thread.
#[derive(Debug, Clone, Copy, Default)]
pub struct CheckThreads;

impl CheckOffload for CheckThreads {
    fn run(&self, work: CheckWork, finish: CheckFinish) {
        let ticket = CHECK_TICKET.with(|t| {
            t.set(t.get() + 1);
            t.get()
        });
        CHECK_WAITING.with(|w| w.borrow_mut().insert(ticket, finish));
        let spawned = std::thread::Builder::new()
            .name("snipdeck-doctor".to_owned())
            .spawn(move || {
                // A panic in a check must not leave the window saying "Checking..." for ever.
                let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
                    .unwrap_or_default();
                // The event loop being gone means the app is closing.
                let _ = slint::invoke_from_event_loop(move || deliver_checks(ticket, found));
            });
        if spawned.is_err() {
            deliver_checks(ticket, Vec::new());
        }
    }
}

fn deliver_checks(ticket: u64, found: Vec<Check>) {
    if let Some(finish) = CHECK_WAITING.with(|w| w.borrow_mut().remove(&ticket)) {
        finish(found);
    }
}

// ---- Logic -------------------------------------------------------------------------------------

/// The name of a check in the language shown.
fn check_label(window: &ui::HelpWindow, check: &Check) -> String {
    let index = doctor::LABELS
        .iter()
        .position(|label| *label == check.label)
        .unwrap_or(0);
    ui::DoctorTexts::get(window)
        .invoke_label(i32::try_from(index).unwrap_or(0))
        .into()
}

/// What a check found, worded in the language shown.
fn check_detail(window: &ui::HelpWindow, check: &Check) -> String {
    let [a, b, c] = check
        .detail
        .args(|action| crate::settings_binding::action_text(window, action));
    ui::DoctorTexts::get(window)
        .invoke_detail(check.detail.code(), a.into(), b.into(), c.into())
        .into()
}

/// The setting switches the report lists: booleans and numbers only, never text the user typed.
pub(crate) fn report_flags(settings: &crate::settings::Settings) -> Vec<(String, String)> {
    let on = |b: bool| if b { "on" } else { "off" }.to_owned();
    vec![
        ("Start with Windows".into(), on(settings.autostart)),
        (
            "Keep running in the tray".into(),
            on(settings.close_to_tray),
        ),
        (
            "Explorer right-click menu".into(),
            on(settings.explorer_menu),
        ),
        ("Panel in the taskbar".into(), on(settings.panel_in_taskbar)),
        (
            "Hide the Panel on blur".into(),
            on(settings.panel_hide_on_blur),
        ),
        ("Panel width".into(), settings.panel_width.to_string()),
        ("Backups kept".into(), settings.backups_keep.to_string()),
        ("Days in the Trash".into(), settings.trash_days.to_string()),
        (
            "Programs that never get a paste".into(),
            settings.no_paste_apps.len().to_string(),
        ),
    ]
}

/// The date this build was made, when the build recorded it (`SNIPDECK_BUILD_DATE`).
fn build_date() -> &'static str {
    option_env!("SNIPDECK_BUILD_DATE").unwrap_or("")
}

// ---- The binding -------------------------------------------------------------------------------

struct HelpCore<C: Clipboard, K, T> {
    controller: Rc<RefCell<Controller<Store, C, K, T>>>,
    window: slint::Weak<ui::HelpWindow>,
    /// The data folder; `None` in the demo, which has nothing to check.
    data_dir: Option<PathBuf>,
    host: Rc<dyn HelpHost>,
    checks: RefCell<Vec<Check>>,
    /// A run of the checks is on its way; its findings replace `checks` when they arrive.
    checking: Cell<bool>,
    /// The backup the open "Rebuild" confirmation names: that one is restored, not whichever
    /// is newest by then.
    rebuild_target: RefCell<Option<PathBuf>>,
    /// The number of the latest run: findings of an older one are dropped.
    run_id: Cell<u64>,
    /// What the Shortcuts tab's search box holds.
    shortcut_query: RefCell<String>,
    /// The Shortcuts tab as last drawn, so a redraw that changes nothing leaves the list (and its
    /// scroll position) alone.
    shortcuts_shown: RefCell<Vec<shortcuts::Group>>,
    /// The titles of the Tips cards as last drawn: the cards are rebuilt only when the language
    /// changes them.
    tips_shown: RefCell<Vec<String>>,
    /// Redraws this window (registered with `binding::register_redraw`).
    redraw: Rc<dyn Fn()>,
}

impl<C, K, T> HelpCore<C, K, T>
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// Runs every check again, off the UI thread: the window says "Checking..." until the
    /// findings arrive. A run that is still out is superseded.
    fn run_checks(self: &Rc<Self>) {
        let run_id = self.run_id.get() + 1;
        self.run_id.set(run_id);
        let Some(dir) = self.data_dir.clone() else {
            self.checks.borrow_mut().clear();
            self.checking.set(false);
            return;
        };
        let (today, hotkeys, failed, tray, backup_dir, skipped) = {
            let controller = self.controller.borrow();
            let failed: Vec<HotkeyAction> = HotkeyAction::ALL
                .into_iter()
                .filter(|a| {
                    matches!(
                        controller.shortcut_state(*a),
                        ShortcutState::Taken(_) | ShortcutState::NotWorking(_)
                    )
                })
                .collect();
            (
                controller.today(),
                controller.settings().hotkeys.clone(),
                failed,
                controller.tray_icon_present(),
                controller.settings().backup_folder(&dir),
                controller.last_skipped_trigger(),
            )
        };
        self.checks.borrow_mut().clear();
        self.checking.set(true);
        let weak = Rc::downgrade(self);
        let offload = CHECK_OFFLOAD.with(|o| Rc::clone(&o.borrow()));
        offload.run(
            Box::new(move || {
                doctor::run(&WorkerDoctor::new(
                    dir, backup_dir, today, &hotkeys, failed, tray, skipped,
                ))
            }),
            Box::new(move |found| {
                if let Some(core) = weak.upgrade()
                    && core.run_id.get() == run_id
                {
                    *core.checks.borrow_mut() = found;
                    core.checking.set(false);
                    redraw_all();
                }
            }),
        );
    }

    /// Draws the Shortcuts tab: the groups of lines that answer the search box, the four global
    /// hotkeys as the settings have them.
    fn sync_shortcuts(
        &self,
        window: &ui::HelpWindow,
        hotkeys: &Hotkeys,
        states: &[(HotkeyAction, ShortcutState)],
    ) {
        let groups = shortcut_groups(window, hotkeys, states, &self.shortcut_query.borrow());
        if *self.shortcuts_shown.borrow() == groups {
            return;
        }
        window.set_shortcut_groups(model(groups.iter().map(|g| ui_group(window, g))));
        *self.shortcuts_shown.borrow_mut() = groups;
    }

    /// Draws the Tips tab: one card per [`tips::TIPS`] entry, with the words of the language
    /// selected for the UI now.
    fn sync_tips(&self, window: &ui::HelpWindow, paste_next: &str) {
        let words = ui::TipTexts::get(window);
        let (titles, firsts, seconds) = (
            words.get_titles(),
            words.get_first_lines(),
            words.get_second_lines(),
        );
        let chord = paste_next.trim();
        // The paste stack card names the chord, so a changed chord is a changed card.
        let shown: Vec<String> = titles
            .iter()
            .map(|t| t.to_string())
            .chain([chord.to_owned()])
            .collect();
        if *self.tips_shown.borrow() == shown {
            return;
        }
        let cards = (0..tips::TIPS.len()).map(|i| ui::TipCard {
            title: titles.row_data(i).unwrap_or_default(),
            first_line: if i == tips::PASTE_STACK {
                words.invoke_paste_stack_steps(chord.into())
            } else {
                firsts.row_data(i).unwrap_or_default()
            },
            second_line: seconds.row_data(i).unwrap_or_default(),
            // The paste stack card shows the Paste next picture.
            art: i32::try_from(if i == tips::PASTE_STACK { 3 } else { i }).unwrap_or_default(),
        });
        window.set_tips(model(cards));
        *self.tips_shown.borrow_mut() = shown;
    }

    /// "Try it" of card `index`: runs the card's command like the palette does.
    fn try_tip(&self, index: i32) {
        let tip = usize::try_from(index)
            .ok()
            .and_then(|i| tips::TIPS.get(i).copied());
        if let Some(tip) = tip {
            self.controller.borrow_mut().try_tip(tip);
            redraw_all();
        }
    }

    fn sync(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if !window.window().is_visible() {
            return;
        }
        let (look, accent, toast, paste_next): (_, _, Option<ToastView>, String) = {
            let controller = self.controller.borrow();
            window.set_archive_busy(controller.archive_busy());
            window.set_archive_busy_op(controller.archive_busy_op());
            let states = shortcut_states(&controller);
            self.sync_shortcuts(&window, &controller.settings().hotkeys, &states);
            (
                controller.settings_look(),
                controller.accent(),
                controller.settings_toast(),
                controller.settings().hotkeys.paste_next.clone(),
            )
        };
        self.sync_tips(&window, &paste_next);
        window.set_dark(look.dark);
        set_look(
            &window,
            look.high_contrast.as_ref(),
            accent.as_ref(),
            look.reduce_motion,
        );
        window.set_has_data_folder(self.data_dir.is_some());
        window.set_version(env!("CARGO_PKG_VERSION").into());
        window.set_build_date(build_date().into());
        window.set_source_url(REPO_URL.into());
        {
            let checks = self.checks.borrow();
            window.set_problems(
                i32::try_from(checks.iter().filter(|c| c.status != Status::Ok).count())
                    .unwrap_or(i32::MAX),
            );
            window.set_checking(self.checking.get());
            let rows: Vec<ui::HelpCheck> = checks
                .iter()
                .map(|c| ui::HelpCheck {
                    label: check_label(&window, c).into(),
                    detail: check_detail(&window, c).into(),
                    status: match c.status {
                        Status::Ok => 0,
                        Status::Warn => 1,
                        Status::Fail => 2,
                    },
                    fix: c.fix.map_or(0, Fix::code),
                })
                .collect();
            // A new model rebuilds the rows and drops the keyboard focus on a Fix button: it is
            // replaced only when a row differs.
            let shown = window.get_checks();
            let same = shown.row_count() == rows.len()
                && rows
                    .iter()
                    .enumerate()
                    .all(|(i, row)| shown.row_data(i).as_ref() == Some(row));
            if !same {
                window.set_checks(model(rows.into_iter()));
            }
        }
        if let Some(toast) = &toast {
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
            window.set_toast_undo_label(wording::toast_button_text(&window, toast).into());
            window.set_toast_text(wording::toast_text(&window, &toast.message).into());
            if self.controller.borrow_mut().claim_toast_timer(
                toast.seq,
                wording::toast_text(&window, &toast.message).chars().count(),
            ) {
                arm_toast(
                    Rc::downgrade(&self.controller),
                    toast.seq,
                    crate::controller::TOAST_ENTER,
                );
            }
        } else {
            window.set_toast_text(SharedString::new());
            window.set_toast_undo_label(SharedString::new());
            window.set_toast_phase(ui::ToastPhase::Exit);
        }
    }

    fn toast_undo(&self) {
        self.controller.borrow_mut().toast_action();
        redraw_all();
    }

    fn toast_hover(&self, on: bool) {
        self.controller.borrow_mut().toast_hover(on);
    }

    fn danger_toast(&self, message: ToastMessage) {
        self.controller
            .borrow_mut()
            .show_toast(crate::toast::Toast {
                kind: ToastKind::Danger,
                message,
            });
        redraw_all();
    }

    fn opened(&self, result: Result<(), String>, what: &str) {
        if let Err(error) = result {
            crate::trace!("help: cannot open {what}: {error}");
            self.danger_toast(ToastMessage::FolderNotOpened);
        }
    }

    fn open_folder(&self, folder: &Path) {
        self.opened(self.host.open_folder(folder), "a folder");
    }

    fn open_logs_folder(&self) {
        let Some(dir) = &self.data_dir else {
            return;
        };
        let logs = crash::logs_dir(dir);
        let _ = fs::create_dir_all(&logs);
        self.open_folder(&logs);
    }

    fn fix(self: &Rc<Self>, code: i32) {
        match Fix::from_code(code) {
            Some(Fix::BackUpNow) => {
                if let Some(dir) = self.data_dir.clone() {
                    let begun = self.controller.borrow_mut().begin_backup_now(&dir);
                    let this = Rc::clone(self);
                    spawn_archive(&self.controller, begun, move |_| {
                        this.run_checks();
                        redraw_all();
                    });
                }
            }
            Some(Fix::OpenSettings) => crate::settings_binding::request_open(),
            Some(Fix::OpenLogsFolder) => self.open_logs_folder(),
            Some(Fix::OpenDataFolder) => {
                if let Some(dir) = self.data_dir.clone() {
                    self.open_folder(&dir);
                }
            }
            Some(Fix::RebuildFromBackup) => self.ask_rebuild(),
            None => {}
        }
        redraw_all();
    }

    /// Opens the rebuild confirmation, naming the newest backup (date, items, boards).
    fn ask_rebuild(self: &Rc<Self>) {
        let (Some(dir), Some(_)) = (self.data_dir.clone(), self.window.upgrade()) else {
            return;
        };
        let id = self.controller.borrow().library_id();
        let folder = self.controller.borrow().settings().backup_folder(&dir);
        let newest = Some(folder)
            .and_then(|f| backup::newest_readable_or_other(&f, id.as_deref()))
            .map(|(file, _)| file);
        let Some(file) = newest else {
            self.danger_toast(ToastMessage::RestoreFailed(crate::failure::Cause::Other));
            return;
        };
        let begun = self
            .controller
            .borrow_mut()
            .begin_restore_preview(&file.path);
        let this = Rc::clone(self);
        spawn_archive(&self.controller, begun, move |end| {
            let ArchiveEnd::ImportPreview(outcome) = end else {
                return;
            };
            let (Ok(preview), Some(window)) = (outcome, this.window.upgrade()) else {
                this.danger_toast(ToastMessage::RestoreFailed(crate::failure::Cause::Other));
                return;
            };
            // The rebuild restores exactly the backup this confirmation names.
            window.set_rebuild_foreign(file.is_foreign_to(id.as_deref()));
            *this.rebuild_target.borrow_mut() = Some(file.path);
            window.set_rebuild_date(file.date.to_string().into());
            window.set_rebuild_items(i32::try_from(preview.items).unwrap_or(i32::MAX));
            window.set_rebuild_boards(i32::try_from(preview.boards).unwrap_or(i32::MAX));
            window.set_rebuild_open(true);
        });
    }

    fn rebuild(self: &Rc<Self>) {
        if let Some(window) = self.window.upgrade() {
            window.set_rebuild_open(false);
        }
        let Some(dir) = self.data_dir.clone() else {
            return;
        };
        // The backup the confirmation named; if it is gone by now, say so.
        let Some(file) = self
            .rebuild_target
            .borrow_mut()
            .take()
            .filter(|path| path.is_file())
        else {
            self.danger_toast(ToastMessage::RestoreFailed(crate::failure::Cause::Other));
            return;
        };
        let begun = self
            .controller
            .borrow_mut()
            .begin_rebuild_from_backup(&dir, &file);
        redraw_all();
        let this = Rc::clone(self);
        spawn_archive(&self.controller, begun, move |_| {
            this.run_checks();
            redraw_all();
        });
    }

    fn copy_report(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let info = {
            let controller = self.controller.borrow();
            ReportInfo {
                version: env!("CARGO_PKG_VERSION").to_owned(),
                os: self.host.os_summary(),
                dpi: format!("{:.0}%", window.window().scale_factor() * 100.0),
                elevated: crate::platform::is_elevated(),
                flags: report_flags(controller.settings()),
                data_dir: self
                    .data_dir
                    .as_deref()
                    .map(|d| d.display().to_string())
                    .unwrap_or_default(),
                home_dir: crate::paths::home_dir()
                    .map(|h| h.display().to_string())
                    .unwrap_or_default(),
                log_tail: self
                    .data_dir
                    .as_deref()
                    .map_or_else(Vec::new, |d| crate::log::tail(d, crate::log::REPORT_LINES)),
            }
        };
        let text = doctor::report(&info, &self.checks.borrow());
        self.controller.borrow_mut().copy_text(&text);
        redraw_all();
    }

    fn open_url(&self, url: &str) {
        if let Err(error) = self.host.open_url(url) {
            crate::trace!("help: cannot open a link: {error}");
            self.danger_toast(ToastMessage::LinkNotOpened);
        }
    }
}

/// A bound Help window. Dropping it does not unbind the window.
pub struct HelpBinding<C: Clipboard, K, T> {
    core: Rc<HelpCore<C, K, T>>,
}

impl<C: Clipboard, K, T> std::fmt::Debug for HelpBinding<C, K, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HelpBinding").finish_non_exhaustive()
    }
}

impl<C, K, T> HelpBinding<C, K, T>
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// Binds `window`: the checks, the tools and the links. `data_dir` of `None` (the demo)
    /// switches the checks and the folder buttons off.
    pub fn new(
        controller: &Rc<RefCell<Controller<Store, C, K, T>>>,
        window: &ui::HelpWindow,
        data_dir: Option<PathBuf>,
        host: Rc<dyn HelpHost>,
    ) -> Self {
        let core = Rc::new_cyclic(|weak: &Weak<HelpCore<C, K, T>>| {
            let weak = weak.clone();
            HelpCore {
                controller: Rc::clone(controller),
                window: window.as_weak(),
                data_dir,
                host,
                checks: RefCell::new(Vec::new()),
                checking: Cell::new(false),
                rebuild_target: RefCell::new(None),
                run_id: Cell::new(0),
                shortcut_query: RefCell::default(),
                shortcuts_shown: RefCell::default(),
                tips_shown: RefCell::default(),
                redraw: Rc::new(move || {
                    if let Some(core) = weak.upgrade() {
                        core.sync();
                    }
                }),
            }
        });
        register_redraw(&core.redraw);

        macro_rules! wire {
            ($on:ident, |$core:ident $(, $arg:ident)*| $body:expr) => {{
                let $core = Rc::clone(&core);
                window.$on(move |$($arg),*| {
                    crate::trace!("callback help {}", stringify!($on));
                    $body;
                });
            }};
        }
        wire!(on_toast_dismissed, |core| {
            core.controller.borrow_mut().toast_dismiss();
            redraw_all();
        });
        wire!(on_toast_undo, |core| core.toast_undo());
        wire!(on_toast_hover_changed, |core, on| core.toast_hover(on));
        wire!(on_check_again_requested, |core| {
            core.run_checks();
            redraw_all();
        });
        wire!(on_fix_requested, |core, fix| core.fix(fix));
        {
            let weak = Rc::downgrade(&core);
            window.on_shortcut_query_changed(move |query| {
                if let Some(core) = weak.upgrade() {
                    query
                        .as_str()
                        .clone_into(&mut core.shortcut_query.borrow_mut());
                    core.sync();
                }
            });
        }
        wire!(on_try_tip_requested, |core, index| core.try_tip(index));
        wire!(on_rebuild_confirmed, |core| core.rebuild());
        wire!(on_rebuild_dismissed, |core| {
            if let Some(window) = core.window.upgrade() {
                window.set_rebuild_open(false);
            }
        });
        wire!(on_open_data_folder_requested, |core| {
            if let Some(dir) = core.data_dir.clone() {
                core.open_folder(&dir);
            }
        });
        wire!(on_open_logs_folder_requested, |core| core
            .open_logs_folder());
        wire!(on_copy_report_requested, |core| core.copy_report());
        wire!(on_guide_requested, |core| core.open_url(GUIDE_URL));
        wire!(on_tour_requested, |_core| {
            crate::onboarding_binding::request_open();
        });
        wire!(on_support_requested, |core| core.open_url(SUPPORT_URL));
        wire!(on_source_requested, |core| core.open_url(REPO_URL));
        wire!(on_releases_requested, |core| core.open_url(updates_url()));
        wire!(on_notices_requested, |core| {
            let opened = core
                .host
                .write_notices()
                .and_then(|file| core.host.open_file(&file));
            core.opened(opened, "the notices");
        });
        {
            let weak = window.as_weak();
            window.on_close_requested(move || {
                if let Some(window) = weak.upgrade() {
                    crate::closed_window::hide(&window);
                }
            });
        }
        {
            // The title bar's X (and Alt+F4) goes the same way, so the window is let go of (M16).
            let weak = window.as_weak();
            window.window().on_close_requested(move || {
                if let Some(window) = weak.upgrade() {
                    crate::closed_window::hide(&window);
                }
                slint::CloseRequestResponse::KeepWindowShown
            });
        }
        Self { core }
    }

    /// Runs the checks again and draws the window.
    pub fn refresh(&self) {
        self.core.run_checks();
        self.core.sync();
    }
}

// ---- The Shortcuts tab ---------------------------------------------------------------------------

/// The shortcuts list for `query` with the words of the language selected for the UI now.
#[must_use]
pub fn shortcut_groups<C>(
    window: &C,
    hotkeys: &Hotkeys,
    states: &[(HotkeyAction, ShortcutState)],
    query: &str,
) -> Vec<shortcuts::Group>
where
    for<'a> ui::ShortcutTexts<'a>: Global<'a, C>,
    for<'a> ui::NameTexts<'a>: Global<'a, C>,
{
    let titles: Vec<String> = ui::ShortcutTexts::get(window)
        .get_titles()
        .iter()
        .map(|t| t.to_string())
        .collect();
    shortcuts::groups(
        &titles,
        &crate::wording::key_words(window),
        hotkeys,
        states,
        query,
    )
}

/// One group as the window draws it: the scope's name, and the note under the global hotkeys.
pub(crate) fn ui_group<C>(window: &C, group: &shortcuts::Group) -> ui::ShortcutGroup
where
    for<'a> ui::ShortcutTexts<'a>: Global<'a, C>,
{
    let words = ui::ShortcutTexts::get(window);
    let title = Scope::ALL
        .iter()
        .position(|s| *s == group.scope)
        .and_then(|i| words.get_scopes().row_data(i))
        .unwrap_or_default();
    ui::ShortcutGroup {
        title,
        note: match group.scope {
            Scope::Anywhere => words.get_global_note(),
            Scope::Main | Scope::Panel => words.get_history_note(),
            _ => SharedString::new(),
        },
        lines: model(group.lines.iter().map(|line| ui::ShortcutLineData {
            title: line.title.as_str().into(),
            keys: model(line.keys.iter().map(|k| k.as_str().into())),
            spoken: line.spoken.as_str().into(),
            plain: line.plain,
            state: line.state,
        })),
    }
}

/// The live state of each global hotkey: set, not set, taken or not working.
pub(crate) fn shortcut_states<S, C, K, T>(
    controller: &Controller<S, C, K, T>,
) -> Vec<(HotkeyAction, ShortcutState)>
where
    S: crate::controller::Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    HotkeyAction::ALL
        .into_iter()
        .map(|action| (action, controller.shortcut_state(action)))
        .collect()
}

/// What the Panel's quick sheet lists: the global shortcuts and the Panel's own keys, with the
/// chords the settings hold now (the Help window lists every scope).
pub(crate) fn panel_sheet_groups<W, S, C, K, T>(
    window: &W,
    controller: &Controller<S, C, K, T>,
) -> Vec<shortcuts::Group>
where
    S: crate::controller::Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
    for<'a> ui::ShortcutTexts<'a>: Global<'a, W>,
    for<'a> ui::NameTexts<'a>: Global<'a, W>,
{
    let states = shortcut_states(controller);
    shortcut_groups(window, &controller.settings().hotkeys, &states, "")
        .into_iter()
        .filter(|g| matches!(g.scope, Scope::Anywhere | Scope::Panel))
        .collect()
}

/// The tab of the Help window that shows `topic`: 0 Troubleshoot, 1 About, 2 Shortcuts, 3 Tips.
#[must_use]
pub const fn tab_of(topic: HelpTopic) -> i32 {
    match topic {
        HelpTopic::About => 1,
        HelpTopic::Shortcuts => 2,
        HelpTopic::Tips => 3,
        HelpTopic::Troubleshoot | HelpTopic::Guide => 0,
    }
}

// ---- Opening the window on demand --------------------------------------------------------------

/// Creates the Help window the first time it is asked for, binds it, and shows and raises it
/// every time (one window: asking again raises it). Not generic: the host keeps one of these.
pub struct HelpUi {
    open: Box<dyn Fn(HelpTopic) -> Result<(), slint::PlatformError>>,
    window: Box<dyn Fn() -> Option<ui::HelpWindow>>,
}

impl std::fmt::Debug for HelpUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HelpUi").finish_non_exhaustive()
    }
}

impl HelpUi {
    /// A Help window for `controller`, not created yet. `data_dir` is the library's folder
    /// (`None` in the demo) and `host` does what the window asks of the machine.
    pub fn new<C, K, T>(
        controller: &Rc<RefCell<Controller<Store, C, K, T>>>,
        data_dir: Option<PathBuf>,
        host: Rc<dyn HelpHost>,
    ) -> Self
    where
        C: Clipboard + ClipboardText + 'static,
        K: Keyboard + 'static,
        T: Timing + 'static,
    {
        type Slot<C, K, T> = Rc<RefCell<Option<(ui::HelpWindow, HelpBinding<C, K, T>)>>>;
        let slot: Slot<C, K, T> = Rc::default();
        let open = {
            let controller = Rc::clone(controller);
            let slot_handle = Rc::clone(&slot);
            let slot = Rc::clone(&slot);
            move |topic: HelpTopic| -> Result<(), slint::PlatformError> {
                if topic == HelpTopic::Guide {
                    // The guide is a page in the browser: a browser that will not start says so,
                    // as it does from inside the window.
                    if let Err(error) = host.open_url(GUIDE_URL) {
                        crate::trace!("help: cannot open the user guide: {error}");
                        controller.borrow_mut().show_toast(crate::toast::Toast {
                            kind: ToastKind::Danger,
                            message: ToastMessage::LinkNotOpened,
                        });
                        redraw_all();
                    }
                    return Ok(());
                }
                let mut slot = slot.borrow_mut();
                if slot.is_none() {
                    let window = create_window(ui::HelpWindow::new)?;
                    crate::native_window::size_before_show(
                        window.window(),
                        (window.get_wanted_width(), window.get_wanted_height()),
                    );
                    let binding =
                        HelpBinding::new(&controller, &window, data_dir.clone(), Rc::clone(&host));
                    let weak = window.as_weak();
                    crate::ownership::register_closer(crate::ownership::Win::Help, move || {
                        if let Some(w) = weak.upgrade() {
                            crate::closed_window::hide(&w);
                        }
                    });
                    // A hidden window keeps its accessibility tree (M16): a closed Help window
                    // is let go of, and the next open makes it again.
                    crate::closed_window::release_on_hide(&window, Rc::downgrade(&slot_handle));
                    *slot = Some((window, binding));
                }
                let Some((window, binding)) = slot.as_ref() else {
                    return Ok(());
                };
                window.set_tab(tab_of(topic));
                // A confirmation left open when the window was closed is not still there.
                window.set_rebuild_open(false);
                crate::native_window::place_over_owner(window.window());
                window.show()?;
                crate::ownership::opened(crate::ownership::Win::Help);
                fit_when_settled(window);
                // The checks are fresh every time the window comes up.
                binding.refresh();
                crate::native_window::activate_regular(window);
                Ok(())
            }
        };
        let window = move || {
            slot.borrow()
                .as_ref()
                .map(|(window, _)| window.clone_strong())
        };
        Self {
            open: Box::new(open),
            window: Box::new(window),
        }
    }

    /// Shows the page of `topic`: the Help window on Troubleshoot or About (created if this is
    /// the first time, raised if it is open), or the user guide in the browser.
    ///
    /// # Errors
    ///
    /// The windowing system failed to create or show the window.
    pub fn open(&self, topic: HelpTopic) -> Result<(), slint::PlatformError> {
        (self.open)(topic)
    }

    /// The window, while it is made (from an open until it is closed).
    #[must_use]
    pub fn window(&self) -> Option<ui::HelpWindow> {
        (self.window)()
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    #[test]
    fn the_links_point_at_the_repository() {
        assert!(RELEASES_URL.starts_with(REPO_URL));
        assert!(GUIDE_URL.starts_with(REPO_URL));
        // The guide is a file, so the link is a blob path with the extension: a tree path or a
        // bare name is the GitHub 404 the owner saw (O29).
        assert!(GUIDE_URL.ends_with("/blob/main/docs/user-guide.md"));
    }

    #[test]
    fn the_report_flags_are_switches_and_numbers_never_typed_text() {
        let settings = crate::settings::Settings {
            no_paste_apps: vec!["keepass.exe".into()],
            language: "de".into(),
            ..crate::settings::Settings::default()
        };
        let flags = report_flags(&settings);
        let text = flags.iter().fold(String::new(), |mut s, (n, v)| {
            let _ = write!(s, "{n}={v};");
            s
        });
        assert!(!text.contains("keepass"));
        assert!(!text.contains("de;"));
        assert!(flags.contains(&("Programs that never get a paste".to_owned(), "1".to_owned())));
    }
}
