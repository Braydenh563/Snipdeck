//! The tray, the foreground, blur hiding and closing windows.

use super::*;

// ---- The tray ----------------------------------------------------------------------------

pub(super) fn with_tray(w: &mut World) {
    w.ctl.on_tray(TrayEvent::IconPresent(true));
}

#[test]
fn the_tray_toggles_the_panel_and_open_panel_always_shows_it() {
    let mut w = world();
    assert_eq!(w.ctl.on_tray(TrayEvent::TogglePanel), [Effect::HidePanel]);
    assert!(!w.ctl.visible());
    w.targets.set(None);
    assert_eq!(w.ctl.on_tray(TrayEvent::TogglePanel), [Effect::ShowPanel]);
    assert_eq!(
        w.ctl.view().footer,
        Footer::Copies,
        "the Target is read when the tray shows the Panel"
    );
    assert_eq!(w.ctl.on_tray(TrayEvent::OpenPanel), [Effect::ShowPanel]);
    assert!(w.ctl.visible());
}

#[test]
fn a_panel_whose_window_is_gone_is_shown_by_the_next_toggle_not_hidden() {
    let mut w = world();
    assert!(w.ctl.visible());
    w.ctl.panel_window_gone();
    assert!(!w.ctl.visible());
    assert_eq!(
        w.ctl.on_hotkey(HotkeyAction::TogglePanel),
        [Effect::ShowPanel]
    );
    // Shown for real: the next press hides it (the toggle).
    assert_eq!(
        w.ctl.on_hotkey(HotkeyAction::TogglePanel),
        [Effect::HidePanel]
    );
}

#[test]
fn the_tray_menu_opens_the_picker() {
    let mut w = world();
    assert!(w.ctl.picker().is_none());
    assert_eq!(w.ctl.on_tray(TrayEvent::OpenPicker), []);
    assert!(w.ctl.picker().is_some());
}

#[test]
fn the_tray_menu_opens_help_on_the_tips_tab() {
    let mut w = world();
    assert_eq!(
        w.ctl.on_tray(TrayEvent::Tips),
        [Effect::OpenHelp(crate::controller::HelpTopic::Tips)]
    );
}

#[test]
fn the_tray_menu_reaches_settings_and_troubleshooting() {
    let mut w = world();
    assert_eq!(w.ctl.on_tray(TrayEvent::Settings), [Effect::OpenSettings]);
    assert_eq!(
        w.ctl.on_tray(TrayEvent::Help),
        [Effect::OpenHelp(crate::controller::HelpTopic::Troubleshoot)]
    );
}

#[test]
fn the_tray_menu_opens_snipdeck_and_quits() {
    let mut w = world();
    assert_eq!(
        w.ctl.on_tray(TrayEvent::OpenSnipdeck),
        [Effect::OpenMainWindow]
    );
    assert_eq!(w.ctl.on_tray(TrayEvent::Quit), [Effect::Quit]);
    assert!(w.ctl.visible(), "quitting does not pretend to hide first");
}

#[test]
fn pause_hotkeys_asks_the_host_and_silences_hotkeys_that_were_already_queued() {
    let mut w = world();
    assert_eq!(
        w.ctl.on_tray(TrayEvent::HotkeysPaused(true)),
        [Effect::SetHotkeysPaused(true)]
    );
    assert!(w.ctl.hotkeys_paused());
    assert_eq!(w.ctl.on_hotkey(HotkeyAction::TogglePanel), Vec::new());
    assert_eq!(w.ctl.on_hotkey(HotkeyAction::Picker), Vec::new());
    assert!(w.ctl.visible());
    assert_eq!(
        w.ctl.on_tray(TrayEvent::HotkeysPaused(false)),
        [Effect::SetHotkeysPaused(false)]
    );
    assert_eq!(
        w.ctl.on_hotkey(HotkeyAction::TogglePanel),
        [Effect::HidePanel]
    );
}

#[test]
fn a_second_launch_opens_the_main_window_when_the_panel_is_already_up() {
    let mut w = world();
    assert_eq!(w.ctl.second_launch(), [Effect::OpenMainWindow]);
    w.ctl.hide();
    assert_eq!(w.ctl.second_launch(), [Effect::ShowPanel]);
    assert!(w.ctl.visible());
}

