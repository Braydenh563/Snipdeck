//! Every Tab stop of every window has something focused, and so does the window after a closing or saving action
//! (blind test 7 B, M1 and M2). Real key events; time is mocked. The Picker is not walked here.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::Cell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, Model, ModelRc, VecModel, platform::Key};
use snipdeck_ui::{
    BoardEditor, BoardManager, ColourContrastRow, ColourFormatRow, ColourState, HelpCheck,
    HelpWindow, ItemEditor, ListEditor, ListManager, MainSection, MainWindow, MasterProblem,
    OnboardingWindow, PanelWindow, PasteRuleRow, SettingsPage, TagManager, TemplateFillWindow,
    layout::{focus_label, keep_keyboard},
};

#[path = "support/mod.rs"]
mod support;
use support::{chord, key, on_ui_thread, press};
#[path = "support/editor_fixture.rs"]
mod editor_fixture;
#[path = "support/fill_fixture.rs"]
mod fill_fixture;
#[path = "support/main_fixture.rs"]
mod main_fixture;
#[path = "support/panel_fixture.rs"]
mod panel_fixture;

fn settle() {
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    slint::platform::update_timers_and_animations();
}

fn tap(ui: &impl ComponentHandle, k: Key) {
    press(ui.window(), &key(k));
    settle();
}

fn shown<T: ComponentHandle>(ui: T, width: f32, height: f32) -> T {
    ui.window().set_size(slint::LogicalSize::new(width, height));
    ui.show().expect("show");
    settle();
    ui
}

/// Tabs `presses` times forwards, then backwards, and records every stop that has nothing focused.
fn walk(bad: &mut Vec<String>, window: &str, ui: &impl ComponentHandle, presses: usize) {
    for back in [false, true] {
        let mut before = focus_label(ui.window());
        for stop in 0..presses {
            if back {
                chord(ui.window(), &[Key::Shift], &key(Key::Tab));
                settle();
            } else {
                tap(ui, Key::Tab);
            }
            let now = focus_label(ui.window());
            if now.is_empty() {
                let way = if back { "Shift+Tab" } else { "Tab" };
                bad.push(format!("{window}: {way} {stop} after {before:?}"));
                break;
            }
            before = now;
        }
    }
}

/// Tabs to the control named `label` and presses Enter; records the place when nothing has the focus after it.
fn act(bad: &mut Vec<String>, window: &str, ui: &impl ComponentHandle, label: &str) {
    for _ in 0..80 {
        if focus_label(ui.window()) == label {
            tap(ui, Key::Return);
            if focus_label(ui.window()).is_empty() {
                bad.push(format!("{window}: after {label:?}"));
            }
            return;
        }
        tap(ui, Key::Tab);
    }
    bad.push(format!("{window}: {label:?} not reached"));
}

/// What the app does when the host's data changed: the rows are made again.
fn remade<T: Clone + 'static>(model: &ModelRc<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(model.iter().collect::<Vec<_>>()))
}

