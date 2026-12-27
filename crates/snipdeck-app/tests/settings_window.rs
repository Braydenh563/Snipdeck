//! The real `SettingsPage` bound to a `Controller` over the demo library, the platform fakes, a
//! fake machine (`SettingsHost`) and a frozen clock, driven through the page's callbacks and
//! Slint's testing backend. Time is mocked, never the real clock. One process for this file (the
//! testing platform is process-wide).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]
#![allow(
    unknown_lints,
    clippy::assert_is_empty,
    reason = "`assert!(x.is_empty())` reads fine; the lint is newer than our pinned toolchain"
)]

use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, Model, platform::Key};
use snipdeck_app::{
    controller::{Controller, Effect, MasterState, Services},
    demo,
    frame::{Monitor, Rect},
    host::{FakeHotkeys, FakeTargets, FixedClock, HotkeyProblem},
    main_binding::MainUi,
    paths::read_settings,
    settings::{
        DockEdge, DockTrigger, HotkeyAction, Hotkeys, PickerSide, ProgramPaste, RowDensity,
        Settings, TextSize, Theme,
    },
    settings_binding::{
        self, AutostartError, ExportFolder, SettingsBinding, SettingsHost, SettingsUi, request_open,
    },
    settings_store::{FileSink, SettingsSaver},
};
use snipdeck_core::{Content, Format, Formats, Timestamp};
use snipdeck_platform::{
    clipboard_history::{ClipboardHistoryEntry, HistoryRead},
    command_line::AutostartStatus,
    testing::{FakeClipboard, FakeKeyboard, FakeTiming},
    tray::TrayEvent,
};
use snipdeck_store::{
    BoardRepo, ItemRepo, Store, TrashRepo, Trashable,
    crypto::{KeyRing, MemoryKeyProvider},
};
use snipdeck_ui::{SettingsFilter, SettingsPage, ToastKind};

#[path = "support/mod.rs"]
mod support;
use support::{
    ArchiveSteps as _, MasterSteps as _, SharedProvider, focus_label, key, on_ui_thread, press,
};

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;
type Bound = SettingsBinding<FakeClipboard, FakeKeyboard, FakeTiming>;

fn at(s: &str) -> Timestamp {
    s.parse().expect("timestamp")
}

fn now() -> Timestamp {
    at("2026-10-17T10:30:00Z")
}

/// A machine that records what it was asked and can refuse.
#[derive(Default)]
struct FakeHost {
    /// Set when the copy under test runs on a library that is not the usual one.
    other: RefCell<Option<String>>,
    /// The last Explorer right-click state the page asked for.
    explorer: Cell<Option<bool>>,
    hotkeys: RefCell<FakeHotkeys>,
    autostart: Cell<Option<bool>>,
    /// Whether the last autostart entry carries `--hidden`.
    autostart_hidden: Cell<Option<bool>>,
    autostart_fails: Cell<bool>,
    /// Holds Windows' answer to the next start-up write until [`FakeHost::answer`].
    autostart_hold: Cell<bool>,
    held: RefCell<Option<(bool, bool, settings_binding::AutostartDone)>>,
    /// How often the page asked Windows whether the start-up entry exists.
    autostart_reads: Cell<u32>,
    /// The last "Panel taskbar button" the page asked for.
    taskbar: Cell<Option<bool>>,
    opened: RefCell<Vec<PathBuf>>,
    /// The links the page asked to open.
    urls: RefCell<Vec<String>>,
    /// Opening a link fails (no browser).
    url_fails: Cell<bool>,
    /// The file manager cannot be opened (a folder open fails).
    folder_fails: Cell<bool>,
    documents: RefCell<Option<PathBuf>>,
    /// Pretends to be the Store build.
    packaged: Cell<bool>,
    /// What the import dialog answers, once.
    import_pick: RefCell<Option<PathBuf>>,
    /// Every `pick_import` call: the kind and whether one file was asked for.
    import_asked: RefCell<Vec<(snipdeck_app::controller::ImportKind, bool)>>,
    /// What the Windows clipboard history holds; unset reads as "turned off".
    history: RefCell<Option<HistoryRead>>,
    /// What the export folder dialog answers; unset reads as a machine without a dialog.
    export_pick: RefCell<Option<ExportFolder>>,
    /// The owner window handles the export dialog was asked with.
    export_asked: Cell<u32>,
}

impl FakeHost {
    /// Windows answers the start-up write that was held.
    fn answer(&self) {
        let (on, hidden, done) = self.held.borrow_mut().take().expect("a write is waiting");
        self.autostart.set(Some(on));
        self.autostart_hidden.set(Some(hidden));
        done(Ok(()));
    }

    /// Windows refuses it instead.
    fn refuse(&self) {
        let (_, _, done) = self.held.borrow_mut().take().expect("a write is waiting");
        done(Err(AutostartError::Other("the registry said no".into())));
    }
}

impl SettingsHost for FakeHost {
    /// The fake host stands in for a machine without the Windows keyboard hook, on every system.
    fn typing_supported(&self) -> bool {
        false
    }

    fn apply_hotkeys(&self, hotkeys: &Hotkeys) -> Vec<HotkeyProblem> {
        settings_binding::apply_hotkeys(&mut *self.hotkeys.borrow_mut(), hotkeys)
    }

    fn other_library(&self) -> Option<String> {
        self.other.borrow().clone()
    }

    fn set_explorer_menu(
        &self,
        on: bool,
        _labels: &snipdeck_platform::explorer_menu::Labels,
    ) -> bool {
        self.explorer.set(Some(on));
        true
    }

    fn set_autostart(&self, on: bool, hidden: bool, done: settings_binding::AutostartDone) {
        if self.autostart_hold.replace(false) {
            *self.held.borrow_mut() = Some((on, hidden, done));
            return;
        }
        if self.autostart_fails.get() {
            done(Err(AutostartError::Other("the registry said no".into())));
            return;
        }
        self.autostart.set(Some(on));
        self.autostart_hidden.set(Some(hidden));
        done(Ok(()));
    }

    fn autostart_status(&self) -> AutostartStatus {
        self.autostart_reads.set(self.autostart_reads.get() + 1);
        if self.autostart.get() == Some(true) {
            AutostartStatus::On
        } else {
            AutostartStatus::Off
        }
    }

    fn set_panel_in_taskbar(&self, on: bool) {
        self.taskbar.set(Some(on));
    }

    fn open_folder(&self, folder: &Path) -> Result<(), String> {
        self.opened.borrow_mut().push(folder.to_owned());
        if self.folder_fails.get() {
            return Err("no file manager".into());
        }
        Ok(())
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        self.urls.borrow_mut().push(url.to_owned());
        if self.url_fails.get() {
            return Err("no browser".into());
        }
        Ok(())
    }

    fn documents_folder(&self) -> Option<PathBuf> {
        self.documents.borrow().clone()
    }

    fn packaged(&self) -> bool {
        self.packaged.get()
    }

    fn pick_export_folder(&self, _owner: Option<isize>, done: Box<dyn FnOnce(ExportFolder)>) {
        self.export_asked.set(self.export_asked.get() + 1);
        done(
            self.export_pick
                .borrow()
                .clone()
                .unwrap_or(ExportFolder::NoDialog),
        );
    }

    fn pick_import(
        &self,
        kind: snipdeck_app::controller::ImportKind,
        single_file: bool,
        _owner: Option<isize>,
        done: Box<dyn FnOnce(Option<PathBuf>)>,
    ) {
        self.import_asked.borrow_mut().push((kind, single_file));
        let answer = self.import_pick.borrow_mut().take();
        done(answer);
    }

    fn clipboard_history_supported(&self) -> bool {
        true
    }

    fn read_clipboard_history(&self) -> HistoryRead {
        self.history
            .borrow()
            .clone()
            .unwrap_or(HistoryRead::HistoryDisabled)
    }
}

struct Rig {
    ui: SettingsPage,
    ctl: Rc<RefCell<Ctl>>,
    #[allow(dead_code, reason = "the binding lives as long as the rig")]
    binding: Bound,
    clock: FixedClock,
    /// Milliseconds the clocks have been moved on.
    elapsed: Cell<u64>,
    host: Rc<FakeHost>,
    /// The data folder (settings, backups).
    dir: tempfile::TempDir,
}

fn controller_on(store: Store, clock: &FixedClock) -> Rc<RefCell<Ctl>> {
    Rc::new(RefCell::new(
        Controller::new(
            store,
            Services {
                clipboard: FakeClipboard::default(),
                keyboard: FakeKeyboard::default(),
                timing: FakeTiming::default(),
            },
            Box::new(FakeTargets::new(Some(demo::target()))),
            Box::new(clock.clone()),
            Settings::new_install(),
        )
        .expect("controller"),
    ))
}

fn rig_on(store: Store, dir: tempfile::TempDir, with_data_dir: bool) -> Rig {
    let clock = FixedClock::new(now());
    let ctl = controller_on(store, &clock);
    ctl.borrow_mut().set_settings_saver(SettingsSaver::new(
        Box::new(FileSink::new(dir.path())),
        Settings::new_install(),
    ));
    // The text size is process-wide state on this thread: every page starts from "System".
    snipdeck_app::text_scale::configure(TextSize::System);
    snipdeck_app::text_scale::set_system(1.0);
    let host = Rc::new(FakeHost::default());
    *host.documents.borrow_mut() = Some(dir.path().join("Documents"));
    let ui = SettingsPage::new().expect("settings page");
    // Tall, so the whole page is on screen.
    ui.window().set_size(slint::LogicalSize::new(640.0, 6000.0));
    let data_dir = with_data_dir.then(|| dir.path().to_owned());
    let host_dyn: Rc<dyn SettingsHost> = Rc::clone(&host) as Rc<dyn SettingsHost>;
    let binding = Controller::bind_settings(&ctl, &ui, data_dir, host_dyn);
    ui.show().expect("show");
    slint::platform::update_timers_and_animations();
    // The page opens with its first sections and builds one more per millisecond: let it finish,
    // the way a user's first moments on the page do.
    for _ in 0..SECTIONS {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
        slint::platform::update_timers_and_animations();
    }
    assert_eq!(ui.get_sections_built(), SECTIONS, "the page builds itself");
    Rig {
        ui,
        ctl,
        binding,
        clock,
        elapsed: Cell::new(0),
        host,
        dir,
    }
}

fn rig() -> Rig {
    // Every test shares one UI thread: forget the language an earlier one chose.
    snipdeck_app::language::set_shown("");
    rig_on(
        demo::store(now()).expect("demo"),
        tempfile::tempdir().expect("dir"),
        true,
    )
}

/// How many sections the Settings page has.
const SECTIONS: i32 = 9;

fn element<C: ComponentHandle>(ui: &C, label: &str, role: AccessibleRole) -> ElementHandle {
    ElementHandle::find_by_accessible_label(ui, label)
        .find(|e| e.accessible_role() == Some(role))
        .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
}

impl Rig {
    fn settings_file(&self) -> PathBuf {
        self.dir.path().join("settings.json")
    }

    /// Moves both clocks on by `ms`.
    fn advance(&self, ms: u64) {
        self.elapsed.set(self.elapsed.get() + ms);
        let to = Timestamp::from_millisecond(
            now().as_millisecond() + i64::try_from(self.elapsed.get()).unwrap(),
        )
        .expect("timestamp");
        self.clock.set(to);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    }
}

// ---- Every setting is written after the quiet time -----------------------------------------

#[test]
#[allow(clippy::too_many_lines, reason = "one table of every toggle")]
fn each_toggle_writes_settings_json_after_the_quiet_time() {
    on_ui_thread(|| {
        type Case = (&'static str, fn(&Rig), fn(&Settings) -> bool);
        // Choosing a language applies it at once, and the translation is process-wide: put English
        // back when this test ends so the tests that follow read the English sentences.
        struct EnglishAgain;
        impl Drop for EnglishAgain {
            fn drop(&mut self) {
                let _ = slint::select_bundled_translation("");
            }
        }
        let _english = EnglishAgain;
        let cases: [Case; 21] = [
            (
                "theme",
                |r| r.ui.invoke_theme_chosen(2),
                |s| s.theme == Theme::Dark,
            ),
            (
                "row density",
                |r| r.ui.invoke_row_density_chosen(1),
                |s| s.row_density == RowDensity::Compact,
            ),
            (
                "picker side",
                |r| r.ui.invoke_picker_side_chosen(2),
                |s| s.picker_side == PickerSide::Right,
            ),
            (
                "text size",
                |r| r.ui.invoke_text_size_chosen(3),
                |s| s.text_size == TextSize::P150,
            ),
            (
                "language",
                |r| r.ui.invoke_language_chosen(3),
                |s| s.language == "de",
            ),
            (
                "start with Windows",
                |r| r.ui.invoke_autostart_toggled(true),
                |s| s.autostart,
            ),
            (
                "close to tray",
                |r| r.ui.invoke_close_to_tray_toggled(false),
                |s| !s.close_to_tray,
            ),
            (
                "panel in the taskbar",
                |r| r.ui.invoke_panel_in_taskbar_toggled(true),
                |s| s.panel_in_taskbar,
            ),
            (
                "hide the panel on blur",
                |r| r.ui.invoke_panel_hide_on_blur_toggled(false),
                |s| !s.panel_hide_on_blur,
            ),
            (
                "keep a Recent inbox",
                |r| r.ui.invoke_recent_history_toggled(true),
                |s| s.recent_history && s.recent_history_asked,
            ),
            (
                "backups to keep",
                |r| r.ui.invoke_backups_keep_chosen(12),
                |s| s.backups_keep == 12,
            ),
            (
                "days in the Trash",
                |r| r.ui.invoke_trash_days_chosen(90),
                |s| s.trash_days == 90,
            ),
            (
                "panel width",
                |r| r.ui.invoke_panel_width_chosen(400),
                |s| s.panel_width == 400,
            ),
            (
                "a program added",
                |r| r.ui.invoke_paste_rule_added("KeePass.EXE".into()),
                |s| {
                    s.programs
                        .iter()
                        .any(|p| p.exe == "keepass.exe" && p.paste == ProgramPaste::CtrlShiftV)
                },
            ),
            (
                "a program's paste key changed",
                |r| r.ui.invoke_paste_rule_chosen(0, 3),
                |s| s.programs[0].paste == ProgramPaste::Never && s.no_paste_apps.len() == 1,
            ),
            (
                "an app left out of Recent",
                |r| r.ui.invoke_no_history_app_added(" KeePass.EXE ".into()),
                |s| s.no_history_apps == ["keepass.exe"],
            ),
            (
                "a shortcut recorded",
                |r| r.ui.invoke_hotkey_recorded(2, "Ctrl+Alt+K".into()),
                |s| s.hotkeys.capture == "Ctrl+Alt+K",
            ),
            (
                "a shortcut cleared",
                |r| r.ui.invoke_hotkey_cleared(3),
                |s| s.hotkeys.paste_next.is_empty(),
            ),
            (
                "the dock trigger",
                |r| r.ui.invoke_dock_trigger_chosen(1),
                |s| s.dock.trigger == DockTrigger::Hover,
            ),
            (
                "the hover delay",
                |r| r.ui.invoke_dock_hover_delay_chosen(300),
                |s| s.dock.hover_delay_ms == 300,
            ),
            (
                "the leave delay",
                |r| r.ui.invoke_dock_leave_delay_chosen(1000),
                |s| s.dock.leave_delay_ms == 1000,
            ),
        ];
        for (name, act, check) in cases {
            let r = rig();
            assert!(!r.settings_file().exists(), "{name}: nothing yet");
            act(&r);
            assert!(
                !r.settings_file().exists(),
                "{name}: not before the quiet time"
            );
            r.advance(400);
            assert!(
                !r.settings_file().exists(),
                "{name}: still inside the quiet time"
            );
            r.advance(100);
            assert!(r.settings_file().exists(), "{name}: written at 500 ms");
            assert!(
                check(&read_settings(r.dir.path()).settings),
                "{name}: {:?}",
                read_settings(r.dir.path()).settings
            );
        }
    });
}

#[test]
fn programs_start_with_the_terminal_rules_and_add_change_remove_are_written() {
    on_ui_thread(|| {
        let r = rig();
        let rules = || {
            let model = r.ui.get_paste_rules();
            (0..model.row_count())
                .map(|i| {
                    let row = model.row_data(i).unwrap();
                    (row.exe.to_string(), row.choice)
                })
                .collect::<Vec<_>>()
        };
        // Seeded from the built-in table: Shift+Insert is choice 2, Ctrl+Shift+V choice 1.
        assert_eq!(
            rules(),
            [
                ("mintty.exe".to_owned(), 2),
                ("putty.exe".to_owned(), 2),
                ("kitty.exe".to_owned(), 2),
                ("alacritty.exe".to_owned(), 1),
                ("wezterm-gui.exe".to_owned(), 1),
                ("windowsterminal.exe".to_owned(), 1),
            ]
        );
        r.ui.invoke_paste_rule_added("Tabby.EXE".into());
        assert_eq!(rules().len(), 7);
        assert_eq!(rules()[6], ("tabby.exe".to_owned(), 1));
        r.ui.invoke_paste_rule_added("TABBY.exe".into());
        assert_eq!(
            r.ui.get_paste_rule_error(),
            "tabby.exe is already in the list."
        );
        assert_eq!(rules().len(), 7, "not added twice");
        // Never paste is choice 3.
        r.ui.invoke_paste_rule_chosen(6, 3);
        assert_eq!(rules()[6].1, 3);
        assert_eq!(
            r.ctl.borrow().settings().no_paste_apps,
            ["tabby.exe"],
            "the copy-instead list follows"
        );
        // And the paste key follows a change: back to Ctrl+V.
        r.ui.invoke_paste_rule_chosen(0, 0);
        r.ui.invoke_paste_rule_removed(1);
        assert_eq!(
            r.ui.get_paste_rule_error(),
            "",
            "the message goes with the next change"
        );
        r.ui.invoke_paste_rule_removed(99);
        r.advance(500);
        let saved = read_settings(r.dir.path()).settings;
        let exes: Vec<&str> = saved.programs.iter().map(|p| p.exe.as_str()).collect();
        assert_eq!(
            exes,
            [
                "mintty.exe",
                "kitty.exe",
                "alacritty.exe",
                "wezterm-gui.exe",
                "windowsterminal.exe",
                "tabby.exe"
            ]
        );
        assert_eq!(saved.programs[0].paste, ProgramPaste::CtrlV);
        assert_eq!(saved.no_paste_apps, ["tabby.exe"]);
        assert!(
            !std::fs::read_to_string(r.settings_file())
                .unwrap()
                .contains("no_paste_apps"),
            "the old key is not written any more"
        );
    });
}

#[test]
fn the_programs_section_is_where_the_page_says_and_each_row_has_a_paste_key_dropdown() {
    on_ui_thread(|| {
        let r = rig();
        element(&r.ui, "Paste key for mintty.exe", AccessibleRole::Combobox);
        element(&r.ui, "Program to add", AccessibleRole::TextInput);
        // The section order of the page, top to bottom.
        let order = [
            "Shortcuts",
            "Appearance",
            "Panel layout",
            "Opening the Panel",
            "Privacy",
            "Programs",
            "Typing",
            "Backups and your data",
            "Support",
        ];
        let ys: Vec<f32> = order
            .iter()
            .map(|t| {
                element(&r.ui, t, AccessibleRole::Groupbox)
                    .absolute_position()
                    .y
            })
            .collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "{order:?} at {ys:?}");
        for gone in [
            "Never paste into",
            "Panel dock",
            "Window behaviour",
            "Recent",
            "Your data",
        ] {
            assert!(
                !ElementHandle::find_by_accessible_label(&r.ui, gone)
                    .any(|e| e.accessible_role() == Some(AccessibleRole::Groupbox)),
                "{gone} is a section of its own no more"
            );
        }
    });
}

#[test]
fn an_app_added_in_settings_is_no_longer_captured_end_to_end() {
    on_ui_thread(|| {
        let r = rig();
        r.ctl.borrow_mut().set_key_provider(Box::new(
            snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
        ));
        r.ui.invoke_recent_history_toggled(true);
        let copy_from = |app: &str| {
            r.ctl
                .borrow_mut()
                .on_clipboard_change(&snipdeck_app::recent::ClipboardObservation {
                    text: Some(format!("from {app}")),
                    source_app: Some(app.to_owned()),
                    ..Default::default()
                });
        };
        copy_from("Scratchpad.exe");
        assert_eq!(
            r.ctl.borrow().recent_entries().len(),
            1,
            "captured before it is excluded"
        );
        r.ui.invoke_no_history_app_added("scratchpad.exe".into());
        copy_from("Scratchpad.exe");
        copy_from("notepad.exe");
        let texts: Vec<_> = r
            .ctl
            .borrow()
            .recent_entries()
            .into_iter()
            .map(|e| e.text)
            .collect();
        assert_eq!(
            texts,
            ["from notepad.exe", "from Scratchpad.exe"],
            "the excluded app is not captured again"
        );
    });
}

#[test]
fn the_apps_left_out_of_recent_are_a_list_with_add_remove_and_words_for_a_refusal() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_no_history_app_added("keepass.exe".into());
        r.ui.invoke_no_history_app_added("Putty.exe".into());
        assert_eq!(r.ui.get_no_history_apps().row_count(), 2);
        r.ui.invoke_no_history_app_added("KEEPASS.exe".into());
        assert_eq!(
            r.ui.get_no_history_error(),
            "keepass.exe is already in the list."
        );
        assert_eq!(r.ui.get_no_history_apps().row_count(), 2, "not added twice");
        // The other list is untouched, and an empty field says nothing.
        assert_eq!(r.ui.get_paste_rules().row_count(), 6, "the starting rules");
        r.ui.invoke_no_history_app_added("C:\\x\\y.exe".into());
        assert_eq!(
            r.ui.get_no_history_error(),
            "Use just the program’s file name, like notepad.exe."
        );
        r.ui.invoke_no_history_app_removed(0);
        assert_eq!(r.ui.get_no_history_error(), "");
        r.ui.invoke_no_history_app_removed(9);
        r.advance(500);
        assert_eq!(
            read_settings(r.dir.path()).settings.no_history_apps,
            ["putty.exe"]
        );
    });
}

#[test]
fn the_accent_applies_at_once_and_blue_keeps_the_built_in_palette() {
    on_ui_thread(|| {
        let r = rig();
        let look = r.ui.global::<snipdeck_ui::SystemLook<'_>>();
        assert!(!look.get_accent_custom(), "blue is the palette's own");
        r.ui.invoke_accent_chosen(1);
        assert_eq!(r.ui.get_accent_index(), 1);
        assert!(look.get_accent_custom());
        assert_eq!(
            look.get_accent_light().default,
            slint::Color::from_rgb_u8(0x03, 0x6c, 0x6c),
            "teal-700: teal-600 is 4.4:1 against the ink"
        );
        r.ui.invoke_accent_chosen(0);
        assert!(!look.get_accent_custom());
        assert_eq!(
            r.ctl.borrow().settings().accent,
            snipdeck_app::accent::AccentChoice::Blue
        );
    });
}

#[test]
fn the_row_density_row_sets_the_setting_and_shows_what_is_stored() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_row_density_index(), 0, "comfortable by default");
        r.ui.invoke_row_density_chosen(1);
        assert_eq!(r.ctl.borrow().settings().row_density, RowDensity::Compact);
        assert_eq!(r.ui.get_row_density_index(), 1);
        r.ui.invoke_row_density_chosen(0);
        assert_eq!(r.ui.get_row_density_index(), 0);
    });
}