#[test]
fn closing_the_panel_hides_it_when_a_tray_icon_can_bring_it_back() {
    let mut w = world();
    with_tray(&mut w);
    assert_eq!(w.ctl.close(), [Effect::HidePanel]);
    assert!(!w.ctl.visible());
    assert_eq!(w.ctl.on_tray(TrayEvent::TogglePanel), [Effect::ShowPanel]);
}

#[test]
fn closing_the_panel_quits_without_a_tray_icon_or_with_close_to_tray_off() {
    let mut w = world();
    assert_eq!(w.ctl.close(), [Effect::Quit], "no tray icon to return from");
    assert!(w.ctl.visible());

    let mut w = world_with(
        None,
        Settings {
            close_to_tray: false,
            ..Settings::default()
        },
    );
    with_tray(&mut w);
    assert_eq!(w.ctl.close(), [Effect::Quit]);
}

/// An unpinned Panel that has been up for a second, with the default settings.
fn unpinned_world(settings: Settings) -> World {
    let mut w = world_with(Some(outlook()), settings);
    with_tray(&mut w);
    w.ctl.set_on_top(false);
    w.clock.set(at("2026-10-17T10:30:01Z"));
    w
}

#[test]
fn an_unpinned_panel_hides_when_another_app_takes_the_foreground() {
    let mut w = unpinned_world(Settings::default());
    w.targets.set(Some(outlook()));
    assert_eq!(w.ctl.on_foreground_changed(), [Effect::HidePanel]);
    assert!(!w.ctl.visible());
    // Hidden already: a later change has nothing to hide.
    assert_eq!(w.ctl.on_foreground_changed(), []);
}

#[test]
fn a_pinned_panel_is_topmost_unless_a_snipdeck_window_other_than_main_is_active() {
    let mut w = unpinned_world(Settings::default());
    assert!(!w.ctl.view().topmost, "unpinned: never topmost");
    w.ctl.set_on_top(true);
    assert!(w.ctl.view().topmost);
    w.ctl.set_own_focus(OwnFocus::Other);
    assert!(
        !w.ctl.view().topmost,
        "an editor or Settings can cover the Panel"
    );
    assert!(w.ctl.view().on_top, "the pin button stays pressed");
    w.ctl.set_own_focus(OwnFocus::Elsewhere);
    assert!(
        w.ctl.view().topmost,
        "back on top once focus is in another app"
    );
    w.ctl.set_on_top(false);
    w.ctl.set_own_focus(OwnFocus::Other);
    w.ctl.set_own_focus(OwnFocus::Elsewhere);
    assert!(!w.ctl.view().topmost);
}

#[test]
fn main_never_covers_a_shown_pinned_panel() {
    // Owner 2026-12-07: the Panel vanished behind Main while Main's Panel button read "shown".
    let mut w = unpinned_world(Settings::default());
    w.ctl.set_on_top(true);
    assert_eq!(w.ctl.set_own_focus(OwnFocus::Main), []);
    assert!(
        w.ctl.view().topmost,
        "a pinned Panel stays topmost over Main"
    );
    assert_eq!(w.ctl.view().own_focus, OwnFocus::Main);
    // Main opens an editor: that window may cover the Panel; back to Main, the Panel is on top.
    w.ctl.set_own_focus(OwnFocus::Other);
    assert!(!w.ctl.view().topmost);
    assert_eq!(w.ctl.set_own_focus(OwnFocus::Main), []);
    assert!(w.ctl.view().topmost);
}

#[test]
fn main_taking_the_focus_raises_a_shown_unpinned_panel_above_it() {
    let mut w = unpinned_world(Settings::default());
    assert!(w.ctl.visible());
    assert_eq!(w.ctl.set_own_focus(OwnFocus::Main), [Effect::RaisePanel]);
    assert!(
        !w.ctl.view().topmost,
        "unpinned: above Main, not above every app"
    );
    // Main again (focus passed within it): nothing new to raise.
    assert_eq!(w.ctl.set_own_focus(OwnFocus::Main), []);
    // From an editor back to Main: the Panel comes over Main again.
    w.ctl.set_own_focus(OwnFocus::Other);
    assert_eq!(w.ctl.set_own_focus(OwnFocus::Main), [Effect::RaisePanel]);
    // Another Snipdeck window or another app raises nothing.
    assert_eq!(w.ctl.set_own_focus(OwnFocus::Other), []);
    assert_eq!(w.ctl.set_own_focus(OwnFocus::Elsewhere), []);
}

