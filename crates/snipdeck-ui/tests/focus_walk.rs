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
    BoardEditor, BoardManager, HelpWindow, ItemEditor, ListEditor, ListManager, MainSection,
    MainWindow, MasterProblem, OnboardingWindow, PanelWindow, SettingsPage, TagManager,
    TemplateFillWindow, layout::focus_label,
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
