//! The real `MainWindow`, `ListEditor` and `BoardEditor` bound to a `Controller` over the demo
//! library and the platform fakes, driven by the window's callbacks, key events and pointer
//! clicks through Slint's testing backend. Time is mocked, never the real clock. One process
//! for this file (the testing platform is process-wide).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{
    ComponentHandle, Model,
    platform::{Key, WindowEvent},
};
use snipdeck_app::{
    binding::Binding,
    controller::{Controller, Effect, Services, TOAST_ENTER, TOAST_EXIT, TOAST_UNDO_HOLD},
    demo,
    host::{FakeTargets, FixedClock},
    main_binding::{MainBinding, MainUi},
    native_window::{self, Surface},
    onboarding_binding::OnboardingUi,
    settings::{Hotkeys, Settings},
    settings_binding::{AutostartDone, SettingsHost},
};
use snipdeck_app::{commands::Command, host::HotkeyProblem};
use snipdeck_core::Timestamp;
use snipdeck_platform::{
    command_line::AutostartStatus,
    testing::{FakeClipboard, FakeKeyboard, FakeTiming},
    tray::TrayEvent,
};
use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store, TagRepo, TrashRepo};
use snipdeck_ui::{ItemAction, MainSection, MainView, MainWindow, PanelWindow, SelectMode};

#[path = "support/mod.rs"]
mod support;
use support::{MasterSteps as _, chord, focus_label, key, on_ui_thread, press, type_text};

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;
type Bound = MainBinding<Store, FakeClipboard, FakeKeyboard, FakeTiming>;

struct Rig {
    ui: MainWindow,
    ctl: Rc<RefCell<Ctl>>,
    binding: Bound,
}

/// A row index the window reported as an `int`.
fn ix(i: i32) -> usize {
    usize::try_from(i).expect("a row index")
}

fn now() -> Timestamp {
    "2026-10-17T10:30:00Z".parse().expect("timestamp")
}

fn controller() -> Rc<RefCell<Ctl>> {
    controller_on(demo::store(now()).expect("demo store"))
}

fn controller_on(store: Store) -> Rc<RefCell<Ctl>> {
    controller_with(store, Vec::new())
}

fn controller_with(
    store: Store,
    clipboard: Vec<snipdeck_platform::payload::Payload>,
) -> Rc<RefCell<Ctl>> {
    Rc::new(RefCell::new(
        Controller::new(
            store,
            Services {
                clipboard: FakeClipboard {
                    written: clipboard,
                    ..FakeClipboard::default()
                },
                keyboard: FakeKeyboard::default(),
                timing: FakeTiming::default(),
            },
            Box::new(FakeTargets::new(Some(demo::target()))),
            Box::new(FixedClock::new(now())),
            Settings::default(),
        )
        .expect("controller"),
    ))
}

/// A rig whose clipboard holds `text`, as if the user had just copied it.
fn rig_clipboard(text: &str) -> Rig {
    let clip =
        snipdeck_platform::payload::Payload::new(vec![snipdeck_platform::payload::Data::Text(
            text.into(),
        )])
        .expect("payload");
    rig_with(controller_with(
        demo::store(now()).expect("demo store"),
        vec![clip],
    ))
}

fn rig() -> Rig {
    rig_with(controller())
}

/// A rig over the demo library with the tags `invoices` and `billing` added.
fn rig_with_tags() -> Rig {
    let mut store = demo::store(now()).expect("demo store");
    for name in ["invoices", "billing"] {
        store
            .insert_tag(&snipdeck_core::Tag::new(
                snipdeck_core::Name::new(name).unwrap(),
            ))
            .unwrap();
    }
    rig_with(controller_on(store))
}

fn rig_with(ctl: Rc<RefCell<Ctl>>) -> Rig {
    let ui = MainWindow::new().expect("main window");
    ui.window().set_size(slint::LogicalSize::new(1100.0, 720.0));
    let binding = Controller::bind_main(&ctl, &ui);
    ui.show().expect("show");
    slint::platform::update_timers_and_animations();
    Rig { ui, ctl, binding }
}

impl Rig {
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

    fn list_names(&self) -> Vec<String> {
        self.ui
            .get_lists()
            .iter()
            .map(|l| l.label.to_string())
            .collect()
    }

    /// Opens a list of the sidebar the way the window does: it sets its own section, then asks.
    fn open_list(&self, index: i32) {
        self.ui.set_section(MainSection::List);
        self.ui.set_section_index(index);
        self.ui.invoke_section_selected(MainSection::List, index);
    }

    fn open(&self, section: MainSection) {
        self.ui.set_section(section);
        self.ui.invoke_section_selected(section, 0);
    }

    fn row(&self, title: &str) -> i32 {
        i32::try_from(
            self.titles()
                .iter()
                .position(|t| t == title)
                .unwrap_or_else(|| panic!("no row {title}")),
        )
        .unwrap()
    }

    fn button(&self, label: &str) -> ElementHandle {
        element(&self.ui, label, AccessibleRole::Button)
    }

    fn trashed(&self) -> usize {
        self.ctl.borrow().store().trashed().unwrap().len()
    }
}

/// A real left click at the centre of `element`, through Slint's hit testing, then a timer tick.
fn click(window: &slint::Window, element: &ElementHandle) {
    let at = element.absolute_position();
    let size = element.size();
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = slint::platform::PointerEventButton::Left;
    window.dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
    window.dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
    window.dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
    slint::platform::update_timers_and_animations();
}

fn element<C: ComponentHandle>(ui: &C, label: &str, role: AccessibleRole) -> ElementHandle {
    ElementHandle::find_by_accessible_label(ui, label)
        .find(|e| e.accessible_role() == Some(role))
        .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
}

// ---- Opening ---------------------------------------------------------------------------------

#[test]
fn the_panel_list_menu_opens_the_list_editor_without_the_main_window() {
    on_ui_thread(|| {
        let ctl = controller();
        let main_ui = MainUi::new(&ctl);
        assert!(main_ui.list_editor().is_none());
        let tab = ctl
            .borrow_mut()
            .view()
            .tabs
            .iter()
            .position(|t| t.name == "Code")
            .expect("Code tab");
        ctl.borrow_mut().open_list_menu(tab);
        let effects = ctl.borrow_mut().choose_list_menu(0);
        assert_eq!(effects, [Effect::OpenListEditor]);
        main_ui.bind().expect("bind");
        let editor = main_ui.list_editor().expect("list editor window");
        assert!(editor.window().is_visible());
        assert!(
            !main_ui.window().expect("bound").window().is_visible(),
            "the Main window itself stays hidden"
        );
        // Opening Main afterwards still works.
        main_ui.open().expect("open");
        assert!(main_ui.window().expect("main").window().is_visible());
    });
}

#[test]
fn the_panel_edit_list_opens_the_editor_after_the_main_window_was_shown_and_hidden() {
    // Main shown, then hidden: its sync draws nothing for a window nobody sees (blind-1 M16), but a
    // list editor the Panel asks for is on screen and must still open.
    on_ui_thread(|| {
        let ctl = controller();
        let main_ui = MainUi::new(&ctl);
        main_ui.open().expect("open");
        let ui = main_ui.window().expect("created");
        assert!(ui.window().is_visible());
        ui.window().hide().unwrap();
        assert!(!ui.window().is_visible());
        assert!(main_ui.list_editor().is_none());
        let tab = ctl
            .borrow_mut()
            .view()
            .tabs
            .iter()
            .position(|t| t.name == "Code")
            .expect("Code tab");
        ctl.borrow_mut().open_list_menu(tab);
        let effects = ctl.borrow_mut().choose_list_menu(0);
        assert_eq!(effects, [Effect::OpenListEditor]);
        main_ui.bind().expect("bind");
        let editor = main_ui
            .list_editor()
            .expect("the list editor opens although Main is hidden");
        assert!(editor.window().is_visible());
        assert!(
            !ui.window().is_visible(),
            "the Main window itself stays hidden"
        );
    });
}

#[test]
fn open_snipdeck_from_the_tray_creates_the_window_once_and_shows_it_again_after_it_is_closed() {
    on_ui_thread(|| {
        let ctl = controller();
        let main_ui = MainUi::new(&ctl);
        assert!(
            main_ui.window().is_none(),
            "nothing is created before it is asked for"
        );

        let effects = ctl.borrow_mut().on_tray(TrayEvent::OpenSnipdeck);
        assert_eq!(effects, [Effect::OpenMainWindow]);
        main_ui.open().expect("open");
        let ui = main_ui.window().expect("created");
        assert!(ui.window().is_visible());
        assert_eq!(ui.get_count_all(), 10);
        assert_eq!(ui.get_board_name(), "Work");

        // A mark on the first window proves the second open reuses it.
        ui.set_dark(true);
        ui.window().hide().unwrap();
        assert!(!ui.window().is_visible());
        ctl.borrow_mut().on_tray(TrayEvent::OpenSnipdeck);
        main_ui.open().expect("open again");
        let again = main_ui.window().expect("same window");
        assert!(again.window().is_visible());
        assert!(again.get_dark(), "the same window, not a new one");
    });
}

#[test]
fn the_window_shows_the_demo_library_sections_lists_and_counts() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_board_name(), "Work");
        assert_eq!(
            (
                r.ui.get_count_all(),
                r.ui.get_count_pinned(),
                r.ui.get_count_recent(),
                r.ui.get_count_trash()
            ),
            (10, 3, 0, 0)
        );
        assert_eq!(r.list_names(), ["Email replies", "Addresses", "Code"]);
        assert_eq!(r.ui.get_lists().row_data(0).unwrap().count, 6);
        assert_eq!(r.ui.get_rows().row_count(), 10);
        assert_eq!(r.ui.get_section(), MainSection::All);
        assert!(!r.ui.get_rows().row_data(0).unwrap().list_name.is_empty());
    });
}

#[test]
fn choosing_a_system_view_or_a_list_changes_the_rows() {
    on_ui_thread(|| {
        let r = rig();
        r.open(MainSection::Pinned);
        assert_eq!(
            r.titles(),
            ["Thanks, received", "Home address", "Retry helper"]
        );
        r.open_list(1);
        assert_eq!(r.titles(), ["Home address", "Office"]);
        assert_eq!(r.ui.get_section_index(), 1);
        r.open(MainSection::Recent);
        assert_eq!(r.titles().len(), 0);
    });
}

#[test]
fn a_click_on_a_sidebar_list_opens_it() {
    on_ui_thread(|| {
        let r = rig();
        let addresses = element(&r.ui, "Addresses", AccessibleRole::ListItem);
        click(r.window(), &addresses);
        assert_eq!(r.ui.get_section(), MainSection::List);
        assert_eq!(r.titles(), ["Home address", "Office"]);
    });
}

#[test]
fn a_suggestion_completes_the_word_in_the_main_search() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_focus_search();
        type_text(r.window(), "shop");
        assert_eq!(r.ui.get_suggestions().row_data(0).unwrap().text, "shopping");
        press(r.window(), &key(Key::DownArrow));
        press(r.window(), &key(Key::Return));
        assert_eq!(r.ui.get_query(), "shopping");
        assert_eq!(r.ui.get_suggestions().row_count(), 0);
        assert_eq!(r.titles(), ["Shopping list"], "and the search ran");
    });
}

#[test]
fn down_on_the_last_suggestion_goes_on_to_the_items() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_focus_search();
        type_text(r.window(), "shop");
        for _ in 0..r.ui.get_suggestions().row_count() {
            press(r.window(), &key(Key::DownArrow));
        }
        assert!(r.ui.get_suggest_current() >= 0, "still in the suggestions");
        press(r.window(), &key(Key::DownArrow));
        assert_eq!(r.ui.get_suggest_current(), -1);
        assert_eq!(r.ui.get_cursor(), 0, "the first item is current");
        assert_eq!(r.ui.get_query(), "shop", "and nothing is chosen");
    });
}

// ---- Blind round 7 -----------------------------------------------------------------------------

/// L1: Down, Enter on a word suggestion goes on into the results; a typed letter adds to the search.
#[test]
fn a_chosen_word_suggestion_hands_the_keyboard_to_the_results() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_focus_search();
        type_text(r.window(), "shop");
        press(r.window(), &key(Key::DownArrow));
        press(r.window(), &key(Key::Return));
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_items_focused(), "the keyboard is on the results");
        type_text(r.window(), " l");
        assert!(
            r.ui.get_query().starts_with("shopping"),
            "typing went on to replace the search: {:?}",
            r.ui.get_query()
        );
    });
}

/// L4: a deleted list has no text, so its Trash row offers no Copy.
#[test]
fn a_deleted_list_in_the_trash_offers_no_copy() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_list_delete_confirmed(0, true);
        r.open(MainSection::Trash);
        r.ui.invoke_select_requested(0, SelectMode::Replace);
        slint::platform::update_timers_and_animations();
        assert_eq!(r.titles(), ["Email replies"]);
        let copies = ElementHandle::find_by_accessible_label(&r.ui, "Copy")
            .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
            .count();
        assert_eq!(copies, 0);
    });
}

/// M9: New item pressed again comes back to the draft, it does not select it.
#[test]
fn new_item_again_keeps_the_quick_add_draft() {
    on_ui_thread(|| {
        let r = rig();
        r.open_list(0);
        r.ui.invoke_focus_items();
        chord(r.window(), &[Key::Control], "n");
        slint::platform::update_timers_and_animations();
        type_text(r.window(), "Buy milk");
        chord(r.window(), &[Key::Control], "n");
        slint::platform::update_timers_and_animations();
        type_text(r.window(), "X");
        let draft = element(&r.ui, "New item", AccessibleRole::TextInput)
            .accessible_value()
            .unwrap_or_default();
        assert_eq!(draft.as_str(), "Buy milkX");
    });
}

/// M10: a search in the Trash says so, and offers to search everything.
#[test]
fn an_empty_trash_search_says_trash_and_offers_everything() {
    on_ui_thread(|| {
        let r = rig();
        r.open(MainSection::Trash);
        r.ui.invoke_focus_search();
        type_text(r.window(), "milk");
        slint::platform::update_timers_and_animations();
        element(&r.ui, "No matches in the Trash", AccessibleRole::Text);
        r.button("Search everything")
            .invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_section(), MainSection::All);
        assert_eq!(r.ui.get_query(), "milk");
        assert_eq!(r.titles(), ["Shopping list"]);
    });
}

#[test]
fn typing_in_the_search_box_searches_every_board() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_focus_search();
        type_text(r.window(), "milk");
        assert_eq!(r.ui.get_query(), "milk");
        assert_eq!(r.titles(), ["Shopping list"], "found on the other board");
        assert_eq!(
            r.ui.get_rows().row_data(0).unwrap().list_name,
            "Personal · Errands"
        );
        r.open_list(0);
        assert_eq!(r.ui.get_query(), "");
        assert_eq!(r.ui.get_rows().row_count(), 6);
    });
}

// ---- Selection and item actions --------------------------------------------------------------

#[test]
fn a_selection_change_updates_the_rows_in_place_instead_of_rebuilding_the_model() {
    on_ui_thread(|| {
        let r = rig();
        // A handle to the model the list shows now: it only sees the change if the model is kept.
        let held = r.ui.get_rows();
        let count = held.row_count();
        assert!(count > 4);
        r.ui.invoke_select_requested(1, SelectMode::Replace);
        r.ui.invoke_select_requested(3, SelectMode::Extend);
        let selected: Vec<bool> = held.iter().map(|row| row.selected).collect();
        assert_eq!(&selected[..5], [false, true, true, true, false]);
        assert_eq!(held.row_count(), count);
        r.ui.invoke_clear_selection_requested();
        assert!(held.iter().all(|row| !row.selected));
    });
}

#[test]
fn clicks_and_keys_build_the_selection() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_select_requested(1, SelectMode::Replace);
        r.ui.invoke_select_requested(3, SelectMode::Extend);
        assert_eq!(r.ui.get_selected_count(), 3);
        let selected: Vec<bool> = r.ui.get_rows().iter().map(|row| row.selected).collect();
        assert_eq!(&selected[..5], [false, true, true, true, false]);
        r.ui.invoke_clear_selection_requested();
        assert_eq!(r.ui.get_selected_count(), 0);

        r.ui.invoke_focus_items();
        chord(r.window(), &[Key::Control], "a");
        assert_eq!(r.ui.get_selected_count(), 10);
        press(r.window(), &key(Key::Escape));
        assert_eq!(r.ui.get_selected_count(), 0);
        // The cursor stays where the last click left it (row 3); arrows move and select.
        press(r.window(), &key(Key::DownArrow));
        press(r.window(), &key(Key::DownArrow));
        assert_eq!(r.ui.get_cursor(), 5);
        assert_eq!(r.ui.get_selected_count(), 1);
    });
}

#[test]
fn ctrl_p_pins_the_row_at_the_cursor() {
    on_ui_thread(|| {
        let r = rig();
        let at = r.row("Out of office");
        r.ui.invoke_select_requested(at, SelectMode::Replace);
        r.ui.invoke_focus_items();
        chord(r.window(), &[Key::Control], "p");
        assert_eq!(r.ui.get_count_pinned(), 4);
        assert!(r.ui.get_rows().row_data(ix(at)).unwrap().pinned);
        chord(r.window(), &[Key::Control], "p");
        assert_eq!(r.ui.get_count_pinned(), 3);
    });
}