#[test]
fn main_raised_without_the_focus_puts_a_shown_unpinned_panel_over_it() {
    let mut w = unpinned_world(Settings::default());
    assert_eq!(w.ctl.main_raised(), [Effect::RaisePanel]);
    w.ctl.set_on_top(true);
    assert_eq!(w.ctl.main_raised(), [], "pinned: topmost already");
    w.ctl.set_on_top(false);
    w.ctl.hide();
    assert_eq!(w.ctl.main_raised(), [], "hidden: stays hidden");
}

#[test]
fn main_taking_the_focus_raises_no_hidden_panel() {
    let mut w = unpinned_world(Settings::default());
    w.ctl.hide();
    assert_eq!(w.ctl.set_own_focus(OwnFocus::Main), []);
    assert!(!w.ctl.visible(), "the Panel button's state stays honest");
}

fn reveal_first_row(w: &mut World) {
    let id = w.ids[0];
    make_sensitive(w, id);
    w.ctl.refresh_panel().expect("refresh");
    w.ctl.reveal_row(0, true);
    assert_eq!(w.ctl.view().revealed, Some(0), "held: the row is revealed");
}

#[test]
fn a_held_reveal_ends_when_the_foreground_changes() {
    // Alt+Tab away from a pinned Panel: the Space release goes to the other window.
    let mut w = unpinned_world(Settings::default());
    w.ctl.set_on_top(true);
    reveal_first_row(&mut w);
    assert_eq!(w.ctl.on_foreground_changed(), []);
    assert_eq!(w.ctl.view().revealed, None);
    assert!(w.ctl.visible(), "pinned: the Panel stays, hidden text");
}

#[test]
fn a_held_reveal_ends_when_a_snipdeck_window_takes_the_focus() {
    let mut w = unpinned_world(Settings::default());
    w.ctl.set_on_top(true);
    reveal_first_row(&mut w);
    w.ctl.set_own_focus(OwnFocus::Other);
    assert_eq!(w.ctl.view().revealed, None);
}

#[test]
fn a_held_reveal_ends_when_the_panel_hides() {
    let mut w = unpinned_world(Settings::default());
    reveal_first_row(&mut w);
    w.ctl.hide();
    assert_eq!(w.ctl.view().revealed, None);
}

#[test]
fn a_pinned_panel_stays() {
    let mut w = unpinned_world(Settings::default());
    w.ctl.set_on_top(true);
    assert_eq!(w.ctl.on_foreground_changed(), []);
    assert!(w.ctl.visible());
}

#[test]
fn with_the_setting_off_the_panel_stays() {
    let mut w = unpinned_world(Settings {
        panel_hide_on_blur: false,
        ..Settings::default()
    });
    assert_eq!(w.ctl.on_foreground_changed(), []);
    assert!(w.ctl.visible());
}

#[test]
fn the_tray_or_desktop_taking_the_foreground_does_not_hide_the_panel() {
    let mut w = unpinned_world(Settings::default());
    // The tracker reports no Target for the tray, the taskbar or the desktop.
    w.targets.set(None);
    assert_eq!(w.ctl.on_foreground_changed(), []);
    assert!(w.ctl.visible());
}

#[test]
fn a_foreground_change_right_after_show_is_ignored() {
    let mut w = unpinned_world(Settings::default());
    w.ctl.hide();
    w.clock.set(at("2026-10-17T10:31:00Z"));
    assert_eq!(w.ctl.show(), [Effect::ShowPanel]);
    w.clock.set(at("2026-10-17T10:31:00.400Z"));
    assert_eq!(
        w.ctl.on_foreground_changed(),
        [],
        "400 ms is still the grace"
    );
    w.clock.set(at("2026-10-17T10:31:00.401Z"));
    assert_eq!(w.ctl.on_foreground_changed(), [Effect::HidePanel]);
}

#[test]
fn the_picker_open_blocks_the_hide() {
    let mut w = unpinned_world(Settings::default());
    w.ctl.open_picker();
    assert_eq!(w.ctl.on_foreground_changed(), []);
    assert!(w.ctl.visible());
}