#[test]
fn the_date_format_rows_set_the_setting_and_show_each_choice_written_out() {
    use snipdeck_app::moment_format::{MomentChoice, MomentKind};
    on_ui_thread(|| {
        let r = rig();
        let preview = |kind: usize, choice: usize| {
            r.ui.get_moment_previews()
                .row_data(kind)
                .unwrap()
                .row_data(choice)
                .unwrap()
                .to_string()
        };
        // Older files and a fresh one: the Windows regional format, first row of each.
        for kind in 0..3 {
            assert_eq!(r.ui.get_moment_index().row_data(kind), Some(0));
        }
        // The previews show one fixed sample (31 January 2026), so day first and month first differ on any day.
        assert!(preview(0, 1) == "2026-01-31", "{}", preview(0, 1));
        assert_eq!(preview(1, 1).len(), 5, "ISO time is HH:MM");
        assert!(
            preview(0, 4).ends_with(" January 2026"),
            "{}",
            preview(0, 4)
        );
        assert!(preview(2, 1).starts_with("2026-01-31"), "{}", preview(2, 1));
        // Choosing a row stores it and the page shows it.
        r.ui.invoke_moment_chosen(0, 1);
        assert_eq!(
            r.ctl.borrow().settings().date_format.choice,
            MomentChoice::Iso
        );
        assert_eq!(r.ui.get_moment_index().row_data(0), Some(1));
        r.ui.invoke_moment_chosen(1, 2);
        assert_eq!(
            r.ctl.borrow().settings().time_format.choice,
            MomentChoice::TwelveHour
        );
        r.ui.invoke_moment_chosen(2, 3);
        assert_eq!(
            r.ctl.borrow().settings().datetime_format.choice,
            MomentChoice::MonthDayYear
        );
        // A row out of range, or a kind out of range, changes nothing.
        r.ui.invoke_moment_chosen(0, 99);
        r.ui.invoke_moment_chosen(7, 1);
        assert_eq!(
            r.ctl.borrow().settings().date_format.choice,
            MomentChoice::Iso
        );
        let _ = MomentKind::ALL;
    });
}

#[test]
fn a_custom_date_pattern_is_kept_and_a_bad_one_says_why_and_keeps_the_old_one() {
    use snipdeck_app::moment_format::MomentChoice;
    on_ui_thread(|| {
        let r = rig();
        let custom = r.ui.get_moment_previews().row_data(0).unwrap().row_count() - 1;
        r.ui.invoke_moment_chosen(0, i32::try_from(custom).unwrap());
        assert_eq!(
            r.ctl.borrow().settings().date_format.choice,
            MomentChoice::Custom
        );
        r.ui.invoke_moment_custom_edited(0, "%d.%m.%Y".into());
        assert_eq!(r.ctl.borrow().settings().date_format.custom, "%d.%m.%Y");
        assert_eq!(r.ui.get_moment_error().row_data(0).unwrap(), "");
        let shown = r.ui.get_moment_previews().row_data(0).unwrap();
        assert!(
            shown.row_data(custom).unwrap().ends_with(".2026"),
            "{:?}",
            shown.row_data(custom)
        );
        // A pattern with an unknown code: refused, the error is shown, the old pattern stays.
        r.ui.invoke_moment_custom_edited(0, "%d.%K".into());
        assert_eq!(r.ctl.borrow().settings().date_format.custom, "%d.%m.%Y");
        assert!(r.ui.get_moment_error().row_data(0).unwrap().contains("%K"));
        assert_eq!(r.ui.get_moment_custom().row_data(0).unwrap(), "%d.%K");
        // Other rows are untouched, and a good pattern clears the error.
        assert_eq!(r.ui.get_moment_error().row_data(1).unwrap(), "");
        r.ui.invoke_moment_custom_edited(0, "%Y".into());
        assert_eq!(r.ui.get_moment_error().row_data(0).unwrap(), "");
        assert_eq!(r.ctl.borrow().settings().date_format.custom, "%Y");
        // An empty one is refused too.
        r.ui.invoke_moment_custom_edited(0, String::new().into());
        assert_ne!(r.ui.get_moment_error().row_data(0).unwrap(), "");
        assert_eq!(r.ctl.borrow().settings().date_format.custom, "%Y");
    });
}

#[test]
fn resetting_the_typing_section_restores_the_regional_date_formats() {
    use snipdeck_app::moment_format::MomentChoice;
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_moment_chosen(0, 1);
        r.ui.invoke_moment_chosen(2, 1);
        r.ui.invoke_section_reset_requested(6);
        let s = r.ctl.borrow().settings().clone();
        assert_eq!(s.date_format.choice, MomentChoice::Regional);
        assert_eq!(s.datetime_format.choice, MomentChoice::Regional);
        assert_eq!(r.ui.get_moment_index().row_data(0), Some(0));
    });
}

#[test]
fn the_picker_side_row_sets_the_setting_and_shows_what_is_stored() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_picker_side_index(), 0, "below by default");
        for (index, side) in [
            (1, PickerSide::Above),
            (2, PickerSide::Right),
            (3, PickerSide::Left),
            (0, PickerSide::Below),
        ] {
            r.ui.invoke_picker_side_chosen(index);
            assert_eq!(r.ctl.borrow().settings().picker_side, side);
            assert_eq!(r.ui.get_picker_side_index(), index);
        }
        // An index outside the segments leaves the default.
        r.ui.invoke_picker_side_chosen(9);
        assert_eq!(r.ctl.borrow().settings().picker_side, PickerSide::Below);
    });
}

#[test]
fn the_theme_applies_at_once_and_the_page_shows_what_is_stored() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_dark());
        r.ui.invoke_theme_chosen(2);
        assert!(r.ui.get_dark());
        assert_eq!(r.ui.get_theme_index(), 2);
        r.ctl.borrow_mut().update_settings(|s| {
            s.language = "ja".into();
            s.panel_width = 300;
        });
        // Any gesture redraws; the controller's settings are what the page shows.
        r.ui.invoke_close_to_tray_toggled(true);
        assert_eq!(r.ui.get_language_index(), 6);
        assert_eq!(r.ui.get_panel_width(), 300);
        assert_eq!(
            r.ui.get_languages().row_count(),
            8,
            "Follow Windows and seven languages"
        );
    });
}

#[test]
fn the_dock_group_shows_what_is_stored_and_holds_the_delays_in_range() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(
            (
                r.ui.get_dock_edge_index(),
                r.ui.get_dock_trigger_index(),
                r.ui.get_dock_hover_delay(),
                r.ui.get_dock_leave_delay()
            ),
            (0, 3, 150, 400),
            "floating; a docked Panel tucks and opens on hover or a click; 150 ms and 400 ms by default"
        );
        r.ui.invoke_dock_trigger_chosen(2);
        r.ui.invoke_dock_hover_delay_chosen(99_999);
        r.ui.invoke_dock_leave_delay_chosen(-5);
        assert_eq!(r.ui.get_dock_trigger_index(), 2);
        assert_eq!(r.ui.get_dock_hover_delay(), 2000, "the cap");
        assert_eq!(r.ui.get_dock_leave_delay(), 0, "the floor");
        assert_eq!(r.ctl.borrow().settings().dock.trigger, DockTrigger::Click);
        // The control the group is found by.
        element(&r.ui, "Dock to", AccessibleRole::Combobox);
    });
}

#[test]
fn the_welcome_tour_docks_the_panel_from_its_position_step() {
    on_ui_thread(|| {
        let r = rig();
        let tour = snipdeck_ui::OnboardingWindow::new().expect("tour window");
        let host: Rc<dyn SettingsHost> = Rc::clone(&r.host) as Rc<dyn SettingsHost>;
        let _binding = Controller::bind_onboarding(&r.ctl, &tour, host);
        tour.show().expect("show");
        assert_eq!(tour.get_dock_edge_index(), 0, "floating to begin with");
        // Docking needs to know where the Panel is.
        let monitor = Monitor {
            taskbar: None,
            id: Monitor::id_of("DISPLAY1", 1920, 1080),
            work_area: Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1040,
            },
            scale: 1.0,
        };
        let floating = Rect {
            x: 600,
            y: 100,
            w: 320,
            h: 480,
        };
        r.ctl.borrow_mut().frame_changed(&monitor, floating);

        tour.invoke_dock_edge_chosen(3);
        assert_eq!(r.ctl.borrow().dock_edge(), Some(DockEdge::Top));
        assert_eq!(tour.get_dock_edge_index(), 3, "the step follows");

        tour.invoke_dock_edge_chosen(0);
        assert_eq!(r.ctl.borrow().dock_edge(), None);
        assert_eq!(tour.get_dock_edge_index(), 0);
    });
}

#[test]
fn choosing_an_edge_docks_the_panel_there_and_floating_lets_it_go() {
    on_ui_thread(|| {
        let r = rig();
        let monitor = Monitor {
            taskbar: None,
            id: Monitor::id_of("DISPLAY1", 1920, 1080),
            work_area: Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1040,
            },
            scale: 1.0,
        };
        let floating = Rect {
            x: 600,
            y: 100,
            w: 320,
            h: 480,
        };
        r.ctl.borrow_mut().frame_changed(&monitor, floating);

        r.ui.invoke_dock_edge_chosen(2);
        assert_eq!(r.ui.get_dock_edge_index(), 2, "the page follows");
        assert_eq!(r.ctl.borrow().dock_edge(), Some(DockEdge::Right));
        // A compact dock: the height and the drop point it had (U22).
        let docked = Rect {
            x: 1600,
            y: 100,
            w: 320,
            h: 480,
        };
        assert_eq!(
            r.ctl.borrow_mut().take_pending(),
            [Effect::PlaceWindow(docked)],
            "queued for the Panel's window"
        );

        // "Docked Panel uses the full edge" stretches it, and off gives the height back.
        r.ui.invoke_dock_full_edge_toggled(true);
        assert!(r.ui.get_dock_full_edge(), "the page follows");
        assert_eq!(
            r.ctl.borrow_mut().take_pending(),
            [Effect::PlaceWindow(Rect {
                y: 0,
                h: 1040,
                ..docked
            })]
        );
        r.ui.invoke_dock_full_edge_toggled(false);
        assert_eq!(
            r.ctl.borrow_mut().take_pending(),
            [Effect::PlaceWindow(Rect { y: 100, ..docked })]
        );

        r.ui.invoke_dock_edge_chosen(0);
        assert_eq!(r.ui.get_dock_edge_index(), 0);
        assert_eq!(r.ctl.borrow().dock_edge(), None);
        r.advance(500);
        let stored = read_settings(r.dir.path()).settings.panel_geometry;
        assert_eq!(
            stored[0].edge, None,
            "the floating Panel is stored without an edge"
        );
    });
}

// ---- Shortcuts ------------------------------------------------------------------------------

#[test]
fn a_shortcut_that_clashes_is_refused_and_says_which_action_has_it() {
    on_ui_thread(|| {
        let r = rig();
        let picker = r.ctl.borrow().settings().hotkeys.picker.clone();
        let capture_before = r.ctl.borrow().settings().hotkeys.capture.clone();
        r.ui.invoke_hotkey_recorded(2, picker.as_str().into());
        let rows = r.ui.get_hotkeys();
        assert!(
            rows.row_data(2)
                .unwrap()
                .conflict
                .contains("Open the Picker"),
            "{:?}",
            rows.row_data(2).unwrap().conflict
        );
        assert_eq!(
            r.ctl.borrow().settings().hotkeys.capture,
            capture_before,
            "unchanged: the refused shortcut was not stored"
        );
        assert_eq!(r.ctl.borrow().settings_wait(), None, "nothing to write");
        // A good one afterwards clears the message.
        r.ui.invoke_hotkey_recorded(2, "Ctrl+Alt+K".into());
        assert_eq!(r.ui.get_hotkeys().row_data(2).unwrap().conflict, "");
    });
}

#[test]
fn recording_one_shortcut_reports_what_registering_all_of_them_found() {
    on_ui_thread(|| {
        let r = rig();
        let initial = Hotkeys::new_install();
        r.ctl
            .borrow_mut()
            .update_settings(|s| s.hotkeys = initial.clone());
        // The capture shortcut was taken by another program at start.
        r.host
            .hotkeys
            .borrow_mut()
            .taken
            .push(initial.capture.clone());
        let problems = settings_binding::apply_hotkeys(&mut *r.host.hotkeys.borrow_mut(), &initial);
        assert_eq!(problems.len(), 1);
        r.ctl.borrow_mut().report_hotkey_problems(&problems);
        assert!(
            r.ctl
                .borrow()
                .hotkey_problem(HotkeyAction::Capture)
                .is_some()
        );

        // The other program let go; recording another shortcut registers every chord again, and
        // the capture row works now (audit 5 bindings 5).
        r.host.hotkeys.borrow_mut().taken.clear();
        r.ui.invoke_hotkey_recorded(0, "Ctrl+Alt+Y".into());
        assert_eq!(r.ctl.borrow().settings().hotkeys.toggle_panel, "Ctrl+Alt+Y");
        assert!(
            r.ctl
                .borrow()
                .hotkey_problem(HotkeyAction::Capture)
                .is_none(),
            "a shortcut that registers now is not still reported as failing"
        );

        // Another program takes the paste next chord; recording a third one reports it.
        r.host
            .hotkeys
            .borrow_mut()
            .taken
            .push(initial.paste_next.clone());
        r.ui.invoke_hotkey_recorded(0, "Ctrl+Alt+Z".into());
        assert!(
            r.ctl
                .borrow()
                .hotkey_problem(HotkeyAction::PasteNext)
                .is_some(),
            "a shortcut that newly fails is reported, not dropped"
        );
    });
}

#[test]
fn a_shortcut_another_program_owns_is_refused_and_the_old_ones_stay_registered() {
    on_ui_thread(|| {
        let r = rig();
        r.host.hotkeys.borrow_mut().taken.push("Ctrl+Alt+K".into());
        // The shortcuts registered at start: all four are set.
        let initial = Hotkeys {
            capture: "Ctrl+Shift+2".into(),
            ..Hotkeys::new_install()
        };
        r.ctl
            .borrow_mut()
            .update_settings(|s| s.hotkeys = initial.clone());
        let before = settings_binding::apply_hotkeys(&mut *r.host.hotkeys.borrow_mut(), &initial);
        assert_eq!(before.len(), 0);
        r.ui.invoke_hotkey_recorded(2, "Ctrl+Alt+K".into());
        assert_eq!(
            r.ui.get_hotkeys().row_data(2).unwrap().conflict,
            "Another program already uses Ctrl+Alt+K."
        );
        assert_eq!(r.ctl.borrow().settings().hotkeys.capture, "Ctrl+Shift+2");
        // The other three stay registered.
        let registered = r.host.hotkeys.borrow().registered.len();
        assert_eq!(registered, 4, "the capture shortcut is still registered");
        assert!(
            r.host
                .hotkeys
                .borrow()
                .registered
                .iter()
                .any(
                    |(id, chord)| *id == snipdeck_app::host::id_of(HotkeyAction::Capture)
                        && chord.to_string() == "Ctrl+Shift+2"
                )
        );

        // A new one is registered and stored.
        r.ui.invoke_hotkey_recorded(2, "Ctrl+Alt+J".into());
        assert_eq!(r.ctl.borrow().settings().hotkeys.capture, "Ctrl+Alt+J");
        assert!(
            r.host
                .hotkeys
                .borrow()
                .registered
                .iter()
                .any(
                    |(id, chord)| *id == snipdeck_app::host::id_of(HotkeyAction::Capture)
                        && chord.to_string() == "Ctrl+Alt+J"
                )
        );
        // Clearing removes the registration.
        r.ui.invoke_hotkey_cleared(2);
        assert_eq!(
            r.host.hotkeys.borrow().registered.len(),
            3,
            "the cleared one is no longer registered"
        );
    });
}

#[test]
fn a_shortcut_that_failed_to_register_at_start_says_why_on_its_row_until_it_is_changed() {
    use snipdeck_app::host::HotkeyFailure;
    on_ui_thread(|| {
        let r = rig();
        r.ctl.borrow_mut().report_hotkey_problems(&[
            HotkeyProblem {
                action: HotkeyAction::TogglePanel,
                chord: "Ctrl+Shift+Y".into(),
                failure: HotkeyFailure::InUse,
            },
            HotkeyProblem {
                action: HotkeyAction::Picker,
                chord: "Ctrl+Shift+Space".into(),
                failure: HotkeyFailure::Unavailable,
            },
        ]);
        r.binding.redraw();
        let conflict = |i: usize| r.ui.get_hotkeys().row_data(i).unwrap().conflict;
        assert_eq!(conflict(0), "Another program already uses Ctrl+Shift+Y.");
        assert_eq!(
            conflict(1),
            "Shortcuts are not available right now. Try again in a moment."
        );
        // The picker chord is still not free when every chord is registered again.
        let picker = r.ctl.borrow().settings().hotkeys.picker.clone();
        r.host.hotkeys.borrow_mut().taken.push(picker);
        // A chord that registers clears the row and the problem the controller kept.
        r.ui.invoke_hotkey_recorded(0, "Ctrl+Alt+K".into());
        assert_eq!(conflict(0), "");
        assert_eq!(
            r.ctl.borrow().hotkey_problem(HotkeyAction::TogglePanel),
            None
        );
        assert!(
            r.ctl
                .borrow()
                .hotkey_problem(HotkeyAction::Picker)
                .is_some()
        );
    });
}

#[test]
fn closing_the_window_with_its_x_ends_a_hotkey_test_so_the_next_press_is_not_swallowed() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_hotkey_test_requested(0);
        assert_eq!(
            r.ctl.borrow().hotkey_test(),
            Some(HotkeyAction::TogglePanel)
        );
        // The title bar's X is a window event, not the page's own close callback.
        r.ui.window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        assert_eq!(r.ctl.borrow().hotkey_test(), None, "the test ended");
        let effects = r.ctl.borrow_mut().on_hotkey(HotkeyAction::TogglePanel);
        assert!(!effects.is_empty(), "the press did its job: {effects:?}");
    });
}

#[test]
fn the_test_button_listens_for_the_press_and_a_failed_chord_offers_one_click_alternatives() {
    use snipdeck_app::host::HotkeyFailure;
    on_ui_thread(|| {
        let r = rig();
        let row = |i: usize| r.ui.get_hotkeys().row_data(i).unwrap();
        // Registered, not yet proven (3), Capture included: a new install has its default.
        assert_eq!(row(0).state, 3);
        assert_eq!(row(2).state, 3);
        assert_eq!(row(0).alternatives.row_count(), 0);

        r.ui.invoke_hotkey_test_requested(0);
        assert_eq!(row(0).state, 4, "waiting for the press");
        // A second click cancels.
        r.ui.invoke_hotkey_test_requested(0);
        assert_eq!(row(0).state, 3);
        r.ui.invoke_hotkey_test_requested(0);
        let _ = r.ctl.borrow_mut().on_hotkey(HotkeyAction::TogglePanel);
        r.binding.redraw();
        assert_eq!(row(0).state, 5, "the press was heard");
        // Closing the page ends a test that is still waiting.
        r.ui.invoke_hotkey_test_requested(1);
        assert_eq!(row(1).state, 4);
        r.ui.invoke_close_requested();
        assert_eq!(r.ctl.borrow().hotkey_test(), None);
        r.ui.show().expect("show again");

        // A chord Windows refused: "Not working" and three alternatives; choosing one is a recording.
        r.ctl.borrow_mut().report_hotkey_problems(&[HotkeyProblem {
            action: HotkeyAction::TogglePanel,
            chord: "Ctrl+Shift+Y".into(),
            failure: HotkeyFailure::InUse,
        }]);
        r.binding.redraw();
        assert_eq!(row(0).state, 2);
        let offered: Vec<String> = row(0).alternatives.iter().map(|c| c.to_string()).collect();
        assert_eq!(offered.len(), 3, "{offered:?}");
        r.ui.invoke_hotkey_recorded(0, offered[0].as_str().into());
        assert_eq!(r.ctl.borrow().settings().hotkeys.toggle_panel, offered[0]);
        assert_eq!(row(0).state, 3);
        assert_eq!(row(0).alternatives.row_count(), 0);
    });
}

#[test]
fn the_welcome_tour_tests_a_shortcut_and_leaving_the_step_ends_the_test() {
    on_ui_thread(|| {
        let r = rig();
        let tour = snipdeck_ui::OnboardingWindow::new().expect("tour window");
        let host: Rc<dyn SettingsHost> = Rc::clone(&r.host) as Rc<dyn SettingsHost>;
        let binding = Controller::bind_onboarding(&r.ctl, &tour, host);
        tour.show().expect("show");
        let row = |i: usize| tour.get_hotkeys().row_data(i).unwrap();
        assert_eq!(row(1).state, 3);
        tour.invoke_hotkey_test_requested(1);
        assert_eq!(row(1).state, 4);
        // The press proves the chord arrives and does nothing else (no picker opens).
        let _ = r.ctl.borrow_mut().on_hotkey(HotkeyAction::Picker);
        binding.redraw();
        assert_eq!(row(1).state, 5);
        // A test left waiting ends when the step is left.
        tour.invoke_hotkey_test_requested(0);
        tour.invoke_next_requested();
        assert_eq!(r.ctl.borrow().hotkey_test(), None);
    });
}

// Audit round 6, row 37: Windows hands a registered chord to its owner alone, so while a field listens for a new
// shortcut Snipdeck's own are released. The recorder then hears the chord and names the shortcut that has it.

/// Starts recording in the first shortcut field of `ui`, as a screen reader or a click does.
fn record_first<C: ComponentHandle>(ui: &C) {
    let label = "Show or hide the Panel";
    let field = element(ui, label, AccessibleRole::Button);
    field.invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    assert!(
        element(ui, label, AccessibleRole::Button)
            .accessible_description()
            .is_some_and(|d| d.contains("Press the new shortcut")),
        "the field listens"
    );
}

/// Presses the shortcut of "Paste the next" in this rig, Ctrl+Shift+U.
fn press_paste_next_chord(window: &slint::Window) {
    use slint::platform::Key;
    support::chord(window, &[Key::Control, Key::Shift], "U");
    slint::platform::update_timers_and_animations();
}

#[test]
fn recording_a_shortcut_that_is_in_use_names_its_owner_instead_of_running_it() {
    on_ui_thread(|| {
        let r = rig();
        let chords = r.ctl.borrow().settings().hotkeys.clone();
        assert_eq!(
            chords.paste_next, "Ctrl+Shift+U",
            "the chord this test presses"
        );
        let _ = r.host.apply_hotkeys(&chords);
        let all = r.host.hotkeys.borrow().registered.len();
        assert!(all >= 3);
        record_first(&r.ui);
        assert_eq!(
            r.host.hotkeys.borrow().registered.len(),
            0,
            "released, so the chord reaches the field"
        );
        // One that was already on its way does nothing.
        assert_eq!(r.ctl.borrow_mut().on_hotkey(HotkeyAction::Picker), []);
        assert!(r.ctl.borrow().view().picker.is_none());

        press_paste_next_chord(r.ui.window());
        let row = r.ui.get_hotkeys().row_data(0).unwrap();
        assert!(!row.conflict.is_empty(), "the field says who has it");
        assert_eq!(
            r.ctl.borrow().settings().hotkeys.toggle_panel,
            chords.toggle_panel
        );
        assert_eq!(
            r.host.hotkeys.borrow().registered.len(),
            all,
            "all are back"
        );
        let effects = r.ctl.borrow_mut().on_hotkey(HotkeyAction::TogglePanel);
        assert!(!effects.is_empty(), "and work: {effects:?}");
    });
}