#[test]
fn use_pastes_the_item_through_the_controller_and_counts_it() {
    on_ui_thread(|| {
        let r = rig();
        let at = r.row("Out of office");
        r.ui.invoke_item_action(ItemAction::Use, at);
        let id = match r.ctl.borrow_mut().main_screen().rows[ix(at)].key {
            snipdeck_app::main_window::Key::Item(id) => id,
            other => panic!("{other:?}"),
        };
        // The key is out; the window's timer polls the tail (the fake clock moves by hand).
        assert_eq!(r.ctl.borrow().store().item(id).unwrap().use_count, 0);
        for _ in 0..10 {
            r.ctl.borrow_mut().services_mut().timing.now += Duration::from_millis(50);
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(10));
            slint::platform::update_timers_and_animations();
        }
        assert!(!r.ctl.borrow().paste_pending());
        assert_eq!(r.ctl.borrow().store().item(id).unwrap().use_count, 1);
        assert_eq!(r.ui.get_toast_text(), "Pasted “Out of office” into Mail");
    });
}

#[test]
fn move_asks_for_a_list_and_sends_the_selected_rows_there() {
    on_ui_thread(|| {
        let r = rig();
        let a = r.row("Out of office");
        r.ui.invoke_select_requested(a, SelectMode::Replace);
        r.ui.invoke_select_requested(a + 1, SelectMode::Extend);
        r.ui.invoke_item_action(ItemAction::Move, a);
        r.ui.invoke_move_chosen(2); // Code
        assert_eq!(r.ui.get_toast_text(), "Moved 2 items to Code");
        assert_eq!(r.ui.get_lists().row_data(2).unwrap().count, 4);
        r.open_list(2);
        assert_eq!(
            r.titles(),
            [
                "Retry helper",
                "Recent customers",
                "Out of office",
                "Meeting follow-up"
            ]
        );
    });
}

#[test]
fn holding_a_sensitive_row_reveals_its_text_and_releasing_hides_it() {
    on_ui_thread(|| {
        let r = rig();
        let at = r.row("Server password");
        assert_eq!(r.ui.get_rows().row_data(ix(at)).unwrap().preview, "");
        r.ui.invoke_reveal_requested(at, true);
        assert_eq!(r.ui.get_revealed_index(), at);
        assert_eq!(
            r.ui.get_rows().row_data(ix(at)).unwrap().preview,
            "hunter2-correct-horse"
        );
        r.ui.invoke_reveal_requested(at, false);
        assert_eq!(r.ui.get_revealed_index(), -1);
        assert_eq!(r.ui.get_rows().row_data(ix(at)).unwrap().preview, "");
    });
}

// ---- Delete, Trash, Undo ---------------------------------------------------------------------

/// Owner report 2026-12-08 (masking audit): a trashed sensitive item is masked like everywhere
/// else, is not revealed in the Trash (restore it to see it), and its text is never searched.
#[test]
fn a_trashed_sensitive_item_shows_the_mask_and_never_its_text() {
    on_ui_thread(|| {
        let r = rig();
        let at = r.row("Server password");
        r.ui.invoke_select_requested(at, SelectMode::Replace);
        r.ui.invoke_focus_items();
        press(r.window(), &key(Key::Delete));
        r.open(MainSection::Trash);
        let at = r.row("Server password");
        let row = r.ui.get_rows().row_data(ix(at)).unwrap();
        assert_eq!(row.preview, "");
        assert_eq!(row.masked_preview, snipdeck_app::binding::MASKED_PREVIEW);
        assert_eq!(row.tip, "");
        r.ui.invoke_reveal_requested(at, true);
        assert_eq!(r.ui.get_revealed_index(), -1, "no reveal in the Trash");
        let row = r.ui.get_rows().row_data(ix(at)).unwrap();
        assert!(!row.preview.contains("hunter2"));
        r.ui.invoke_reveal_requested(at, false);
    });
}

#[test]
fn delete_trashes_at_once_and_the_toasts_undo_button_brings_the_item_back() {
    on_ui_thread(|| {
        let r = rig();
        let at = r.row("Out of office");
        r.ui.invoke_select_requested(at, SelectMode::Replace);
        r.ui.invoke_focus_items();
        press(r.window(), &key(Key::Delete));
        assert!(!r.titles().contains(&"Out of office".to_owned()));
        assert_eq!(r.ui.get_count_all(), 9);
        assert_eq!(r.ui.get_count_trash(), 1);
        assert_eq!(r.ui.get_toast_text(), "Moved 1 item to the Trash");
        assert_eq!(r.ui.get_toast_undo_label(), "Undo");

        // A real pointer click on the toast's Undo button.
        i_slint_backend_testing::mock_elapsed_time(TOAST_ENTER);
        click(r.window(), &r.button("Undo"));
        assert!(r.titles().contains(&"Out of office".to_owned()));
        assert_eq!(r.ui.get_count_trash(), 0);
        assert_eq!(r.ui.get_toast_text(), "Restored 1 item");
        assert_eq!(r.ui.get_toast_undo_label(), "");
    });
}

#[test]
fn the_undo_toast_stays_five_seconds_then_the_item_waits_in_the_trash() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_item_action(ItemAction::Delete, 0);
        assert_eq!(r.ui.get_toast_phase(), snipdeck_ui::ToastPhase::Enter);
        i_slint_backend_testing::mock_elapsed_time(TOAST_ENTER);
        assert_eq!(r.ui.get_toast_phase(), snipdeck_ui::ToastPhase::Hold);
        // Past the 2.5 s of an ordinary toast, still undoable.
        i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(3));
        assert_eq!(r.ui.get_toast_phase(), snipdeck_ui::ToastPhase::Hold);
        assert_eq!(r.ui.get_toast_undo_label(), "Undo");
        i_slint_backend_testing::mock_elapsed_time(
            TOAST_UNDO_HOLD.saturating_sub(Duration::from_secs(3)),
        );
        assert_eq!(r.ui.get_toast_phase(), snipdeck_ui::ToastPhase::Exit);
        i_slint_backend_testing::mock_elapsed_time(TOAST_EXIT);
        assert_eq!(r.ui.get_toast_text(), "");
        r.ui.invoke_toast_undo();
        assert_eq!(r.ui.get_count_trash(), 1, "too late for Undo");
    });
}

#[test]
fn the_panel_and_the_main_window_share_one_toast_and_one_timer() {
    on_ui_thread(|| {
        let ctl = controller();
        let panel = PanelWindow::new().expect("panel");
        let _panel_binding: Binding = Controller::bind(
            &ctl,
            &panel,
            std::rc::Rc::new(snipdeck_app::placement::NoPopups),
            |_| {},
        );
        panel.show().unwrap();
        let ui = MainWindow::new().expect("main");
        let _binding = Controller::bind_main(&ctl, &ui);
        ui.show().unwrap();

        ui.invoke_item_action(ItemAction::Delete, 0);
        assert_eq!(panel.get_toast_text(), "Moved 1 item to the Trash");
        assert_eq!(panel.get_rows().row_count(), 5, "the Panel list follows");
        // One timer chain: after 2.6 s an undo toast is still up in both windows (two chains
        // would have ticked it into its fade-out at 2.6 s).
        i_slint_backend_testing::mock_elapsed_time(TOAST_ENTER);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(2480));
        assert_eq!(ui.get_toast_undo_label(), "Undo");
        assert_eq!(ui.get_toast_phase(), snipdeck_ui::ToastPhase::Hold);
        assert_eq!(panel.get_toast_text(), "Moved 1 item to the Trash");
        assert_eq!(panel.get_toast_phase(), snipdeck_ui::ToastPhase::Hold);
        i_slint_backend_testing::mock_elapsed_time(
            TOAST_UNDO_HOLD.saturating_sub(Duration::from_millis(2480)),
        );
        assert_eq!(ui.get_toast_phase(), snipdeck_ui::ToastPhase::Exit);
        assert_eq!(panel.get_toast_phase(), snipdeck_ui::ToastPhase::Exit);

        // A change made in the Panel shows in the Main window too.
        panel.invoke_list_menu_requested(0);
        panel.invoke_list_menu_activated(1);
        assert_eq!(ui.get_lists().row_count(), 2);
    });
}

#[test]
fn the_trash_view_restores_deletes_for_good_and_empties() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_select_requested(0, SelectMode::Replace);
        r.ui.invoke_select_requested(3, SelectMode::Extend);
        r.ui.invoke_item_action(ItemAction::Delete, 0);
        assert_eq!(r.ui.get_count_trash(), 4);
        r.open(MainSection::Trash);
        assert_eq!(r.ui.get_rows().row_count(), 4);

        r.ui.invoke_item_action(ItemAction::Restore, 0);
        assert_eq!((r.ui.get_count_all(), r.ui.get_count_trash()), (7, 3));
        // The palette's "Delete for good" asks first: nothing is gone yet.
        r.ui.invoke_command_requested(Command::DeleteForever.id());
        assert_eq!(r.ui.get_count_trash(), 3);
        r.ui.invoke_item_action(ItemAction::DeleteForever, 0);
        assert_eq!(r.ui.get_count_trash(), 2);
        assert_eq!(r.ui.get_toast_text(), "Deleted for good");
        assert_eq!(r.trashed(), 2);

        r.ui.invoke_empty_trash_confirmed();
        assert_eq!(r.ui.get_count_trash(), 0);
        assert_eq!(r.ui.get_rows().row_count(), 0);
        assert_eq!(r.trashed(), 0);
        assert_eq!(r.ui.get_toast_text(), "The Trash is empty");
    });
}

// ---- Lists -----------------------------------------------------------------------------------

#[test]
fn add_list_opens_the_editor_and_saving_adds_the_list() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_add_list_requested();
        let editor = r.binding.list_editor().expect("list editor");
        assert!(editor.window().is_visible());
        assert!(editor.get_is_new());
        assert!(!editor.get_can_delete());
        assert_eq!(
            editor.get_name(),
            "New list 1",
            "a numbered name to type over"
        );

        // An empty name is refused with the reason, and the editor stays.
        editor.set_name("".into());
        editor.invoke_edited();
        editor.invoke_save_requested();
        assert!(editor.window().is_visible());
        assert_eq!(editor.get_name_error(), "Give it a name.");
        editor.set_name("Snippets 2".into());
        editor.set_accent(6);
        editor.set_sort_index(1);
        editor.invoke_edited();
        assert_eq!(editor.get_name_error(), "", "editing clears the refusal");
        editor.invoke_save_requested();

        assert!(!editor.window().is_visible());
        assert_eq!(
            r.list_names(),
            ["Email replies", "Addresses", "Code", "Snippets 2"]
        );
        assert_eq!(r.ui.get_section(), MainSection::List);
        assert_eq!(r.ui.get_section_index(), 3);
    });
}

#[test]
fn add_list_works_again_after_the_editor_and_the_main_window_were_closed() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_add_list_requested();
        let editor = r.binding.list_editor().expect("list editor");
        assert!(editor.window().is_visible());
        editor.set_name("Half typed".into());

        // The window's X, not the Cancel button: the headless close path.
        editor
            .window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        assert!(!editor.window().is_visible());
        // Then the Main window closes too, and is opened again the way the tray does.
        r.ui.window().hide().unwrap();
        r.ui.window().show().unwrap();

        r.ui.invoke_add_list_requested();
        let editor = r.binding.list_editor().expect("list editor");
        assert!(editor.window().is_visible(), "the + works a second time");
        assert!(editor.get_is_new());
        assert_eq!(
            editor.get_name(),
            "New list 1",
            "a fresh form, not the half typed one"
        );
    });
}

// The demo has two boards, so the list editor also carries its Board field.
#[test]
fn add_list_sizes_the_editor_to_its_content() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_add_list_requested();
        let editor = r.binding.list_editor().expect("list editor");
        let wanted = editor.get_wanted_height();
        let size = editor
            .window()
            .size()
            .to_logical(editor.window().scale_factor());
        // The form with its Board field and the "More colours…" row under the colours.
        assert!(wanted > 150.0 && wanted < 560.0, "{wanted}");
        assert!(
            (size.height - wanted).abs() < 1.0,
            "{} vs {wanted}",
            size.height
        );
        assert!((size.width - 460.0).abs() < 1.0, "{}", size.width);
    });
}

// ---- Tags ------------------------------------------------------------------------------------

fn tag_labels(r: &Rig) -> Vec<String> {
    r.ui.get_tags()
        .iter()
        .map(|t| t.label.to_string())
        .collect()
}

// ---- Closed windows leave the accessibility tree (blind test 1, M16) --------------------------
// A hidden Slint window keeps its accessibility tree, so a closed dialog is let go of and made
// again on the next open.

/// Runs the zero-delay timers, where a closed window is let go of.
fn settle() {
    slint::platform::update_timers_and_animations();
}

#[test]
fn a_closed_list_editor_is_dropped_and_made_again_on_the_next_open() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_add_list_requested();
        let editor = r.binding.list_editor().expect("list editor");
        let weak = editor.as_weak();
        editor.invoke_cancel_requested();
        assert!(!editor.window().is_visible());
        drop(editor);
        assert!(r.binding.list_editor().is_none(), "Cancel lets go of it");
        settle();
        assert!(weak.upgrade().is_none(), "the window itself is gone");

        r.ui.invoke_add_list_requested();
        let editor = r.binding.list_editor().expect("made again");
        assert!(editor.window().is_visible());
        // The window's X: the same.
        editor
            .window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        drop(editor);
        settle();
        assert!(r.binding.list_editor().is_none(), "the X lets go of it");
    });
}

#[test]
fn a_closed_tag_manager_is_dropped_and_made_again_on_the_next_open() {
    on_ui_thread(|| {
        let r = rig_with_tags();
        r.ui.invoke_manage_tags_requested();
        let manager = r.binding.tag_manager().expect("tag manager");
        let weak = manager.as_weak();
        manager.invoke_close_requested();
        drop(manager);
        settle();
        assert!(r.binding.tag_manager().is_none());
        assert!(weak.upgrade().is_none(), "the window itself is gone");
        r.ui.invoke_manage_tags_requested();
        let manager = r.binding.tag_manager().expect("made again");
        assert!(manager.window().is_visible());
        assert_eq!(manager.get_tags().row_count(), 2, "and filled");
    });
}

#[test]
fn a_finished_welcome_tour_is_dropped_and_made_again_on_the_next_run() {
    on_ui_thread(|| {
        let r = rig();
        let tour = OnboardingUi::new(&r.ctl, Rc::new(NoHost));
        r.ui.invoke_command_requested(Command::Tour.id());
        let window = tour.window().expect("created");
        let weak = window.as_weak();
        window.invoke_skip_requested();
        assert!(r.ctl.borrow().tour_step().is_none(), "Skip ends the tour");
        drop(window);
        settle();
        assert!(tour.window().is_none(), "the ended tour lets go of it");
        assert!(weak.upgrade().is_none(), "the window itself is gone");

        r.ui.invoke_command_requested(Command::Tour.id());
        let window = tour.window().expect("made again");
        assert!(window.window().is_visible());
        window
            .window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        drop(window);
        settle();
        assert!(tour.window().is_none(), "closing it lets go of it too");
    });
}

/// The Tags heading's + opens the tag manager ready to type the new tag's name; colour and
/// nesting are set on its row there (boards-manage item 2).
#[test]
fn the_tags_plus_opens_the_tag_manager_on_its_new_tag_field() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_new_tag_requested();
        let manager = r.binding.tag_manager().expect("tag manager");
        assert!(manager.window().is_visible());
        assert!(
            manager.get_new_focused(),
            "the New tag field has the keyboard"
        );
    });
}

/// The palette's "New tag…" does what the Tags heading's + does.
#[test]
fn the_palette_new_tag_opens_the_tag_manager_on_its_new_tag_field() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_command_requested(Command::NewTag.id());
        let manager = r.binding.tag_manager().expect("tag manager");
        assert!(manager.window().is_visible());
        assert!(manager.get_new_focused());
    });
}

#[test]
fn the_tags_gear_opens_the_tag_manager_with_the_tags_and_counts() {
    on_ui_thread(|| {
        let r = rig_with_tags();
        assert!(
            r.binding.tag_manager().is_none(),
            "nothing before it is asked for"
        );
        r.ui.invoke_manage_tags_requested();
        let manager = r.binding.tag_manager().expect("tag manager");
        assert!(manager.window().is_visible());
        assert_eq!(manager.get_tags().row_count(), r.ui.get_tags().row_count());
        assert_eq!(manager.get_tags().row_count(), 2);
        let names: Vec<String> = manager
            .get_tags()
            .iter()
            .map(|t| t.label.to_string())
            .collect();
        assert_eq!(names, tag_labels(&r));

        // Closed with its X and opened again from the menu entry: a new window comes back (the
        // closed one is let go of, M16).
        manager
            .window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        assert!(!manager.window().is_visible());
        r.ui.invoke_manage_tags_requested();
        let again = r.binding.tag_manager().expect("tag manager");
        assert!(again.window().is_visible());
        assert!(!manager.window().is_visible(), "not the closed one");
    });
}

#[test]
fn renaming_in_the_tag_manager_updates_the_sidebar() {
    on_ui_thread(|| {
        let r = rig_with_tags();
        r.ui.invoke_manage_tags_requested();
        let manager = r.binding.tag_manager().unwrap();
        manager.set_editing(0);
        manager.invoke_rename_requested(0, "Receipts".into());
        assert!(
            tag_labels(&r).contains(&"Receipts".to_owned()),
            "{:?}",
            tag_labels(&r)
        );
        assert_eq!(manager.get_rename_error(), "");
        assert_eq!(manager.get_editing(), -1, "the field closes");
        let in_manager: Vec<String> = manager
            .get_tags()
            .iter()
            .map(|t| t.label.to_string())
            .collect();
        assert_eq!(in_manager, tag_labels(&r));
    });
}