#[test]
fn a_foreground_change_still_updates_the_footer() {
    let mut w = unpinned_world(Settings {
        panel_hide_on_blur: false,
        ..Settings::default()
    });
    w.targets.set(None);
    let _ = w.ctl.on_foreground_changed();
    assert_eq!(w.ctl.view().footer, Footer::Copies);
}

/// `keep`: "Keep running in the tray"; `main`: the Main window is on screen.
fn closing_world(keep: bool, tray: bool, main: bool) -> World {
    let mut w = world_with(
        Some(outlook()),
        Settings {
            close_to_tray: keep,
            ..Settings::default()
        },
    );
    if tray {
        with_tray(&mut w);
    }
    w.ctl.set_main_up(move || main);
    w
}

/// The cases in which nothing in the tray keeps the app.
const NO_TRAY: [(bool, bool); 3] = [(true, false), (false, true), (false, false)];

#[test]
fn closing_one_window_never_ends_the_app_while_the_other_is_up() {
    for (keep, tray) in NO_TRAY {
        let mut w = closing_world(keep, tray, true);
        assert_eq!(w.ctl.close_main(), Closing::Hide, "the Panel is up");
        assert_eq!(w.ctl.close(), [Effect::HidePanel], "Main is up");
        assert!(!w.ctl.visible());
        let toast = w.ctl.toast.as_ref().map(|t| &t.toast.message);
        assert_eq!(toast, None, "no word about a tray that is not there");
    }
}

#[test]
fn closing_the_last_window_ends_the_app_unless_the_tray_keeps_it() {
    for (keep, tray) in NO_TRAY {
        assert_eq!(closing_world(keep, tray, false).ctl.close(), [Effect::Quit]);
        let mut w = closing_world(keep, tray, true);
        w.ctl.hide();
        assert_eq!(w.ctl.close_main(), Closing::Quit);
    }
    let mut w = closing_world(true, true, false);
    assert_eq!(w.ctl.close(), [Effect::HidePanel]);
    assert_eq!(w.ctl.close_main(), Closing::Hide);
}

#[test]
fn closing_the_last_window_never_ends_the_app_over_an_open_editor() {
    let mut w = closing_world(false, false, false);
    w.ctl.open_item_editor(w.ids[0]);
    let raised = |w: &World| w.ctl.item_editor_view().expect("open").raise;
    let before = raised(&w);
    assert_eq!(w.ctl.close(), []);
    assert_eq!(raised(&w), before + 1, "the editor comes to the front");
    w.ctl.hide();
    assert_eq!(w.ctl.close_main(), Closing::Stay);
    w.ctl.item_editor_cancel();
    w.ctl.main_edit_list(0);
    assert_eq!(
        w.ctl.close_main(),
        Closing::Stay,
        "a list editor counts too"
    );
    let editor = w.ctl.main_screen().editor.expect("open");
    assert_eq!(editor.raise, 1);
    w.ctl.main_editor_close();
    assert_eq!(w.ctl.close_main(), Closing::Quit);
}

/// With nothing in the tray to bring a window back, a Panel that hid by itself would leave Snipdeck
/// running with no window at all.
#[test]
fn the_last_window_never_hides_by_itself_when_closing_it_would_end_the_app() {
    let shown = |keep, tray, main| {
        let mut w = closing_world(keep, tray, main);
        w.ctl.update_settings(|s| s.panel_hide_after_use = true);
        w.ctl.set_on_top(false);
        w.clock.set(at("2026-10-17T10:30:01Z"));
        w
    };
    let used = UseResult::Done(UseOutcome::Pasted);
    for (keep, tray) in NO_TRAY {
        // Main is closed while the Panel is up, then the user clicks elsewhere, then pastes.
        let main = std::rc::Rc::new(std::cell::Cell::new(true));
        let mut w = shown(keep, tray, true);
        let up = std::rc::Rc::clone(&main);
        w.ctl.set_main_up(move || up.get());
        assert_eq!(w.ctl.close_main(), Closing::Hide);
        main.set(false);
        assert_eq!(w.ctl.on_foreground_changed(), []);
        assert_eq!(w.ctl.after_use(&used), []);
        // An editor is not a window that stays: closing it must not leave nothing either.
        w.ctl.open_item_editor(w.ids[0]);
        assert_eq!(w.ctl.on_foreground_changed(), []);
        w.ctl.item_editor_cancel();
        assert!(w.ctl.visible());
        assert_eq!(w.ctl.close(), [Effect::Quit], "the user closes it");

        // With Main on screen the Panel is not the last window.
        assert_eq!(
            shown(keep, tray, true).ctl.on_foreground_changed(),
            [Effect::HidePanel]
        );
        assert_eq!(
            shown(keep, tray, true).ctl.after_use(&used),
            [Effect::HidePanel]
        );
    }
    let mut w = shown(true, true, false);
    assert_eq!(w.ctl.on_foreground_changed(), [Effect::HidePanel]);
}