#[test]
fn every_tab_stop_has_something_focused() {
    on_ui_thread(|| {
        let mut bad = Vec::new();

        for is_new in [true, false] {
            for more in [false, true] {
                let ui = ItemEditor::new().expect("item editor");
                editor_fixture::text_item(&ui);
                ui.set_is_new(is_new);
                ui.set_more_open(more);
                let ui = shown(ui, 640.0, 700.0);
                ui.invoke_focus_title();
                settle();
                walk(
                    &mut bad,
                    &format!("item editor new={is_new} more={more}"),
                    &ui,
                    60,
                );
            }
        }

        let ui = TemplateFillWindow::new().expect("fill form");
        fill_fixture::populate(&ui);
        fill_fixture::set_fields(&ui, fill_fixture::fields());
        let ui = shown(ui, 560.0, 640.0);
        walk(&mut bad, "fill form", &ui, 50);

        let ui = SettingsPage::new().expect("settings");
        editor_fixture::settings(&ui);
        let ui = shown(ui, 640.0, 700.0);
        walk(&mut bad, "settings", &ui, 160);

        for tab in 0..3 {
            let ui = HelpWindow::new().expect("help");
            editor_fixture::help(&ui);
            editor_fixture::shortcuts(&ui);
            editor_fixture::tips(&ui);
            ui.set_tab(tab);
            let ui = shown(ui, 640.0, 700.0);
            walk(&mut bad, &format!("help tab {tab}"), &ui, 40);
        }

        for step in 0..3 {
            let ui = OnboardingWindow::new().expect("onboarding");
            editor_fixture::onboarding(&ui, step);
            let ui = shown(ui, 560.0, 700.0);
            walk(&mut bad, &format!("onboarding step {step}"), &ui, 30);
        }

        let ui = ListEditor::new().expect("list editor");
        editor_fixture::list_editor_existing(&ui);
        let ui = shown(ui, 480.0, 640.0);
        walk(&mut bad, "list editor", &ui, 40);

        let ui = shown(BoardEditor::new().expect("board editor"), 480.0, 640.0);
        walk(&mut bad, "board editor", &ui, 40);

        let ui = TagManager::new().expect("tag manager");
        editor_fixture::tag_manager(&ui);
        let ui = shown(ui, 480.0, 560.0);
        walk(&mut bad, "tag manager", &ui, 40);

        let ui = ListManager::new().expect("list manager");
        editor_fixture::list_manager(&ui);
        let ui = shown(ui, 560.0, 640.0);
        walk(&mut bad, "list manager", &ui, 40);

        let ui = BoardManager::new().expect("board manager");
        editor_fixture::board_manager(&ui);
        let ui = shown(ui, 560.0, 640.0);
        walk(&mut bad, "board manager", &ui, 40);

        let ui = MainWindow::new().expect("main");
        main_fixture::populate(&ui);
        let ui = shown(ui, 1040.0, 640.0);
        walk(&mut bad, "main", &ui, 80);

        let ui = PanelWindow::new().expect("panel");
        panel_fixture::populate(&ui);
        let ui = shown(ui, 320.0, 560.0);
        walk(&mut bad, "panel", &ui, 60);

        assert!(bad.is_empty(), "nothing has the focus at: {bad:#?}");
    });
}

#[test]
fn a_saving_or_closing_action_leaves_something_focused() {
    on_ui_thread(|| {
        let mut bad = Vec::new();

        // M1: the host saves the edit and makes the rows again; the button that had the focus is gone.
        let ui = BoardManager::new().expect("board manager");
        editor_fixture::board_manager(&ui);
        let ui = shown(ui, 560.0, 640.0);
        let weak = ui.as_weak();
        ui.on_edit_requested(move |_| {
            let ui = weak.unwrap();
            ui.set_boards(remade(&ui.get_boards()));
        });
        let closed = Rc::new(Cell::new(0));
        let count = closed.clone();
        ui.on_close_requested(move || count.set(count.get() + 1));
        ui.invoke_focus_list();
        settle();
        act(&mut bad, "board manager", &ui, "Edit board Work");
        tap(&ui, Key::Escape);
        if closed.get() != 1 {
            bad.push("board manager: Esc is dead after saving".into());
        }

        let ui = ListManager::new().expect("list manager");
        editor_fixture::list_manager(&ui);
        let ui = shown(ui, 560.0, 640.0);
        let weak = ui.as_weak();
        ui.on_edit_requested(move |_| {
            let ui = weak.unwrap();
            ui.set_lists(remade(&ui.get_lists()));
        });
        let closed = Rc::new(Cell::new(0));
        let count = closed.clone();
        ui.on_close_requested(move || count.set(count.get() + 1));
        settle();
        act(&mut bad, "list manager", &ui, "Edit list Work \u{b7} Links");
        tap(&ui, Key::Escape);
        if closed.get() != 1 {
            bad.push("list manager: Esc is dead after saving".into());
        }

        // A Save the host answers by keeping the window open (a name it refuses), and the dialogs' Esc.
        let ui = ItemEditor::new().expect("item editor");
        editor_fixture::text_item(&ui);
        let ui = shown(ui, 640.0, 700.0);
        ui.invoke_focus_title();
        settle();
        act(&mut bad, "item editor", &ui, "Save");

        for (name, manager) in [("board", true), ("list", false)] {
            let label = if manager {
                "Delete board Work"
            } else {
                "Delete list Work \u{b7} Links"
            };
            if manager {
                let ui = BoardManager::new().expect("board manager");
                editor_fixture::board_manager(&ui);
                let ui = shown(ui, 560.0, 640.0);
                ui.invoke_focus_list();
                settle();
                act(&mut bad, name, &ui, label);
                tap(&ui, Key::Escape);
                if focus_label(ui.window()).is_empty() {
                    bad.push(format!("{name} manager: after the delete question closes"));
                }
            } else {
                let ui = ListManager::new().expect("list manager");
                editor_fixture::list_manager(&ui);
                let ui = shown(ui, 560.0, 640.0);
                settle();
                act(&mut bad, name, &ui, label);
                tap(&ui, Key::Escape);
                if focus_label(ui.window()).is_empty() {
                    bad.push(format!("{name} manager: after the delete question closes"));
                }
            }
        }

        // Controls: the search used above exists, so a window without it would fail for that and not for focus.
        let ui = BoardManager::new().expect("board manager");
        editor_fixture::board_manager(&ui);
        let ui = shown(ui, 560.0, 640.0);
        assert!(
            ElementHandle::find_by_accessible_label(&ui, "Boards")
                .any(|e| e.accessible_role() == Some(AccessibleRole::List)),
            "control: the board list is there"
        );

        assert!(bad.is_empty(), "nothing has the focus: {bad:#?}");
    });
}