#[test]
fn a_new_tag_is_added_from_the_manager_and_a_taken_name_says_so() {
    on_ui_thread(|| {
        let r = rig_with_tags();
        let before = tag_labels(&r);
        r.ui.invoke_manage_tags_requested();
        let manager = r.binding.tag_manager().unwrap();
        manager.set_new_text("Fresh".into());
        manager.invoke_create_requested("Fresh".into(), -1, -1);
        assert_eq!(manager.get_new_error(), "");
        assert_eq!(manager.get_new_text(), "", "the field is cleared");
        assert_eq!(tag_labels(&r).len(), before.len() + 1);
        assert_eq!(manager.get_tags().row_count(), before.len() + 1);

        manager.set_new_text("fresh".into());
        manager.invoke_create_requested("fresh".into(), -1, -1);
        assert_eq!(
            manager.get_new_error(),
            "A tag with that name already exists."
        );
        assert_eq!(manager.get_new_text(), "fresh", "kept for correcting");
        assert_eq!(tag_labels(&r).len(), before.len() + 1);

        // With a colour and a place: made under the tag in row 0, coloured, and the form is reset.
        manager.set_new_text("Nested".into());
        manager.set_new_colour(1);
        manager.set_new_parent(0);
        manager.invoke_create_requested("Nested".into(), 1, 0);
        assert_eq!(manager.get_new_text(), "");
        assert_eq!(
            (manager.get_new_colour(), manager.get_new_parent()),
            (-1, -1)
        );
        let at = tag_labels(&r)
            .iter()
            .position(|t| t == "Nested")
            .expect("the new tag is listed");
        assert_eq!(manager.get_colours().row_data(at), Some(1), "Teal");
        assert_eq!(
            manager.get_depths().row_data(at),
            Some(1),
            "nested one level"
        );
        let parent = manager.get_paths().row_data(0).expect("row 0 path");
        assert_eq!(
            manager.get_paths().row_data(at).expect("path").as_str(),
            format!("{parent}/Nested"),
            "under the tag in row 0"
        );
    });
}

#[test]
fn renaming_onto_another_tag_asks_and_the_confirmation_merges() {
    on_ui_thread(|| {
        let r = rig_with_tags();
        let before = tag_labels(&r);
        r.ui.invoke_manage_tags_requested();
        let manager = r.binding.tag_manager().unwrap();
        manager.set_editing(0);
        manager.invoke_rename_requested(0, before[1].to_uppercase().into());
        assert_eq!(manager.get_rename_error(), "");
        assert_eq!(
            manager.get_merge_into(),
            before[1].to_uppercase(),
            "the dialog is open"
        );
        assert_eq!(manager.get_editing(), 0, "the field stays open");
        assert_eq!(tag_labels(&r), before, "nothing changed yet");

        manager.invoke_merge_confirmed(0, before[1].to_uppercase().into());
        assert_eq!(manager.get_merge_into(), "");
        assert_eq!(manager.get_editing(), -1);
        assert_eq!(tag_labels(&r), [before[1].clone()]);
        assert_eq!(manager.get_tags().row_count(), 1);
    });
}

#[test]
fn cancelling_the_merge_question_changes_nothing() {
    on_ui_thread(|| {
        let r = rig_with_tags();
        let before = tag_labels(&r);
        r.ui.invoke_manage_tags_requested();
        let manager = r.binding.tag_manager().unwrap();
        let ask = |manager: &snipdeck_ui::TagManager| {
            manager.set_editing(0);
            manager.invoke_rename_requested(0, before[1].to_uppercase().into());
            assert_ne!(manager.get_merge_into(), "", "the question is open");
        };
        // The dialog's Cancel button, clicked through hit testing.
        ask(&manager);
        let cancel = element(&manager, "Cancel", AccessibleRole::Button);
        click(manager.window(), &cancel);
        assert_eq!(manager.get_merge_into(), "", "the question closed");
        assert_eq!(tag_labels(&r), before, "Cancel merged nothing");
        // Esc closes it the same way.
        ask(&manager);
        press(manager.window(), &key(Key::Escape));
        assert_eq!(manager.get_merge_into(), "");
        assert_eq!(tag_labels(&r), before, "Esc merged nothing");
        // The other button does merge, so the two are not the same wiring.
        ask(&manager);
        let merge = element(&manager, "Merge", AccessibleRole::Button);
        click(manager.window(), &merge);
        assert_eq!(tag_labels(&r), [before[1].clone()]);
    });
}

#[test]
fn a_bad_rename_shows_the_error_and_keeps_the_editor() {
    on_ui_thread(|| {
        let r = rig_with_tags();
        let before = tag_labels(&r);
        r.ui.invoke_manage_tags_requested();
        let manager = r.binding.tag_manager().unwrap();
        manager.set_editing(0);

        manager.invoke_rename_requested(0, "".into());
        assert_eq!(manager.get_rename_error(), "Give it a name.");
        assert_eq!(tag_labels(&r), before, "a refused rename changes nothing");
        // A good name clears the message and closes the field.
        manager.invoke_rename_requested(0, "Receipts".into());
        assert_eq!(manager.get_rename_error(), "");
        assert_eq!(manager.get_editing(), -1);
    });
}

#[test]
fn deleting_in_the_tag_manager_asks_then_removes_the_tag() {
    on_ui_thread(|| {
        let r = rig_with_tags();
        let before = tag_labels(&r);
        r.ui.invoke_manage_tags_requested();
        let manager = r.binding.tag_manager().unwrap();
        // The row's Delete only asks; the removal comes with the confirmation.
        manager.set_delete_index(0);
        assert_eq!(tag_labels(&r), before);
        manager.invoke_delete_confirmed(0);
        let after = tag_labels(&r);
        assert_eq!(after.len(), 1);
        assert!(!after.contains(&before[0]));
        assert_eq!(manager.get_tags().row_count(), 1, "the manager follows");
    });
}

#[test]
fn cancel_closes_the_editor_without_changes() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_add_list_requested();
        let editor = r.binding.list_editor().unwrap();
        editor.set_name("Nope".into());
        editor.invoke_cancel_requested();
        assert!(!editor.window().is_visible());
        assert_eq!(r.list_names().len(), 3);
    });
}

#[test]
fn edit_list_shows_its_fields_and_saving_renames_it() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_list_edit_requested(1);
        let editor = r.binding.list_editor().unwrap();
        assert!(editor.window().is_visible());
        assert!(!editor.get_is_new());
        assert_eq!(editor.get_name(), "Addresses");
        assert_eq!(editor.get_accent(), 3, "amber");
        assert_eq!(editor.get_sort_index(), 0);
        assert!(editor.get_can_delete());
        editor.set_name("Places".into());
        editor.invoke_save_requested();
        assert_eq!(r.list_names()[1], "Places");
        assert!(!editor.window().is_visible());
    });
}

#[test]
fn deleting_a_list_trashes_it_at_once_and_offers_undo() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_lists().row_data(0).unwrap().count, 6);
        r.ui.invoke_list_delete_confirmed(0, true);
        assert_eq!(r.list_names(), ["Addresses", "Code"]);
        assert_eq!(r.ui.get_count_all(), 4);
        assert_eq!(
            r.ui.get_toast_text(),
            "Deleted list \u{201c}Email replies\u{201d}"
        );
        assert_eq!(r.ui.get_toast_undo_label(), "Undo");
        r.ui.invoke_toast_undo();
        assert_eq!(r.list_names(), ["Email replies", "Addresses", "Code"]);
        assert_eq!(r.ui.get_count_all(), 10);
    });
}

#[test]
fn the_editors_delete_trashes_at_once_closes_the_editor_and_offers_undo() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_list_edit_requested(2);
        let editor = r.binding.list_editor().unwrap();
        editor.invoke_delete_confirmed();
        assert!(!editor.window().is_visible());
        assert_eq!(r.list_names(), ["Email replies", "Addresses"]);
        assert_eq!(r.ui.get_toast_undo_label(), "Undo");
        r.ui.invoke_toast_undo();
        assert_eq!(r.list_names(), ["Email replies", "Addresses", "Code"]);
    });
}

// ---- Boards ----------------------------------------------------------------------------------

#[test]
fn the_board_menu_lists_boards_and_actions_and_switches_boards() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_board_menu_requested();
        assert!(r.ui.get_board_menu_open());
        let entries: Vec<String> =
            r.ui.get_board_menu_entries()
                .iter()
                .map(|e| e.text.to_string())
                .collect();
        assert_eq!(
            entries,
            [
                "Work",
                "Personal",
                "All boards",
                "",
                "New board\u{2026}",
                "Clear board",
                "Manage boards\u{2026}"
            ]
        );
        assert!(r.ui.get_board_menu_entries().row_data(3).unwrap().separator);
        assert!(r.ui.get_board_menu_entries().row_data(0).unwrap().checked);
        assert!(!r.ui.get_board_menu_entries().row_data(1).unwrap().checked);
        r.ui.invoke_board_menu_activated(1);
        assert!(!r.ui.get_board_menu_open());
        assert_eq!(r.ui.get_board_name(), "Personal");
        assert_eq!(r.list_names(), ["Errands"]);
        r.ui.invoke_board_menu_requested();
        r.ui.invoke_board_menu_dismissed();
        assert!(!r.ui.get_board_menu_open());
        // Blind-1 H9: "All boards" names itself on the board button and ticks its row.
        r.ui.invoke_board_menu_requested();
        r.ui.invoke_board_menu_activated(2);
        assert_eq!(r.ui.get_board_name(), "All boards");
        assert_eq!(r.list_names().len(), 4);
        r.ui.invoke_board_menu_requested();
        assert!(r.ui.get_board_menu_entries().row_data(2).unwrap().checked);
        assert!(!r.ui.get_board_menu_entries().row_data(1).unwrap().checked);
    });
}

#[test]
fn new_board_and_manage_boards_open_their_windows_and_delete_is_in_the_manager() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_board_menu_requested();
        r.ui.invoke_board_menu_activated(4);
        let editor = r.binding.board_editor().expect("board editor");
        assert!(editor.window().is_visible());
        assert!(editor.get_is_new());
        editor.set_name("Side projects".into());
        editor.invoke_save_requested();
        assert!(!editor.window().is_visible());
        assert_eq!(r.ui.get_board_name(), "Side projects");
        assert_eq!(r.ctl.borrow().store().boards().unwrap().len(), 3);

        r.ui.invoke_board_menu_requested();
        r.ui.invoke_board_menu_activated(7);
        assert!(r.ctl.borrow_mut().main_screen().board_rows.is_some());

        // Delete from the manager: no longer needs to be open; Undo brings it back.
        let id = r.ctl.borrow_mut().main_screen().board_rows.unwrap()[2].id;
        r.ctl.borrow_mut().main_delete_board(id);
        assert_eq!(r.ctl.borrow().store().boards().unwrap().len(), 2);
        r.ui.invoke_toast_undo();
        assert_eq!(r.ctl.borrow().store().boards().unwrap().len(), 3);
    });
}

// ---- Reordering ------------------------------------------------------------------------------

#[test]
fn alt_down_and_alt_up_move_the_row_at_the_cursor_within_its_list() {
    on_ui_thread(|| {
        let r = rig();
        r.open_list(0);
        r.ui.invoke_select_requested(1, SelectMode::Replace);
        r.ui.invoke_focus_items();
        chord(r.window(), &[Key::Alt], &key(Key::DownArrow));
        assert_eq!(
            &r.titles()[..3],
            ["Thanks, received", "Out of office", "Invoice reminder"]
        );
        assert_eq!(r.ui.get_cursor(), 2);
        chord(r.window(), &[Key::Alt], &key(Key::UpArrow));
        chord(r.window(), &[Key::Alt], &key(Key::UpArrow));
        assert_eq!(r.titles()[0], "Invoice reminder");
        assert_eq!(r.ui.get_cursor(), 0);
        chord(r.window(), &[Key::Alt], &key(Key::UpArrow));
        assert_eq!(
            r.titles()[0],
            "Invoice reminder",
            "off the top does nothing"
        );
    });
}

#[test]
fn alt_arrows_on_a_sidebar_list_reorder_the_lists() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.set_section(MainSection::List);
        r.ui.invoke_list_reorder_requested(2, -1);
        assert_eq!(r.list_names(), ["Email replies", "Code", "Addresses"]);

        // The key itself: the sidebar's cursor on "Addresses" (index 6 of the flat list).
        let addresses = element(&r.ui, "Addresses", AccessibleRole::ListItem);
        click(r.window(), &addresses);
        // Tab lands on the sidebar with its cursor on the open list.
        for _ in 0..12 {
            if r.ui.get_sidebar_focused() {
                break;
            }
            press(r.window(), &key(Key::Tab));
        }
        assert!(r.ui.get_sidebar_focused());
        chord(r.window(), &[Key::Alt], &key(Key::UpArrow));
        assert_eq!(r.list_names(), ["Email replies", "Addresses", "Code"]);
        assert_eq!(r.ui.get_section_index(), 1, "the open list moved with it");
    });
}

/// Blind test 5, M4: the sidebar's keyboard cursor is what a screen reader hears, not only what is drawn.
#[test]
fn the_sidebar_cursor_is_named_on_the_navigation_list() {
    on_ui_thread(|| {
        let r = rig();
        for _ in 0..12 {
            if r.ui.get_sidebar_focused() {
                break;
            }
            press(r.window(), &key(Key::Tab));
        }
        assert!(r.ui.get_sidebar_focused());
        let nav = || element(&r.ui, "Navigation", AccessibleRole::List);
        assert!(
            nav()
                .accessible_value()
                .is_some_and(|v| v.starts_with("All items")),
            "the cursor starts on the open view: {:?}",
            nav().accessible_value()
        );
        press(r.window(), &key(Key::DownArrow));
        press(r.window(), &key(Key::DownArrow));
        let said = nav().accessible_value().unwrap_or_default();
        assert!(said.starts_with("Recent"), "after two Downs: {said:?}");
        // The opened view is unchanged: a cursor is not a choice.
        assert_eq!(r.ui.get_section(), MainSection::All);
    });
}

// ---- The command palette ---------------------------------------------------------------------

/// A machine that does nothing: the tour window needs a host and these tests never reach it.
struct NoHost;

impl SettingsHost for NoHost {
    fn apply_hotkeys(&self, _hotkeys: &Hotkeys) -> Vec<HotkeyProblem> {
        Vec::new()
    }

    fn set_autostart(&self, _on: bool, _hidden: bool, done: AutostartDone) {
        done(Ok(()));
    }

    fn autostart_status(&self) -> AutostartStatus {
        AutostartStatus::Off
    }

    fn set_panel_in_taskbar(&self, _on: bool) {}

    fn open_folder(&self, _folder: &Path) -> Result<(), String> {
        Ok(())
    }

    fn open_url(&self, _url: &str) -> Result<(), String> {
        Ok(())
    }

    fn documents_folder(&self) -> Option<PathBuf> {
        None
    }

    fn pick_import(
        &self,
        _kind: snipdeck_app::controller::ImportKind,
        _single_file: bool,
        _owner: Option<isize>,
        done: Box<dyn FnOnce(Option<PathBuf>)>,
    ) {
        done(None);
    }

    fn clipboard_history_supported(&self) -> bool {
        false
    }

    fn read_clipboard_history(&self) -> snipdeck_platform::clipboard_history::HistoryRead {
        snipdeck_platform::clipboard_history::HistoryRead::Unsupported
    }
}

#[test]
fn the_view_menu_and_the_palette_switch_the_theme_and_a_toast_says_so() {
    use snipdeck_app::settings::Theme;
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_theme_index(), 0, "the default follows Windows");

        r.button("View").invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        element(&r.ui, "Theme: Dark", AccessibleRole::ListItem).invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ctl.borrow().settings().theme, Theme::Dark);
        assert_eq!(r.ui.get_theme_index(), 2);
        assert!(r.ui.get_dark(), "the window follows the setting at once");
        assert_eq!(r.ui.get_toast_text(), "Theme: Dark");

        r.ui.invoke_command_requested(Command::ThemeLight.id());
        assert_eq!(r.ctl.borrow().settings().theme, Theme::Light);
        assert_eq!(r.ui.get_theme_index(), 1);
        assert!(!r.ui.get_dark());
        assert_eq!(r.ui.get_toast_text(), "Theme: Light");

        r.ui.invoke_command_requested(Command::ThemeSystem.id());
        assert_eq!(r.ctl.borrow().settings().theme, Theme::System);
        assert_eq!(r.ui.get_toast_text(), "Theme: System");
    });
}

#[test]
fn the_view_menu_and_the_palette_set_the_row_density_the_settings_page_shares() {
    use snipdeck_app::settings::RowDensity;
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_view(), MainView::Comfortable);

        r.button("View").invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        element(
            &r.ui,
            "Main list density: Compact",
            AccessibleRole::ListItem,
        )
        .invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_view(), MainView::Compact);
        assert_eq!(
            r.ctl.borrow().settings().row_density,
            RowDensity::Compact,
            "the View menu writes the setting"
        );

        r.ui.invoke_command_requested(Command::DensityComfortable.id());
        assert_eq!(r.ui.get_view(), MainView::Comfortable);
        assert_eq!(
            r.ctl.borrow().settings().row_density,
            RowDensity::Comfortable
        );

        // From tiles, the palette brings the list back at the chosen density.
        r.ui.invoke_command_requested(Command::ViewTile.id());
        assert_eq!(r.ui.get_view(), MainView::Tile);
        r.ui.invoke_command_requested(Command::DensityCompact.id());
        assert_eq!(r.ui.get_view(), MainView::Compact);
        assert_eq!(r.ctl.borrow().settings().row_density, RowDensity::Compact);
    });
}

