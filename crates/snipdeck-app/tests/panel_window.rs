//! The real `PanelWindow` bound to a `Controller` over the demo library and the platform
//! fakes, driven by key events through Slint's testing backend. Time is mocked, never the real
//! clock. One process for this file (the testing platform is process-wide).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::RefCell, rc::Rc, time::Duration};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{
    ComponentHandle, Model,
    platform::{Key, WindowEvent},
};
use snipdeck_app::{
    binding::Binding,
    controller::{
        Controller, Effect, HelpTopic, Services, TOAST_ENTER, TOAST_EXIT, TOAST_HOLD,
        TOAST_READ_BASE, TOAST_READ_PER_CHAR,
    },
    demo,
    frame::{Edge, Monitor, Rect},
    host::{Clock, FakeTargets, FixedClock},
    placement::FakePopups,
    settings::{DockEdge, DockTrigger, HotkeyAction, Settings, Theme},
    settings_store::{FileSink, SettingsSaver},
};
use snipdeck_core::{ItemId, Timestamp};
use snipdeck_platform::{
    keys::{Key as PlatformKey, KeyEvent},
    payload::Data,
    route::{Focus, Target},
    system_look::{HighContrast, SystemLook},
    testing::{FakeClipboard, FakeKeyboard, FakeTiming},
    tray::TrayEvent,
};
use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store, TrashRepo};
use snipdeck_ui::PanelWindow;

#[path = "support/mod.rs"]
mod support;
use support::{MasterSteps, chord, focus_label, key, on_ui_thread, press, type_text};

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;

struct Rig {
    ui: PanelWindow,
    ctl: Rc<RefCell<Ctl>>,
    binding: Binding,
    targets: FakeTargets,
    clock: FixedClock,
    effects: Rc<RefCell<Vec<Effect>>>,
    /// What the Panel asked of the machine (`activate`, `release`).
    host: Rc<FakePopups>,
}

fn now() -> Timestamp {
    "2026-10-17T10:30:00Z".parse().expect("timestamp")
}

fn app(exe: &str, title: &str) -> Target {
    Target {
        app: exe.into(),
        title: title.into(),
        elevated: false,
        window: 0,
        focus: Focus::Caret,
    }
}

/// The Panel as it runs on Windows: a tray icon is showing, so closing hides.
fn rig() -> Rig {
    rig_with_tray(true)
}

fn rig_with_tray(tray: bool) -> Rig {
    rig_on(demo::store(now()).expect("demo store"), tray, Vec::new())
}

/// A first run on a real (empty) library, as `main` opens it: the starter board is made first.
fn first_run_rig() -> Rig {
    let mut store = Store::open_in_memory().expect("store");
    assert!(
        snipdeck_app::starter::ensure_board(
            &mut store,
            &snipdeck_app::starter::StarterWords::english(),
            now()
        )
        .expect("starter")
    );
    let copied =
        snipdeck_platform::payload::Payload::new(vec![Data::Text("Copied earlier".into())])
            .expect("payload");
    rig_on(store, true, vec![copied])
}

fn rig_on(store: Store, tray: bool, clipboard: Vec<snipdeck_platform::payload::Payload>) -> Rig {
    // Answered, so the first-run Recent question does not cover the Panel in tests of other things.
    let answered = Settings {
        recent_history_asked: true,
        ..Settings::default()
    };
    rig_settings(store, tray, clipboard, answered)
}
fn rig_settings(
    store: Store,
    tray: bool,
    clipboard: Vec<snipdeck_platform::payload::Payload>,
    settings: Settings,
) -> Rig {
    let targets = FakeTargets::new(Some(demo::target()));
    let services = Services {
        clipboard: FakeClipboard {
            written: clipboard,
            ..FakeClipboard::default()
        },
        keyboard: FakeKeyboard::default(),
        timing: FakeTiming::default(),
    };
    let clock = FixedClock::new(now());
    let ctl = Controller::new(
        store,
        services,
        Box::new(targets.clone()),
        Box::new(clock.clone()),
        settings,
    )
    .expect("controller");
    let ctl = Rc::new(RefCell::new(ctl));
    let _ = ctl.borrow_mut().on_tray(TrayEvent::IconPresent(tray));
    let ui = PanelWindow::new().expect("panel");
    let effects: Rc<RefCell<Vec<Effect>>> = Rc::default();
    let log = Rc::clone(&effects);
    let host = Rc::new(FakePopups::default());
    let binding = Controller::bind(&ctl, &ui, host.clone(), move |e| log.borrow_mut().push(*e));
    ui.show().expect("show");
    slint::platform::update_timers_and_animations();
    Rig {
        ui,
        ctl,
        binding,
        targets,
        clock,
        effects,
        host,
    }
}

impl Rig {
    /// Lets a paste's tail finish through the window's own timer chain: the fake clock moves by
    /// hand (it only moves when something sleeps), the timers by mock time.
    fn finish_paste(&self) {
        for _ in 0..20 {
            if !self.ctl.borrow().paste_pending() {
                break;
            }
            self.ctl.borrow_mut().services_mut().timing.now += Duration::from_millis(50);
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(10));
            slint::platform::update_timers_and_animations();
        }
        assert!(!self.ctl.borrow().paste_pending(), "the paste ended");
    }

    fn window(&self) -> &slint::Window {
        self.ui.window()
    }

    fn titles(&self) -> Vec<String> {
        self.ui
            .get_rows()
            .iter()
            .map(|r| r.title.to_string())
            .collect()
    }

    fn uses(&self, row: usize) -> u32 {
        let id: ItemId = self.ctl.borrow().model().rows()[row].id;
        self.ctl.borrow().store().item(id).expect("item").use_count
    }

    fn button(&self, label: &str) -> ElementHandle {
        ElementHandle::find_by_accessible_label(&self.ui, label)
            .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
            .unwrap_or_else(|| panic!("no button labelled {label:?}"))
    }
}

/// A real left click (pointer move, press, release) at the centre of `element`, the way the
/// winit backend delivers one, then a timer tick. Unlike `invoke_accessible_default_action` this
/// goes through Slint's hit testing, so a control covered by something else is not clicked.
fn click(window: &slint::Window, element: &ElementHandle) {
    let at = element.absolute_position();
    let size = element.size();
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = slint::platform::PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
    window.dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
    // Move away so the next press is not a double click.
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
    slint::platform::update_timers_and_animations();
}

fn element(ui: &PanelWindow, label: &str, role: AccessibleRole) -> ElementHandle {
    ElementHandle::find_by_accessible_label(ui, label)
        .find(|e| e.accessible_role() == Some(role))
        .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
}

#[test]
fn pointer_clicks_on_every_header_control_reach_the_controller() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();

        click(r.window(), &r.button("Keep Panel open"));
        assert!(
            !r.ctl.borrow().view().on_top,
            "the pin click reached the controller"
        );

        click(r.window(), &r.button("Board: Work"));
        assert!(
            r.ui.get_board_menu_open(),
            "the board switcher click opened the menu"
        );
        click(
            r.window(),
            &element(&r.ui, "Personal", AccessibleRole::ListItem),
        );
        assert!(!r.ui.get_board_menu_open());
        assert_eq!(
            r.ui.get_board_name(),
            "Personal",
            "the menu item click switched"
        );
        assert_eq!(
            *r.effects.borrow(),
            [],
            "no click on a control starts a window drag"
        );

        click(r.window(), &r.button("Close Panel"));
        assert!(!r.window().is_visible());
    });
}

#[test]
fn the_new_buttons_main_part_opens_the_editor_on_an_empty_text_item() {
    // L8 (owner): one click on New is a new Text item in the full editor, not the quick-add box.
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        let before = r.ui.get_quick_add_request();
        click(r.window(), &r.button("New text item"));
        let view = r
            .ctl
            .borrow()
            .item_editor_view()
            .expect("the item editor is open");
        assert!(view.is_new);
        assert_eq!(view.fields.kind, snipdeck_core::ItemKind::Text);
        assert_eq!(view.fields.content, "");
        assert_eq!(
            r.ui.get_quick_add_request(),
            before,
            "the quick-add box stays shut"
        );
    });
}

#[test]
fn pointer_clicks_on_tabs_pinned_chips_and_rows_reach_the_controller() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();

        // At 320px the strip reserves its Scroll and All lists buttons (M7) and "Addresses" runs under them:
        // scroll it fully into view first, as a user would, then click it.
        let addresses = element(&r.ui, "Addresses", AccessibleRole::Tab);
        let scroll_left = element(&r.ui, "Scroll left", AccessibleRole::Button);
        for _ in 0..5 {
            if addresses.absolute_position().x + addresses.size().width
                <= scroll_left.absolute_position().x
            {
                break;
            }
            click(
                r.window(),
                &element(&r.ui, "Scroll right", AccessibleRole::Button),
            );
        }
        assert!(
            addresses.absolute_position().x + addresses.size().width
                <= scroll_left.absolute_position().x,
            "Scroll right brought the tab clear of the buttons"
        );
        // And clear of the left edge too: the tab is fully visible (the first tab, Symbols, starts at the list's x of 8).
        let tab_list = element(&r.ui, "Lists", AccessibleRole::TabList);
        assert!(
            addresses.absolute_position().x >= tab_list.absolute_position().x,
            "the tab starts at x {}, left of the tab list at x {}",
            addresses.absolute_position().x,
            tab_list.absolute_position().x
        );
        click(r.window(), &addresses);
        assert_eq!(
            r.titles(),
            ["Home address", "Office"],
            "the tab click switched lists"
        );

        let chip = r.ui.get_pinned().row_data(0).expect("a pinned chip").title;
        click(r.window(), &r.button(chip.as_str()));
        assert!(
            !r.ctl.borrow().services().clipboard.log.is_empty(),
            "the pinned chip click used the item"
        );
        assert_eq!(*r.effects.borrow(), []);
    });
}

#[test]
fn a_first_run_on_an_empty_library_has_a_board_and_working_controls() {
    on_ui_thread(|| {
        let r = first_run_rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ui.get_board_name(),
            snipdeck_app::starter::StarterWords::english().board
        );

        let switcher = format!(
            "Board: {}",
            snipdeck_app::starter::StarterWords::english().board
        );
        click(r.window(), &r.button(&switcher));
        assert_eq!(
            r.ui.get_board_menu_entries().row_count(),
            1 + 1 + 2,
            "the board menu lists the starter board, a divider, New and Manage"
        );
        click(
            r.window(),
            &element(
                &r.ui,
                snipdeck_app::starter::StarterWords::english()
                    .board
                    .as_str(),
                AccessibleRole::ListItem,
            ),
        );
        assert!(!r.ui.get_board_menu_open());

        // The empty list's "Save from clipboard" saves what the clipboard holds.
        click(r.window(), &r.button("Save from clipboard"));
        assert_eq!(r.titles(), ["Copied earlier"]);

        // The + tab asks for the new list's name (blind-1 L4); saving adds it and shows it.
        click(r.window(), &r.button("Add list"));
        assert_eq!(*r.effects.borrow(), [Effect::OpenListEditor]);
        assert_eq!(r.ui.get_tabs().row_count(), 1, "nothing added before Save");
        r.ctl
            .borrow_mut()
            .main_editor_save("Phrases", None, None, snipdeck_core::Sort::MANUAL);
        r.binding.redraw();
        assert_eq!(r.ui.get_tabs().row_count(), 2);
        assert_eq!(r.ui.get_current_tab(), 1);
    });
}

/// Store policy 10.5: the first run asks, and nothing is kept until Yes. No stays No for good.
#[test]
fn the_first_run_asks_about_recent_and_the_answer_is_kept() {
    on_ui_thread(|| {
        let unasked = || {
            rig_settings(
                demo::store(now()).expect("demo store"),
                true,
                Vec::new(),
                Settings::new_install(),
            )
        };
        // A rig of another test has already answered: no question.
        assert!(!rig().ui.get_recent_question_open());

        let r = unasked();
        assert!(r.ui.get_recent_question_open(), "a new install is asked");
        assert!(
            !r.ctl.borrow().settings().recent_history,
            "nothing is kept yet"
        );
        assert!(
            ElementHandle::find_by_accessible_label(&r.ui, "Keep what you copy in Recent?").count()
                > 0
        );
        r.ui.invoke_recent_question_answered(true);
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_recent_question_open(), "Yes closes the question");
        assert!(r.ctl.borrow().settings().recent_history);
        assert!(r.ctl.borrow().settings().recent_history_asked);

        let r = unasked();
        r.ui.invoke_recent_question_answered(false);
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_recent_question_open(), "No closes the question");
        assert!(!r.ctl.borrow().settings().recent_history);
        assert!(
            r.ctl.borrow().settings().recent_history_asked,
            "and it is not asked again"
        );
    });
}

/// A Panel on a new install: the Recent question is up.
fn recent_question_rig() -> Rig {
    rig_settings(
        demo::store(now()).expect("demo store"),
        true,
        Vec::new(),
        Settings::new_install(),
    )
}

/// Esc on the first-run question is No: nothing is kept, and it is not asked again.
#[test]
fn escape_on_the_recent_question_answers_no() {
    on_ui_thread(|| {
        let r = recent_question_rig();
        assert!(r.ui.get_recent_question_open());
        press(r.window(), &key(Key::Escape));
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_recent_question_open(), "Esc closes the question");
        assert!(!r.ctl.borrow().settings().recent_history, "Esc is No");
        assert!(r.ctl.borrow().settings().recent_history_asked);
    });
}

/// By keyboard alone: focus starts inside the dialog (not on the Panel behind it), Tab reaches No and
/// then Yes, and Space on Yes answers Yes. Enter on the card is not Yes: consent is never given by a
/// stray key.
#[test]
fn the_recent_question_is_answered_by_keyboard_and_enter_alone_is_not_yes() {
    on_ui_thread(|| {
        let r = recent_question_rig();
        press(r.window(), "\n");
        slint::platform::update_timers_and_animations();
        assert!(
            r.ui.get_recent_question_open() && !r.ctl.borrow().settings().recent_history,
            "Enter on the card does not say Yes"
        );
        press(r.window(), &key(Key::Tab));
        press(r.window(), &key(Key::Tab));
        press(r.window(), " ");
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_recent_question_open(), "Tab, Tab, Space answers");
        assert!(
            r.ctl.borrow().settings().recent_history,
            "the second button is Yes"
        );
    });
}

#[test]
fn the_panel_shows_the_demo_library() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_board_name(), "Work");
        assert_eq!(r.ui.get_tabs().row_count(), 3);
        assert_eq!(r.ui.get_pinned().row_count(), 3);
        assert_eq!(r.ui.get_rows().row_count(), 6);
        assert_eq!(r.titles()[0], "Thanks, received");
        assert_eq!(r.ui.get_target_name(), "Mail");
        assert_eq!(r.ui.get_target_title(), "New message");
        assert_eq!(r.ui.get_toast_text(), "");
        let sensitive = r.ui.get_rows().row_data(5).expect("row");
        assert_eq!(sensitive.title, "Server password");
        assert_eq!(
            sensitive.preview, "",
            "a sensitive preview never reaches the window"
        );
    });
}

#[test]
fn holding_a_sensitive_row_reveals_its_text_and_releasing_hides_it() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_rows().row_data(5).unwrap().preview, "");
        r.ui.invoke_reveal_requested(5, true);
        assert_eq!(r.ui.get_revealed_index(), 5);
        assert_eq!(
            r.ui.get_rows().row_data(5).unwrap().preview,
            "hunter2-correct-horse"
        );
        r.ui.invoke_reveal_requested(5, false);
        assert_eq!(r.ui.get_revealed_index(), -1);
        assert_eq!(r.ui.get_rows().row_data(5).unwrap().preview, "");
        r.ui.invoke_reveal_requested(0, true);
        assert_eq!(r.ui.get_revealed_index(), -1, "only sensitive rows reveal");
    });
}

#[test]
fn space_on_a_row_opens_the_preview_over_the_panel_and_keeps_a_secret_masked() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_viewer().open, "closed until asked");
        r.ui.invoke_viewer_requested(0);
        let open = r.ui.get_viewer();
        assert!(open.open && !open.masked && !open.text.is_empty());
        r.ui.invoke_viewer_closed();
        assert!(!r.ui.get_viewer().open);
        r.ui.invoke_viewer_requested(5);
        let secret = r.ui.get_viewer();
        assert!(secret.masked, "a secret stays masked");
        assert_ne!(secret.text, "hunter2-correct-horse");
        r.ui.invoke_reveal_requested(5, true);
        assert_eq!(r.ui.get_viewer().text, "hunter2-correct-horse");
        r.ui.invoke_reveal_requested(5, false);
        assert!(r.ui.get_viewer().masked);
    });
}

#[test]
fn the_stack_strip_shows_the_marks_and_its_end_button_ends_the_stack() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_stack_visible());
        let id = r.ctl.borrow().view().rows[0].id;
        r.ctl.borrow_mut().toggle_stack_mark(id);
        r.ui.invoke_query_changed("".into());
        assert!(r.ui.get_stack_visible());
        assert_eq!(r.ui.get_stack_count(), 1);
        assert_eq!(
            r.ui.get_rows().row_data(0).expect("row").stack_position,
            1,
            "the marked card wears its place in the stack"
        );
        assert_eq!(r.ui.get_rows().row_data(1).expect("row").stack_position, 0);
        assert!(!r.ui.get_stack_running(), "nothing has been pasted yet");
        r.ui.invoke_stack_ended();
        assert!(!r.ui.get_stack_visible());
    });
}

#[test]
fn a_context_menu_request_opens_the_item_menu_and_dismissing_closes_it() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_item_menu_open());
        r.ui.invoke_context_menu_requested(1, 10.0, 10.0);
        assert!(r.ui.get_item_menu_open());
        assert!(r.ui.get_item_menu_entries().row_count() >= 5);
        r.ui.invoke_item_menu_dismissed();
        assert!(!r.ui.get_item_menu_open());
        r.ui.invoke_pinned_context_menu_requested(0, 10.0, 10.0);
        assert!(r.ui.get_item_menu_open());
    });
}

#[test]
fn a_list_menu_request_opens_the_list_menu_and_dismissing_closes_it() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_list_menu_open());
        r.ui.invoke_list_menu_requested(1);
        assert!(r.ui.get_list_menu_open());
        r.ui.invoke_list_menu_dismissed();
        assert!(!r.ui.get_list_menu_open());
        r.ui.invoke_list_menu_requested(1);
        r.ui.invoke_list_menu_activated(0);
        assert!(!r.ui.get_list_menu_open(), "a choice closes the menu");
    });
}

#[test]
fn delete_on_the_list_menu_trashes_at_once_with_undo_and_opens_no_editor() {
    // O52: Delete asked inside the list editor. UX-20: a list goes to the Trash, so it acts at
    // once and offers Undo; there is no dialog.
    on_ui_thread(|| {
        let r = rig();
        let lists = r.ui.get_tabs().row_count();
        r.ui.invoke_list_menu_requested(1);
        r.ui.invoke_list_menu_activated(1);
        assert!(!r.ui.get_list_menu_open());
        assert_eq!(r.ui.get_tabs().row_count(), lists - 1);
        assert!(
            r.ctl.borrow_mut().main_screen().editor.is_none(),
            "no list editor opens"
        );
        assert_eq!(r.ui.get_toast_undo_label(), "Undo");
        r.ui.invoke_toast_undo();
        assert_eq!(r.ui.get_tabs().row_count(), lists, "Undo restores the list");
    });
}

#[test]
fn typing_in_the_search_filters_the_rows() {
    on_ui_thread(|| {
        let r = rig();
        type_text(r.window(), "retry");
        assert_eq!(r.ui.get_query(), "retry");
        assert_eq!(r.titles()[0], "Retry helper", "search spans lists");
        assert_eq!(
            r.ui.get_rows().row_data(0).expect("row").list_name,
            "Work · Code"
        );
        press(r.window(), &key(Key::Escape));
        assert_eq!(r.ui.get_query(), "", "Esc clears the search first");
        assert_eq!(r.ui.get_rows().row_count(), 6);
        assert!(r.window().is_visible(), "and does not hide the Panel");
    });
}

fn suggestion_texts(r: &Rig) -> Vec<String> {
    r.ui.get_suggestions()
        .iter()
        .map(|row| row.text.to_string())
        .collect()
}

#[test]
fn typing_a_word_offers_suggestions_and_down_or_tab_enters_the_dropdown() {
    on_ui_thread(|| {
        let r = rig();
        type_text(r.window(), "ret");
        let offered = suggestion_texts(&r);
        assert!(offered.contains(&"retry".to_owned()), "{offered:?}");
        assert!(offered.len() <= 6);
        assert_eq!(
            r.ui.get_suggest_current(),
            -1,
            "the keyboard is still in the field"
        );
        press(r.window(), &key(Key::DownArrow));
        assert_eq!(r.ui.get_suggest_current(), 0, "Down enters the dropdown");
        press(r.window(), &key(Key::UpArrow));
        assert_eq!(
            r.ui.get_suggest_current(),
            -1,
            "Up from the first row leaves it"
        );
        press(r.window(), &key(Key::Tab));
        assert_eq!(r.ui.get_suggest_current(), 0, "Tab enters it too");
    });
}

#[test]
fn tab_on_a_row_closes_the_dropdown_and_never_cycles() {
    on_ui_thread(|| {
        let r = rig();
        type_text(r.window(), "ret");
        press(r.window(), &key(Key::Tab));
        assert_eq!(r.ui.get_suggest_current(), 0, "the first Tab enters row 0");
        press(r.window(), &key(Key::Tab));
        assert!(
            suggestion_texts(&r).is_empty(),
            "Tab on a row closes the dropdown"
        );
        assert_eq!(r.ui.get_suggest_current(), -1);
        assert_eq!(r.ui.get_query(), "ret", "and chooses nothing");
    });
}

