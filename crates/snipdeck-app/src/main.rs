//! The Snipdeck app: parses the command line, opens the library, connects to the platform,
//! shows the Panel and runs the event loop. All behaviour lives in the library crate; this file
//! only starts things in order.
//!
//! Windows is the product. Off Windows the same binary runs on the platform fakes, which is how
//! `cargo run -p snipdeck-app -- --demo` shows the Panel on a development machine.

// unverified on Windows (Fable v1 sweep A1, PLATFORM-35): the exe is a GUI-subsystem program in
// every profile, so the dev build the owner tests behaves like the release (no console window
// at start-up or autostart, and closing none kills the app). The `console` cargo feature builds
// a console-subsystem exe for debugging: `cargo run -p snipdeck-app --features console`.
#![cfg_attr(all(windows, not(feature = "console")), windows_subsystem = "windows")]
#![forbid(unsafe_code)]
#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "this is the command-line entry point: usage and start-up failures go to the terminal"
)]

use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    process::ExitCode,
    rc::Rc,
    sync::Arc,
};

use slint::{
    ComponentHandle,
    winit_030::{WinitWindowAccessor, winit},
};
use snipdeck_app::session_end::JobResult;
use snipdeck_app::{
    archive_job,
    binding::Binding,
    cli::{self, Args},
    controller::{Controller, Effect},
    crash, demo,
    drafts::Drafts,
    fill_binding::FillUi,
    headless,
    held::UntilBound,
    hello_job,
    help_binding::{HelpUi, SystemHelpHost},
    host, key_provider,
    main_binding::{self, MainUi},
    maintenance::{self, Maintenance},
    master_job,
    onboarding_binding::OnboardingUi,
    picker_binding::{AnchorMemory, PickerUi},
    platform::{self, Callbacks, Host, Instance, Start},
    screenshot,
    settings::{Settings, Theme},
    settings_binding::{self, PanelTaskbar, SettingsUi, SystemHost},
    settings_store::{FileSink, SettingsSaver, ThemePinned},
    toast::Toast,
    toast_binding::ToastUi,
    unlock_binding::UnlockUi,
    window_kind,
};
use snipdeck_core::Timestamp;
use snipdeck_platform::handover::{Request, UrlAction};
use snipdeck_platform::tray::TrayEvent;
use snipdeck_store::Store;
use snipdeck_ui::PanelWindow;

/// What retrying failed global hotkeys needs (PLATFORM-3, -4). Held on the UI thread.
struct HotkeyRetry {
    backend: Rc<RefCell<Box<dyn host::HotkeyBackend>>>,
    chords_now: Rc<dyn Fn() -> snipdeck_app::settings::Hotkeys>,
    /// The hotkeys that failed and have not yet registered.
    /// The failed ones as the controller has them now, whoever registered last (start-up, Settings, the tour).
    problems_now: Box<dyn Fn() -> Vec<host::HotkeyProblem>>,
    gate: host::RetryGate,
    started: std::time::Instant,
}

/// How often failed hotkeys are tried again when nothing else prompts it.
const HOTKEY_RETRY_EVERY: std::time::Duration = std::time::Duration::from_mins(1);

thread_local! {
    /// The failed hotkeys and what retries them.
    static HOTKEY_RETRY: RefCell<Option<HotkeyRetry>> = const { RefCell::new(None) };
    /// The binding, for events that arrive from other threads and are handed to this one, and
    /// those that reached it before the binding existed (see [`when_bound`]).
    static BINDING: UntilBound<Binding> = const { UntilBound::new() };
    /// Requests handed over before the binding existed.
    static EARLY: RefCell<Vec<EarlyRequest>> = const { RefCell::new(Vec::new()) };
    /// Saves everything that waits for a quiet moment (see [`flush_now`]).
    static FLUSH: RefCell<Option<Box<dyn Fn() -> JobResult>>> = const { RefCell::new(None) };
}

/// Applies the newest "Pause history" state to the tray; if the tray is borrowed right now, tries
/// again on the next turn of the event loop (the state read then is the newest one).
fn apply_tray_history(tray: &TrayCell, latest: &Rc<Cell<(bool, bool)>>) {
    if let Ok(mut guard) = tray.try_borrow_mut() {
        if let Some(tray) = guard.as_mut()
            && let Err(e) = tray.set_history(latest.get().0, latest.get().1)
        {
            snipdeck_app::warn!("cannot update the tray's history entry: {e}");
        }
    } else {
        let (tray, latest) = (Rc::clone(tray), Rc::clone(latest));
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            apply_tray_history(&tray, &latest);
        });
    }
}

/// Applies the newest "Lock now" availability to the tray, like [`apply_tray_history`].
fn apply_tray_lock(tray: &TrayCell, latest: &Rc<Cell<bool>>) {
    if let Ok(mut guard) = tray.try_borrow_mut() {
        if let Some(tray) = guard.as_mut()
            && let Err(e) = tray.set_lock_available(latest.get())
        {
            snipdeck_app::warn!("cannot update the tray's lock entry: {e}");
        }
    } else {
        let (tray, latest) = (Rc::clone(tray), Rc::clone(latest));
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            apply_tray_lock(&tray, &latest);
        });
    }
}

/// Gives the tray its menu words and hover text, like [`apply_tray_history`].
fn apply_tray_words(tray: &TrayCell, latest: &Rc<(snipdeck_platform::tray::TrayLabels, String)>) {
    if let Ok(mut guard) = tray.try_borrow_mut() {
        if let Some(tray) = guard.as_mut()
            && let Err(e) = tray
                .set_labels(latest.0.clone())
                .and_then(|()| tray.set_tooltip(&latest.1))
        {
            snipdeck_app::warn!("cannot update the tray's shortcuts: {e}");
        }
    } else {
        let (tray, latest) = (Rc::clone(tray), Rc::clone(latest));
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            apply_tray_words(&tray, &latest);
        });
    }
}

/// The tray the host shares (none off Windows or when it failed to start).
type TrayCell = Rc<RefCell<Option<Box<dyn snipdeck_platform::tray::Tray>>>>;

fn main() -> ExitCode {
    // Before anything can load a library: only the app folder and System32 are searched.
    platform::harden_dll_search();
    // First, so that a panic anywhere after this leaves a report (the data folder is told to the
    // hook once it is known).
    crash::install(Timestamp::now);
    // The operating system's own crashes (an access violation) do not pass the panic hook.
    #[cfg(windows)]
    snipdeck_platform::windows::exception::install(env!("CARGO_PKG_VERSION"), crash::anchor());
    // A25: the log's clock starts here, so `first show` below is the milliseconds from main.
    snipdeck_app::trace!("main start");
    // A release build on Windows has no console of its own: borrow the parent's for the usage
    // and `--check-db` / `--troubleshoot` output.
    platform::attach_parent_console();
    let args = match cli::parse(std::env::args_os().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("snipdeck: {e}\n\n{}", cli::USAGE);
            // The installed build has no console: a shortcut with a typo would start nothing
            // and say nothing.
            report_startup_failure(&format!("{e}\n\n{}", cli::USAGE));
            return ExitCode::from(2);
        }
    };
    if args.version {
        println!("snipdeck {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.help {
        println!("{}", cli::USAGE);
        return ExitCode::SUCCESS;
    }
    if args.quit {
        // Nothing else first: no library, data folder, log or window, and no mutex. The instance
        // is found by the same id a launch makes (same user, same data folder).
        if let Some(id) = data_folder(&args)
            .ok()
            .and_then(|folder| platform::instance_id(&folder).ok())
        {
            platform::ask_to_quit(&id);
        }
        return ExitCode::SUCCESS;
    }
    // Windows says once how a packaged build was started; ask before anything else could.
    let by_startup_task = platform::launched_by_startup_task();
    if args.check_db || args.troubleshoot || args.backup.is_some() {
        return headless(&args);
    }
    snipdeck_app::trace!(
        "start: snipdeck-app {} demo={} hidden={} dark={}",
        env!("CARGO_PKG_VERSION"),
        args.demo,
        args.hidden,
        args.dark
    );
    let outcome = match &args.screenshot {
        Some(path) => take_screenshot(path, args.dark),
        None => run(&args, by_startup_task),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("snipdeck: {e}");
            // The release Windows build has no console: say it in a message box, or the app
            // would start and vanish. (A screenshot run is a developer's command line.)
            if args.screenshot.is_none()
                && !FAILURE_SHOWN.load(std::sync::atomic::Ordering::Relaxed)
            {
                report_startup_failure(&e);
            }
            ExitCode::FAILURE
        }
    }
}

/// The start-up failure window already told the user why the app is not starting (a library
/// that cannot be opened), so the message box must not say it again.
static FAILURE_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tells the user, in a native message box and in their language, why the app could not start.
fn report_startup_failure(details: &str) {
    // The settings did not load, so the language is the system's: the window picks it.
    // The text lives in the UI crate's catalogs; a window is the way to reach them. Without a
    // backend (the failure was in choosing one) there is no window and the reason stands alone.
    let text = match PanelWindow::new() {
        Ok(window) => snipdeck_app::wording::startup_failure_text(&window, details),
        Err(_) => details.to_owned(),
    };
    platform::show_startup_failure("Snipdeck", &text);
}