// Blind 7A, H4: once Ctrl+N was used, a list that comes back made the inline form again, and its folded box took the
// keyboard: no control had the focus.
#[test]
fn a_list_that_comes_back_after_the_inline_form_was_used_leaves_the_keyboard_alone() {
    on_ui_thread(|| {
        let ui = MainWindow::new().expect("main");
        main_fixture::populate(&ui);
        ui.set_section(MainSection::List);
        ui.set_section_index(0);
        let ui = shown(ui, 1040.0, 640.0);
        chord(ui.window(), &[Key::Control], "n");
        settle();
        tap(&ui, Key::Escape);
        assert!(
            !focus_label(ui.window()).is_empty(),
            "after Esc on the form"
        );
        ui.set_section(MainSection::Recent);
        settle();
        ui.set_section(MainSection::List);
        settle();
        // Lays the rows out, as painting would: what was made anew is made now.
        let _ = ElementHandle::find_by_accessible_label(&ui, "New item").count();
        settle();
        // A key is the proof: a control that is not on screen still has a name.
        chord(ui.window(), &[Key::Control], "f");
        settle();
        assert!(
            ui.get_search_focused(),
            "Ctrl+F is dead when the list is back"
        );
    });
}

/// Tabs to the control named `label`.
fn tab_to(ui: &impl ComponentHandle, label: &str) {
    for _ in 0..200 {
        if focus_label(ui.window()) == label {
            return;
        }
        tap(ui, Key::Tab);
    }
    panic!("{label:?} not reached");
}

fn master_form() -> SettingsPage {
    let ui = SettingsPage::new().expect("settings");
    editor_fixture::settings(&ui);
    ui.set_master_state(1);
    let ui = shown(ui, 640.0, 700.0);
    tab_to(&ui, "Set password…");
    tap(&ui, Key::Return);
    assert_eq!(focus_label(ui.window()), "New password");
    ui
}

// Blind 7A, M16: the button that opened the form is replaced by "Change…" once a password is set.
#[test]
fn setting_a_master_password_leaves_the_keyboard_on_a_button_that_is_there() {
    on_ui_thread(|| {
        let ui = master_form();
        ui.set_master_state(2);
        ui.invoke_close_master();
        settle();
        assert_eq!(focus_label(ui.window()), "Change…");
    });
}

// Blind 7A, L2.
#[test]
fn a_refused_master_password_puts_the_keyboard_on_the_field_with_the_message() {
    on_ui_thread(|| {
        let ui = master_form();
        let weak = ui.as_weak();
        ui.on_master_submitted(move |_, _, _, _| {
            let ui = weak.unwrap();
            ui.set_master_problem(MasterProblem::None);
            ui.set_master_problem(MasterProblem::TooShort);
        });
        for round in 0..2 {
            tab_to(&ui, "Repeat the new password");
            tap(&ui, Key::Return);
            assert_eq!(focus_label(ui.window()), "New password", "refusal {round}");
        }
    });
}