#[test]
fn down_on_the_last_suggestion_goes_on_to_the_results() {
    on_ui_thread(|| {
        let r = rig();
        type_text(r.window(), "re");
        let before = r.ui.get_selected_index();
        for _ in 0..suggestion_texts(&r).len() {
            press(r.window(), &key(Key::DownArrow));
        }
        assert!(r.ui.get_suggest_open());
        press(r.window(), &key(Key::DownArrow));
        assert!(!r.ui.get_suggest_open());
        assert_eq!(r.ui.get_selected_index(), before + 1);
        assert_eq!(r.ui.get_query(), "re");
    });
}

#[test]
fn down_after_the_dropdown_closed_moves_through_the_results() {
    on_ui_thread(|| {
        let r = rig();
        type_text(r.window(), "re");
        assert!(r.ui.get_suggest_open());
        let before = r.ui.get_selected_index();
        press(r.window(), &key(Key::Escape));
        assert!(!r.ui.get_suggest_open());
        press(r.window(), &key(Key::DownArrow));
        assert_eq!(r.ui.get_selected_index(), before + 1);
    });
}

#[test]
fn rows_made_for_other_text_are_stale_hidden_and_ignore_keys() {
    on_ui_thread(|| {
        let r = rig();
        type_text(r.window(), "ret");
        assert!(r.ui.get_suggest_open());
        r.ui.set_query("zzz".into());
        assert!(
            !r.ui.get_suggest_open(),
            "a programmatic change hides the old rows"
        );
        press(r.window(), &key(Key::DownArrow));
        assert_eq!(
            r.ui.get_suggest_current(),
            -1,
            "and Down is not taken by them"
        );
    });
}

#[test]
fn enter_on_a_suggestion_replaces_only_the_word_and_searches_it() {
    on_ui_thread(|| {
        let r = rig();
        type_text(r.window(), "ret");
        let first = suggestion_texts(&r)[0].clone();
        press(r.window(), &key(Key::DownArrow));
        press(r.window(), &key(Key::Return));
        assert_eq!(r.ui.get_query().to_string(), first);
        assert!(
            suggestion_texts(&r).is_empty(),
            "choosing empties the dropdown"
        );
        assert!(r.window().is_visible(), "and pastes nothing");
    });
}

#[test]
fn escape_closes_the_dropdown_first_and_keeps_the_query() {
    on_ui_thread(|| {
        let r = rig();
        type_text(r.window(), "ret");
        assert_ne!(suggestion_texts(&r), [] as [std::string::String; 0]);
        press(r.window(), &key(Key::Escape));
        assert_eq!(suggestion_texts(&r), [] as [std::string::String; 0]);
        assert_eq!(
            r.ui.get_query(),
            "ret",
            "the first Esc only closes the dropdown"
        );
        press(r.window(), &key(Key::Escape));
        assert_eq!(r.ui.get_query(), "", "the next Esc clears the search");
    });
}

#[test]
fn alt_3_pastes_the_third_item_and_counts_the_use() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.uses(2), 0);
        chord(r.window(), &[Key::Alt], "3");
        r.finish_paste();
        {
            let ctl = r.ctl.borrow();
            let services = ctl.services();
            assert_eq!(
                services.clipboard.written[0].data(),
                [Data::Text(
                    "I'm away until Monday with limited email. For anything urgent, please call the office."
                        .into()
                )]
            );
            assert!(
                services.keyboard.sent[0].contains(&KeyEvent {
                    key: PlatformKey::V,
                    down: true
                }),
                "Ctrl+V reached the fake keyboard"
            );
        }
        assert_eq!(r.uses(2), 1);
        assert_eq!(r.ui.get_toast_text(), "Pasted “Out of office” into Mail");
        assert_eq!(r.targets.refocus_count(), 1);
    });
}

#[test]
fn enter_pastes_the_selected_row_and_shift_enter_only_copies() {
    on_ui_thread(|| {
        let r = rig();
        // Row 2 is the template, which asks for answers; rows 1 and 3 are plain text.
        press(r.window(), &key(Key::DownArrow));
        press(r.window(), &key(Key::DownArrow));
        chord(r.window(), &[Key::Shift], &key(Key::Return));
        {
            let ctl = r.ctl.borrow();
            assert!(
                ctl.services().keyboard.sent.is_empty(),
                "no keys for a copy"
            );
            assert_eq!(ctl.services().clipboard.log, ["persistent:1"]);
        }
        assert_eq!(r.uses(2), 1);
        assert_eq!(r.ui.get_toast_text(), "Copied");
        press(r.window(), &key(Key::Return));
        assert_eq!(
            r.ctl.borrow().services().keyboard.sent.len(),
            1,
            "plain Enter pastes"
        );
    });
}

#[test]
fn escape_on_an_empty_search_hides_the_panel() {
    on_ui_thread(|| {
        let r = rig();
        press(r.window(), &key(Key::Escape));
        assert!(!r.window().is_visible());
        assert!(!r.ctl.borrow().visible());
        assert_eq!(*r.effects.borrow(), [Effect::HidePanel]);
    });
}

#[test]
fn ctrl_shift_p_is_the_palette_chord_and_leaves_keep_on_top_alone() {
    // DESIGN.md shortcuts table: Ctrl+Shift+P opens Commands; the pin has no chord.
    on_ui_thread(|| {
        let r = rig();
        assert!(r.ctl.borrow().view().on_top);
        chord(r.window(), &[Key::Control, Key::Shift], "P");
        assert!(r.ctl.borrow().view().on_top, "the pin is not flipped");
        assert!(r.ui.get_on_top());
        assert!(r.ctl.borrow().settings().panel_pinned);
    });
}

#[test]
fn the_close_button_hides_and_the_pin_button_reaches_the_controller() {
    on_ui_thread(|| {
        let r = rig();
        assert!(r.ctl.borrow().view().on_top);
        r.button("Keep Panel open")
            .invoke_accessible_default_action();
        assert!(!r.ctl.borrow().view().on_top);
        assert!(!r.ui.get_on_top());
        r.button("Close Panel").invoke_accessible_default_action();
        assert!(!r.window().is_visible());
    });
}

#[test]
fn the_toggle_hotkey_hides_and_shows_the_panel() {
    on_ui_thread(|| {
        let r = rig();
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert!(!r.window().is_visible());
        r.targets.set(None);
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert!(r.window().is_visible());
        assert_eq!(
            r.ui.get_target_name(),
            "",
            "the Target is read when the Panel shows"
        );
        // The other hotkeys are handled inside the controller: no effect for the host.
        r.binding.hotkey(HotkeyAction::Picker);
        r.binding.hotkey(HotkeyAction::Capture);
        r.binding.hotkey(HotkeyAction::PasteNext);
        assert_eq!(*r.effects.borrow(), [Effect::HidePanel, Effect::ShowPanel]);
        assert!(r.ctl.borrow().picker().is_some());
    });
}

/// What the Panel has asked of the machine so far, the event loop having run once.
fn asked(r: &Rig) -> Vec<&'static str> {
    slint::platform::update_timers_and_animations();
    r.host.calls.borrow().clone()
}

#[test]
fn a_panel_shown_by_the_hotkey_the_tray_or_a_second_launch_takes_the_keyboard() {
    on_ui_thread(|| {
        let r = rig();
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert_eq!(asked(&r), ["release"], "hiding gives the keyboard back");
        r.host.calls.borrow_mut().clear();
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert_eq!(asked(&r), ["activate"], "the hotkey");
        r.binding.tray(TrayEvent::TogglePanel);
        r.host.calls.borrow_mut().clear();
        r.binding.tray(TrayEvent::TogglePanel);
        assert_eq!(asked(&r), ["activate"], "the tray");
        r.binding.hotkey(HotkeyAction::TogglePanel);
        r.host.calls.borrow_mut().clear();
        r.binding.show();
        assert_eq!(asked(&r), ["activate"], "a second launch");
    });
}

#[test]
fn escape_hands_the_keyboard_back_before_the_panel_hides() {
    on_ui_thread(|| {
        let r = rig();
        r.host.calls.borrow_mut().clear();
        press(r.window(), &key(Key::Escape));
        assert!(!r.window().is_visible());
        assert_eq!(asked(&r), ["release"]);
    });
}

#[test]
fn a_click_into_the_search_box_takes_the_keyboard() {
    on_ui_thread(|| {
        let r = rig();
        // The window loses the keyboard (another app in front) and the user clicks back into
        // the box: it is focused again, and the host is asked for the keyboard.
        r.window()
            .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(false));
        assert!(!r.ui.get_search_focused());
        asked(&r);
        r.host.calls.borrow_mut().clear();
        r.window()
            .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
        assert!(r.ui.get_search_focused());
        assert_eq!(asked(&r), ["activate"]);
    });
}

#[test]
fn a_second_launch_shows_a_hidden_panel() {
    on_ui_thread(|| {
        let r = rig();
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert!(!r.window().is_visible());
        r.binding.show();
        assert!(r.window().is_visible());
        // Run again while it is up: the Main window opens instead.
        r.binding.show();
        assert_eq!(r.effects.borrow().last(), Some(&Effect::OpenMainWindow));
    });
}

#[test]
fn a_target_change_updates_the_footer() {
    on_ui_thread(|| {
        let r = rig();
        r.targets.set(Some(app("notepad++.exe", "notes.txt")));
        r.binding.target_changed();
        assert_eq!(r.ui.get_target_name(), "Notepad++");
        assert_eq!(r.ui.get_target_title(), "notes.txt");
        r.targets.set(None);
        r.binding.target_changed();
        assert_eq!(r.ui.get_target_name(), "", "empty means a click copies");
    });
}

#[test]
fn picking_a_list_tab_shows_that_list() {
    on_ui_thread(|| {
        let r = rig();
        chord(r.window(), &[Key::Control], &key(Key::Tab));
        assert_eq!(r.ui.get_current_tab(), 1);
        assert_eq!(r.titles(), ["Home address", "Office"]);
        assert_eq!(
            r.ctl
                .borrow()
                .model()
                .list()
                .map(|l| l.name.as_str().to_owned()),
            Some("Addresses".into())
        );
    });
}

#[test]
fn the_board_menu_lists_boards_and_switches() {
    on_ui_thread(|| {
        let r = rig();
        r.button("Board: Work").invoke_accessible_default_action();
        assert!(r.ui.get_board_menu_open());
        let entries = r.ui.get_board_menu_entries();
        assert_eq!(
            entries.row_count(),
            2 + 1 + 2,
            "boards, a divider, New and Manage"
        );
        assert!(entries.row_data(2).unwrap().separator);
        assert!(!entries.row_data(3).unwrap().separator);
        assert_eq!(entries.row_data(4).unwrap().text, "Manage boards\u{2026}");
        r.ui.invoke_focus_search();
        r.ui.invoke_board_menu_activated(1);
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_board_menu_open());
        assert_eq!(r.ui.get_board_name(), "Personal");
        assert_eq!(r.titles(), ["Shopping list"]);
    });
}

#[test]
fn a_template_that_needs_answers_opens_the_fill_form_and_changes_nothing() {
    on_ui_thread(|| {
        let r = rig();
        chord(r.window(), &[Key::Alt], "2");
        assert_eq!(r.ui.get_toast_text(), "");
        assert_eq!(r.uses(1), 0);
        let ctl = r.ctl.borrow();
        assert_eq!(ctl.services().clipboard.log, Vec::<String>::new());
        assert_eq!(ctl.fill().map(|f| f.fields().len()), Some(2));
    });
}

#[test]
fn the_toast_walks_through_its_phases_on_mock_time_and_then_goes() {
    on_ui_thread(|| {
        let r = rig();
        chord(r.window(), &[Key::Alt], "1");
        r.finish_paste();
        assert_eq!(r.ui.get_toast_text(), "Pasted “Thanks, received” into Mail");
        assert_eq!(r.ui.get_toast_phase(), snipdeck_ui::ToastPhase::Enter);
        i_slint_backend_testing::mock_elapsed_time(TOAST_ENTER);
        assert_eq!(r.ui.get_toast_phase(), snipdeck_ui::ToastPhase::Hold);
        i_slint_backend_testing::mock_elapsed_time(TOAST_HOLD);
        // The toast names the item (blind test 2 M14): 36 characters are read for 1 s + 36 × 60 ms, longer
        // than the 2.5 s base hold (SPEC 5.7a).
        assert_eq!(r.ui.get_toast_phase(), snipdeck_ui::ToastPhase::Hold);
        let read = TOAST_READ_BASE + TOAST_READ_PER_CHAR * 36;
        i_slint_backend_testing::mock_elapsed_time(read.saturating_sub(TOAST_HOLD));
        assert_eq!(r.ui.get_toast_phase(), snipdeck_ui::ToastPhase::Exit);
        i_slint_backend_testing::mock_elapsed_time(TOAST_EXIT);
        assert_eq!(r.ui.get_toast_text(), "");
    });
}

#[test]
fn the_tray_icon_toggles_the_panel_opens_the_menu_actions_and_quits() {
    on_ui_thread(|| {
        let r = rig();
        r.binding.tray(TrayEvent::TogglePanel);
        assert!(!r.window().is_visible());
        r.binding.tray(TrayEvent::TogglePanel);
        assert!(r.window().is_visible());
        r.binding.tray(TrayEvent::HotkeysPaused(true));
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert!(r.window().is_visible(), "paused hotkeys do nothing");
        r.binding.tray(TrayEvent::OpenSnipdeck);
        r.binding.tray(TrayEvent::Quit);
        assert_eq!(
            *r.effects.borrow(),
            [
                Effect::HidePanel,
                Effect::ShowPanel,
                Effect::SetHotkeysPaused(true),
                Effect::OpenMainWindow,
                Effect::Quit
            ]
        );
    });
}

/// The owner's report: close the Panel, then "Open Panel" in the tray menu does nothing. The
/// close button and the tray event go through the same binding the real tray thread feeds.
#[test]
fn open_panel_in_the_tray_menu_brings_back_a_panel_closed_with_its_button() {
    on_ui_thread(|| {
        let r = rig();
        r.button("Close Panel").invoke_accessible_default_action();
        assert!(!r.window().is_visible(), "closed to the tray");
        r.binding.tray(TrayEvent::OpenPanel);
        assert!(r.window().is_visible(), "Open Panel shows it again");
        assert!(
            r.ctl.borrow().view().on_top,
            "and it is still the same Panel"
        );
        // The window host raises the Panel on every ShowPanel, also when it counts as shown
        // already but is buried under other windows: Open Panel must always say so.
        r.binding.tray(TrayEvent::OpenPanel);
        assert!(r.window().is_visible());
        // The tray's left click brings it back from hidden in the same way.
        r.button("Close Panel").invoke_accessible_default_action();
        r.binding.tray(TrayEvent::TogglePanel);
        assert!(r.window().is_visible());
        assert_eq!(
            *r.effects.borrow(),
            [
                Effect::HidePanel,
                Effect::ShowPanel,
                Effect::ShowPanel,
                Effect::HidePanel,
                Effect::ShowPanel,
            ]
        );
    });
}

#[test]
fn without_a_tray_icon_the_close_button_quits_instead_of_hiding() {
    on_ui_thread(|| {
        let r = rig_with_tray(false);
        r.button("Close Panel").invoke_accessible_default_action();
        assert!(
            r.window().is_visible(),
            "the host quits; the window is not hidden first"
        );
        assert_eq!(*r.effects.borrow(), [Effect::Quit]);
    });
}

#[test]
fn windows_dark_mode_and_high_contrast_reach_the_window() {
    on_ui_thread(|| {
        let r = rig();
        let look = r.ui.global::<snipdeck_ui::SystemLook<'_>>();
        assert!(!r.ui.get_dark());
        assert!(!look.get_high_contrast());

        r.binding.system_look(SystemLook {
            dark: true,
            high_contrast: None,
            accent: None,
            reduce_motion: false,
        });
        assert!(r.ui.get_dark(), "theme = system follows Windows");

        let hc = HighContrast::default();
        r.binding.system_look(SystemLook {
            dark: false,
            high_contrast: Some(HighContrast {
                highlight: snipdeck_platform::system_look::Rgb { r: 1, g: 2, b: 3 },
                ..hc
            }),
            accent: None,
            reduce_motion: false,
        });
        assert!(look.get_high_contrast());
        assert_eq!(look.get_hc_highlight(), slint::Color::from_rgb_u8(1, 2, 3));
        assert_eq!(look.get_hc_window(), slint::Color::from_rgb_u8(0, 0, 0));

        r.binding.system_look(SystemLook::default());
        assert!(!look.get_high_contrast());
        assert!(!r.ui.get_dark());
    });
}

#[test]
fn reduced_motion_reaches_the_window_from_windows_or_the_setting() {
    on_ui_thread(|| {
        let r = rig();
        let look = r.ui.global::<snipdeck_ui::SystemLook<'_>>();
        assert!(!look.get_reduced_motion());

        r.binding.system_look(SystemLook {
            reduce_motion: true,
            ..SystemLook::default()
        });
        assert!(look.get_reduced_motion(), "Windows animation effects off");

        r.binding.system_look(SystemLook::default());
        assert!(!look.get_reduced_motion());
        r.ctl
            .borrow_mut()
            .update_settings(|s| s.reduce_motion = true);
        r.binding.system_look(SystemLook::default());
        assert!(look.get_reduced_motion(), "the Snipdeck setting");
    });
}

#[test]
fn the_paste_as_row_has_its_name_and_the_second_level_takes_arrows_enter_and_escape() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_context_menu_requested(0, 10.0, 10.0);
        r.binding.redraw();
        assert!(r.ui.get_item_menu_open());
        // The accessible name of the row is its text.
        let row = element(&r.ui, "Paste as…", AccessibleRole::ListItem);
        assert_eq!(row.accessible_enabled(), Some(true));
        let at =
            r.ui.get_item_menu_entries()
                .iter()
                .position(|e| e.text == "Paste as…")
                .expect("a Paste as row");
        // Walk the ring down to the row (the menu opens on its first row), as a keyboard user would.
        let downs =
            r.ui.get_item_menu_entries()
                .iter()
                .take(at)
                .filter(|e| !e.separator && !e.hidden && !e.disabled)
                .count();
        for _ in 0..downs {
            press(r.window(), &key(Key::DownArrow));
        }
        r.ui.invoke_item_menu_activated(i32::try_from(at).expect("index"));
        r.binding.redraw();
        // The second level replaces the first, with the nine choices as rows.
        assert!(r.ui.get_item_menu_open());
        let texts: Vec<String> =
            r.ui.get_item_menu_entries()
                .iter()
                .map(|e| e.text.to_string())
                .collect();
        assert_eq!(
            texts,
            [
                "Plain text",
                "UPPERCASE",
                "lowercase",
                "Title Case",
                "Trimmed",
                "slug-like-this",
                "Sentence case",
                "camelCase",
                "snake_case",
                "URL-encoded",
                "First word",
                "Last word",
                "JSON string",
                "Markdown quote",
                "Markdown code block"
            ]
        );
        let _ = element(&r.ui, "UPPERCASE", AccessibleRole::ListItem);
        // Esc goes back one level (blind test 4, M1) and pastes nothing; a second Esc closes the menu.
        press(r.window(), &key(Key::Escape));
        r.binding.redraw();
        assert!(
            r.ui.get_item_menu_open(),
            "Esc goes back to the first level"
        );
        assert!(
            r.ui.get_item_menu_entries()
                .iter()
                .any(|e| e.text == "Paste as…"),
            "the first level is back"
        );
        // Going back puts the cursor on the row that opened the level, not on the first row (review of M1): Enter
        // opens "Paste as…" again.
        assert!(
            at > 0,
            "Paste as… is not the first row, so this tells them apart"
        );
        press(r.window(), &key(Key::Return));
        r.binding.redraw();
        assert!(
            r.ui.get_item_menu_entries()
                .iter()
                .any(|e| e.text == "UPPERCASE"),
            "Enter on the restored cursor reopens the second level"
        );
        press(r.window(), &key(Key::Escape));
        r.binding.redraw();
        press(r.window(), &key(Key::Escape));
        r.binding.redraw();
        assert!(!r.ui.get_item_menu_open(), "a second Esc closes the menu");
        assert_eq!(r.ctl.borrow().services().clipboard.written.len(), 0);

        // The level starts on its first row (blind test 4, M1); Down moves the ring and Enter chooses: the second row is
        // UPPERCASE.
        r.ui.invoke_context_menu_requested(0, 10.0, 10.0);
        r.binding.redraw();
        r.ui.invoke_item_menu_activated(i32::try_from(at).expect("index"));
        r.binding.redraw();
        press(r.window(), &key(Key::DownArrow));
        press(r.window(), &key(Key::Return));
        r.binding.redraw();
        assert!(!r.ui.get_item_menu_open(), "choosing closes it");
        let ctl = r.ctl.borrow();
        let written = &ctl.services().clipboard.written;
        assert_eq!(written.len(), 1);
        let Data::Text(text) = &written[0].data()[0] else {
            panic!("plain text")
        };
        assert_eq!(*text, text.to_uppercase(), "pasted as UPPERCASE");
    });
}