/// `--check-db` and `--troubleshoot`: print and exit, without starting the app.
fn headless(args: &Args) -> ExitCode {
    let Some(folder) = headless::folder_or_default(args.data_dir.as_ref()) else {
        eprintln!("snipdeck: cannot find a data folder; pass --data-dir <folder>");
        return ExitCode::from(2);
    };
    let mut worst = 0;
    if args.check_db {
        let out = headless::check_db(&folder);
        println!("{}", out.text);
        worst = worst.max(out.code);
    }
    if args.troubleshoot {
        let today = Timestamp::now()
            .to_zoned(jiff::tz::TimeZone::system())
            .date();
        let out = headless::troubleshoot(
            &folder,
            snipdeck_app::paths::home_dir().as_deref(),
            today,
            std::env::consts::OS,
        );
        println!("{}", out.text);
        worst = worst.max(out.code);
    }
    if let Some(dest) = &args.backup {
        let out = headless::backup_to(&folder, Timestamp::now(), dest);
        println!("{}", out.text);
        worst = worst.max(out.code);
    }
    ExitCode::from(worst)
}

fn take_screenshot(path: &std::path::Path, dark: bool) -> Result<(), String> {
    let frame = screenshot::render_demo(dark)?;
    screenshot::write_png(path, &frame)?;
    println!("wrote {}", path.display());
    Ok(())
}