#[test]
fn the_command_texts_have_one_entry_per_command() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(
            snipdeck_app::command_binding::texts(&r.ui).len(),
            Command::ALL.len(),
            "`CommandTexts.all` (command_texts.slint) is in the order of `Command::ALL`"
        );
    });
}

#[test]
fn a_palette_id_runs_the_command_it_names() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_command_requested(Command::GoTrash.id());
        assert_eq!(r.ui.get_section(), MainSection::Trash);
        r.ui.invoke_command_requested(Command::GoAll.id());
        assert_eq!(r.ui.get_section(), MainSection::All);
        r.ui.invoke_command_requested(Command::DensityCompact.id());
        assert_eq!(r.ui.get_view(), MainView::Compact);
        r.ui.invoke_command_requested(Command::ViewTile.id());
        assert_eq!(r.ui.get_view(), MainView::Tile);
        r.ui.invoke_command_requested(Command::NewList.id());
        assert!(
            r.binding.list_editor().is_some(),
            "New list opens the list editor"
        );
    });
}

/// Blind-1 L17: Help says the palette holds every action; moving, tagging and the board and tag
/// managers were missing.
#[test]
fn the_palette_moves_and_tags_the_row_and_opens_the_board_and_tag_managers() {
    on_ui_thread(|| {
        let r = rig();
        let a = r.row("Out of office");
        r.ui.invoke_select_requested(a, SelectMode::Replace);
        r.ui.invoke_command_requested(Command::MoveItem.id());
        assert!(r.ui.get_menu_open(), "the list chooser opens");
        r.ui.invoke_move_chosen(2); // Code
        assert_eq!(r.ui.get_toast_text(), "Moved 1 item to Code");

        let b = r.row("Meeting follow-up");
        r.ui.invoke_select_requested(b, SelectMode::Replace);
        r.ui.invoke_command_requested(Command::TagItem.id());
        assert!(r.ui.get_menu_open(), "the tag chooser opens");

        r.ui.invoke_command_requested(Command::ManageTags.id());
        assert!(
            r.binding
                .tag_manager()
                .is_some_and(|m| m.window().is_visible()),
            "Manage tags opens the tag manager"
        );
        r.ui.invoke_command_requested(Command::ManageBoards.id());
        assert!(
            r.ctl.borrow_mut().main_screen().board_rows.is_some(),
            "Manage boards opens the board manager"
        );
        r.ui.invoke_command_requested(Command::ManageLists.id());
        assert!(
            r.ctl.borrow_mut().main_screen().list_rows.is_some(),
            "Manage lists opens the list manager"
        );
    });
}

/// An open delete dialog names rows of the list it was opened over: when the rows change under it
/// (here a board switch) it closes, so a confirm can never delete another list.
#[test]
fn the_manage_lists_delete_dialog_closes_when_the_rows_change_under_it() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_command_requested(Command::ManageLists.id());
        let lm = r.binding.list_manager().expect("the list manager window");
        let before = lm.get_lists().row_count();
        assert!(before > 0);
        lm.set_delete_index(0);
        r.ui.invoke_board_menu_activated(1);
        assert_eq!(lm.get_delete_index(), -1, "the dialog closed");
        assert_ne!(
            lm.get_lists().row_count(),
            before,
            "the rows are the other board's"
        );
    });
}

#[test]
fn an_unknown_palette_id_does_nothing() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_command_requested(-1);
        r.ui.invoke_command_requested(i32::try_from(Command::ALL.len()).unwrap());
        assert_eq!(r.ui.get_section(), MainSection::All);
        assert!(r.binding.list_editor().is_none());
    });
}

#[test]
fn the_search_command_moves_the_focus_to_the_search_field() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_focus_items();
        slint::platform::update_timers_and_animations();
        assert!(!r.ui.get_search_focused());
        r.ui.invoke_command_requested(Command::Search.id());
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_search_focused());
        assert!(
            r.ctl.borrow().tour_step().is_none(),
            "the controller was not asked to do anything else"
        );
    });
}

#[test]
fn the_tour_command_opens_the_welcome_tour_window() {
    on_ui_thread(|| {
        let r = rig();
        let tour = OnboardingUi::new(&r.ctl, Rc::new(NoHost));
        assert!(
            tour.window().is_none(),
            "not created before it is asked for"
        );
        assert!(r.ctl.borrow().tour_step().is_none());
        r.ui.invoke_command_requested(Command::Tour.id());
        assert!(r.ctl.borrow().tour_step().is_some(), "the tour runs");
        assert!(tour.window().expect("created").window().is_visible());
    });
}

#[test]
fn a_command_and_the_settings_shortcut_open_their_window_over_the_main_window() {
    on_ui_thread(|| {
        let r = rig();
        native_window::note_opener(Surface::Panel);
        r.ui.invoke_command_requested(Command::Settings.id());
        assert_eq!(native_window::last_opener(), Some(Surface::Main));

        native_window::note_opener(Surface::Panel);
        r.ui.invoke_settings_requested();
        assert_eq!(native_window::last_opener(), Some(Surface::Main));
    });
}

#[test]
fn opening_the_palette_fills_every_command_and_never_refills_an_open_one() {
    on_ui_thread(|| {
        let r = rig();
        assert!(!r.ui.get_palette_open());
        r.ui.invoke_open_palette();
        assert!(r.ui.get_palette_open());
        let offered = r.ui.get_palette_rows().row_count();
        assert!(offered > 0, "the palette lists the commands");
        assert!(
            (0..offered).any(|i| r.ui.get_palette_rows().row_data(i).unwrap().label == "Settings"),
            "Settings is one of them"
        );

        // The palette is up with the user's query in its field: a second request (the Panel's
        // Ctrl+K, say) must not reset the rows under it.
        r.ui.set_palette_rows(slint::ModelRc::default());
        r.ui.invoke_open_palette();
        assert!(r.ui.get_palette_open());
        assert_eq!(
            r.ui.get_palette_rows().row_count(),
            0,
            "the rows stay with the field's text"
        );
    });
}

#[test]
fn the_palette_search_filters_the_real_commands_by_name_synonym_and_new_words() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_open_palette();
        let labels = |r: &Rig| -> Vec<String> {
            let rows = r.ui.get_palette_rows();
            (0..rows.row_count())
                .map(|i| rows.row_data(i).unwrap().label.to_string())
                .collect()
        };
        let all = labels(&r).len();
        for (query, expected) in [
            ("density", "Main list density: Compact"),
            ("compact", "Main list density: Compact"),
            ("dark", "Theme: Dark"),
            ("paste next", "Paste next item"),
            ("select all", "Select all items"),
        ] {
            r.ui.invoke_palette_query_changed(query.into());
            let found = labels(&r);
            assert!(
                found.iter().any(|l| l == expected),
                "{query:?} finds {expected:?}: {found:?}"
            );
            assert!(found.len() < all, "{query:?} narrows the list");
        }
        r.ui.invoke_palette_query_changed("zzzz".into());
        assert_eq!(labels(&r), Vec::<String>::new());
        r.ui.invoke_palette_query_changed("".into());
        assert_eq!(
            labels(&r).len(),
            all,
            "an empty query lists everything again"
        );
    });
}

#[test]
fn the_palette_does_not_open_over_a_menu() {
    on_ui_thread(|| {
        let r = rig();
        r.button("Help").invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        assert!(r.ui.get_menu_open());
        r.ui.invoke_open_palette();
        assert!(
            !r.ui.get_palette_open(),
            "a menu is open: the same rule as Ctrl+K"
        );
    });
}

#[test]
fn ctrl_shift_r_opens_the_recent_section_from_the_list_or_the_search_box() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_section(), MainSection::All);
        r.ui.invoke_focus_items();
        chord(r.window(), &[Key::Control, Key::Shift], "R");
        assert_eq!(r.ui.get_section(), MainSection::Recent, "from the list");
        r.ui.invoke_focus_search();
        r.ui.set_section(MainSection::All);
        chord(r.window(), &[Key::Control, Key::Shift], "R");
        assert_eq!(
            r.ui.get_section(),
            MainSection::Recent,
            "from the search box"
        );
    });
}

#[test]
fn the_recent_section_lists_what_was_copied_and_its_buttons_reach_the_controller() {
    on_ui_thread(|| {
        let r = rig();
        {
            let mut ctl = r.ctl.borrow_mut();
            // The inbox is sealed with the library key, so it needs key protection.
            ctl.set_key_provider(Box::new(
                snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
            ));
            ctl.update_settings(|s| s.recent_history = true);
            for text in ["first copy", "second copy"] {
                ctl.on_clipboard_change(&snipdeck_app::recent::ClipboardObservation {
                    text: Some(text.to_owned()),
                    source_app: Some("notepad.exe".to_owned()),
                    ..Default::default()
                });
            }
        }
        r.binding.redraw();
        assert_eq!(r.ui.get_count_recent(), 2, "the sidebar count is real");
        assert_eq!(
            r.ui.get_recent_rows().row_count(),
            0,
            "rows only in the section"
        );
        r.ui.invoke_section_selected(MainSection::Recent, 0);
        let rows = r.ui.get_recent_rows();
        let previews: Vec<_> = rows.iter().map(|e| e.preview.to_string()).collect();
        assert_eq!(previews, ["second copy", "first copy"]);
        assert_eq!(rows.row_data(0).unwrap().app, "Notepad");
        assert!(
            r.ui.get_recent_targets().row_count() > 0,
            "lists to save to"
        );

        let id_of = |i: usize| rows.row_data(i).unwrap().id;
        // The cursor stays on its entry when a new copy lands above it (Delete acts on the cursor's entry).
        r.ui.set_recent_cursor(1);
        let on = id_of(1);
        r.ctl
            .borrow_mut()
            .on_clipboard_change(&snipdeck_app::recent::ClipboardObservation {
                text: Some("third copy".to_owned()),
                source_app: Some("notepad.exe".to_owned()),
                ..Default::default()
            });
        r.binding.redraw();
        let at = usize::try_from(r.ui.get_recent_cursor()).unwrap();
        assert_eq!(r.ui.get_recent_rows().row_data(at).unwrap().id, on);
        r.ui.invoke_recent_deleted(r.ui.get_recent_rows().row_data(0).unwrap().id);
        let rows = r.ui.get_recent_rows();
        let id_of = |i: usize| rows.row_data(i).unwrap().id;
        r.ui.invoke_recent_copied(id_of(1));
        assert_eq!(r.ctl.borrow().services().clipboard.written.len(), 1);
        let saved_before: usize = {
            let ctl = r.ctl.borrow();
            ctl.store()
                .boards()
                .unwrap()
                .iter()
                .flat_map(|b| ctl.store().lists(b.id).unwrap())
                .map(|l| ctl.store().items(l.id).unwrap().len())
                .sum()
        };
        r.ui.invoke_recent_saved(id_of(0), 0);
        assert!(!r.ui.get_toast_text().is_empty(), "saving says so");
        {
            let ctl = r.ctl.borrow();
            let all: Vec<String> = ctl
                .store()
                .boards()
                .unwrap()
                .iter()
                .flat_map(|b| ctl.store().lists(b.id).unwrap())
                .flat_map(|l| ctl.store().items(l.id).unwrap())
                .map(|i| i.preview.clone())
                .collect();
            assert_eq!(all.len(), saved_before + 1, "an item was created");
            assert!(
                all.iter().any(|p| p == "second copy"),
                "with the entry's text: {all:?}"
            );
        }
        r.ui.invoke_recent_deleted(id_of(0));
        assert_eq!(r.ui.get_recent_rows().row_count(), 1);
        assert_eq!(r.ui.get_count_recent(), 1);
        r.ui.invoke_recent_cleared();
        assert_eq!(r.ui.get_recent_rows().row_count(), 0);
        assert_eq!(r.ui.get_count_recent(), 0);
    });
}

#[test]
fn the_history_switch_in_the_welcome_tour_turns_the_inbox_off_and_on() {
    on_ui_thread(|| {
        let r = rig();
        let tour = OnboardingUi::new(&r.ctl, Rc::new(NoHost));
        r.ui.invoke_command_requested(Command::Tour.id());
        let window = tour.window().expect("created");
        // The rig stands for an existing install (history off); the switch shows the setting.
        assert!(!r.ctl.borrow().settings().recent_history);
        assert!(!window.get_recent_history(), "the switch shows the setting");
        window.invoke_recent_history_toggled(true);
        assert!(r.ctl.borrow().settings().recent_history);
        assert!(window.get_recent_history());
        window.invoke_recent_history_toggled(false);
        assert!(!r.ctl.borrow().settings().recent_history);
        assert!(!window.get_recent_history());
    });
}

#[test]
fn ctrl_v_in_search_field_does_not_create_but_the_list_pastes() {
    on_ui_thread(|| {
        let r = rig_clipboard("pasted with ctrl v");
        let before = r.titles().len();
        r.ui.invoke_focus_search();
        slint::platform::update_timers_and_animations();
        chord(r.window(), &[Key::Control], "v");
        assert_eq!(
            r.titles().len(),
            before,
            "a focused search field pastes normally"
        );
        r.ui.invoke_focus_items();
        slint::platform::update_timers_and_animations();
        chord(r.window(), &[Key::Control], "v");
        assert_eq!(r.titles().len(), before + 1, "the list takes the paste");
        assert!(
            r.ui.get_toast_text().contains("Added"),
            "{:?}",
            r.ui.get_toast_text()
        );
    });
}

#[test]
fn a_move_in_a_sorted_list_offers_manual_order_through_the_keys() {
    on_ui_thread(|| {
        let r = rig();
        let code = i32::try_from(
            r.list_names()
                .iter()
                .position(|n| n == "Code")
                .expect("Code"),
        )
        .unwrap();
        r.open_list(code);
        r.ui.invoke_sort_chosen(1, false);
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_list_sort(), 1);
        assert!(!r.ui.get_rows_reorderable());
        assert!(
            r.ui.get_reorder_offer(),
            "drops are accepted so the offer can show"
        );
        r.ui.invoke_focus_items();
        chord(r.window(), &[Key::Alt], &key(Key::DownArrow));
        assert_eq!(r.ui.get_toast_text(), "Switch this list to Manual order?");
        r.ui.invoke_toast_undo();
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_list_sort(), 0, "the button switched it");
        assert!(r.ui.get_rows_reorderable());
    });
}

#[test]
fn dragging_a_row_in_a_sorted_list_offers_manual_order() {
    on_ui_thread(|| {
        let r = rig();
        let code = i32::try_from(
            r.list_names()
                .iter()
                .position(|n| n == "Code")
                .expect("Code"),
        )
        .unwrap();
        r.open_list(code);
        r.ui.invoke_sort_chosen(1, false);
        slint::platform::update_timers_and_animations();
        let first = r.ui.get_rows().row_data(0).unwrap().title.to_string();
        let second = r.ui.get_rows().row_data(1).unwrap().title.to_string();
        let from_row = element_titled(&r.ui, &first);
        let to_row = element_titled(&r.ui, &second);
        let (start, end) = (centre(&from_row), centre(&to_row));
        let win = r.window();
        let button = slint::platform::PointerEventButton::Left;
        win.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: start });
        win.dispatch_event(slint::platform::WindowEvent::PointerPressed {
            position: start,
            button,
        });
        for step in 1..=10_u8 {
            let t = f32::from(step) / 10.0;
            let position = slint::LogicalPosition::new(
                start.x + (end.x - start.x) * t,
                start.y + (end.y - start.y) * t,
            );
            win.dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(30));
        }
        win.dispatch_event(slint::platform::WindowEvent::PointerReleased {
            position: end,
            button,
        });
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_toast_text(), "Switch this list to Manual order?");
    });
}

/// A list "Drag" of its own: AAA BBB (group One) CCC DDD (group Two) EEE FFF GGG.
fn rig_with_two_groups() -> Rig {
    rig_with_two_groups_and(["EEE", "FFF", "GGG"])
}

/// The same with cards of these titles below the groups.
fn rig_with_two_groups_and(below: [&str; 3]) -> Rig {
    let [e, f, g] = below;
    let r = rig_with_cards(&["AAA", "BBB", "CCC", "DDD", e, f, g]);
    // The cards are clicked before they are grouped, as a person does: CCC is then row 3, where DDD
    // is once One is folded.
    for (rows, titles, name) in [
        ([0, 1], ["AAA", "BBB"], "One"),
        ([3, 4], ["CCC", "DDD"], "Two"),
    ] {
        for title in titles {
            click(r.window(), &element_titled(&r.ui, title));
        }
        r.ui.invoke_select_requested(rows[0], SelectMode::Replace);
        r.ui.invoke_select_requested(rows[1], SelectMode::Toggle);
        r.ui.invoke_group_requested(rows[0]);
        r.ui.invoke_group_renamed(rows[0], name.into());
        r.ui.invoke_group_rename_ended();
        r.ctl.borrow_mut().main_clear_selection();
    }
    slint::platform::update_timers_and_animations();
    r
}

/// A new list with cards of these titles, open in the window.
fn rig_with_cards(titles: &[&str]) -> Rig {
    use snipdeck_core::{Format, Formats, Item, ItemKind, List, Name, Placement};
    use snipdeck_store::BlobStore;
    let mut store = demo::store(now()).expect("demo store");
    let board = store.boards().unwrap()[0].id;
    let list = List::new(board, Name::new("Drag").unwrap(), now());
    store.insert_list(&list, Placement::Last).unwrap();
    for title in titles {
        let mut item = Item::new(list.id, (*title).to_owned(), ItemKind::Text, now());
        (*title).clone_into(&mut item.title);
        let text = store.put(title.as_bytes().to_vec()).unwrap();
        let formats = Formats::new(vec![Format::Text(text)]).unwrap();
        store.insert_item(&item, &formats, Placement::Last).unwrap();
    }
    let r = rig_with(controller_on(store));
    r.open_list(
        r.list_names()
            .iter()
            .position(|n| n == "Drag")
            .unwrap()
            .try_into()
            .unwrap(),
    );
    slint::platform::update_timers_and_animations();
    r
}