#[test]
fn ctrl_p_pins_the_selected_row_and_unpins_it_again_and_the_menu_row_shows_the_key() {
    on_ui_thread(|| {
        let r = rig();
        let id: ItemId = r.ctl.borrow().model().rows()[0].id;
        let pinned = |r: &Rig| r.ctl.borrow().store().item(id).expect("item").pinned;
        let before = pinned(&r);
        chord(r.window(), &[Key::Control], "p");
        assert_eq!(pinned(&r), !before, "Ctrl+P toggles the selected row");
        chord(r.window(), &[Key::Control], "p");
        assert_eq!(pinned(&r), before, "and toggles it back");

        r.ui.invoke_context_menu_requested(0, 10.0, 10.0);
        assert!(r.ui.get_item_menu_open());
        let entries = r.ui.get_item_menu_entries();
        let pin = entries
            .iter()
            .find(|row| row.text.starts_with("Pin") || row.text.starts_with("Unpin"))
            .expect("a Pin row in the item menu");
        assert_eq!(pin.shortcut, "Ctrl+P");
    });
}

#[test]
fn an_explicit_theme_ignores_windows_dark_mode() {
    on_ui_thread(|| {
        let r = rig();
        r.ctl.borrow_mut().set_theme(Theme::Light);
        r.binding.system_look(SystemLook {
            dark: true,
            high_contrast: None,
            accent: None,
            reduce_motion: false,
        });
        assert!(!r.ui.get_dark());
    });
}

#[test]
fn windows_are_painted_in_the_theme_window_colour_before_their_first_frame() {
    // O52: a window flashed white between showing and its first frame. The colour Windows
    // paints first is the theme's `bg-app`, and it follows a theme change.
    on_ui_thread(|| {
        let r = rig();
        let erase = snipdeck_app::native_window::erase_colour;
        r.ctl.borrow_mut().set_theme(Theme::Dark);
        r.binding.system_look(SystemLook::default());
        assert_eq!(
            erase(),
            Some((0x11, 0x0F, 0x0D)),
            "dark bg-app (neutral-900)"
        );
        r.ctl.borrow_mut().set_theme(Theme::Light);
        r.binding.system_look(SystemLook::default());
        let light = erase().expect("a colour");
        assert_ne!(light, (0xFF, 0xFF, 0xFF), "never the default white");
        assert_ne!(light, (0x11, 0x0F, 0x0D), "follows the theme");
    });
}

#[test]
fn a_changed_setting_is_written_when_the_quiet_timer_fires_on_the_injected_clock() {
    on_ui_thread(|| {
        let r = rig();
        let temp = tempfile::tempdir().expect("dir");
        let file = temp.path().join("settings.json");
        r.ctl.borrow_mut().set_settings_saver(SettingsSaver::new(
            Box::new(FileSink::new(temp.path())),
            Settings::default(),
        ));

        r.ctl.borrow_mut().set_theme(Theme::Dark);
        // Any redraw arms the timer for what is waiting.
        r.binding.system_look(SystemLook::default());
        assert!(r.ui.get_dark());

        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(400));
        r.clock.set(at("2026-10-17T10:30:00.4Z"));
        assert!(!file.exists(), "inside the quiet time");

        // Slint's mock time and the app's clock are both moved to the due moment.
        r.clock.set(at("2026-10-17T10:30:00.5Z"));
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
        assert_eq!(
            snipdeck_app::paths::read_settings(temp.path())
                .settings
                .theme,
            Theme::Dark
        );
        assert_eq!(r.ctl.borrow().settings_wait(), None);
    });
}

// ---- The Panel menu (kebab), row actions and the window frame -------------------------------

fn centre(element: &ElementHandle) -> slint::LogicalPosition {
    let at = element.absolute_position();
    let size = element.size();
    slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

/// The element of row `n`: a card, or a group's header.
fn row_element(r: &Rig, n: usize) -> ElementHandle {
    let row = r.ui.get_rows().row_data(n).expect("a row");
    let role = if row.is_header {
        AccessibleRole::Button
    } else {
        AccessibleRole::ListItem
    };
    ElementQuery::from_root(&r.ui)
        .match_accessible_role(role)
        .find_all()
        .into_iter()
        .find(|e| {
            e.accessible_label().is_some_and(|l| {
                if row.is_header {
                    e.accessible_expanded().is_some() && l.contains(row.title.as_str())
                } else {
                    l.starts_with(row.title.as_str())
                }
            })
        })
        .unwrap_or_else(|| panic!("no row {}", row.title))
}

/// A real drag of row `from` onto row `onto`; `down`: how far below its middle the drag ends, in
/// parts of its height.
fn drag_onto(r: &Rig, from: usize, onto: usize, down: f32) {
    let to = row_element(r, onto);
    let (start, mut end) = (centre(&row_element(r, from)), centre(&to));
    end.y += to.size().height * down;
    let button = slint::platform::PointerEventButton::Left;
    let send = |e| r.window().dispatch_event(e);
    send(WindowEvent::PointerMoved { position: start });
    send(slint::platform::WindowEvent::PointerPressed {
        position: start,
        button,
    });
    for step in 1..=10_u8 {
        let y = start.y + (end.y - start.y) * f32::from(step) / 10.0;
        let position = slint::LogicalPosition::new(start.x, y);
        send(WindowEvent::PointerMoved { position });
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(30));
    }
    send(slint::platform::WindowEvent::PointerReleased {
        position: end,
        button,
    });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
    slint::platform::update_timers_and_animations();
}

/// Blind round 7, R1: a card dragged up onto the first card of a group goes into that group, and
/// onto the upper half of its header between the two groups; never to the end of the group above,
/// also when that one is folded.
#[test]
fn a_card_dragged_up_to_a_group_never_lands_in_the_group_above() {
    on_ui_thread(|| {
        for folded in [false, true] {
            // Onto (rows below "Second"'s header, part of the height), and where the card is then.
            for (onto, down, below, depth) in [(1, -0.25, 1, 1), (1, 0.25, 2, 1), (0, -0.25, -1, 0)]
            {
                let r = rig();
                r.window().set_size(slint::LogicalSize::new(320.0, 1000.0));
                two_groups_in_window(&r);
                if folded {
                    r.ctl.borrow_mut().group_collapse(0, None);
                    r.binding.redraw();
                    slint::platform::update_timers_and_animations();
                }
                let find = |title: &str| {
                    let at = row_titles(&r).iter().position(|t| t == title);
                    at.unwrap_or_else(|| panic!("no row {title}"))
                };
                let second = find("Second");
                assert_eq!(second, if folded { 1 } else { 3 });
                let card = row_titles(&r)[second + 3].clone();
                drag_onto(&r, second + 3, second + onto, down);
                let at = i32::try_from(find(&card)).unwrap();
                let header = i32::try_from(find("Second")).unwrap();
                let row = r.ui.get_rows().row_data(find(&card)).unwrap();
                assert_eq!(
                    (at - header, row.depth),
                    (below, depth),
                    "folded {folded}, onto {onto} {down}: {:?}",
                    row_titles(&r)
                );
            }
        }
    });
}

/// The row at a place is another card after a reorder, though the window keeps its element: a drag
/// takes the card under the pointer, not the one that was there before.
#[test]
fn a_drag_after_the_panels_rows_changed_places_moves_the_card_under_the_pointer() {
    on_ui_thread(|| {
        let r = rig();
        let before = r.titles();
        let mut want = before;
        for (from, onto) in [(0, 1), (0, 1), (1, 2), (0, 2), (2, 0), (1, 2)] {
            drag_onto(&r, from, onto, 0.0);
            let card = want.remove(from);
            want.insert(onto, card);
            assert_eq!(r.titles(), want, "row {from} onto row {onto}");
        }
    });
}

/// Moves the pointer to `position` and lets the hover timers (the tooltip's delay) run.
fn move_to(window: &slint::Window, position: slint::LogicalPosition) {
    window.dispatch_event(WindowEvent::PointerMoved { position });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(700));
    slint::platform::update_timers_and_animations();
}

/// A left click at `position`, the way the winit backend delivers one.
fn click_at(window: &slint::Window, position: slint::LogicalPosition) {
    let button = slint::platform::PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
    window.dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
    slint::platform::update_timers_and_animations();
}

/// The rows that show while both groups are folded (audit item 31: Dock, Keep on top and Reset sit
/// under "Window"; Shortcuts, Troubleshoot, the guide and About under "Help").
const MENU_ROWS: [&str; 14] = [
    "Nothing to undo",
    "Nothing to redo",
    "Paste stack (mark items)",
    "Commands\u{2026}",
    "Keyboard shortcuts",
    "Settings\u{2026}",
    "Open Main window",
    "New item",
    "Take screenshot",
    "Pause shortcuts",
    "Select items",
    "Window",
    "Help",
    "Quit",
];

fn open_menu(r: &Rig) {
    r.window().set_size(slint::LogicalSize::new(320.0, 760.0));
    slint::platform::update_timers_and_animations();
    click(r.window(), &r.button("More"));
    assert!(r.ui.get_app_menu_open(), "the kebab click opened the menu");
}

/// A row of the open menu. A row inside a folded group is not drawn: its group's head is clicked
/// first, as a user would.
fn menu_row(r: &Rig, label: &str) -> ElementHandle {
    let find = || {
        ElementHandle::find_by_accessible_label(&r.ui, label)
            .find(|e| e.accessible_role() == Some(AccessibleRole::ListItem))
    };
    if let Some(row) = find() {
        return row;
    }
    for head in ["Window", "Help"] {
        click(r.window(), &element(&r.ui, head, AccessibleRole::ListItem));
        if let Some(row) = find() {
            return row;
        }
    }
    panic!("no ListItem labelled {label:?}, in a folded group either");
}

fn open_menu_at(r: &Rig, height: f32) {
    r.window().set_size(slint::LogicalSize::new(320.0, height));
    slint::platform::update_timers_and_animations();
    click(r.window(), &r.button("More"));
    assert!(r.ui.get_app_menu_open(), "the kebab click opened the menu");
}

fn cue_visible(r: &Rig) -> bool {
    ElementQuery::from_root(&r.ui)
        .match_id("Menu::more-cue")
        .find_all()
        .iter()
        .any(|e| e.size().width > 0.0)
}

#[test]
fn the_app_menu_in_a_560px_panel_leaves_a_clickable_strip_and_scrolls_to_quit() {
    // Owner report: the menu filled the whole Panel, leaving nowhere to click off it. It now stops 48px short of the
    // bottom (dense 28px rows, a scroll cue), and End still brings Quit into view.
    on_ui_thread(|| {
        let r = rig();
        open_menu_at(&r, 560.0);
        let menu = element(&r.ui, "Panel menu", AccessibleRole::List);
        let m = menu.absolute_position();
        assert!(
            m.y + menu.size().height <= 560.0 - 48.0 + 0.5,
            "a strip is left below the menu: menu bottom {}",
            m.y + menu.size().height
        );
        // With both groups folded (audit item 31) the 13 rows fit, so there is nothing to scroll to
        // and no cue; the cue is covered at the minimum height, and with a group open below.
        assert!(!cue_visible(&r), "everything fits, so no cue is drawn");
        click(
            r.window(),
            &element(&r.ui, "Window", AccessibleRole::ListItem),
        );
        press(r.window(), &key(Key::End));
        slint::platform::update_timers_and_animations();
        let quit = menu_row(&r, "Quit");
        assert!(
            quit.absolute_position().y + quit.size().height <= m.y + menu.size().height + 0.5,
            "End brings Quit inside the menu"
        );
        // The rows use the dense 28px height when 32px would not fit.
        assert!(
            (quit.size().height - 28.0).abs() < 0.5,
            "28px rows: {}",
            quit.size().height
        );
    });
}

#[test]
fn escape_closes_the_app_menu_and_leaves_the_panel_open() {
    on_ui_thread(|| {
        let r = rig();
        open_menu_at(&r, 560.0);
        assert!(r.ui.get_app_menu_open());
        press(r.window(), &key(Key::Escape));
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_app_menu_open(), "Esc closed the menu");
        assert!(r.ui.window().is_visible(), "the Panel stayed up");
    });
}

#[test]
fn the_app_menu_at_the_minimum_height_shows_a_cue_and_end_reaches_quit() {
    on_ui_thread(|| {
        let r = rig();
        open_menu_at(&r, 328.0);
        assert!(cue_visible(&r), "more rows lie below: the cue is drawn");
        press(r.window(), &key(Key::End));
        slint::platform::update_timers_and_animations();
        let quit = menu_row(&r, "Quit");
        assert_eq!(
            quit.accessible_item_selected(),
            Some(true),
            "End reaches Quit"
        );
        assert!(
            !cue_visible(&r),
            "at the end of the list nothing lies below"
        );
    });
}

#[test]
fn the_kebab_menu_is_a_list_of_the_expected_rows_with_a_name_and_positions() {
    on_ui_thread(|| {
        let r = rig();
        open_menu(&r);
        let menu = element(&r.ui, "Panel menu", AccessibleRole::List);
        assert!(menu.size().width > 0.0);
        for (i, label) in MENU_ROWS.iter().enumerate() {
            let row = menu_row(&r, label);
            assert_eq!(row.accessible_item_index(), Some(i), "{label}");
            assert_eq!(
                row.accessible_item_count(),
                Some(MENU_ROWS.len()),
                "{label}"
            );
            assert_eq!(
                row.accessible_enabled(),
                Some(!label.starts_with("Nothing to") && !label.starts_with("Paste stack")),
                "{label}: Undo and Redo are really disabled while there is nothing to take back, \
                 Paste stack while nothing is marked"
            );
        }
    });
}

#[test]
fn a_group_head_opens_its_rows_in_the_menu_and_the_other_group_folds() {
    on_ui_thread(|| {
        let r = rig();
        open_menu(&r);
        let find = |label: &str| {
            ElementHandle::find_by_accessible_label(&r.ui, label)
                .find(|e| e.accessible_role() == Some(AccessibleRole::ListItem))
        };
        assert!(find("Reset size and position").is_none(), "folded at first");
        click(
            r.window(),
            &element(&r.ui, "Window", AccessibleRole::ListItem),
        );
        assert!(r.ui.get_app_menu_open(), "a group head keeps the menu open");
        // "Keep panel on top" stays out of the menu below 150 % text: the header has the pin.
        for label in ["Dock to the nearest edge", "Reset size and position"] {
            assert!(find(label).is_some(), "{label} shows under Window");
        }
        assert!(find("User guide").is_none());
        click(
            r.window(),
            &element(&r.ui, "Help", AccessibleRole::ListItem),
        );
        assert!(find("Reset size and position").is_none(), "Window folded");
        for label in [
            "Keyboard shortcuts",
            "Troubleshoot\u{2026}",
            "User guide",
            "About Snipdeck",
        ] {
            assert!(find(label).is_some(), "{label} shows under Help");
        }
    });
}

#[test]
fn the_menu_is_still_open_after_the_pointer_moves_into_it_and_away_from_the_button() {
    // The owner's report: "I hover over or click the meatball button, the More dropdown
    // appears, and when I go to click it it disappears". What appeared was the tooltip.
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 760.0));
        slint::platform::update_timers_and_animations();

        // Hovering shows the tooltip "More" (and nothing else).
        let kebab = r.button("More");
        move_to(r.window(), centre(&kebab));
        assert_eq!(r.ui.get_tooltip_shown(), "More");
        assert!(!r.ui.get_app_menu_open(), "hovering does not open the menu");

        click(r.window(), &kebab);
        assert!(r.ui.get_app_menu_open());
        assert_eq!(
            r.ui.get_tooltip_shown(),
            "",
            "the tooltip gives way to the menu"
        );

        // Down into the menu, row by row, then off to the pin button, then over the list.
        for label in ["Open Main window", "Settings\u{2026}", "Quit"] {
            move_to(r.window(), centre(&menu_row(&r, label)));
            assert!(r.ui.get_app_menu_open(), "still open over {label}");
        }
        move_to(r.window(), centre(&r.button("Keep Panel open")));
        assert!(r.ui.get_app_menu_open(), "still open away from the button");
        assert_eq!(r.ui.get_tooltip_shown(), "", "no tooltip over an open menu");
        move_to(r.window(), slint::LogicalPosition::new(20.0, 300.0));
        assert!(r.ui.get_app_menu_open(), "moving never closes it");
        assert!(r.ctl.borrow().view().app_menu.is_some());
        assert_eq!(*r.effects.borrow(), []);

        // And it can still be used.
        click(r.window(), &menu_row(&r, "Settings\u{2026}"));
        assert!(!r.ui.get_app_menu_open());
        assert_eq!(*r.effects.borrow(), [Effect::OpenSettings]);
    });
}

#[test]
fn escape_closes_the_menu_without_closing_the_panel() {
    on_ui_thread(|| {
        let r = rig();
        open_menu(&r);
        press(r.window(), &key(Key::Escape));
        assert!(!r.ui.get_app_menu_open());
        assert!(r.ctl.borrow().view().app_menu.is_none());
        assert!(
            r.window().is_visible(),
            "Esc closed the menu, not the Panel"
        );
        assert_eq!(*r.effects.borrow(), []);
        // Esc hands the keyboard back to the button that opened the menu (blind test 5, M1), not to the search.
        assert_eq!(focus_label(r.window()).as_deref(), Some("More"));
    });
}

#[test]
fn a_click_outside_the_menu_closes_it_and_reaches_nothing_behind() {
    on_ui_thread(|| {
        let r = rig();
        open_menu(&r);
        let uses_before = r.ctl.borrow().services().clipboard.log.len();
        // Over the first row, left of the menu.
        let row = centre(&r.window_element_for_row());
        click_at(r.window(), slint::LogicalPosition::new(24.0, row.y));
        assert!(!r.ui.get_app_menu_open());
        assert!(r.window().is_visible());
        assert_eq!(
            r.ctl.borrow().services().clipboard.log.len(),
            uses_before,
            "the click that dismissed the menu did not use the row under it"
        );
        assert_eq!(*r.effects.borrow(), []);
    });
}

impl Rig {
    /// Some element of the first row, for a click that lands on the list.
    fn window_element_for_row(&self) -> ElementHandle {
        let title = self.titles().remove(0);
        ElementHandle::find_by_accessible_label(&self.ui, &title)
            .next()
            .expect("the first row")
    }
}

#[test]
fn quit_in_the_menu_yields_the_quit_effect() {
    on_ui_thread(|| {
        let r = rig();
        open_menu(&r);
        click(r.window(), &menu_row(&r, "Quit"));
        assert_eq!(*r.effects.borrow(), [Effect::Quit]);
        assert!(!r.ui.get_app_menu_open());
    });
}

#[test]
fn open_snipdeck_help_and_new_snippet_reach_the_host() {
    on_ui_thread(|| {
        let r = rig();
        for label in [
            "Open Main window",
            "New item",
            "Troubleshoot\u{2026}",
            "User guide",
            "About Snipdeck",
        ] {
            open_menu(&r);
            click(r.window(), &menu_row(&r, label));
        }
        assert_eq!(
            *r.effects.borrow(),
            [
                Effect::OpenMainWindow,
                Effect::NewItem,
                Effect::OpenHelp(HelpTopic::Troubleshoot),
                Effect::OpenHelp(HelpTopic::Guide),
                Effect::OpenHelp(HelpTopic::About),
            ]
        );
    });
}

#[test]
fn pause_hotkeys_is_checked_while_paused() {
    on_ui_thread(|| {
        let r = rig();
        open_menu(&r);
        // The model index counts the separators, so it is looked up rather than written down.
        let pause_row = snipdeck_app::controller::APP_MENU
            .iter()
            .position(|e| *e == snipdeck_app::controller::AppMenuEntry::PauseHotkeys)
            .expect("Pause shortcuts is in the menu");
        let checked = |r: &Rig| {
            r.ui.get_app_menu_entries()
                .row_data(pause_row)
                .expect("the Pause row")
                .checked
        };
        assert!(!checked(&r), "off: no check mark");
        click(r.window(), &menu_row(&r, "Pause shortcuts"));
        assert_eq!(*r.effects.borrow(), [Effect::SetHotkeysPaused(true)]);
        assert!(r.ctl.borrow().hotkeys_paused());

        click(r.window(), &r.button("More"));
        assert!(checked(&r), "paused: checked");
        click(r.window(), &menu_row(&r, "Pause shortcuts"));
        assert_eq!(r.effects.borrow()[1], Effect::SetHotkeysPaused(false));
        click(r.window(), &r.button("More"));
        assert!(!checked(&r), "resumed: unchecked again");
    });
}

/// The footer's lock mark: none without a password, open while unlocked (a click locks), closed
/// while locked (a click asks for the unlock). The menu offers "Lock now" only while unlocked.
#[test]
fn the_lock_mark_and_lock_now_show_the_lock_state_and_lock() {
    on_ui_thread(|| {
        let r = rig();
        let mark = |r: &Rig| {
            ElementHandle::find_by_accessible_label(
                &r.ui,
                "Sensitive items are unlocked. Click to lock them now.",
            )
            .any(|e| e.accessible_role() == Some(AccessibleRole::Button))
        };
        let closed = |r: &Rig| {
            ElementHandle::find_by_accessible_label(&r.ui, "Unlock")
                .any(|e| e.accessible_role() == Some(AccessibleRole::Button))
        };
        let lock_row = snipdeck_app::controller::APP_MENU
            .iter()
            .position(|e| *e == snipdeck_app::controller::AppMenuEntry::LockNow)
            .expect("Lock now is in the menu");
        let offered = |r: &Rig| {
            !r.ui
                .get_app_menu_entries()
                .row_data(lock_row)
                .expect("the Lock now row")
                .hidden
        };
        assert!(!mark(&r) && !closed(&r), "no password: no mark");
        open_menu(&r);
        assert!(!offered(&r), "no password: nothing to lock");
        press(r.window(), &key(Key::Escape));

        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_key_provider(Box::new(
                snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
            ));
            ctl.set_kdf_params(
                snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("params"),
            );
            ctl.set_master_password(support::pw("main"), support::pw("main"))
                .expect("set");
        }
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert!(mark(&r), "unlocked: the open lock");
        click(
            r.window(),
            &r.button("Sensitive items are unlocked. Click to lock them now."),
        );
        assert!(r.ctl.borrow().library_locked(), "the mark locked them");
        assert!(!mark(&r), "locked: no open lock");
        assert!(closed(&r), "locked: the closed lock");
        open_menu(&r);
        assert!(!offered(&r), "locked: nothing to lock");
        press(r.window(), &key(Key::Escape));

        r.ctl
            .borrow_mut()
            .unlock_with_password(support::pw("main"))
            .expect("unlock");
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert!(!r.ctl.borrow().library_locked());
        open_menu(&r);
        assert!(offered(&r), "unlocked: Lock now is offered");
        click(r.window(), &menu_row(&r, "Lock now"));
        assert!(r.ctl.borrow().library_locked(), "the menu locked them");
    });
}