#[allow(
    clippy::too_many_lines,
    reason = "start-up is one ordered sequence: each step needs the one before"
)]
fn run(args: &Args, by_startup_task: bool) -> Result<(), String> {
    // Events from service threads become calls on this thread, through the binding.
    let look = platform::system_look();
    let callbacks = Callbacks {
        // Panel presses are counted on the way: a run that queues while the UI thread is busy
        // (the chord spammed) arrives as one delivery and is settled at once.
        on_hotkey: Box::new({
            let panel = std::sync::Arc::new(snipdeck_app::presses::PressQueue::default());
            move |action| {
                if action != snipdeck_app::settings::HotkeyAction::TogglePanel {
                    on_ui_thread(move |b| b.hotkey(action));
                } else if panel.push() {
                    // Taken first thing on the UI thread, whatever happens next: a count left
                    // standing would stop every later press from posting.
                    let queued = std::sync::Arc::clone(&panel);
                    let posted = slint::invoke_from_event_loop(move || {
                        let presses = queued.take();
                        with_binding(|b| b.hotkey_presses(action, presses));
                    });
                    if posted.is_err() {
                        panel.take();
                        snipdeck_app::trace!("hotkey for the UI thread dropped");
                    }
                }
            }
        }),
        // A later launch's request: acted on here, then acknowledged (the launch waits for that).
        on_request: Box::new(|request, ack| {
            if slint::invoke_from_event_loop(move || deliver_request(request, ack)).is_err() {
                snipdeck_app::trace!("request for the UI thread dropped");
            }
        }),
        // The same path as the tray's Quit, so pending saves flush after the event loop ends.
        on_quit: Box::new(quit_from_outside),
        on_target_changed: Box::new(|| with_binding(Binding::target_changed)),
        // The user went to another app: a list still open over a window of ours closes (one
        // that never had the keyboard has no focus to lose, so nothing else tells it).
        on_foreign_foreground: Box::new(snipdeck_app::dropdown_window::dismiss_all_soon),
        on_tray: Box::new(|event| {
            if event == TrayEvent::SessionEnding {
                // Windows ends the session: save on the UI thread now, and return only when that
                // is done (or the limit passes), because the process ends right after.
                flush_for_session_end();
            } else if event == TrayEvent::Quit {
                quit_from_outside();
            } else {
                on_ui_thread(move |b| b.tray(event));
            }
        }),
        on_clipboard_change: Box::new(|change| on_ui_thread(move |b| b.clipboard_changed(change))),
        on_typed: Box::new(|typed| on_ui_thread(move |b| b.typed_trigger(typed))),
        on_session_lock: Box::new(|| on_ui_thread(Binding::session_locked)),
        // A wake, unlock or remote connect: failed hotkeys are tried again at once (PLATFORM-4),
        // and the typing hook, which Windows may have dropped, is put back.
        on_session_resume: Box::new(|| {
            on_ui_thread(|b| {
                retry_hotkeys(true);
                b.session_resumed();
            });
        }),
        on_look_changed: {
            let look = Arc::clone(&look);
            // Read on the UI thread: the value is fresher than the one the watcher saw.
            Box::new(move || {
                let look = Arc::clone(&look);
                on_ui_thread(move |b| {
                    // Windows' text size may have changed with it; the redraw this starts
                    // lays every window out with the new one.
                    snipdeck_app::text_scale::set_system(look.text_scale());
                    b.system_look(look.read());
                });
            })
        },
    };
    // Before any service thread starts: an early event handed to the UI thread needs a backend
    // (without one `invoke_from_event_loop` fails and the event, e.g. a second launch's show
    // request, would be lost).
    select_backend()?;
    snipdeck_ui::fonts::register_styles_fallback();
    // `SNIPDECK_DIAG=render`: the paint hooks go on this (the UI) thread before any window.
    snipdeck_app::diag::start();
    let instance_id = if args.demo {
        None
    } else {
        Some(platform::instance_id(&data_folder(args)?)?)
    };
    let request = args.request.clone().unwrap_or(Request::Show);
    let instance = instance_id.as_deref().map(|id| Instance {
        id,
        request: &request,
    });
    let host = match platform::connect(callbacks, instance.as_ref())? {
        Start::Run(host) => *host,
        Start::AlreadyRunning => return Ok(()),
        Start::NotAnswering => {
            report_not_answering();
            return Ok(());
        }
    };
    // Only now: reading the settings may move a damaged file aside, and opening the library may
    // migrate it. A second launch (which stops just above) must not touch the running copy's files.
    let (mut store, settings, settings_folder, saver_baseline, settings_toast) =
        open_library(args)?;
    let Host {
        services,
        target,
        hotkeys,
        attach_panel,
        popups,
        tray,
        recent_gate,
        typing,
        warnings,
        clipboard_watch_failed,
        keep_alive: _keep_alive,
    } = host;
    // The windows with drop-down fields (Settings, the editors, the managers) show their lists
    // through the same machine as the Panel's.
    snipdeck_app::dropdown_window::set_shared_host(Rc::clone(&popups));
    for warning in &warnings {
        snipdeck_app::warn!("{warning}");
    }

    // The reason is a technical detail that no catalogue exists to word yet (the failure is in
    // creating the first window); `wording::startup_failure_text` frames it in the user's language.
    let window = PanelWindow::new().map_err(|e| format!("creating the Panel: {e}"))?;
    // The interface language, now that a component has registered the catalogues ("" follows the
    // system language Slint already picked).
    if let Err(e) = snipdeck_app::language::apply(&settings.language) {
        snipdeck_app::warn!("{e}");
    }
    snipdeck_app::language::set_shown(&snipdeck_app::wording::language_tag(&window));
    // A new library has no board, and the Panel cannot make one: without this every control of a
    // first run has nothing to act on (an empty board menu, no tabs, no rows). Made here, after the
    // language is applied, so the starter board and its cards are written in the selected language.
    // (The demo library has no data folder and already has boards.)
    if settings_folder.is_some() {
        let words = snipdeck_app::wording::starter_words(&window);
        match snipdeck_app::starter::ensure_first_run(&mut store, &words, Timestamp::now()) {
            Ok(made) => snipdeck_app::trace!("real library; starter board made: {made}"),
            Err(e) => snipdeck_app::warn!("could not create the first board: {e}"),
        }
    }
    let width = f32::from(u16::try_from(settings.panel_width).unwrap_or(320));
    window
        .window()
        .set_size(slint::LogicalSize::new(width, 480.0));

    let startup_chords = settings.hotkeys.clone();
    // A startup task cannot pass `--hidden`: the saved "When Windows starts" choice stands in.
    let start_hidden = args.starts_hidden()
        || snipdeck_platform::startup_task::start_hidden(
            by_startup_task,
            settings.starts_visible(),
        );
    // A copy on another library leaves Windows' entries alone unless switched on in it.
    let other_library = args
        .data_dir
        .as_ref()
        .and_then(|dir| snipdeck_app::paths::other_library(dir, usual_folder().as_deref()));
    let other = other_library.as_deref();
    let autostart =
        snipdeck_app::paths::windows_entry(settings.autostart, other, &settings.autostart_here);
    platform::sync_autostart(autostart == Some(true), settings.panel_start_visible);
    // A demo run (no settings folder) keeps nothing, so it must not point the user's Explorer
    // entries at itself or take them away.
    let explorer = snipdeck_app::paths::windows_entry(
        settings.explorer_menu,
        other,
        &settings.explorer_menu_here,
    );
    if let Some(on) = explorer
        && settings_folder.is_some()
    {
        // A failure is logged by the call; at start-up there is no switch to put back.
        let _ = platform::set_explorer_menu(on, &snipdeck_app::wording::explorer_labels(&window));
    }
    // The text size, before any window draws: the setting over Windows' own.
    snipdeck_app::text_scale::configure(settings.text_size);
    snipdeck_app::text_scale::set_system(look.text_scale());
    let saver = settings_folder
        .clone()
        .zip(saver_baseline)
        .map(|(folder, mut baseline)| {
            // `--dark` is a one-run override: the saver keeps the file's theme and saves the rest.
            let sink: Box<dyn snipdeck_app::settings_store::SettingsSink> = if args.dark {
                let on_disk = std::mem::replace(&mut baseline.theme, settings.theme);
                Box::new(ThemePinned::new(
                    FileSink::new(folder),
                    on_disk,
                    settings.theme,
                ))
            } else {
                Box::new(FileSink::new(folder))
            };
            let mut saver = SettingsSaver::new(sink, baseline);
            // A baseline that differs from the settings in use (a failed salvage write) is a change
            // waiting to be written.
            saver.changed(&settings, Timestamp::now());
            saver
        });
    let controller = Controller::new(
        store,
        services,
        target,
        Box::new(host::SystemClock),
        settings,
    )
    .map_err(|e| format!("loading the library: {e}"))?;
    let controller = Rc::new(RefCell::new(controller));
    snipdeck_app::binding::arm_paste_when_waiting(&controller);
    {
        let mut controller = controller.borrow_mut();
        controller.set_system_look(look.read());
        controller.set_recent_gate(recent_gate);
        controller.set_typing(typing);
        // The Store build also copies each backup into Documents, outside the package.
        controller.set_backup_copy_folder(snipdeck_app::store_data::copy_folder(
            snipdeck_app::platform::is_packaged(),
            snipdeck_app::paths::documents_folder().as_deref(),
        ));
        controller.prune_recent();
        // Before the notices: what they put in the settings is written.
        if let Some(saver) = saver {
            controller.set_settings_saver(saver);
        }
        // The notices from opening the library, one after the other.
        for toast in settings_toast {
            controller.keep_set_aside_notice(&toast.message);
            controller.queue_toast(toast);
        }
        if clipboard_watch_failed {
            controller.queue_toast(Toast {
                kind: snipdeck_app::toast::ToastKind::Danger,
                message: snipdeck_app::toast::ToastMessage::ClipboardWatchFailed,
            });
        }
        // The item editor: drafts live in the data folder (the demo has none), the library key
        // is wrapped by DPAPI, Browse opens the Windows file dialog, and the crash toast's
        // "Open log" opens the reports folder.
        if let Some(folder) = &settings_folder {
            controller.set_drafts(Drafts::in_data_dir(folder));
        }
        if let Some(provider) = key_provider::provider() {
            controller.set_key_provider(provider);
        }
        // Argon2id takes a moment on purpose: a master password step works its key out on a
        // worker thread, and the window waits with a status instead of freezing.
        master_job::set_offload(Rc::new(master_job::Threads));
        // The Help window's checks (disk and a database scan) run on a worker too.
        snipdeck_app::help_binding::set_check_offload(Rc::new(
            snipdeck_app::help_binding::CheckThreads,
        ));
        // Export, backup and restore read the database on a worker as well.
        archive_job::set_offload(Rc::new(archive_job::Threads));
        snipdeck_app::drop_read::use_threads();
        // Windows Hello prompts wait for a person, so they run on a worker too.
        hello_job::use_worker_threads();
        if let Some(hello) = platform::hello() {
            controller.set_hello(hello);
        }
        if let Some(picker) = platform::file_picker() {
            controller.set_file_picker(picker);
        }
        controller.set_log_opener(Box::new(crash::open_log_folder));
        controller.set_link_opener(Rc::new(snipdeck_app::link_open::system_opener));
        controller.unlock_library();
    }
    // Whether Hello is ready is asked on its worker (it can block), so start-up does not wait.
    snipdeck_app::unlock_binding::refresh_hello(&controller);

    // The tray makes closing the Panel safe (it hides, and the icon brings it back). Whether an
    // icon is in the notification area is reported by the tray itself (`TrayEvent::IconPresent`,
    // also when Explorer restarts), so the controller needs no flag from here. Without a tray
    // (off Windows, or it failed to start) or while no icon is there, closing the Panel quits.
    let tray = Rc::new(RefCell::new(tray));
    show_tray(
        &mut tray.borrow_mut(),
        &window,
        &controller.borrow().settings().hotkeys,
    );
    // The menu and the hover text name the global shortcuts: a changed one is shown at once.
    controller.borrow_mut().set_tray_chords_sink({
        let tray = Rc::clone(&tray);
        let window = window.as_weak();
        move |hotkeys| {
            let Some(window) = window.upgrade() else {
                return;
            };
            let latest = Rc::new(snipdeck_app::wording::tray_words(&window, hotkeys));
            apply_tray_words(&tray, &latest);
        }
    });
    if let Some(tray) = tray.borrow_mut().as_mut() {
        let _ = tray.set_double_click_opens(controller.borrow().settings().tray_double_click_opens);
    }
    // "Pause history" is in the tray menu while clipboard history is on, checked while paused.
    // The sink can run while the tray is borrowed by an effect: the newest state is then kept
    // and applied on the next turn of the event loop, so an update is never dropped.
    controller.borrow_mut().set_tray_history_sink({
        let tray = Rc::clone(&tray);
        let latest = Rc::new(Cell::new((false, false)));
        move |available, paused| {
            latest.set((available, paused));
            apply_tray_history(&tray, &latest);
        }
    });

    // "Lock now" is in the tray menu while a master password is set and the library is open.
    controller.borrow_mut().set_tray_lock_sink({
        let tray = Rc::clone(&tray);
        let latest = Rc::new(Cell::new(false));
        move |available| {
            latest.set(available);
            apply_tray_lock(&tray, &latest);
        }
    });

    // "Take screenshot" (Panel menu, tray, palette): the snipping overlay and the clipboard.
    controller
        .borrow_mut()
        .set_screen_clip_host(Box::new(snipdeck_app::screen_clip::SystemScreenClip));

    // The screen eyedropper of the Colours tab: Windows only (UNVERIFIED there), no button elsewhere.
    #[cfg(windows)]
    let eyedropper: Option<Box<dyn snipdeck_platform::eyedrop::Eyedropper>> = Some(Box::new(
        snipdeck_platform::windows::eyedrop::WinEyedropper::new(),
    ));
    #[cfg(not(windows))]
    let eyedropper: Option<Box<dyn snipdeck_platform::eyedrop::Eyedropper>> = None;
    controller.borrow_mut().set_eyedropper(
        eyedropper,
        std::sync::Arc::new(snipdeck_app::binding::redraw_from_any_thread),
    );

    let hotkeys = Rc::new(RefCell::new(hotkeys));
    // Resuming after "Pause shortcuts" registers the chords in force then, not the launch ones.
    let chords_now = {
        let controller = Rc::downgrade(&controller);
        let fallback = startup_chords.clone();
        move || {
            controller.upgrade().map_or_else(
                || fallback.clone(),
                |controller| controller.borrow().hotkeys_in_force(),
            )
        }
    };
    let chords_now: Rc<dyn Fn() -> snipdeck_app::settings::Hotkeys> = Rc::new(chords_now);
    HOTKEY_RETRY.with(|slot| {
        *slot.borrow_mut() = Some(HotkeyRetry {
            backend: Rc::clone(&hotkeys),
            chords_now: Rc::clone(&chords_now),
            problems_now: {
                let controller = Rc::downgrade(&controller);
                Box::new(move || {
                    controller
                        .upgrade()
                        .map(|c| c.borrow().hotkeys_to_retry())
                        .unwrap_or_default()
                })
            },
            gate: host::RetryGate::new(HOTKEY_RETRY_EVERY),
            started: std::time::Instant::now(),
        });
    });
    // The slow retry: the gate lets one through every `HOTKEY_RETRY_EVERY`.
    let hotkey_retry_timer = slint::Timer::default();
    hotkey_retry_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(15),
        || retry_hotkeys(false),
    );
    let main_ui = Rc::new(MainUi::new(&controller));
    let panel_taskbar: PanelTaskbar = {
        let window = window.as_weak();
        Rc::new(move |on| {
            if let Some(window) = window.upgrade() {
                snipdeck_app::native_window::set_panel_taskbar(&window, on);
            }
        })
    };
    let settings_ui = Rc::new(SettingsUi::new(
        &controller,
        settings_folder.clone(),
        Rc::new(
            SystemHost::new(Rc::clone(&hotkeys), Rc::clone(&panel_taskbar))
                .with_tray(Rc::clone(&tray))
                .on_library(other_library.clone()),
        ),
    ));
    // The master password prompt, made when a locked sensitive item is first needed.
    let unlock_ui = Rc::new(UnlockUi::new(&controller));
    let help_ui = Rc::new(HelpUi::new(
        &controller,
        settings_folder.clone(),
        Rc::new(SystemHelpHost),
    ));
    // The welcome tour window, made when it is first opened (the first run, or Help).
    let onboarding_ui = OnboardingUi::new(
        &controller,
        Rc::new(
            SystemHost::new(Rc::clone(&hotkeys), Rc::clone(&panel_taskbar))
                .with_tray(Rc::clone(&tray))
                .on_library(other_library.clone()),
        ),
    );
    // The Panel's native window exists once it has been shown. Attached on the first show, which
    // a `--hidden` start reaches later, from the tray or the hotkey.
    let attach_now: Rc<dyn Fn()> = {
        let attach_panel: Rc<dyn Fn(isize, bool)> = Rc::from(attach_panel);
        let attached = Rc::new(Cell::new(false));
        let window = window.as_weak();
        let controller = Rc::downgrade(&controller);
        Rc::new(move || {
            if attached.get() {
                return;
            }
            let Some(panel) = window.upgrade() else {
                return;
            };
            let (attach, attached) = (Rc::clone(&attach_panel), Rc::clone(&attached));
            let (controller, weak) = (controller.clone(), window.clone());
            attach_when_created(
                &panel,
                Box::new(move |hwnd| {
                    let in_taskbar = controller
                        .upgrade()
                        .is_some_and(|c| c.borrow().settings().panel_in_taskbar);
                    attach(hwnd, in_taskbar);
                    attached.set(true);
                    if in_taskbar && let Some(panel) = weak.upgrade() {
                        snipdeck_app::native_window::set_panel_taskbar(&panel, true);
                    }
                }),
            );
        })
    };
    // A window that cannot be opened says so in a toast (the release build has no console).
    let window_failed: Rc<dyn Fn(snipdeck_app::toast::ToastMessage)> = {
        let controller = Rc::downgrade(&controller);
        Rc::new(move |message| {
            let controller = controller.clone();
            // Later: the effect runs inside a controller call, which still holds its borrow.
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some(controller) = controller.upgrade()
                    && let Ok(mut controller) = controller.try_borrow_mut()
                {
                    controller.show_toast(snipdeck_app::toast::Toast {
                        kind: snipdeck_app::toast::ToastKind::Danger,
                        message,
                    });
                }
                with_binding(Binding::redraw);
            });
        })
    };
    let on_effect: Rc<dyn Fn(&Effect)> = Rc::new(effect_handler(
        Rc::clone(&hotkeys),
        move || chords_now(),
        window.as_weak(),
        Rc::clone(&main_ui),
        Rc::clone(&tray),
        Rc::clone(&settings_ui),
        Rc::clone(&help_ui),
        Rc::clone(&unlock_ui),
        Rc::clone(&attach_now),
        window_failed,
        settings_folder.clone(),
    ));
    // The Picker, the fill form and the toast window (made when first needed).
    let _popups = {
        let anchor = AnchorMemory::default();
        let others = {
            let (main_ui, settings_ui) = (Rc::clone(&main_ui), Rc::clone(&settings_ui));
            // A minimised window shows no toast: it does not count as a place the user sees one.
            Rc::new(move || {
                main_ui
                    .window()
                    .is_some_and(|w| w.window().is_visible() && !w.window().is_minimized())
                    || settings_ui
                        .window()
                        .is_some_and(|w| w.window().is_visible() && !w.window().is_minimized())
            })
        };
        (
            PickerUi::new(&controller, Rc::clone(&popups), Rc::clone(&anchor)),
            FillUi::new(&controller, Rc::clone(&popups), anchor),
            ToastUi::new(&controller, Rc::clone(&popups), others),
        )
    };
    let binding = Controller::bind(&controller, &window, popups, {
        let on_effect = Rc::clone(&on_effect);
        move |effect| on_effect(effect)
    });
    BINDING.with(|b| b.bind(binding.clone()));
    // Requests that came in before the Panel was bound, and this launch's own file or address.
    let own_request = args.request.clone();
    if slint::invoke_from_event_loop(move || {
        if let Some(request) = own_request {
            with_binding(|b| apply_request(b, request));
        }
        BINDING.with(UntilBound::run_kept);
        for (request, ack) in take_early_requests() {
            deliver_request(request, ack);
        }
    })
    .is_err()
    {
        snipdeck_app::trace!("start-up requests dropped");
    }
    // The Panel is restacked as the focus moves among the regular windows (Main never covers it).
    snipdeck_app::native_window::on_own_focus(|focus| {
        with_binding(|b| b.own_focus(focus));
    });
    snipdeck_app::native_window::on_main_raised(|| with_binding(Binding::main_raised));
    // The item editor opens from the Panel, the Main window and the Picker; one binding draws it.
    let item_editor = Rc::new(Controller::bind_item_editor(&controller));
    // What a clean end saves, run after the event loop and when Windows ends the session.
    FLUSH.with(|f| {
        let (item_editor, controller) = (Rc::clone(&item_editor), Rc::clone(&controller));
        *f.borrow_mut() = Some(Box::new(move || {
            // An editor left open keeps what was typed since the last draft.
            item_editor.flush_draft();
            // A sensitive copy still waiting for its clear timer would outlive the app.
            let Ok(mut ctl) = controller.try_borrow_mut() else {
                // Borrowed by the code that was running when this came up: say so, and let the
                // caller post the job again (the session end does, until its limit).
                snipdeck_app::trace!("flush: the controller is busy, skipped");
                return JobResult::Skipped;
            };
            ctl.clear_pending_clipboard_now();
            // Settings changed in the last moments are still waiting for their quiet time.
            if let Err(e) = ctl.flush_settings() {
                snipdeck_app::warn!("could not save the settings: {e}");
            }
            JobResult::Saved
        }));
    });
    // Frame changes are remembered only once the stored place has been restored.
    let frames_armed = Rc::new(Cell::new(false));
    watch_window_events(&window, binding.clone(), Rc::clone(&frames_armed));

    snipdeck_app::trace!(
        "hotkeys at start: toggle_panel={:?} picker={:?} capture={:?} paste_next={:?} (an empty \
         chord is off)",
        startup_chords.toggle_panel,
        startup_chords.picker,
        startup_chords.capture,
        startup_chords.paste_next
    );
    let hotkey_problems = host::register_all(&mut **hotkeys.borrow_mut(), &startup_chords);
    let first_run = controller.borrow().tour_due();
    let plan = snipdeck_app::startup::plan(
        snipdeck_app::startup::Launch::of(start_hidden),
        first_run,
        !hotkey_problems.is_empty() || tray.borrow().is_none(),
        controller.borrow().settings().running_notice_seen,
    );
    report_hotkey_problems(&hotkey_problems);

    if plan.show_panel {
        window
            .show()
            .map_err(|e| format!("showing the Panel: {e}"))?;
        snipdeck_app::trace!("first show");
        restore_frame(&window);
        frames_armed.set(true);
        attach_now();
        // A first run (nothing in the library, tour not seen) opens the welcome tour, after the Main
        // window below so that it is raised last and never starts behind it (blind test 4, M9).
        // The Store build says once that uninstalling removes the library; the tour comes first.
        if !controller.borrow().tour_due() {
            controller
                .borrow_mut()
                .remind_store_data(snipdeck_app::platform::is_packaged());
        }
    } else {
        // A docked Panel that tucks is never wholly hidden: it starts as its tab at the screen
        // edge, on the monitor it was last left on. The controller places the tab before the
        // window is shown, so the window is made there and the open Panel never flashes.
        with_binding(Binding::start_hidden);
        frames_armed.set(true);
        if controller.borrow().visible() {
            window
                .show()
                .map_err(|e| format!("showing the Panel: {e}"))?;
            snipdeck_app::trace!("first show (tab)");
            attach_now();
        }
    }
    // A normal launch opens the Main window too: the app must never start with nothing to see.
    if plan.show_main
        && let Err(e) = main_ui.open()
    {
        snipdeck_app::warn!("cannot open the main window: {e}");
        report_startup_failure(&format!("opening the Main window: {e}"));
    }
    if plan.show_panel
        && controller.borrow().tour_due()
        && let Err(e) = onboarding_ui.open()
    {
        snipdeck_app::warn!("cannot open the welcome tour: {e}");
    }
    if plan.running_notice {
        // Said once; a failure to save the flag only means it is said again next time.
        controller
            .borrow_mut()
            .update_settings(|s| s.running_notice_seen = true);
        let text =
            snipdeck_app::wording::running_notice_text(&window, &startup_chords.toggle_panel);
        platform::show_notice("Snipdeck", &text);
    }
    // The backup, the Trash purge (the "Days in the Trash" setting, SPEC 5.7a) and the weekly check
    // start 2 s after the first show and repeat every 6 h (the backup of a new library sooner). Not
    // in the demo, which has no data folder.
    let _maintenance_timers = settings_folder.map(|folder| {
        start_maintenance(
            Maintenance::new(folder, Box::new(host::SystemClock)),
            &controller,
        )
    });
    // The Panel is up by now: a failure of the loop at quit is logged, not reported as "could
    // not start" (that message box is for failures before the first window).
    let ran = slint::run_event_loop_until_quit();
    if let Err(e) = &ran {
        snipdeck_app::warn!("event loop: {e}");
    }
    if flush_now() == JobResult::Skipped {
        snipdeck_app::warn!("the final save was skipped: the controller was busy");
    }
    // The saver's handles go as before: with this function, not with the thread.
    FLUSH.with(|f| drop(f.borrow_mut().take()));
    controller.borrow_mut().abandon_unfinished_archive();
    Ok(())
}