/// Presses `with` on the control whose name starts with `label`, then records the place unless something on screen has
/// the keyboard and its name starts with `want` ("" for the window's own key scope, which has no name).
fn hands_on(
    bad: &mut Vec<String>,
    window: &str,
    ui: &impl ComponentHandle,
    label: &str,
    with: Key,
    want: &str,
) {
    for _ in 0..260 {
        if focus_label(ui.window()).starts_with(label) {
            tap(ui, with);
            settle();
            let mut lost = false;
            keep_keyboard(ui.window(), || lost = true);
            let now = focus_label(ui.window());
            if lost {
                bad.push(format!("{window}, {label:?}: nothing has the keyboard"));
            } else if !now.starts_with(want) || now.is_empty() != want.is_empty() {
                bad.push(format!("{window}, {label:?}: {now:?}, not {want:?}"));
            }
            return;
        }
        tap(ui, Key::Tab);
    }
    bad.push(format!("{window}, {label:?}: not reached"));
}

/// A model the test changes in place, as the app's bindings do.
fn rows<T: Clone + 'static>(rows: Vec<T>) -> (Rc<VecModel<T>>, ModelRc<T>) {
    let model = Rc::new(VecModel::from(rows));
    (Rc::clone(&model), model.into())
}

fn at(index: i32) -> usize {
    usize::try_from(index).expect("a row")
}

fn settings_page() -> SettingsPage {
    let ui = SettingsPage::new().expect("settings");
    editor_fixture::settings(&ui);
    shown(ui, 640.0, 700.0)
}

// Audit 7, I7-2: a control that goes with its own press took the keyboard with it.
#[test]
fn settings_hand_the_keyboard_on_when_a_control_goes_with_its_press() {
    on_ui_thread(|| {
        let mut bad = Vec::new();

        let ui = settings_page();
        let rule = |exe: &str| PasteRuleRow {
            exe: exe.into(),
            choice: 1,
        };
        let (model, shown_rows) = rows(vec![rule("a.exe"), rule("b.exe"), rule("c.exe")]);
        ui.set_paste_rules(shown_rows);
        ui.on_paste_rule_removed(move |i| drop(model.remove(at(i))));
        for (label, want) in [
            ("Remove b.exe", "Remove c.exe"),
            ("Remove c.exe", "Remove a.exe"),
            ("Remove a.exe", "Program to add"),
        ] {
            hands_on(
                &mut bad,
                "Settings, paste keys",
                &ui,
                label,
                Key::Return,
                want,
            );
        }

        let ui = settings_page();
        let (model, shown_rows) = rows(vec!["a.exe".into(), "b.exe".into()]);
        ui.set_no_history_apps(shown_rows);
        ui.on_no_history_app_removed(move |i| drop(model.remove(at(i))));
        for (label, want) in [
            ("Remove a.exe", "Remove b.exe"),
            ("Remove b.exe", "Program to leave out of Recent"),
        ] {
            hands_on(&mut bad, "Settings, Recent", &ui, label, Key::Return, want);
        }

        let ui = settings_page();
        ui.set_backup_folder_default(false);
        let weak = ui.as_weak();
        ui.on_backup_folder_reset_requested(move || weak.unwrap().set_backup_folder_default(true));
        hands_on(
            &mut bad,
            "Settings",
            &ui,
            "Use the default",
            Key::Return,
            "Choose folder…",
        );

        let ui = settings_page();
        tab_to(&ui, "Delete the backup of 2026-10-17");
        tap(&ui, Key::Return);
        hands_on(
            &mut bad,
            "Settings",
            &ui,
            "Cancel deleting",
            Key::Return,
            "Delete the backup of 2026-10-17",
        );

        // Enter held on "Cancel" goes to "Delete" and must not press it, let alone "Delete for good".
        let ui = settings_page();
        let deleted = std::rc::Rc::new(std::cell::Cell::new(0));
        let log = std::rc::Rc::clone(&deleted);
        ui.on_backup_delete_requested(move |_| log.set(log.get() + 1));
        tab_to(&ui, "Delete the backup of 2026-10-17");
        tap(&ui, Key::Return);
        tab_to(&ui, "Cancel deleting the backup of 2026-10-17");
        let enter = key(Key::Return);
        ui.window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                text: enter.as_str().into(),
            });
        for _ in 0..3 {
            settle();
            ui.window()
                .dispatch_event(slint::platform::WindowEvent::KeyPressRepeated {
                    text: enter.as_str().into(),
                });
        }
        settle();
        assert_eq!(deleted.get(), 0, "a held Enter deleted a backup");
        assert_eq!(
            focus_label(ui.window()),
            "Delete the backup of 2026-10-17",
            "a held Enter armed the button it was handed to"
        );

        assert!(bad.is_empty(), "{bad:#?}");
    });
}