#[test]
fn real_tray_clicks_on_the_fake_reach_the_controller() {
    use snipdeck_platform::{testing::FakeTray, tray::Tray, tray::TrayEntry};
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = std::sync::Mutex::new(tx);
    let mut tray = FakeTray::new("Snipdeck", move |e| {
        let _ = tx.lock().expect("lock").send(e);
    });
    let mut w = world();

    // Drain what the user did to the icon into the controller, as the app's UI thread does.
    let pump = |w: &mut World| {
        rx.try_iter()
            .flat_map(|event| w.ctl.on_tray(event))
            .collect::<Vec<_>>()
    };
    tray.show().expect("show");
    assert_eq!(pump(&mut w), [], "the icon appearing needs no effect");
    assert_eq!(w.ctl.close(), [Effect::HidePanel], "but now closing hides");
    assert_eq!(w.ctl.show(), [Effect::ShowPanel]);
    tray.left_click();
    assert_eq!(pump(&mut w), [Effect::HidePanel]);
    tray.left_click();
    assert_eq!(pump(&mut w), [Effect::ShowPanel]);
    assert!(tray.right_click().is_some());
    tray.pick(TrayEntry::PauseHotkeys);
    assert_eq!(pump(&mut w), [Effect::SetHotkeysPaused(true)]);
    assert!(tray.hotkeys_paused(), "the menu check follows");
    tray.pick(TrayEntry::OpenSnipdeck);
    tray.pick(TrayEntry::Quit);
    assert_eq!(pump(&mut w), [Effect::OpenMainWindow, Effect::Quit]);
}

/// A controller wired to a `FakeTray` the way the app wires the real one: every event the
/// tray emits is queued and then handed to `on_tray`.
struct Wired {
    w: World,
    tray: snipdeck_platform::testing::FakeTray,
    rx: std::sync::mpsc::Receiver<TrayEvent>,
}

impl Wired {
    fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let tray = snipdeck_platform::testing::FakeTray::new("Snipdeck", move |e| {
            let _ = tx.lock().expect("lock").send(e);
        });
        Self {
            w: world(),
            tray,
            rx,
        }
    }

    fn pump(&mut self) {
        for event in self.rx.try_iter() {
            self.w.ctl.on_tray(event);
        }
    }

    fn close(&mut self) -> Vec<Effect> {
        self.pump();
        self.w.ctl.close()
    }
}

#[test]
fn a_failed_first_show_then_explorer_starting_lets_close_hide() {
    use snipdeck_platform::tray::Tray;
    let mut t = Wired::new();
    t.tray.set_fail_show(true);
    let mut tray = t.tray.clone();
    assert!(tray.show().is_err());
    assert_eq!(
        t.close(),
        [Effect::Quit],
        "no icon yet: nothing to return from"
    );

    t.tray.set_fail_show(false);
    t.tray.taskbar_created();
    assert!(t.tray.visible());
    assert_eq!(t.close(), [Effect::HidePanel], "the icon appeared later");
}

#[test]
fn explorer_restarting_without_taking_the_icon_back_makes_close_quit() {
    use snipdeck_platform::tray::Tray;
    let mut t = Wired::new();
    let mut tray = t.tray.clone();
    tray.show().expect("show");
    assert_eq!(t.close(), [Effect::HidePanel]);

    // Explorer restarts and the icon cannot be added again: no icon, so Esc must not hide
    // the Panel into nothing.
    t.tray.set_fail_show(true);
    t.tray.taskbar_created();
    assert!(!t.tray.visible());
    assert_eq!(t.close(), [Effect::Quit]);

    t.tray.set_fail_show(false);
    t.tray.taskbar_created();
    assert_eq!(t.close(), [Effect::HidePanel], "back again");
}