/// Saves what is still waiting: the one list of what a clean end keeps. Runs after the event loop
/// ends and, from the tray thread's `WM_ENDSESSION`, on the UI thread while Windows ends the
/// session (the event loop never returns then). Safe to run twice.
fn flush_now() -> JobResult {
    FLUSH.with(|f| {
        f.borrow()
            .as_ref()
            .map_or(JobResult::Saved, |flush| flush())
    })
}

/// What a session end waits for on the UI thread, at most.
const SESSION_FLUSH_WAIT: std::time::Duration =
    std::time::Duration::from_millis(snipdeck_platform::win_logic::SESSION_FLUSH_WAIT_MS);

/// Windows is ending the session (called on the tray thread): saves everything on the UI thread
/// and waits for it, up to [`SESSION_FLUSH_WAIT`].
fn flush_for_session_end() {
    let outcome = snipdeck_app::session_end::flush_until_saved(
        |job| slint::invoke_from_event_loop(job).is_ok(),
        flush_now,
        SESSION_FLUSH_WAIT,
        &snipdeck_app::session_end::SystemClock::start(),
    );
    snipdeck_app::trace!("session end flush: {outcome:?}");
}

/// A request that came in before the Panel was bound, kept with its acknowledgement.
type EarlyRequest = (Request, platform::Ack);