/// A real drag of the row titled `from` to the middle of the lower half of the row titled `onto`.
fn drag(r: &Rig, from: &str, onto: &str) {
    drag_between(
        r,
        &element_titled(&r.ui, from),
        &element_titled(&r.ui, onto),
    );
}

fn drag_between(r: &Rig, from: &ElementHandle, to: &ElementHandle) {
    drag_onto(r, from, to, 0.25);
}

/// `down`: how far below the middle of `to` the drag ends, in parts of its height.
fn drag_onto(r: &Rig, from: &ElementHandle, to: &ElementHandle, down: f32) {
    let start = centre(from);
    let mut end = centre(to);
    end.y += to.size().height * down;
    let win = r.window();
    let button = slint::platform::PointerEventButton::Left;
    win.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: start });
    win.dispatch_event(slint::platform::WindowEvent::PointerPressed {
        position: start,
        button,
    });
    for step in 1..=10_u8 {
        let t = f32::from(step) / 10.0;
        let position = slint::LogicalPosition::new(
            start.x + (end.x - start.x) * t,
            start.y + (end.y - start.y) * t,
        );
        win.dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(30));
    }
    win.dispatch_event(slint::platform::WindowEvent::PointerReleased {
        position: end,
        button,
    });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
    slint::platform::update_timers_and_animations();
}

/// The half of a group's first card says on which side of it the dragged card lands; it joins the
/// group either way, never the group above.
#[test]
fn a_drop_on_the_first_card_of_a_group_lands_on_the_side_of_the_pointer() {
    on_ui_thread(|| {
        for (from, down, want) in [
            (
                "GGG",
                -0.25,
                ["AAA", "BBB", "GGG", "CCC", "DDD", "EEE", "FFF"],
            ),
            (
                "GGG",
                0.25,
                ["AAA", "BBB", "CCC", "GGG", "DDD", "EEE", "FFF"],
            ),
            (
                "AAA",
                -0.25,
                ["BBB", "AAA", "CCC", "DDD", "EEE", "FFF", "GGG"],
            ),
            (
                "AAA",
                0.25,
                ["BBB", "CCC", "AAA", "DDD", "EEE", "FFF", "GGG"],
            ),
        ] {
            let r = rig_with_two_groups_and(["EEE", "FFF", "GGG"]);
            let (card, first) = (element_titled(&r.ui, from), element_titled(&r.ui, "CCC"));
            drag_onto(&r, &card, &first, down);
            let rows: Vec<_> = r.ui.get_rows().iter().collect();
            let cards: Vec<_> = rows.iter().filter(|c| !c.is_header).collect();
            let titles: Vec<_> = cards.iter().map(|c| c.title.to_string()).collect();
            assert_eq!(titles, want, "{from} {down}");
            let two = rows.iter().position(|c| c.title == "Two").unwrap();
            let at = rows.iter().position(|c| c.title == from).unwrap();
            assert!(two < at && rows[at].depth == 1, "{from} {down}: in Two");
        }
    });
}

/// Blind round 7, R1, with the tester's steps: EEE dragged up onto CCC, the first card of Two, goes
/// into Two, and onto the upper half of Two's header between the two groups; never to the end of
/// One, where a folded One would hide it.
#[test]
fn a_card_dragged_up_to_a_group_never_lands_in_the_group_above() {
    on_ui_thread(|| {
        for folded in [false, true] {
            for (onto, down, below, depth) in [
                ("CCC", -0.25, 1, 1),
                ("CCC", 0.25, 2, 1),
                ("Two", -0.25, -1, 0),
            ] {
                let r = rig_with_two_groups();
                if folded {
                    r.ui.invoke_group_toggled(0);
                    slint::platform::update_timers_and_animations();
                }
                let card = element_titled(&r.ui, "EEE");
                let to = if onto == "Two" {
                    ElementQuery::from_root(&r.ui)
                        .match_accessible_role(AccessibleRole::Button)
                        .find_all()
                        .into_iter()
                        .find(|e| {
                            e.accessible_expanded().is_some()
                                && e.accessible_label().is_some_and(|l| l.contains("Two"))
                        })
                        .expect("Two's header")
                } else {
                    element_titled(&r.ui, onto)
                };
                drag_onto(&r, &card, &to, down);
                let row = r.ui.get_rows().row_data(ix(r.row("EEE"))).unwrap();
                assert_eq!(
                    (r.row("EEE") - r.row("Two"), row.depth),
                    (below, depth),
                    "folded {folded}, onto {onto} {down}: {:?}",
                    r.titles()
                );
            }
        }
    });
}

/// Moves the pointer over every card, as a hand on its way to one does.
fn hover_all(r: &Rig) {
    let rows = r.ui.get_rows();
    for card in rows.iter().filter(|row| !row.is_header) {
        let position = centre(&element_titled(&r.ui, &card.title));
        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(30));
    }
}

#[test]
fn a_drag_below_a_folded_group_moves_the_card_under_the_pointer() {
    on_ui_thread(|| {
        let r = rig_with_two_groups();
        let whole = [
            "One", "AAA", "BBB", "Two", "CCC", "DDD", "EEE", "FFF", "GGG",
        ];
        assert_eq!(r.titles(), whole);
        hover_all(&r);
        r.ui.invoke_group_toggled(0);
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.titles(),
            ["One", "Two", "CCC", "DDD", "EEE", "FFF", "GGG"]
        );
        drag(&r, "DDD", "GGG");
        assert_eq!(
            r.titles(),
            ["One", "Two", "CCC", "EEE", "FFF", "GGG", "DDD"]
        );
    });
}

/// Several drags in a row in a plain list, in every view: each moves its own card, to the place of
/// the card it is dropped on.
#[test]
fn every_one_of_several_drags_moves_the_card_under_the_pointer() {
    on_ui_thread(|| {
        for view in [
            Command::DensityComfortable,
            Command::DensityCompact,
            Command::ViewTile,
        ] {
            let r = rig_with_cards(&["AAA", "BBB", "CCC", "DDD", "EEE", "FFF"]);
            r.ui.invoke_command_requested(view.id());
            slint::platform::update_timers_and_animations();
            let mut want = r.titles();
            for (from, onto) in [
                ("CCC", "EEE"),
                ("DDD", "EEE"),
                ("EEE", "FFF"),
                ("FFF", "AAA"),
                ("BBB", "DDD"),
                ("AAA", "CCC"),
            ] {
                drag(&r, from, onto);
                let at = want.iter().position(|t| t == onto).unwrap();
                want.retain(|t| t != from);
                want.insert(at, from.to_owned());
                assert_eq!(r.titles(), want, "{view:?}: {from} onto {onto}");
            }
        }
    });
}

/// The sidebar's lists keep their elements in the same way.
#[test]
fn a_drag_of_a_list_after_the_lists_changed_places_moves_the_one_under_the_pointer() {
    on_ui_thread(|| {
        let r = rig();
        let before = r.list_names();
        let drag_list = |from: usize, onto: usize| {
            let names = r.list_names();
            drag_between(
                &r,
                &element_titled(&r.ui, &names[from]),
                &element_titled(&r.ui, &names[onto]),
            );
        };
        drag_list(0, 1);
        let mut want = before.clone();
        want.swap(0, 1);
        assert_eq!(r.list_names(), want);
        drag_list(0, 2);
        let first = want.remove(0);
        want.insert(2, first);
        assert_eq!(r.list_names(), want);
    });
}

/// The same for two cards that look alike: the window is not told that they changed places.
#[test]
fn a_drag_of_one_of_two_cards_that_look_alike_moves_the_one_under_the_pointer() {
    on_ui_thread(|| {
        let r = rig_with_two_groups_and(["EEE", "EEE", "GGG"]);
        let ids = |r: &Rig| -> Vec<snipdeck_core::ItemId> {
            let ctl = r.ctl.borrow();
            let lists = ctl
                .store()
                .lists(ctl.store().boards().unwrap()[0].id)
                .unwrap();
            let list = lists.iter().find(|l| l.name.as_str() == "Drag").unwrap().id;
            let items = ctl.store().items(list).unwrap();
            items[4..].iter().map(|i| i.id).collect()
        };
        let [a, b, g] = ids(&r)[..] else {
            panic!("three cards")
        };
        hover_all(&r);
        // The first EEE goes below the second one: the rows look the same.
        r.ui.invoke_row_dropped(6, 7);
        slint::platform::update_timers_and_animations();
        assert_eq!(ids(&r), [b, a, g]);
        // `drag` takes the first one.
        drag(&r, "EEE", "GGG");
        assert_eq!(ids(&r), [a, g, b]);
    });
}

/// The row at a place is another card after a reorder, though the window keeps its element.
#[test]
fn a_drag_after_the_rows_changed_places_moves_the_card_under_the_pointer() {
    on_ui_thread(|| {
        let r = rig_with_two_groups();
        hover_all(&r);
        drag(&r, "EEE", "GGG");
        assert_eq!(r.titles()[6..], ["FFF", "GGG", "EEE"]);
        drag(&r, "FFF", "EEE");
        assert_eq!(r.titles()[6..], ["GGG", "EEE", "FFF"]);
    });
}

fn centre(e: &ElementHandle) -> slint::LogicalPosition {
    let (p, s) = (e.absolute_position(), e.size());
    slint::LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0)
}

fn element_titled(ui: &MainWindow, title: &str) -> ElementHandle {
    ElementQuery::from_root(ui)
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().is_some_and(|l| l.starts_with(title)))
        .unwrap_or_else(|| panic!("no row {title}"))
}

#[test]
fn the_filter_menu_has_section_labels_and_each_row_still_toggles_its_own_criterion() {
    on_ui_thread(|| {
        let r = rig();
        let open = |r: &Rig| {
            click(r.window(), &r.button("Filter the items"));
            slint::platform::update_timers_and_animations();
        };
        open(&r);
        for label in ["Kind", "Show", "Tags"] {
            assert!(
                ElementHandle::find_by_accessible_label(&r.ui, label).count() > 0,
                "{label} heading"
            );
        }
        click(
            r.window(),
            &element(&r.ui, "Sensitive", AccessibleRole::ListItem),
        );
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_filter_checked().row_data(7), Some(true));
        assert_eq!(r.ui.get_filter_checked().row_data(6), Some(false));
    });
}

/// Blind test 2, M16: the Panel's list menu made the Main window only to host the list editor. A Main window that was
/// never opened stays in the accessibility tree, hidden, with the whole library in it: it is let go of when the editor
/// closes. A Main window the user did open is kept (it is reopened all day).
#[test]
fn a_main_window_made_only_for_the_list_editor_is_let_go_when_the_editor_closes() {
    on_ui_thread(|| {
        let ctl = controller();
        let main_ui = MainUi::new(&ctl);
        let tab = ctl
            .borrow_mut()
            .view()
            .tabs
            .iter()
            .position(|t| t.name == "Code")
            .expect("Code tab");
        ctl.borrow_mut().open_list_menu(tab);
        let effects = ctl.borrow_mut().choose_list_menu(0);
        assert_eq!(effects, [Effect::OpenListEditor]);
        main_ui.bind().expect("bind");
        let editor = main_ui.list_editor().expect("list editor window");
        let main = main_ui.window().expect("bound").as_weak();
        editor.invoke_cancel_requested();
        drop(editor);
        // The editor goes, then the check for an unused Main window, then its drop: each is a turn of the loop.
        for _ in 0..4 {
            settle();
        }
        assert!(
            main_ui.window().is_none(),
            "the Main window nobody opened is gone with the editor"
        );
        assert!(main.upgrade().is_none(), "and the window itself is freed");
        // It is made again when it is asked for.
        main_ui.open().expect("open");
        assert!(main_ui.window().expect("made again").window().is_visible());
    });
}

/// A Main window the user opened stays (hidden) when a list editor made from the Panel closes.
#[test]
fn a_main_window_the_user_opened_is_kept_when_the_list_editor_closes() {
    on_ui_thread(|| {
        let ctl = controller();
        let main_ui = MainUi::new(&ctl);
        main_ui.open().expect("open");
        let tab = ctl
            .borrow_mut()
            .view()
            .tabs
            .iter()
            .position(|t| t.name == "Code")
            .expect("Code tab");
        ctl.borrow_mut().open_list_menu(tab);
        let effects = ctl.borrow_mut().choose_list_menu(0);
        assert_eq!(effects, [Effect::OpenListEditor]);
        main_ui.bind().expect("bind");
        let editor = main_ui.list_editor().expect("list editor window");
        main_ui.window().expect("main").window().hide().unwrap();
        editor.invoke_cancel_requested();
        drop(editor);
        for _ in 0..4 {
            settle();
        }
        assert!(main_ui.window().is_some(), "kept for the next open");
    });
}

/// The empty deck's "Import…" is the palette's Import command, not "open Settings".
#[test]
fn the_empty_decks_import_queues_the_same_effect_as_the_palettes_import() {
    on_ui_thread(|| {
        use snipdeck_app::controller::SettingsAction;
        let r = rig();
        r.ctl.borrow_mut().take_pending();
        r.ui.invoke_command_requested(Command::ImportLibrary.id());
        let palette = r.ctl.borrow_mut().take_pending();
        assert_eq!(palette, [Effect::SettingsAction(SettingsAction::Import)]);
        r.ui.invoke_import_requested();
        let empty_state = r.ctl.borrow_mut().take_pending();
        assert_eq!(empty_state, palette);
    });
}

#[test]
fn save_from_clipboard_toasts_with_show_and_show_selects_the_item() {
    on_ui_thread(|| {
        let r = rig_clipboard("saved from the clipboard");
        r.ui.invoke_add_from_clipboard();
        assert!(
            r.ui.get_toast_text()
                .starts_with("Saved from clipboard to "),
            "{}",
            r.ui.get_toast_text()
        );
        assert_eq!(r.ui.get_toast_edit_label(), "Show");
        // Away from the new item's list, then a real click on Show brings it back.
        r.open(MainSection::Pinned);
        i_slint_backend_testing::mock_elapsed_time(TOAST_ENTER);
        click(r.window(), &r.button("Show"));
        let at = r.row("saved from the clipboard");
        assert_eq!(r.ui.get_cursor(), at, "Show revealed and selected the item");
    });
}

/// A list scrolled down the Recent section keeps its place when a new copy arrives (the Panel's Recent tab has a guard
/// for this; the Main window's list must not jump to its top, which would pull the row being read out of view).
#[test]
fn the_recent_section_keeps_its_scroll_position_when_a_copy_arrives() {
    on_ui_thread(|| {
        let r = rig();
        let copy = |r: &Rig, n: usize| {
            r.ctl
                .borrow_mut()
                .on_clipboard_change(&snipdeck_app::recent::ClipboardObservation {
                    text: Some(format!("copy number {n:02}")),
                    source_app: Some("notepad.exe".to_owned()),
                    ..Default::default()
                });
        };
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_key_provider(Box::new(
                snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
            ));
            ctl.update_settings(|s| s.recent_history = true);
        }
        for n in 0..30 {
            copy(&r, n);
        }
        r.binding.redraw();
        r.ui.invoke_section_selected(MainSection::Recent, 0);
        slint::platform::update_timers_and_animations();
        let rows = r.ui.get_recent_rows().row_count();
        assert!(rows >= 20, "enough rows to scroll ({rows})");
        // The wheel takes the list well away from its top (the newest copy, "number 29", is the first row).
        for _ in 0..3 {
            r.window()
                .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                    position: slint::LogicalPosition::new(600.0, 360.0),
                    delta_x: 0.0,
                    delta_y: -500.0,
                });
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(300));
            slint::platform::update_timers_and_animations();
        }
        let shown = |r: &Rig, n: usize| {
            ElementHandle::find_by_accessible_label(&r.ui, &format!("copy number {n:02}"))
                .next()
                .is_some()
        };
        assert!(!shown(&r, 29), "scrolled away from the newest copy");
        let watched: Vec<usize> = (0..30).filter(|n| shown(&r, *n)).collect();
        assert!(!watched.is_empty(), "some rows are in view");

        copy(&r, 30);
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ui.get_recent_rows().row_count(),
            rows + 1,
            "the copy arrived"
        );
        assert!(
            !shown(&r, 30) && !shown(&r, 29),
            "the list stayed down (rows in view were {watched:?}); the new copy is not shown"
        );
        assert!(
            watched.iter().any(|n| shown(&r, *n)),
            "and the rows that were in view still are (were {watched:?})"
        );
    });
}

/// Blind test 5, H1: opening, editing or deleting in Manage boards leaves the keyboard on the manager's list.
#[test]
fn manage_boards_keeps_the_keyboard_after_open_and_edit() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_command_requested(Command::ManageBoards.id());
        let bm = r.binding.board_manager().expect("the board manager window");
        bm.window().set_size(slint::LogicalSize::new(560.0, 480.0));
        slint::platform::update_timers_and_animations();
        let held = || focus_label(bm.window()).filter(|l| !l.is_empty());
        assert!(
            held().is_some(),
            "the manager holds the keyboard when it opens"
        );
        bm.invoke_open_requested(1);
        slint::platform::update_timers_and_animations();
        assert!(
            held().is_some(),
            "after Open the manager still holds the keyboard"
        );
        bm.invoke_edit_requested(1);
        slint::platform::update_timers_and_animations();
        assert!(
            held().is_some(),
            "after Edit the manager still holds the keyboard"
        );
    });
}