#[test]
fn every_way_out_of_a_recording_brings_the_shortcuts_back() {
    on_ui_thread(|| {
        type Leave = (&'static str, fn(&Rig));
        let ways: [Leave; 4] = [
            ("Esc", |r| {
                support::press(r.ui.window(), &support::key(slint::platform::Key::Escape));
            }),
            ("another window", |r| {
                r.ui.window()
                    .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(false));
            }),
            ("the page's Close", |r| r.ui.invoke_close_requested()),
            ("the title bar's X", |r| {
                r.ui.window()
                    .dispatch_event(slint::platform::WindowEvent::CloseRequested);
            }),
        ];
        for (name, leave) in ways {
            let r = rig();
            let chords = r.ctl.borrow().settings().hotkeys.clone();
            let _ = r.host.apply_hotkeys(&chords);
            let all = r.host.hotkeys.borrow().registered.len();
            r.ui.window()
                .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
            record_first(&r.ui);
            assert_eq!(r.host.hotkeys.borrow().registered.len(), 0, "{name}");
            leave(&r);
            slint::platform::update_timers_and_animations();
            assert_eq!(r.host.hotkeys.borrow().registered.len(), all, "{name}");
            assert!(!r.ctl.borrow().hotkey_recording(), "{name}");
        }
    });
}

#[test]
fn a_recording_leaves_paused_shortcuts_paused() {
    on_ui_thread(|| {
        let r = rig();
        let _ = r.ctl.borrow_mut().on_tray(TrayEvent::HotkeysPaused(true));
        record_first(&r.ui);
        support::press(r.ui.window(), &support::key(slint::platform::Key::Escape));
        slint::platform::update_timers_and_animations();
        assert_eq!(r.host.hotkeys.borrow().registered.len(), 0);
        assert!(r.ctl.borrow().hotkeys_paused());
    });
}

#[test]
fn leaving_the_tours_shortcut_step_while_recording_brings_the_shortcuts_back() {
    on_ui_thread(|| {
        let r = rig();
        let tour = snipdeck_ui::OnboardingWindow::new().expect("tour window");
        let host: Rc<dyn SettingsHost> = Rc::clone(&r.host) as Rc<dyn SettingsHost>;
        let _binding = Controller::bind_onboarding(&r.ctl, &tour, host);
        let chords = r.ctl.borrow().settings().hotkeys.clone();
        let _ = r.host.apply_hotkeys(&chords);
        let all = r.host.hotkeys.borrow().registered.len();
        tour.show().expect("show");
        tour.set_step(1);
        slint::platform::update_timers_and_animations();
        record_first(&tour);
        assert_eq!(r.host.hotkeys.borrow().registered.len(), 0);
        tour.invoke_next_requested();
        assert_eq!(r.host.hotkeys.borrow().registered.len(), all);
        assert!(!r.ctl.borrow().hotkey_recording());
    });
}

#[test]
fn choosing_the_tours_one_click_alternative_clears_the_failed_state() {
    use snipdeck_app::host::HotkeyFailure;
    on_ui_thread(|| {
        let r = rig();
        let tour = snipdeck_ui::OnboardingWindow::new().expect("tour window");
        let host: Rc<dyn SettingsHost> = Rc::clone(&r.host) as Rc<dyn SettingsHost>;
        let binding = Controller::bind_onboarding(&r.ctl, &tour, host);
        tour.show().expect("show");
        let row = |i: usize| tour.get_hotkeys().row_data(i).unwrap();
        r.ctl.borrow_mut().report_hotkey_problems(&[HotkeyProblem {
            action: HotkeyAction::TogglePanel,
            chord: "Ctrl+Shift+Y".into(),
            failure: HotkeyFailure::InUse,
        }]);
        binding.redraw();
        assert_eq!(row(0).state, 2, "Not working");
        let offered: Vec<String> = row(0).alternatives.iter().map(|c| c.to_string()).collect();
        assert!(!offered.is_empty());
        tour.invoke_hotkey_recorded(0, offered[0].as_str().into());
        assert_eq!(r.ctl.borrow().settings().hotkeys.toggle_panel, offered[0]);
        assert_eq!(row(0).state, 3, "the new chord is Ready, not Failed");
        assert_eq!(row(0).alternatives.row_count(), 0);
    });
}

#[test]
fn while_the_hotkeys_are_paused_nothing_is_registered_but_the_choice_is_kept() {
    on_ui_thread(|| {
        let r = rig();
        let _ = r.ctl.borrow_mut().on_tray(TrayEvent::HotkeysPaused(true));
        r.ui.invoke_hotkey_recorded(2, "Ctrl+Alt+K".into());
        assert_eq!(r.host.hotkeys.borrow().registered.len(), 0);
        assert_eq!(r.ctl.borrow().settings().hotkeys.capture, "Ctrl+Alt+K");
    });
}

#[test]
fn start_with_windows_that_cannot_be_changed_says_so_and_keeps_the_old_value() {
    on_ui_thread(|| {
        let r = rig();
        r.host.autostart_fails.set(true);
        r.ui.set_autostart(true);
        r.ui.invoke_autostart_toggled(true);
        assert!(!r.ctl.borrow().settings().autostart);
        assert!(!r.ui.get_autostart(), "the switch went back");
        assert_eq!(
            r.ui.get_toast_text(),
            "Couldn’t change the Windows startup entry"
        );
        assert_eq!(r.ui.get_toast_kind(), ToastKind::Danger);
        r.host.autostart_fails.set(false);
        r.ui.invoke_autostart_toggled(true);
        assert_eq!(r.host.autostart.get(), Some(true));
        assert!(r.ctl.borrow().settings().autostart);
    });
}

#[test]
fn start_with_windows_shows_the_real_state_when_the_entry_was_removed_outside() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        assert!(r.ui.get_autostart());
        // The user switches Snipdeck off in Task Manager's Startup tab (or the entry is gone).
        r.host.autostart.set(Some(false));
        // The entry is read when the page opens (SET-1: not on every action).
        r.binding.opened();
        assert!(
            !r.ui.get_autostart(),
            "the page reads the entry, not the stored setting"
        );
        assert!(
            r.ctl.borrow().settings().autostart,
            "the stored choice stays until the user changes it"
        );
    });
}

#[test]
fn the_window_behaviour_toggles_start_at_their_defaults_and_reach_the_host() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_panel_in_taskbar(), "off by default");
        assert!(r.ui.get_panel_hide_on_blur(), "on by default");

        r.ui.invoke_panel_in_taskbar_toggled(true);
        assert_eq!(
            r.host.taskbar.get(),
            Some(true),
            "the Panel's window is told"
        );
        assert!(r.ctl.borrow().settings().panel_in_taskbar);
        assert!(r.ui.get_panel_in_taskbar());
        r.ui.invoke_panel_in_taskbar_toggled(false);
        assert_eq!(r.host.taskbar.get(), Some(false));

        r.ui.invoke_panel_hide_on_blur_toggled(false);
        assert!(!r.ctl.borrow().settings().panel_hide_on_blur);
        assert!(!r.ui.get_panel_hide_on_blur());
    });
}

#[test]
fn days_in_the_trash_is_held_between_one_and_365_and_shown() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_trash_days(), 30);
        r.ui.invoke_trash_days_chosen(90);
        assert_eq!(r.ctl.borrow().settings().trash_days, 90);
        assert_eq!(r.ui.get_trash_days(), 90);
        r.ui.invoke_trash_days_chosen(9999);
        assert_eq!(r.ctl.borrow().settings().trash_days, 365);
        r.ui.invoke_trash_days_chosen(0);
        assert_eq!(r.ctl.borrow().settings().trash_days, 1);
    });
}

/// Perf regression: opening the page used to decode the newest backup at every bind, open and
/// redraw (two full reads per open). Each backup file is opened once; a new file is opened once more.
/// L8: each preference section has a Reset button named for it that puts that section back and no other.
#[test]
fn a_section_has_a_reset_button_that_restores_only_its_settings() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_theme_chosen(2);
        r.ui.invoke_panel_width_chosen(350);
        assert_eq!(
            r.ctl.borrow().settings().theme,
            snipdeck_app::settings::Theme::Dark
        );
        element(&r.ui, "Reset Appearance", AccessibleRole::Button)
            .invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        let s = r.ctl.borrow().settings().clone();
        assert_eq!(
            s.theme,
            snipdeck_app::settings::Theme::System,
            "Appearance is back"
        );
        assert_eq!(s.panel_width, 350, "Panel layout was not reset");
        for name in [
            "Shortcuts",
            "Panel layout",
            "Opening the Panel",
            "Privacy",
            "Programs",
            "Typing",
        ] {
            element(&r.ui, &format!("Reset {name}"), AccessibleRole::Button);
        }
        for name in ["Backups and your data", "Support"] {
            assert_eq!(
                ElementHandle::find_by_accessible_label(&r.ui, &format!("Reset {name}")).count(),
                0,
                "{name} holds data, so no Reset"
            );
        }
    });
}

/// Audit 4 M7: a section's Reset says so with an Undo that puts the old values back, in Privacy and
/// Programs as in every other section.
#[test]
fn a_reset_can_be_undone_from_its_toast() {
    on_ui_thread(|| {
        let r = rig();
        r.ctl.borrow_mut().update_settings(|s| {
            s.programs.push(snipdeck_app::settings::ProgramRule {
                exe: "x.exe".into(),
                paste: snipdeck_app::settings::ProgramPaste::Never,
                later: std::collections::BTreeMap::default(),
            });
            s.theme = snipdeck_app::settings::Theme::Dark;
        });
        r.ui.invoke_section_reset_requested(1);
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ctl.borrow().settings().theme,
            snipdeck_app::settings::Theme::System
        );
        let shown = r.ctl.borrow().view().toast.map(|t| t.message);
        assert_eq!(
            shown,
            Some(snipdeck_app::toast::ToastMessage::SettingsReset)
        );
        r.ui.invoke_toast_undo();
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ctl.borrow().settings().theme,
            snipdeck_app::settings::Theme::Dark,
            "Undo brought the old Appearance back"
        );
        assert_eq!(
            r.ctl.borrow().settings().no_paste_apps,
            ["x.exe"],
            "and left others alone"
        );
        assert!(r.ctl.borrow().view().toast.is_none(), "the toast is gone");
        // Programs (section 5) resets the never-paste names and Undo restores them.
        r.ui.invoke_section_reset_requested(5);
        assert!(r.ctl.borrow().settings().no_paste_apps.is_empty());
        r.ui.invoke_toast_undo();
        assert_eq!(r.ctl.borrow().settings().no_paste_apps, ["x.exe"]);
        // A later toast takes the reset's Undo away: its button must not undo the old reset.
        r.ui.invoke_section_reset_requested(1);
        r.ctl.borrow_mut().show_toast(snipdeck_app::toast::Toast {
            kind: snipdeck_app::toast::ToastKind::Neutral,
            message: snipdeck_app::toast::ToastMessage::UndoStopped,
        });
        r.ui.invoke_toast_undo();
        assert_eq!(
            r.ctl.borrow().settings().theme,
            snipdeck_app::settings::Theme::System,
            "a stale reset is not undone over newer state"
        );
    });
}

#[test]
fn the_page_opens_each_backup_file_once() {
    on_ui_thread(|| {
        let r = rig();
        assert!(r.ctl.borrow_mut().backup_now(r.dir.path()));
        let before = snipdeck_app::settings_binding::archive_checks();
        for _ in 0..5 {
            r.binding.opened();
        }
        assert_eq!(
            snipdeck_app::settings_binding::archive_checks() - before,
            1,
            "five opens read the one new backup once"
        );
        r.advance(120_000);
        assert!(r.ctl.borrow_mut().backup_now(r.dir.path()));
        let before = snipdeck_app::settings_binding::archive_checks();
        r.binding.opened();
        r.binding.opened();
        assert_eq!(
            snipdeck_app::settings_binding::archive_checks() - before,
            1,
            "a second backup file is read once; the first is not read again"
        );
    });
}

#[test]
fn backups_to_keep_is_what_the_prune_keeps() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_backups_keep_chosen(2);
        assert_eq!(r.ctl.borrow().settings().backups_keep, 2);
        assert_eq!(r.ui.get_backups_keep(), 2);
        // Twelve manual backups, a minute apart on the frozen clock: the daily count does not
        // touch them, the manual ones keep their own newest ten.
        for minute in 0..12 {
            r.clock
                .set(at(&format!("2026-10-17T10:{:02}:00Z", 10 + minute)));
            assert!(r.ctl.borrow_mut().backup_now(r.dir.path()));
        }
        let files = std::fs::read_dir(r.dir.path().join("backups"))
            .unwrap()
            .count();
        assert_eq!(files, snipdeck_portable::backup::MANUAL_KEPT);
        // A bigger number is held between 1 and 60.
        r.ui.invoke_backups_keep_chosen(900);
        assert_eq!(r.ctl.borrow().settings().backups_keep, 60);
    });
}

#[test]
fn every_backup_row_says_why_it_is_kept_and_the_rows_match_the_policy() {
    on_ui_thread(|| {
        let r = rig();
        let folder = r.dir.path().join("backups");
        std::fs::create_dir_all(&folder).unwrap();
        // A file for every day from 1 Sep to 16 Oct 2026 (the frozen "today" is the 17th).
        let mut day = jiff::civil::date(2026, 9, 1);
        while day <= jiff::civil::date(2026, 10, 16) {
            std::fs::write(folder.join(snipdeck_portable::backup::file_name(day)), b"x").unwrap();
            day = day.tomorrow().unwrap();
        }
        r.ui.invoke_backups_keep_chosen(3);
        let kinds: Vec<i32> = (0..r.ui.get_backups().row_count())
            .map(|i| r.ui.get_backups().row_data(i).unwrap().kind)
            .collect();
        // Nothing is shown that the policy would delete, and the newest `keep` are Daily.
        assert!(kinds.iter().all(|k| *k != 0), "{kinds:?}");
        assert_eq!(kinds.iter().filter(|k| **k == 1).count(), 3, "{kinds:?}");
        assert_eq!(&kinds[..3], &[1, 1, 1]);
        assert!(kinds.contains(&2), "a weekly copy is shown: {kinds:?}");
        assert!(kinds.contains(&3), "a monthly copy is shown: {kinds:?}");
    });
}

#[test]
fn another_librarys_backups_are_listed_marked_and_can_be_restored() {
    on_ui_thread(|| {
        // A store on a folder has a library id; the in-memory demo one has none.
        let dir = tempfile::tempdir().expect("dir");
        let store = Store::open(dir.path()).expect("store");
        let r = rig_on(store, dir, true);
        let folder = r.dir.path().join("backups");
        std::fs::create_dir_all(&folder).unwrap();
        // A backup an earlier install wrote: it carries that install's library id, not this one's.
        std::fs::write(
            folder.join("snipdeck-backup-20261010_0123456789abcdef.snipdeck"),
            b"x",
        )
        .unwrap();
        r.ui.invoke_backups_keep_chosen(3);
        let rows: Vec<i32> = (0..r.ui.get_backups().row_count())
            .map(|i| r.ui.get_backups().row_data(i).unwrap().kind)
            .collect();
        assert_eq!(rows, vec![5], "listed, marked \"from another library\"");
        assert_eq!(
            r.ui.get_last_backup_items(),
            -1,
            "it is not this library's last backup"
        );
        assert!(
            folder
                .join("snipdeck-backup-20261010_0123456789abcdef.snipdeck")
                .exists(),
            "and the retention never deletes it"
        );
    });
}

#[test]
fn the_reduce_motion_switch_turns_animation_off_in_the_page_itself() {
    on_ui_thread(|| {
        let r = rig();
        let look = r.ui.global::<snipdeck_ui::SystemLook<'_>>();
        assert!(!r.ui.get_reduce_motion());
        assert!(!look.get_reduced_motion());
        r.ui.invoke_reduce_motion_toggled(true);
        assert!(r.ctl.borrow().settings().reduce_motion);
        assert!(r.ui.get_reduce_motion());
        assert!(look.get_reduced_motion());
        r.ui.invoke_reduce_motion_toggled(false);
        assert!(!look.get_reduced_motion());
    });
}

#[test]
fn the_clipboard_clear_time_is_held_between_five_seconds_and_ten_minutes() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_clipboard_clear_secs(), 30);
        r.ui.invoke_clipboard_clear_secs_chosen(1);
        assert_eq!(r.ctl.borrow().settings().clipboard_clear_secs, 5);
        assert_eq!(r.ui.get_clipboard_clear_secs(), 5);
        r.ui.invoke_clipboard_clear_secs_chosen(99_999);
        assert_eq!(r.ctl.borrow().settings().clipboard_clear_secs, 600);
    });
}

// ---- The demo ---------------------------------------------------------------------------------

#[test]
fn the_demo_keeps_nothing_on_disk() {
    on_ui_thread(|| {
        let r = rig_on(
            demo::store(now()).unwrap(),
            tempfile::tempdir().unwrap(),
            false,
        );
        assert!(!r.ui.get_has_data_folder());
        r.ui.invoke_backup_now_requested();
        r.ui.invoke_export_requested();
        r.ui.invoke_open_data_folder_requested();
        r.ui.invoke_open_backups_folder_requested();
        r.ui.invoke_erase_confirmed("DELETE".into(), true);
        assert_eq!(r.host.opened.borrow().len(), 0);
        assert!(!r.dir.path().join("backups").exists());
        assert!(!r.dir.path().join("Documents").exists());
        assert_eq!(
            r.ctl.borrow().store().boards().unwrap().len(),
            2,
            "the demo is untouched"
        );
    });
}

// ---- Backups --------------------------------------------------------------------------------

fn titles(store: &Store, sensitive: bool) -> Vec<String> {
    let mut titles: Vec<String> = store
        .all_items()
        .unwrap()
        .into_iter()
        .filter(|i| i.sensitive == sensitive)
        .map(|i| i.title)
        .collect();
    titles.sort();
    titles
}

fn board_names(store: &Store) -> Vec<String> {
    let mut names: Vec<String> = store
        .boards()
        .unwrap()
        .iter()
        .map(|b| b.name.as_str().to_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn restoring_a_backup_round_trips_the_demo_library() {
    on_ui_thread(|| {
        // Back up the demo library.
        let a = rig_on(
            demo::store(now()).unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        assert_eq!(a.ui.get_backups().row_count(), 0);
        a.ui.invoke_backup_now_requested();
        assert_eq!(a.ui.get_toast_text(), "Backed up");
        assert_eq!(
            a.ui.get_backups().row_count(),
            1,
            "the list shows the new backup"
        );
        let row = a.ui.get_backups().row_data(0).unwrap();
        assert!(
            row.size.ends_with("KB") || row.size.ends_with(" B"),
            "{:?}",
            row.size
        );
        let boards = board_names(a.ctl.borrow().store());
        let plain = titles(a.ctl.borrow().store(), false);
        assert!(!plain.is_empty());
        assert!(boards.len() >= 2);

        // Restore it into an empty library, by the Restore button of that backup.
        let dir = a.dir;
        let b = rig_on(Store::open_in_memory().unwrap(), dir, true);
        assert_eq!(
            b.ui.get_backups().row_count(),
            1,
            "the page found the backup on disk"
        );
        assert_eq!(b.ctl.borrow().store().boards().unwrap().len(), 0);
        b.ui.invoke_backup_restore_requested(0);
        // Restore shows the preview first and writes nothing yet.
        assert!(b.ui.get_import_open());
        assert_eq!(b.ui.get_import_confirm_label(), "Restore");
        assert_eq!(usize::try_from(b.ui.get_import_items()), Ok(plain.len()));
        assert!(b.ui.get_import_boards() >= 2);
        assert_eq!(b.ui.get_import_duplicates(), 0);
        assert_eq!(b.ctl.borrow().store().boards().unwrap().len(), 0);
        assert_eq!(b.ui.get_toast_text(), "");
        b.ui.invoke_import_confirmed();
        assert!(!b.ui.get_import_open());
        assert_eq!(
            b.ui.get_toast_text(),
            format!("Restored {} items from the backup", plain.len())
        );
        assert_eq!(b.ui.get_toast_kind(), ToastKind::Success);
        assert_eq!(board_names(b.ctl.borrow().store()), boards);
        assert_eq!(titles(b.ctl.borrow().store(), false), plain);
        assert!(
            titles(b.ctl.borrow().store(), true).is_empty(),
            "sensitive items are not in a backup made without a key"
        );

        // Restoring over an intact library adds no item twice.
        b.ui.invoke_backup_restore_requested(0);
        assert!(b.ui.get_import_open());
        assert_eq!(b.ui.get_import_items(), 0);
        assert_eq!(
            usize::try_from(b.ui.get_import_duplicates()),
            Ok(plain.len())
        );
        b.ui.invoke_import_confirmed();
        assert_eq!(
            b.ui.get_toast_text(),
            "Nothing to restore: your library already has everything in that backup"
        );
        assert_eq!(titles(b.ctl.borrow().store(), false), plain);
    });
}

#[test]
fn back_up_now_writes_a_file_of_its_own_and_leaves_todays_backup_alone() {
    on_ui_thread(|| {
        let r = rig_on(
            demo::store(now()).unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        let dir = snipdeck_portable::backup::backups_dir(r.dir.path());
        r.ui.invoke_backup_now_requested();
        let files = snipdeck_portable::backup::list_backups(&dir).unwrap();
        assert_eq!(files.len(), 1);
        assert!(files[0].manual, "a file of its own, not today's daily one");
        assert!(files[0].bytes > 100, "{} bytes", files[0].bytes);
        // Today's daily backup exists (three bytes stand in for it): asking again leaves it be.
        let daily = dir.join(snipdeck_portable::backup::file_name(files[0].date));
        std::fs::write(&daily, b"old").unwrap();
        r.ui.invoke_backup_now_requested();
        assert_eq!(r.ui.get_toast_text(), "Backed up");
        assert_eq!(std::fs::read(&daily).unwrap(), b"old");
        let after = snipdeck_portable::backup::list_backups(&dir).unwrap();
        assert_eq!(
            after.len(),
            2,
            "the daily file and the manual one: {after:?}"
        );
    });
}

#[test]
fn back_up_now_makes_no_second_export_the_copy_is_the_backup_jobs_own() {
    on_ui_thread(|| {
        let r = rig();
        r.host.packaged.set(true);
        r.ui.invoke_backup_now_requested();
        // The Store build's copy is made by the backup job (`archive_jobs` tests it), so this
        // binding writes no export of its own and raises no second toast.
        assert!(!r.dir.path().join("Documents").exists());
        assert_eq!(
            snipdeck_portable::backup::list_backups(&snipdeck_portable::backup::backups_dir(
                r.dir.path()
            ))
            .unwrap()
            .len(),
            1
        );
    });
}

#[test]
fn other_builds_keep_the_backup_in_the_data_folder_only() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_backup_now_requested();
        assert!(!r.dir.path().join("Documents").exists());
    });
}

/// Blind test M5: a file that was written says so, even when the file manager cannot be opened.
#[test]
fn an_export_still_says_saved_when_the_folder_cannot_be_opened() {
    on_ui_thread(|| {
        let r = rig();
        r.host.folder_fails.set(true);
        r.ui.invoke_export_requested();
        let text = r.ui.get_toast_text().to_string();
        assert!(text.starts_with("Saved Snipdeck-library-"), "{text}");
        assert!(!text.contains("open the folder"), "{text}");
    });
}

#[test]
fn export_saves_a_new_file_in_documents_each_time_and_opens_the_folder() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_export_requested();
        let documents = r.dir.path().join("Documents");
        let files = |dir: &Path| {
            let mut names: Vec<String> = std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        let first = files(&documents);
        assert_eq!(first.len(), 1);
        assert!(first[0].starts_with("Snipdeck-library-") && first[0].ends_with(".snipdeck"));
        assert_eq!(r.ui.get_toast_text(), format!("Saved {}", first[0]));
        assert_eq!(*r.host.opened.borrow(), std::slice::from_ref(&documents));
        r.ui.invoke_export_requested();
        assert_eq!(
            files(&documents).len(),
            2,
            "never overwrites an earlier export"
        );
        r.ui.invoke_open_data_folder_requested();
        assert_eq!(r.host.opened.borrow().last().unwrap(), r.dir.path());
        r.ui.invoke_open_backups_folder_requested();
        assert_eq!(
            r.host.opened.borrow().last().unwrap(),
            &r.dir.path().join("backups")
        );
    });
}