/// Acts on `request` on the UI thread and acknowledges it; before the Panel is bound, keeps it
/// until it is.
fn deliver_request(request: Request, ack: platform::Ack) {
    let bound = BINDING.with(UntilBound::is_bound);
    if bound {
        with_binding(|b| {
            if platform::is_elevated() && snipdeck_platform::handover::reads_files(&request) {
                b.refuse_elevated();
            } else {
                apply_request(b, request);
            }
        });
        ack();
    } else {
        EARLY.with(|e| e.borrow_mut().push((request, ack)));
    }
}

fn take_early_requests() -> Vec<EarlyRequest> {
    EARLY.with(|e| std::mem::take(&mut *e.borrow_mut()))
}

/// What a launch asked for. UI thread only. A file is only previewed (Import asks before it writes
/// anything); an address can only open one of three windows.
fn apply_request(binding: &Binding, request: Request) {
    match request {
        Request::Show => binding.show(),
        Request::OpenFile(path) => {
            if !settings_binding::request_import_file(path) {
                snipdeck_app::trace!("file request: no Settings page to open it on");
            }
        }
        Request::Url(UrlAction::Open) => binding.tray(TrayEvent::OpenSnipdeck),
        Request::Url(UrlAction::Panel) => binding.tray(TrayEvent::OpenPanel),
        Request::Url(UrlAction::Settings) => settings_binding::request_open(),
        Request::Save(batch) => binding.explorer_save(&batch),
    }
}

/// The running Snipdeck did not answer this launch: say so (no window exists; the language is the
/// system's, as for a start-up failure).
fn report_not_answering() {
    let _ = slint::select_bundled_translation("");
    let text = PanelWindow::new().map_or_else(
        |_| "Snipdeck is already running, but it did not answer.".to_owned(),
        |window| snipdeck_app::wording::not_answering_text(&window),
    );
    platform::show_startup_failure("Snipdeck", &text);
}

type SharedTray = Rc<RefCell<Option<Box<dyn snipdeck_platform::tray::Tray>>>>;

/// Starts the timers that run `maintenance` on the event loop: once [`maintenance::FIRST_DELAY`]
/// from now, then every [`maintenance::TICK_EVERY`], and every [`maintenance::BACKUP_POLL`] for the
/// backup alone. The timers stop when the returned value drops.
fn start_maintenance<C, K, T>(
    maintenance: Maintenance,
    controller: &Rc<RefCell<Controller<Store, C, K, T>>>,
) -> [slint::Timer; 3]
where
    C: snipdeck_platform::pipeline::Clipboard + host::ClipboardText + 'static,
    K: snipdeck_platform::pipeline::Keyboard + 'static,
    T: snipdeck_platform::pipeline::Timing + 'static,
{
    let maintenance = Rc::new(RefCell::new(maintenance));
    let controller = Rc::downgrade(controller);
    // A full turn that found the controller busy: the next poll makes up for it.
    let missed = std::cell::Cell::new(false);
    let run: Rc<dyn Fn(bool)> = Rc::new(move |backup_only| {
        let Some(controller) = controller.upgrade() else {
            return;
        };
        let ran = {
            // Busy in a handler (a dialog that runs its own event loop): the next poll does it.
            let (Ok(mut jobs), Ok(mut controller)) =
                (maintenance.try_borrow_mut(), controller.try_borrow_mut())
            else {
                missed.set(missed.get() || !backup_only);
                return;
            };
            if backup_only && !missed.take() {
                maintenance::run_backup(&mut jobs, &mut controller)
            } else {
                maintenance::run(&mut jobs, &mut controller)
            }
        };
        // The borrows are released: a daily backup goes to a worker now, and its toast is drawn
        // when it comes back.
        if let Some(job) = ran.backup {
            maintenance::spawn_backup(job, &maintenance, &controller);
        }
        // A toast the run set is drawn (and its timer started) by a redraw.
        if ran.outcomes > 0 {
            with_binding(Binding::redraw);
        }
    });
    let first = slint::Timer::default();
    let every = slint::Timer::default();
    first.start(slint::TimerMode::SingleShot, maintenance::FIRST_DELAY, {
        let run = Rc::clone(&run);
        move || run(false)
    });
    every.start(slint::TimerMode::Repeated, maintenance::TICK_EVERY, {
        let run = Rc::clone(&run);
        move || run(false)
    });
    let backup = slint::Timer::default();
    backup.start(
        slint::TimerMode::Repeated,
        maintenance::BACKUP_POLL,
        move || run(true),
    );
    [first, every, backup]
}

/// Gives the tray its menu words (the language the UI is in) and puts the icon in the
/// notification area. Neither failure is fatal: the app runs without the icon.
fn show_tray(
    tray: &mut Option<Box<dyn snipdeck_platform::tray::Tray>>,
    window: &PanelWindow,
    hotkeys: &snipdeck_app::settings::Hotkeys,
) {
    let Some(tray) = tray.as_mut() else {
        return;
    };
    let (labels, tooltip) = snipdeck_app::wording::tray_words(window, hotkeys);
    if let Err(e) = tray
        .set_labels(labels)
        .and_then(|()| tray.set_tooltip(&tooltip))
    {
        snipdeck_app::warn!("cannot set the tray menu texts: {e}");
    }
    if let Err(e) = tray.show() {
        snipdeck_app::warn!("cannot show the tray icon yet: {e}");
    }
}

type Hotkeys = Rc<RefCell<Box<dyn host::HotkeyBackend>>>;

/// Shows Settings, then starts `action` on it (the palette's Import, Export and Back up now).
fn open_settings(
    settings_ui: &SettingsUi,
    action: Option<snipdeck_app::controller::SettingsAction>,
    window_failed: &dyn Fn(snipdeck_app::toast::ToastMessage),
) {
    use snipdeck_app::controller::SettingsAction as A;
    if let Err(e) = settings_ui.open() {
        snipdeck_app::warn!("cannot open the settings: {e}");
        window_failed(snipdeck_app::toast::ToastMessage::WindowNotShown);
    } else if let (Some(action), Some(page)) = (action, settings_ui.window()) {
        page.invoke_run_action(match action {
            A::Import => 0,
            A::Export => 1,
            A::BackUp => 2,
        });
    }
}

