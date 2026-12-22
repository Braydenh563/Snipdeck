//! The start-up failure window (audit A1-2), by keyboard and by name: it opens with the focus on
//! Quit (the answer that changes nothing), offers a restore only when the host says one can help,
//! asks once more before a restore, and every control fits the window at every text size.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::RefCell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use i_slint_core::{
    accessibility::AccessibleStringProperty,
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::{StartupFailureWindow, SystemLook, ToastTexts};

#[path = "support/mod.rs"]
mod support;
use support::{key, on_ui_thread, press};

/// The window as the host shows it, with what it answered recorded in order.
fn open(restore: bool, scale: f32) -> (StartupFailureWindow, Rc<RefCell<Vec<&'static str>>>) {
    let ui = StartupFailureWindow::new().expect("window");
    ui.global::<SystemLook<'_>>().set_text_scale(scale);
    ui.set_message(ui.global::<ToastTexts<'_>>().invoke_open_failed(3));
    ui.set_folder("C:\\Users\\Sam\\AppData\\Roaming\\Snipdeck".into());
    ui.set_details("migration to database format 19 (boards) failed".into());
    ui.set_can_restore(restore);
    ui.set_has_backup(true);
    let said = Rc::new(RefCell::new(Vec::new()));
    for (name, on) in [
        (
            "open folder",
            StartupFailureWindow::on_open_folder_requested as fn(&_, Box<dyn FnMut()>),
        ),
        ("restore", StartupFailureWindow::on_restore_confirmed),
        ("quit", StartupFailureWindow::on_quit_requested),
    ] {
        let said = Rc::clone(&said);
        on(&ui, Box::new(move || said.borrow_mut().push(name)));
    }
    let (w, h) = snipdeck_ui::layout::startup_failure_size(&ui);
    ui.window().set_size(slint::LogicalSize::new(w, h));
    ui.show().expect("show");
    ui.set_focus_request(1);
    slint::platform::update_timers_and_animations();
    (ui, said)
}

/// Role and label of what has the keyboard focus: the nearest accessible ancestor of the focus holder.
fn focus_name(ui: &StartupFailureWindow) -> (String, String) {
    let mut cur: Option<ItemRc> = WindowInner::from_pub(ui.window())
        .focus_item
        .borrow()
        .upgrade();
    while let Some(i) = cur {
        if i.is_accessible() {
            let label = i
                .accessible_string_property(AccessibleStringProperty::Label)
                .unwrap_or_default();
            return (format!("{:?}", i.accessible_role()), label.to_string());
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    (String::new(), String::new())
}

fn button(label: &str) -> (String, String) {
    ("Button".to_string(), label.to_string())
}

const LABELS: [&str; 5] = [
    "Start a new library…",
    "Open data folder",
    "Quit",
    "Back",
    "Set library aside and start",
];

/// The buttons on screen, of every label the window has, in the order above.
fn buttons(ui: &StartupFailureWindow) -> Vec<&'static str> {
    LABELS
        .into_iter()
        .filter(|label| {
            ElementHandle::find_by_accessible_label(ui, label)
                .any(|e| e.accessible_role() == Some(AccessibleRole::Button))
        })
        .collect()
}

fn tap(ui: &StartupFailureWindow, k: &str) {
    press(ui.window(), k);
    slint::platform::update_timers_and_animations();
}

#[test]
fn a_restore_is_offered_only_when_it_can_help() {
    on_ui_thread(|| {
        let (ui, _) = open(true, 1.0);
        assert_eq!(
            buttons(&ui),
            ["Start a new library…", "Open data folder", "Quit"]
        );
        let (ui, _) = open(false, 1.0);
        assert_eq!(buttons(&ui), ["Open data folder", "Quit"]);
    });
}

#[test]
fn the_button_is_named_for_what_it_does_with_or_without_a_backup() {
    on_ui_thread(|| {
        let (ui, _) = open(true, 1.0);
        ui.set_has_backup(false);
        slint::platform::update_timers_and_animations();
        // Nothing is restored in this step, so the entry is the same with or without a backup.
        assert_eq!(
            buttons(&ui),
            ["Start a new library…", "Open data folder", "Quit"]
        );
        ui.set_confirming(true);
        slint::platform::update_timers_and_animations();
        assert_eq!(buttons(&ui), ["Back", "Set library aside and start"]);
    });
}

#[test]
fn the_question_is_named_for_what_the_button_does() {
    on_ui_thread(|| {
        let (ui, _) = open(true, 1.0);
        ui.set_confirming(true);
        slint::platform::update_timers_and_animations();
        let said = |text: &str| ElementHandle::find_by_accessible_label(&ui, text).count() > 0;
        assert!(said("Start with a new library?"));
        assert!(!said("Restore from a backup?"));
    });
}

#[test]
fn a_move_that_failed_is_said_above_the_cause() {
    on_ui_thread(|| {
        let (ui, _) = open(true, 1.0);
        let line = "Snipdeck couldn’t move your library aside, so it is still where it was.";
        let said = || ElementHandle::find_by_accessible_label(&ui, line).count() > 0;
        assert!(!said(), "not before a move was tried");
        ui.set_aside_failed(true);
        slint::platform::update_timers_and_animations();
        assert!(said());
    });
}

#[test]
fn it_opens_on_quit_and_enter_or_esc_quits() {
    on_ui_thread(|| {
        let (ui, said) = open(true, 1.0);
        assert_eq!(focus_name(&ui), button("Quit"));
        tap(&ui, "\n");
        tap(&ui, &key(Key::Escape));
        assert_eq!(*said.borrow(), ["quit", "quit"]);
    });
}

#[test]
fn tab_reaches_every_button_and_open_folder_keeps_the_window() {
    on_ui_thread(|| {
        let (ui, said) = open(true, 1.0);
        let mut seen = vec![focus_name(&ui).1];
        for _ in 0..4 {
            tap(&ui, &key(Key::Tab));
            seen.push(focus_name(&ui).1);
        }
        seen.sort();
        // The folder and the details are stops too, so their text can be copied.
        assert_eq!(
            seen,
            [
                "Details",
                "Open data folder",
                "Quit",
                "Start a new library…",
                "Your data folder"
            ]
        );
        while focus_name(&ui) != button("Open data folder") {
            tap(&ui, &key(Key::Tab));
        }
        tap(&ui, "\n");
        assert_eq!(*said.borrow(), ["open folder"]);
        assert!(!ui.get_confirming());
    });
}

#[test]
fn a_restore_asks_once_more_and_back_or_esc_returns() {
    on_ui_thread(|| {
        let (ui, said) = open(true, 1.0);
        while focus_name(&ui) != button("Start a new library…") {
            tap(&ui, &key(Key::Tab));
        }
        tap(&ui, "\n");
        assert!(ui.get_confirming());
        assert!(said.borrow().is_empty(), "nothing is answered yet");
        assert_eq!(buttons(&ui), ["Back", "Set library aside and start"]);
        // The safe answer has the focus: Enter goes back, and so does Esc.
        assert_eq!(focus_name(&ui), button("Back"));
        tap(&ui, "\n");
        assert!(!ui.get_confirming());
        assert_eq!(focus_name(&ui), button("Quit"));

        ui.set_confirming(true);
        slint::platform::update_timers_and_animations();
        tap(&ui, &key(Key::Escape));
        assert!(!ui.get_confirming());
        assert!(said.borrow().is_empty());

        ui.set_confirming(true);
        slint::platform::update_timers_and_animations();
        while focus_name(&ui) != button("Set library aside and start") {
            tap(&ui, &key(Key::Tab));
        }
        tap(&ui, "\n");
        assert_eq!(*said.borrow(), ["restore"]);
    });
}

#[test]
fn everything_fits_the_window_it_asks_for_at_every_text_size() {
    on_ui_thread(|| {
        for scale in [1.0, 1.5, 2.25] {
            for confirming in [false, true] {
                let (ui, _) = open(true, scale);
                ui.set_confirming(confirming);
                slint::platform::update_timers_and_animations();
                // The window keeps the size it opened at in both views.
                assert_buttons_inside(&ui, &format!("{scale} {confirming}"));
            }
        }
    });
}

fn assert_buttons_inside(ui: &StartupFailureWindow, context: &str) {
    let size = ui.window().size().to_logical(ui.window().scale_factor());
    let (w, h) = (size.width, size.height);
    let all: Vec<_> = buttons(ui)
        .into_iter()
        .flat_map(|label| ElementHandle::find_by_accessible_label(ui, label))
        .collect();
    assert!(all.len() >= 2, "{context}: {} elements", all.len());
    for e in all {
        let (p, s) = (e.absolute_position(), e.size());
        let name = e.accessible_label().unwrap_or_default();
        assert!(
            p.x >= 0.0 && p.x + s.width <= w + 0.5,
            "{context}: {name:?} spans {}..{} of {w}",
            p.x,
            p.x + s.width
        );
        assert!(
            p.y >= 0.0 && p.y + s.height <= h + 0.5,
            "{context}: {name:?} spans {}..{} of {h}",
            p.y,
            p.y + s.height
        );
    }
}

#[test]
fn a_folder_that_does_not_open_keeps_the_buttons_in_the_window() {
    on_ui_thread(|| {
        for scale in [1.0, 1.5, 2.25] {
            let (ui, _) = open(true, scale);
            snipdeck_ui::layout::show_open_folder_failed(&ui, true);
            slint::platform::update_timers_and_animations();
            assert!(ui.get_open_folder_failed());
            assert_buttons_inside(&ui, &format!("{scale}"));
        }
    });
}

fn button_widths(ui: &StartupFailureWindow, width: f32) -> Vec<f32> {
    ui.window().set_size(slint::LogicalSize::new(width, 2000.0));
    slint::platform::update_timers_and_animations();
    ElementQuery::from_root(ui)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .iter()
        .map(|b| b.size().width)
        .collect()
}

#[test]
fn no_button_label_is_cut_at_the_narrowest_width() {
    on_ui_thread(|| {
        // The translations are known once a window exists; run alone, this test would have none yet.
        let _first = open(true, 1.0);
        for language in ["", "de", "ja"] {
            slint::select_bundled_translation(language).expect("bundled");
            for scale in [1.0, 1.5, 2.25] {
                for confirming in [false, true] {
                    let (ui, _) = open(true, scale);
                    ui.set_confirming(confirming);
                    let full = button_widths(&ui, 2000.0);
                    let narrowest = ui.get_floor_width();
                    assert_eq!(
                        button_widths(&ui, narrowest),
                        full,
                        "{language:?} at {scale}, confirming {confirming}, {narrowest} wide"
                    );
                    assert!(
                        snipdeck_ui::layout::startup_failure_size(&ui).0 >= narrowest,
                        "opens narrower than its own floor"
                    );
                }
            }
        }
        slint::select_bundled_translation("").expect("back to the source language");
    });
}

#[test]
fn a_screen_reader_is_given_what_happened_and_what_is_asked() {
    on_ui_thread(|| {
        let (ui, _) = open(true, 1.0);
        let said = |ui: &StartupFailureWindow| {
            ElementHandle::find_by_accessible_label(ui, "Snipdeck couldn’t start")
                .find(|e| e.accessible_role() == Some(AccessibleRole::Groupbox))
                .and_then(|e| e.accessible_description())
                .unwrap_or_default()
                .to_string()
        };
        let message = ui.get_message().to_string();
        assert!(
            said(&ui).contains("couldn’t open your library"),
            "{}",
            said(&ui)
        );
        assert!(said(&ui).contains(&message));
        ui.set_aside_failed(true);
        slint::platform::update_timers_and_animations();
        assert!(
            said(&ui).contains("move your library aside"),
            "{}",
            said(&ui)
        );
        ui.set_confirming(true);
        slint::platform::update_timers_and_animations();
        assert!(
            said(&ui).contains("Start with a new library?"),
            "{}",
            said(&ui)
        );
        assert!(said(&ui).contains("Nothing is deleted"), "{}", said(&ui));
    });
}

/// The first view says how to get the library back, when a backup can do that.
#[test]
fn the_first_view_says_how_to_get_the_library_back() {
    on_ui_thread(|| {
        const HOW: &str = "To get your library back from a backup, choose Start a new library…";
        let (ui, _) = open(true, 1.0);
        let shown = |ui: &StartupFailureWindow| {
            ElementQuery::from_root(ui)
                .match_predicate(|e| {
                    e.accessible_label()
                        .is_some_and(|label| label.starts_with(HOW))
                })
                .find_first()
                .is_some()
        };
        let spoken = |ui: &StartupFailureWindow| {
            ElementHandle::find_by_accessible_label(ui, "Snipdeck couldn’t start")
                .find(|e| e.accessible_role() == Some(AccessibleRole::Groupbox))
                .and_then(|e| e.accessible_description())
                .is_some_and(|text| text.contains(HOW))
        };
        assert!(shown(&ui) && spoken(&ui));
        ui.set_has_backup(false);
        assert!(!shown(&ui) && !spoken(&ui));
        ui.set_has_backup(true);
        ui.set_can_restore(false);
        assert!(!shown(&ui) && !spoken(&ui));
    });
}