#[test]
fn open_backups_folder_opens_the_chosen_backup_folder() {
    on_ui_thread(|| {
        let r = rig();
        let chosen = r.dir.path().join("Elsewhere");
        r.ctl
            .borrow_mut()
            .set_backup_folder(&chosen.to_string_lossy());
        r.ui.invoke_open_backups_folder_requested();
        assert_eq!(r.host.opened.borrow().last().unwrap(), &chosen);
        assert!(
            !r.dir.path().join("backups").exists(),
            "the default folder is not made"
        );
    });
}

// ---- Erase library --------------------------------------------------------------------------

/// A library on disk with the demo in it, a backup, the settings, the stale licence file an older
/// version left behind and a crash log.
fn library_on_disk(with_key: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).expect("store");
    demo::seed(&mut store, now()).unwrap();
    if with_key {
        let provider = MemoryKeyProvider::new().unwrap();
        store
            .create_key_ring(&KeyRing::new(&provider), None)
            .expect("key ring");
    }
    let r = rig_on(store, dir, true);
    std::fs::write(r.dir.path().join("licence.key"), "SNIP1.kept.kept").unwrap();
    std::fs::create_dir_all(r.dir.path().join("logs")).unwrap();
    std::fs::write(r.dir.path().join("logs").join("crash-1.txt"), "crash").unwrap();
    r.ui.invoke_backup_now_requested();
    // The settings file exists after a change.
    r.ui.invoke_close_to_tray_toggled(false);
    r.advance(500);
    assert!(r.settings_file().exists());
    assert_eq!(r.ui.get_backups().row_count(), 1);
    r
}

fn left_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn erasing_the_library_needs_exactly_the_word_delete() {
    on_ui_thread(|| {
        let r = library_on_disk(false);
        let boards = board_names(r.ctl.borrow().store());
        let before = left_in(r.dir.path());
        for typed in [
            "", "delete", "Delete", "DELETE ", " DELETE", "DELET", "yes", "DELETE\n",
        ] {
            r.ui.invoke_erase_confirmed(typed.into(), true);
            assert_eq!(
                board_names(r.ctl.borrow().store()),
                boards,
                "{typed:?} erased nothing"
            );
            assert_eq!(left_in(r.dir.path()), before, "{typed:?} deleted no file");
        }
        assert!(!r.ui.get_toast_text().contains("erased"));

        r.ui.invoke_erase_confirmed("DELETE".into(), true);
        assert_eq!(r.ui.get_toast_text(), "Your library was erased");
        assert_eq!(r.ui.get_toast_kind(), ToastKind::Success);
        // A new empty library with the starter board is running.
        assert_eq!(board_names(r.ctl.borrow().store()), ["Default"]);
        assert_eq!(r.ctl.borrow().store().all_items().unwrap().len(), 0);
        // The backups and the stale licence file went; the settings and the logs stayed.
        assert_eq!(r.ui.get_backups().row_count(), 0);
        assert!(!r.dir.path().join("backups").exists());
        assert!(r.settings_file().exists());
        assert!(
            !read_settings(r.dir.path()).settings.close_to_tray,
            "settings stay"
        );
        assert!(
            !r.dir.path().join("licence.key").exists(),
            "an old version's licence file is not the user's to keep"
        );
        assert!(r.dir.path().join("logs").join("crash-1.txt").exists());
        // And a restart finds a library that opens.
        r.ui.hide().unwrap();
        drop(r.ui);
        drop(r.binding);
        drop(r.ctl);
        let reopened = Store::open(r.dir.path()).expect("the data folder opens again");
        assert_eq!(board_names(&reopened), ["Default"]);
    });
}

#[test]
fn erasing_can_keep_the_encryption_key_or_forget_it() {
    on_ui_thread(|| {
        let keep = library_on_disk(true);
        assert!(keep.ctl.borrow().store().key_ring_exists().unwrap());
        keep.ui.invoke_erase_confirmed("DELETE".into(), false);
        assert!(
            keep.ctl.borrow().store().key_ring_exists().unwrap(),
            "the key record was carried over"
        );
        assert_eq!(keep.ctl.borrow().store().all_items().unwrap().len(), 0);
        keep.ui.hide().unwrap();
        drop(keep.ui);
        drop(keep.binding);
        drop(keep.ctl);
        assert!(
            Store::open(keep.dir.path())
                .unwrap()
                .key_ring_exists()
                .unwrap()
        );

        let forget = library_on_disk(true);
        forget.ui.invoke_erase_confirmed("DELETE".into(), true);
        assert!(!forget.ctl.borrow().store().key_ring_exists().unwrap());
    });
}

#[test]
fn the_erase_button_stays_off_until_the_word_is_typed() {
    on_ui_thread(|| {
        let r = library_on_disk(false);
        // The page scrolls, and the accessibility queries only see what is inside the window:
        // make it tall enough for the whole confirmation.
        r.ui.window()
            .set_size(slint::LogicalSize::new(640.0, 6000.0));
        assert!(!r.ui.get_erase_open());
        element(&r.ui, "Erase library\u{2026}", AccessibleRole::Button)
            .invoke_accessible_default_action();
        assert!(r.ui.get_erase_open(), "the question opens first");
        // Nothing else happened yet.
        assert_eq!(board_names(r.ctl.borrow().store()).len(), 2);

        let field = element(&r.ui, "Type DELETE to confirm", AccessibleRole::TextInput);
        let erase = element(&r.ui, "Erase everything", AccessibleRole::Button);
        assert_eq!(erase.accessible_enabled(), Some(false));
        field.set_accessible_value("delete");
        assert_eq!(
            erase.accessible_enabled(),
            Some(false),
            "lower case is not the word"
        );
        field.set_accessible_value("DELETE");
        assert_eq!(erase.accessible_enabled(), Some(true));

        // The key question is a switch that starts off.
        let forget = element(
            &r.ui,
            "Also forget the encryption key",
            AccessibleRole::Switch,
        );
        assert_eq!(forget.accessible_checked(), Some(false));

        // Cancel closes it without erasing.
        element(&r.ui, "Cancel", AccessibleRole::Button).invoke_accessible_default_action();
        assert!(!r.ui.get_erase_open());
        assert_eq!(board_names(r.ctl.borrow().store()).len(), 2);

        // Typing the word and pressing the button erases.
        element(&r.ui, "Erase library\u{2026}", AccessibleRole::Button)
            .invoke_accessible_default_action();
        element(&r.ui, "Type DELETE to confirm", AccessibleRole::TextInput)
            .set_accessible_value("DELETE");
        element(&r.ui, "Erase everything", AccessibleRole::Button)
            .invoke_accessible_default_action();
        assert_eq!(board_names(r.ctl.borrow().store()), ["Default"]);
        assert!(
            !r.ui.get_erase_open(),
            "the question closes after the erase"
        );
    });
}

#[test]
fn the_erase_word_on_the_page_is_the_one_the_host_checks() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_erase_word(), settings_binding::ERASE_WORD);
    });
}

// ---- Opening ---------------------------------------------------------------------------------

#[test]
fn the_main_windows_settings_button_opens_the_page_once_and_shows_it_again() {
    on_ui_thread(|| {
        let clock = FixedClock::new(now());
        let ctl = controller_on(demo::store(now()).unwrap(), &clock);
        let host: Rc<dyn SettingsHost> = Rc::new(FakeHost::default());
        let settings_ui = SettingsUi::new(&ctl, None, host);
        let main_ui = MainUi::new(&ctl);
        assert!(
            settings_ui.window().is_none(),
            "not created before it is asked for"
        );

        main_ui.open().unwrap();
        main_ui.window().unwrap().invoke_settings_requested();
        let page = settings_ui.window().expect("created");
        assert!(page.window().is_visible());
        assert_eq!(page.get_hotkeys().row_count(), 6);

        page.window().hide().unwrap();
        assert!(!page.window().is_visible());
        request_open();
        let again = settings_ui.window().unwrap();
        assert!(again.window().is_visible());
        assert_eq!(
            again.window().size(),
            page.window().size(),
            "the same window"
        );
        assert_eq!(again.get_hotkeys().row_count(), 6);
    });
}

/// A hidden Slint window keeps its accessibility tree, so a closed Settings page is let go of
/// and made again on the next open (blind test 1, M16).
#[test]
fn a_closed_settings_page_is_dropped_and_made_again_on_the_next_open() {
    on_ui_thread(|| {
        let clock = FixedClock::new(now());
        let ctl = controller_on(demo::store(now()).unwrap(), &clock);
        let host: Rc<dyn SettingsHost> = Rc::new(FakeHost::default());
        let settings_ui = SettingsUi::new(&ctl, None, host);
        settings_ui.open().unwrap();
        let page = settings_ui.window().expect("made");
        let weak = page.as_weak();
        page.invoke_close_requested();
        assert!(!page.window().is_visible());
        drop(page);
        slint::platform::update_timers_and_animations();
        assert!(settings_ui.window().is_none(), "Close lets go of it");
        assert!(weak.upgrade().is_none(), "the page itself is gone");

        settings_ui.open().unwrap();
        let page = settings_ui.window().expect("made again");
        assert!(page.window().is_visible());
        assert_eq!(page.get_hotkeys().row_count(), 6, "drawn afresh");
        page.window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        assert!(!page.window().is_visible(), "the X closes it");
        drop(page);
        slint::platform::update_timers_and_animations();
        assert!(settings_ui.window().is_none(), "the X lets go of it too");
    });
}

/// UX-37: the Recent empty state's "Open Settings" lands on the Privacy section, where the Recent switch is.
#[test]
fn the_recent_empty_states_link_opens_settings_at_the_privacy_section() {
    on_ui_thread(|| {
        let clock = FixedClock::new(now());
        let ctl = controller_on(demo::store(now()).unwrap(), &clock);
        let host: Rc<dyn SettingsHost> = Rc::new(FakeHost::default());
        let settings_ui = SettingsUi::new(&ctl, None, host);
        let main_ui = MainUi::new(&ctl);
        main_ui.open().unwrap();
        main_ui
            .window()
            .unwrap()
            .invoke_privacy_settings_requested();
        let page = settings_ui.window().expect("created");
        assert!(page.window().is_visible());
        let filter = page.global::<SettingsFilter<'_>>();
        assert_eq!(filter.get_jump_target(), settings_binding::SECTION_PRIVACY);
        assert_eq!(filter.get_jump_seq(), 1);
        assert_eq!(filter.get_query().as_str(), "");
    });
}

/// Round 7, M7: the section's switch is on screen once the page has settled, not scrolled past.
#[test]
fn the_recent_empty_states_link_shows_the_switch_it_names() {
    on_ui_thread(|| {
        let clock = FixedClock::new(now());
        let ctl = controller_on(demo::store(now()).unwrap(), &clock);
        let host: Rc<dyn SettingsHost> = Rc::new(FakeHost::default());
        let settings_ui = SettingsUi::new(&ctl, None, host);
        let main_ui = MainUi::new(&ctl);
        main_ui.open().unwrap();
        main_ui
            .window()
            .unwrap()
            .invoke_privacy_settings_requested();
        let page = settings_ui.window().expect("created");
        page.window()
            .set_size(slint::LogicalSize::new(640.0, 600.0));
        for _ in 0..20 {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
        }
        let switch = ElementHandle::find_by_accessible_label(&page, "Keep what you copy in Recent")
            .find(|e| e.accessible_role() == Some(AccessibleRole::Switch))
            .expect("the switch");
        let y = switch.absolute_position().y;
        assert!(y >= 0.0 && y + switch.size().height <= 600.0, "at {y}");
    });
}

// ---- Import ---------------------------------------------------------------------------------

#[test]
fn import_shows_a_preview_first_and_writes_only_when_confirmed() {
    on_ui_thread(|| {
        let r = rig_on(
            Store::open_in_memory().unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        let folder = r.dir.path().join("notes");
        std::fs::create_dir_all(&folder).unwrap();
        for i in 0..3 {
            std::fs::write(folder.join(format!("n{i}.txt")), format!("note {i}")).unwrap();
        }
        std::fs::write(folder.join("empty.txt"), "").unwrap();

        // Cancelling the dialog does nothing.
        r.ui.invoke_import_source_chosen(3);
        assert!(!r.ui.get_import_open());

        *r.host.import_pick.borrow_mut() = Some(folder.clone());
        r.ui.invoke_import_source_chosen(3);
        assert!(r.ui.get_import_open());
        assert_eq!(r.ui.get_import_title(), "Import from notes");
        assert_eq!(r.ui.get_import_confirm_label(), "Import");
        assert_eq!(r.ui.get_import_items(), 3);
        assert_eq!(r.ui.get_import_lists(), 1);
        assert_eq!(r.ui.get_import_problem(), "");
        assert!(
            r.ui.get_import_warnings().row_count() >= 1,
            "the empty file is listed as not imported"
        );
        assert_eq!(r.ctl.borrow().store().all_items().unwrap().len(), 0);

        // Cancel closes it and still writes nothing.
        r.ui.invoke_import_cancelled();
        assert!(!r.ui.get_import_open());
        assert_eq!(r.ctl.borrow().store().all_items().unwrap().len(), 0);

        *r.host.import_pick.borrow_mut() = Some(folder);
        r.ui.invoke_import_source_chosen(3);
        r.ui.invoke_import_confirmed();
        assert!(!r.ui.get_import_open());
        assert_eq!(r.ctl.borrow().store().all_items().unwrap().len(), 3);
        assert_eq!(r.ui.get_toast_text(), "Imported 3 items");
    });
}

#[test]
fn a_file_that_cannot_be_imported_shows_a_problem_and_nothing_to_confirm() {
    on_ui_thread(|| {
        let r = rig_on(
            Store::open_in_memory().unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        let junk = r.dir.path().join("junk.db");
        std::fs::write(&junk, b"not a Ditto file").unwrap();
        *r.host.import_pick.borrow_mut() = Some(junk);
        r.ui.invoke_import_source_chosen(1);
        assert!(r.ui.get_import_open());
        assert_eq!(r.ui.get_import_problem(), "That isn’t a Ditto file.");
        // Confirming a problem writes nothing.
        r.ui.invoke_import_confirmed();
        assert!(!r.ui.get_import_open());
        assert_eq!(r.ctl.borrow().store().all_items().unwrap().len(), 0);
        assert_eq!(r.ui.get_toast_text(), "");
    });
}

// ---- Import wording and dialogs ---------------------------------------------------------------

/// Every warning the importers can raise, one of each variant. The `match` makes a new variant a
/// compile error here until it is listed (and so given a sentence).
fn every_warning() -> Vec<snipdeck_portable::Warning> {
    use snipdeck_portable::{Note as N, Warning as W};
    let name = || "Notes.txt".to_owned();
    let all = vec![
        W::NewerMinorVersion {
            found: "1.9".into(),
        },
        W::UnknownEntries { count: 2 },
        W::OtherFiles { count: 2 },
        W::UnreferencedAssets { count: 1 },
        W::SensitiveNeedKey { count: 3 },
        W::CannotDecrypt {
            title: "Bank PIN".into(),
        },
        W::SensitiveOmittedByExport { count: 4 },
        W::SkippedByExport { count: 2 },
        W::LossyText { name: name() },
        W::WindowsText { name: name() },
        W::TooLarge {
            name: name(),
            size: 6_000_000,
        },
        W::Empty { name: name() },
        W::Unreadable {
            name: name(),
            reason: "os error 5".into(),
        },
        W::SymlinkSkipped { name: name() },
        W::NonTextSkipped { count: 7 },
        W::DeeperFoldersSkipped { count: 2 },
        W::Truncated {
            reason: "too many entries".into(),
        },
        W::Note(N::TriggerTaken {
            title: "Sig".into(),
            trigger: ";sig".into(),
        }),
    ];
    for w in &all {
        match w {
            W::NewerMinorVersion { .. }
            | W::UnknownEntries { .. }
            | W::OtherFiles { .. }
            | W::UnreferencedAssets { .. }
            | W::SensitiveNeedKey { .. }
            | W::CannotDecrypt { .. }
            | W::SensitiveOmittedByExport { .. }
            | W::SkippedByExport { .. }
            | W::LossyText { .. }
            | W::WindowsText { .. }
            | W::TooLarge { .. }
            | W::Empty { .. }
            | W::Unreadable { .. }
            | W::SymlinkSkipped { .. }
            | W::NonTextSkipped { .. }
            | W::DeeperFoldersSkipped { .. }
            | W::Truncated { .. }
            | W::Note(_) => {}
        }
    }
    all
}

/// Every importer note, one of each variant (the `match` makes a new one a compile error here).
#[expect(clippy::too_many_lines, reason = "one value for each note")]
fn every_note() -> Vec<snipdeck_portable::Note> {
    use snipdeck_portable::Note as N;
    let s = |t: &str| t.to_owned();
    let all = vec![
        N::UnmappedVariables {
            label: s("Alpha"),
            tokens: s("{#x}"),
        },
        N::UnmappedEspansoVariables {
            label: s("Alpha"),
            tokens: s("{{x}}"),
        },
        N::VariablesDoNotFit { label: s("Alpha") },
        N::TriggerOnlyOne {
            label: s("Alpha"),
            triggers: s("b, c"),
        },
        N::SwitchedOff { label: s("Alpha") },
        N::DateShift { what: s("Beta8") },
        N::DateLanguage {
            what: s("Beta9"),
            locale: s("ja-JP"),
        },
        N::AppFilter {
            what: s("Beta0"),
            apps: s("slack.exe"),
        },
        N::LooseMatching { label: s("Beta0") },
        N::CaseStyle { what: s("Beta0") },
        N::TriggerBadShape {
            label: s("Alpha"),
            triggers: s("b c"),
        },
        N::DisabledFile { name: s("_x.yml") },
        N::NotAMatch { what: s("Beta1") },
        N::RegexTriggerOnly { what: s("Beta2") },
        N::NoTrigger { what: s("Beta3") },
        N::MarkupKept { what: s("Beta4") },
        N::NoText { what: s("Beta5") },
        N::DateFormat {
            what: s("Beta6"),
            format: s("%Q"),
        },
        N::FormField {
            what: s("Beta7"),
            name: s("f"),
        },
        N::ColumnsCut { file: s("a.csv") },
        N::TriggerTooShort {
            title: s("Sig"),
            trigger: s("s"),
        },
        N::TriggerTaken {
            title: s("Sig"),
            trigger: s(";sig"),
        },
        N::TriggerOverlap {
            title: s("Sig"),
            trigger: s(";s"),
            others: s(";sig"),
        },
        N::ListNamesCut { count: 2 },
        N::TitleCut {
            count: 2,
            title_chars: 200,
            source_chars: 100,
        },
        N::FirstRowImported { file: s("a.csv") },
        N::UnclosedQuote {
            file: s("a.csv"),
            row: 3,
        },
        N::GroupsFolded {
            count: 2,
            list: s("Imported"),
        },
        N::TriggerOnSensitive {
            item: s("Bank PIN"),
            trigger: s(";pin"),
        },
        N::ClipsUnreadable { count: 4 },
        N::SecretsLeftOut { count: 5 },
    ];
    for n in &all {
        match n {
            N::UnmappedVariables { .. }
            | N::UnmappedEspansoVariables { .. }
            | N::VariablesDoNotFit { .. }
            | N::TriggerOnlyOne { .. }
            | N::SwitchedOff { .. }
            | N::DateShift { .. }
            | N::DateLanguage { .. }
            | N::AppFilter { .. }
            | N::LooseMatching { .. }
            | N::CaseStyle { .. }
            | N::TriggerBadShape { .. }
            | N::DisabledFile { .. }
            | N::NotAMatch { .. }
            | N::RegexTriggerOnly { .. }
            | N::NoTrigger { .. }
            | N::MarkupKept { .. }
            | N::NoText { .. }
            | N::DateFormat { .. }
            | N::FormField { .. }
            | N::ColumnsCut { .. }
            | N::TriggerTooShort { .. }
            | N::TriggerTaken { .. }
            | N::TriggerOverlap { .. }
            | N::TitleCut { .. }
            | N::ListNamesCut { .. }
            | N::FirstRowImported { .. }
            | N::UnclosedQuote { .. }
            | N::GroupsFolded { .. }
            | N::TriggerOnSensitive { .. }
            | N::ClipsUnreadable { .. }
            | N::SecretsLeftOut { .. } => {}
        }
    }
    all
}

/// The values a note shows, which every language must carry in its sentence.
fn note_args(n: &snipdeck_portable::Note) -> Vec<String> {
    use snipdeck_portable::Note as N;
    let v = |xs: &[&str]| xs.iter().map(|x| (*x).to_owned()).collect();
    match n {
        N::UnmappedVariables { label, tokens } | N::UnmappedEspansoVariables { label, tokens } => {
            v(&[label, tokens])
        }
        N::VariablesDoNotFit { label } | N::SwitchedOff { label } | N::LooseMatching { label } => {
            v(&[label])
        }
        N::DateLanguage { what, locale } => v(&[what, locale]),
        N::AppFilter { what, apps } => v(&[what, apps]),
        N::TriggerOnlyOne { label, triggers } | N::TriggerBadShape { label, triggers } => {
            v(&[label, triggers])
        }
        N::DisabledFile { name } => v(&[name]),
        N::NotAMatch { what }
        | N::RegexTriggerOnly { what }
        | N::NoTrigger { what }
        | N::MarkupKept { what }
        | N::NoText { what }
        | N::DateShift { what }
        | N::CaseStyle { what } => v(&[what]),
        N::DateFormat { what, format } => v(&[what, format]),
        N::FormField { what, name } => v(&[what, name]),
        N::ColumnsCut { file } | N::FirstRowImported { file } => v(&[file]),
        N::UnclosedQuote { file, row } => vec![file.clone(), row.to_string()],
        N::GroupsFolded { count, list } => vec![count.to_string(), list.clone()],
        N::TriggerOnSensitive { item, trigger } => v(&[item, trigger]),
        N::ClipsUnreadable { count } | N::SecretsLeftOut { count } | N::ListNamesCut { count } => {
            vec![count.to_string()]
        }
        N::TriggerTooShort { title, trigger } | N::TriggerTaken { title, trigger } => {
            v(&[title, trigger])
        }
        N::TriggerOverlap {
            title,
            trigger,
            others,
        } => v(&[title, trigger, others]),
        N::TitleCut {
            count,
            title_chars,
            source_chars,
        } => {
            vec![
                count.to_string(),
                title_chars.to_string(),
                source_chars.to_string(),
            ]
        }
    }
}

const LOCALES: [&str; 6] = ["de", "es", "fr", "pt-BR", "ja", "zh-Hans"];

#[test]
fn every_importer_note_is_translated_and_keeps_its_values_in_every_language() {
    on_ui_thread(|| {
        let r = rig();
        let text = |n: &snipdeck_portable::Note| {
            snipdeck_app::wording::import_warning_text(
                &r.ui,
                &snipdeck_portable::Warning::Note(n.clone()),
            )
        };
        let english: Vec<String> = every_note().iter().map(&text).collect();
        for locale in LOCALES {
            slint::select_bundled_translation(locale).expect("bundled");
            for (n, en) in every_note().iter().zip(&english) {
                let t = text(n);
                assert!(
                    !t.contains('`') && t.chars().count() > 5,
                    "{locale} {n:?}: {t}"
                );
                assert_ne!(&t, en, "{locale}: {n:?} is not translated");
                for arg in note_args(n) {
                    assert!(t.contains(&arg), "{locale}: {n:?} lost {arg:?}: {t}");
                }
            }
        }
        slint::select_bundled_translation("").expect("back to the source language");
    });
}

#[test]
fn note_labels_are_translated_too() {
    use snipdeck_portable::{Note as N, Warning as W};
    on_ui_thread(|| {
        let r = rig();
        let text = |what: &str| {
            let n = N::NoTrigger {
                what: what.to_owned(),
            };
            snipdeck_app::wording::import_warning_text(&r.ui, &W::Note(n))
        };
        assert!(text("base.yml, match 3").contains("base.yml, match 3"));
        assert!(text("Ditto clip 7").contains("Clip 7"));
        slint::select_bundled_translation("de").expect("de is bundled");
        let (matched, clip) = (text("base.yml, match 3"), text("Ditto clip 7"));
        slint::select_bundled_translation("").expect("back to the source language");
        assert!(matched.contains("base.yml, Textbaustein 3"), "{matched}");
        assert!(
            !matched.contains("match") && !clip.contains("Ditto clip"),
            "{matched} {clip}"
        );
        assert!(clip.contains("Clip 7") || clip.contains('7'), "{clip}");
    });
}

#[test]
fn every_import_warning_reads_as_a_plain_sentence() {
    on_ui_thread(|| {
        let r = rig();
        for warning in every_warning() {
            let text = snipdeck_app::wording::import_warning_text(&r.ui, &warning);
            assert!(!text.trim().is_empty(), "{warning:?} has no text");
            assert!(!text.contains('`'), "{warning:?} shows a backtick: {text}");
            assert!(
                text.chars().next().is_some_and(char::is_uppercase)
                    || text.starts_with(char::is_numeric),
                "{warning:?} should start like a sentence: {text}"
            );
        }
        // The file or item is named by an argument.
        let w = snipdeck_portable::Warning::Empty {
            name: "notes.txt".into(),
        };
        assert_eq!(
            snipdeck_app::wording::import_warning_text(&r.ui, &w),
            "notes.txt is empty and was skipped."
        );
    });
}

#[test]
fn the_importers_internal_labels_become_clip_numbers() {
    on_ui_thread(|| {
        let r = rig();
        for label in ["entry 3", "Ditto clip 3"] {
            let w = snipdeck_portable::Warning::Empty { name: label.into() };
            assert_eq!(
                snipdeck_app::wording::import_warning_text(&r.ui, &w),
                "Clip 3 is empty and was skipped."
            );
        }
    });
}

#[test]
fn a_ditto_preview_lists_its_warnings_in_plain_sentences() {
    on_ui_thread(|| {
        let r = rig_on(
            Store::open_in_memory().unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        let db = r.dir.path().join("Ditto.db");
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE Main(lID INTEGER PRIMARY KEY AUTOINCREMENT, lDate INTEGER, mText TEXT,
                lShortCut INTEGER, lDontAutoDelete INTEGER, CRC INTEGER, bIsGroup INTEGER,
                lParentID INTEGER, QuickPasteText TEXT, clipOrder REAL, clipGroupOrder REAL,
                globalShortCut INTEGER, lastPasteDate INTEGER, stickyClipOrder REAL,
                stickyClipGroupOrder REAL, MoveToGroupShortCut INTEGER, GlobalMoveToGroupShortCut INTEGER);
             CREATE TABLE Data(lID INTEGER PRIMARY KEY AUTOINCREMENT, lParentID INTEGER,
                strClipBoardFormat TEXT, ooData BLOB);
             CREATE TABLE Types(lID INTEGER PRIMARY KEY AUTOINCREMENT, TypeText TEXT);
             INSERT INTO Main (lID, lDate, mText, bIsGroup, lParentID) VALUES (1, 1700000000, 'hello', 0, -1);
             INSERT INTO Main (lID, lDate, mText, bIsGroup, lParentID) VALUES (2, 1700000100, '', 0, -1);
             INSERT INTO Data (lParentID, strClipBoardFormat, ooData) VALUES (2, 'CF_DIB', x'01020304');",
        )
        .unwrap();
        drop(conn);
        *r.host.import_pick.borrow_mut() = Some(db);
        r.ui.invoke_import_source_chosen(1);
        assert!(r.ui.get_import_open());
        let lines: Vec<String> =
            r.ui.get_import_warnings()
                .iter()
                .map(|l| l.to_string())
                .collect();
        assert_eq!(
            lines,
            ["1 item that is not text (a picture or file) was skipped."]
        );
    });
}

#[test]
fn the_preview_titles_come_from_the_page() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.set_import_name("2026-10-17".into());
        r.ui.set_import_restore(true);
        assert_eq!(r.ui.get_import_title(), "Restore the backup of 2026-10-17");
        assert_eq!(r.ui.get_import_confirm_label(), "Restore");
        r.ui.set_import_restore(false);
        assert_eq!(r.ui.get_import_title(), "Import from 2026-10-17");
        assert_eq!(r.ui.get_import_confirm_label(), "Import");
    });
}