#[test]
fn hiding_the_icon_makes_close_quit() {
    use snipdeck_platform::tray::Tray;
    let mut t = Wired::new();
    let mut tray = t.tray.clone();
    tray.show().expect("show");
    tray.hide().expect("hide");
    assert_eq!(t.close(), [Effect::Quit]);
}

#[test]
fn the_pin_is_remembered_in_the_settings_and_restored() {
    let mut w = world_with(Some(outlook()), Settings::default());
    assert!(w.ctl.view().on_top, "pinned to begin with");
    w.ctl.set_on_top(false);
    assert!(!w.ctl.settings().panel_pinned);
    let saved = w.ctl.settings().clone();
    let w = world_with(Some(outlook()), saved);
    assert!(!w.ctl.view().on_top, "a later start keeps it unpinned");
}

// ---- Alt+Tab to the Panel ------------------------------------------------------------------

/// The Panel is on screen with a taskbar button and the user reaches it with Alt+Tab. The
/// tracker leaves the Target alone when the Panel (or the switcher) takes the foreground, so the
/// source still answers with the app the user came from.
#[test]
fn a_panel_reached_with_alt_tab_still_pastes_into_the_app_before_it() {
    let mut w = unpinned_world(Settings {
        panel_in_taskbar: true,
        panel_hide_on_blur: false,
        ..Settings::default()
    });
    // Alt+Tab: the switcher and then the Panel take the foreground; neither is a Target.
    assert_eq!(w.ctl.on_foreground_changed(), []);
    assert_eq!(w.ctl.on_foreground_changed(), []);
    assert!(w.ctl.visible(), "Alt+Tab does not hide the Panel");
    assert_eq!(
        w.ctl.view().footer,
        Footer::PastesInto {
            app: "Outlook".into(),
            title: "New message".into()
        }
    );
    assert_eq!(
        w.ctl.activate_row(0, UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
    assert_eq!(w.targets.refocus_count(), 1, "the keys go to Outlook");
    w.ctl.drain_paste();
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::Pasted {
            item: "One".into(),
            app: "Outlook".into()
        }
    );
}

/// Esc, the close button and the hotkey all end in a hide, and the host hands the focus back to
/// the Target while the Panel still holds it (`Effect::HidePanel`), however the Panel got it.
#[test]
fn esc_and_the_hotkey_hide_a_panel_that_alt_tab_activated() {
    let mut w = unpinned_world(Settings {
        panel_in_taskbar: true,
        panel_hide_on_blur: false,
        ..Settings::default()
    });
    assert_eq!(w.ctl.on_foreground_changed(), []);
    assert_eq!(
        w.ctl.on_hotkey(HotkeyAction::TogglePanel),
        [Effect::HidePanel]
    );
    assert!(!w.ctl.visible());
    assert_eq!(
        w.ctl.on_hotkey(HotkeyAction::TogglePanel),
        [Effect::ShowPanel]
    );
    assert_eq!(w.ctl.on_foreground_changed(), []);
    assert_eq!(w.ctl.hide(), [Effect::HidePanel], "Esc");
    assert!(!w.ctl.visible());
}

/// Owner, 2026-12-20: the tray names the global shortcuts; a changed one reaches it at once.
#[test]
fn the_tray_is_told_when_a_global_shortcut_changes_and_only_then() {
    use std::{cell::RefCell, rc::Rc};
    let mut w = world();
    let told: Rc<RefCell<Vec<snipdeck_platform::tray::TrayChords>>> = Rc::default();
    w.ctl.set_tray_chords_sink({
        let told = Rc::clone(&told);
        move |hotkeys| told.borrow_mut().push(crate::wording::tray_chords(hotkeys))
    });
    w.ctl
        .update_settings(|s| s.close_to_tray = !s.close_to_tray);
    assert_eq!(told.borrow().len(), 0, "another setting: nothing to tell");
    w.ctl
        .update_settings(|s| s.hotkeys.picker = "Ctrl+Alt+P".into());
    w.ctl.update_settings(|s| s.hotkeys.capture = String::new());
    let told = told.borrow();
    assert_eq!(told.len(), 2);
    assert_eq!(told[0].picker.as_deref(), Some("Ctrl+Alt+P"));
    assert_eq!(told[1].picker.as_deref(), Some("Ctrl+Alt+P"));
    assert_eq!(told[1].panel.as_deref(), Some("Ctrl+Shift+Y"));
}
