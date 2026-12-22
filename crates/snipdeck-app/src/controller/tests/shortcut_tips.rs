//! The one-time "Tip: <action> is <your chord>" toast: it names the chord in the settings (not the
//! default), says so when there is none or another app holds it, and comes once per action.

use super::*;
use crate::commands::Command;
use crate::host::{HotkeyFailure, HotkeyProblem};
use crate::settings::Hotkeys;
use crate::toast::ShortcutState;

fn tip(w: &World) -> Option<ToastMessage> {
    w.ctl
        .view()
        .toast
        .map(|t| t.message)
        .filter(|m| matches!(m, ToastMessage::ShortcutTip { .. }))
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "compared against the Option the toast slot holds"
)]
fn tip_of(action: HotkeyAction, state: ShortcutState) -> Option<ToastMessage> {
    Some(ToastMessage::ShortcutTip { action, state })
}

fn put_on_clipboard(w: &mut World, text: &str) {
    w.ctl.services.clipboard.written.push(
        snipdeck_platform::payload::Payload::new(vec![Data::Text(text.into())]).expect("payload"),
    );
}

/// Ends the toast on screen, as its timeline would; one that was waiting behind it then shows.
fn let_toast_end(w: &mut World) {
    let Some(seq) = w.ctl.view().toast.map(|t| t.seq) else {
        return;
    };
    for _ in 0..20 {
        if w.ctl.view().toast.is_none_or(|t| t.seq != seq) {
            return;
        }
        let _ = w.ctl.toast_tick(seq);
    }
    panic!("a toast must end");
}

fn world_with_hotkeys(hotkeys: Hotkeys) -> World {
    world_with(
        Some(outlook()),
        Settings {
            panel_pinned: true,
            hotkeys,
            ..Settings::new_install()
        },
    )
}

/// An install from before the new defaults: the chord it kept is what it must be told.
fn old_install() -> Hotkeys {
    Hotkeys {
        toggle_panel: "Ctrl+Alt+Space".into(),
        paste_next: "Ctrl+Alt+V".into(),
        ..Hotkeys::new_install()
    }
}

#[test]
fn the_tip_names_the_chord_in_the_settings_not_the_default() {
    let mut w = world_with_hotkeys(old_install());
    let _ = w.ctl.on_tray(TrayEvent::OpenPanel);
    assert_eq!(
        tip(&w),
        tip_of(
            HotkeyAction::TogglePanel,
            ShortcutState::Set("Ctrl+Alt+Space".into())
        )
    );
    assert_ne!(
        Hotkeys::new_install().toggle_panel,
        "Ctrl+Alt+Space",
        "the fixture really differs from the default"
    );
}

#[test]
fn the_tip_comes_once_per_action_and_then_never_again() {
    let mut w = world();
    let _ = w.ctl.on_tray(TrayEvent::OpenPanel);
    assert!(tip(&w).is_some());
    assert!(
        w.ctl
            .settings()
            .shortcut_tips_shown
            .contains(&"panel".to_owned())
    );
    let_toast_end(&mut w);
    let _ = w.ctl.on_tray(TrayEvent::OpenPanel);
    assert_eq!(tip(&w), None, "not a second time");
    // The Picker is another action: it has its own tip.
    let _ = w.ctl.on_tray(TrayEvent::OpenPicker);
    assert_eq!(
        tip(&w),
        tip_of(
            HotkeyAction::Picker,
            ShortcutState::Set(Hotkeys::new_install().picker)
        )
    );
}

#[test]
fn a_tip_already_taught_stays_taught_across_a_restart() {
    let mut w = world();
    let _ = w.ctl.on_tray(TrayEvent::OpenPanel);
    let saved = Settings::from_json(&w.ctl.settings().to_json());
    let mut again = world_with(Some(outlook()), saved);
    let _ = again.ctl.on_tray(TrayEvent::OpenPanel);
    assert_eq!(tip(&again), None);
}

#[test]
fn pressing_the_hotkey_teaches_nothing_the_user_already_knows_it() {
    let mut w = world();
    let _ = w.ctl.on_hotkey(HotkeyAction::TogglePanel);
    let _ = w.ctl.on_hotkey(HotkeyAction::Picker);
    assert_eq!(tip(&w), None);
    assert_eq!(w.ctl.settings().shortcut_tips_shown, Vec::<String>::new());
}

#[test]
fn an_action_with_no_chord_says_so_and_points_to_settings() {
    let mut w = world_with_hotkeys(Hotkeys {
        picker: String::new(),
        ..Hotkeys::new_install()
    });
    let _ = w.ctl.on_tray(TrayEvent::OpenPicker);
    assert_eq!(tip(&w), tip_of(HotkeyAction::Picker, ShortcutState::NotSet));
}

#[test]
fn a_chord_another_app_holds_is_said_to_be_taken() {
    let mut w = world_with_hotkeys(old_install());
    w.ctl.report_hotkey_problems(&[HotkeyProblem {
        action: HotkeyAction::TogglePanel,
        chord: "Ctrl+Alt+Space".into(),
        failure: HotkeyFailure::InUse,
    }]);
    let_toast_end(&mut w);
    let _ = w.ctl.on_tray(TrayEvent::OpenPanel);
    assert_eq!(
        tip(&w),
        tip_of(
            HotkeyAction::TogglePanel,
            ShortcutState::Taken("Ctrl+Alt+Space".into())
        )
    );
}