fn right_grip(r: &Rig) -> slint::LogicalPosition {
    let size = r.window().size().to_logical(r.window().scale_factor());
    slint::LogicalPosition::new(size.width - 2.0, size.height / 2.0)
}

fn display() -> Monitor {
    Monitor {
        taskbar: None,
        id: Monitor::id_of("DISPLAY1", 1920, 1080),
        work_area: Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1040,
        },
        scale: 1.0,
    }
}

#[test]
fn a_press_on_the_right_edge_asks_the_host_to_resize_from_that_edge() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        let position = right_grip(&r);
        r.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                position,
                button: slint::platform::PointerEventButton::Left,
            });
        assert_eq!(*r.effects.borrow(), [Effect::ResizeWindow(Edge::Right)]);
    });
}

#[test]
fn a_resize_to_1000_wide_is_cut_to_480_placed_and_remembered_for_that_monitor() {
    on_ui_thread(|| {
        let r = rig();
        let temp = tempfile::tempdir().expect("dir");
        r.ctl.borrow_mut().set_settings_saver(SettingsSaver::new(
            Box::new(FileSink::new(temp.path())),
            Settings::default(),
        ));
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));

        // The OS resize loop ended with a frame 1000 wide (what a host fake reports).
        let m = display();
        r.binding.frame_changed(
            &m,
            Rect {
                x: 200,
                y: 100,
                w: 1000,
                h: 600,
            },
        );
        let cut = Rect {
            x: 200,
            y: 100,
            w: 480,
            h: 600,
        };
        assert_eq!(*r.effects.borrow(), [Effect::PlaceWindow(cut)]);
        assert_eq!(
            (r.window().size().width, r.window().size().height),
            (480, 600),
            "the window was put at the clamped size"
        );
        assert_eq!(r.ctl.borrow().placement(&m), Some(cut));

        // Written after the quiet time.
        r.clock.set(at("2026-10-17T10:30:00.5Z"));
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(600));
        slint::platform::update_timers_and_animations();
        let stored = snipdeck_app::paths::read_settings(temp.path())
            .settings
            .panel_geometry;
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].monitor_id, m.id);
        assert_eq!(Rect::of(&stored[0]), cut);
    });
}

#[test]
fn showing_the_panel_puts_it_where_the_user_left_it_on_that_monitor() {
    on_ui_thread(|| {
        let r = rig();
        let m = display();
        let kept = Rect {
            x: 300,
            y: 120,
            w: 410,
            h: 700,
        };
        r.binding.frame_changed(&m, kept);
        assert_eq!(*r.effects.borrow(), [], "inside the limits: nothing to fix");

        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        r.binding.restore_frame(&m);
        assert_eq!(*r.effects.borrow(), [Effect::PlaceWindow(kept)]);
        assert_eq!(
            (r.window().size().width, r.window().size().height),
            (410, 700)
        );
        // The testing backend has no desktop, so it keeps no window position: the position
        // part of `PlaceWindow` is carried by the effect (asserted above) and only the real
        // window can show it.

        r.effects.borrow_mut().clear();
        let other = Monitor {
            id: Monitor::id_of("DISPLAY2", 1280, 1024),
            ..m
        };
        r.binding.restore_frame(&other);
        assert_eq!(
            *r.effects.borrow(),
            [Effect::PlaceWindow(kept)],
            "another monitor with no entry gets the newest place, fitted to it"
        );
    });
}

#[test]
fn delete_trashes_the_selected_row_and_the_toasts_undo_brings_it_back() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        let before = r.titles();
        let gone = before[0].clone();

        press(r.window(), &key(Key::Delete));
        assert_eq!(r.titles(), before[1..], "{gone:?} is out of the list");
        assert_eq!(r.ui.get_toast_undo_label(), "Undo");
        assert_eq!(*r.effects.borrow(), []);

        r.button("Undo").invoke_accessible_default_action();
        assert_eq!(r.titles(), before, "undo brought it back, in its place");
        assert_eq!(
            r.ui.get_toast_undo_label(),
            "",
            "a Restored toast has no Undo"
        );
    });
}

#[test]
fn edit_and_rename_on_the_selected_row_ask_for_the_quick_editor_and_its_title() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        let id = r.ctl.borrow().model().rows()[0].id;
        chord(r.window(), &[Key::Control], "e");
        press(r.window(), &key(Key::F2));
        assert_eq!(
            *r.effects.borrow(),
            [Effect::EditItem(id), Effect::EditItemTitle(id)]
        );
    });
}

// ---- The edge dock ----------------------------------------------------------------------------

const HANDLE_LABEL: &str = "Open Snipdeck Panel";

/// The Panel on the first monitor, 40 px from its left edge, docked there through the kebab's
/// "Dock to the left edge" row, with the dock trigger set to `trigger`.
fn docked_rig(trigger: DockTrigger) -> Rig {
    let r = rig();
    r.ctl
        .borrow_mut()
        .update_settings(|s| s.dock.trigger = trigger);
    r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
    r.binding.frame_changed(
        &display(),
        Rect {
            x: 40,
            y: 300,
            w: 320,
            h: 480,
        },
    );
    open_menu(&r);
    click(r.window(), &menu_row(&r, "Dock to the left edge"));
    assert_eq!(r.ctl.borrow().dock_edge(), Some(DockEdge::Left));
    // The Panel was just clicked in: it has the keyboard, so the hotkey tucks it.
    r.binding.panel_focused(true);
    r
}

// A compact dock keeps the height of the frame it was dropped at (U22), and so does its strip.
const OPEN: Rect = Rect {
    x: 0,
    y: 300,
    w: 320,
    h: 480,
};
const STRIP: Rect = Rect {
    x: 0,
    y: 300,
    w: 6,
    h: 480,
};

fn size(r: &Rig) -> (u32, u32) {
    (r.window().size().width, r.window().size().height)
}

fn handle(r: &Rig) -> ElementHandle {
    element(&r.ui, HANDLE_LABEL, AccessibleRole::Button)
}

/// Lets `ms` pass for the controller's clock and for the window's timers.
fn pass(r: &Rig, ms: u64) {
    let then = r.clock.now().as_millisecond();
    r.clock.set(
        Timestamp::from_millisecond(then + i64::try_from(ms).expect("small")).expect("moment"),
    );
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms + 60));
    slint::platform::update_timers_and_animations();
}

#[test]
fn the_kebab_docks_the_panel_flush_with_the_nearest_edge_and_offers_to_undock() {
    on_ui_thread(|| {
        let r = docked_rig(DockTrigger::Both);
        assert_eq!(*r.effects.borrow(), [Effect::PlaceWindow(OPEN)]);
        assert_eq!(size(&r), (OPEN.w, OPEN.h));
        open_menu(&r);
        menu_row(&r, "Undock the Panel");
    });
}

#[test]
fn a_docked_panel_collapses_to_a_handle_on_the_hotkey_and_the_handle_is_named() {
    on_ui_thread(|| {
        let r = docked_rig(DockTrigger::Both);
        r.effects.borrow_mut().clear();
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert_eq!(*r.effects.borrow(), [Effect::PlaceWindow(STRIP)]);
        assert_eq!(size(&r), (STRIP.w, STRIP.h));
        assert!(r.ui.get_dock_collapsed());
        assert!(r.ui.window().is_visible(), "a handle, not a hidden window");
        let h = handle(&r);
        assert_eq!((h.size().width, h.size().height), (6.0, 480.0));
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert_eq!(size(&r), (OPEN.w, OPEN.h));
        assert!(
            ElementHandle::find_by_accessible_label(&r.ui, HANDLE_LABEL)
                .next()
                .is_none()
        );
    });
}

#[test]
fn resting_the_pointer_on_the_handle_opens_the_panel_after_the_hover_delay() {
    on_ui_thread(|| {
        let r = docked_rig(DockTrigger::Hover);
        r.binding.hotkey(HotkeyAction::TogglePanel);
        r.effects.borrow_mut().clear();
        asked(&r);
        r.host.calls.borrow_mut().clear();
        let at_handle = centre(&handle(&r));
        r.window().dispatch_event(WindowEvent::PointerMoved {
            position: at_handle,
        });
        slint::platform::update_timers_and_animations();
        assert!(r.ctl.borrow().dock_needs_tick(), "the delay is running");

        pass(&r, 100);
        assert_eq!(size(&r), (STRIP.w, STRIP.h), "not before 150 ms");
        pass(&r, 50);
        assert_eq!(*r.effects.borrow(), [Effect::PlaceWindow(OPEN)]);
        assert_eq!(size(&r), (OPEN.w, OPEN.h));
        assert!(!r.ui.get_dock_collapsed());
        assert!(
            !asked(&r).contains(&"activate"),
            "a pointer passing over the edge never takes the keyboard"
        );
        assert!(
            !r.ctl.borrow().dock_needs_tick(),
            "the timer stops when idle"
        );
    });
}

#[test]
fn leaving_the_handle_before_the_delay_keeps_it_collapsed() {
    on_ui_thread(|| {
        let r = docked_rig(DockTrigger::Hover);
        r.binding.hotkey(HotkeyAction::TogglePanel);
        let at_handle = centre(&handle(&r));
        r.window().dispatch_event(WindowEvent::PointerMoved {
            position: at_handle,
        });
        slint::platform::update_timers_and_animations();
        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerExited);
        slint::platform::update_timers_and_animations();
        pass(&r, 500);
        assert_eq!(size(&r), (STRIP.w, STRIP.h));
        assert!(r.ui.get_dock_collapsed());
    });
}

#[test]
fn a_click_on_the_handle_opens_the_panel_when_the_trigger_has_click() {
    on_ui_thread(|| {
        let r = docked_rig(DockTrigger::Click);
        r.binding.hotkey(HotkeyAction::TogglePanel);
        // Resting on it does nothing with a click-only trigger.
        let at_handle = centre(&handle(&r));
        r.window().dispatch_event(WindowEvent::PointerMoved {
            position: at_handle,
        });
        pass(&r, 600);
        assert_eq!(size(&r), (STRIP.w, STRIP.h));
        click(r.window(), &handle(&r));
        assert_eq!(size(&r), (OPEN.w, OPEN.h));
    });
}

#[test]
fn the_open_panel_collapses_after_the_pointer_has_left_it_for_the_leave_delay() {
    on_ui_thread(|| {
        let r = docked_rig(DockTrigger::Both);
        // Another window has the keyboard: only the pointer keeps the Panel out.
        r.binding.panel_focused(false);
        // The pointer over a row: a child control. The Panel still counts as hovered.
        let row = ElementHandle::find_by_accessible_label(&r.ui, "Items")
            .next()
            .expect("the list");
        r.window().dispatch_event(WindowEvent::PointerMoved {
            position: centre(&row),
        });
        slint::platform::update_timers_and_animations();
        pass(&r, 1000);
        assert_eq!(size(&r), (OPEN.w, OPEN.h), "hovered, so it stays open");

        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerExited);
        slint::platform::update_timers_and_animations();
        assert!(
            r.ctl.borrow().dock_needs_tick(),
            "the leave delay is running"
        );
        pass(&r, 300);
        assert_eq!(size(&r), (OPEN.w, OPEN.h), "not before 400 ms");
        pass(&r, 100);
        assert_eq!(size(&r), (STRIP.w, STRIP.h));
        assert!(r.ui.get_dock_collapsed());
    });
}

#[test]
fn coming_back_to_the_panel_in_time_keeps_it_open() {
    on_ui_thread(|| {
        let r = docked_rig(DockTrigger::Both);
        let inside = slint::LogicalPosition::new(100.0, 200.0);
        r.window()
            .dispatch_event(WindowEvent::PointerMoved { position: inside });
        slint::platform::update_timers_and_animations();
        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerExited);
        pass(&r, 200);
        r.window()
            .dispatch_event(WindowEvent::PointerMoved { position: inside });
        pass(&r, 2000);
        assert_eq!(size(&r), (OPEN.w, OPEN.h));
    });
}

#[test]
fn a_paste_from_a_docked_panel_collapses_it() {
    on_ui_thread(|| {
        let r = docked_rig(DockTrigger::Both);
        r.effects.borrow_mut().clear();
        chord(r.window(), &[Key::Alt], "3");
        r.finish_paste();
        assert_eq!(r.uses(2), 1, "the third item was pasted");
        assert_eq!(*r.effects.borrow(), [Effect::PlaceWindow(STRIP)]);
        assert!(r.ui.get_dock_collapsed());
    });
}

#[test]
fn a_floating_panel_keeps_everything_as_before() {
    on_ui_thread(|| {
        let r = rig();
        r.ctl
            .borrow_mut()
            .update_settings(|s| s.dock.trigger = DockTrigger::Both);
        r.binding.frame_changed(
            &display(),
            Rect {
                x: 40,
                y: 300,
                w: 320,
                h: 480,
            },
        );
        chord(r.window(), &[Key::Alt], "3");
        assert!(!r.ui.get_dock_collapsed());
        assert_eq!(*r.effects.borrow(), []);
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert_eq!(*r.effects.borrow(), [Effect::HidePanel]);
    });
}

fn at(s: &str) -> Timestamp {
    s.parse().expect("timestamp")
}

// ---- The app-wide undo and redo ----------------------------------------------------------------

#[test]
fn ctrl_z_and_ctrl_y_take_a_delete_back_and_forward() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        let before = r.titles();
        assert!(r.ctl.borrow().view().history.undo.is_none());

        press(r.window(), &key(Key::Delete));
        assert_eq!(r.titles(), before[1..]);
        assert!(r.ctl.borrow().view().history.undo.is_some());

        chord(r.window(), &[Key::Control], "z");
        assert_eq!(r.titles(), before);
        assert!(r.ctl.borrow().view().history.redo.is_some());

        chord(r.window(), &[Key::Control], "y");
        assert_eq!(r.titles(), before[1..]);
        chord(r.window(), &[Key::Control], "z");
        assert_eq!(r.titles(), before);
        chord(r.window(), &[Key::Control, Key::Shift], "Z");
        assert_eq!(r.titles(), before[1..], "Ctrl+Shift+Z redoes too");
    });
}

#[test]
fn the_more_menu_names_undo_and_redo_by_the_step_and_disables_them_when_empty() {
    on_ui_thread(|| {
        let r = rig();
        open_menu(&r);
        let before = r.titles();
        for (label, i) in [("Nothing to undo", 0), ("Nothing to redo", 1)] {
            assert_eq!(
                menu_row(&r, label).accessible_enabled(),
                Some(false),
                "{label} is really disabled"
            );
            assert!(r.ui.get_app_menu_entries().row_data(i).unwrap().disabled);
        }
        click(r.window(), &r.button("More"));
        assert!(!r.ui.get_app_menu_open());

        press(r.window(), &key(Key::Delete));
        click(r.window(), &r.button("More"));
        let undo = menu_row(&r, "Undo delete (Ctrl+Z)");
        assert_eq!(undo.accessible_enabled(), Some(true));
        click(r.window(), &undo);
        assert_eq!(r.titles(), before);
        assert!(!r.ui.get_app_menu_open(), "choosing a row closes the menu");

        click(r.window(), &r.button("More"));
        click(r.window(), &menu_row(&r, "Redo delete (Ctrl+Y)"));
        assert_eq!(r.titles(), before[1..]);
    });
}

#[test]
fn a_search_field_with_text_keeps_its_own_undo() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        let before = r.titles();
        press(r.window(), &key(Key::Delete));
        assert!(r.ctl.borrow().view().history.undo.is_some());

        type_text(r.window(), "o");
        chord(r.window(), &[Key::Control], "z");
        assert!(
            r.ctl.borrow().view().history.undo.is_some(),
            "Ctrl+Z in a field with text undoes the typing, not the delete"
        );
        assert!(r.ctl.borrow().view().history.redo.is_none());
        assert_ne!(r.titles(), before);
    });
}

#[test]
fn the_list_follows_the_window_size_after_a_reset_and_a_resize() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 300.0));
        slint::platform::update_timers_and_animations();
        for _ in 0..40 {
            press(r.window(), &key(Key::DownArrow));
            slint::platform::update_timers_and_animations();
        }
        assert!(r.ui.get_scroll_y() < 0.0, "scrolled down in a short window");

        // Reset size and position: the window is placed at the default frame, taller than the
        // list, and the list must not stay scrolled past its end.
        let m = display();
        r.binding.frame_changed(
            &m,
            Rect {
                x: 100,
                y: 100,
                w: 320,
                h: 300,
            },
        );
        let effects = r.ctl.borrow_mut().reset_panel_geometry();
        let [Effect::PlaceWindow(default)] = effects.as_slice() else {
            panic!("one placement, got {effects:?}");
        };
        r.window()
            .set_size(slint::PhysicalSize::new(default.w, default.h.max(900)));
        slint::platform::update_timers_and_animations();
        assert!(
            r.ui.get_scroll_y().abs() < 0.5,
            "everything fits: no scroll"
        );

        // A drag-resize to a short window afterwards scrolls to the selection, inside the list.
        let short = Rect { h: 300, ..*default };
        r.binding.frame_changed(&m, short);
        r.window()
            .set_size(slint::PhysicalSize::new(short.w, short.h));
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_scroll_y() <= 0.0);
        assert_eq!(r.ctl.borrow().placement(&m), Some(short));
    });
}

#[test]
fn the_symbols_tab_searches_pastes_the_first_hit_and_remembers_it() {
    on_ui_thread(|| {
        let r = rig();
        click(r.window(), &element(&r.ui, "Symbols", AccessibleRole::Tab));
        assert!(r.ui.get_symbols_open(), "the tab opens the Symbols view");
        assert!(
            r.ui.get_symbol_rows().row_count() > 0,
            "recents or sections fill the grid"
        );
        type_text(r.window(), "grinning");
        slint::platform::update_timers_and_animations();
        let first =
            r.ui.get_symbol_rows()
                .iter()
                .find(|row| row.cells.row_count() > 0);
        let first = first.expect("a search hit");
        assert_eq!(
            first.cells.iter().next().expect("cell").kind,
            0,
            "the first hit is an emoji"
        );
        press(r.window(), &key(Key::Return));
        let sent = r.ctl.borrow().services().keyboard.sent.len();
        assert_eq!(sent, 1, "Enter pastes into the Target");
        assert_eq!(
            r.ctl.borrow().symbol_recents(None).len(),
            1,
            "the use is remembered"
        );
        chord(r.window(), &[Key::Shift], &key(Key::Return));
        assert_eq!(
            r.ctl.borrow().services().keyboard.sent.len(),
            1,
            "Shift+Enter copies without keys"
        );
    });
}

/// Audit 4, recent 5: every caret move in Styles rebuilt the 14 styled rows. A move that leaves the previewed text as
/// it was builds nothing; a selection previews its part.
#[test]
fn a_caret_move_in_styles_builds_no_new_rows() {
    on_ui_thread(|| {
        let r = rig();
        click(r.window(), &element(&r.ui, "Symbols", AccessibleRole::Tab));
        r.ui.set_symbol_kind(5);
        r.ui.invoke_symbol_kind_changed(5);
        type_text(r.window(), "hello");
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_symbol_query(), "hello");
        assert!(
            r.ui.get_symbol_rows().row_count() > 0,
            "the styles are listed"
        );
        let rows = r.ui.get_symbol_rows();
        r.ui.invoke_symbol_selection_changed(2, 2);
        assert!(rows == r.ui.get_symbol_rows(), "the same row model");
        r.ui.invoke_symbol_selection_changed(1, 3);
        assert!(rows != r.ui.get_symbol_rows(), "rows of the selected part");
        let part = r.ui.get_symbol_rows();
        r.ui.invoke_symbol_selection_changed(5, 5);
        assert!(
            part != r.ui.get_symbol_rows(),
            "back to rows of the whole text"
        );
    });
}

#[test]
fn styles_keeps_its_text_across_a_tab_switch() {
    on_ui_thread(|| {
        let r = rig();
        click(r.window(), &element(&r.ui, "Symbols", AccessibleRole::Tab));
        r.ui.invoke_symbol_kind_changed(5);
        slint::platform::update_timers_and_animations();
        type_text(r.window(), "hello");
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_symbol_query().as_str(), "hello");
        let list = r.ui.get_tabs().row_data(0).expect("a list tab").text;
        click(
            r.window(),
            &element(&r.ui, list.as_str(), AccessibleRole::Tab),
        );
        assert!(!r.ui.get_symbols_open());
        click(r.window(), &element(&r.ui, "Symbols", AccessibleRole::Tab));
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ui.get_symbol_query().as_str(),
            "hello",
            "the Styles text is still there"
        );
    });
}