/// Hub review of 51c8e0e3: the preview says that items the library cannot read come back.
#[test]
fn the_restore_preview_says_how_many_unreadable_items_come_back() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.set_import_open(true);
        r.ui.set_import_restore(true);
        r.ui.set_import_brought_back(2);
        slint::platform::update_timers_and_animations();
        let line = "2 items in this library can’t be read and will be brought back as new items; \
                    the old ones stay where they are.";
        let row = element(&r.ui, line, AccessibleRole::Text);
        assert!(row.size().height > 0.0, "drawn");
    });
}

/// A restore that only repairs damaged files says so, and can be confirmed.
#[test]
fn the_restore_preview_says_how_many_damaged_files_it_repairs() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.set_import_open(true);
        r.ui.set_import_restore(true);
        r.ui.set_import_mended(2);
        slint::platform::update_timers_and_animations();
        let line = "The files of 2 items in this library are damaged or missing and will be \
                    repaired from the backup.";
        let row = element(&r.ui, line, AccessibleRole::Text);
        assert!(row.size().height > 0.0, "drawn");
        let confirm = element(&r.ui, "Restore", AccessibleRole::Button);
        assert_eq!(confirm.accessible_enabled(), Some(true));
    });
}

#[test]
fn each_import_choice_asks_for_its_own_dialog() {
    use snipdeck_app::controller::ImportKind;
    use snipdeck_platform::file_dialog::PickKind;
    for (kind, dialog) in [
        (ImportKind::Snipdeck, PickKind::Snipdeck),
        (ImportKind::Ditto, PickKind::Ditto),
        (ImportKind::CopyQ, PickKind::CopyQ),
        (ImportKind::Folder, PickKind::Folder),
        (ImportKind::Espanso, PickKind::Folder),
        (ImportKind::Beeftext, PickKind::Beeftext),
        (ImportKind::TextExpander, PickKind::Csv),
        (ImportKind::PhraseExpress, PickKind::Csv),
    ] {
        assert_eq!(settings_binding::pick_kind(kind, false), dialog);
    }
    assert_eq!(
        settings_binding::pick_kind(ImportKind::Espanso, true),
        PickKind::Yaml,
        "the single-file Espanso choice offers .yml files"
    );
}

#[test]
fn import_choices_list_nine_sources() {
    on_ui_thread(|| {
        let r = rig_on(
            Store::open_in_memory().unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        r.ui.window()
            .set_size(slint::LogicalSize::new(640.0, 6000.0));
        element(
            &r.ui,
            "Import into your library, see a preview first",
            AccessibleRole::Button,
        )
        .invoke_accessible_default_action();
        for name in [
            ".snipdeck file",
            "Ditto",
            "CopyQ export",
            "Folder of .txt and .md files",
            "Espanso (folder)",
            "Espanso (single .yml file)",
            "Beeftext export",
            "TextExpander export (CSV)",
            "PhraseExpress export (CSV)",
        ] {
            element(
                &r.ui,
                &format!("Import from: {name}"),
                AccessibleRole::Button,
            );
        }
    });
}

#[test]
fn each_new_choice_previews_its_own_source_and_a_wrong_file_is_a_problem() {
    on_ui_thread(|| {
        let r = rig_on(
            Store::open_in_memory().unwrap(),
            tempfile::tempdir().unwrap(),
            false,
        );
        let junk = r.dir.path().join("junk.json");
        std::fs::write(&junk, b"definitely not an export").unwrap();
        // A Beeftext file that is not an export is "not this kind"; a CSV that is missing
        // cannot be opened (a CSV with odd rows is read leniently, with warnings).
        *r.host.import_pick.borrow_mut() = Some(junk.clone());
        r.ui.invoke_import_source_chosen(6);
        assert!(r.ui.get_import_open());
        assert_eq!(r.ui.get_import_problem(), "That isn’t a Beeftext export.");
        r.ui.invoke_import_confirmed();
        for choice in [7, 8] {
            *r.host.import_pick.borrow_mut() = Some(r.dir.path().join("missing.csv"));
            r.ui.invoke_import_source_chosen(choice);
            assert!(r.ui.get_import_open(), "choice {choice}");
            assert_eq!(
                r.ui.get_import_problem(),
                "Snipdeck couldn’t open that. Check that it still exists.",
                "choice {choice}"
            );
            r.ui.invoke_import_confirmed();
        }
        // Espanso: a folder with one match file previews its snippet.
        let folder = r.dir.path().join("espanso");
        std::fs::create_dir_all(folder.join("match")).unwrap();
        std::fs::write(
            folder.join("match/base.yml"),
            "matches:\n  - trigger: \":hi\"\n    replace: \"Hello there\"\n",
        )
        .unwrap();
        *r.host.import_pick.borrow_mut() = Some(folder);
        r.ui.invoke_import_source_chosen(5);
        assert!(r.ui.get_import_open());
        assert_eq!(r.ui.get_import_problem(), "");
        assert_eq!(r.ui.get_import_title(), "Import from espanso");
        r.ui.invoke_import_confirmed();
        // The single-file choice (9) asks for one file, and a lone .yml previews like a folder.
        let file = r.dir.path().join("one.yml");
        std::fs::write(
            &file,
            "matches:\n  - trigger: \":bye\"\n    replace: \"Goodbye\"\n",
        )
        .unwrap();
        *r.host.import_pick.borrow_mut() = Some(file);
        r.host.import_asked.borrow_mut().clear();
        r.ui.invoke_import_source_chosen(9);
        assert_eq!(
            *r.host.import_asked.borrow(),
            [(snipdeck_app::controller::ImportKind::Espanso, true)]
        );
        assert!(r.ui.get_import_open());
        assert_eq!(r.ui.get_import_problem(), "");
    });
}

#[test]
fn the_recent_inbox_is_off_for_a_new_install_can_be_switched_on_and_its_clear_button_empties_it() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_recent_history(), "off until the user says Yes");
        assert!(r.ctl.borrow().recent_question_due(), "and not yet asked");
        r.ctl.borrow_mut().set_key_provider(Box::new(
            snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
        ));
        r.ui.invoke_recent_history_toggled(false);
        assert!(!r.ctl.borrow().settings().recent_history);
        assert!(
            !r.ctl.borrow().recent_question_due(),
            "the switch answers it"
        );
        r.ui.invoke_recent_history_toggled(true);
        assert!(r.ctl.borrow().settings().recent_history);
        r.ctl
            .borrow_mut()
            .on_clipboard_change(&snipdeck_app::recent::ClipboardObservation {
                text: Some("copied".into()),
                source_app: Some("notepad.exe".into()),
                ..Default::default()
            });
        assert_eq!(r.ctl.borrow().recent_entries().len(), 1);
        r.ui.invoke_recent_history_cleared();
        assert_eq!(r.ctl.borrow().recent_entries().len(), 0);
    });
}

#[test]
fn the_clear_recent_button_asks_first_and_cancel_clears_nothing() {
    on_ui_thread(|| {
        let r = rig();
        let cleared = std::rc::Rc::new(std::cell::Cell::new(0_u32));
        let seen = std::rc::Rc::clone(&cleared);
        // The window's own handler is replaced: only the click path is under test.
        r.ui.on_recent_history_cleared(move || seen.set(seen.get() + 1));
        element(&r.ui, "Clear Recent", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(cleared.get(), 0, "one click asks, it does not clear");
        element(&r.ui, "Cancel", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(cleared.get(), 0, "Cancel clears nothing");
        element(&r.ui, "Clear Recent", AccessibleRole::Button).invoke_accessible_default_action();
        element(&r.ui, "Clear Recent", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(cleared.get(), 1, "the second button clears");
    });
}

#[test]
fn clearing_recent_emoji_and_colours_asks_first_then_clears_and_says_so() {
    on_ui_thread(|| {
        let r = rig();
        r.ctl.borrow_mut().update_settings(|s| {
            s.colours_recent = vec![snipdeck_colour::RecentColour {
                hex: "#3a7bd5".into(),
                used_at: 1,
            }];
        });
        element(
            &r.ui,
            "Clear recent emoji and colours",
            AccessibleRole::Button,
        )
        .invoke_accessible_default_action();
        assert_eq!(
            r.ctl.borrow().settings().colours_recent.len(),
            1,
            "asked first"
        );
        element(&r.ui, "Cancel", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(r.ctl.borrow().settings().colours_recent.len(), 1, "kept");
        element(
            &r.ui,
            "Clear recent emoji and colours",
            AccessibleRole::Button,
        )
        .invoke_accessible_default_action();
        element(&r.ui, "Clear emoji and colours", AccessibleRole::Button)
            .invoke_accessible_default_action();
        assert!(r.ctl.borrow().settings().colours_recent.is_empty());
        assert_eq!(
            r.ui.get_toast_text(),
            "Recently used emoji and colours cleared"
        );
    });
}

// ---- Master password (SPEC 5.7, V1-PLAN C3) ----------------------------------------------------

fn password() -> &'static str {
    support::pw("main")
}

/// A page over the demo library with a machine that can protect a key, with a cheap
/// Argon2id so each set or unlock takes milliseconds.
fn master_rig() -> Rig {
    master_rig_on(demo::store(now()).expect("demo"))
}

fn master_rig_on(store: Store) -> Rig {
    let r = rig_on(store, tempfile::tempdir().expect("dir"), true);
    {
        let mut ctl = r.ctl.borrow_mut();
        ctl.set_key_provider(Box::new(MemoryKeyProvider::new().expect("provider")));
        ctl.set_kdf_params(
            snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("params"),
        );
    }
    r.binding.redraw();
    slint::platform::update_timers_and_animations();
    r
}

/// The Privacy section's row.
fn master_row(r: &Rig) -> ElementHandle {
    ElementHandle::find_by_accessible_label(&r.ui, "Master password")
        .find(|e| e.accessible_role() == Some(AccessibleRole::Groupbox))
        .expect("the master password row")
}

fn click(r: &Rig, label: &str) {
    element(&r.ui, label, AccessibleRole::Button).invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

fn type_in(r: &Rig, label: &str, text: &str) {
    element(&r.ui, label, AccessibleRole::TextInput).set_accessible_value(text);
}

fn texts(r: &Rig, text: &str) -> usize {
    ElementHandle::find_by_accessible_label(&r.ui, text)
        .filter(|e| e.accessible_role() == Some(AccessibleRole::Text))
        .count()
}

/// Owner report 2026-12-08: "I havent been asked for a password". Setting the password leaves this
/// session unlocked; the row says so in plain words and offers "Lock now".
#[test]
fn the_privacy_row_says_the_items_are_unlocked_and_lock_now_locks_them() {
    on_ui_thread(|| {
        let r = master_rig();
        r.ctl
            .borrow_mut()
            .set_master_password(password(), password())
            .expect("set");
        r.binding.redraw();
        assert!(!r.ctl.borrow().library_locked(), "set leaves it unlocked");
        assert_eq!(
            master_row(&r).accessible_description().as_deref(),
            Some(
                "Sensitive items are unlocked now. They lock after 15 minutes without use, when you \
                 lock Windows or restart Snipdeck. Then they ask for your password or Windows Hello."
            )
        );
        click(&r, "Lock now");
        assert!(r.ctl.borrow().library_locked());
        r.binding.redraw();
        assert_eq!(
            master_row(&r).accessible_description().as_deref(),
            Some(
                "Sensitive items are locked. Using, showing or editing one asks for your password or \
                 Windows Hello."
            )
        );
        assert!(
            ElementHandle::find_by_accessible_label(&r.ui, "Lock now")
                .next()
                .is_none(),
            "nothing to lock"
        );
    });
}

#[test]
fn a_machine_without_key_protection_says_so_and_offers_nothing() {
    on_ui_thread(|| {
        let r = rig_on(
            demo::store(now()).expect("demo"),
            tempfile::tempdir().expect("dir"),
            true,
        );
        let note = master_row(&r)
            .accessible_description()
            .expect("a description");
        assert!(note.contains("can’t protect a key"), "{note}");
        assert_eq!(
            element(&r.ui, "Set password\u{2026}", AccessibleRole::Button).accessible_enabled(),
            Some(false)
        );
    });
}

#[test]
fn a_key_record_that_cannot_be_read_offers_no_password_and_says_why() {
    on_ui_thread(|| {
        let r = master_rig();
        let provider = SharedProvider::new();
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_key_provider(Box::new(provider.clone()));
            ctl.set_master_password(password(), password())
                .expect("set");
            provider.fail_unwraps_after(Some(0));
            ctl.unlock_library();
            assert_eq!(ctl.master_password_state(), MasterState::KeyUnavailable);
        }
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        let note = master_row(&r)
            .accessible_description()
            .expect("a description");
        assert!(note.contains("couldn’t read your encryption key"), "{note}");
        assert_eq!(
            element(&r.ui, "Set password\u{2026}", AccessibleRole::Button).accessible_enabled(),
            Some(false),
            "not offered over a record that may hold a password"
        );
    });
}

#[test]
fn a_master_password_is_set_through_the_form() {
    on_ui_thread(|| {
        let r = master_rig();
        click(&r, "Set password\u{2026}");
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Set);

        // The form says what forgetting costs, in words, before asking for anything, and a screen
        // reader gets it as the group's description.
        let form = element(&r.ui, "Set master password", AccessibleRole::Groupbox);
        let warning = form.accessible_description().expect("a description");
        assert!(warning.contains("can never be opened again"), "{warning}");
        assert!(warning.contains("keeps no recovery key"), "{warning}");

        // A short one, then two that differ: each says which problem in words and nothing is set.
        type_in(&r, "New password", "short");
        type_in(&r, "Repeat the new password", "short");
        click(&r, "Set password");
        assert_eq!(texts(&r, "Use at least 8 characters."), 1);
        assert_eq!(r.ctl.borrow().master_password_state(), MasterState::NotSet);
        type_in(&r, "New password", password());
        type_in(&r, "Repeat the new password", support::pw("second"));
        click(&r, "Set password");
        assert_eq!(texts(&r, "The two passwords are not the same."), 1);
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Set);

        // The strength hint is words that follow the typing.
        assert_eq!(texts(&r, "Strength: strong"), 1, "a 16 character phrase");
        type_in(&r, "New password", "short");
        assert_eq!(texts(&r, "Strength: weak"), 1);
        type_in(&r, "New password", password());

        type_in(&r, "Repeat the new password", password());
        click(&r, "Set password");
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Closed);
        assert_eq!(r.ui.get_master_state(), 2, "the row now shows it is on");
        assert_eq!(r.ctl.borrow().master_password_state(), MasterState::Set);
        assert!(
            r.ui.get_toast_text().contains("Master password set"),
            "{}",
            r.ui.get_toast_text()
        );
        element(&r.ui, "Change\u{2026}", AccessibleRole::Button);
        element(&r.ui, "Remove\u{2026}", AccessibleRole::Button);
    });
}

#[test]
fn while_the_password_is_saved_the_form_says_so_and_waits() {
    on_ui_thread(|| {
        let r = master_rig();
        let held = support::Deferred::default();
        let _inline_again = held.install();
        click(&r, "Set password\u{2026}");
        type_in(&r, "New password", password());
        type_in(&r, "Repeat the new password", password());
        click(&r, "Set password");
        assert_eq!(held.held(), 1, "the work was handed off");
        assert!(r.ui.get_master_busy());
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Set);
        assert_eq!(r.ctl.borrow().master_password_state(), MasterState::NotSet);

        let status = element(&r.ui, "Saving\u{2026}", AccessibleRole::Text);
        assert_eq!(
            status.accessible_live_region(),
            Some(i_slint_backend_testing::AccessibleLiveness::Polite)
        );
        let submit = ElementHandle::find_by_accessible_label(&r.ui, "Set password")
            .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
            .expect("the submit button");
        assert_eq!(submit.accessible_enabled(), Some(false));
        assert_eq!(
            element(&r.ui, "Cancel", AccessibleRole::Button).accessible_enabled(),
            Some(false)
        );
        click(&r, "Set password");
        assert_eq!(held.held(), 1, "a second press starts nothing");
        for label in ["New password", "Repeat the new password"] {
            assert_eq!(
                element(&r.ui, label, AccessibleRole::TextInput).accessible_read_only(),
                Some(true),
                "{label} cannot be edited while the key is worked out"
            );
        }

        held.release();
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_master_busy());
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Closed);
        assert_eq!(r.ctl.borrow().master_password_state(), MasterState::Set);
    });
}

/// The form names a damaged sensitive item that keeps the password from being changed, and stays
/// open with everything typed.
#[test]
fn a_lock_wipes_the_passwords_typed_in_the_form() {
    on_ui_thread(|| {
        let library = tempfile::tempdir().expect("dir");
        let r = master_rig_on(Store::open(library.path()).expect("store"));
        r.ctl
            .borrow_mut()
            .set_master_password(password(), password())
            .expect("a password to change");
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        click(&r, "Change\u{2026}");
        type_in(&r, "Current password", password());
        type_in(&r, "New password", support::pw("another"));
        click(&r, "Show password");
        let shown = |label: &str| {
            element(&r.ui, label, AccessibleRole::TextInput)
                .accessible_value()
                .unwrap_or_default()
                .to_string()
        };
        assert_eq!(shown("Current password"), password());
        r.ctl.borrow_mut().lock_now();
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert_eq!(shown("Current password"), "");
        assert_eq!(shown("New password"), "");
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Change);
    });
}