#[test]
fn settings_lock_and_shortcuts_hand_the_keyboard_on_when_a_control_goes_with_its_press() {
    on_ui_thread(|| {
        let mut bad = Vec::new();

        let ui = settings_page();
        ui.set_master_state(2);
        let weak = ui.as_weak();
        ui.on_master_lock_requested(move || weak.unwrap().set_master_locked(true));
        let weak = ui.as_weak();
        ui.on_master_unlock_requested(move || weak.unwrap().set_master_locked(false));
        hands_on(
            &mut bad,
            "Settings",
            &ui,
            "Lock now",
            Key::Return,
            "Unlock…",
        );
        hands_on(
            &mut bad,
            "Settings",
            &ui,
            "Unlock…",
            Key::Return,
            "Lock now",
        );

        let ui = settings_page();
        let mut hotkeys = editor_fixture::hotkeys();
        hotkeys[1].state = 2;
        hotkeys[1].alternatives = editor_fixture::strings(&["Ctrl+Alt+J"]);
        let (model, shown_rows) = rows(hotkeys);
        ui.set_hotkeys(shown_rows);
        ui.on_hotkey_recorded(move |i, chord| {
            let mut row = model.row_data(at(i)).expect("row");
            row.state = 3;
            row.value = chord;
            row.alternatives = editor_fixture::strings(&[]);
            model.set_row_data(at(i), row);
        });
        hands_on(
            &mut bad,
            "Settings",
            &ui,
            "Use Ctrl+Alt+J",
            Key::Return,
            "Open the Picker",
        );

        for undo in [false, true] {
            let ui = settings_page();
            ui.set_toast_text("Done".into());
            ui.set_toast_undo_label("Undo".into());
            let weak = ui.as_weak();
            ui.on_toast_dismissed(move || weak.unwrap().set_toast_text("".into()));
            let weak = ui.as_weak();
            ui.on_toast_undo(move || weak.unwrap().set_toast_text("".into()));
            settle();
            let label = if undo { "Undo" } else { "Dismiss" };
            hands_on(&mut bad, "Settings, message", &ui, label, Key::Return, "");
        }

        assert!(bad.is_empty(), "{bad:#?}");
    });
}

#[test]
fn help_and_boards_hand_the_keyboard_on_when_a_control_goes_with_its_press() {
    on_ui_thread(|| {
        let mut bad = Vec::new();

        for undo in [false, true] {
            let label = if undo { "Undo" } else { "Dismiss" };
            let ui = HelpWindow::new().expect("help");
            editor_fixture::help(&ui);
            ui.set_toast_text("Done".into());
            ui.set_toast_undo_label("Undo".into());
            let ui = shown(ui, 640.0, 1400.0);
            let weak = ui.as_weak();
            ui.on_toast_dismissed(move || weak.unwrap().set_toast_text("".into()));
            let weak = ui.as_weak();
            ui.on_toast_undo(move || weak.unwrap().set_toast_text("".into()));
            hands_on(&mut bad, "Help, message", &ui, label, Key::Return, "");
        }

        // "Cancel" in the rebuild question goes back to the button that asked it.
        let ui = HelpWindow::new().expect("help");
        editor_fixture::help(&ui);
        ui.set_checks(ModelRc::new(VecModel::from(vec![HelpCheck {
            label: "Library".into(),
            detail: "Damaged".into(),
            status: 2,
            fix: 4,
        }])));
        let ui = shown(ui, 640.0, 1400.0);
        let weak = ui.as_weak();
        ui.on_fix_requested(move |_| weak.unwrap().set_rebuild_open(true));
        let weak = ui.as_weak();
        ui.on_rebuild_dismissed(move || weak.unwrap().set_rebuild_open(false));
        tab_to(&ui, "Rebuild from backup…");
        tap(&ui, Key::Return);
        settle();
        hands_on(
            &mut bad,
            "Help, rebuild question",
            &ui,
            "Cancel",
            Key::Return,
            "Rebuild from backup…",
        );

        let ui = BoardManager::new().expect("board manager");
        editor_fixture::board_manager(&ui);
        ui.set_toast_text("Done".into());
        let ui = shown(ui, 560.0, 640.0);
        let weak = ui.as_weak();
        ui.on_toast_dismissed(move || weak.unwrap().set_toast_text("".into()));
        hands_on(
            &mut bad,
            "board manager, message",
            &ui,
            "Dismiss",
            Key::Return,
            "Manage boards",
        );

        assert!(bad.is_empty(), "{bad:#?}");
    });
}