/// What the host does with the controller's [`Effect`]s: quit, pause or resume the hotkeys,
/// start a window drag, open the Main window.
#[allow(
    clippy::too_many_arguments,
    reason = "the host's handles, each used by one effect; wired once in main"
)]
#[allow(clippy::too_many_lines, reason = "one arm per Effect")]
fn effect_handler(
    hotkeys: Hotkeys,
    chords_now: impl Fn() -> snipdeck_app::settings::Hotkeys + 'static,
    window: slint::Weak<PanelWindow>,
    main_ui: Rc<MainUi>,
    tray: SharedTray,
    settings_ui: Rc<SettingsUi>,
    help_ui: Rc<HelpUi>,
    unlock_ui: Rc<UnlockUi>,
    attach_panel: Rc<dyn Fn()>,
    window_failed: Rc<dyn Fn(snipdeck_app::toast::ToastMessage)>,
    data_folder: Option<PathBuf>,
) -> impl Fn(&Effect) + 'static {
    move |effect| match effect {
        Effect::Quit => {
            snipdeck_app::trace!("host: quitting the event loop");
            let _ = slint::quit_event_loop();
        }
        Effect::SetHotkeysPaused(paused) => {
            if *paused {
                // Nothing is registered while paused: nothing to retry.
                report_hotkey_problems(&[]);
            }
            // The chords are read before the backend is borrowed: both are on this thread.
            let chords = chords_now();
            let report = host::set_paused(&mut **hotkeys.borrow_mut(), *paused, &chords);
            if report.not_removed > 0 {
                snipdeck_app::warn!("{} hotkeys could not be switched off", report.not_removed);
            }
            if !*paused {
                report_hotkey_problems(&report.problems);
            }
            // The Panel's menu can switch this too: the tray's check mark follows.
            if let Some(tray) = tray.borrow_mut().as_mut()
                && let Err(e) = tray.set_hotkeys_paused(*paused)
            {
                snipdeck_app::warn!("cannot update the tray's check mark: {e}");
            }
        }
        // Created the first time, then shown and raised again; the Panel stays as it is.
        Effect::OpenMainWindow => {
            if let Err(e) = main_ui.open() {
                snipdeck_app::warn!("cannot open the main window: {e}");
                window_failed(snipdeck_app::toast::ToastMessage::WindowNotShown);
            }
        }
        // The Panel's "Commands…" and Ctrl+K: the Main window, with the palette open.
        Effect::OpenCommands => match main_ui.open() {
            Ok(()) => {
                if let Some(window) = main_ui.window() {
                    window.invoke_open_palette();
                }
            }
            Err(e) => {
                snipdeck_app::warn!("cannot open the command palette: {e}");
                window_failed(snipdeck_app::toast::ToastMessage::WindowNotShown);
            }
        },
        Effect::OpenSettings => {
            retry_hotkeys(true);
            open_settings(&settings_ui, None, &*window_failed);
        }
        Effect::SettingsAction(action) => {
            retry_hotkeys(true);
            open_settings(&settings_ui, Some(*action), &*window_failed);
        }
        Effect::SettingsRestored(section) => {
            let (settings_ui, section) = (Rc::clone(&settings_ui), *section);
            // Later: the effect can run while a window is being redrawn.
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                settings_ui.restored(section);
            });
        }
        Effect::OpenBackups => snipdeck_app::settings_binding::request_open_section(
            snipdeck_app::settings_binding::SECTION_BACKUPS,
        ),
        Effect::OpenDataFolder => {
            use snipdeck_app::help_binding::{HelpHost, SystemHelpHost};
            if let Some(folder) = &data_folder
                && let Err(e) = SystemHelpHost.open_folder(folder)
            {
                snipdeck_app::warn!("cannot open the data folder: {e}");
                window_failed(snipdeck_app::toast::ToastMessage::FolderNotOpened);
            }
        }
        // The optional support page, in the browser: the same opener as Help's links.
        Effect::OpenSupport => {
            use snipdeck_app::help_binding::{HelpHost, SUPPORT_URL, SystemHelpHost};
            if let Err(e) = SystemHelpHost.open_url(SUPPORT_URL) {
                snipdeck_app::warn!("cannot open the support page: {e}");
                window_failed(snipdeck_app::toast::ToastMessage::LinkNotOpened);
            }
        }
        // A locked sensitive item behind a master password: ask for it.
        Effect::OpenUnlock => {
            if let Err(e) = unlock_ui.open() {
                snipdeck_app::warn!("cannot open the unlock window: {e}");
                window_failed(snipdeck_app::toast::ToastMessage::WindowNotShown);
            }
        }
        Effect::OpenListEditor => {
            if let Err(e) = main_ui.bind() {
                snipdeck_app::warn!("cannot open the list editor: {e}");
                window_failed(snipdeck_app::toast::ToastMessage::WindowNotShown);
            }
        }
        Effect::ResizeWindow(edge) => {
            if let Some(window) = window.upgrade() {
                // No OS frame either: a grip starts the OS resize loop. The window's own
                // minimum and maximum width (284 and 480) hold while it runs; the size it
                // ends at reaches `Binding::frame_changed` through the window events.
                let direction = resize_direction(*edge);
                let _ = window
                    .window()
                    .with_winit_window(|w| w.drag_resize_window(direction));
            }
        }
        Effect::ShowPanel => {
            if let Some(window) = window.upgrade() {
                restore_frame(&window);
            }
            // A `--hidden` start has no native Panel window until now.
            attach_panel();
        }
        // The Help window (Troubleshoot, About), made the first time and raised after that; the
        // user guide opens in the browser.
        Effect::OpenHelp(topic) => {
            if let Err(e) = help_ui.open(*topic) {
                snipdeck_app::warn!("cannot open the help: {e}");
                window_failed(snipdeck_app::toast::ToastMessage::WindowNotShown);
            }
        }
        // The binding has already acted: placed the window, or opened the item editor.
        Effect::HideMainForEyedropper => hide_for_eyedropper(&main_ui, &settings_ui, &help_ui),
        Effect::RestoreMainAfterEyedropper => {
            show_after_eyedropper(&main_ui, &settings_ui, &help_ui);
        }
        Effect::HidePanel
        | Effect::ShowShortcutSheet
        | Effect::RaisePanel
        | Effect::ShowSymbols
        | Effect::ShowColours
        | Effect::HideColours
        | Effect::SavePalette(_)
        | Effect::MoveWindow(..)
        | Effect::PlaceWindow(_)
        | Effect::NewItem
        | Effect::EditItem(_)
        | Effect::EditItemTag(_)
        | Effect::EditItemTitle(_) => {}
    }
}

/// The eyedropper's overlay must not catch the Main, Settings or Help windows: hide each one that
/// is on screen and remember which were (audit 4 M17; **unverified on Windows**).
fn hide_for_eyedropper(main_ui: &MainUi, settings_ui: &SettingsUi, help_ui: &HelpUi) {
    use slint::ComponentHandle;
    let main = main_ui.window().filter(|w| w.window().is_visible());
    let settings = settings_ui.window().filter(|w| w.window().is_visible());
    let help = help_ui.window().filter(|w| w.window().is_visible());
    HIDDEN_FOR_EYEDROPPER.with(|c| c.set([main.is_some(), settings.is_some(), help.is_some()]));
    if let Some(w) = main {
        let _ = w.hide();
    }
    if let Some(w) = settings {
        let _ = w.hide();
    }
    if let Some(w) = help {
        let _ = w.hide();
    }
}

/// Brings back the windows the eyedropper run hid.
fn show_after_eyedropper(main_ui: &MainUi, settings_ui: &SettingsUi, help_ui: &HelpUi) {
    let [main, settings, help] = HIDDEN_FOR_EYEDROPPER.with(|c| c.replace([false; 3]));
    if main && let Err(e) = main_ui.open() {
        snipdeck_app::warn!("cannot bring the main window back: {e}");
    }
    // The same component shows again, so the page and tab the user was on stay.
    if settings && let Some(Err(e)) = settings_ui.window().map(|w| w.show()) {
        snipdeck_app::warn!("cannot bring the settings window back: {e}");
    }
    if help && let Some(Err(e)) = help_ui.window().map(|w| w.show()) {
        snipdeck_app::warn!("cannot bring the help window back: {e}");
    }
}

thread_local! {
    /// Which of Main, Settings and Help were on screen when the eyedropper started.
    static HIDDEN_FOR_EYEDROPPER: std::cell::Cell<[bool; 3]> = const { std::cell::Cell::new([false; 3]) };
}

fn resize_direction(edge: snipdeck_app::frame::Edge) -> winit::window::ResizeDirection {
    use snipdeck_app::frame::Edge;
    use winit::window::ResizeDirection;
    match edge {
        Edge::Left => ResizeDirection::West,
        Edge::Right => ResizeDirection::East,
        Edge::Top => ResizeDirection::North,
        Edge::Bottom => ResizeDirection::South,
        Edge::TopLeft => ResizeDirection::NorthWest,
        Edge::TopRight => ResizeDirection::NorthEast,
        Edge::BottomLeft => ResizeDirection::SouthWest,
        Edge::BottomRight => ResizeDirection::SouthEast,
    }
}

/// Puts the Panel where the user left it on the monitor it is on.
fn restore_frame(window: &PanelWindow) {
    if let Some(monitor) = window
        .window()
        .with_winit_window(snipdeck_app::native_window::monitor_of)
        .flatten()
    {
        with_binding(|b| b.restore_frame(&monitor));
    } else {
        // The window cannot say where it is: before its first show it does not exist (the
        // event loop makes it). The controller places it itself: at the mouse or the text
        // cursor when "Panel opens" says so, else, the first time, where it was last left.
        with_binding(Binding::restore_anchor);
    }
}

/// The key event that tells Slint of a modifier the Panel did not hear itself.
fn modifier_event(change: snipdeck_app::modifier_mirror::Change) -> slint::platform::WindowEvent {
    use slint::platform::{Key, WindowEvent};
    use snipdeck_app::modifier_mirror::Modifier;
    let text = slint::SharedString::from(match change.key {
        Modifier::Shift => Key::Shift,
        Modifier::Control => Key::Control,
        Modifier::Alt => Key::Alt,
    });
    if change.pressed {
        WindowEvent::KeyPressed { text }
    } else {
        WindowEvent::KeyReleased { text }
    }
}
/// Tracks whether the Panel has the keyboard, and tells the binding of a left press on a Panel
/// that has not.
fn press_without_keyboard(
    event: &winit::event::WindowEvent,
    has_keyboard: &mut bool,
    binding: &Binding,
) {
    use winit::event::{ElementState, MouseButton, WindowEvent};
    match event {
        WindowEvent::Focused(focused) => *has_keyboard = *focused,
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
            ..
        } if !*has_keyboard => binding.panel_pressed_without_keyboard(),
        _ => {}
    }
}