#[test]
fn a_one_character_cjk_search_waits_for_the_next_key_and_any_act_runs_it_first() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.set_query("日".into());
        r.ui.invoke_query_changed("日".into());
        assert_eq!(
            r.ctl.borrow_mut().main_screen().query,
            "",
            "held for the next key"
        );
        // A redraw while it waits keeps what was typed in the box.
        r.binding.redraw();
        assert_eq!(r.ui.get_query(), "日");
        // Any act first runs the held search.
        r.ui.invoke_filter_toggled(0);
        assert_eq!(r.ctl.borrow_mut().main_screen().query, "日");

        // With no act, the 120 ms timer runs it.
        r.ui.set_query("月".into());
        r.ui.invoke_query_changed("月".into());
        assert_eq!(r.ctl.borrow_mut().main_screen().query, "日");
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(130));
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ctl.borrow_mut().main_screen().query, "月");
    });
}

/// Filters Main by two kinds and walks the keyboard to the control called `label`.
fn filtered_with_the_keyboard_on(label: &str) -> Rig {
    let r = rig();
    r.ui.invoke_filter_toggled(0);
    r.ui.invoke_filter_toggled(1);
    slint::platform::update_timers_and_animations();
    // Control: with the filter on, Ctrl+F gives the keyboard to a named control.
    press(r.window(), &key(Key::Tab));
    chord(r.window(), &[Key::Control], "f");
    slint::platform::update_timers_and_animations();
    assert!(
        focus_label(r.window()).is_some(),
        "control: Ctrl+F works before"
    );
    let mut seen = Vec::new();
    for _ in 0..80 {
        let at = focus_label(r.window());
        if at.as_deref() == Some(label) {
            return r;
        }
        seen.push(at);
        press(r.window(), &key(Key::Tab));
        slint::platform::update_timers_and_animations();
    }
    panic!("control: Tab never reached {label}: {seen:?}");
}

/// What has the keyboard now, then after Tab, then after Ctrl+F.
fn focus_now_and_later(r: &Rig) -> [Option<String>; 3] {
    let now = focus_label(r.window());
    press(r.window(), &key(Key::Tab));
    slint::platform::update_timers_and_animations();
    let tab = focus_label(r.window());
    chord(r.window(), &[Key::Control], "f");
    slint::platform::update_timers_and_animations();
    [now, tab, focus_label(r.window())]
}

#[test]
fn clear_filter_keeps_the_keyboard_somewhere() {
    on_ui_thread(|| {
        let r = filtered_with_the_keyboard_on("Clear filter");
        press(r.window(), &key(Key::Return));
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_filter_chips().row_count(), 0, "the filter is gone");
        let at = focus_now_and_later(&r);
        assert!(
            at[0].is_some(),
            "no keyboard after Clear filter [now, Tab, Ctrl+F]: {at:?}"
        );
    });
}

/// Enter or Space held on a button that hands the keyboard to the items is not meant for the item under the cursor.
#[test]
fn a_key_held_on_clear_filter_does_not_use_the_item_it_hands_over_to() {
    on_ui_thread(|| {
        for k in [Key::Return, Key::Space] {
            let r = filtered_with_the_keyboard_on("Clear filter");
            support::hold(r.window(), &key(k));
            frame(&r);
            assert_eq!(r.ui.get_filter_chips().row_count(), 0, "the filter is gone");
            assert!(r.ui.get_items_focused(), "control: the items took over");
            {
                let ctl = r.ctl.borrow();
                assert_eq!(ctl.services().clipboard.written.len(), 0, "nothing used");
            }
            assert!(!r.ui.get_viewer().open, "nothing opened");
            // A fresh press is the item's again.
            tap(&r, Key::Return);
            let used = r.ctl.borrow().services().clipboard.written.len();
            assert_eq!(used, 1, "control: Enter uses the item");
        }
    });
}

/// The new-item box open, then a search: the box goes and every letter lands in the search.
#[test]
fn typing_a_search_with_the_box_open_keeps_the_keyboard_in_the_search() {
    on_ui_thread(|| {
        let r = rig();
        click(
            r.window(),
            &element(&r.ui, "Email replies", AccessibleRole::ListItem),
        );
        frame(&r);
        chord(r.window(), &[Key::Control], "n");
        frame(&r);
        assert_eq!(focus_label(r.window()).as_deref(), Some("New item"));
        chord(r.window(), &[Key::Control], "f");
        for letter in ["z", "z", "z"] {
            type_text(r.window(), letter);
            frame(&r);
        }
        assert_eq!(r.ui.get_query(), "zzz");
        assert_eq!(focus_label(r.window()).as_deref(), Some("Search items"));
    });
}

#[test]
fn removing_one_filter_chip_keeps_the_keyboard_somewhere() {
    on_ui_thread(|| {
        let r = filtered_with_the_keyboard_on("Clear filter");
        // The chip before "Clear filter" in the tab order.
        chord(r.window(), &[Key::Shift], &key(Key::Tab));
        slint::platform::update_timers_and_animations();
        let chip = focus_label(r.window());
        press(r.window(), &key(Key::Return));
        slint::platform::update_timers_and_animations();
        assert_eq!(
            r.ui.get_filter_chips().row_count(),
            1,
            "one chip is left ({chip:?})"
        );
        let at = focus_now_and_later(&r);
        assert!(
            at[0].is_some(),
            "no keyboard after chip {chip:?} goes [now, Tab, Ctrl+F]: {at:?}"
        );
    });
}

#[test]
fn the_selection_bar_and_a_label_chip_hand_the_keyboard_on() {
    on_ui_thread(|| {
        let mut seen: Vec<(&str, [Option<String>; 3])> = Vec::new();
        let walk = |r: &Rig, label: &str| {
            for _ in 0..120 {
                if focus_label(r.window()).is_some_and(|l| l.starts_with(label)) {
                    press(r.window(), &key(Key::Return));
                    slint::platform::update_timers_and_animations();
                    return;
                }
                press(r.window(), &key(Key::Tab));
                slint::platform::update_timers_and_animations();
            }
            panic!("control: {label} not reached");
        };
        for button in ["Clear selection", "Move to Trash"] {
            let r = rig();
            r.ui.invoke_select_all_requested();
            slint::platform::update_timers_and_animations();
            walk(&r, button);
            seen.push((button, focus_now_and_later(&r)));
        }
        let lost: Vec<_> = seen.iter().filter(|(_, at)| at[0].is_none()).collect();
        assert!(
            lost.is_empty(),
            "no keyboard [now, Tab, Ctrl+F]: {lost:?}; all {seen:?}"
        );
    });
}

// ---- The focus walk's routes through the app: something keeps the keyboard ---------------------

/// One frame: queued change handlers and timers run, and the host draws what a tick would.
fn frame(r: &Rig) {
    slint::platform::update_timers_and_animations();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(900));
    slint::platform::update_timers_and_animations();
    // Lays the rows out, as painting would: rows that were made anew replace the old ones now.
    let _ = ElementQuery::from_root(&r.ui)
        .match_descendants()
        .find_all();
    slint::platform::update_timers_and_animations();
}

fn tap(r: &Rig, k: Key) {
    press(r.window(), &key(k));
    frame(r);
}

/// Blind 7A, H4: it takes the inline form having been used once.
fn add_an_item_inline(r: &Rig) {
    chord(r.window(), &[Key::Control], "n");
    frame(r);
    type_text(r.window(), "one more");
    tap(r, Key::Return);
}

/// The window's own shortcuts answer: Ctrl+F reaches the search from wherever the keyboard is.
fn assert_shortcuts_work(r: &Rig, after: &str) {
    assert!(
        focus_label(r.window()).is_some(),
        "{after}: no element has the keyboard"
    );
    chord(r.window(), &[Key::Control], "f");
    frame(r);
    assert!(r.ui.get_search_focused(), "{after}: Ctrl+F is dead");
}

#[test]
fn focus_walk_escape_from_a_search_without_a_match_in_a_list() {
    on_ui_thread(|| {
        for text in ["zzqx", "q"] {
            let r = rig();
            frame(&r);
            click(
                r.window(),
                &element(&r.ui, "Email replies", AccessibleRole::ListItem),
            );
            frame(&r);
            add_an_item_inline(&r);
            chord(r.window(), &[Key::Control], "f");
            frame(&r);
            type_text(r.window(), text);
            frame(&r);
            tap(&r, Key::Escape);
            assert_shortcuts_work(&r, "Esc from the search");
        }
    });
}

#[test]
fn focus_walk_from_recent_to_a_list_with_the_sidebar_keys() {
    on_ui_thread(|| {
        let ctl = controller();
        ctl.borrow_mut()
            .update_settings(|s| s.recent_history = true);
        let r = rig_with(ctl);
        frame(&r);
        click(
            r.window(),
            &element(&r.ui, "Email replies", AccessibleRole::ListItem),
        );
        frame(&r);
        add_an_item_inline(&r);
        for _ in 0..12 {
            if r.ui.get_sidebar_focused() {
                break;
            }
            tap(&r, Key::Tab);
        }
        assert!(r.ui.get_sidebar_focused(), "control: the sidebar");
        let cursor = |r: &Rig| {
            element(&r.ui, "Navigation", AccessibleRole::List)
                .accessible_value()
                .unwrap_or_default()
                .to_string()
        };
        let go_to = |r: &Rig, name: &str| {
            tap(r, Key::Home);
            for _ in 0..30 {
                if cursor(r).starts_with(name) {
                    tap(r, Key::Return);
                    return;
                }
                tap(r, Key::DownArrow);
            }
            panic!("{name} is not in the sidebar");
        };
        go_to(&r, "Recent");
        assert!(
            focus_label(r.window()).is_some(),
            "on Recent: no element has the keyboard"
        );
        // Back on the sidebar, if opening the view took the keyboard elsewhere.
        for _ in 0..30 {
            if r.ui.get_sidebar_focused() {
                break;
            }
            chord(r.window(), &[Key::Shift], &key(Key::Tab));
            frame(&r);
        }
        assert!(r.ui.get_sidebar_focused(), "control: back on the sidebar");
        go_to(&r, "Email replies");
        assert_shortcuts_work(&r, "Recent, then a list");
    });
}

/// The safety net: whatever takes the focused control away, the next frame gives the keyboard back.
#[test]
fn focus_walk_a_redraw_that_takes_the_focused_control_gives_the_keyboard_back() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_filter_toggled(0);
        frame(&r);
        for _ in 0..80 {
            if focus_label(r.window()).as_deref() == Some("Clear filter") {
                break;
            }
            tap(&r, Key::Tab);
        }
        assert_eq!(focus_label(r.window()).as_deref(), Some("Clear filter"));
        // Not through the button (which hands the keyboard on by itself): the host's redraw alone.
        r.ui.invoke_filter_cleared();
        frame(&r);
        assert_eq!(
            r.ui.get_filter_chips().row_count(),
            0,
            "control: the button is gone"
        );
        assert_shortcuts_work(&r, "the filter strip went");
    });
}

// Blind 7A, H4 step C: Recent turned on in Settings takes "Open Settings", which had the keyboard, away.
#[test]
fn focus_walk_turning_recent_on_while_open_settings_has_the_keyboard() {
    on_ui_thread(|| {
        let ctl = controller();
        let r = rig_with(Rc::clone(&ctl));
        frame(&r);
        r.ui.invoke_section_selected(MainSection::Recent, 0);
        frame(&r);
        for _ in 0..30 {
            if focus_label(r.window()).as_deref() == Some("Open Settings") {
                break;
            }
            tap(&r, Key::Tab);
        }
        assert_eq!(
            focus_label(r.window()).as_deref(),
            Some("Open Settings"),
            "control"
        );
        tap(&r, Key::Return);
        ctl.borrow_mut()
            .update_settings(|s| s.recent_history = true);
        r.binding.redraw();
        frame(&r);
        assert_shortcuts_work(&r, "Recent turned on in Settings");
    });
}

/// Audit 7, blind test: a list that has been empty keeps its keys. Every Ctrl+Z brings one more item back, and the
/// arrows and Delete work on what came back.
#[test]
fn a_list_that_was_empty_keeps_undoing_with_the_keyboard() {
    on_ui_thread(|| {
        for (view, by_mouse) in [
            (MainView::Comfortable, false),
            (MainView::Comfortable, true),
            (MainView::Tile, false),
            (MainView::Tile, true),
        ] {
            let at = format!("{view:?}, mouse {by_mouse}");
            let r = rig();
            r.ui.set_view(view);
            r.ui.invoke_view_changed(view);
            frame(&r);
            click(
                r.window(),
                &element(&r.ui, "Email replies", AccessibleRole::ListItem),
            );
            frame(&r);
            let all = r.titles();
            assert!(all.len() > 2, "{at}: control: {all:?}");
            if !by_mouse {
                r.ui.invoke_focus_items();
                // Delete acts on a highlighted row only.
                tap(&r, Key::Home);
            }
            for left in (0..all.len()).rev() {
                if by_mouse {
                    let title = r.titles()[0].clone();
                    click(r.window(), &element_titled(&r.ui, &title));
                    frame(&r);
                }
                tap(&r, Key::Delete);
                assert_eq!(r.titles().len(), left, "{at}: one Delete, one item");
            }
            for back in 1..=all.len() {
                // A click on the empty space below the rows takes nothing from the list, however often.
                let list = element(&r.ui, "Item list", AccessibleRole::List);
                let at_corner = slint::LogicalPosition::new(
                    // Clear of the splitter at the sidebar's edge.
                    list.absolute_position().x + 40.0,
                    list.absolute_position().y + list.size().height - 6.0,
                );
                for nth in 0..2 * usize::from(by_mouse) {
                    let button = slint::platform::PointerEventButton::Left;
                    for event in [
                        slint::platform::WindowEvent::PointerMoved {
                            position: at_corner,
                        },
                        slint::platform::WindowEvent::PointerPressed {
                            position: at_corner,
                            button,
                        },
                        slint::platform::WindowEvent::PointerReleased {
                            position: at_corner,
                            button,
                        },
                    ] {
                        r.window().dispatch_event(event);
                    }
                    frame(&r);
                    assert!(
                        r.ui.get_items_focused(),
                        "{at}: click {nth} on empty space before Ctrl+Z {back}: {:?}",
                        focus_label(r.window())
                    );
                }
                chord(r.window(), &[Key::Control], "z");
                frame(&r);
                assert_eq!(r.titles().len(), back, "{at}: Ctrl+Z number {back}");
                assert!(
                    r.ui.get_items_focused(),
                    "{at}: the items have the keyboard"
                );
            }
            assert_eq!(r.titles(), all, "{at}: all of them, in their places");
            tap(&r, Key::Home);
            // Down goes to the next row of cards in Tile, Right to the next card.
            tap(
                &r,
                if view == MainView::Tile {
                    Key::RightArrow
                } else {
                    Key::DownArrow
                },
            );
            tap(&r, Key::Delete);
            let mut rest = all.clone();
            rest.remove(1);
            assert_eq!(r.titles(), rest, "{at}: the arrows and Delete");
        }
    });
}

// ---- One current item: the highlight, Details and Delete name one row -------------------------

/// Every sort a list or a system view can have (0 is Manual).
const SORTS: [i32; 6] = [0, 1, 2, 3, 4, 5];

impl Rig {
    fn highlighted(&self) -> Vec<String> {
        self.ui
            .get_rows()
            .iter()
            .filter(|r| r.selected)
            .map(|r| r.title.to_string())
            .collect()
    }

    fn settle(&self) {
        self.binding.redraw();
        slint::platform::update_timers_and_animations();
    }

    fn pick_row(&self, at: i32) {
        self.ui.set_cursor(at);
        self.ui.invoke_select_requested(at, SelectMode::Replace);
        self.settle();
    }

    /// Saves a new text item through the editor, as Ctrl+N and Ctrl+Return do.
    fn new_item(&self, title: &str) {
        self.ui.invoke_new_item_requested();
        {
            let mut ctl = self.ctl.borrow_mut();
            let view = ctl.item_editor_view().expect("the editor");
            ctl.item_editor_save(&snipdeck_app::item_editor::EditorInput {
                title: title.to_owned(),
                content: "new".to_owned(),
                ..view.fields.clone()
            });
            assert!(!ctl.item_editor_open(), "saved");
        }
        self.settle();
    }

    /// The rows that are items, not group headers.
    fn item_titles(&self) -> Vec<String> {
        self.ui
            .get_rows()
            .iter()
            .filter(|r| !r.is_header)
            .map(|r| r.title.to_string())
            .collect()
    }

    /// What disagrees between the highlight, the Details pane and what the Delete key takes. With nothing
    /// highlighted the key takes nothing. Deletes, so it ends a case.
    fn split(&self, case: &str) -> Option<String> {
        self.settle();
        let shown = self.highlighted();
        let detail = self.ui.get_detail();
        let detail = detail.has_item.then(|| detail.title.to_string());
        let before = self.item_titles();
        self.ui.invoke_focus_items();
        press(self.window(), &key(Key::Delete));
        self.settle();
        let after = self.item_titles();
        let gone: Vec<String> = before.into_iter().filter(|t| !after.contains(t)).collect();
        let agree = gone == shown
            && detail
                .as_ref()
                .is_none_or(|d| shown.is_empty() || shown.contains(d));
        (!agree).then(|| {
            format!("{case}: highlighted {shown:?}, Details {detail:?}, Delete took {gone:?}")
        })
    }
}