/// Leaving Styles and coming back puts the field's selection back with its text, and the keyboard stays where it was.
#[test]
fn styles_selection_survives_a_tab_round_trip() {
    on_ui_thread(|| {
        let r = rig();
        click(r.window(), &element(&r.ui, "Symbols", AccessibleRole::Tab));
        r.ui.set_symbol_kind(5);
        r.ui.invoke_symbol_kind_changed(5);
        slint::platform::update_timers_and_animations();
        type_text(r.window(), "hello");
        chord(r.window(), &[Key::Shift], &key(Key::LeftArrow));
        chord(r.window(), &[Key::Shift], &key(Key::LeftArrow));
        slint::platform::update_timers_and_animations();
        r.ui.set_symbol_kind(1);
        r.ui.invoke_symbol_kind_changed(1);
        slint::platform::update_timers_and_animations();
        r.ui.set_symbol_kind(5);
        r.ui.invoke_symbol_kind_changed(5);
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_symbol_query().as_str(), "hello");
        press(r.window(), &key(Key::Backspace));
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ui.get_symbol_query().as_str(),
            "hel",
            "the two letters selected before the switch are still selected"
        );
    });
}

#[test]
fn the_palette_symbols_command_opens_the_panel_on_the_symbols_tab() {
    on_ui_thread(|| {
        let r = rig();
        assert!(r.ui.get_symbols_available(), "on by default");
        assert!(!r.ui.get_symbols_open());
        r.ctl
            .borrow_mut()
            .run_command(snipdeck_app::commands::Command::Symbols, 0);
        r.binding.redraw();
        assert!(r.ui.get_symbols_open(), "the command switched the tab");
        assert!(
            r.ui.get_symbol_rows().row_count() > 0,
            "and the grid is built"
        );
        assert!(r.window().is_visible(), "the Panel is shown");
        assert!(
            asked(&r).contains(&"activate"),
            "and takes the keyboard, in front of the Main window the palette ran in (blind-1 M17)"
        );
        r.host.calls.borrow_mut().clear();
        r.ctl
            .borrow_mut()
            .run_command(snipdeck_app::commands::Command::Colours, 0);
        r.binding.redraw();
        assert!(
            asked(&r).contains(&"activate"),
            "Colours brings the shown Panel forward too"
        );
    });
}

#[test]
fn turning_the_symbols_tab_off_hides_it_closes_it_and_ignores_the_command() {
    on_ui_thread(|| {
        let r = rig();
        click(r.window(), &element(&r.ui, "Symbols", AccessibleRole::Tab));
        assert!(r.ui.get_symbols_open());
        r.ctl
            .borrow_mut()
            .update_settings(|s| s.show_symbols_tab = false);
        r.binding.redraw();
        assert!(!r.ui.get_symbols_available());
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_symbols_open(), "the open tab closes");
        r.ctl
            .borrow_mut()
            .run_command(snipdeck_app::commands::Command::Symbols, 0);
        r.binding.redraw();
        assert!(
            !r.ui.get_symbols_open(),
            "the command does nothing while off"
        );
        chord(r.window(), &[Key::Control], &key(Key::Tab));
        chord(r.window(), &[Key::Control], &key(Key::Tab));
        chord(r.window(), &[Key::Control], &key(Key::Tab));
        chord(r.window(), &[Key::Control], &key(Key::Tab));
        assert!(!r.ui.get_symbols_open(), "Ctrl+Tab skips it");
    });
}

#[test]
fn a_symbol_cell_menu_lists_the_actions_and_paste_uses_the_symbol() {
    on_ui_thread(|| {
        let r = rig();
        click(r.window(), &element(&r.ui, "Symbols", AccessibleRole::Tab));
        r.ui.invoke_symbol_menu_requested(0);
        r.binding.redraw();
        assert!(r.ui.get_item_menu_open(), "the menu is up");
        let texts: Vec<String> =
            r.ui.get_item_menu_entries()
                .iter()
                .map(|e| e.text.to_string())
                .collect();
        assert_eq!(texts[0], "Paste");
        assert_eq!(texts[1], "Copy");
        assert!(texts[2].starts_with("Add to "), "{texts:?}");
        r.ui.invoke_item_menu_activated(0);
        assert!(!r.ui.get_item_menu_open(), "choosing closes it");
        assert_eq!(
            r.ctl.borrow().services().keyboard.sent.len(),
            1,
            "Paste pasted"
        );
    });
}

#[test]
fn a_symbol_cell_shows_its_name_and_the_click_hint_in_a_tooltip_and_opens_its_menu_on_right_click()
{
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 560.0));
        slint::platform::update_timers_and_animations();
        click(r.window(), &element(&r.ui, "Symbols", AccessibleRole::Tab));
        let cell = element(&r.ui, "grinning face", AccessibleRole::ListItem);
        move_to(r.window(), centre(&cell));
        let tip = r.ui.get_tooltip_shown().to_string();
        assert!(tip.starts_with("grinning face"), "{tip:?}");
        assert!(
            tip.contains("Click pastes") && tip.contains("Shift+click copies"),
            "{tip:?}"
        );
        // Right-click opens the cell's menu at the pointer.
        let position = centre(&cell);
        let button = slint::platform::PointerEventButton::Right;
        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_item_menu_open(), "right-click opens the menu");
        let texts: Vec<String> =
            r.ui.get_item_menu_entries()
                .iter()
                .map(|e| e.text.to_string())
                .collect();
        assert_eq!(texts.len(), 3, "an emoji has no export rows: {texts:?}");
    });
}

fn rig_clipboard(text: &str) -> Rig {
    let clip =
        snipdeck_platform::payload::Payload::new(vec![Data::Text(text.into())]).expect("payload");
    rig_on(demo::store(now()).expect("demo store"), true, vec![clip])
}

#[test]
fn ctrl_v_in_search_field_does_not_create() {
    on_ui_thread(|| {
        let r = rig_clipboard("pasted with ctrl v");
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        let before = r.titles().len();
        chord(r.window(), &[Key::Control], "f");
        assert!(r.ui.get_search_focused());
        chord(r.window(), &[Key::Control], "v");
        assert_eq!(r.titles().len(), before, "nothing was created");
        assert!(r.ctl.borrow().view().toast.is_none());
    });
}

#[test]
fn ctrl_v_on_the_list_adds_the_clipboard_text_with_undo_and_edit() {
    on_ui_thread(|| {
        let r = rig_clipboard("pasted with ctrl v");
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        let before = r.titles().len();
        chord(r.window(), &[Key::Control], "v");
        assert_eq!(r.titles().len(), before + 1);
        assert_eq!(r.ui.get_toast_undo_label(), "Undo");
        assert_eq!(r.ui.get_toast_edit_label(), "Edit");
        click(r.window(), &r.button("Undo"));
        assert_eq!(r.titles().len(), before, "Undo takes it back");
    });
}

#[test]
fn the_settings_show_numbers_toggle_still_flips_the_setting_and_the_panel_numbers() {
    // "Show numbers" left the Panel menu (O50); the Settings toggle is the way. Its handler is
    // `update_settings(|s| s.show_numbers = on)`.
    on_ui_thread(|| {
        let r = rig();
        let numbers = |r: &Rig| ElementHandle::find_by_accessible_label(&r.ui, "Alt+1").count();
        assert!(r.ctl.borrow().settings().show_numbers);
        assert!(numbers(&r) > 0, "the rows show their numbers");
        r.ctl
            .borrow_mut()
            .update_settings(|s| s.show_numbers = false);
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert!(!r.ctl.borrow().settings().show_numbers);
        assert_eq!(numbers(&r), 0, "the Panel hides them");
        r.ctl
            .borrow_mut()
            .update_settings(|s| s.show_numbers = true);
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert!(numbers(&r) > 0, "and shows them again");
    });
}

#[test]
fn alt_numbers_count_live_rows_and_skip_a_collapsed_one() {
    on_ui_thread(|| {
        let r = rig();
        let count = |r: &Rig, n: usize| {
            ElementHandle::find_by_accessible_label(&r.ui, &format!("Alt+{n}")).count()
        };
        let before = r.ui.get_rows().row_count();
        r.ctl.borrow_mut().panel_delete_mode(true);
        r.ctl.borrow_mut().panel_delete_row(0);
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ui.get_rows().row_count(),
            before,
            "the row stays, collapsed"
        );
        let quick: Vec<i32> = (0..r.ui.get_quick_rows().row_count())
            .filter_map(|i| r.ui.get_quick_rows().row_data(i))
            .collect();
        assert_eq!(quick[0], 1, "Alt+1 is the first live row, shown second");
        assert_eq!(quick[..3], [1, 2, 3], "the live rows follow with no gap");
        // Rows scrolled out of the window draw nothing: check the ones on screen. Each number shows once.
        assert_eq!(count(&r, 1), 1);
        assert_eq!(count(&r, 2), 1);
    });
}

#[test]
fn alt_down_in_a_sorted_list_offers_manual_order_and_the_button_switches_it() {
    on_ui_thread(|| {
        let r = rig();
        let tab = r
            .ctl
            .borrow()
            .view()
            .tabs
            .iter()
            .position(|t| t.name == "Code")
            .expect("Code tab");
        let index = i32::try_from(tab).unwrap();
        r.ui.invoke_tab_selected(index);
        r.ui.invoke_list_menu_requested(index);
        // The fourth row of the list menu is "Sort by most used" (Edit, Delete, line, Manual, Most used).
        r.ui.invoke_list_menu_activated(4);
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_rows_reorderable(), "sorted by use");
        assert!(
            r.ui.get_reorder_offer(),
            "but the keys and the drag stay live"
        );
        r.ui.invoke_focus_search();
        chord(r.window(), &[Key::Alt], &key(Key::DownArrow));
        assert_eq!(r.ui.get_toast_text(), "Switch this list to Manual order?");
        assert_eq!(r.ui.get_toast_undo_label(), "Switch");
        r.ui.invoke_toast_undo();
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_rows_reorderable(), "the button switched it");
    });
}

/// Marks the first two rows and presses Ctrl+G.
fn group_first_two(r: &Rig) {
    {
        let mut ctl = r.ctl.borrow_mut();
        ctl.panel_mark(0, snipdeck_app::main_window::SelectMode::Toggle);
        ctl.panel_mark(1, snipdeck_app::main_window::SelectMode::Toggle);
    }
    r.binding.redraw();
    chord(r.window(), &[Key::Control], "g");
}

#[test]
fn ctrl_g_groups_the_marked_rows() {
    on_ui_thread(|| {
        let r = rig();
        let before = r.ui.get_rows().row_count();
        group_first_two(&r);
        let rows = r.ui.get_rows();
        assert_eq!(rows.row_count(), before + 1, "a header was added");
        let header = rows.row_data(0).expect("row");
        assert!(header.is_header);
        assert_eq!(header.group_count, 2);
        assert_eq!(rows.row_data(1).expect("row").depth, 1);
    });
}

#[test]
fn left_collapses_and_right_expands_a_header() {
    on_ui_thread(|| {
        let r = rig();
        group_first_two(&r);
        // The new header is selected and renaming: Enter ends the rename, then the keys are the list's.
        press(r.window(), &key(Key::Return));
        let count = r.ui.get_rows().row_count();
        press(r.window(), &key(Key::LeftArrow));
        assert_eq!(
            r.ui.get_rows().row_count(),
            count - 2,
            "the items are hidden"
        );
        assert!(r.ui.get_rows().row_data(0).expect("row").group_collapsed);
        press(r.window(), &key(Key::RightArrow));
        assert_eq!(r.ui.get_rows().row_count(), count);
    });
}

#[test]
fn a_new_group_takes_its_name_as_typed() {
    on_ui_thread(|| {
        let r = rig();
        group_first_two(&r);
        // Ctrl+G opens the new header's name for typing: the keys go there, not to the search.
        type_text(r.window(), "Hi");
        press(r.window(), &key(Key::Return));
        let header = r.ui.get_rows().row_data(0).expect("row");
        assert!(header.is_header);
        assert_eq!(header.title, "Hi", "the typed name is the group's");
        assert_eq!(header.group_count, 2, "both items stay in the group");
        assert_eq!(r.ui.get_query(), "", "the search got none of the typing");
    });
}

#[test]
fn a_rename_handed_to_another_header_keeps_the_keys() {
    on_ui_thread(|| {
        let r = rig();
        // Tall enough for both groups at once: the first header must be on screen to be renamed
        // (a double-click needs it there), and at 480 the list scrolls to the second group.
        r.window().set_size(slint::LogicalSize::new(320.0, 560.0));
        group_first_two(&r);
        press(r.window(), &key(Key::Return));
        // A second group from the next two items: its header opens its name for typing.
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.panel_mark(3, snipdeck_app::main_window::SelectMode::Toggle);
            ctl.panel_mark(4, snipdeck_app::main_window::SelectMode::Toggle);
        }
        r.binding.redraw();
        chord(r.window(), &[Key::Control], "g");
        let rows = r.ui.get_rows();
        let headers: Vec<usize> = (0..rows.row_count())
            .filter(|i| rows.row_data(*i).is_some_and(|row| row.is_header))
            .collect();
        assert_eq!(headers.len(), 2, "two groups");
        // While the second header is renaming, the first one starts a rename (as a double-click does): the
        // second one's late focus loss must not hand the keys back to the Panel.
        r.ui.set_rename_row(i32::try_from(headers[0]).expect("row"));
        r.ui.set_rename_seq(r.ui.get_rename_seq() + 1);
        type_text(r.window(), "Zed");
        press(r.window(), &key(Key::Return));
        let first = r.ui.get_rows().row_data(headers[0]).expect("row");
        assert_eq!(first.title, "Zed", "the typing went to the first header");
        assert_eq!(r.ui.get_query(), "", "the search got none of the typing");
    });
}

/// The labels (and whether each is greyed) of the item menu as drawn now.
fn item_menu_rows(r: &Rig) -> Vec<(String, bool)> {
    r.ui.get_item_menu_entries()
        .iter()
        .filter(|row| !row.separator)
        .map(|row| (row.text.to_string(), row.disabled))
        .collect()
}

fn choose_menu_row(r: &Rig, label: &str) {
    let at =
        r.ui.get_item_menu_entries()
            .iter()
            .position(|row| row.text == label)
            .unwrap_or_else(|| panic!("no {label:?} row in {:?}", item_menu_rows(r)));
    r.ui.invoke_item_menu_activated(i32::try_from(at).expect("index"));
}

#[test]
fn the_header_menu_folds_opens_and_moves_the_group_for_a_mouse_user() {
    on_ui_thread(|| {
        let r = rig();
        group_first_two(&r);
        press(r.window(), &key(Key::Escape));
        let count = r.ui.get_rows().row_count();

        r.ui.invoke_context_menu_requested(0, 10.0, 10.0);
        assert!(r.ui.get_item_menu_open());
        let rows = item_menu_rows(&r);
        let names: Vec<&str> = rows.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(
            names,
            [
                "Rename group",
                "Fold group",
                "Move the group up",
                "Move the group down",
                "Ungroup",
                "Delete group"
            ]
        );
        assert!(rows[2].1, "Move the group up is greyed at the top");
        assert!(!rows[3].1, "Move the group down is live");

        choose_menu_row(&r, "Fold group");
        assert_eq!(r.ui.get_rows().row_count(), count - 2, "the items hide");
        r.ui.invoke_context_menu_requested(0, 10.0, 10.0);
        assert!(
            item_menu_rows(&r).iter().any(|(t, _)| t == "Unfold group"),
            "a folded group offers Unfold group"
        );
        choose_menu_row(&r, "Unfold group");
        assert_eq!(r.ui.get_rows().row_count(), count, "the items are back");

        r.ui.invoke_context_menu_requested(0, 10.0, 10.0);
        choose_menu_row(&r, "Move the group down");
        assert!(
            !r.ui.get_rows().row_data(0).expect("row").is_header,
            "the group moved below the loose item"
        );
    });
}

#[test]
fn header_is_announced_with_its_count() {
    on_ui_thread(|| {
        let r = rig();
        group_first_two(&r);
        // The new header opens its name for typing: Enter ends that, then the keys are the list's.
        press(r.window(), &key(Key::Return));
        let name = r.ui.get_rows().row_data(0).expect("row").title;
        // Folded or open is the header's expanded state, not part of its label.
        let label = format!("group {name}, 2 items");
        let header = element(&r.ui, &label, AccessibleRole::Button);
        assert_eq!(header.accessible_expanded(), Some(true));
        press(r.window(), &key(Key::LeftArrow));
        let header = element(&r.ui, &label, AccessibleRole::Button);
        assert_eq!(header.accessible_expanded(), Some(false));
    });
}

/// The list-item rows of the window, in tree order, with their position in a set and its size.
fn list_rows(ui: &PanelWindow) -> Vec<(String, Option<usize>, Option<usize>)> {
    use i_slint_backend_testing::ElementQuery;
    ElementQuery::from_root(ui)
        .match_predicate(|e| e.accessible_role() == Some(AccessibleRole::ListItem))
        .find_all()
        .into_iter()
        .map(|e| {
            (
                e.accessible_label().unwrap_or_default().to_string(),
                e.accessible_item_index(),
                e.accessible_item_count(),
            )
        })
        .collect()
}

#[test]
fn group_members_say_their_position_in_the_group_and_loose_rows_say_nothing() {
    on_ui_thread(|| {
        let r = rig();
        group_first_two(&r);
        r.window().set_size(slint::LogicalSize::new(360.0, 900.0));
        slint::platform::update_timers_and_animations();
        let rows = list_rows(&r.ui);
        let name = |i: usize| r.ui.get_rows().row_data(i).expect("row").title.to_string();
        let first = rows
            .iter()
            .find(|(l, ..)| l.starts_with(&name(1)))
            .expect("first member");
        let second = rows
            .iter()
            .find(|(l, ..)| l.starts_with(&name(2)))
            .expect("second member");
        assert_eq!((first.1, first.2), (Some(0), Some(2)), "{first:?}");
        assert_eq!((second.1, second.2), (Some(1), Some(2)), "{second:?}");
        let loose = rows
            .iter()
            .find(|(l, ..)| l.starts_with(&name(3)))
            .expect("a loose row");
        assert_eq!((loose.1, loose.2), (None, None), "{loose:?}");
    });
}

/// Two groups, `[Group] a b [Second] c d`, with the cursor on the first header and the rename
/// ended.
fn two_groups_in_window(r: &Rig) {
    group_first_two(r);
    press(r.window(), &key(Key::Escape));
    {
        let mut ctl = r.ctl.borrow_mut();
        ctl.panel_mark(3, snipdeck_app::main_window::SelectMode::Toggle);
        ctl.panel_mark(4, snipdeck_app::main_window::SelectMode::Toggle);
        ctl.group_marked(3);
        ctl.group_rename(3, "Second");
        ctl.group_rename_ended();
        ctl.panel_clear_marks();
    }
    r.ctl.borrow_mut().move_selection(-100);
    r.binding.redraw();
    assert_eq!(
        r.ui.get_selected_index(),
        0,
        "the cursor is on the first header"
    );
    r.ui.invoke_focus_search();
}

fn row_titles(r: &Rig) -> Vec<String> {
    r.ui.get_rows()
        .iter()
        .map(|row| row.title.to_string())
        .collect()
}

#[test]
fn alt_down_on_a_header_moves_the_group_and_alt_up_brings_it_back() {
    on_ui_thread(|| {
        let r = rig();
        two_groups_in_window(&r);
        let before = row_titles(&r);
        chord(r.window(), &[Key::Alt], &key(Key::DownArrow));
        let after = row_titles(&r);
        assert_eq!(
            after,
            [&before[3..6], &before[..3], &before[6..]].concat(),
            "the first group went below the second, the loose rows stayed"
        );
        assert_eq!(
            r.ui.get_selected_index(),
            3,
            "the cursor stays on the header"
        );
        chord(r.window(), &[Key::Alt], &key(Key::UpArrow));
        assert_eq!(row_titles(&r), before);
        assert_eq!(r.ui.get_selected_index(), 0);
    });
}

#[test]
fn enter_and_space_fold_and_unfold_a_header_and_up_down_walk_into_its_rows() {
    on_ui_thread(|| {
        let r = rig();
        two_groups_in_window(&r);
        let count = r.ui.get_rows().row_count();
        press(r.window(), &key(Key::Return));
        assert_eq!(r.ui.get_rows().row_count(), count - 2, "Enter folds");
        press(r.window(), " ");
        assert_eq!(r.ui.get_rows().row_count(), count, "Space unfolds");
        press(r.window(), " ");
        assert_eq!(r.ui.get_rows().row_count(), count - 2, "Space folds");
        press(r.window(), &key(Key::DownArrow));
        assert_eq!(
            r.ui.get_selected_index(),
            1,
            "Down from a folded header goes to the next header"
        );
        press(r.window(), &key(Key::UpArrow));
        press(r.window(), &key(Key::RightArrow));
        press(r.window(), &key(Key::DownArrow));
        assert_eq!(r.ui.get_selected_index(), 1, "into the first member");
        assert_eq!(r.ui.get_rows().row_data(1).expect("row").depth, 1);
        press(r.window(), &key(Key::UpArrow));
        assert_eq!(r.ui.get_selected_index(), 0, "and back to the header");
    });
}

#[test]
fn f2_on_a_header_starts_its_rename_and_folding_under_the_cursor_keeps_a_row_selected() {
    on_ui_thread(|| {
        let r = rig();
        two_groups_in_window(&r);
        press(r.window(), &key(Key::F2));
        assert_eq!(
            r.ui.get_rename_row(),
            0,
            "F2 renames the header, not an item editor"
        );
        press(r.window(), &key(Key::Escape));
        // A member has the cursor and its group folds (the chevron): the cursor lands on the
        // header, never on nothing.
        r.ui.set_selected_index(1);
        r.ui.invoke_group_toggled(0);
        slint::platform::update_timers_and_animations();
        let at = r.ui.get_selected_index();
        let row = r.ui.get_rows().row_data(usize::try_from(at).unwrap());
        assert!(row.is_some_and(|row| row.is_header), "on the header");
    });
}