/// A key finds a control to go to, whatever took the last one away. True: the key stops there.
fn keep_panel_keyboard(
    panel: &slint::Weak<PanelWindow>,
    window: &slint::Window,
    event: &slint::winit_030::winit::event::WindowEvent,
) -> bool {
    panel.upgrade().is_some_and(|panel| {
        matches!(
            snipdeck_app::repaint::keep_for_key(window, event, || {
                // A name being typed goes on first; anything else gets the usual place.
                if !panel.invoke_resume_rename() {
                    panel.invoke_focus_search();
                }
            }),
            slint::winit_030::EventResult::PreventDefault
        )
    })
}

/// Watches what winit tells the Panel window: a resize or a move is reported to the binding
/// (which clamps and remembers the frame per monitor) once `armed`; the modifier keys held
/// over a Panel without the keyboard are told to Slint; and with `SNIPDECK_LOG=1`
/// the pointer presses, focus, scale and size changes are logged, so a log shows whether a click
/// reached the window and where Slint placed it.
fn watch_window_events(window: &PanelWindow, binding: Binding, armed: Rc<Cell<bool>>) {
    use slint::winit_030::{EventResult, winit::event::WindowEvent};
    let tracing = snipdeck_app::trace::enabled();
    let mut cursor = (0.0, 0.0);
    let mut repaint = snipdeck_app::repaint::Watch::new();
    let panel = window.as_weak();
    let mut has_keyboard = false;
    let mut modifiers = snipdeck_app::modifier_mirror::ModifierMirror::default();
    window
        .window()
        .on_winit_window_event(move |slint_window, event| {
            snipdeck_app::diag::window_event("panel", slint_window, event);
            // O39: Windows may have dropped or erased the window's pixels (a resize, a show, an
            // area uncovered): the next frame is drawn whole, as for every Snipdeck window.
            snipdeck_app::repaint::follow(&mut repaint, slint_window, event);
            if keep_panel_keyboard(&panel, slint_window, event) {
                return EventResult::PreventDefault;
            }
            // O52: the theme colour, not white, before a window's first frame.
            if matches!(event, WindowEvent::Resized(_)) {
                snipdeck_app::native_window::paint_before_first_frame(slint_window);
            }
            // Files dragged in from Explorer (text and pictures need an OLE drop target: later).
            match event {
                WindowEvent::HoveredFile(_) => binding.files_hover(true),
                WindowEvent::HoveredFileCancelled => binding.files_hover(false),
                WindowEvent::DroppedFile(path) => {
                    binding.files_hover(false);
                    binding.file_dropped(path.to_string_lossy().into_owned());
                }
                _ => {}
            }
            let moved = matches!(event, WindowEvent::Moved(_));
            if (moved || matches!(event, WindowEvent::Resized(_))) && armed.get() {
                // winit's own numbers: Slint has not seen this event yet.
                let frame = slint_window.with_winit_window(|w| {
                    let (at, size) = (w.outer_position().ok()?, w.inner_size());
                    Some((
                        snipdeck_app::native_window::monitor_of(w)?,
                        snipdeck_app::frame::Rect {
                            x: at.x,
                            y: at.y,
                            w: size.width,
                            h: size.height,
                        },
                    ))
                });
                if let Some(Some((monitor, rect))) = frame {
                    if moved {
                        binding.frame_moved(&monitor, rect);
                    } else {
                        binding.frame_changed(&monitor, rect);
                    }
                }
            }
            // A press on a Panel without the keyboard (it never activates on a click): told
            // before Slint handles it, so a click into a text field always takes the keyboard.
            press_without_keyboard(event, &mut has_keyboard, &binding);
            if let WindowEvent::Focused(focused) = event {
                binding.panel_focused(*focused);
            }
            // Shift, Ctrl and Alt held over a Panel without the keyboard: Slint hears of them
            // only from key events to a focused window, so a Shift+click read as a plain one.
            let told = match event {
                WindowEvent::Focused(focused) => {
                    modifiers.focused(*focused);
                    Vec::new()
                }
                WindowEvent::ModifiersChanged(now) => {
                    let state = now.state();
                    modifiers.held(snipdeck_app::modifier_mirror::Held {
                        shift: state.shift_key(),
                        control: state.control_key(),
                        alt: state.alt_key(),
                    })
                }
                WindowEvent::CursorLeft { .. } => modifiers.pointer_left(),
                _ => Vec::new(),
            };
            for change in told {
                slint_window.dispatch_event(modifier_event(change));
            }
            if !tracing {
                return EventResult::Propagate;
            }
            match event {
                WindowEvent::CursorMoved { position, .. } => cursor = (position.x, position.y),
                WindowEvent::MouseInput { state, button, .. } => {
                    let scale = f64::from(slint_window.scale_factor());
                    snipdeck_app::trace!(
                        "pointer {state:?} {button:?} at physical ({:.0}, {:.0}) = logical ({:.1}, {:.1}), scale {scale}",
                        cursor.0,
                        cursor.1,
                        cursor.0 / scale,
                        cursor.1 / scale
                    );
                }
                WindowEvent::Focused(focused) => snipdeck_app::trace!("window focused {focused}"),
                WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                    snipdeck_app::trace!("window scale factor {scale_factor}");
                }
                WindowEvent::Resized(size) => {
                    snipdeck_app::trace!("window resized to {}x{} physical", size.width, size.height);
                }
                WindowEvent::CloseRequested => snipdeck_app::trace!("window close requested"),
                _ => {}
            }
            EventResult::Propagate
        });
}

/// Tries the failed hotkeys again if a retry is due; `prompted` (a wake, unlock, remote connect,
/// or Settings opening) makes it due at once. A hotkey that registers clears its warning.
fn retry_hotkeys(prompted: bool) {
    let remaining = HOTKEY_RETRY.with(|slot| {
        let mut slot = slot.borrow_mut();
        let retry = slot.as_mut()?;
        let problems = (retry.problems_now)();
        if problems.is_empty() {
            return None;
        }
        if prompted {
            retry.gate.now();
        }
        if !retry.gate.due(retry.started.elapsed()) {
            return None;
        }
        let chords = (retry.chords_now)();
        let remaining = host::retry_failed(&mut **retry.backend.borrow_mut(), &chords, &problems);
        (remaining != problems).then_some(remaining)
    });
    if let Some(remaining) = remaining {
        snipdeck_app::trace!("hotkey retry: {} still failing", remaining.len());
        report_hotkey_problems(&remaining);
    }
}

/// Prints the hotkeys that could not be registered and tells the user in the Panel.
fn report_hotkey_problems(problems: &[host::HotkeyProblem]) {
    for problem in problems {
        snipdeck_app::warn!(
            "cannot register {} for {:?}: {}",
            problem.chord,
            problem.action,
            problem.failure
        );
    }
    with_binding(|b| b.hotkey_problems(problems));
}

/// What [`open_library`] returns: the library, the settings, and the data
/// folder (`None` only for the demo, which has none), and what the settings saver starts from
/// (`None` when changes must not be written: the demo, `--dark`, and a settings file that could
/// not be read or set aside), and the notices to show at start (settings, library moved aside).
type Library = (
    Store,
    Settings,
    Option<PathBuf>,
    Option<Settings>,
    Vec<Toast>,
);

/// The folder a start without `--data-dir` uses: beside a portable copy, else the user's own.
fn usual_folder() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().and_then(snipdeck_app::paths::portable_dir))
        .or_else(|| snipdeck_app::paths::data_dir(&|name| std::env::var(name).ok(), cfg!(windows)))
}

/// Where the library lives: `--data-dir`, or the default folder.
fn data_folder(args: &Args) -> Result<PathBuf, String> {
    match &args.data_dir {
        Some(dir) => Ok(dir.clone()),
        None => usual_folder()
            .ok_or_else(|| "cannot find a data folder; pass --data-dir <folder>".to_owned()),
    }
}

/// The library could not be opened: the start-up failure window says why and asks
/// ([`snipdeck_app::open_failure::reopen_or_quit`]). The error is marked as already shown,
/// unless no window could be made.
fn reopen_or_quit(
    folder: &std::path::Path,
    backups: &std::path::Path,
    settings: &Settings,
    error: snipdeck_store::Error,
) -> Result<(Store, Option<Toast>), String> {
    use snipdeck_app::open_failure;
    open_failure::reopen_or_quit(
        folder,
        error,
        |error, aside_failed| {
            open_failure::ask(
                error,
                folder,
                snipdeck_app::paths::has_backup(backups),
                settings.theme,
                &platform::system_look().read(),
                &settings.language,
                aside_failed,
            )
        },
        || {
            open_failure::catching(|| {
                snipdeck_app::paths::open_library_folder_aside(folder, backups, Timestamp::now())
            })
        },
        || open_showing_update(folder, backups, settings),
    )
    .map_err(|gave_up| {
        FAILURE_SHOWN.store(gave_up.shown, std::sync::atomic::Ordering::Relaxed);
        gave_up.message
    })
}