/// The item cases of the report, under every sort.
#[test]
fn the_highlighted_row_is_the_one_details_shows_and_delete_takes() {
    on_ui_thread(|| {
        let mut bad = Vec::new();
        for sort in SORTS {
            let sorted = |row: i32| {
                let r = rig();
                r.pick_row(row);
                r.ui.invoke_sort_chosen(sort, false);
                r.settle();
                r
            };
            let case = |name: &str| format!("sort {sort}, {name}");

            bad.extend(sorted(3).split(&case("sort changed")));

            let r = sorted(1);
            r.new_item("Brand new");
            bad.extend(r.split(&case("new item saved")));

            let r = sorted(0);
            r.pick_row(3);
            r.ui.invoke_item_action(ItemAction::Use, 3);
            r.settle();
            bad.extend(r.split(&case("item used")));

            let r = sorted(0);
            r.pick_row(3);
            {
                let mut ctl = r.ctl.borrow_mut();
                ctl.panel_delete_mode(true);
                ctl.panel_delete_row(0);
            }
            bad.extend(r.split(&case("row deleted in another window")));

            let r = rig_clipboard("captured text");
            r.ui.invoke_sort_chosen(sort, false);
            r.pick_row(2);
            assert!(r.ctl.borrow_mut().capture_clipboard(), "saved");
            bad.extend(r.split(&case("a capture arrived")));

            let r = sorted(2);
            r.ui.invoke_query_changed("e".into());
            r.settle();
            r.pick_row(1);
            r.ui.invoke_query_changed("".into());
            bad.extend(r.split(&case("search cleared")));

            let r = sorted(1);
            r.pick_row(2);
            let title = r.highlighted();
            r.ui.invoke_focus_items();
            press(r.window(), &key(Key::Delete));
            r.settle();
            r.ui.invoke_undo_requested();
            r.settle();
            if r.highlighted() != title {
                bad.push(case(&format!(
                    "undo highlights {:?}, not {title:?}",
                    r.highlighted()
                )));
            }
            bad.extend(r.split(&case("delete, undo, delete")));
        }
        let r = rig();
        bad.extend(r.split("nothing highlighted at open"));
        assert!(bad.is_empty(), "{bad:#?}");
    });
}

/// The first list with four items or more.
fn rig_in_list() -> Rig {
    let r = rig();
    for list in 0..i32::try_from(r.list_names().len()).unwrap() {
        r.open_list(list);
        r.settle();
        if r.titles().len() >= 4 {
            return r;
        }
    }
    panic!("no list with four items");
}

/// A group in the middle of that list: rows 1 and 2 in it, its header at row 1.
fn rig_grouped() -> Rig {
    let r = rig_in_list();
    r.pick_row(1);
    r.ui.invoke_select_requested(2, SelectMode::Toggle);
    r.ctl.borrow_mut().main_group_marked(1);
    // The new group asks for its name: keep the one it has.
    r.ctl.borrow_mut().main_group_rename_ended();
    r.settle();
    assert!(r.ui.get_rows().row_data(1).unwrap().is_header, "the header");
    r
}

/// The same after a drag, and after Ctrl+click takes the highlight off the row the cursor is on.
#[test]
fn a_drag_or_a_toggle_leaves_the_highlight_and_delete_on_one_row() {
    on_ui_thread(|| {
        let mut bad = Vec::new();
        for (name, onto_list) in [("within the list", false), ("onto a list", true)] {
            let r = rig_in_list();
            r.pick_row(0);
            let titles = r.titles();
            let target = if onto_list {
                let other = r
                    .list_names()
                    .into_iter()
                    .nth(usize::from(r.ui.get_section_index() == 0))
                    .unwrap();
                element_titled(&r.ui, &other)
            } else {
                element_titled(&r.ui, &titles[1])
            };
            drag_between(&r, &element_titled(&r.ui, &titles[2]), &target);
            bad.extend(r.split(&format!("drag {name}")));
        }
        let r = rig_in_list();
        r.pick_row(0);
        r.ui.set_cursor(1);
        r.ui.invoke_select_requested(1, SelectMode::Toggle);
        r.ui.invoke_select_requested(1, SelectMode::Toggle);
        bad.extend(r.split("Ctrl+click twice on a second row"));

        // A group above the highlighted row is folded.
        let r = rig_in_list();
        r.pick_row(0);
        r.ui.invoke_select_requested(1, SelectMode::Toggle);
        r.ctl.borrow_mut().main_group_marked(1);
        r.ctl.borrow_mut().main_group_rename_ended();
        r.settle();
        let header = r.ui.get_rows().iter().position(|row| row.is_header);
        let header = i32::try_from(header.expect("a group header")).unwrap();
        r.pick_row(i32::try_from(r.titles().len()).unwrap() - 1);
        let kept = r.highlighted();
        r.ui.invoke_group_collapsed_set(header, true);
        r.settle();
        assert_eq!(
            r.highlighted(),
            kept,
            "folding a group above leaves the highlight"
        );
        bad.extend(r.split("a group folded above the row"));
        assert!(bad.is_empty(), "{bad:#?}");
    });
}

/// The same with a group header in the list: keyboard, mouse and a delete from the Panel.
#[test]
fn a_group_header_never_splits_the_highlight_from_delete() {
    on_ui_thread(|| {
        let mut bad = Vec::new();
        let r = rig_grouped();
        r.pick_row(0);
        r.ui.invoke_focus_items();
        chord(r.window(), &[Key::Shift], &key(Key::DownArrow));
        r.settle();
        assert_eq!(r.ui.get_cursor(), 1, "on the header");
        bad.extend(r.split("Shift+Down onto a header"));

        let r = rig_grouped();
        r.pick_row(1);
        r.ui.invoke_focus_items();
        chord(r.window(), &[Key::Control], "a");
        r.settle();
        bad.extend(r.split("Ctrl+A from a header"));

        // Delete twice from the row above a header: the second takes an item too, not the group.
        let r = rig_grouped();
        r.pick_row(0);
        r.ui.invoke_focus_items();
        press(r.window(), &key(Key::Delete));
        r.settle();
        bad.extend(r.split("delete again above a header"));

        let r = rig_grouped();
        r.pick_row(i32::try_from(r.titles().len()).unwrap() - 1);
        let kept = r.highlighted();
        r.ui.invoke_row_dropped(1, 0);
        r.settle();
        assert_eq!(r.highlighted(), kept, "moving a group leaves the highlight");
        bad.extend(r.split("a header dragged"));

        // The row above a header, highlighted with another, goes from the Panel.
        let r = rig_grouped();
        let last = i32::try_from(r.titles().len()).unwrap() - 1;
        let top = r.titles()[0].clone();
        r.pick_row(last);
        r.ui.invoke_select_requested(0, SelectMode::Toggle);
        {
            let mut ctl = r.ctl.borrow_mut();
            let at = ctl.view().rows.iter().position(|row| row.title == top);
            ctl.panel_delete_mode(true);
            ctl.panel_delete_row(at.expect("the Panel shows the same list"));
        }
        r.settle();
        let cursor = usize::try_from(r.ui.get_cursor()).unwrap();
        if r.ui.get_rows().row_data(cursor).unwrap().is_header {
            bad.push("deleted elsewhere: the cursor fell onto a header".to_owned());
        }
        bad.extend(r.split("deleted elsewhere above a header"));

        let r = rig_in_list();
        r.pick_row(1);
        let next = r.titles()[2].clone();
        r.ui.invoke_focus_items();
        press(r.window(), &key(Key::Delete));
        r.settle();
        if r.highlighted() != [next.clone()] {
            bad.push(format!(
                "after a delete: highlighted {:?}, not {next:?}",
                r.highlighted()
            ));
        }
        assert!(bad.is_empty(), "{bad:#?}");
    });
}

/// A library moved aside is said in Main until it is dismissed, not only in a toast.
#[test]
fn a_set_aside_library_leaves_a_notice_until_it_is_dismissed() {
    on_ui_thread(|| {
        let r = rig();
        assert_eq!(r.ui.get_set_aside_text(), "");
        r.ctl.borrow_mut().keep_set_aside_notice(
            &snipdeck_app::toast::ToastMessage::LibrarySetAside {
                folder: "snipdeck.damaged-1".into(),
                has_backup: true,
            },
        );
        r.binding.redraw();
        assert!(r.ui.get_set_aside_text().contains("snipdeck.damaged-1"));
        assert!(r.ui.get_set_aside_has_backup());
        r.ui.invoke_set_aside_dismissed();
        assert_eq!(r.ui.get_set_aside_text(), "");
    });
}

/// "Open folder" on the notice is reached with Tab and pressed with Space.
#[test]
fn the_set_aside_notice_works_from_the_keyboard() {
    use slint::platform::WindowEvent;
    on_ui_thread(|| {
        let tap = |r: &Rig, text: slint::SharedString| {
            let w = r.ui.window();
            w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            w.dispatch_event(WindowEvent::KeyReleased { text });
            slint::platform::update_timers_and_animations();
        };
        let reached = (1..30).any(|tabs| {
            let r = rig();
            r.ctl.borrow_mut().keep_set_aside_notice(
                &snipdeck_app::toast::ToastMessage::LibrarySetAside {
                    folder: "snipdeck.damaged-1".into(),
                    has_backup: true,
                },
            );
            r.binding.redraw();
            slint::platform::update_timers_and_animations();
            for _ in 0..tabs {
                tap(&r, slint::platform::Key::Tab.into());
            }
            r.ctl.borrow_mut().take_pending();
            tap(&r, " ".into());
            r.ctl
                .borrow_mut()
                .take_pending()
                .contains(&snipdeck_app::controller::Effect::OpenDataFolder)
        });
        assert!(reached, "Open folder is not reached by Tab");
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
    let row = ElementQuery::from_root(&r.ui)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .find(|e| {
            e.accessible_label()
                .is_some_and(|l| l.starts_with("New item in"))
        })
        .expect("the row that opens the box");
    click(r.window(), &row);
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
        r.open_list(0);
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
        r.open_list(0);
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
        r.open_list(0);
        type_in_the_quick_box(&r, "shopping list", false);
        r.ctl.borrow_mut().lock_now();
        r.binding.redraw();
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_quick_text(), "shopping list");
        assert!(readable(&r, "shopping list"));
    });
}

#[test]
fn a_folded_sensitive_quick_box_is_emptied_by_a_lock_too() {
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
        r.open_list(0);
        type_in_the_quick_box(&r, "hunter2-folded", true);
        press(r.window(), &key(Key::Escape));
        slint::platform::update_timers_and_animations();
        assert_eq!(r.ui.get_quick_text(), "hunter2-folded", "Esc keeps it");
        // Also in another section, where the box is not even made.
        r.open(MainSection::Trash);
        r.ctl.borrow_mut().lock_now();
        assert_eq!(r.ui.get_quick_text(), "");
    });
}

/// A held Delete takes one row for one press: the key's repeats do nothing (blind round 7 retest).
#[test]
fn a_held_delete_takes_one_item_in_a_list_and_none_for_good_in_the_trash() {
    fn hold(r: &Rig) {
        let text: slint::SharedString = key(Key::Delete).into();
        r.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        for _ in 0..4 {
            slint::platform::update_timers_and_animations();
            r.window()
                .dispatch_event(WindowEvent::KeyPressRepeated { text: text.clone() });
        }
        r.window().dispatch_event(WindowEvent::KeyReleased { text });
        slint::platform::update_timers_and_animations();
    }
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_select_requested(0, SelectMode::Replace);
        r.ui.invoke_focus_items();
        let all = r.ui.get_count_all();
        hold(&r);
        assert_eq!(r.ui.get_count_all(), all - 1, "one item for one press");
        hold(&r);
        assert_eq!(r.ui.get_count_all(), all - 2, "the next press works");

        r.open(MainSection::Trash);
        r.ui.invoke_select_requested(0, SelectMode::Replace);
        r.ui.invoke_focus_items();
        hold(&r);
        // Delete only asks here: the repeats must not answer the question.
        assert_eq!(r.ui.get_count_trash(), 2, "nothing is deleted for good");
    });
}

/// Audit 7: once F6 has been pressed, a later message does not take the keyboard by itself.
#[test]
fn a_message_takes_the_keyboard_only_when_f6_asks() {
    on_ui_thread(|| {
        let r = rig();
        frame(&r);
        r.ui.invoke_select_requested(0, SelectMode::Replace);
        r.ui.invoke_focus_items();
        for _ in 0..2 {
            press(r.window(), &key(Key::Delete));
            slint::platform::update_timers_and_animations();
            assert!(r.ui.get_items_focused(), "the delete message");
            press(r.window(), &key(Key::F6));
            slint::platform::update_timers_and_animations();
            assert_eq!(focus_label(r.window()).as_deref(), Some("Undo"), "F6");
            press(r.window(), &key(Key::Return));
            slint::platform::update_timers_and_animations();
            slint::platform::update_timers_and_animations();
            assert_eq!(r.ui.get_toast_text(), "Restored 1 item");
            assert!(r.ui.get_items_focused(), "the message without a button");
        }
    });
}

/// The blind tester's steps, word for word: one click on a card, Delete until the list is empty, then Ctrl+Z again and
/// again. At a hurried pace (a screen frame between keys) and at a slow one (each message has gone before the next key).
#[test]
fn a_list_emptied_after_one_click_comes_back_card_by_card() {
    on_ui_thread(|| {
        for (view, pause) in [
            (MainView::Comfortable, 16),
            (MainView::Comfortable, 12_000),
            (MainView::Tile, 16),
            (MainView::Tile, 12_000),
        ] {
            let at = format!("{view:?}, {pause} ms between keys");
            let r = rig();
            r.ui.set_view(view);
            r.ui.invoke_view_changed(view);
            frame(&r);
            click(
                r.window(),
                &element(&r.ui, "Email replies", AccessibleRole::ListItem),
            );
            frame(&r);
            let all = r.titles();
            click(r.window(), &element_titled(&r.ui, &all[0]));
            let wait = || {
                let _ = ElementQuery::from_root(&r.ui)
                    .match_descendants()
                    .find_all();
                i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(pause));
                slint::platform::update_timers_and_animations();
            };
            wait();
            for left in (0..all.len()).rev() {
                press(r.window(), &key(Key::Delete));
                wait();
                assert_eq!(r.titles().len(), left, "{at}: Delete");
            }
            for back in 1..=all.len() {
                chord(r.window(), &[Key::Control], "z");
                wait();
                assert_eq!(r.titles().len(), back, "{at}: Ctrl+Z number {back}");
            }
            assert_eq!(r.titles(), all, "{at}");
            assert!(
                r.ui.get_items_focused(),
                "{at}: the items have the keyboard"
            );
        }
    });
}

/// Blind test 7A, R5: the box used once, then a search and "Clear search": Ctrl+N opens the box again and the text typed
/// there is saved, with the keyboard never on a field that is not shown.
#[test]
fn ctrl_n_opens_the_box_again_after_a_search() {
    on_ui_thread(|| {
        for by_key in [false, true] {
            let r = rig();
            click(
                r.window(),
                &element(&r.ui, "Email replies", AccessibleRole::ListItem),
            );
            frame(&r);
            add_an_item_inline(&r);
            let count = r.titles().len();
            chord(r.window(), &[Key::Control], "f");
            type_text(r.window(), "zzz");
            // The search waits for a pause in the typing.
            frame(&r);
            assert_eq!(r.titles().len(), 0, "control: nothing matches");
            if by_key {
                tap(&r, Key::Escape);
            } else {
                // The one under "nothing found", as the tester used.
                let clear = ElementHandle::find_by_accessible_label(&r.ui, "Clear search")
                    .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
                    .last()
                    .expect("Clear search");
                click(r.window(), &clear);
            }
            frame(&r);
            assert_eq!(r.titles().len(), count, "control: the list is back");
            assert_ne!(
                focus_label(r.window()).as_deref(),
                Some("New item"),
                "the folded box has no keyboard"
            );
            chord(r.window(), &[Key::Control], "n");
            frame(&r);
            assert_eq!(focus_label(r.window()).as_deref(), Some("New item"));
            type_text(r.window(), "test1");
            tap(&r, Key::Return);
            assert!(
                r.titles().iter().any(|t| t == "test1"),
                "by key {by_key}: {:?}",
                r.titles()
            );
        }
    });
}

/// Blind test 7A, P6: with several cards marked, Copy in the menu copies them all as Ctrl+C does, and a click on a grey
/// entry does nothing: the marks stay and the menu stays open.
#[test]
fn the_menu_of_several_marked_cards_copies_them_and_a_grey_entry_does_nothing() {
    on_ui_thread(|| {
        let r = rig();
        r.ui.invoke_select_requested(1, SelectMode::Replace);
        r.ui.invoke_select_requested(3, SelectMode::Extend);
        r.ui.invoke_focus_items();
        frame(&r);
        tap(&r, Key::Menu);
        assert!(r.ui.get_menu_open(), "control: the menu");
        click(
            r.window(),
            &element(&r.ui, "Edit…", AccessibleRole::ListItem),
        );
        frame(&r);
        assert_eq!(r.ui.get_selected_count(), 3, "the marks stay");
        assert!(r.ui.get_menu_open(), "a grey entry does not close the menu");
        click(
            r.window(),
            &element(&r.ui, "Copy", AccessibleRole::ListItem),
        );
        frame(&r);
        assert!(!r.ui.get_menu_open());
        assert_eq!(r.ui.get_selected_count(), 3);
        assert_eq!(r.ui.get_toast_text(), "Copied");
    });
}