#[test]
fn the_form_names_an_item_that_cannot_be_opened() {
    on_ui_thread(|| {
        let library = tempfile::tempdir().expect("dir");
        let mut store = Store::open(library.path()).expect("store");
        demo::seed(&mut store, now()).expect("seed");
        let mut item = store.all_items().expect("items")[0].clone();
        item.id = snipdeck_core::ItemId::generate();
        item.title = "Damaged one".to_owned();
        item.kind = snipdeck_core::ItemKind::Text;
        item.sensitive = true;
        item.preview = String::new();
        let text = Content::Inline(snipdeck_core::Inline::new(b"secret".to_vec()).expect("inline"));
        let formats = Formats::new(vec![Format::Text(text)]).expect("formats");
        store
            .insert_item(&item, &formats, snipdeck_core::Placement::Last)
            .expect("insert");
        let r = master_rig_on(store);
        r.ctl
            .borrow_mut()
            .set_master_password(password(), password())
            .expect("a password to change");
        let changed = rusqlite::Connection::open(library.path().join("snipdeck.db"))
            .expect("database")
            .execute(
                "UPDATE item_formats SET inline_bytes = zeroblob(length(inline_bytes))
                 WHERE item_id = ?1",
                [item.id.as_uuid().as_bytes()],
            )
            .expect("damage");
        assert_eq!(changed, 1);
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        click(&r, "Change\u{2026}");
        type_in(&r, "Current password", password());
        type_in(&r, "New password", support::pw("another"));
        type_in(&r, "Repeat the new password", support::pw("another"));
        click(&r, "Change password");
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Change);
        assert_eq!(
            r.ui.get_master_problem(),
            snipdeck_ui::MasterProblem::Unreadable
        );
        let said = r.ui.get_master_unreadable();
        assert!(said.contains(&item.title), "{said}");
        element(&r.ui, &said, AccessibleRole::Text);
    });
}

/// Audit N1: a trashed item cannot be opened, so the advice "open it before you delete it" needs
/// "restore it first" for an item in the Trash too.
#[test]
fn a_damaged_item_in_the_trash_is_to_be_restored_and_opened_first() {
    on_ui_thread(|| {
        use snipdeck_store::{TrashRepo, Trashable};
        let library = tempfile::tempdir().expect("dir");
        let mut store = Store::open(library.path()).expect("store");
        demo::seed(&mut store, now()).expect("seed");
        let seed = store.all_items().expect("items")[0].clone();
        let mut ids = Vec::new();
        // Two untitled secrets, one of which will be damaged.
        for _ in 0..2 {
            let mut item = seed.clone();
            item.id = snipdeck_core::ItemId::generate();
            item.title = String::new();
            item.kind = snipdeck_core::ItemKind::Text;
            item.sensitive = true;
            item.preview = String::new();
            let text =
                Content::Inline(snipdeck_core::Inline::new(b"secret".to_vec()).expect("inline"));
            let formats = Formats::new(vec![Format::Text(text)]).expect("formats");
            store
                .insert_item(&item, &formats, snipdeck_core::Placement::Last)
                .expect("insert");
            ids.push(item.id);
        }
        for id in &ids {
            store.trash(Trashable::Item(*id), now()).expect("trash");
        }
        let r = master_rig_on(store);
        r.ctl
            .borrow_mut()
            .set_master_password(password(), password())
            .expect("a password to change");
        rusqlite::Connection::open(library.path().join("snipdeck.db"))
            .expect("database")
            .execute(
                "UPDATE item_formats SET inline_bytes = zeroblob(length(inline_bytes))
                 WHERE item_id = ?1",
                [ids[0].as_uuid().as_bytes()],
            )
            .expect("damage");
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        click(&r, "Change\u{2026}");
        type_in(&r, "Current password", password());
        type_in(&r, "New password", support::pw("another"));
        type_in(&r, "Repeat the new password", support::pw("another"));
        click(&r, "Change password");
        slint::platform::update_timers_and_animations();
        let said = r.ui.get_master_unreadable();
        assert!(said.contains("in the Trash"), "{said}");
        assert!(
            said.contains("To open an item that is in the Trash, restore it first."),
            "{said}"
        );
    });
}

#[test]
fn locking_while_the_password_is_saved_stops_the_form_waiting_and_changes_nothing() {
    on_ui_thread(|| {
        let r = master_rig();
        r.ctl
            .borrow_mut()
            .set_master_password(password(), password())
            .expect("a password to change");
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        let held = support::Deferred::default();
        let _inline_again = held.install();
        click(&r, "Change\u{2026}");
        type_in(&r, "Current password", password());
        type_in(&r, "New password", support::pw("another"));
        type_in(&r, "Repeat the new password", support::pw("another"));
        click(&r, "Change password");
        assert!(r.ui.get_master_busy());

        r.ctl.borrow_mut().lock_now();
        held.release();
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_master_busy(), "the form stops waiting");
        assert_eq!(
            r.ui.get_master_mode(),
            snipdeck_ui::MasterMode::Change,
            "and stays open: nothing was applied"
        );
        assert!(r.ctl.borrow().library_locked());
        assert_eq!(
            r.ui.get_master_problem(),
            snipdeck_ui::MasterProblem::Failed,
            "the open form says nothing was changed instead of sitting there silent"
        );
    });
}

#[test]
fn a_wrong_current_password_found_in_the_background_keeps_the_form_open() {
    on_ui_thread(|| {
        let r = master_rig();
        r.ctl
            .borrow_mut()
            .set_master_password(password(), password())
            .expect("set");
        r.binding.redraw();
        let held = support::Deferred::default();
        let _inline_again = held.install();
        click(&r, "Remove\u{2026}");
        type_in(&r, "Current password", support::pw("wrong"));
        click(&r, "Remove password");
        assert!(r.ui.get_master_busy());
        held.release();
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_master_busy());
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Remove);
        assert_eq!(texts(&r, "That password is not right. Try again."), 1);
        assert_eq!(r.ctl.borrow().master_password_state(), MasterState::Set);
    });
}

#[test]
fn passwords_are_hidden_from_the_accessibility_tree() {
    on_ui_thread(|| {
        let r = master_rig();
        click(&r, "Set password\u{2026}");
        type_in(&r, "New password", password());
        let field = element(&r.ui, "New password", AccessibleRole::TextInput);
        assert_ne!(
            field.accessible_value().as_deref(),
            Some(password()),
            "a screen reader is not handed the password"
        );
        assert!(field.accessible_value().is_none_or(|v| v.is_empty()));
    });
}

#[test]
fn changing_and_removing_ask_for_the_current_password_and_say_when_it_is_wrong() {
    on_ui_thread(|| {
        let r = master_rig();
        r.ctl
            .borrow_mut()
            .set_master_password(password(), password())
            .expect("set");
        r.binding.redraw();
        slint::platform::update_timers_and_animations();

        click(&r, "Change\u{2026}");
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Change);
        let new = support::pw("marble");
        type_in(&r, "Current password", support::pw("wrong"));
        type_in(&r, "New password", new);
        type_in(&r, "Repeat the new password", new);
        click(&r, "Change password");
        assert_eq!(texts(&r, "That password is not right. Try again."), 1);
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Change);
        type_in(&r, "Current password", password());
        click(&r, "Change password");
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Closed);
        assert!(r.ui.get_toast_text().contains("changed"));

        click(&r, "Remove\u{2026}");
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Remove);
        assert_eq!(
            ElementHandle::find_by_accessible_label(&r.ui, "New password").count(),
            0,
            "removing asks only for the current password"
        );
        click(&r, "Remove password");
        assert_eq!(texts(&r, "Enter your password."), 1, "empty is told apart");
        type_in(&r, "Current password", password());
        click(&r, "Remove password");
        assert_eq!(
            texts(&r, "That password is not right. Try again."),
            1,
            "the old password is gone after the change"
        );
        type_in(&r, "Current password", new);
        click(&r, "Remove password");
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Closed);
        assert_eq!(r.ui.get_master_state(), 1);
        assert_eq!(r.ctl.borrow().master_password_state(), MasterState::NotSet);
    });
}

#[test]
fn escape_closes_only_the_form_and_the_focus_goes_back_to_its_button() {
    on_ui_thread(|| {
        let r = master_rig();
        click(&r, "Set password\u{2026}");
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Set);
        // The first field has the focus: typing goes into it.
        support::type_text(r.ui.window(), "abc");
        assert_eq!(
            element(&r.ui, "New password", AccessibleRole::TextInput)
                .accessible_value()
                .as_deref(),
            Some(""),
            "masked: the value is not exposed, but the field took the keys"
        );
        press(r.ui.window(), &key(Key::Escape));
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Closed);
        assert!(r.ui.window().is_visible(), "Escape did not close the page");
        // What was typed is gone with the form.
        // The focus is on the button that opened it: Enter opens the form again.
        press(r.ui.window(), "\n");
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ui.get_master_mode(),
            snipdeck_ui::MasterMode::Set,
            "focus came back to the Set password button"
        );
        assert_eq!(
            element(&r.ui, "New password", AccessibleRole::TextInput)
                .accessible_value()
                .as_deref(),
            Some(""),
        );
    });
}

#[test]
fn a_locked_library_offers_unlock_in_the_row_and_asks_for_the_prompt() {
    on_ui_thread(|| {
        let r = master_rig();
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_master_password(password(), password())
                .expect("set");
            ctl.lock_now();
        }
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        let note = master_row(&r)
            .accessible_description()
            .expect("a description");
        assert!(note.contains("locked"), "{note}");
        click(&r, "Unlock\u{2026}");
        let mut ctl = r.ctl.borrow_mut();
        assert!(ctl.unlock_prompt_open());
        assert!(ctl.take_pending().contains(&Effect::OpenUnlock));
    });
}

// ---- Import: the Windows clipboard history -------------------------------------------------

fn history_entries(texts: &[&str]) -> HistoryRead {
    HistoryRead::Entries(
        texts
            .iter()
            .map(|t| ClipboardHistoryEntry {
                text: (*t).to_owned(),
                timestamp: None,
            })
            .collect(),
    )
}

#[test]
fn the_clipboard_history_is_offered_and_imported_through_the_same_preview() {
    on_ui_thread(|| {
        let r = rig_on(
            Store::open_in_memory().unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        assert!(r.ui.get_import_history_available());
        *r.host.history.borrow_mut() = Some(history_entries(&[
            "from Win+V",
            "password: hunter2",
            "and another",
            "   ",
        ]));

        r.ui.invoke_import_source_chosen(4);
        assert!(r.ui.get_import_open());
        assert_eq!(
            r.ui.get_import_title(),
            "Import from Windows clipboard history"
        );
        assert_eq!(r.ui.get_import_confirm_label(), "Import");
        assert_eq!(r.ui.get_import_items(), 2);
        assert_eq!(r.ui.get_import_problem(), "");
        assert_eq!(
            r.ui.get_import_warnings().row_count(),
            2,
            "the password and the blank entry are listed as left out"
        );
        assert_eq!(
            r.ui.get_import_warnings().row_data(0).unwrap(),
            "1 entry looks like a password or key and was not imported."
        );
        assert_eq!(r.ctl.borrow().store().all_items().unwrap().len(), 0);

        r.ui.invoke_import_confirmed();
        assert!(!r.ui.get_import_open());
        assert_eq!(r.ctl.borrow().store().all_items().unwrap().len(), 2);
        assert_eq!(r.ui.get_toast_text(), "Imported 2 items");
    });
}

#[test]
fn a_history_that_is_off_empty_or_refused_says_so_without_an_error_toast() {
    on_ui_thread(|| {
        let r = rig_on(
            Store::open_in_memory().unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        let cases = [
            (
                None,
                "Windows clipboard history is turned off. Turn it on in Windows Settings > System > Clipboard, copy some text, then try again.",
            ),
            (
                Some(history_entries(&[])),
                "The Windows clipboard history has no text in it yet. Copy some text, then try again.",
            ),
            (
                Some(HistoryRead::AccessDenied),
                "Windows did not let Snipdeck read Windows clipboard history on this PC.",
            ),
            (
                Some(HistoryRead::Unsupported),
                "Windows did not let Snipdeck read Windows clipboard history on this PC.",
            ),
        ];
        for (read, sentence) in cases {
            *r.host.history.borrow_mut() = read;
            r.ui.invoke_import_source_chosen(4);
            assert!(r.ui.get_import_open(), "{sentence}");
            assert_eq!(r.ui.get_import_problem(), sentence);
            assert_eq!(r.ui.get_import_items(), 0);
            // Confirming a problem writes nothing, and no toast reports an error.
            r.ui.invoke_import_confirmed();
            assert!(!r.ui.get_import_open());
            assert_eq!(r.ctl.borrow().store().all_items().unwrap().len(), 0);
            assert_eq!(r.ui.get_toast_text(), "");
        }
    });
}

#[test]
fn the_import_problems_follow_the_selected_language() {
    on_ui_thread(|| {
        let r = rig_on(
            Store::open_in_memory().unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        let english = {
            r.ui.invoke_import_source_chosen(4);
            r.ui.get_import_problem()
        };
        r.ui.invoke_import_cancelled();
        slint::select_bundled_translation("de").unwrap();
        r.ui.invoke_import_source_chosen(4);
        let german = r.ui.get_import_problem();
        slint::select_bundled_translation("").unwrap();
        assert_ne!(german, english, "the sentence is translated");
        assert!(!german.is_empty());
    });
}

#[test]
fn the_language_list_and_shown_notes_are_reworded_when_the_language_changes() {
    on_ui_thread(|| {
        let r = rig();
        let follow = |r: &Rig| {
            use slint::Model;
            r.ui.get_languages().row_data(0).unwrap_or_default()
        };
        let english = follow(&r);
        let german_at = snipdeck_app::wording::LANGUAGE_TAGS
            .iter()
            .position(|t| *t == "de")
            .unwrap();
        r.ui.invoke_language_chosen(i32::try_from(german_at + 1).unwrap());
        let german = follow(&r);
        slint::select_bundled_translation("").unwrap();
        assert_ne!(german, english, "\"Follow Windows\" is reworded at once");
    });
}

// ---- Export asks where to save -------------------------------------------------------------

#[test]
fn export_saves_in_the_folder_the_dialog_returns_and_a_cancel_exports_nothing() {
    on_ui_thread(|| {
        let r = rig();
        let chosen = r.dir.path().join("Chosen");
        *r.host.export_pick.borrow_mut() = Some(ExportFolder::Chosen(chosen.clone()));
        r.ui.invoke_export_requested();
        let count = |dir: &Path| std::fs::read_dir(dir).map_or(0, Iterator::count);
        assert_eq!(count(&chosen), 1, "the file is in the chosen folder");
        assert_eq!(*r.host.opened.borrow(), std::slice::from_ref(&chosen));
        assert!(
            !r.dir.path().join("Documents").exists(),
            "and Documents is not touched"
        );

        *r.host.export_pick.borrow_mut() = Some(ExportFolder::Cancelled);
        r.ui.invoke_export_requested();
        assert_eq!(count(&chosen), 1, "cancelled: nothing more is written");
        assert_eq!(r.host.opened.borrow().len(), 1);
        assert_eq!(r.host.export_asked.get(), 2, "it asked each time");
    });
}

// ---- The last backup -----------------------------------------------------------------------

// recent 8: a cut-off newest file never lends its date to the good file's size and count.
#[test]
fn the_last_backup_line_takes_date_size_and_count_from_one_readable_file() {
    on_ui_thread(|| {
        let r = rig();
        for day in [17, 18] {
            r.clock.set(at(&format!("2026-10-{day:02}T10:30:00Z")));
            assert!(r.ctl.borrow_mut().backup_now(r.dir.path()));
        }
        let files = snipdeck_portable::backup::list_backups(
            &snipdeck_portable::backup::backups_dir(r.dir.path()),
        )
        .unwrap();
        assert_eq!(files.len(), 2);
        std::fs::write(&files[0].path, b"cut off").unwrap();
        r.binding.redraw();
        assert_eq!(
            r.ui.get_last_backup(),
            files[1].date.to_string().as_str(),
            "the older, readable one"
        );
        assert!(r.ui.get_last_backup_items() >= 0, "its count is known");
    });
}

#[test]
fn the_backups_section_names_the_newest_backup_or_says_there_is_none() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_last_backup(), "", "no backup yet");
        for day in [17, 18] {
            r.clock.set(at(&format!("2026-10-{day:02}T10:30:00Z")));
            assert!(r.ctl.borrow_mut().backup_now(r.dir.path()));
        }
        r.ui.invoke_backup_now_requested();
        let newest = snipdeck_portable::backup::list_backups(
            &snipdeck_portable::backup::backups_dir(r.dir.path()),
        )
        .unwrap()
        .first()
        .map(|b| b.date.to_string())
        .unwrap();
        assert_eq!(r.ui.get_last_backup(), newest.as_str());
        assert!(
            newest.starts_with("2026-10-1"),
            "the date comes from the frozen clock: {newest}"
        );
        let demo = rig_on(
            demo::store(now()).unwrap(),
            tempfile::tempdir().unwrap(),
            false,
        );
        assert_eq!(demo.ui.get_last_backup(), "", "the demo keeps nothing");
    });
}

// ---- Help ----------------------------------------------------------------------------------

#[test]
fn f1_and_the_help_link_open_the_user_guide_like_the_panel_does() {
    on_ui_thread(|| {
        let r = rig();
        let guide = |r: &Rig| {
            r.ctl
                .borrow_mut()
                .take_pending()
                .contains(&Effect::OpenHelp(
                    snipdeck_app::controller::HelpTopic::Guide,
                ))
        };
        assert!(!guide(&r), "nothing queued yet");
        // A key goes to the control that has the focus: Tab puts it on the first one.
        press(r.ui.window(), &key(Key::Tab));
        press(r.ui.window(), &key(Key::F1));
        assert!(guide(&r), "F1 asks for the guide");
        element(&r.ui, "Open the user guide (F1)", AccessibleRole::Button)
            .invoke_accessible_default_action();
        assert!(guide(&r), "so does the Help link in the footer");
    });
}

// ---- Text size ----------------------------------------------------------------------------

#[test]
fn the_text_size_row_changes_the_setting_and_scales_the_page_at_once() {
    on_ui_thread(|| {
        let r = rig();
        element(&r.ui, "Text size", AccessibleRole::Combobox);
        let look = r.ui.global::<snipdeck_ui::SystemLook<'_>>();
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert_eq!(r.ctl.borrow().settings().text_size, TextSize::System);
        assert_eq!(r.ui.get_text_size_index(), 0);
        assert!(near(look.get_text_scale(), 1.0));

        r.ui.invoke_text_size_chosen(4);
        assert_eq!(r.ctl.borrow().settings().text_size, TextSize::P175);
        assert_eq!(r.ui.get_text_size_index(), 4);
        assert!(
            near(look.get_text_scale(), 1.75),
            "{}",
            look.get_text_scale()
        );
        r.advance(500);
        assert_eq!(
            read_settings(r.dir.path()).settings.text_size,
            TextSize::P175
        );

        // "Windows" follows what Windows says, and a change of it reaches the page on the
        // next redraw.
        r.ui.invoke_text_size_chosen(0);
        assert!(near(look.get_text_scale(), 1.0));
        snipdeck_app::text_scale::set_system(1.5);
        r.binding.redraw();
        assert!(near(look.get_text_scale(), 1.5));
        // A fixed size ignores Windows.
        r.ui.invoke_text_size_chosen(1);
        assert!(near(look.get_text_scale(), 1.0));
        snipdeck_app::text_scale::set_system(1.0);
    });
}

/// MAIN-35: Windows goes to 225 %, so the fixed sizes do too.
#[test]
fn the_text_size_row_offers_200_and_225_percent() {
    on_ui_thread(|| {
        let r = rig();
        let look = r.ui.global::<snipdeck_ui::SystemLook<'_>>();
        r.ui.invoke_text_size_chosen(5);
        assert_eq!(r.ctl.borrow().settings().text_size, TextSize::P200);
        assert!((look.get_text_scale() - 2.0).abs() < 1e-6);
        r.ui.invoke_text_size_chosen(6);
        assert_eq!(r.ctl.borrow().settings().text_size, TextSize::P225);
        assert!((look.get_text_scale() - 2.25).abs() < 1e-6);
        r.ui.invoke_text_size_chosen(0);
    });
}

// ---- Support Snipdeck (optional, unlocks nothing) -----------------------------------------------

#[test]
fn the_support_row_opens_exactly_the_coffee_page_and_changes_nothing() {
    on_ui_thread(|| {
        let r = rig();
        let before = r.ctl.borrow().settings().clone();
        element(&r.ui, "Support", AccessibleRole::Groupbox);
        element(&r.ui, "Support Snipdeck", AccessibleRole::Groupbox);
        assert!(r.host.urls.borrow().is_empty(), "nothing opens by itself");
        r.ui.invoke_support_requested();
        assert_eq!(
            *r.host.urls.borrow(),
            ["https://buymeacoffee.com/braydenh563".to_owned()],
            "the one address, once"
        );
        assert_eq!(
            snipdeck_app::help_binding::SUPPORT_URL,
            r.host.urls.borrow()[0]
        );
        assert_eq!(*r.ctl.borrow().settings(), before, "no setting moved");
        assert!(r.ui.get_toast_text().is_empty(), "no toast on success");
    });
}

#[test]
fn a_browser_that_will_not_open_says_so_in_a_toast() {
    on_ui_thread(|| {
        let r = rig();
        r.host.url_fails.set(true);
        r.ui.invoke_support_requested();
        assert_eq!(r.ui.get_toast_text(), "Couldn’t open the link");
        assert_eq!(r.ui.get_toast_kind(), ToastKind::Danger);
    });
}

// ---- Panel layout and Opening the Panel (panel-v2 slices 7 and 8) --------------------------

#[test]
fn panel_layout_group_shows_the_settings_and_writes_each_choice() {
    use snipdeck_app::settings::{PanelLayout, PanelSearch, PanelSwitcher};
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_panel_layout_index(), 0, "List");
        assert_eq!(r.ui.get_panel_search_index(), 0, "appears when you type");
        assert_eq!(r.ui.get_panel_switcher_index(), 0, "Tabs");
        assert!(r.ui.get_show_numbers(), "quick-use numbers on");

        r.ui.invoke_panel_layout_chosen(1);
        assert_eq!(r.ctl.borrow().settings().panel_layout, PanelLayout::Cards);
        r.ui.invoke_panel_layout_chosen(2);
        assert_eq!(r.ctl.borrow().settings().panel_layout, PanelLayout::Compact);
        assert_eq!(r.ui.get_panel_layout_index(), 2);
        r.ui.invoke_panel_search_chosen(1);
        assert_eq!(r.ctl.borrow().settings().panel_search, PanelSearch::Always);
        assert_eq!(r.ui.get_panel_search_index(), 1);
        r.ui.invoke_panel_switcher_chosen(1);
        assert_eq!(
            r.ctl.borrow().settings().panel_switcher,
            PanelSwitcher::Menu
        );
        assert_eq!(r.ui.get_panel_switcher_index(), 1);
        r.ui.invoke_show_numbers_toggled(false);
        assert!(!r.ctl.borrow().settings().show_numbers);
        assert!(!r.ui.get_show_numbers());
        assert!(
            r.ui.get_show_symbols_tab(),
            "the Symbols tab is on by default"
        );
        r.ui.invoke_show_symbols_tab_toggled(false);
        assert!(!r.ctl.borrow().settings().show_symbols_tab);
        assert!(!r.ui.get_show_symbols_tab());
    });
}