#[test]
fn the_item_editor_hands_the_keyboard_on_when_a_control_goes_with_its_press() {
    on_ui_thread(|| {
        let mut bad = Vec::new();
        let editor = || {
            let ui = ItemEditor::new().expect("item editor");
            editor_fixture::text_item(&ui);
            ui.set_more_open(true);
            let ui = shown(ui, 640.0, 900.0);
            ui.invoke_focus_title();
            settle();
            ui
        };

        let ui = editor();
        ui.set_formatted(true);
        let weak = ui.as_weak();
        ui.on_remove_formatting_requested(move || weak.unwrap().set_formatted(false));
        hands_on(
            &mut bad,
            "item editor",
            &ui,
            "Remove formatting",
            Key::Return,
            "Content",
        );

        // Enter held on it is not typed into the text it goes to; the next press is.
        let ui = editor();
        ui.set_formatted(true);
        let weak = ui.as_weak();
        ui.on_remove_formatting_requested(move || weak.unwrap().set_formatted(false));
        let before = ui.get_content();
        tab_to(&ui, "Remove formatting, keep the text");
        let enter = key(Key::Return);
        ui.window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                text: enter.as_str().into(),
            });
        for _ in 0..3 {
            settle();
            ui.window()
                .dispatch_event(slint::platform::WindowEvent::KeyPressRepeated {
                    text: enter.as_str().into(),
                });
        }
        settle();
        assert_eq!(focus_label(ui.window()), "Content", "control");
        assert_eq!(ui.get_content(), before, "a held Enter typed blank lines");
        tap(&ui, Key::Return);
        assert_ne!(ui.get_content(), before, "control: Enter is typing again");

        let ui = editor();
        ui.invoke_open_find();
        settle();
        hands_on(&mut bad, "item editor", &ui, "Find", Key::Escape, "Content");

        let ui = editor();
        let mut tags = editor_fixture::tag_entries();
        tags[2].checked = true;
        let (model, shown_rows) = rows(tags);
        ui.set_tags(shown_rows);
        ui.set_tags_on(2);
        let weak = ui.as_weak();
        ui.on_tag_toggled(move |i| {
            let mut tag = model.row_data(at(i)).expect("tag");
            tag.checked = !tag.checked;
            model.set_row_data(at(i), tag);
            let ui = weak.unwrap();
            ui.set_tags_on(ui.get_tags_on() - 1);
        });
        hands_on(
            &mut bad,
            "item editor, tag",
            &ui,
            "billing",
            Key::Delete,
            "sql",
        );
        hands_on(
            &mut bad,
            "item editor, last tag",
            &ui,
            "sql",
            Key::Delete,
            "Choose tags",
        );

        assert!(bad.is_empty(), "{bad:#?}");
    });
}