#[test]
fn the_palette_and_the_capture_button_teach_too() {
    let mut w = world_with_hotkeys(Hotkeys {
        capture: "Ctrl+Shift+K".into(),
        ..Hotkeys::new_install()
    });
    w.ctl.run_command(Command::OpenPicker, 0);
    assert_eq!(
        tip(&w),
        tip_of(
            HotkeyAction::Picker,
            ShortcutState::Set(Hotkeys::new_install().picker)
        )
    );
    let_toast_end(&mut w);
    // Quick capture has a toast of its own ("Saved to ..." here); the tip waits for it.
    put_on_clipboard(&mut w, "something to keep");
    w.ctl.quick_capture_clicked();
    assert_eq!(tip(&w), None, "the result of the capture comes first");
    let_toast_end(&mut w);
    assert_eq!(
        tip(&w),
        tip_of(
            HotkeyAction::Capture,
            ShortcutState::Set("Ctrl+Shift+K".into())
        )
    );
}

#[test]
fn an_old_settings_file_is_taught_its_own_chord() {
    // The report that started this: an install from before the new defaults, Paste next on Ctrl+Alt+V.
    let old = Settings::from_json(
        r#"{"hotkeys":{"toggle_panel":"Ctrl+Alt+Space","paste_next":"Ctrl+Alt+V"},"panel_pinned":true}"#,
    );
    assert_eq!(old.shortcut_tips_shown, Vec::<String>::new());
    let mut w = world_with(Some(outlook()), old);
    w.ctl.run_command(Command::PasteNext, 0);
    if tip(&w).is_none() {
        let_toast_end(&mut w);
    }
    assert_eq!(
        tip(&w),
        tip_of(
            HotkeyAction::PasteNext,
            ShortcutState::Set("Ctrl+Alt+V".into())
        ),
        "the tip waits behind the result of the paste, and names the chord the file has"
    );
    assert_eq!(
        w.ctl.shortcut_state(HotkeyAction::PasteNext),
        ShortcutState::Set("Ctrl+Alt+V".into())
    );
}

#[test]
fn a_chord_that_could_not_be_registered_is_not_working_and_one_the_user_changed_is_fine() {
    let mut w = world_with_hotkeys(old_install());
    w.ctl.report_hotkey_problems(&[HotkeyProblem {
        action: HotkeyAction::PasteNext,
        chord: "Ctrl+Alt+V".into(),
        failure: HotkeyFailure::OwnAction,
    }]);
    assert_eq!(
        w.ctl.shortcut_state(HotkeyAction::PasteNext),
        ShortcutState::NotWorking("Ctrl+Alt+V".into())
    );
    // The problem was for the chord that was set then; a new chord is not blamed for it.
    w.ctl
        .update_settings(|s| s.hotkeys.paste_next = "Ctrl+Shift+U".into());
    assert_eq!(
        w.ctl.shortcut_state(HotkeyAction::PasteNext),
        ShortcutState::Set("Ctrl+Shift+U".into())
    );
}

#[test]
fn a_capture_click_with_nothing_to_capture_keeps_the_tip_for_later() {
    let mut w = world_with_hotkeys(Hotkeys {
        capture: "Ctrl+Shift+K".into(),
        ..Hotkeys::new_install()
    });
    w.ctl.quick_capture_clicked();
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::NothingToCapture)
    );
    let_toast_end(&mut w);
    assert_eq!(tip(&w), None, "nothing was captured, so nothing is taught");
    put_on_clipboard(&mut w, "now there is text");
    w.ctl.quick_capture_clicked();
    let_toast_end(&mut w);
    assert_eq!(
        tip(&w),
        tip_of(
            HotkeyAction::Capture,
            ShortcutState::Set("Ctrl+Shift+K".into())
        ),
        "the tip comes with the first capture that saves"
    );
}

/// A stack with two items pasted, so Back and Restart have somewhere to go.
fn two_pasted(w: &mut World) {
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.paste_next();
    w.ctl.drain_paste();
    let_toast_end(w);
    w.ctl.paste_next();
    w.ctl.drain_paste();
    let_toast_end(w);
}

#[test]
fn the_stack_bars_back_and_restart_buttons_teach_their_own_chords() {
    let mut w = world_with_hotkeys(Hotkeys {
        paste_back: "Ctrl+Shift+B".into(),
        ..Hotkeys::new_install()
    });
    two_pasted(&mut w);
    // Back has a chord; Restart has none, and says so.
    w.ctl.stack_back_clicked();
    assert_eq!(
        tip(&w),
        tip_of(
            HotkeyAction::PasteBack,
            ShortcutState::Set("Ctrl+Shift+B".into())
        )
    );
    let_toast_end(&mut w);
    w.ctl.stack_restart_clicked();
    assert_eq!(
        tip(&w),
        tip_of(HotkeyAction::PasteRestart, ShortcutState::NotSet)
    );
    // Once each: a second click teaches nothing.
    let_toast_end(&mut w);
    two_pasted(&mut w);
    w.ctl.stack_back_clicked();
    let_toast_end(&mut w);
    assert_eq!(tip(&w), None);
}

#[test]
fn the_back_hotkey_itself_teaches_nothing() {
    let mut w = world_with_hotkeys(Hotkeys {
        paste_back: "Ctrl+Shift+B".into(),
        ..Hotkeys::new_install()
    });
    two_pasted(&mut w);
    let _ = w.ctl.on_hotkey(HotkeyAction::PasteBack);
    let_toast_end(&mut w);
    assert_eq!(tip(&w), None);
    assert_eq!(w.ctl.settings().shortcut_tips_shown, Vec::<String>::new());
}