#[test]
fn opening_the_panel_group_writes_each_choice() {
    use snipdeck_app::settings::{PanelOpenAt, TrayClick};
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_tray_click_index(), 0, "Panel");
        assert_eq!(r.ui.get_panel_open_at_index(), 0, "where you left it");
        assert_eq!(
            r.ui.get_panel_hide_after_use_index(),
            0,
            "hide: the new-install default"
        );
        assert_eq!(r.ui.get_panel_start_visible_index(), 0, "stay in the tray");

        r.ui.invoke_tray_click_chosen(1);
        assert_eq!(r.ctl.borrow().settings().tray_click, TrayClick::Main);
        assert_eq!(r.ui.get_tray_click_index(), 1);
        r.ui.invoke_panel_open_at_chosen(2);
        assert_eq!(r.ctl.borrow().settings().panel_open_at, PanelOpenAt::Caret);
        r.ui.invoke_panel_open_at_chosen(1);
        assert_eq!(r.ctl.borrow().settings().panel_open_at, PanelOpenAt::Mouse);
        assert_eq!(r.ui.get_panel_open_at_index(), 1);
        r.ui.invoke_panel_hide_after_use_chosen(1);
        assert!(!r.ctl.borrow().settings().panel_hide_after_use);
        assert_eq!(r.ui.get_panel_hide_after_use_index(), 1, "keep it open");
        r.ui.invoke_panel_hide_after_use_chosen(0);
        assert!(r.ctl.borrow().settings().panel_hide_after_use);
    });
}

#[test]
fn show_the_panel_at_start_needs_start_with_windows_and_changes_the_hidden_flag() {
    on_ui_thread(|| {
        let r = rig();
        assert!(
            !r.ui.get_panel_start_visible_enabled(),
            "off while Start with Windows is off"
        );
        r.ui.invoke_panel_start_visible_chosen(1);
        assert!(r.ctl.borrow().settings().panel_start_visible, "remembered");
        assert_eq!(r.host.autostart.get(), None, "no entry to rewrite yet");

        r.ui.invoke_autostart_toggled(true);
        assert_eq!(
            r.host.autostart_hidden.get(),
            Some(false),
            "shows the Panel: no --hidden"
        );
        assert!(r.ui.get_panel_start_visible_enabled());

        r.ui.invoke_panel_start_visible_chosen(0);
        assert_eq!(r.host.autostart.get(), Some(true));
        assert_eq!(
            r.host.autostart_hidden.get(),
            Some(true),
            "back to --hidden"
        );
        assert!(!r.ctl.borrow().settings().panel_start_visible);
    });
}

#[test]
fn a_failed_autostart_rewrite_keeps_the_start_choice_and_says_so() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.host.autostart_fails.set(true);
        // The user picked "Show the Panel": the control already reads 1 when the callback runs.
        r.ui.set_panel_start_visible_index(1);
        r.ui.invoke_panel_start_visible_chosen(1);
        assert!(
            !r.ctl.borrow().settings().panel_start_visible,
            "not changed when the entry could not be"
        );
        assert_eq!(
            r.ui.get_panel_start_visible_index(),
            0,
            "the control went back"
        );
    });
}

#[test]
fn the_start_choice_does_not_bring_back_a_run_entry_deleted_outside_snipdeck() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        // Removed in the registry editor or Task Manager: the setting still says on.
        r.host.autostart.set(Some(false));
        r.ui.invoke_panel_start_visible_chosen(1);
        assert_eq!(
            r.host.autostart.get(),
            Some(false),
            "the entry stays deleted"
        );
        assert!(r.ctl.borrow().settings().panel_start_visible, "remembered");
    });
}

#[test]
fn where_the_panel_opens_is_off_while_it_is_docked() {
    on_ui_thread(|| {
        let r = rig();
        assert!(
            r.ui.get_panel_open_at_enabled(),
            "a floating Panel can be placed"
        );
        let monitor = Monitor {
            taskbar: None,
            id: Monitor::id_of("DISPLAY1", 1920, 1080),
            work_area: Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1040,
            },
            scale: 1.0,
        };
        r.ctl.borrow_mut().frame_changed(
            &monitor,
            Rect {
                x: 600,
                y: 100,
                w: 320,
                h: 480,
            },
        );
        r.ui.invoke_dock_edge_chosen(1);
        assert!(r.ctl.borrow().dock_edge().is_some());
        assert!(
            !r.ui.get_panel_open_at_enabled(),
            "docked: the edge decides"
        );
        r.ui.invoke_dock_edge_chosen(0);
        assert!(r.ui.get_panel_open_at_enabled());
    });
}

#[test]
fn the_hello_row_appears_with_a_password_and_a_ready_hello_and_the_switch_seals() {
    on_ui_thread(|| {
        let hello = std::sync::Arc::new(snipdeck_platform::testing::FakeHello::new());
        let r = master_rig();
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_hello(hello.clone());
            let job = ctl.begin_hello_refresh().expect("a Hello");
            ctl.finish_hello(job.run()).expect("answered");
        }
        r.binding.redraw();
        assert!(!r.ui.get_hello_offered(), "no master password yet");

        r.ctl
            .borrow_mut()
            .set_master_password(password(), password())
            .expect("set");
        r.binding.redraw();
        assert!(r.ui.get_hello_offered());
        assert!(!r.ui.get_hello_unlock(), "off by default");
        assert_eq!(hello.prompts(), 0);

        // The switch turns it on: two Windows prompts in all (make the credential, one signature),
        // the setting is saved on.
        r.ui.invoke_hello_unlock_toggled(true);
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_hello_unlock());
        assert!(r.ctl.borrow().settings().hello_unlock);
        assert_eq!((hello.creates(), hello.prompts()), (1, 1));

        // A failing Hello puts the switch back off.
        r.ui.invoke_hello_unlock_toggled(false);
        hello.set_sign(Err(snipdeck_platform::hello::HelloError::Cancelled));
        r.ui.invoke_hello_unlock_toggled(true);
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_hello_unlock());
        assert!(!r.ctl.borrow().settings().hello_unlock);

        // No PIN set up: the row goes.
        hello.set_availability(snipdeck_platform::hello::HelloAvailability::NotSetUp);
        {
            let mut ctl = r.ctl.borrow_mut();
            let job = ctl.begin_hello_refresh().expect("job");
            ctl.finish_hello(job.run()).expect("answered");
        }
        r.binding.redraw();
        assert!(!r.ui.get_hello_offered());
    });
}

#[test]
fn the_recent_unknown_source_toggle_is_off_by_default_and_changes_the_setting() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_recent_keep_unknown_source());
        assert!(!r.ctl.borrow().settings().recent_keep_unknown_source);
        element(
            &r.ui,
            "Keep copies from unknown sources",
            AccessibleRole::Switch,
        );
        r.ui.invoke_recent_keep_unknown_source_toggled(true);
        assert!(r.ctl.borrow().settings().recent_keep_unknown_source);
        r.binding.redraw();
        assert!(r.ui.get_recent_keep_unknown_source());
    });
}

#[test]
fn the_typing_toggles_are_off_by_default_and_change_the_settings() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_expand_triggers() && !r.ui.get_suggest_triggers());
        assert!(!r.ctl.borrow().settings().expand_triggers);
        element(&r.ui, "Expand triggers as I type", AccessibleRole::Switch);
        r.ui.invoke_expand_triggers_toggled(true);
        assert!(r.ctl.borrow().settings().expand_triggers);
        r.ui.invoke_suggest_triggers_toggled(true);
        assert!(r.ctl.borrow().settings().suggest_triggers);
    });
}

#[test]
fn the_typing_section_says_it_works_on_windows_only_where_it_does_not() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_typing_available());
    });
}

#[test]
fn the_start_up_entry_is_read_once_when_the_page_opens_not_on_each_redraw() {
    on_ui_thread(|| {
        let r = rig();
        let after_open = r.host.autostart_reads.get();
        assert_eq!(after_open, 1, "read once when the page was made");
        for _ in 0..5 {
            r.binding.redraw();
        }
        assert_eq!(
            r.host.autostart_reads.get(),
            after_open,
            "redraws read nothing"
        );
        r.binding.opened();
        assert_eq!(
            r.host.autostart_reads.get(),
            after_open + 1,
            "reread when it opens"
        );
        r.ui.invoke_autostart_toggled(true);
        let after_toggle = r.host.autostart_reads.get();
        r.binding.redraw();
        assert_eq!(r.host.autostart_reads.get(), after_toggle);
        assert!(r.ui.get_autostart(), "the toggle's result is shown");
    });
}

/// MAIN-38: Esc closes the erase question first; it does not close the window or erase anything.
#[test]
fn escape_closes_the_erase_question_before_anything_else() {
    on_ui_thread(|| {
        let r = library_on_disk(false);
        r.ui.window()
            .set_size(slint::LogicalSize::new(640.0, 6000.0));
        element(&r.ui, "Erase library\u{2026}", AccessibleRole::Button)
            .invoke_accessible_default_action();
        assert!(r.ui.get_erase_open());
        press(r.ui.window(), &key(slint::platform::Key::Escape));
        assert!(!r.ui.get_erase_open(), "Esc closes the question");
        assert_eq!(
            board_names(r.ctl.borrow().store()).len(),
            2,
            "and erases nothing"
        );
    });
}

/// SET-1: a step of a stepper does not ask Windows about the start-up entry again.
#[test]
fn a_page_action_does_not_reread_the_start_up_entry() {
    on_ui_thread(|| {
        let r = rig();
        let before = r.host.autostart_reads.get();
        for keep in [5, 6, 7] {
            r.ui.invoke_backups_keep_chosen(keep);
        }
        r.ui.invoke_panel_width_chosen(420);
        assert_eq!(r.host.autostart_reads.get(), before, "no read per action");
    });
}

/// SET-2 and SET-3: what was half done or refused is not still there when the page comes back.
#[test]
fn closing_the_page_drops_open_forms_and_old_refusals() {
    on_ui_thread(|| {
        let r = rig();
        // A password form with a problem, the erase form with a typed word, a refused program.
        r.ui.invoke_paste_rule_added("KeePass.EXE".into());
        r.ui.invoke_paste_rule_added("keepass.exe".into());
        assert_ne!(r.ui.get_paste_rule_error(), "");
        r.ui.set_erase_open(true);
        r.ui.set_erase_text("erase".into());
        r.ui.set_master_mode(snipdeck_ui::MasterMode::Set);
        r.ui.invoke_close_requested();
        assert!(!r.ui.get_erase_open());
        assert_eq!(r.ui.get_erase_text(), "");
        assert_eq!(r.ui.get_master_mode(), snipdeck_ui::MasterMode::Closed);
        // The page is shown again before it is drawn again, as the real reopen does.
        r.ui.show().expect("show again");
        r.binding.opened();
        assert_eq!(r.ui.get_paste_rule_error(), "", "the refusal is gone");
        assert!(!r.ui.get_import_open());
    });
}

#[test]
fn restoring_shows_the_busy_state_while_the_backup_is_read_and_then_the_preview() {
    on_ui_thread(|| {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        snipdeck_app::demo::seed(&mut store, now()).unwrap();
        snipdeck_portable::backup::run_if_due(
            &store,
            &snipdeck_portable::backup::backups_dir(dir.path()),
            &now().to_zoned(jiff::tz::TimeZone::UTC),
            7,
            None,
        )
        .unwrap();
        let r = rig_on(store, dir, true);
        assert_eq!(r.ui.get_backups().row_count(), 1);
        assert!(!r.ui.get_backup_busy());

        let held = support::HeldArchive::default();
        let _inline_again = held.install();
        r.ui.invoke_backup_restore_requested(0);
        assert_eq!(held.held(), 1, "the backup is read off this thread");
        assert!(r.ui.get_backup_busy(), "the page shows the busy state");
        assert!(!r.ui.get_import_open(), "no preview until the read is done");
        assert!(r.ctl.borrow().archive_busy());
        // A second start is refused while the first runs.
        r.ui.invoke_backup_restore_requested(0);
        assert_eq!(held.held(), 1);

        held.release();
        assert!(!r.ui.get_backup_busy());
        assert!(
            r.ui.get_import_open(),
            "the preview opens when the read is done"
        );
        assert!(!r.ctl.borrow().archive_busy());
    });
}

#[test]
fn the_tray_double_click_choice_starts_on_and_is_stored() {
    on_ui_thread(|| {
        let r = rig();
        assert!(r.ui.get_tray_double_click_opens(), "on by default");
        r.ui.invoke_tray_double_click_opens_toggled(false);
        assert!(!r.ctl.borrow().settings().tray_double_click_opens);
        assert!(!r.ui.get_tray_double_click_opens());
        r.ui.invoke_tray_double_click_opens_toggled(true);
        assert!(r.ctl.borrow().settings().tray_double_click_opens);
    });
}

/// M19: a restore ignores the Trash, so an item trashed since the backup comes back as a copy;
/// the preview and the toast say so.
#[test]
fn restoring_names_the_items_that_are_also_in_the_trash() {
    on_ui_thread(|| {
        let a = rig_on(
            demo::store(now()).unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        a.ui.invoke_backup_now_requested();
        let mut store = demo::store(now()).unwrap();
        let gone = store
            .all_items()
            .unwrap()
            .into_iter()
            .find(|i| !i.sensitive)
            .unwrap();
        store.trash(Trashable::Item(gone.id), now()).unwrap();
        let b = rig_on(store, a.dir, true);
        b.ui.invoke_backup_restore_requested(0);
        assert!(b.ui.get_import_open());
        assert_eq!(b.ui.get_import_items(), 1);
        assert_eq!(b.ui.get_import_in_trash(), 1);
        b.ui.invoke_import_confirmed();
        assert_eq!(
            b.ui.get_toast_text(),
            "Restored 1 item from the backup; 1 of them is also in the Trash"
        );
    });
}

/// The first button whose name starts with `prefix` (the backup rows carry their date in the name).
fn button_starting(r: &Rig, prefix: &str) -> ElementHandle {
    i_slint_backend_testing::ElementQuery::from_root(&r.ui)
        .match_descendants()
        .find_all()
        .into_iter()
        .find(|e| {
            e.accessible_role() == Some(AccessibleRole::Button)
                && e.accessible_label().is_some_and(|l| l.starts_with(prefix))
        })
        .unwrap_or_else(|| panic!("no button starting {prefix:?}"))
}

/// Blind test 5, M5: a dropdown names its current choice and says whether its list is open.
#[test]
fn dropdowns_expose_their_value_and_expanded_state() {
    on_ui_thread(|| {
        let r = rig();
        let boxes: Vec<_> = i_slint_backend_testing::ElementQuery::from_root(&r.ui)
            .match_descendants()
            .find_all()
            .into_iter()
            .filter(|e| e.accessible_role() == Some(AccessibleRole::Combobox))
            .collect();
        assert!(boxes.len() >= 2, "Settings has several dropdowns");
        for b in &boxes {
            let name = b.accessible_label().unwrap_or_default();
            assert!(
                b.accessible_value().is_some_and(|v| !v.is_empty()),
                "dropdown {name:?} has no value"
            );
            assert_eq!(b.accessible_expanded(), Some(false), "{name:?}");
        }
    });
}

fn held(r: &Rig, after: &str) -> String {
    let held = focus_label(r.ui.window());
    assert!(
        held.as_deref().is_some_and(|l| !l.is_empty()),
        "after {after}, no control holds the keyboard"
    );
    held.unwrap_or_default()
}

/// Blind test 5, H1: an act that closes or removes the focused control hands the keyboard to a defined control.
#[test]
fn restore_cancel_and_backup_delete_hand_the_keyboard_on() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_backup_now_requested();
        slint::platform::update_timers_and_animations();
        let restore = button_starting(&r, "Restore the backup of");
        let name = restore.accessible_label().expect("a name").to_string();
        restore.invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_import_open());
        // Cancelling the preview returns to the Restore button it came from.
        r.ui.invoke_import_cancelled();
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_import_open());
        assert_eq!(held(&r, "cancelling the restore preview"), name);

        // Deleting the backup (two presses: ask, then confirm) leaves the keyboard on "Back up now".
        button_starting(&r, "Delete the ").invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        button_starting(&r, "Press again to delete").invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_backups().row_count(), 0, "the backup went");
        assert_eq!(held(&r, "deleting a backup"), "Back up now");
    });
}

/// Blind round 7, L6: after restoring by keyboard the focus stays with the backup list, not on "Open data folder".
#[test]
fn a_finished_restore_keeps_the_keyboard_in_the_backup_list() {
    on_ui_thread(|| {
        // The library has lost an item since the backup, so there is something to restore.
        let a = rig_on(
            demo::store(now()).unwrap(),
            tempfile::tempdir().unwrap(),
            true,
        );
        a.ui.invoke_backup_now_requested();
        let mut store = demo::store(now()).unwrap();
        let gone = store
            .all_items()
            .unwrap()
            .into_iter()
            .find(|i| !i.sensitive);
        store
            .trash(Trashable::Item(gone.unwrap().id), now())
            .unwrap();
        let r = rig_on(store, a.dir, true);
        slint::platform::update_timers_and_animations();
        button_starting(&r, "Restore the backup of").invoke_accessible_default_action();
        std::thread::sleep(std::time::Duration::from_millis(5));
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_import_open());
        i_slint_backend_testing::ElementQuery::from_root(&r.ui)
            .match_descendants()
            .find_all()
            .into_iter()
            .find(|e| {
                e.accessible_role() == Some(AccessibleRole::Button)
                    && e.accessible_label().as_deref() == Some("Restore")
            })
            .expect("the preview's Restore")
            .invoke_accessible_default_action();
        for _ in 0..5 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            slint::platform::update_timers_and_animations();
        }
        assert!(!r.ui.get_import_open());
        let now = held(&r, "restoring a backup");
        assert!(
            now.starts_with("Restore the backup of"),
            "the keyboard went to {now:?}"
        );
    });
}

/// Blind round 7, L14: the palette's "Import items" shows the sources to import from, not the top of Settings.
#[test]
fn the_import_command_shows_the_import_row() {
    on_ui_thread(|| {
        let r = rig();
        let height = 600.0_f32;
        r.ui.window()
            .set_size(slint::LogicalSize::new(640.0, height));
        r.ui.invoke_run_action(0);
        for _ in 0..20 {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
        }
        let first = button_starting(&r, "Import from: ");
        let last = button_starting(&r, "Import from: PhraseExpress");
        let (top, bottom) = (
            first.absolute_position().y,
            last.absolute_position().y + last.size().height,
        );
        assert!(
            top >= 0.0 && bottom <= height,
            "the sources are at {top}..{bottom}"
        );
    });
}

/// The owner's report: "I click Restore and nothing happens". With a week of backups on an ordinary
/// window the preview opened far below the clicked row, and the click looked dead.
#[test]
fn restore_brings_its_preview_into_view_on_an_ordinary_window() {
    on_ui_thread(|| {
        let r = rig();
        for day in 10..18 {
            r.clock.set(at(&format!("2026-10-{day:02}T10:30:00Z")));
            assert!(r.ctl.borrow_mut().backup_now(r.dir.path()));
        }
        r.binding.redraw();
        let height = 600.0_f32;
        r.ui.window()
            .set_size(slint::LogicalSize::new(640.0, height));
        let filter = r.ui.global::<SettingsFilter<'_>>();
        for row in [0_usize, 7] {
            // Open on the Backups section, the way the page's section link does.
            filter.set_jump_target(7);
            filter.set_jump_seq(filter.get_jump_seq() + 1);
            slint::platform::update_timers_and_animations();
            let mut restores: Vec<_> = i_slint_backend_testing::ElementQuery::from_root(&r.ui)
                .match_descendants()
                .find_all()
                .into_iter()
                .filter(|e| {
                    e.accessible_role() == Some(AccessibleRole::Button)
                        && e.accessible_label()
                            .is_some_and(|l| l.starts_with("Restore the backup of"))
                })
                .collect();
            restores.sort_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y));
            restores.dedup_by(|a, b| a.accessible_label() == b.accessible_label());
            assert_eq!(
                restores.len(),
                r.ui.get_backups().row_count(),
                "a button per backup"
            );
            let clicked = restores[row].accessible_label().unwrap().to_string();
            let (p, sz) = (restores[row].absolute_position(), restores[row].size());
            let pos = slint::LogicalPosition::new(p.x + sz.width / 2.0, p.y + sz.height / 2.0);
            r.ui.window()
                .dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pos });
            r.ui.window()
                .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                    position: pos,
                    button: slint::platform::PointerEventButton::Left,
                });
            r.ui.window()
                .dispatch_event(slint::platform::WindowEvent::PointerReleased {
                    position: pos,
                    button: slint::platform::PointerEventButton::Left,
                });
            for _ in 0..3 {
                i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(2));
                slint::platform::update_timers_and_animations();
            }
            assert!(r.ui.get_import_open(), "the preview opened");
            assert_eq!(
                clicked,
                format!("Restore the backup of {}", r.ui.get_import_name()),
                "the row clicked is the backup shown"
            );
            let confirm = element(&r.ui, "Restore", AccessibleRole::Button);
            let (y, h) = (confirm.absolute_position().y, confirm.size().height);
            assert!(
                y >= 0.0 && y + h <= height,
                "row {row}: the preview's Restore button is inside the window (y {y}, h {h}, window {height})"
            );
            r.ui.invoke_import_cancelled();
            slint::platform::update_timers_and_animations();
        }
    });
}

/// "I click Restore and nothing happens": a backup that adds nothing (the library already has everything in
/// it, the usual case right after a backup) opened a preview with a greyed Restore button and an import-worded
/// line. It now says why there is nothing to restore.
#[test]
fn restoring_a_backup_that_adds_nothing_says_why_in_the_preview() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_backup_now_requested();
        slint::platform::update_timers_and_animations();
        button_starting(&r, "Restore the backup of").invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_import_open());
        assert_eq!(r.ui.get_import_items(), 0, "the library has all of it");
        let reason = "Nothing to restore: your library already has everything in that backup";
        element(&r.ui, reason, AccessibleRole::Text);
        assert!(
            !ElementHandle::find_by_accessible_label(&r.ui, "Nothing new to import").any(|_| true),
            "a restore is not worded as an import"
        );
        assert_eq!(
            element(&r.ui, "Restore", AccessibleRole::Button).accessible_enabled(),
            Some(false),
            "there is nothing for the button to do"
        );
    });
}