/// Runs `step` and says whether it damaged a whole window (`damage::whole_window`; the test
/// backend draws nothing, so the count is what can be seen) and what effects it applied.
fn drawn_whole_by(r: &Rig, step: impl FnOnce(&Rig)) -> (bool, Vec<Effect>) {
    r.effects.borrow_mut().clear();
    let before = snipdeck_ui::damage::marked_whole();
    step(r);
    (
        snipdeck_ui::damage::marked_whole() != before,
        r.effects.borrow().clone(),
    )
}

#[test]
fn open_in_colours_from_the_main_window_draws_the_shown_panel_whole() {
    // Owner report (blind test 3): "Open in Colours" in the Main window brought the Panel forward
    // blank, with only a blue line, until it was clicked. The Panel's show and the Colours tab
    // reach it together; both must damage the whole window, and a frame once the window is
    // mapped must follow.
    on_ui_thread(|| {
        let r = rig();
        let id = {
            let mut ctl = r.ctl.borrow_mut();
            assert!(ctl.quick_add(
                "#3a7bd5",
                "",
                Some(snipdeck_core::ItemKind::Text),
                false,
                snipdeck_app::item_editor::Origin::Panel
            ));
            ctl.store()
                .all_items()
                .expect("items")
                .iter()
                .find(|i| i.preview.contains("#3a7bd5"))
                .expect("the colour")
                .id
        };
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert!(!r.ui.window().is_visible(), "the Panel is hidden");
        let (whole, effects) = drawn_whole_by(&r, |r| {
            let row = {
                let mut ctl = r.ctl.borrow_mut();
                ctl.main_open(snipdeck_app::main_window::Section::All);
                ctl.main_screen()
                    .rows
                    .iter()
                    .position(|row| row.key == snipdeck_app::main_window::Key::Item(id))
                    .expect("a row")
            };
            r.ctl.borrow_mut().main_open_in_colours(row);
            r.binding.redraw();
        });
        assert!(
            effects.contains(&Effect::ShowPanel) && effects.contains(&Effect::ShowColours),
            "{effects:?}"
        );
        assert!(whole, "the Panel with the Colours tab is drawn whole");
        // The frames after the window is mapped are owed by the window's hook (`repaint::owe_after_show`,
        // tested in `repaint.rs`); the testing backend has no native window to run it.
    });
}

#[test]
fn every_placement_dock_commit_and_show_draws_the_panel_whole() {
    // Render flicker (2026-11-14): after a geometry change, a dock or a show, Windows may have
    // erased or dropped the Panel's pixels while nothing in the scene changed; the frame after
    // must be drawn whole, not only what Slint thinks changed.
    on_ui_thread(|| {
        let r = rig();
        let m = display();
        let kept = Rect {
            x: 300,
            y: 120,
            w: 410,
            h: 700,
        };
        r.binding.frame_changed(&m, kept);
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        let (whole, effects) = drawn_whole_by(&r, |r| r.binding.restore_frame(&m));
        assert_eq!(effects, [Effect::PlaceWindow(kept)]);
        assert!(whole, "a placement");

        // As `docked_rig`: 40 px from the left edge, at the size the window has.
        r.ctl
            .borrow_mut()
            .update_settings(|s| s.dock.trigger = DockTrigger::Both);
        r.binding.frame_changed(
            &m,
            Rect {
                x: 40,
                y: 300,
                w: 320,
                h: 480,
            },
        );
        let (whole, effects) = drawn_whole_by(&r, |r| {
            open_menu(r);
            click(r.window(), &menu_row(r, "Dock to the left edge"));
        });
        assert!(
            effects.iter().any(|e| matches!(e, Effect::PlaceWindow(_))),
            "{effects:?}"
        );
        assert!(whole, "a dock commit");
        r.binding.panel_focused(true);

        let (whole, effects) = drawn_whole_by(&r, |r| r.binding.hotkey(HotkeyAction::TogglePanel));
        assert!(
            effects.iter().any(|e| matches!(e, Effect::PlaceWindow(_))),
            "tucked: {effects:?}"
        );
        assert!(whole, "the tuck");

        // Undocked and hidden, then shown again (as after the item editor saves).
        r.ctl.borrow_mut().dock_to(None);
        let _ = r.ctl.borrow_mut().take_pending();
        r.binding.hotkey(HotkeyAction::TogglePanel);
        if r.ui.window().is_visible() {
            r.binding.hotkey(HotkeyAction::TogglePanel);
        }
        let (whole, effects) = drawn_whole_by(&r, |r| r.binding.hotkey(HotkeyAction::TogglePanel));
        assert!(effects.contains(&Effect::ShowPanel), "{effects:?}");
        assert!(whole, "a show");
    });
}

/// Blind test 2, H3: Settings > Appearance > Text size 225 % grew Settings, but the Panel kept its size until a
/// restart: it took the text size only when its own view changed. The next redraw gives it the new size.
#[test]
fn a_text_size_chosen_in_settings_reaches_the_panel_at_once() {
    on_ui_thread(|| {
        let r = rig();
        r.binding.redraw();
        let look = r.ui.global::<snipdeck_ui::SystemLook<'_>>();
        let before = look.get_text_scale();
        snipdeck_app::text_scale::configure(snipdeck_app::settings::TextSize::P225);
        r.binding.redraw();
        let after = look.get_text_scale();
        snipdeck_app::text_scale::configure(snipdeck_app::settings::TextSize::System);
        r.binding.redraw();
        assert!(
            (after - 2.25).abs() < 1e-6,
            "the Panel's text scale is {after} (was {before})"
        );
    });
}

// ---- The scroll offset ------------------------------------------------------------------------

#[test]
fn the_list_keeps_its_scroll_offset_after_a_save_and_after_a_move() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 300.0));
        slint::platform::update_timers_and_animations();
        // The wheel scrolls away from the selected first row, which keeps its place in the model
        // while it is out of view.
        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(160.0, 150.0),
                delta_x: 0.0,
                delta_y: -400.0,
            });
        i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
        slint::platform::update_timers_and_animations();
        let _ = r.ui.get_rows();
        let before = r.ui.get_scroll_y();
        assert!(before < -100.0, "scrolled away: {before}");
        let order = r.titles();

        // A move of the selected item in the shown list.
        chord(r.window(), &[Key::Alt], &key(Key::DownArrow));
        r.binding.redraw();
        assert_ne!(r.titles(), order, "the row moved");
        assert!(
            (r.ui.get_scroll_y() - before).abs() < 0.5,
            "after a move: {before} -> {}",
            r.ui.get_scroll_y()
        );

        // A save of that item from the editor.
        let id = r.ctl.borrow().model().selected().expect("a selection");
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.open_item_editor(id);
            let fields = ctl.item_editor_view().expect("an editor").fields;
            ctl.item_editor_save(&snipdeck_app::item_editor::EditorInput {
                label: Some(snipdeck_core::ItemLabel::Violet),
                ..fields
            });
        }
        r.binding.redraw();
        assert!(
            (r.ui.get_scroll_y() - before).abs() < 0.5,
            "after a save: {before} -> {}",
            r.ui.get_scroll_y()
        );
    });
}

/// Blind test 4, H3: the three lists of the audit, in the real controller. The names are short, so at 320px the strip
/// overflows by a little and its scroll buttons show.
const AUDIT_LISTS: [&str; 3] = ["Getting started", "Snippets", "Customer replies"];

fn audit_rig() -> Rig {
    let mut store = demo::store(now()).expect("demo store");
    let board = store.boards().expect("boards").remove(0);
    for (mut list, name) in store
        .lists(board.id)
        .expect("lists")
        .into_iter()
        .zip(AUDIT_LISTS)
    {
        list.name = snipdeck_core::Name::new(name).expect("name");
        store.update_list(&list).expect("rename");
    }
    let r = rig_on(store, true, Vec::new());
    r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
    slint::platform::update_timers_and_animations();
    r
}

/// (Needs an overflowing strip: the scroll buttons are measured.) The tab `name` is selected and lies inside the strip: right of the tab list's left edge and left of the first scroll
/// button (measured boxes, not the strip's own edge).
fn assert_tab_revealed(r: &Rig, name: &str) {
    let tab = ElementHandle::find_by_accessible_label(&r.ui, name)
        .find(|e| e.accessible_role() == Some(AccessibleRole::Tab))
        .unwrap_or_else(|| panic!("no tab {name:?} in the tree"));
    let (x, w) = (tab.absolute_position().x, tab.size().width);
    let bar_x = element(&r.ui, "Lists", AccessibleRole::TabList)
        .absolute_position()
        .x;
    let first_button = ["Scroll left", "Scroll right", "All lists"]
        .map(|b| {
            element(&r.ui, b, AccessibleRole::Button)
                .absolute_position()
                .x
        })
        .into_iter()
        .fold(f32::MAX, f32::min);
    assert_eq!(
        tab.accessible_item_selected(),
        Some(true),
        "{name:?} is the selected tab"
    );
    assert!(
        x >= bar_x,
        "{name:?} [{x}, {}] starts left of the tab list at {bar_x}",
        x + w
    );
    assert!(
        x + w <= first_button,
        "{name:?} [{x}, {}] runs under the first scroll button at {first_button}",
        x + w
    );
}

#[test]
fn a_list_picked_from_all_lists_has_its_tab_selected_and_clear_of_the_scroll_buttons() {
    on_ui_thread(|| {
        let r = audit_rig();
        for name in [
            AUDIT_LISTS[2],
            AUDIT_LISTS[1],
            AUDIT_LISTS[0],
            AUDIT_LISTS[2],
        ] {
            click(
                r.window(),
                &element(&r.ui, "All lists", AccessibleRole::Button),
            );
            click(r.window(), &element(&r.ui, name, AccessibleRole::ListItem));
            assert_tab_revealed(&r, name);
        }
    });
}

#[test]
fn cycling_the_tabs_with_ctrl_tab_and_back_keeps_each_current_list_in_view_also_across_the_wrap() {
    on_ui_thread(|| {
        let r = audit_rig();
        let mut seen = 0;
        // Both directions, more steps than stops: the wrap from the last stop to the first and back is crossed.
        for shift in [false, true] {
            let mods: &[Key] = if shift {
                &[Key::Control, Key::Shift]
            } else {
                &[Key::Control]
            };
            for _ in 0..8 {
                chord(r.window(), mods, &key(Key::Tab));
                slint::platform::update_timers_and_animations();
                if !r.ui.get_symbols_open() && !r.ui.get_colours_open() && !r.ui.get_recent_open() {
                    let name = AUDIT_LISTS[usize::try_from(r.ui.get_current_tab()).expect("tab")];
                    assert_tab_revealed(&r, name);
                    seen += 1;
                }
            }
        }
        assert!(seen >= 6, "the cycle reached the lists ({seen} times)");
    });
}

/// The Left arrow in the tab strip, from the first tab: it goes past the start to the pages before the lists (or wraps
/// to the last list) and every list it lands on is in view. Same cycle as Ctrl+Shift+Tab, but through the strip's own
/// key handler (`step-past`).
#[test]
fn the_left_arrow_from_the_first_tab_wraps_to_the_last_list_in_view() {
    on_ui_thread(|| {
        let r = audit_rig();
        // Put the keyboard in the strip with Tab (a click on the current tab does not focus it).
        for _ in 0..12 {
            if snipdeck_ui::layout::focus_label(r.window()) == "Lists" {
                break;
            }
            press(r.window(), &key(Key::Tab));
            slint::platform::update_timers_and_animations();
        }
        assert_eq!(snipdeck_ui::layout::focus_label(r.window()), "Lists");
        assert_eq!(r.ui.get_current_tab(), 0);
        let mut last_seen = false;
        // More presses than stops: the first Left leaves the strip's start, the cycle then crosses the wrap.
        for _ in 0..8 {
            press(r.window(), &key(Key::LeftArrow));
            slint::platform::update_timers_and_animations();
            if !r.ui.get_symbols_open() && !r.ui.get_colours_open() && !r.ui.get_recent_open() {
                let name = AUDIT_LISTS[usize::try_from(r.ui.get_current_tab()).expect("tab")];
                assert_tab_revealed(&r, name);
                last_seen |= name == AUDIT_LISTS[2];
            }
        }
        assert!(
            last_seen,
            "the Left arrow reached the last list across the wrap"
        );
    });
}

fn assert_current_tab_revealed(r: &Rig) {
    let tabs = r.ui.get_tabs();
    let current = usize::try_from(r.ui.get_current_tab()).expect("current tab");
    let name = tabs.row_data(current).expect("current tab row").text;
    assert_tab_revealed(r, name.as_str());
}

/// Lets the strip settle after a change: the window's timers and its next frame (the strip reveals its current tab
/// when the layout has placed it, which is a frame after the change).
fn settle(r: &Rig) {
    r.binding.redraw();
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
    slint::platform::update_timers_and_animations();
}

#[test]
fn a_new_list_and_the_list_left_after_a_delete_are_in_view_in_the_strip() {
    on_ui_thread(|| {
        let r = audit_rig();
        for _ in 0..3 {
            r.ctl.borrow_mut().add_list();
            settle(&r);
            assert_current_tab_revealed(&r);
        }
        // Delete the current (last) list through its menu: the list that takes its place is shown.
        let before = r.ui.get_tabs().row_count();
        let last = before - 1;
        r.ui.invoke_list_menu_requested(i32::try_from(last).expect("index"));
        r.ui.invoke_list_menu_activated(1);
        settle(&r);
        assert_eq!(
            r.ui.get_tabs().row_count(),
            before - 1,
            "the list was deleted"
        );
        assert_current_tab_revealed(&r);
    });
}

#[test]
fn renaming_a_list_to_a_longer_name_keeps_the_current_tab_in_view() {
    on_ui_thread(|| {
        let r = audit_rig();
        r.ctl.borrow_mut().add_list();
        settle(&r);
        assert_current_tab_revealed(&r);
        // The current tab itself, then the first tab left of it: both change what lies before or under the current tab.
        for index in [r.ui.get_current_tab(), 0] {
            r.ui.invoke_list_menu_requested(index);
            r.ui.invoke_list_menu_activated(0);
            r.ctl.borrow_mut().main_editor_save(
                &format!("Longer name {index}"),
                None,
                None,
                snipdeck_core::Sort::MANUAL,
            );
            settle(&r);
            assert_current_tab_revealed(&r);
        }
        // A name wider than the strip: the tab starts at the strip's left edge, never scrolled past it.
        let current = r.ui.get_current_tab();
        r.ui.invoke_list_menu_requested(current);
        r.ui.invoke_list_menu_activated(0);
        r.ctl.borrow_mut().main_editor_save(
            "A list whose name is far too long to fit the strip at all",
            None,
            None,
            snipdeck_core::Sort::MANUAL,
        );
        settle(&r);
        let tab = ElementHandle::find_by_accessible_label(
            &r.ui,
            "A list whose name is far too long to fit the strip at all",
        )
        .find(|e| e.accessible_role() == Some(AccessibleRole::Tab))
        .expect("the current tab is in the tree");
        let bar_x = element(&r.ui, "Lists", AccessibleRole::TabList)
            .absolute_position()
            .x;
        assert_eq!(tab.accessible_item_selected(), Some(true));
        assert!(
            (tab.absolute_position().x - bar_x).abs() < 0.5,
            "the wide tab starts at the strip's left edge ({bar_x})"
        );
    });
}

/// audit-4 bindings 7: text the Panel words in Rust (here the toast) follows a language change at the next draw, not
/// only when its own value changes.
#[test]
fn a_language_change_rewords_what_the_panel_already_shows() {
    on_ui_thread(|| {
        let r = rig();
        chord(r.window(), &[Key::Alt], "1");
        r.finish_paste();
        let english = r.ui.get_toast_text();
        assert_eq!(english, "Pasted “Thanks, received” into Mail");
        snipdeck_app::language::apply("de").expect("de is bundled");
        // Any draw: the view itself is unchanged.
        r.ui.invoke_query_changed("".into());
        let german = r.ui.get_toast_text();
        slint::select_bundled_translation("").unwrap();
        assert_ne!(german, english, "the toast is worded again");
        assert!(german.contains("Thanks, received"), "{german}");
    });
}

/// Blind test 3, M6: the cursor a pointer put on a low row stays there when the list is drawn again (it went back to
/// the first row, and the list to its top, after each saved edit).
#[test]
fn a_pointed_row_keeps_the_cursor_when_the_list_changes() {
    on_ui_thread(|| {
        let r = rig();
        // What a press on the fifth row's pin button does: the cursor, then the action.
        r.ui.set_selected_index(4);
        r.ui.invoke_row_pointed(4);
        r.ui.invoke_pin_requested(4);
        assert_eq!(r.ui.get_selected_index(), 4);
        assert_eq!(r.ctl.borrow().view().selected, 4);
        // A row that is not there moves nothing.
        r.ui.invoke_row_pointed(99);
        assert_eq!(r.ctl.borrow().view().selected, 4);
    });
}

// ---- M6: Tab reaches the tab strip and the Symbols kind row; the arrows move inside each ----------

/// Presses Tab until the keyboard is on the control named `label`; the names passed on the way are the failure message.
fn tab_to(r: &Rig, label: &str) {
    let mut seen = Vec::new();
    for _ in 0..24 {
        if focus_label(r.window()).as_deref() == Some(label) {
            return;
        }
        press(r.window(), &key(Key::Tab));
        slint::platform::update_timers_and_animations();
        seen.push(focus_label(r.window()));
    }
    panic!("Tab never reached {label:?}; it visited {seen:?}");
}

/// Which of the leading pages is open: 0 none, 1 Recent, 2 Symbols, 3 Colours.
fn page(r: &Rig) -> u8 {
    if r.ui.get_recent_open() {
        1
    } else if r.ui.get_symbols_open() {
        2
    } else if r.ui.get_colours_open() {
        3
    } else {
        0
    }
}

#[test]
fn tab_reaches_the_tab_strip_and_the_arrows_walk_the_pages_and_the_lists_with_a_wrap() {
    on_ui_thread(|| {
        let r = rig();
        assert!(r.ui.get_symbols_available() && r.ui.get_colours_available());
        tab_to(&r, "Lists");
        assert_eq!(page(&r), 0, "arriving by Tab opens nothing");
        let first_list = r.ui.get_current_tab();
        assert_eq!(first_list, 0);
        // Left from the first list: the tab drawn to its left, Colours; then Symbols.
        press(r.window(), &key(Key::LeftArrow));
        assert_eq!(page(&r), 3, "Left from the first list is Colours");
        assert_eq!(
            focus_label(r.window()).as_deref(),
            Some("Lists"),
            "and the keyboard stays on the strip"
        );
        press(r.window(), &key(Key::LeftArrow));
        assert_eq!(page(&r), 2, "then Symbols");
        // Right goes back through them to the first list, then along the lists.
        press(r.window(), &key(Key::RightArrow));
        assert_eq!(page(&r), 3);
        press(r.window(), &key(Key::RightArrow));
        assert_eq!((page(&r), r.ui.get_current_tab()), (0, 0));
        press(r.window(), &key(Key::RightArrow));
        assert_eq!(r.ui.get_current_tab(), 1);
        // Left from the first leading tab wraps to the last list.
        press(r.window(), &key(Key::LeftArrow));
        assert_eq!(r.ui.get_current_tab(), 0);
        for _ in 0..2 {
            press(r.window(), &key(Key::LeftArrow));
        }
        assert_eq!(page(&r), 2, "Left twice from the first list is Symbols");
        press(r.window(), &key(Key::LeftArrow));
        let last = i32::try_from(r.ui.get_tabs().row_count()).expect("count") - 1;
        assert_eq!(
            (page(&r), r.ui.get_current_tab()),
            (0, last),
            "Left from the first drawn tab wraps to the last list"
        );
        // Ctrl+Tab takes the same walk.
        chord(r.window(), &[Key::Control], &key(Key::Tab));
        let after = (page(&r), r.ui.get_current_tab());
        chord(r.window(), &[Key::Control, Key::Shift], &key(Key::Tab));
        assert_ne!(
            after,
            (page(&r), r.ui.get_current_tab()),
            "Ctrl+Tab and back are two different tabs"
        );
    });
}

#[test]
fn tab_reaches_the_symbols_kind_row_and_the_arrows_move_the_kind_with_a_wrap() {
    on_ui_thread(|| {
        let r = rig();
        click(r.window(), &element(&r.ui, "Symbols", AccessibleRole::Tab));
        assert!(r.ui.get_symbols_open());
        assert_eq!(r.ui.get_symbol_kind(), 0);
        tab_to(&r, "Kinds of symbols");
        press(r.window(), &key(Key::RightArrow));
        assert_eq!(r.ui.get_symbol_kind(), 1, "Right is the next kind");
        press(r.window(), &key(Key::RightArrow));
        assert_eq!(r.ui.get_symbol_kind(), 2);
        press(r.window(), &key(Key::LeftArrow));
        press(r.window(), &key(Key::LeftArrow));
        assert_eq!(r.ui.get_symbol_kind(), 0);
        press(r.window(), &key(Key::LeftArrow));
        assert_eq!(r.ui.get_symbol_kind(), 5, "Left from All wraps to Styles");
        press(r.window(), &key(Key::RightArrow));
        assert_eq!(r.ui.get_symbol_kind(), 0, "and Right from Styles to All");
        press(r.window(), &key(Key::End));
        assert_eq!(r.ui.get_symbol_kind(), 5);
        press(r.window(), &key(Key::Home));
        assert_eq!(r.ui.get_symbol_kind(), 0);
        assert_eq!(
            focus_label(r.window()).as_deref(),
            Some("Kinds of symbols"),
            "the keyboard stayed on the row"
        );
    });
}