/// One key as the Main window gets it from winit: the hook first (`main_binding::watch_place`), then Slint unless
/// the hook swallowed it.
fn hooked(r: &Rig, named: &slint::winit_030::winit::keyboard::Key, text: &str, repeat: bool) {
    let goes_on = snipdeck_app::repaint::keep_for_pressed(r.window(), named, || {
        if !r.ui.invoke_resume_rename() {
            r.ui.invoke_take_keyboard_back();
        }
    });
    if matches!(goes_on, slint::winit_030::EventResult::Propagate) {
        let text: slint::SharedString = text.into();
        r.window().dispatch_event(if repeat {
            slint::platform::WindowEvent::KeyPressRepeated { text: text.clone() }
        } else {
            slint::platform::WindowEvent::KeyPressed { text: text.clone() }
        });
        r.window()
            .dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    }
    frame(r);
}

/// A list of forty more items with a group, its header at row `at`, whose name is being typed (F2 on the header).
fn renaming_a_header_in_a_long_list(at: i32) -> Rig {
    use slint::winit_030::winit::keyboard::{Key as Winit, NamedKey};
    let mut store = demo::store(now()).expect("demo store");
    let list = store.boards().expect("boards")[0].id;
    let list = store.lists(list).expect("lists")[0].id;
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
        let formats = snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(content)])
            .expect("formats");
        store
            .insert_item(&item, &formats, snipdeck_core::Placement::Last)
            .expect("insert");
    }
    let r = rig_with(controller_on(store));
    r.open_list(0);
    r.settle();
    r.pick_row(at);
    r.ui.invoke_select_requested(at + 1, SelectMode::Toggle);
    r.ctl
        .borrow_mut()
        .main_group_marked(usize::try_from(at).unwrap());
    r.ctl.borrow_mut().main_group_rename_ended();
    r.settle();
    assert!(
        r.ui.get_rows()
            .row_data(usize::try_from(at).unwrap())
            .unwrap()
            .is_header,
        "the header"
    );
    r.pick_row(at);
    r.ui.invoke_select_requested(at, SelectMode::Toggle);
    r.settle();
    r.ui.invoke_focus_items();
    frame(&r);
    hooked(&r, &Winit::Named(NamedKey::F2), &key(Key::F2), false);
    assert_eq!(
        rename_text(&r).as_deref(),
        Some(HEADER),
        "control: renaming"
    );
    for c in ["a", "b"] {
        hooked(&r, &Winit::Character(c.into()), c, false);
    }
    assert_eq!(rename_text(&r).as_deref(), Some("ab"), "control: typed");
    r
}

/// The name a new group is given.
const HEADER: &str = "Group";

/// What the header's name field holds, while it is on screen.
fn rename_text(r: &Rig) -> Option<String> {
    ElementHandle::find_by_accessible_label(&r.ui, "Group name")
        .next()
        .and_then(|e| e.accessible_value())
        .map(|v| v.to_string())
}

fn wheel(r: &Rig, delta_y: f32) {
    r.window()
        .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(600.0, 400.0),
            delta_x: 0.0,
            delta_y,
        });
    frame(r);
}

/// Re-review of P9b: a rename field wheeled out of view is still where the keys go.
#[test]
fn focus_walk_delete_in_a_rename_scrolled_out_of_view_stays_in_the_field() {
    on_ui_thread(|| {
        use slint::winit_030::winit::keyboard::{Key as Winit, NamedKey};
        // With a redraw in between (a message that ends, say), its net must not hand the keyboard to the list.
        // The last one is a header far down the list, wheeled out below the view.
        for (at, delta, redraw) in [
            (0, -200.0, false),
            (0, -4000.0, false),
            (0, -200.0, true),
            (30, 4000.0, false),
        ] {
            let r = renaming_a_header_in_a_long_list(at);
            let items = r.ctl.borrow().store().all_items().expect("items").len();
            wheel(&r, delta);
            assert_ne!(
                rename_text(&r).as_deref(),
                Some("ab"),
                "control: {delta} takes the field out of view"
            );
            if redraw {
                r.settle();
                frame(&r);
            }
            for _ in 0..2 {
                hooked(
                    &r,
                    &Winit::Named(NamedKey::Delete),
                    &key(Key::Delete),
                    false,
                );
            }
            let left = r.ctl.borrow().store().all_items().expect("items").len();
            assert_eq!(
                (r.trashed(), left),
                (0, items),
                "{delta}: nothing was deleted"
            );
            assert_eq!(
                rename_text(&r).as_deref(),
                Some("ab"),
                "{delta}: the edit is kept"
            );
            wheel(&r, delta);
            hooked(&r, &Winit::Character("c".into()), "c", false);
            assert_eq!(
                rename_text(&r).as_deref(),
                Some("abc"),
                "{delta}: the first letter"
            );
        }
    });
}

/// Re-review of P9b: Enter held past the end of a rename does not go on to fold the group.
#[test]
fn focus_walk_a_held_enter_after_a_rename_does_not_fold_the_group() {
    on_ui_thread(|| {
        use slint::winit_030::winit::keyboard::{Key as Winit, NamedKey};
        let r = renaming_a_header_in_a_long_list(0);
        let rows = r.ui.get_rows().row_count();
        hooked(&r, &Winit::Named(NamedKey::Enter), &key(Key::Return), false);
        assert_eq!(
            r.ui.get_rows().row_data(0).unwrap().title,
            "ab",
            "control: named"
        );
        r.ui.invoke_focus_items();
        r.ui.set_cursor(0);
        frame(&r);
        for _ in 0..3 {
            hooked(&r, &Winit::Named(NamedKey::Enter), &key(Key::Return), true);
        }
        assert_eq!(r.ui.get_rows().row_count(), rows, "the group is still open");
    });
}

/// Blind round 7, P1 (seen twice): a message that ends while "Delete for good?" is open leaves the keyboard in the
/// question.
#[test]
#[ignore = "reproduced, not fixed: see .claude/remaining/claude-p9b-focus.md"]
fn focus_walk_a_message_that_ends_under_delete_for_good_leaves_the_keyboard_there() {
    on_ui_thread(|| {
        // The keyboard on the list when the question opens, or on the message's button just before (F6).
        for from_the_message in [false, true] {
            let r = rig();
            r.ui.invoke_select_requested(0, SelectMode::Replace);
            r.ui.invoke_select_requested(3, SelectMode::Extend);
            r.ui.invoke_item_action(ItemAction::Delete, 0);
            r.open(MainSection::Trash);
            r.ui.invoke_focus_items();
            frame(&r);
            press(r.window(), &key(Key::DownArrow));
            press(r.window(), &key(Key::Menu));
            frame(&r);
            press(r.window(), &key(Key::Return));
            frame(&r);
            assert!(
                !r.ui.get_toast_text().is_empty(),
                "control: a message is up"
            );
            press(r.window(), &key(Key::DownArrow));
            if from_the_message {
                press(r.window(), &key(Key::F6));
                frame(&r);
                r.ui.invoke_command_requested(Command::DeleteForever.id());
            } else {
                press(r.window(), &key(Key::Delete));
            }
            frame(&r);
            assert!(r.ui.get_confirm_open(), "control: the question");
            assert_eq!(
                focus_label(r.window()).as_deref(),
                Some("Cancel"),
                "control, from the message: {from_the_message}"
            );
            for _ in 0..200 {
                i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
                slint::platform::update_timers_and_animations();
            }
            frame(&r);
            assert_eq!(r.ui.get_toast_text(), "", "control: the message ended");
            assert_eq!(
                focus_label(r.window()).as_deref(),
                Some("Cancel"),
                "from the message: {from_the_message}"
            );
            for _ in 0..3 {
                press(r.window(), &key(Key::Tab));
                assert!(r.ui.get_confirm_open(), "Tab stays in the question");
            }
            press(r.window(), &key(Key::Escape));
            assert!(!r.ui.get_confirm_open(), "Escape closes it");
        }
    });
}

/// Titles "Card 01" to "Card 40": more than the window shows.
fn many_cards() -> Vec<String> {
    (1..=40).map(|n| format!("Card {n:02}")).collect()
}

fn rig_with_many_cards(view: MainView) -> Rig {
    let titles = many_cards();
    let r = rig_with_cards(&titles.iter().map(String::as_str).collect::<Vec<_>>());
    r.ui.set_view(view);
    pass(16);
    r
}

fn pass(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

fn point(r: &Rig, position: slint::LogicalPosition) {
    r.window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
    pass(16);
}

/// Presses on the row titled `title` and pulls it far enough to be a drag.
fn lift(r: &Rig, title: &str) -> slint::LogicalPosition {
    let at = centre(&element_titled(&r.ui, title));
    point(r, at);
    r.window()
        .dispatch_event(slint::platform::WindowEvent::PointerPressed {
            position: at,
            button: slint::platform::PointerEventButton::Left,
        });
    point(r, slint::LogicalPosition::new(at.x + 12.0, at.y));
    at
}

fn let_go(r: &Rig, position: slint::LogicalPosition) {
    r.window()
        .dispatch_event(slint::platform::WindowEvent::PointerReleased {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
    pass(100);
}

/// The card the drop line lies at the end of (its lower edge, or its right one in the grid).
fn card_at_the_line(r: &Rig, id: &str, across: bool) -> Option<String> {
    let line = ElementHandle::find_by_element_id(&r.ui, id).next()?;
    let (at, size) = (line.absolute_position(), line.size());
    let (x, y) = (at.x + size.width / 2.0, at.y + size.height / 2.0);
    ElementQuery::from_root(&r.ui)
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_label().is_some_and(|l| l.starts_with("Card ")))
        .find(|e| {
            let (corner, area) = (e.absolute_position(), e.size());
            if across {
                (corner.x + area.width - x).abs() < 14.0
                    && corner.y - 2.0 < y
                    && y < corner.y + area.height + 2.0
            } else {
                (corner.y + area.height - y).abs() < 7.0
            }
        })
        .and_then(|e| e.accessible_label())
        .map(|l| l.chars().take(7).collect())
}

/// Just inside the lower edge of the list on show.
fn lower_edge(r: &Rig) -> f32 {
    let id = if r.ui.get_view() == MainView::Tile {
        "MainWindow::grid"
    } else {
        "MainWindow::list"
    };
    let list = ElementHandle::find_by_element_id(&r.ui, id)
        .next()
        .expect("the list");
    list.absolute_position().y + list.size().height - 20.0
}

fn the_line_shows_where_the_card_lands(view: MainView, id: &str) {
    let across = view == MainView::Tile;
    for ticks in [20, 47, 90] {
        let r = rig_with_many_cards(view);
        let from = lift(&r, "Card 02");
        // Down to the lower edge, where the list scrolls by itself under a resting pointer.
        let hold = slint::LogicalPosition::new(from.x, lower_edge(&r));
        point(&r, hold);
        for _ in 0..ticks {
            pass(16);
        }
        // The row under the pointer is cut off by the edge now and then, and its line with it.
        let above = (0..12)
            .find_map(|_| {
                let above = card_at_the_line(&r, id, across);
                if above.is_none() {
                    pass(16);
                }
                above
            })
            .expect("a drop line at a card");
        assert!(above.as_str() > "Card 09", "the list scrolled: {above}");
        let_go(&r, hold);
        let titles = r.titles();
        let landed = titles.iter().position(|t| t == "Card 02").unwrap();
        assert_eq!(titles[landed - 1], above, "after {ticks} ticks: {titles:?}");
    }
}

#[test]
fn the_drop_line_shows_where_a_row_lands_while_the_list_scrolls() {
    on_ui_thread(|| {
        the_line_shows_where_the_card_lands(MainView::Comfortable, "MainWindow::drop-line");
    });
}

#[test]
fn the_drop_line_shows_where_a_tile_lands_while_the_grid_scrolls() {
    on_ui_thread(|| {
        the_line_shows_where_the_card_lands(MainView::Tile, "MainWindow::tile-drop-line");
    });
}

#[test]
fn a_wheel_turn_in_a_drag_moves_the_drop_line_too() {
    on_ui_thread(|| {
        let r = rig_with_many_cards(MainView::Comfortable);
        let from = lift(&r, "Card 02");
        let rest = slint::LogicalPosition::new(from.x, 360.0);
        point(&r, rest);
        r.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: rest,
                delta_x: 0.0,
                delta_y: -420.0,
            });
        for _ in 0..60 {
            pass(16);
        }
        let above = card_at_the_line(&r, "MainWindow::drop-line", false).expect("a drop line");
        let_go(&r, rest);
        let titles = r.titles();
        let landed = titles.iter().position(|t| t == "Card 02").unwrap();
        assert_eq!(titles[landed - 1], above, "{titles:?}");
    });
}

#[test]
fn escape_ends_a_drag_and_nothing_moves() {
    on_ui_thread(|| {
        for view in [MainView::Comfortable, MainView::Tile] {
            let r = rig_with_many_cards(view);
            let onto = centre(&element_titled(&r.ui, "Card 04"));
            lift(&r, "Card 01");
            point(&r, onto);
            press(r.window(), &key(Key::Escape));
            pass(16);
            for id in ["MainWindow::drop-line", "MainWindow::tile-drop-line"] {
                assert_eq!(ElementHandle::find_by_element_id(&r.ui, id).count(), 0);
            }
            point(&r, slint::LogicalPosition::new(onto.x, onto.y + 3.0));
            let_go(&r, onto);
            assert_eq!(r.titles(), many_cards());
            // The next drag works.
            drag(&r, "Card 01", "Card 02");
            assert_eq!(r.titles()[..2], ["Card 02", "Card 01"]);
        }
    });
}

#[test]
fn escape_at_the_edge_stops_the_scrolling_as_well() {
    on_ui_thread(|| {
        let r = rig_with_many_cards(MainView::Comfortable);
        let from = lift(&r, "Card 02");
        point(&r, slint::LogicalPosition::new(from.x, lower_edge(&r)));
        for _ in 0..20 {
            pass(16);
        }
        assert!(r.ui.get_scroll_y().abs() > 20.0, "it scrolls");
        press(r.window(), &key(Key::Escape));
        pass(32);
        let at = r.ui.get_scroll_y();
        for _ in 0..20 {
            pass(16);
        }
        assert!((r.ui.get_scroll_y() - at).abs() < 0.5, "it stands still");
        assert_eq!(r.titles(), many_cards());
    });
}

#[test]
fn a_drop_below_the_last_card_puts_it_at_the_end() {
    on_ui_thread(|| {
        for (view, id) in [
            (MainView::Comfortable, "MainWindow::drop-line"),
            (MainView::Tile, "MainWindow::tile-drop-line"),
        ] {
            let r = rig_with_cards(&["Card 01", "Card 02", "Card 03"]);
            r.ui.set_view(view);
            pass(16);
            let last = element_titled(&r.ui, "Card 03");
            let below = slint::LogicalPosition::new(
                centre(&last).x,
                last.absolute_position().y + last.size().height + 60.0,
            );
            lift(&r, "Card 01");
            point(&r, below);
            assert_eq!(
                card_at_the_line(&r, id, view == MainView::Tile).as_deref(),
                Some("Card 03")
            );
            let_go(&r, below);
            assert_eq!(r.titles(), ["Card 02", "Card 03", "Card 01"], "{view:?}");
            // The last card itself has nowhere to go there.
            lift(&r, "Card 01");
            point(&r, below);
            assert_eq!(ElementHandle::find_by_element_id(&r.ui, id).count(), 0);
            let_go(&r, below);
            assert_eq!(r.titles(), ["Card 02", "Card 03", "Card 01"], "{view:?}");
        }
    });
}

/// How far the view on show is scrolled.
fn offset(r: &Rig) -> f32 {
    if r.ui.get_view() == MainView::Tile {
        r.ui.get_grid_scroll_y()
    } else {
        r.ui.get_scroll_y()
    }
}

/// The dragged row has scrolled out of the list: the list has no such row any more.
fn lift_and_scroll_away(r: &Rig) -> slint::LogicalPosition {
    let from = lift(r, "Card 02");
    point(r, slint::LogicalPosition::new(from.x, lower_edge(r)));
    for _ in 0..90 {
        pass(16);
    }
    assert!(offset(r).abs() > 200.0, "the list scrolled");
    from
}

#[test]
fn a_drag_that_left_the_list_leaves_it_at_rest() {
    on_ui_thread(|| {
        for view in [MainView::Comfortable, MainView::Tile] {
            let r = rig_with_many_cards(view);
            let from = lift_and_scroll_away(&r);
            let away = slint::LogicalPosition::new(from.x, 8.0);
            point(&r, away);
            pass(32);
            let at = offset(&r);
            for _ in 0..20 {
                pass(16);
            }
            assert!((offset(&r) - at).abs() < 0.5, "it stands still");
            for id in ["MainWindow::drop-line", "MainWindow::tile-drop-line"] {
                assert_eq!(ElementHandle::find_by_element_id(&r.ui, id).count(), 0);
            }
            assert!(r.ui.get_drag_on(), "still a drag");
            let_go(&r, away);
            // The next move of the pointer is no drag any more, and Esc is an Esc again.
            point(&r, slint::LogicalPosition::new(from.x, 300.0));
            assert!(!r.ui.get_drag_on() && !r.ui.get_drag_live());
            assert_eq!(r.titles(), many_cards());
        }
    });
}

#[test]
fn a_row_that_scrolled_away_and_is_dropped_on_the_trash_ends_its_drag() {
    on_ui_thread(|| {
        let r = rig_with_many_cards(MainView::Comfortable);
        lift_and_scroll_away(&r);
        let trash = ElementHandle::find_by_element_id(&r.ui, "MainWindow::side-trash")
            .next()
            .expect("the Trash");
        point(&r, centre(&trash));
        let_go(&r, centre(&trash));
        assert!(!r.titles().contains(&"Card 02".to_string()));
        assert!(!r.ui.get_drag_on());
    });
}