/// Opens the library. The update that rebuilds the search index takes a moment: say so while it
/// runs.
fn open_showing_update(
    folder: &std::path::Path,
    backups: &std::path::Path,
    settings: &Settings,
) -> Result<(Store, Option<Toast>), snipdeck_store::Error> {
    let open = || {
        snipdeck_app::open_failure::catching(|| {
            snipdeck_app::paths::open_library_folder(folder, backups, Timestamp::now())
        })
    };
    if snipdeck_store::needs_search_rebuild(folder) {
        let look = platform::system_look().read();
        snipdeck_app::updating::show_while(settings.theme, &look, &settings.language, open)
    } else {
        open()
    }
}

/// The library and the settings.
fn open_library(args: &Args) -> Result<Library, String> {
    let now = Timestamp::now();
    if args.demo {
        let settings = Settings {
            theme: if args.dark { Theme::Dark } else { Theme::Light },
            // The demo keeps nothing, so it has no question to ask (screenshots stay clear).
            recent_history_asked: true,
            ..Settings::new_install()
        };
        let store = demo::store(now).map_err(|e| format!("demo library: {e}"))?;
        snipdeck_app::trace!("demo library");
        return Ok((store, settings, None, None, Vec::new()));
    }
    let folder = data_folder(args)?;
    // Where a crash report goes (set for any real library, also when the settings stay unsaved).
    crash::set_data_dir(&folder);
    snipdeck_app::log::set_data_dir(&folder);
    // Setup's "erase my data" cleans only a folder that carries this marker.
    if let Err(e) = snipdeck_platform::data_record::write_marker(&folder) {
        snipdeck_app::trace!("data-folder marker: {e}");
    }
    // ... and it must find a folder chosen with --data-dir (unverified on Windows).
    #[cfg(windows)]
    {
        let default = snipdeck_app::paths::data_dir(&|name| std::env::var(name).ok(), true);
        if let Err(e) = snipdeck_platform::windows::data_record::sync(&folder, default.as_deref()) {
            snipdeck_app::trace!("data-folder record: {e}");
        }
    }
    let loaded = snipdeck_app::paths::read_settings(&folder);
    let may_save = loaded.may_save();
    let loaded_outcome = loaded.outcome;
    // A damaged file was moved aside: write the salvaged values back now, or the next launch would
    // find no file and fall back to the defaults (re-enabling pastes into apps the user excluded).
    let mut salvage_written = true;
    if may_save && let Err(e) = snipdeck_app::paths::write_salvaged(&folder, &loaded) {
        snipdeck_app::warn!("could not write the recovered settings: {e}");
        salvage_written = false;
    }
    // An unreadable file must stay as it is: it stops the settings saver, and nothing else
    // (drafts, backups and "Back up now" need the folder). The saver starts from what the file
    // holds, which after a failed salvage write is nothing.
    let saver_baseline =
        may_save.then(|| snipdeck_app::paths::saver_baseline(&loaded, salvage_written));
    let mut settings = loaded.settings;
    if !may_save {
        snipdeck_app::warn!(
            "the settings file in {} could not be read or set aside; running with the \
             defaults and not saving changes, so the file stays as it is",
            folder.display()
        );
    }
    if args.dark {
        settings.theme = Theme::Dark;
    }
    // A library that cannot be opened is kept aside and a fresh one opened (DATA-5): exiting
    // here would leave no way to reach Settings > Rebuild from backup.
    let backups = settings.backup_folder(&folder);
    // The text size, before the start-up windows draw: the setting over Windows' own.
    snipdeck_app::text_scale::configure(settings.text_size);
    snipdeck_app::text_scale::set_system(platform::system_look().text_scale());
    let opened = open_showing_update(&folder, &backups, &settings);
    let (store, set_aside_toast) = match opened {
        Ok(opened) => opened,
        // Anything else (a failed update, a full disk, a folder in use): say which, in a
        // window with what can help (audit A1-2).
        Err(e) => reopen_or_quit(&folder, &backups, &settings, e)?,
    };
    let risk_toast = snipdeck_app::paths::data_folder_risk_toast(&folder);
    Ok((
        store,
        settings,
        Some(folder),
        saver_baseline,
        // The settings notice first, then the library one.
        loaded_outcome
            .toast()
            .into_iter()
            .chain(set_aside_toast)
            .chain(risk_toast)
            .collect(),
    ))
}

/// Winit with the software renderer; the Panel and the other floating windows are created
/// un-activated so a click on them never takes the focus from the app being pasted into
/// (ADR-0003). The Main window and its editors are ordinary windows: activated, in the taskbar.
fn select_backend() -> Result<(), String> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(|attributes| {
            // Slint runs this inside `X::new()`: a regular window is one created under
            // `RegularWindow::create`.
            let regular = main_binding::regular_window_being_shown();
            snipdeck_app::trace!("window attributes: regular={regular}");
            let plan = window_kind::plan(regular);
            #[cfg(windows)]
            let attributes = {
                use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
                let attributes = attributes
                    .with_skip_taskbar(plan.skip_taskbar)
                    .with_class_name(snipdeck_platform::windows::taskbar_guard::WINDOW_CLASS);
                guard_new_window_later();
                if plan.window_icon {
                    with_app_icon(attributes)
                } else {
                    attributes
                }
            };
            // Opaque on every platform: see `window_kind::TRANSPARENT` (render flicker 2026-11-14).
            attributes
                .with_active(plan.active)
                .with_transparent(window_kind::TRANSPARENT)
        })
        .select()
        .map_err(|e| format!("selecting the window backend: {e}"))
}

/// Guards the window that is being created against winit's hang on `TaskbarCreated`
/// (`taskbar_guard`), as soon as the event loop turns: it has no handle yet. Every window of the
/// app is created through the attributes hook, so none is left out.
#[cfg(windows)]
fn guard_new_window_later() {
    slint::Timer::single_shot(std::time::Duration::ZERO, || {
        let guarded = snipdeck_platform::windows::taskbar_guard::guard_windows_of_this_thread();
        snipdeck_app::trace!("windows guarded against TaskbarCreated: {guarded}");
    });
}

/// The application icon for a regular window: the small mark for the title bar and the large one
/// for the taskbar and Alt+Tab, each asked of the executable's icon resource at its exact size.
/// A missing resource (a development build) leaves the window without an icon, never an error.
#[cfg(windows)]
fn with_app_icon(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    use winit::{
        dpi::PhysicalSize,
        platform::windows::{IconExtWindows, WindowAttributesExtWindows},
        window::Icon,
    };
    let (small, large) = snipdeck_platform::windows::dpi::window_icon_sizes();
    let icon = |(cx, cy): (u32, u32)| {
        Icon::from_resource(
            snipdeck_platform::windows::dpi::APP_ICON_RESOURCE,
            Some(PhysicalSize::new(cx, cy)),
        )
        .ok()
    };
    attributes
        .with_window_icon(icon(small))
        .with_taskbar_icon(icon(large))
}

/// The native window only exists once the event loop runs: look for its handle then.
fn attach_when_created(window: &PanelWindow, attach: Box<dyn Fn(isize)>) {
    let weak = window.as_weak();
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        if let Some(handle) = weak
            .upgrade()
            .and_then(|w| snipdeck_app::native_window::handle(&w))
        {
            attach(handle);
        }
    });
}

/// Runs `f` with the binding, if there is one yet. UI thread only.
fn with_binding(f: impl FnOnce(&Binding)) {
    if !BINDING.with(|b| b.now(f)) {
        snipdeck_app::trace!("event before the Panel was bound: dropped");
    }
}

/// Runs `f` with the binding, or keeps it until there is one (`snipdeck_app::held`). UI thread
/// only.
fn when_bound(f: impl FnOnce(&Binding) + 'static) {
    BINDING.with(|b| b.now_or_keep(f));
}

/// The tray's Quit and `--quit`: the start-up failure window takes it while it is up; otherwise
/// it is the binding's, at once or once there is one.
fn quit_from_outside() {
    let posted = slint::invoke_from_event_loop(|| {
        if !snipdeck_app::open_failure::quit_if_asking() {
            when_bound(|b| b.tray(snipdeck_platform::tray::TrayEvent::Quit));
        }
    });
    if posted.is_err() {
        snipdeck_app::trace!("quit for the UI thread dropped");
    }
}

/// Runs `f` with the binding on the UI thread, whichever thread asks.
fn on_ui_thread(f: impl FnOnce(&Binding) + Send + 'static) {
    // Fails when the event loop has already ended (at shutdown: nothing to deliver to); the
    // backend is selected before the services start.
    if let Err(e) = slint::invoke_from_event_loop(move || when_bound(f)) {
        snipdeck_app::trace!("event for the UI thread dropped: {e}");
    }
}