// The Panel's resting place has no name; the controls of Main's items have the current item's.
#[test]
fn the_panel_and_main_hand_the_keyboard_on_when_a_control_goes_with_its_press() {
    on_ui_thread(|| {
        let mut bad = Vec::new();
        let panel = || {
            let ui = PanelWindow::new().expect("panel");
            panel_fixture::populate(&ui);
            shown(ui, 320.0, 900.0)
        };
        let held = |bad: &mut Vec<String>, at: &str, ui: &PanelWindow, label: &str| {
            tab_to(ui, label);
            tap(ui, Key::Return);
            settle();
            keep_keyboard(ui.window(), || bad.push(format!("{at}, {label:?}")));
        };

        let ui = panel();
        ui.set_symbols_available(true);
        ui.set_symbols_open(true);
        ui.set_symbol_kind(5);
        settle();
        tab_to(&ui, "Find");
        tap(&ui, Key::Return);
        settle();
        hands_on(
            &mut bad,
            "Panel, Styles",
            &ui,
            "Find",
            Key::Escape,
            "Text to restyle",
        );

        let ui = panel();
        ui.set_delete_mode(true);
        let weak = ui.as_weak();
        ui.on_clear_list_requested(move || {
            let ui = weak.unwrap();
            ui.set_delete_mode(false);
            panel_fixture::set_rows(&ui, Vec::new());
        });
        settle();
        held(&mut bad, "Panel, delete strip", &ui, "Clear list");

        let ui = panel();
        ui.set_delete_mode(true);
        let mut items = panel_fixture::sample_rows();
        items[1].deleted_pending = true;
        let (model, shown_rows) = rows(items);
        ui.set_rows(shown_rows);
        ui.on_row_undo_requested(move |i| {
            let mut row = model.row_data(at(i)).expect("row");
            row.deleted_pending = false;
            model.set_row_data(at(i), row);
        });
        settle();
        held(
            &mut bad,
            "Panel, deleted row",
            &ui,
            "Undo delete of \u{201c}Invoice reminder\u{201d}",
        );

        let ui = panel();
        ui.set_colours_available(true);
        ui.invoke_open_colours();
        let state = ui.global::<ColourState<'_>>();
        let line = |fix: &str| ColourContrastRow {
            fix_text: fix.into(),
            ..Default::default()
        };
        state.set_formats(ModelRc::new(VecModel::from(vec![ColourFormatRow {
            label: "HEX".into(),
            value: "#0a50c8".into(),
            ..Default::default()
        }])));
        state.set_contrast(ModelRc::new(VecModel::from(vec![line("Use #123456")])));
        let weak = ui.as_weak();
        state.on_contrast_fixed(move |_| {
            let ui = weak.unwrap();
            let fixed = ModelRc::new(VecModel::from(vec![line("")]));
            ui.global::<ColourState<'_>>().set_contrast(fixed);
        });
        settle();
        held(&mut bad, "Panel, Colours", &ui, "Use #123456");

        let ui = MainWindow::new().expect("main");
        main_fixture::populate(&ui);
        main_fixture::set_rows(&ui, Vec::new());
        ui.set_section(MainSection::All);
        let ui = shown(ui, 1040.0, 640.0);
        ui.set_label_filter(1);
        let weak = ui.as_weak();
        ui.on_label_filter_requested(move |label| {
            let ui = weak.unwrap();
            ui.set_label_filter(label);
            main_fixture::set_rows(&ui, main_fixture::sample_rows());
        });
        settle();
        tab_to(&ui, "Clear filter");
        tap(&ui, Key::Return);
        settle();
        if !ui.get_items_focused() {
            bad.push("Main, empty filter: the items do not have the keyboard".into());
        }

        assert!(bad.is_empty(), "nothing has the keyboard after: {bad:#?}");
    });
}

// Review of P9b: a control that is only scrolled out of view is not a lost keyboard; the net leaves it.
#[test]
fn a_control_scrolled_out_of_view_is_not_a_lost_keyboard() {
    on_ui_thread(|| {
        let ui = SettingsPage::new().expect("settings");
        editor_fixture::settings(&ui);
        ui.set_master_state(1);
        let ui = shown(ui, 640.0, 400.0);
        tab_to(&ui, "Set password…");
        ui.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(320.0, 200.0),
                delta_x: 0.0,
                delta_y: 4000.0,
            });
        settle();
        assert!(
            ElementHandle::find_by_accessible_label(&ui, "Set password…")
                .next()
                .is_none(),
            "control: out of view"
        );
        let mut gave = 0;
        snipdeck_ui::layout::keep_keyboard(ui.window(), || gave += 1);
        assert_eq!(gave, 0);
    });
}

// Review of P9b: an empty list goes without a question, so a held Delete must not take the next one too.
#[test]
fn a_held_delete_in_manage_lists_deletes_one_list() {
    on_ui_thread(|| {
        let ui = ListManager::new().expect("list manager");
        editor_fixture::list_manager(&ui);
        let ui = shown(ui, 560.0, 640.0);
        let asked = Rc::new(Cell::new(0));
        let n = Rc::clone(&asked);
        ui.on_delete_requested(move |_, _| n.set(n.get() + 1));
        // The second row is an empty list.
        tap(&ui, Key::DownArrow);
        let text: slint::SharedString = char::from(Key::Delete).to_string().into();
        for event in [
            slint::platform::WindowEvent::KeyPressed { text: text.clone() },
            slint::platform::WindowEvent::KeyPressRepeated { text: text.clone() },
            slint::platform::WindowEvent::KeyPressRepeated { text: text.clone() },
            slint::platform::WindowEvent::KeyReleased { text: text.clone() },
        ] {
            ui.window().dispatch_event(event);
            settle();
        }
        assert_eq!(asked.get(), 1);
    });
}