// ---- The quick shortcut sheet (`?`) ---------------------------------------------------------------

/// The key chords the Panel's quick sheet lists now, one entry per line.
fn sheet_chords(r: &Rig) -> Vec<Vec<String>> {
    r.ui.get_shortcut_groups()
        .iter()
        .flat_map(|g| g.lines.iter().collect::<Vec<_>>())
        .map(|line| line.keys.iter().map(|k| k.to_string()).collect())
        .collect()
}

fn sheet_rig(hotkeys: snipdeck_app::settings::Hotkeys) -> Rig {
    rig_settings(
        demo::store(now()).expect("demo store"),
        true,
        Vec::new(),
        Settings {
            recent_history_asked: true,
            hotkeys,
            ..Settings::default()
        },
    )
}

#[test]
fn question_mark_opens_the_quick_shortcut_sheet_and_esc_closes_it() {
    on_ui_thread(|| {
        let r = sheet_rig(snipdeck_app::settings::Hotkeys::new_install());
        assert!(!r.ui.get_shortcuts_open());
        press(r.window(), "?");
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_shortcuts_open(), "? opens the sheet");
        press(r.window(), &key(Key::Escape));
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_shortcuts_open(), "Esc closes it");
    });
}

#[test]
fn the_quick_sheet_lists_the_chords_the_settings_hold_not_the_defaults() {
    on_ui_thread(|| {
        let custom = snipdeck_app::settings::Hotkeys {
            paste_next: "Ctrl+Shift+F7".into(),
            paste_back: "Ctrl+Shift+B".into(),
            capture: String::new(),
            ..snipdeck_app::settings::Hotkeys::new_install()
        };
        let r = sheet_rig(custom);
        press(r.window(), "?");
        slint::platform::update_timers_and_animations();
        let chords = sheet_chords(&r);
        let has = |want: &[&str]| chords.iter().any(|c| c == want);
        assert!(
            has(&["Ctrl", "Shift", "F7"]),
            "the set Paste next chord shows: {chords:?}"
        );
        assert!(
            !has(&["Ctrl", "Shift", "U"]),
            "the default does not: {chords:?}"
        );
        assert!(has(&["Ctrl", "Shift", "Y"]), "an unchanged chord shows");
        assert!(
            has(&["Ctrl", "Shift", "B"]),
            "the Paste previous chord shows: {chords:?}"
        );
        // The unset Quick capture has no keys: the line says "Not set" instead.
        assert!(
            chords.iter().any(Vec::is_empty),
            "an unset chord shows no keys"
        );
    });
}

#[test]
fn a_chord_changed_while_the_sheet_is_open_shows_at_once() {
    on_ui_thread(|| {
        let r = sheet_rig(snipdeck_app::settings::Hotkeys::new_install());
        press(r.window(), "?");
        slint::platform::update_timers_and_animations();
        r.ctl.borrow_mut().update_settings(|s| {
            s.hotkeys.picker = "Ctrl+Shift+F8".into();
        });
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        let chords = sheet_chords(&r);
        assert!(
            chords.iter().any(|c| c == &["Ctrl", "Shift", "F8"]),
            "{chords:?}"
        );
    });
}

/// A press and release 50 ms apart, then only 80 ms before the next gesture: a quick second click, as a hand makes one
/// (blind test 5, M14).
fn quick_click(window: &slint::Window, element: &ElementHandle) {
    let at = element.absolute_position();
    let size = element.size();
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = slint::platform::PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
    window.dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(80));
    slint::platform::update_timers_and_animations();
}

#[test]
fn a_click_on_a_card_right_after_another_click_still_selects_it() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 760.0));
        slint::platform::update_timers_and_animations();
        let titles = row_titles(&r);
        quick_click(r.window(), &r.button("Keep Panel open"));
        // A row's name is its title, then its preview.
        let row = ElementHandle::find_by_element_type_name(&r.ui, "ItemCard")
            .find(|e| {
                e.accessible_label()
                    .is_some_and(|l| l.starts_with(titles[3].as_str()))
            })
            .expect("the fourth row");
        quick_click(r.window(), &row);
        assert_eq!(
            r.ui.get_selected_index(),
            3,
            "the clicked card is the selection, so a Delete next removes it"
        );
    });
}

#[test]
fn the_quick_sheet_keeps_the_keys_scrolls_and_hands_the_focus_back() {
    on_ui_thread(|| {
        let r = sheet_rig(snipdeck_app::settings::Hotkeys::new_install());
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        press(r.window(), "?");
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_shortcuts_open());
        let sheet = focus_label(r.window());
        assert!(sheet.is_some(), "the open sheet holds the keyboard");
        // Typing and Delete do not reach the list or the search behind the sheet.
        let before = r.ui.get_selected_index();
        press(r.window(), &key(Key::DownArrow));
        press(r.window(), &key(Key::Delete));
        press(r.window(), "x");
        assert_eq!(
            r.ui.get_selected_index(),
            before,
            "the arrows stay on the sheet"
        );
        assert_eq!(r.ui.get_query(), "", "typing stays out of the search");
        // Tab reaches Close, and Enter on it closes the sheet with the keyboard back on the Panel.
        tab_to(&r, "Close");
        press(r.window(), &key(Key::Return));
        slint::platform::update_timers_and_animations();
        assert!(
            !r.ui.get_shortcuts_open(),
            "Enter on Close closes the sheet"
        );
        assert!(
            focus_label(r.window()).is_some(),
            "the keyboard is on the Panel again"
        );
        // Hiding the Panel clears the sheet (the hotkey hides, shows, and hides it again, as a user does).
        r.binding.hotkey(HotkeyAction::TogglePanel);
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert!(r.window().is_visible());
        r.ui.set_shortcuts_open(true);
        r.binding.hotkey(HotkeyAction::TogglePanel);
        assert!(!r.window().is_visible());
        assert!(
            !r.ui.get_shortcuts_open(),
            "a hidden Panel forgets the sheet"
        );
    });
}

/// Something holds the keyboard after an act that closed or removed the focused control: a reader is never left on the
/// window itself (blind test 5, H1). Returns what holds it.
fn assert_focus(r: &Rig, after: &str) -> String {
    let held = focus_label(r.window());
    assert!(
        held.as_deref().is_some_and(|l| !l.is_empty()),
        "after {after}, no control holds the keyboard"
    );
    held.unwrap_or_default()
}

#[test]
fn escape_from_the_more_and_board_menus_returns_to_their_buttons() {
    on_ui_thread(|| {
        let r = rig();
        open_menu(&r);
        press(r.window(), &key(Key::Escape));
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_app_menu_open());
        assert_eq!(assert_focus(&r, "Esc in the More menu"), "More");

        click(r.window(), &r.button("Board: Work"));
        assert!(r.ui.get_board_menu_open());
        press(r.window(), &key(Key::Escape));
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_board_menu_open());
        let held = assert_focus(&r, "Esc in the board menu");
        assert!(
            held.starts_with("Board: "),
            "the board button has it: {held}"
        );

        // A click outside still goes back to typing.
        open_menu(&r);
        let menu = ElementHandle::find_by_accessible_label(&r.ui, "Panel menu")
            .next()
            .expect("the menu");
        let outside = slint::LogicalPosition::new(
            menu.absolute_position().x / 2.0,
            centre(&r.window_element_for_row()).y,
        );
        assert!(outside.x > 1.0, "control: room beside the menu");
        // Its edge is still the menu, and so is a grey row: nothing behind it is clicked.
        click_at(
            r.window(),
            slint::LogicalPosition::new(
                menu.absolute_position().x + 2.0,
                menu.absolute_position().y + 2.0,
            ),
        );
        assert!(r.ui.get_app_menu_open(), "a click on the menu's edge");
        click_at(r.window(), outside);
        assert!(!r.ui.get_app_menu_open());
        assert_ne!(assert_focus(&r, "a click outside the More menu"), "More");
    });
}

#[test]
fn ending_the_paste_stack_leaves_the_keyboard_on_the_panel() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 600.0));
        let id = r.ctl.borrow().view().rows[0].id;
        r.ctl.borrow_mut().toggle_stack_mark(id);
        r.ui.invoke_query_changed("".into());
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_stack_visible());
        click(r.window(), &r.button("Clear"));
        assert!(!r.ui.get_stack_visible());
        assert_focus(&r, "Clear on the paste stack bar");
    });
}

/// Blind test 5, M3: Tab stops only on things that show and carry a name. The Symbols and Colours views once had a
/// zero-size "list" stop after the hint, and each Colours value field had an unnamed wrapper stop before its text field.
#[test]
fn tab_never_stops_on_a_box_with_no_area_or_no_name_in_symbols_and_colours() {
    on_ui_thread(|| {
        for tab in ["Symbols", "Colours"] {
            let r = rig();
            click(r.window(), &element(&r.ui, tab, AccessibleRole::Tab));
            for step in 0..40 {
                press(r.window(), &key(Key::Tab));
                let label = focus_label(r.window()).unwrap_or_default();
                let (w, h) = support::focus_size(r.window()).unwrap_or((0.0, 0.0));
                assert!(
                    w > 0.0 && h > 0.0,
                    "{tab} tab, Tab press {step}: {label:?} has no area ({w} x {h})"
                );
                assert!(
                    !label.is_empty(),
                    "{tab} tab, Tab press {step}: a stop with no name ({w} x {h})"
                );
            }
        }
    });
}

/// Blind test 5, M8: Ctrl+Tab into Colours lands in the colour field with its value selected, so typing replaces it.
#[test]
fn ctrl_tab_into_colours_then_typing_replaces_the_old_colour() {
    on_ui_thread(|| {
        use slint::Global as _;
        let r = rig();
        for _ in 0..4 {
            if focus_label(r.window()).as_deref() == Some("Colour") {
                break;
            }
            chord(r.window(), &[Key::Control], &key(Key::Tab));
        }
        assert_eq!(focus_label(r.window()).as_deref(), Some("Colour"));
        for c in "#ff8800".chars() {
            press(r.window(), &c.to_string());
        }
        assert_eq!(
            snipdeck_ui::ColourState::get(&r.ui)
                .get_input_text()
                .as_str(),
            "#ff8800"
        );
    });
}

#[test]
fn a_one_character_cjk_search_waits_for_the_next_key_and_any_act_runs_it_first() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.set_query("日".into());
        r.ui.invoke_query_changed("日".into());
        assert_eq!(r.ctl.borrow().view().query, "", "held for the next key");
        // A redraw while it waits keeps what was typed in the box.
        r.binding.redraw();
        assert_eq!(r.ui.get_query(), "日");
        // Any act first runs the held search.
        r.ui.invoke_stack_ended();
        assert_eq!(r.ctl.borrow().view().query, "日");

        // With no act, the 120 ms timer runs it.
        r.ui.set_query("月".into());
        r.ui.invoke_query_changed("月".into());
        assert_eq!(r.ctl.borrow().view().query, "日");
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(130));
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ctl.borrow().view().query, "月");

        // A word that is not slow runs at once and drops a held one.
        r.ui.set_query("星".into());
        r.ui.invoke_query_changed("星".into());
        r.ui.set_query("retry".into());
        r.ui.invoke_query_changed("retry".into());
        assert_eq!(r.ctl.borrow().view().query, "retry");
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(130));
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ctl.borrow().view().query,
            "retry",
            "the held one was dropped"
        );
    });
}

fn enter_on(r: &Rig, label: &str) -> String {
    for _ in 0..120 {
        if focus_label(r.window()).is_some_and(|l| l.starts_with(label)) {
            press(r.window(), &key(Key::Return));
            slint::platform::update_timers_and_animations();
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(900));
            r.binding.redraw();
            slint::platform::update_timers_and_animations();
            return focus_label(r.window()).unwrap_or_default();
        }
        press(r.window(), &key(Key::Tab));
        slint::platform::update_timers_and_animations();
    }
    "NOT REACHED".into()
}

/// Enter or Space held on "Done" is not meant for the row the keyboard goes back to.
#[test]
fn a_key_held_on_done_does_not_use_the_selected_row() {
    on_ui_thread(|| {
        for k in [Key::Return, Key::Space] {
            let r = rig();
            r.ui.invoke_select_mode_changed(true);
            r.binding.redraw();
            slint::platform::update_timers_and_animations();
            for _ in 0..120 {
                if focus_label(r.window()).as_deref() == Some("Done") {
                    break;
                }
                press(r.window(), &key(Key::Tab));
                slint::platform::update_timers_and_animations();
            }
            assert_eq!(focus_label(r.window()).as_deref(), Some("Done"), "control");
            support::hold(r.window(), &key(k));
            slint::platform::update_timers_and_animations();
            assert!(!r.ui.get_select_mode(), "control: Done was pressed");
            assert_eq!(r.ctl.borrow().services().keyboard.sent.len(), 0);
            assert_eq!(r.ctl.borrow().services().clipboard.written.len(), 0);
            assert_eq!(*r.effects.borrow(), [], "nothing pasted or opened");
            press(r.window(), &key(Key::Return));
            assert_eq!(
                r.ctl.borrow().services().keyboard.sent.len(),
                1,
                "control: a fresh Enter pastes"
            );
        }
    });
}

#[test]
fn panel_strips_hand_the_keyboard_on_when_they_go() {
    on_ui_thread(|| {
        let mut seen: Vec<(&str, String, String)> = Vec::new();
        let mut note = |at: &'static str, r: &Rig, now: String| {
            // The Panel's resting place has no spoken name: tell it from nothing by a key that only the Panel takes.
            chord(r.window(), &[Key::Control], "f");
            slint::platform::update_timers_and_animations();
            seen.push((at, now, focus_label(r.window()).unwrap_or_default()));
        };
        let strip = |delete: bool| {
            let r = rig();
            if delete {
                r.ctl.borrow_mut().panel_delete_mode(true);
            } else {
                r.ui.invoke_select_mode_changed(true);
            }
            r.binding.redraw();
            slint::platform::update_timers_and_animations();
            r
        };
        let r = strip(false);
        let now = enter_on(&r, "Done");
        note("Panel, select strip: Done", &r, now);
        let r = strip(true);
        let now = enter_on(&r, "Done");
        note("Panel, delete strip: Done", &r, now);
        let r = strip(true);
        let now = enter_on(&r, "Select items");
        note("Panel, delete strip: Select", &r, now);
        let r = rig();
        r.ui.invoke_select_mode_changed(true);
        r.ui.invoke_select_all_requested();
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        let now = enter_on(&r, "Clear selection");
        note("Panel, selection bar: Clear selection", &r, now);
        let lost: Vec<_> = seen
            .iter()
            .filter(|(_, now, find)| now.is_empty() && find.is_empty())
            .map(|s| s.0)
            .collect();
        let skipped = seen.iter().any(|s| s.1 == "NOT REACHED");
        assert!(
            lost.is_empty() && !skipped,
            "nothing has the keyboard after: {lost:?}; [place, now, after Ctrl+F] {seen:#?}"
        );
    });
}

/// The safety net in the Panel: a strip that goes with the focused button gives the keyboard back.
#[test]
fn focus_walk_a_redraw_that_takes_the_focused_control_gives_the_keyboard_back() {
    on_ui_thread(|| {
        let r = rig();
        // The Panel has the keyboard.
        r.window()
            .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
        r.ui.invoke_select_mode_changed(true);
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        for _ in 0..120 {
            if focus_label(r.window()).as_deref() == Some("Done") {
                break;
            }
            press(r.window(), &key(Key::Tab));
            slint::platform::update_timers_and_animations();
        }
        assert_eq!(focus_label(r.window()).as_deref(), Some("Done"), "control");
        // Not through the button: the host's redraw alone takes the strip away.
        r.ui.invoke_modes_ended();
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(900));
            r.binding.redraw();
            let _ = ElementHandle::find_by_accessible_label(&r.ui, "Done").count();
            slint::platform::update_timers_and_animations();
        }
        chord(r.window(), &[Key::Control], "f");
        slint::platform::update_timers_and_animations();
        assert!(
            focus_label(r.window()).is_some(),
            "Ctrl+F is dead after the strip went"
        );
    });
}

/// Audit 7, blind test: a list that has been empty keeps its keys (the same as in Main).
#[test]
fn a_list_that_was_empty_keeps_undoing_with_the_keyboard() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        let settle = || {
            slint::platform::update_timers_and_animations();
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(900));
            let _ = ElementQuery::from_root(&r.ui)
                .match_descendants()
                .find_all();
            slint::platform::update_timers_and_animations();
        };
        r.binding.panel_focused(true);
        settle();
        let all = r.titles();
        assert!(all.len() > 2, "control: {all:?}");
        for left in (0..all.len()).rev() {
            press(r.window(), &key(Key::Delete));
            settle();
            assert_eq!(r.titles().len(), left, "one Delete, one item");
        }
        for back in 1..=all.len() {
            // The empty space over the footer, while there is some.
            let at = slint::LogicalPosition::new(160.0, 400.0);
            // The box for a new item, under the rows, takes a click for itself.
            let covered = ElementQuery::from_root(&r.ui)
                .match_descendants()
                .find_all()
                .iter()
                .filter(|e| {
                    e.accessible_role() == Some(AccessibleRole::ListItem)
                        || e.accessible_label()
                            .is_some_and(|l| l.starts_with("New item"))
                })
                .any(|e| {
                    e.absolute_position().y <= at.y
                        && at.y <= e.absolute_position().y + e.size().height
                });
            assert!(back > 2 || !covered, "control: empty space at {back}");
            if !covered {
                click_at(r.window(), at);
                settle();
            }
            chord(r.window(), &[Key::Control], "z");
            settle();
            assert_eq!(
                r.titles().len(),
                back,
                "Ctrl+Z number {back}, covered {covered}: {:?}, {:?}, {:?}, {}",
                focus_label(r.window()),
                r.effects.borrow(),
                r.titles(),
                r.ui.get_toast_text()
            );
        }
        assert_eq!(r.titles(), all, "all of them, in their places");
        press(r.window(), &key(Key::Home));
        press(r.window(), &key(Key::DownArrow));
        press(r.window(), &key(Key::Delete));
        settle();
        let mut rest = all.clone();
        rest.remove(1);
        assert_eq!(r.titles(), rest, "the arrows and Delete");
    });
}

/// The same redraw while another program has the keyboard: giving a field the focus would ask for the foreground, so
/// the net does nothing.
#[test]
fn focus_walk_a_redraw_never_takes_the_foreground_from_another_program() {
    on_ui_thread(|| {
        let r = rig();
        r.window()
            .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
        r.ui.invoke_select_mode_changed(true);
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        for _ in 0..120 {
            if focus_label(r.window()).as_deref() == Some("Done") {
                break;
            }
            press(r.window(), &key(Key::Tab));
            slint::platform::update_timers_and_animations();
        }
        assert_eq!(focus_label(r.window()).as_deref(), Some("Done"), "control");
        r.window()
            .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(false));
        asked(&r);
        r.host.calls.borrow_mut().clear();
        r.ui.invoke_modes_ended();
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(900));
            r.binding.redraw();
            let _ = ElementHandle::find_by_accessible_label(&r.ui, "Done").count();
            slint::platform::update_timers_and_animations();
        }
        assert!(
            !asked(&r).contains(&"activate"),
            "a redraw took the foreground"
        );
    });
}

/// The Panel has one current row: the highlighted one is what Delete takes, after the rows change under it.
#[test]
fn the_highlighted_row_is_the_one_delete_takes() {
    on_ui_thread(|| {
        let mut bad = Vec::new();
        for case in ["search cleared", "delete, undo", "deleted elsewhere"] {
            let r = rig();
            let down = || press(r.window(), &key(Key::DownArrow));
            down();
            down();
            match case {
                "search cleared" => {
                    r.ui.invoke_query_changed("e".into());
                    down();
                    r.ui.invoke_query_changed("".into());
                }
                "delete, undo" => {
                    press(r.window(), &key(Key::Delete));
                    r.ctl.borrow_mut().undo();
                    r.binding.redraw();
                }
                _ => {
                    let mut ctl = r.ctl.borrow_mut();
                    ctl.panel_delete_mode(true);
                    ctl.panel_delete_row(0);
                    ctl.panel_delete_mode(false);
                    drop(ctl);
                    r.binding.redraw();
                }
            }
            let at = usize::try_from(r.ui.get_selected_index()).expect("a highlighted row");
            let shown = r.titles()[at].clone();
            let before = r.titles();
            press(r.window(), &key(Key::Delete));
            let after = r.titles();
            let gone: Vec<String> = before.into_iter().filter(|t| !after.contains(t)).collect();
            if gone != [shown.clone()] {
                bad.push(format!(
                    "{case}: highlighted {shown:?}, Delete took {gone:?}"
                ));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    });
}

// ---- Sensitive text in the quick-add box and the lock ---------------------------------------------

/// Whether an element of the window shows or reads out `text`.
fn readable(r: &Rig, text: &str) -> bool {
    ElementQuery::from_root(&r.ui).find_all().iter().any(|e| {
        [
            e.accessible_label(),
            e.accessible_value(),
            e.accessible_description(),
        ]
        .into_iter()
        .flatten()
        .any(|said| said.contains(text))
    })
}

/// Opens the quick-add box, types `text` in it and sets Sensitive with the mouse.
fn type_in_the_quick_box(r: &Rig, text: &str, sensitive: bool) {
    r.ui.set_quick_add_request(r.ui.get_quick_add_request() + 1);
    slint::platform::update_timers_and_animations();
    type_text(r.window(), text);
    if sensitive {
        let toggle = ElementHandle::find_by_accessible_label(&r.ui, "Sensitive")
            .find(|e| e.accessible_role() == Some(AccessibleRole::Switch))
            .expect("the Sensitive switch");
        click(r.window(), &toggle);
    }
    assert_eq!(r.ui.get_quick_text(), text);
    assert_eq!(r.ui.get_quick_sensitive(), sensitive);
    assert!(readable(r, text), "typed in the box");
}

#[test]
fn a_lock_leaves_nothing_readable_of_a_sensitive_quick_box() {
    on_ui_thread(|| {
        let r = rig();
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_key_provider(Box::new(
                snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
            ));
            ctl.set_kdf_params(
                snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("params"),
            );
            ctl.set_master_password(support::pw("main"), support::pw("main"))
                .expect("set");
        }

        type_in_the_quick_box(&r, "hunter2-quick", true);
        r.ctl.borrow_mut().lock_now();
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert!(r.ctl.borrow().library_locked());
        assert_eq!(r.ui.get_quick_text(), "", "emptied");
        assert!(
            !readable(&r, "hunter2-quick"),
            "nor in the accessibility tree"
        );
        assert!(
            r.ui.get_quick_sensitive(),
            "whoever types on is still typing a secret"
        );
        // The field's own Undo does not bring it back.
        chord(r.window(), &[Key::Control], "z");
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_quick_text(), "");
        assert!(!readable(&r, "hunter2-quick"), "after Ctrl+Z");
        r.ctl
            .borrow_mut()
            .unlock_with_password(support::pw("main"))
            .expect("unlock");
        let ctl = r.ctl.borrow();
        let fields = ctl.item_editor_view().expect("the text is back").fields;
        assert_eq!(fields.content, "hunter2-quick");
        assert!(fields.sensitive);
    });
}