#[test]
fn a_file_on_a_network_share_is_not_touched_until_the_user_says_so() {
    on_ui_thread(|| {
        let rig = rig();
        let file = PathBuf::from(r"\\nas\share\a.snipdeck");
        rig.binding.import_file(file.clone());
        assert_eq!(rig.ui.get_network_file_server(), "nas");
        assert_eq!(rig.ui.get_network_file_path(), r"\\nas\share\a.snipdeck");
        assert!(!rig.ui.get_import_open(), "nothing was read");

        rig.ui.invoke_network_file_cancel();
        assert_eq!(rig.ui.get_network_file_server(), "");
        assert!(!rig.ui.get_import_open());
        rig.ui.invoke_network_file_open();
        assert!(!rig.ui.get_import_open(), "a cancelled file is forgotten");

        rig.binding.import_file(file.clone());
        element(&rig.ui, "Open", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(rig.ui.get_network_file_server(), "");
        assert!(rig.ui.get_import_open(), "the preview opened");
        rig.ui.invoke_import_cancelled();
        assert!(!rig.ui.get_import_open());

        // Closing Settings drops the question.
        rig.binding.import_file(file);
        rig.ui.invoke_close_requested();
        assert_eq!(rig.ui.get_network_file_server(), "");
        rig.ui.invoke_network_file_open();
        assert!(!rig.ui.get_import_open());
    });
}

/// A backup whose sensitive items no key opens yet: the preview says how many and why, and Restore stays
/// open when going on is what asks for the password (also with nothing else in the backup to add).
#[test]
fn the_restore_preview_says_how_many_sensitive_items_stay_out_and_why() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.set_import_open(true);
        r.ui.set_import_restore(true);
        r.ui.set_import_left_out(2);
        for (why, line, open) in [
            (
                0,
                "2 sensitive items need this backup’s master password. Restore asks for it.",
                true,
            ),
            (
                1,
                "2 sensitive items will be left out: this backup’s master password wasn’t entered.",
                true,
            ),
            (
                2,
                "2 sensitive items will be left out: this backup’s key belongs to another Windows account or PC, or a Windows password reset locked it. If you can, restore this backup in the Windows account that made it.",
                false,
            ),
            (
                6,
                "2 sensitive items can’t be checked while your library is locked. Unlock it, then restore.",
                true,
            ),
        ] {
            r.ui.set_import_left_out_why(why);
            slint::platform::update_timers_and_animations();
            let row = element(&r.ui, line, AccessibleRole::Text);
            assert!(row.size().height > 0.0, "{line}: drawn");
            assert_eq!(
                element(&r.ui, "Restore", AccessibleRole::Button).accessible_enabled(),
                Some(open),
                "{line}"
            );
            assert!(
                !ElementHandle::find_by_accessible_label(
                    &r.ui,
                    "Nothing to restore: your library already has everything in that backup"
                )
                .any(|_| true),
                "{line}: that would be untrue"
            );
        }
    });
}

/// A copy started on another library (`--data-dir`) shows its Windows switches off and changes
/// nothing until they are turned on in it.
#[test]
fn a_copy_on_another_library_changes_windows_only_when_switched_on_there() {
    on_ui_thread(|| {
        let r = rig();
        *r.host.other.borrow_mut() = Some("D:\\Other".into());
        // A settings file copied from the usual library, with both on.
        r.ctl.borrow_mut().update_settings(|s| {
            s.autostart = true;
            s.autostart_here = "C:\\Usual".into();
        });
        r.ui.invoke_close_to_tray_toggled(false);
        assert!(!r.ui.get_explorer_menu() && !r.ui.get_autostart());
        r.ui.invoke_language_chosen(1);
        assert_eq!(r.host.explorer.get(), None, "new words write no entries");

        r.ui.invoke_explorer_menu_toggled(true);
        assert_eq!(r.host.explorer.get(), Some(true));
        assert!(r.ui.get_explorer_menu());
        assert_eq!(r.ctl.borrow().settings().explorer_menu_here, "D:\\Other");
        r.ui.invoke_autostart_toggled(true);
        assert!(r.ui.get_autostart());
        assert_eq!(r.ctl.borrow().settings().autostart_here, "D:\\Other");
    });
}

/// Puts the keyboard in "Daily backups to keep" (the step leaves it at 8) and types `digits`.
fn type_backups_to_keep(page: &SettingsPage, digits: &str) {
    element(page, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
    for digit in digits.chars() {
        press(page.window(), &digit.to_string());
    }
    slint::platform::update_timers_and_animations();
}

/// A number typed and not yet entered is finished by closing Settings, on every way out.
#[test]
fn a_number_still_being_typed_is_kept_when_settings_closes() {
    use slint::platform::WindowEvent;
    on_ui_thread(|| {
        type Close = fn(&SettingsPage);
        let ways: [(&str, Close); 3] = [
            ("the page's own close (Esc, Ctrl+W)", |page| {
                page.invoke_close_requested();
            }),
            ("the title bar's X", |page| {
                page.window().dispatch_event(WindowEvent::CloseRequested);
            }),
            ("the X of a window that is not in front", |page| {
                page.window()
                    .dispatch_event(WindowEvent::WindowActiveChanged(false));
                slint::platform::update_timers_and_animations();
                page.window().dispatch_event(WindowEvent::CloseRequested);
            }),
        ];
        for (way, close) in ways {
            let r = rig();
            type_backups_to_keep(&r.ui, "12");
            assert_eq!(r.ctl.borrow().settings().backups_keep, 8, "{way}");
            close(&r.ui);
            assert!(!r.ui.window().is_visible(), "{way}");
            assert_eq!(r.ctl.borrow().settings().backups_keep, 12, "{way}");
        }
    });
}

#[test]
fn a_number_dropped_with_esc_stays_dropped_when_settings_closes() {
    on_ui_thread(|| {
        let r = rig();
        type_backups_to_keep(&r.ui, "12");
        press(r.ui.window(), &key(Key::Escape));
        assert!(r.ui.window().is_visible(), "the first Esc only drops it");
        press(r.ui.window(), &key(Key::Escape));
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.window().is_visible(), "the next closes the page");
        assert_eq!(r.ctl.borrow().settings().backups_keep, 8);
    });
}

#[test]
fn a_number_under_the_minimum_is_not_applied_by_closing_settings() {
    on_ui_thread(|| {
        let r = rig();
        type_backups_to_keep(&r.ui, "0");
        r.ui.invoke_close_requested();
        assert!(!r.ui.window().is_visible());
        assert_eq!(r.ctl.borrow().settings().backups_keep, 8);
    });
}

/// Someone whose library was lost searches for these words, not for a row's title.
#[test]
fn a_search_for_restore_or_damaged_finds_the_backups() {
    on_ui_thread(|| {
        let r = rig();
        for word in ["restore", "damaged"] {
            r.ui.global::<SettingsFilter<'_>>().set_query(word.into());
            slint::platform::update_timers_and_animations();
            let row = element(&r.ui, "Backup folder", AccessibleRole::Groupbox);
            assert!(row.size().height > 0.0, "{word}");
        }
    });
}

/// Audit 7, I7-2: the row of a program is drawn again on every change; its control keeps the keyboard, and a removed
/// row hands it to the next one.
#[test]
fn a_changed_or_removed_program_leaves_the_keyboard_on_its_list() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.set_sections_built(9);
        while r.ui.get_paste_rules().row_count() > 0 {
            r.ui.invoke_paste_rule_removed(0);
        }
        for exe in ["one.exe", "two.exe"] {
            r.ui.invoke_paste_rule_added(exe.into());
            r.ui.invoke_no_history_app_added(exe.into());
        }
        slint::platform::update_timers_and_animations();
        let after = |label: &str, with: Key| {
            support::tab_to(r.ui.window(), label);
            // Held a little too long: it still takes one row.
            support::hold(r.ui.window(), &key(with));
            slint::platform::update_timers_and_animations();
            held(&r, label)
        };
        let choice = |r: &Rig| r.ui.get_paste_rules().row_data(0).expect("one.exe").choice;
        let was = choice(&r);
        support::tab_to(r.ui.window(), "Paste key for one.exe");
        for step in [Key::Return, Key::DownArrow, Key::Return] {
            press(r.ui.window(), &key(step));
            slint::platform::update_timers_and_animations();
        }
        assert_ne!(choice(&r), was, "control: another key is chosen");
        assert_eq!(held(&r, "another paste key"), "Paste key for one.exe");
        assert_eq!(
            after("Remove one.exe from the list", Key::Return),
            "Remove two.exe from the list"
        );
        assert_eq!(
            after("Remove two.exe from the list", Key::Return),
            "Program to add"
        );
        // Only Recent's list has these two now.
        assert_eq!(
            after("Remove one.exe from the list", Key::Return),
            "Remove two.exe from the list"
        );
        assert_eq!(r.ctl.borrow().settings().no_history_apps, ["two.exe"]);
    });
}

/// Reset puts the default shortcut back; another program has it, so its row must say it does not
/// work, also when the page is opened again.
#[test]
fn a_reset_shortcut_that_windows_refuses_is_not_shown_as_ready() {
    use snipdeck_app::hotkey_health::HotkeyHealth;
    on_ui_thread(|| {
        let r = rig();
        let theirs = Hotkeys::new_install().picker;
        r.host
            .hotkeys
            .borrow_mut()
            .taken
            .push(theirs.as_str().into());
        r.ui.invoke_hotkey_recorded(1, "Ctrl+Alt+K".into());
        assert_eq!(r.ctl.borrow().settings().hotkeys.picker, "Ctrl+Alt+K");
        r.ui.invoke_section_reset_requested(0);
        assert_eq!(r.ctl.borrow().settings().hotkeys.picker, theirs);
        assert_ne!(r.ui.get_hotkeys().row_data(1).unwrap().conflict, "");
        r.binding.opened();
        let health = r.ctl.borrow().hotkey_health(HotkeyAction::Picker);
        assert!(
            matches!(health, HotkeyHealth::Failed(_)),
            "{theirs} belongs to another program, the row says {health:?}"
        );
    });
}

/// "When Windows starts: Show the Panel" is written in the start-up entry; a reset of the section
/// must rewrite it as the choice itself does.
#[test]
fn a_reset_of_the_start_choice_rewrites_the_start_up_entry() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        assert_eq!(r.host.autostart_hidden.get(), Some(false));
        r.ui.invoke_section_reset_requested(3);
        assert!(!r.ctl.borrow().settings().panel_start_visible);
        assert_eq!(r.host.autostart_hidden.get(), Some(true), "the entry");
    });
}

/// The reset's Undo writes the entry back, and an entry that cannot be written stops the reset, as
/// it stops the choice.
#[test]
fn the_start_up_entry_follows_the_undo_of_a_reset_and_a_refused_one_changes_nothing() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        r.ui.invoke_section_reset_requested(3);
        r.ui.invoke_toast_undo();
        assert!(r.ctl.borrow().settings().panel_start_visible);
        assert_eq!(r.host.autostart_hidden.get(), Some(false), "undone");
        r.host.autostart_fails.set(true);
        r.ctl
            .borrow_mut()
            .update_settings(|s| s.panel_in_taskbar = !s.panel_in_taskbar);
        let before = r.ctl.borrow().settings().clone();
        r.ui.invoke_section_reset_requested(3);
        assert_eq!(r.host.autostart_hidden.get(), Some(false), "not written");
        assert!(
            *r.ctl.borrow().settings() == before,
            "a refused reset changes nothing"
        );
    });
}

fn tap(r: &Rig, text: &str) {
    use slint::platform::WindowEvent;
    let w = r.ui.window();
    w.dispatch_event(WindowEvent::KeyPressed { text: text.into() });
    w.dispatch_event(WindowEvent::KeyReleased { text: text.into() });
    slint::platform::update_timers_and_animations();
}

/// The warning is what must be read, so it comes before the path, which can be long.
#[test]
fn the_network_question_puts_its_warning_first_and_gives_the_keyboard_back() {
    on_ui_thread(|| {
        let r = rig();
        r.binding
            .import_file(PathBuf::from(r"\\nas\share\a.snipdeck"));
        slint::platform::update_timers_and_animations();
        let said = element(&r.ui, "Open a file from nas?", AccessibleRole::Groupbox)
            .accessible_description()
            .unwrap();
        assert!(
            said.starts_with("The file is on another computer"),
            "{said}"
        );
        element(&r.ui, "Cancel", AccessibleRole::Button).invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        tap(&r, "z");
        assert_eq!(r.ui.global::<SettingsFilter<'_>>().get_query(), "z");
    });
}

/// A second file changes the question, so the answer goes back to Cancel: Enter never opens.
#[test]
fn a_second_network_file_takes_the_focus_back_to_cancel() {
    on_ui_thread(|| {
        let r = rig();
        r.binding
            .import_file(PathBuf::from(r"\\nas\share\a.snipdeck"));
        slint::platform::update_timers_and_animations();
        tap(&r, "\t"); // Open
        r.binding
            .import_file(PathBuf::from(r"\\other\share\b.snipdeck"));
        slint::platform::update_timers_and_animations();
        tap(&r, "\n");
        assert!(!r.ui.get_import_open(), "Enter opened the second file");
        assert_eq!(r.ui.get_network_file_server(), "");
    });
}

/// Characters that turn the reading order around would show another name than the file's.
#[test]
fn the_network_question_does_not_let_a_name_reorder_itself() {
    on_ui_thread(|| {
        let r = rig();
        r.binding.import_file(PathBuf::from(
            "\\\\nas\\share\\a\u{202e}b\u{2066}c.snipdeck",
        ));
        assert_eq!(
            r.ui.get_network_file_path(),
            "\\\\nas\\share\\a\u{fffd}b\u{fffd}c.snipdeck"
        );
    });
}

/// Windows may take a while to answer (the Store version asks the user): what is done meanwhile
/// waits for it, and is not dropped or taken back.
#[test]
fn a_reset_during_a_start_up_write_is_written_after_it() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.host.autostart_hold.set(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        r.ui.invoke_section_reset_requested(3);
        r.host.answer();
        assert!(!r.ctl.borrow().settings().panel_start_visible);
        assert_eq!(r.host.autostart_hidden.get(), Some(true), "the entry");
    });
}

#[test]
fn an_undo_during_a_start_up_write_is_written_after_it() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        r.ui.invoke_section_reset_requested(3);
        r.host.autostart_hold.set(true);
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_toast_undo();
        r.host.answer();
        assert!(r.ctl.borrow().settings().panel_start_visible);
        assert_eq!(r.host.autostart_hidden.get(), Some(false), "the entry");
    });
}

/// The Store build asks the user and may take a while: a second flip is the newer wish.
#[test]
fn a_flip_during_a_start_up_write_is_the_one_that_stands() {
    on_ui_thread(|| {
        let r = rig();
        r.host.autostart_hold.set(true);
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_autostart_toggled(false);
        r.host.answer();
        assert_eq!(r.host.autostart.get(), Some(false));
        assert!(!r.ctl.borrow().settings().autostart);
        assert!(!r.ui.get_autostart());
    });
}

#[test]
fn a_refused_write_takes_back_its_own_wish_and_what_waited_is_still_done() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.host.autostart_hold.set(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        r.ui.invoke_autostart_toggled(false);
        r.host.refuse();
        assert!(!r.ctl.borrow().settings().panel_start_visible, "refused");
        assert_eq!(r.host.autostart.get(), Some(false), "what waited");
        assert!(!r.ctl.borrow().settings().autostart);
    });
}

#[test]
fn a_refused_write_does_not_take_away_the_undo_of_a_reset_made_meanwhile() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.host.autostart_hold.set(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        r.ui.invoke_section_reset_requested(3);
        r.host.refuse();
        assert_eq!(
            r.ui.get_toast_undo_label(),
            "Undo",
            "the reset's Undo stays"
        );
    });
}

#[test]
fn several_wishes_during_one_write_end_at_the_last_of_each() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.host.autostart_hold.set(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        r.ui.invoke_panel_start_visible_chosen(0);
        r.ui.invoke_autostart_toggled(false);
        r.ui.invoke_panel_start_visible_chosen(1);
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_autostart_toggled(false);
        r.host.answer();
        assert_eq!(r.host.autostart.get(), Some(false));
        assert!(!r.ctl.borrow().settings().autostart);
        assert!(r.ctl.borrow().settings().panel_start_visible);
    });
}

/// The write and what was asked meanwhile belong to the app, not to one Settings window.
#[test]
fn settings_opened_again_during_a_write_does_not_overtake_it() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.host.autostart_hold.set(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        r.ui.hide().expect("hide");
        let again = SettingsPage::new().expect("settings page");
        let host: Rc<dyn SettingsHost> = Rc::clone(&r.host) as Rc<dyn SettingsHost>;
        let _bound = Controller::bind_settings(&r.ctl, &again, None, host);
        again.show().expect("show");
        for _ in 0..SECTIONS {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
            slint::platform::update_timers_and_animations();
        }
        again.invoke_panel_start_visible_chosen(0);
        assert!(r.host.held.borrow().is_some(), "one write at a time");
        assert_eq!(r.host.autostart_hidden.get(), Some(true), "not written yet");
        r.host.answer();
        assert_eq!(r.host.autostart_hidden.get(), Some(true));
        assert!(!r.ctl.borrow().settings().panel_start_visible);
    });
}

/// The notice is there after a restart, until it is dismissed.
#[test]
fn the_set_aside_notice_is_written_with_the_settings() {
    on_ui_thread(|| {
        let r = rig();
        r.ctl.borrow_mut().keep_set_aside_notice(
            &snipdeck_app::toast::ToastMessage::LibrarySetAside {
                folder: "snipdeck.damaged-1".into(),
                has_backup: true,
            },
        );
        r.advance(10_000);
        r.ctl.borrow_mut().flush_settings().expect("write");
        let written = std::fs::read_to_string(r.settings_file()).expect("settings file");
        assert!(written.contains("snipdeck.damaged-1"), "{written}");
    });
}

/// The Undo on screen is for what that toast says, write or no write.
#[test]
fn an_undo_of_a_delete_does_not_wait_for_a_start_up_write() {
    on_ui_thread(|| {
        let r = rig();
        r.host.autostart_hold.set(true);
        r.ui.invoke_autostart_toggled(true);
        let before = r.ctl.borrow().model().rows().len();
        r.ctl.borrow_mut().delete_row(0);
        assert_eq!(r.ctl.borrow().model().rows().len(), before - 1);
        r.ui.invoke_toast_undo();
        assert_eq!(r.ctl.borrow().model().rows().len(), before, "at once");
        r.host.answer();
    });
}

/// A second reset leaves no whole reset to take back: a refusal takes back the choice alone.
#[test]
fn a_second_reset_during_a_refused_write_still_leaves_the_choice_and_the_entry_alike() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        r.host.autostart_hold.set(true);
        r.ui.invoke_section_reset_requested(3);
        r.ui.invoke_section_reset_requested(3);
        r.host.refuse();
        assert!(r.ctl.borrow().settings().panel_start_visible);
        assert_eq!(r.host.autostart_hidden.get(), Some(false));
    });
}

/// The toast "Settings reset" also shows in the Panel, Main and the small toast window: its Undo
/// there puts the machine back too, not only the file.
#[test]
fn an_undo_in_another_window_puts_the_old_shortcuts_and_start_up_entry_into_force() {
    on_ui_thread(|| {
        let r = rig();
        let host: Rc<dyn SettingsHost> = Rc::clone(&r.host) as Rc<dyn SettingsHost>;
        r.ui.invoke_hotkey_recorded(2, "Ctrl+Alt+J".into());
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_panel_start_visible_chosen(1);
        for section in [0, 3] {
            r.ui.invoke_section_reset_requested(section);
            r.ctl.borrow_mut().take_pending();
            r.ctl.borrow_mut().toast_action();
            let pending = r.ctl.borrow_mut().take_pending();
            assert!(
                pending.contains(&Effect::SettingsRestored(section)),
                "{pending:?}"
            );
            settings_binding::apply_restored_section(&r.ctl, &host, section);
        }
        assert!(
            r.host
                .hotkeys
                .borrow()
                .registered
                .iter()
                .any(|(_, chord)| chord.to_string() == "Ctrl+Alt+J")
        );
        assert_eq!(r.host.autostart_hidden.get(), Some(false), "the entry");
    });
}

/// Reset just after an error: its Undo is there at once, not parked until it is dead.
#[test]
fn a_reset_right_after_an_error_keeps_its_undo() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_panel_start_visible_chosen(1);
        r.ctl.borrow_mut().show_toast(snipdeck_app::toast::Toast {
            kind: snipdeck_app::toast::ToastKind::Danger,
            message: snipdeck_app::toast::ToastMessage::CannotOpenLog,
        });
        r.ui.invoke_section_reset_requested(3);
        assert!(r.ctl.borrow_mut().undo_settings_reset().is_some());
    });
}

/// Windows says no: the switch goes back, unless a newer flip is still to be written.
#[test]
fn a_refused_flip_goes_back_unless_a_newer_one_waits() {
    on_ui_thread(|| {
        let r = rig();
        r.host.autostart_hold.set(true);
        r.ui.invoke_autostart_toggled(true);
        assert!(r.ui.get_autostart(), "as asked while Windows is asking");
        r.host.refuse();
        assert!(!r.ui.get_autostart());
        assert!(!r.ctl.borrow().settings().autostart);
        r.host.autostart_hold.set(true);
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_autostart_toggled(true);
        r.host.autostart_hold.set(true);
        r.host.refuse();
        assert!(r.ui.get_autostart(), "the newer flip waits for its answer");
        r.host.answer();
        assert!(r.ctl.borrow().settings().autostart);
        assert_eq!(r.host.autostart.get(), Some(true));
    });
}

/// The welcome tour's switch takes its turn behind a write of Settings'.
#[test]
fn the_welcome_tour_does_not_overtake_a_start_up_write() {
    on_ui_thread(|| {
        let r = rig();
        let tour = snipdeck_ui::OnboardingWindow::new().expect("tour window");
        let host: Rc<dyn SettingsHost> = Rc::clone(&r.host) as Rc<dyn SettingsHost>;
        let _binding = Controller::bind_onboarding(&r.ctl, &tour, host);
        r.host.autostart_hold.set(true);
        r.ui.invoke_autostart_toggled(true);
        tour.invoke_autostart_toggled(false);
        assert_eq!(r.host.held.borrow().as_ref().map(|h| h.0), Some(true));
        r.host.autostart_hold.set(true);
        r.host.answer();
        r.host.answer();
        assert_eq!(r.host.autostart.get(), Some(false));
        assert!(!r.ctl.borrow().settings().autostart);
    });
}

/// What Windows granted to the tour is what a later refusal goes back to; and its notice is gone
/// once a flip is taken.
#[test]
fn the_welcome_tours_flip_is_remembered_and_its_notice_goes_with_the_next_one_taken() {
    on_ui_thread(|| {
        let r = rig();
        let tour = snipdeck_ui::OnboardingWindow::new().expect("tour window");
        let host: Rc<dyn SettingsHost> = Rc::clone(&r.host) as Rc<dyn SettingsHost>;
        let _binding = Controller::bind_onboarding(&r.ctl, &tour, host);
        tour.show().expect("show");
        r.host.autostart_hold.set(true);
        tour.invoke_autostart_toggled(true);
        r.ui.invoke_autostart_toggled(true);
        r.ui.invoke_autostart_toggled(false);
        r.host.autostart_hold.set(true);
        r.host.answer();
        r.host.refuse();
        assert!(r.ctl.borrow().settings().autostart, "Windows has it on");
        assert_eq!(r.host.autostart.get(), Some(true));

        r.host.autostart_hold.set(true);
        tour.invoke_autostart_toggled(false);
        r.host.refuse();
        assert!(!tour.get_notice().is_empty(), "the tour says so itself");
        tour.invoke_autostart_toggled(false);
        assert!(tour.get_notice().is_empty());
    });
}