/// Deleted before the lock: only the field's own Undo still has it.
#[test]
fn ctrl_z_after_a_lock_does_not_bring_back_what_was_deleted_from_the_quick_box() {
    on_ui_thread(|| {
        let r = rig();
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_key_provider(Box::new(
                snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
            ));
            ctl.set_kdf_params(
                snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("params"),
            );
            ctl.set_master_password(support::pw("main"), support::pw("main"))
                .expect("set");
        }

        type_in_the_quick_box(&r, "hunter2-gone", true);
        chord(r.window(), &[Key::Control], "a");
        press(r.window(), &key(Key::Delete));
        assert_eq!(r.ui.get_quick_text(), "");
        r.ctl.borrow_mut().lock_now();
        r.binding.redraw();
        for _ in 0..3 {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
            slint::platform::update_timers_and_animations();
        }
        assert_eq!(r.ui.get_quick_text(), "", "nothing left over");
        chord(r.window(), &[Key::Control], "z");
        assert_eq!(r.ui.get_quick_text(), "");
    });
}

#[test]
fn a_lock_leaves_a_quick_box_that_is_not_sensitive_alone() {
    on_ui_thread(|| {
        let r = rig();
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_key_provider(Box::new(
                snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
            ));
            ctl.set_kdf_params(
                snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("params"),
            );
            ctl.set_master_password(support::pw("main"), support::pw("main"))
                .expect("set");
        }

        type_in_the_quick_box(&r, "shopping list", false);
        r.ctl.borrow_mut().lock_now();
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_quick_text(), "shopping list");
        assert!(readable(&r, "shopping list"));
    });
}

/// A held Delete takes one row for one press: the key's repeats do nothing (blind round 7 retest).
#[test]
fn a_held_delete_takes_one_row() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        slint::platform::update_timers_and_animations();
        let before = r.titles();
        let text: slint::SharedString = key(Key::Delete).into();
        r.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        for _ in 0..4 {
            slint::platform::update_timers_and_animations();
            r.window()
                .dispatch_event(WindowEvent::KeyPressRepeated { text: text.clone() });
        }
        r.window().dispatch_event(WindowEvent::KeyReleased { text });
        assert_eq!(r.titles(), before[1..], "one row for one press");
        press(r.window(), &key(Key::Delete));
        assert_eq!(r.titles(), before[2..], "the next press works");
    });
}

/// Review of P9b: a click on a strip button while another program has the keyboard takes nothing from it. The host
/// parks the focus before such a press (`main.rs`), so any field the button handed it to would ask for the keyboard.
#[test]
fn focus_walk_the_strip_buttons_clicked_from_another_program_take_no_foreground() {
    on_ui_thread(|| {
        let mut took = Vec::new();
        for name in ["Select items", "Done", "Move to Trash", "Clear selection"] {
            let r = rig();
            r.ui.invoke_select_mode_changed(true);
            r.ui.invoke_select_all_requested();
            r.binding.redraw();
            slint::platform::update_timers_and_animations();
            r.window()
                .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(false));
            r.ui.invoke_park_focus();
            slint::platform::update_timers_and_animations();
            asked(&r);
            r.host.calls.borrow_mut().clear();
            // The bulk bar comes after the strip, which has a "Move to Trash" of its own.
            let button = ElementHandle::find_by_accessible_label(&r.ui, name)
                .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
                .last()
                .unwrap_or_else(|| panic!("no button labelled {name:?}"));
            click(r.window(), &button);
            r.binding.redraw();
            slint::platform::update_timers_and_animations();
            if asked(&r).contains(&"activate") {
                took.push(name);
            }
        }
        assert_eq!(took, [""; 0], "took the foreground");
    });
}

/// Lays the rows out, as painting would: rows that were made anew replace the old ones now.
fn frame(r: &Rig) {
    slint::platform::update_timers_and_animations();
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(900));
    slint::platform::update_timers_and_animations();
    let _ = ElementQuery::from_root(&r.ui)
        .match_descendants()
        .find_all();
    slint::platform::update_timers_and_animations();
}

/// One key as the Panel gets it from winit: the hook first (`keep_panel_keyboard` in `main.rs`), then Slint unless
/// the hook swallowed it.
fn hooked(r: &Rig, named: &slint::winit_030::winit::keyboard::Key, text: &str) {
    let goes_on = snipdeck_app::repaint::keep_for_pressed(r.window(), named, || {
        if !r.ui.invoke_resume_rename() {
            r.ui.invoke_focus_search();
        }
    });
    if matches!(goes_on, slint::winit_030::EventResult::Propagate) {
        let text: slint::SharedString = text.into();
        r.window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        r.window()
            .dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    }
    frame(r);
}

/// What the header's name field holds, while it is on screen.
fn rename_text(r: &Rig) -> Option<String> {
    ElementHandle::find_by_accessible_label(&r.ui, "Group name")
        .next()
        .and_then(|e| e.accessible_value())
        .map(|v| v.to_string())
}

/// Re-review of P9b: a rename field wheeled out of view is still where the keys go, in the Panel too.
#[test]
fn focus_walk_delete_in_a_rename_scrolled_out_of_view_stays_in_the_field() {
    on_ui_thread(|| {
        use slint::winit_030::winit::keyboard::{Key as Winit, NamedKey};
        for (delta, redraw) in [(-200.0, false), (-4000.0, false), (-200.0, true)] {
            let mut store = demo::store(now()).expect("demo store");
            let board = store.boards().expect("boards")[0].id;
            let list = store.lists(board).expect("lists")[0].id;
            for n in 0..40 {
                let mut item = snipdeck_core::Item::new(
                    list,
                    format!("Filler {n:02}"),
                    snipdeck_core::ItemKind::Text,
                    now(),
                );
                item.preview = "filler".into();
                let content = snipdeck_core::Content::Inline(
                    snipdeck_core::Inline::new(b"filler".to_vec()).expect("inline"),
                );
                let formats =
                    snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(content)])
                        .expect("formats");
                store
                    .insert_item(&item, &formats, snipdeck_core::Placement::Last)
                    .expect("insert");
            }
            let r = rig_on(store, true, Vec::new());
            frame(&r);
            group_first_two(&r);
            frame(&r);
            for c in ["a", "b"] {
                hooked(&r, &Winit::Character(c.into()), c);
            }
            assert_eq!(rename_text(&r).as_deref(), Some("ab"), "control: typed");
            let items = r.ctl.borrow().store().all_items().expect("items").len();
            let wheel = |delta_y: f32| {
                r.window()
                    .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                        position: slint::LogicalPosition::new(160.0, 250.0),
                        delta_x: 0.0,
                        delta_y,
                    });
                frame(&r);
            };
            wheel(delta);
            assert_ne!(
                rename_text(&r).as_deref(),
                Some("ab"),
                "control: {delta} takes the field out of view"
            );
            if redraw {
                settle(&r);
                frame(&r);
            }
            for _ in 0..2 {
                hooked(&r, &Winit::Named(NamedKey::Delete), &key(Key::Delete));
            }
            let left = r.ctl.borrow().store().all_items().expect("items").len();
            let trashed = r.ctl.borrow().store().trashed().expect("trash").len();
            assert_eq!((trashed, left), (0, items), "{delta}: nothing was deleted");
            assert_eq!(
                rename_text(&r).as_deref(),
                Some("ab"),
                "{delta}: the edit is kept"
            );
            wheel(delta);
            hooked(&r, &Winit::Character("c".into()), "c");
            assert_eq!(
                rename_text(&r).as_deref(),
                Some("abc"),
                "{delta}: the first letter"
            );
        }
    });
}

/// The other half of the test above: with another app in front, a click on empty Panel space leaves the keyboard there.
#[test]
fn a_click_on_empty_space_does_not_take_the_keyboard_from_another_app() {
    on_ui_thread(|| {
        let r = rig();
        r.window().set_size(slint::LogicalSize::new(320.0, 480.0));
        let settle = || {
            slint::platform::update_timers_and_animations();
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(900));
            let _ = ElementQuery::from_root(&r.ui)
                .match_descendants()
                .find_all();
            slint::platform::update_timers_and_animations();
        };
        settle();
        for _ in 0..4 {
            press(r.window(), &key(Key::Delete));
            settle();
        }
        let left = r.titles().len();
        assert!(left > 0, "control: a row to delete");
        let empty = slint::LogicalPosition::new(160.0, 400.0);
        // Shown without the keyboard, and after another app took it; the host sets the focus aside for a left press only.
        for (came_and_went, left_button) in
            [(false, true), (false, false), (true, true), (true, false)]
        {
            if came_and_went {
                r.binding.panel_focused(true);
                settle();
                r.binding.panel_focused(false);
            }
            // The list had the focus when the keyboard went, or the first press set it aside.
            settle();
            if left_button {
                r.ui.invoke_park_focus();
            }
            settle();
            r.host.calls.borrow_mut().clear();
            if left_button {
                click_at(r.window(), empty);
            } else {
                for event in [
                    slint::platform::WindowEvent::PointerPressed {
                        position: empty,
                        button: slint::platform::PointerEventButton::Right,
                    },
                    slint::platform::WindowEvent::PointerReleased {
                        position: empty,
                        button: slint::platform::PointerEventButton::Right,
                    },
                ] {
                    r.window().dispatch_event(event);
                }
            }
            settle();
            assert_eq!(
                asked(&r),
                Vec::<&str>::new(),
                "came and went {came_and_went}, left button {left_button}: the keyboard stays there"
            );
            assert!(r.ui.get_focus_parked());
        }
        // Once the Panel has the keyboard, the same click gives it to the list.
        r.binding.panel_focused(true);
        settle();
        click_at(r.window(), empty);
        settle();
        assert!(r.ui.get_search_focused());
        press(r.window(), &key(Key::Delete));
        settle();
        assert_eq!(r.titles().len(), left - 1);
    });
}

/// The Panel on a list of its own with cards "Card 01" and on.
fn rig_with_cards(count: usize) -> Rig {
    use snipdeck_core::{Format, Formats, Item, ItemKind, List, Name, Placement};
    use snipdeck_store::{BlobStore, BoardRepo, ListRepo};
    let mut store = demo::store(now()).expect("demo store");
    let board = store.boards().unwrap()[0].id;
    let list = List::new(board, Name::new("Drag").unwrap(), now());
    store.insert_list(&list, Placement::Last).unwrap();
    for n in 1..=count {
        let title = format!("Card {n:02}");
        let text = store.put(title.as_bytes().to_vec()).unwrap();
        let mut item = Item::new(list.id, title.clone(), ItemKind::Text, now());
        item.title = title;
        let formats = Formats::new(vec![Format::Text(text)]).unwrap();
        store.insert_item(&item, &formats, Placement::Last).unwrap();
    }
    let r = rig_on(store, true, Vec::new());
    let tab = r.ui.get_tabs().row_count() - 1;
    r.ui.invoke_tab_selected(i32::try_from(tab).unwrap());
    tick(16);
    assert_eq!(r.titles()[0], "Card 01");
    r
}

fn tick(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

fn point(r: &Rig, position: slint::LogicalPosition) {
    r.window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
    tick(16);
}

fn card(r: &Rig, title: &str) -> ElementHandle {
    ElementQuery::from_root(&r.ui)
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().is_some_and(|l| l.starts_with(title)))
        .unwrap_or_else(|| panic!("no row {title}"))
}

fn lift_at(r: &Rig, at: slint::LogicalPosition) {
    point(r, at);
    r.window()
        .dispatch_event(slint::platform::WindowEvent::PointerPressed {
            position: at,
            button: slint::platform::PointerEventButton::Left,
        });
    point(r, slint::LogicalPosition::new(at.x + 12.0, at.y));
}

fn let_go(r: &Rig, position: slint::LogicalPosition) {
    r.window()
        .dispatch_event(slint::platform::WindowEvent::PointerReleased {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
    tick(100);
}

/// The card whose lower edge the drop line lies on.
fn card_at_the_line(r: &Rig) -> Option<String> {
    let line = ElementHandle::find_by_element_id(&r.ui, "PanelWindow::drop-line").next()?;
    let y = line.absolute_position().y + line.size().height / 2.0;
    ElementQuery::from_root(&r.ui)
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_label().is_some_and(|l| l.starts_with("Card ")))
        .find(|e| (e.absolute_position().y + e.size().height - y).abs() < 7.0)
        .and_then(|e| e.accessible_label())
        .map(|l| l.chars().take(7).collect())
}

fn list_foot(r: &Rig) -> f32 {
    let list = ElementHandle::find_by_element_id(&r.ui, "PanelWindow::list")
        .next()
        .expect("the list");
    list.absolute_position().y + list.size().height
}

/// The lowest card that is on screen from edge to edge.
fn lowest_card(r: &Rig) -> ElementHandle {
    let foot = list_foot(r);
    ElementQuery::from_root(&r.ui)
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .filter(|e| {
            e.accessible_label().is_some_and(|l| l.starts_with("Card "))
                && e.absolute_position().y + e.size().height <= foot
        })
        .max_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y))
        .expect("cards")
}

#[test]
fn the_panels_drop_line_shows_where_a_card_lands_while_the_list_scrolls() {
    on_ui_thread(|| {
        for ticks in [20, 47, 90] {
            let r = rig_with_cards(40);
            let hold = {
                let foot = list_foot(&r);
                slint::LogicalPosition::new(centre(&card(&r, "Card 02")).x, foot - 20.0)
            };
            let lowest = lowest_card(&r).accessible_label().unwrap().to_string();
            lift_at(&r, centre(&card(&r, "Card 02")));
            point(&r, hold);
            for _ in 0..ticks {
                tick(16);
            }
            // The row under the pointer is cut off by the edge now and then, and its line with it.
            let above = (0..12)
                .find_map(|_| {
                    let above = card_at_the_line(&r);
                    if above.is_none() {
                        tick(16);
                    }
                    above
                })
                .expect("a drop line at a card");
            assert!(above > lowest, "the list scrolled: {above}, {lowest}");
            let_go(&r, hold);
            let titles = r.titles();
            let landed = titles.iter().position(|t| t == "Card 02").unwrap();
            assert_eq!(titles[landed - 1], above, "after {ticks} ticks: {titles:?}");
        }
    });
}

#[test]
fn escape_ends_a_drag_in_the_panel_and_leaves_the_panel_open() {
    on_ui_thread(|| {
        let r = rig_with_cards(5);
        let before = r.titles();
        let onto = centre(&card(&r, "Card 04"));
        lift_at(&r, centre(&card(&r, "Card 01")));
        point(&r, onto);
        press(r.window(), &key(Key::Escape));
        tick(16);
        assert_eq!(card_at_the_line(&r), None);
        let_go(&r, onto);
        assert_eq!(r.titles(), before);
        assert!(
            !r.effects.borrow().contains(&Effect::HidePanel),
            "still open"
        );
    });
}

#[test]
fn a_drop_below_the_panels_last_card_puts_it_at_the_end() {
    on_ui_thread(|| {
        let r = rig_with_cards(3);
        r.window().set_size(slint::LogicalSize::new(320.0, 760.0));
        tick(16);
        let last = card(&r, "Card 03");
        let foot = last.absolute_position().y + last.size().height;
        for down in [30.0, 110.0] {
            let first = r.titles()[0].clone();
            let below = slint::LogicalPosition::new(centre(&last).x, foot + down);
            lift_at(&r, centre(&card(&r, &first)));
            point(&r, below);
            assert_eq!(card_at_the_line(&r).as_ref(), r.titles().last(), "{down}");
            let_go(&r, below);
            assert_eq!(r.titles().last(), Some(&first), "{down}");
        }
    });
}

/// A toast lies over the lowest cards: a drag onto them and a drag from them both work.
#[test]
fn a_message_over_the_lowest_cards_does_not_take_a_drag() {
    on_ui_thread(|| {
        let toasted = || {
            let r = rig_with_cards(40);
            r.ui.set_toast_text("Moved to position 3 of 40".into());
            tick(400);
            let toast = ElementHandle::find_by_element_type_name(&r.ui, "Toast")
                .next()
                .expect("a toast");
            let y = toast.absolute_position().y + 4.0;
            let low = ElementQuery::from_root(&r.ui)
                .match_accessible_role(AccessibleRole::ListItem)
                .find_all()
                .into_iter()
                .filter(|e| e.accessible_label().is_some_and(|l| l.starts_with("Card ")))
                .find(|e| {
                    let top = e.absolute_position().y;
                    top < y && y < top + e.size().height
                })
                .expect("a card under the toast");
            let at = slint::LogicalPosition::new(centre(&low).x, y);
            let title: String = low.accessible_label().unwrap().chars().take(7).collect();
            (r, at, title)
        };
        // Onto the card below it.
        let (r, at, low) = toasted();
        lift_at(&r, centre(&card(&r, "Card 02")));
        point(&r, slint::LogicalPosition::new(at.x, 300.0));
        point(&r, at);
        let_go(&r, at);
        let titles = r.titles();
        let landed = titles.iter().position(|t| t == "Card 02").unwrap();
        assert_eq!(titles[landed - 1], low, "{titles:?}");

        // From it.
        let (r, at, _) = toasted();
        lift_at(&r, at);
        let onto = centre(&card(&r, "Card 02"));
        point(&r, onto);
        let_go(&r, onto);
        assert_eq!(r.titles()[1], low, "{:?}", r.titles());

        // A click on the message is not a click on the card.
        let (r, at, _) = toasted();
        point(&r, at);
        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                position: at,
                button: slint::platform::PointerEventButton::Left,
            });
        let_go(&r, at);
        assert!(!r.ctl.borrow().paste_pending());
        assert_eq!(r.ui.get_toast_text(), "Moved to position 3 of 40");
    });
}

/// Drags "Card 02" to the lower edge until the list has no such row on screen any more.
fn lift_and_scroll_away(r: &Rig) {
    let from = centre(&card(r, "Card 02"));
    lift_at(r, from);
    point(r, slint::LogicalPosition::new(from.x, list_foot(r) - 8.0));
    for _ in 0..90 {
        tick(16);
    }
    assert!(r.ui.get_drag_live());
}

#[test]
fn a_drag_over_a_tab_leaves_the_list_at_rest_and_the_tab_takes_it() {
    on_ui_thread(|| {
        let r = rig_with_cards(40);
        lift_and_scroll_away(&r);
        // A list whose tab is in view; Symbols and Colours, which stay at the left, take no card.
        let tab = ElementQuery::from_root(&r.ui)
            .match_accessible_role(AccessibleRole::Tab)
            .find_all()
            .into_iter()
            .find(|t| t.accessible_label().is_some_and(|l| l.starts_with("Code")))
            .expect("the tab of another list");
        point(&r, centre(&tab));
        for _ in 0..20 {
            tick(16);
            assert!(!r.ui.get_drag_live(), "the list has it no more");
        }
        assert_eq!(card_at_the_line(&r), None);
        let_go(&r, centre(&tab));
        assert!(!r.titles().contains(&"Card 02".to_string()));
        assert!(!r.ui.get_drag_on());
    });
}

#[test]
fn a_message_is_back_once_the_drag_of_a_row_that_scrolled_away_is_over() {
    on_ui_thread(|| {
        let r = rig_with_cards(40);
        r.ui.set_toast_text("Moved to position 3 of 40".into());
        tick(400);
        let toasts = || ElementHandle::find_by_element_type_name(&r.ui, "Toast").count();
        assert_eq!(toasts(), 1);
        lift_and_scroll_away(&r);
        assert_eq!(toasts(), 0, "out of the way");
        let away = slint::LogicalPosition::new(centre(&lowest_card(&r)).x, 3.0);
        point(&r, away);
        let_go(&r, away);
        assert_eq!(toasts(), 1);
        point(&r, slint::LogicalPosition::new(away.x, away.y + 2.0));
        assert!(!r.ui.get_drag_on(), "Esc closes the Panel again");
        assert_eq!(r.ui.get_toast_text(), "Moved to position 3 of 40");
    });
}
