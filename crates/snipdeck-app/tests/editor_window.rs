//! The real `ItemEditor` window bound to a `Controller` over the demo library and the platform
//! fakes, opened the way a user opens it (the Panel's kebab and Ctrl+E, the Main window's Ctrl+N
//! and menu) and driven by key events and pointer clicks through Slint's testing backend. Time is
//! mocked, never the real clock: the two-second draft timer runs on the testing platform's
//! mocked time. One process for this file (the testing platform is process-wide).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::RefCell, fs, path::Path, rc::Rc, time::Duration};

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, Model, platform::Key};
use snipdeck_app::{
    binding::Binding,
    controller::{Controller, Effect, HelpTopic, Services},
    demo,
    drafts::AUTOSAVE_EVERY,
    editor_binding::EditorBinding,
    host::{FakeTargets, FixedClock},
    main_binding::MainBinding,
    settings::Settings,
};
use snipdeck_core::{ItemId, ItemKind, Timestamp};
use snipdeck_platform::testing::{FakeClipboard, FakeKeyboard, FakeTiming};
use snipdeck_store::{ItemRepo, Store};
use snipdeck_ui::{ItemEditor, MainWindow, PanelWindow, SystemLook};

#[path = "support/mod.rs"]
mod support;
use support::{
    MasterSteps as _, SharedProvider, assert_no_plaintext, chord, key, on_ui_thread, press,
    type_text,
};

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;

struct Rig {
    panel: PanelWindow,
    ctl: Rc<RefCell<Ctl>>,
    editor: EditorBinding<Store, FakeClipboard, FakeKeyboard, FakeTiming>,
    _binding: Binding,
    effects: Rc<RefCell<Vec<Effect>>>,
    /// What the app takes for the time; the timers run on the mocked clock.
    clock: FixedClock,
    /// The data folder.
    data: std::path::PathBuf,
    /// Holds a temporary data folder up for the life of the rig.
    #[allow(dead_code, reason = "held only so its Drop removes the folder")]
    guard: Option<tempfile::TempDir>,
}

fn now() -> Timestamp {
    "2026-10-17T10:30:00Z".parse().expect("timestamp")
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().expect("dir");
    let mut r = rig_at(dir.path(), &SharedProvider::new());
    r.guard = Some(dir);
    r
}

/// The Panel and the item editor over a library kept on disk in `data` (seeded the first time).
/// A second rig on the same folder is a restart.
fn rig_at(data: &Path, provider: &SharedProvider) -> Rig {
    let clock = FixedClock::new(now());
    let mut store = Store::open(data).expect("store");
    if snipdeck_store::BoardRepo::boards(&store)
        .expect("boards")
        .is_empty()
    {
        demo::seed(&mut store, now()).expect("seed");
    }
    let mut ctl = Controller::new(
        store,
        Services {
            clipboard: FakeClipboard::default(),
            keyboard: FakeKeyboard::default(),
            timing: FakeTiming::default(),
        },
        Box::new(FakeTargets::new(Some(demo::target()))),
        Box::new(clock.clone()),
        // "More options" open: the tests drive Kind, Title, Colour, Tags and Privacy too.
        Settings {
            editor_more_open: true,
            // Answered, so the first-run Recent question does not cover the Panel the editor opens from.
            recent_history_asked: true,
            // One date format on every PC, not this one's regional format.
            date_format: snipdeck_app::moment_format::MomentFormat::default()
                .with_custom("%Y-%m-%d")
                .expect("a format"),
            ..Settings::default()
        },
    )
    .expect("controller");
    ctl.set_drafts(snipdeck_app::drafts::Drafts::in_data_dir(data));
    ctl.set_key_provider(Box::new(provider.clone()));
    // These tests drive Kind, Title, Tags and Privacy, which sit under "More options".
    ctl.set_editor_more_open(true);
    let ctl = Rc::new(RefCell::new(ctl));
    let panel = PanelWindow::new().expect("panel");
    panel
        .window()
        .set_size(slint::LogicalSize::new(320.0, 480.0));
    let effects: Rc<RefCell<Vec<Effect>>> = Rc::default();
    let log = Rc::clone(&effects);
    let binding = Controller::bind(
        &ctl,
        &panel,
        std::rc::Rc::new(snipdeck_app::placement::NoPopups),
        move |e| log.borrow_mut().push(*e),
    );
    let editor = Controller::bind_item_editor(&ctl);
    panel.show().expect("show");
    slint::platform::update_timers_and_animations();
    Rig {
        panel,
        ctl,
        editor,
        _binding: binding,
        effects,
        clock,
        data: data.to_owned(),
        guard: None,
    }
}

impl Drop for Rig {
    /// A shown window is held by the windowing system, and its callbacks hold the controller and
    /// with it the data folder's lock: hiding them is what lets a "restart" open the folder again.
    fn drop(&mut self) {
        let _ = self.panel.hide();
        if let Some(w) = self.editor.window() {
            let _ = w.hide();
        }
    }
}

impl Rig {
    /// The editor window, which must be up.
    fn ed(&self) -> ItemEditor {
        let w = self.editor.window().expect("the editor window was made");
        assert!(w.window().is_visible(), "and shown");
        w
    }

    fn editor_shown(&self) -> bool {
        self.editor
            .window()
            .is_some_and(|w| w.window().is_visible())
    }

    fn id(&self, title: &str) -> ItemId {
        self.ctl
            .borrow()
            .store()
            .all_items()
            .expect("items")
            .into_iter()
            .find(|i| i.title == title)
            .unwrap_or_else(|| panic!("no item {title}"))
            .id
    }

    fn item_count(&self) -> usize {
        self.ctl.borrow().store().all_items().expect("items").len()
    }

    fn text(&self, id: ItemId) -> String {
        snipdeck_app::usecase::item_text(self.ctl.borrow().store(), id)
            .expect("text")
            .expect("some text")
    }

    fn draft_files(&self) -> Vec<String> {
        let Ok(read) = fs::read_dir(self.data.join("drafts")) else {
            return Vec::new();
        };
        let mut names: Vec<String> = read
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

fn settle() {
    slint::platform::update_timers_and_animations();
}

/// A real left click (pointer move, press, release) at the centre of `element`, then a timer tick.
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
    settle();
}

fn find(
    root: &impl i_slint_backend_testing::ElementRoot,
    label: &str,
    role: AccessibleRole,
) -> ElementHandle {
    ElementHandle::find_by_accessible_label(root, label)
        .find(|e| e.accessible_role() == Some(role))
        .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
}

fn missing(
    root: &impl i_slint_backend_testing::ElementRoot,
    label: &str,
    role: AccessibleRole,
) -> bool {
    ElementHandle::find_by_accessible_label(root, label).all(|e| e.accessible_role() != Some(role))
}

/// Opens the kebab menu on the Panel and chooses `label`.
fn menu(r: &Rig, label: &str) {
    let button = find(&r.panel, "More", AccessibleRole::Button);
    click(r.panel.window(), &button);
    let row = find(&r.panel, label, AccessibleRole::ListItem);
    click(r.panel.window(), &row);
}

/// Advances the mocked clock by `by` and runs the timers due.
fn wait(by: Duration) {
    i_slint_backend_testing::mock_elapsed_time(by);
    settle();
}

fn save(ed: &ItemEditor) {
    chord(ed.window(), &[Key::Control], "\n");
    settle();
}

// ---- Opening -----------------------------------------------------------------------------------

#[test]
fn a_closed_editor_is_dropped_and_made_again_on_the_next_open() {
    // Blind test 1, M16: a hidden Slint window keeps its accessibility tree, so the closed
    // editor is let go of rather than kept hidden.
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        let weak = ed.as_weak();
        // The title has the focus.
        type_text(ed.window(), "Sign-off");
        ed.set_content("Kind regards,".into());
        ed.invoke_edited();
        save(&ed);
        assert!(!ed.window().is_visible(), "saved and closed");
        drop(ed);
        slint::platform::update_timers_and_animations();
        assert!(r.editor.window().is_none(), "Save lets go of it");
        assert!(weak.upgrade().is_none(), "the window itself is gone");

        menu(&r, "New item");
        let ed = r.ed();
        assert_eq!(ed.get_item_title(), "", "a fresh form");
        ed.window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        drop(ed);
        slint::platform::update_timers_and_animations();
        assert!(r.editor.window().is_none(), "the X lets go of it");
    });
}

#[test]
fn new_snippet_in_the_kebab_opens_an_empty_editor_that_saves_text_from_the_keyboard() {
    on_ui_thread(|| {
        let r = rig();
        assert!(
            r.editor.window().is_none(),
            "nothing is made until it is needed"
        );
        let before = r.item_count();
        let cursor_title = r.panel.get_rows().row_data(0).expect("row").title;
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        assert!(ed.get_is_new());
        assert_eq!(ed.get_item_title(), "");
        assert_eq!(ed.get_kind_index(), 0);
        assert!(!ed.get_dirty());
        assert_eq!(ed.get_list_names().row_count(), 3);
        assert_eq!(
            ed.get_list_names().row_data(0).as_deref(),
            Some("Email replies")
        );

        // The title has the focus; a click moves to the text (Tags and Colour sit between them).
        type_text(ed.window(), "Sign-off");
        click(
            ed.window(),
            &find(&ed, "Content", AccessibleRole::TextInput),
        );
        type_text(ed.window(), "Kind regards,");
        assert_eq!(ed.get_item_title(), "Sign-off");
        assert!(ed.get_dirty());
        save(&ed);

        assert!(!r.editor_shown(), "the editor closed");
        assert_eq!(r.item_count(), before + 1);
        let id = r.id("Sign-off");
        assert_eq!(r.text(id), "Kind regards,");
        // A new item goes after the row the cursor was on.
        assert_eq!(
            r.panel.get_rows().row_data(0).expect("row").title,
            cursor_title
        );
        assert_eq!(
            r.panel.get_rows().row_data(1).expect("row").title,
            "Sign-off"
        );
        assert!(
            r.panel
                .get_toast_text()
                .starts_with("Saved to Email replies"),
            "{}",
            r.panel.get_toast_text()
        );
        assert!(r.draft_files().is_empty(), "no draft is left behind");
    });
}

#[test]
fn ctrl_e_on_a_panel_row_opens_the_quick_editor_on_that_item_and_saving_changes_it() {
    on_ui_thread(|| {
        let r = rig();
        chord(r.panel.window(), &[Key::Control], "e");
        settle();
        let ed = r.ed();
        assert!(!ed.get_is_new());
        assert_eq!(ed.get_item_title(), "Thanks, received");
        assert!(
            ed.get_content()
                .starts_with("Thanks for sending this over.")
        );
        assert!(!ed.get_dirty());
        type_text(ed.window(), "!");
        save(&ed);
        assert!(!r.editor_shown());
        let id = r.id("Thanks, received!");
        assert!(r.text(id).starts_with("Thanks for sending this over."));
    });
}

#[test]
fn a_double_click_on_a_row_and_f2_open_the_same_editor() {
    on_ui_thread(|| {
        let r = rig();
        press(r.panel.window(), &key(Key::F2));
        settle();
        assert_eq!(r.ed().get_item_title(), "Thanks, received");
    });
}

#[test]
fn ctrl_n_and_edit_in_the_main_window_open_the_editor() {
    on_ui_thread(|| {
        let r = rig();
        let main = MainWindow::new().expect("main window");
        main.window()
            .set_size(slint::LogicalSize::new(1100.0, 720.0));
        let _bound: MainBinding<_, _, _, _> = Controller::bind_main(&r.ctl, &main);
        main.show().expect("show");
        settle();

        main.invoke_focus_items();
        settle();
        chord(main.window(), &[Key::Control], "n");
        settle();
        assert!(r.ed().get_is_new(), "Ctrl+N: a new item");
        title_first(&r.ed());
        // The editor is already up: Ctrl+N again brings it forward and keeps what is typed.
        type_text(r.ed().window(), "keep me");
        chord(main.window(), &[Key::Control], "n");
        settle();
        assert_eq!(r.ed().get_item_title(), "keep me");
        r.ed().invoke_cancel_requested();
        settle();
        assert!(!r.editor_shown() || !r.ctl.borrow().item_editor_open());

        // The context menu's Edit (the row's own action).
        let row = main
            .get_rows()
            .iter()
            .position(|row| row.title == "Out of office")
            .expect("row");
        main.invoke_item_action(
            snipdeck_ui::ItemAction::Edit,
            i32::try_from(row).expect("row"),
        );
        settle();
        assert_eq!(r.ed().get_item_title(), "Out of office");
        assert!(!r.ed().get_is_new());

        // Edit on a second item: the first stays, and a line in the window says why.
        let (second, title) = main
            .get_rows()
            .iter()
            .enumerate()
            .find(|(_, row)| row.title != "Out of office" && !row.title.is_empty())
            .map(|(i, row)| (i, row.title.to_string()))
            .expect("a second row");
        main.invoke_item_action(
            snipdeck_ui::ItemAction::Edit,
            i32::try_from(second).expect("row"),
        );
        settle();
        let ed = r.ed();
        assert_eq!(ed.get_item_title(), "Out of office");
        let line =
            format!("“Out of office” is still open. Save or close it before you edit “{title}”.");
        let line = find(&ed, &line, AccessibleRole::Text);
        let bottom = line.absolute_position().y + line.size().height;
        let size = ed.window().size().to_logical(ed.window().scale_factor());
        assert!(line.size().height > 0.0 && bottom <= size.height, "in view");

        // The toolbar's New item button is the same request.
        r.ed().invoke_cancel_requested();
        settle();
        let button = find(&main, "New item", AccessibleRole::Button);
        click(main.window(), &button);
        assert!(r.ed().get_is_new());
    });
}

// ---- A template made from items ------------------------------------------------------------------

/// The editor on the template "Hi {field:Name}, …" made from two mails, and the Main window it came from.
fn with_learned(check: impl Fn(&Rig, &ItemEditor) + Send + 'static) {
    on_ui_thread(move || {
        let r = rig();
        let main = MainWindow::new().expect("main window");
        main.window()
            .set_size(slint::LogicalSize::new(1100.0, 720.0));
        let _bound: MainBinding<_, _, _, _> = Controller::bind_main(&r.ctl, &main);
        main.show().expect("show");
        settle();
        main.invoke_focus_items();
        for text in [
            "Hi Ana, your order 4417 has left our warehouse today.",
            "Hi Ben, your order 5120 has left our warehouse today.",
        ] {
            chord(main.window(), &[Key::Control], "n");
            settle();
            let ed = r.ed();
            click(
                ed.window(),
                &find(&ed, "Content", AccessibleRole::TextInput),
            );
            type_text(ed.window(), text);
            save(&ed);
            assert!(!r.ctl.borrow().item_editor_open(), "saved");
            main.invoke_focus_items();
            settle();
        }
        let rows: Vec<i32> = main
            .get_rows()
            .iter()
            .enumerate()
            .filter(|(_, row)| row.title.starts_with("Hi Ana") || row.title.starts_with("Hi Ben"))
            .map(|(i, _)| i32::try_from(i).expect("row"))
            .collect();
        assert_eq!(rows.len(), 2);
        {
            let mut ctl = r.ctl.borrow_mut();
            let at = |i: i32| usize::try_from(i).expect("row");
            ctl.main_select(at(rows[0]), snipdeck_app::main_window::SelectMode::Replace);
            ctl.main_select(at(rows[1]), snipdeck_app::main_window::SelectMode::Toggle);
        }
        main.invoke_item_action(snipdeck_ui::ItemAction::MakeTemplate, rows[0]);
        settle();
        let ed = r.ed();
        assert_eq!(
            ed.get_content(),
            "Hi {field:Name}, your order {field:Order} has left our warehouse today."
        );
        check(&r, &ed);
        let _ = main.hide();
    });
}

fn name_box(ed: &ItemEditor, number: usize) -> ElementHandle {
    find(
        ed,
        &format!("Name of question {number}"),
        AccessibleRole::TextInput,
    )
}

#[test]
fn a_template_made_from_items_opens_on_the_name_of_its_first_question() {
    with_learned(|r, ed| {
        assert_eq!(
            name_box(ed, 1).accessible_description().as_deref(),
            Some("In your items: Ben · Ana")
        );
        // The keyboard is in the first name, with the name selected: typing replaces it everywhere.
        type_text(ed.window(), "Customer");
        settle();
        assert_eq!(
            ed.get_content(),
            "Hi {field:Customer}, your order {field:Order} has left our warehouse today."
        );
        press(ed.window(), &key(Key::Tab));
        type_text(ed.window(), "Order number");
        settle();
        assert_eq!(
            ed.get_content(),
            "Hi {field:Customer}, your order {field:Order number} has left our warehouse today."
        );
        let before = r.item_count();
        save(ed);
        assert_eq!(r.item_count(), before + 1);
    });
}

#[test]
fn a_question_name_that_cannot_be_used_says_why_and_the_text_keeps_the_last_good_one() {
    with_learned(|_, ed| {
        let was = ed.get_content();
        press(ed.window(), &key(Key::Backspace));
        settle();
        assert_eq!(ed.get_content(), was, "an empty name changes nothing");
        assert_eq!(problems(ed), [1, 0]);
        type_text(ed.window(), "Order");
        settle();
        assert_eq!(problems(ed), [2, 0]);
        assert!(ed.get_content().contains("{field:Order}"));
        // The other question gives the name up: this one takes it.
        press(ed.window(), &key(Key::Tab));
        type_text(ed.window(), "Parcel");
        settle();
        assert_eq!(problems(ed), [0, 0]);
        assert_eq!(
            ed.get_content(),
            "Hi {field:Order}, your order {field:Parcel} has left our warehouse today."
        );
    });
}

fn problems(ed: &ItemEditor) -> Vec<i32> {
    ed.get_learned_questions()
        .iter()
        .map(|q| q.problem)
        .collect()
}

#[test]
fn a_question_deleted_from_the_text_leaves_the_list() {
    with_learned(|_, ed| {
        let content = find(ed, "Template text", AccessibleRole::TextInput);
        click(ed.window(), &content);
        chord(ed.window(), &[Key::Control], "a");
        type_text(ed.window(), "Hi {field:Name}.");
        settle();
        assert!(!missing(
            ed,
            "Name of question 1",
            AccessibleRole::TextInput
        ));
        assert!(missing(ed, "Name of question 2", AccessibleRole::TextInput));
    });
}

/// Whether the row of question `number` is on the screen.
fn listed(ed: &ItemEditor, number: usize) -> bool {
    !missing(
        ed,
        &format!("Name of question {number}"),
        AccessibleRole::TextInput,
    )
}

/// The caret behind the first `len` bytes of the template text.
fn caret_in_text(ed: &ItemEditor, len: usize) {
    click(
        ed.window(),
        &find(ed, "Template text", AccessibleRole::TextInput),
    );
    chord(ed.window(), &[Key::Control], &key(Key::Home));
    for _ in 0..len {
        press(ed.window(), &key(Key::RightArrow));
    }
    settle();
}

#[test]
fn typing_a_placeholder_in_the_text_keeps_the_keyboard_there_and_the_list_shown() {
    with_learned(|_, ed| {
        caret_in_text(ed, 3);
        for typed in ["{", "date", "}", " "] {
            type_text(ed.window(), typed);
            settle();
            assert!(listed(ed, 1) && listed(ed, 2), "after {typed:?}");
        }
        assert!(
            ed.get_content().starts_with("Hi {date} {field:Name}, "),
            "{}",
            ed.get_content()
        );
        // The row goes with its question and comes back with it, and the keyboard stays in the text.
        caret_in_text(ed, 11);
        type_text(ed.window(), "x");
        settle();
        assert!(!listed(ed, 1));
        press(ed.window(), &key(Key::Backspace));
        settle();
        assert!(listed(ed, 1));
        type_text(ed.window(), "x");
        settle();
        assert!(
            ed.get_content().contains("{xfield:Name}"),
            "{}",
            ed.get_content()
        );
    });
}

#[test]
fn the_name_of_a_deleted_question_can_be_given_to_another() {
    with_learned(|_, ed| {
        click(
            ed.window(),
            &find(ed, "Template text", AccessibleRole::TextInput),
        );
        chord(ed.window(), &[Key::Control], "a");
        type_text(ed.window(), "Order {field:Order}.");
        settle();
        assert!(!listed(ed, 1));
        click(ed.window(), &name_box(ed, 2));
        chord(ed.window(), &[Key::Control], "a");
        type_text(ed.window(), "Names");
        settle();
        assert_eq!(ed.get_content(), "Order {field:Names}.");
        assert!(!listed(ed, 1), "one question, one row");
        assert!(listed(ed, 2));
    });
}

#[test]
fn save_goes_to_a_name_that_cannot_be_used() {
    with_learned(|r, ed| {
        let before = r.item_count();
        type_text(ed.window(), "Order");
        settle();
        assert_eq!(problems(ed), [2, 0]);
        let said = name_box(ed, 1).accessible_description().unwrap_or_default();
        assert!(
            said.contains("already has this name") && said.contains("Ben · Ana"),
            "{said}"
        );
        press(ed.window(), &key(Key::Tab));
        chord(ed.window(), &[Key::Control], &key(Key::Return));
        settle();
        assert_eq!(r.item_count(), before, "not saved");
        assert!(r.ctl.borrow().item_editor_open());
        // The keyboard is in the refused box, with the name selected.
        type_text(ed.window(), "Client");
        settle();
        assert_eq!(problems(ed), [0, 0]);
        assert!(ed.get_content().contains("{field:Client}"));
        // Enter goes on to the next name; from the last one it saves.
        press(ed.window(), &key(Key::Return));
        settle();
        type_text(ed.window(), "Parcel");
        settle();
        assert!(ed.get_content().contains("{field:Parcel}"));
        press(ed.window(), &key(Key::Return));
        settle();
        assert_eq!(r.item_count(), before + 1);
    });
}

#[test]
fn a_freed_name_goes_round_all_rows_that_wait_for_one() {
    with_learned(|_, ed| {
        ed.set_content("{field:A} {field:B} {field:C}".into());
        let row = |name: &str| snipdeck_ui::LearnedQuestion {
            name: name.into(),
            typed: name.into(),
            ..Default::default()
        };
        ed.set_learned_questions(slint::ModelRc::new(slint::VecModel::from(vec![
            row("A"),
            row("B"),
            row("C"),
        ])));
        settle();
        assert!(!ed.invoke_question_renamed(0, "B".into()), "no change");
        assert!(!ed.invoke_question_renamed(1, "C".into()), "no change");
        assert_eq!(problems(ed), [2, 2, 0]);
        assert!(ed.invoke_question_renamed(2, "D".into()));
        assert_eq!(problems(ed), [0, 0, 0]);
        assert_eq!(ed.get_content(), "{field:B} {field:C} {field:D}");
    });
}

#[test]
fn a_question_deleted_from_a_very_long_text_leaves_the_list() {
    with_learned(|_, ed| {
        ed.set_content("Hi {field:Name}.".into());
        ed.set_parts(slint::ModelRc::new(slint::VecModel::from(vec![
            "Hi {field:Name}.".into(),
            "The end.".into(),
        ])));
        ed.set_content_large(true);
        settle();
        assert!(listed(ed, 1) && !listed(ed, 2));
    });
}

// ---- Cancel, discard, keep editing -------------------------------------------------------------

#[test]
fn f1_opens_the_user_guide_and_keeps_the_editor_and_its_draft() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        type_text(ed.window(), "draft title");
        let before = r.effects.borrow().len();
        press(ed.window(), &key(Key::F1));
        settle();
        assert_eq!(
            r.effects.borrow()[before..],
            [Effect::OpenHelp(HelpTopic::Guide)]
        );
        assert!(r.editor_shown());
        assert_eq!(ed.get_item_title(), "draft title");
        assert!(!ed.get_discard_open());
    });
}

#[test]
fn escape_on_an_untouched_editor_closes_it_and_with_changes_asks_before_discarding() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        press(ed.window(), &key(Key::Escape));
        settle();
        assert!(!r.editor_shown(), "nothing changed: closed at once");
        assert!(!r.ctl.borrow().item_editor_open());

        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        type_text(ed.window(), "draft title");
        press(ed.window(), &key(Key::Escape));
        settle();
        assert!(ed.get_discard_open(), "unsaved changes: ask first");
        assert!(r.ctl.borrow().item_editor_open());
        // Esc closes the question; Keep editing keeps everything.
        press(ed.window(), &key(Key::Escape));
        assert!(!ed.get_discard_open());
        press(ed.window(), &key(Key::Escape));
        find(&ed, "Keep editing", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!ed.get_discard_open());
        assert_eq!(ed.get_item_title(), "draft title");
        assert!(r.ctl.borrow().item_editor_open());

        // Discard throws it away, and nothing was saved.
        let before = r.item_count();
        press(ed.window(), &key(Key::Escape));
        find(&ed, "Discard", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!r.editor_shown());
        assert!(!r.ctl.borrow().item_editor_open());
        assert_eq!(r.item_count(), before);
        assert_eq!(r.draft_files().len(), 0);
    });
}

#[test]
fn the_window_close_button_asks_when_something_changed_and_closes_when_not() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        type_text(ed.window(), "x");
        ed.window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        settle();
        assert!(ed.get_discard_open(), "the close button asks too");
        assert!(r.editor_shown());
        find(&ed, "Discard", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!r.ctl.borrow().item_editor_open());

        menu(&r, "New item");
        let ed = r.ed();
        ed.window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        settle();
        assert!(
            !r.ctl.borrow().item_editor_open(),
            "nothing changed: it just closes"
        );
    });
}

/// A shorter "Lock after" counts at once, not when the timer of the longer one ends.
#[test]
fn a_shorter_idle_lock_does_not_wait_for_the_longer_one() {
    on_ui_thread(|| {
        let r = rig();
        let minutes = |n| {
            r.ctl
                .borrow_mut()
                .update_settings(|s| s.idle_lock_minutes = n);
            // Any use of the Panel redraws it, as a choice in Settings does.
            r.panel.invoke_query_changed("".into());
            settle();
        };
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_kdf_params(
                snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("params"),
            );
            let pw = support::pw("main");
            assert_eq!(ctl.set_master_password(pw, pw), Ok(()));
        }
        let pass = |by: Duration| {
            r.clock.set(snipdeck_app::host::Clock::now(&r.clock) + by);
            wait(by);
        };
        minutes(240);
        pass(Duration::from_secs(30));
        minutes(1);
        pass(Duration::from_secs(29));
        assert!(!r.ctl.borrow().library_locked(), "not a minute yet");
        // In steps, as time goes: a redraw may put the timer off by its least wait.
        for _ in 0..4 {
            pass(Duration::from_millis(500));
        }
        assert!(r.ctl.borrow().library_locked());
    });
}

/// The sensitive editor a lock closed waits behind the one open at the unlock. Closing that one
/// with the window's own button leaves the window up with the sensitive one in it.
#[test]
fn the_window_close_button_shows_the_editor_that_waited_since_the_lock() {
    on_ui_thread(|| {
        let r = rig();
        let id = r.id("Out of office");
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.set_kdf_params(
                snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("params"),
            );
            ctl.toggle_item_sensitive(id);
            let pw = support::pw("main");
            assert_eq!(ctl.set_master_password(pw, pw), Ok(()));
            ctl.open_item_editor(id);
            let mut input = ctl.item_editor_view().expect("editor").fields;
            input.content = "half typed".into();
            ctl.item_editor_autosave(&input);
            ctl.lock_now();
        }
        menu(&r, "New item");
        assert_eq!(
            r.ctl.borrow_mut().unlock_with_password(support::pw("main")),
            Ok(())
        );
        r.ed()
            .window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        settle();
        assert_eq!(
            r.ctl
                .borrow()
                .item_editor_view()
                .map(|v| v.fields.content)
                .as_deref(),
            Some("half typed")
        );
        assert!(r.editor_shown(), "the window holds it, so it stays up");
    });
}

// ---- Drafts ------------------------------------------------------------------------------------

#[test]
fn what_is_typed_is_saved_as_a_draft_every_two_seconds_and_restored_after_a_restart() {
    on_ui_thread(|| {
        let data = tempfile::tempdir().expect("dir");
        let provider = SharedProvider::new();
        {
            let r = rig_at(data.path(), &provider);
            menu(&r, "New item");
            let ed = r.ed();
            title_first(&ed);
            type_text(ed.window(), "Half a thought");
            click(
                ed.window(),
                &find(&ed, "Content", AccessibleRole::TextInput),
            );
            type_text(ed.window(), "unfinished body");
            assert_eq!(ed.get_content(), "unfinished body");
            assert!(
                r.draft_files().is_empty(),
                "typing alone writes nothing: the timer does"
            );
            wait(AUTOSAVE_EVERY);
            assert_eq!(r.draft_files(), ["new.json"]);
            // The app dies here, with the editor neither saved nor discarded.
        }
        let r = rig_at(data.path(), &provider);
        menu(&r, "New item");
        let ed = r.ed();
        assert_eq!(ed.get_item_title(), "Half a thought");
        assert_eq!(ed.get_content(), "unfinished body");
        assert!(ed.get_restored());
        assert!(ed.get_dirty(), "restored changes are unsaved: Esc asks");
        let _ = find(
            &ed,
            "Restored the changes you had not saved.",
            AccessibleRole::Text,
        );
        save(&ed);
        assert!(!r.editor_shown());
        assert_eq!(r.text(r.id("Half a thought")), "unfinished body");
        assert!(r.draft_files().is_empty(), "saving removes the draft");
    });
}

#[test]
fn the_draft_timer_runs_only_after_an_edit_and_quitting_writes_a_final_draft() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        // Fields set without an edit gesture arm nothing: no timer, so no draft.
        ed.set_content("set by the host".into());
        wait(AUTOSAVE_EVERY);
        wait(AUTOSAVE_EVERY);
        assert!(r.draft_files().is_empty(), "no edit, no timer");
        // Typing arms one shot; quitting before it fires still writes the draft.
        type_text(ed.window(), "x");
        assert_eq!(r.draft_files(), Vec::<String>::new());
        r.editor.flush_draft();
        assert_eq!(r.draft_files(), ["new.json"], "the final draft on quit");
    });
}

#[test]
fn a_draft_that_is_typed_back_to_the_start_is_removed() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        type_text(ed.window(), "a");
        wait(AUTOSAVE_EVERY);
        assert_eq!(r.draft_files(), ["new.json"]);
        press(ed.window(), &key(Key::Backspace));
        wait(AUTOSAVE_EVERY);
        assert_eq!(r.draft_files().len(), 0);
    });
}

// ---- Kinds -------------------------------------------------------------------------------------

#[test]
fn the_kind_switch_offers_six_kinds_for_a_new_item_and_four_for_an_existing_one() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        for label in ["Text", "Code", "Link", "Template", "Image", "File"] {
            let _ = find(&ed, label, AccessibleRole::RadioButton);
        }
        r.ed().invoke_cancel_requested();
        settle();
        chord(r.panel.window(), &[Key::Control], "e");
        let ed = r.ed();
        for label in ["Text", "Code", "Link", "Template"] {
            let _ = find(&ed, label, AccessibleRole::RadioButton);
        }
        assert!(missing(&ed, "Image", AccessibleRole::RadioButton));
        assert!(missing(&ed, "File", AccessibleRole::RadioButton));
    });
}

#[test]
fn a_placeholder_chip_inserts_at_the_caret_not_at_the_end() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        click(
            ed.window(),
            &find(&ed, "Template", AccessibleRole::RadioButton),
        );
        click(
            ed.window(),
            &find(&ed, "Template text", AccessibleRole::TextInput),
        );
        type_text(ed.window(), "Dear , thanks");
        // Caret back to just after "Dear " (8 characters from the end).
        for _ in 0..8 {
            press(ed.window(), &key(Key::LeftArrow));
        }
        let chip = find(&ed, "Insert {date}", AccessibleRole::Button);
        click(ed.window(), &chip);
        assert_eq!(ed.get_content(), "Dear {date}, thanks");
        assert!(ed.get_dirty());
        // The caret sits after the token: the next typed text follows it.
        type_text(ed.window(), "!");
        assert_eq!(ed.get_content(), "Dear {date}!, thanks");
    });
}

/// Types `text` into the Content field of a new Text item and leaves the caret at its end.
fn new_text(r: &Rig, text: &str) -> ItemEditor {
    menu(r, "New item");
    let ed = r.ed();
    click(
        ed.window(),
        &find(&ed, "Content", AccessibleRole::TextInput),
    );
    type_text(ed.window(), text);
    ed
}

#[test]
fn selected_words_become_a_question_and_the_item_a_template() {
    on_ui_thread(|| {
        let r = rig();
        let before = r.item_count();
        let ed = new_text(&r, "Hi Sarah, bye Sarah");
        // Select the last word from the keyboard.
        for _ in 0..5 {
            chord(ed.window(), &[Key::Shift], &key(Key::LeftArrow));
        }
        click(
            ed.window(),
            &find(&ed, "Ask each time…", AccessibleRole::Button),
        );
        // The name field has the keyboard; without a name nothing changes.
        press(ed.window(), &key(Key::Return));
        assert_eq!(ed.get_content(), "Hi Sarah, bye Sarah");
        assert!(ed.get_ask_open(), "the bar stays to say what is missing");
        type_text(ed.window(), "Customer");
        press(ed.window(), &key(Key::Return));
        settle();
        assert_eq!(
            ed.get_content(),
            "Hi {field:Customer}, bye {field:Customer}"
        );
        assert_eq!(ed.get_kind_index(), 3, "a template now");
        assert!(!ed.get_ask_open());
        assert!(ed.get_dirty());
        // One press of Undo brings back the words and the kind.
        click(ed.window(), &find(&ed, "Undo", AccessibleRole::Button));
        assert_eq!(ed.get_content(), "Hi Sarah, bye Sarah");
        assert_eq!(ed.get_kind_index(), 0);
        assert!(missing(&ed, "Undo", AccessibleRole::Button));
        save(&ed);
        assert_eq!(r.item_count(), before + 1);
    });
}

#[test]
fn the_ask_bar_follows_the_selection_and_escape_closes_only_the_bar() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Order 1234");
        click(
            ed.window(),
            &find(&ed, "Ask each time…", AccessibleRole::Button),
        );
        let add = |ed: &ItemEditor| find(ed, "Add question", AccessibleRole::Button);
        assert_eq!(
            add(&ed).accessible_enabled(),
            Some(false),
            "nothing is selected"
        );
        ed.invoke_place_selection(6, 10);
        settle();
        assert_eq!(add(&ed).accessible_enabled(), Some(true));
        click(
            ed.window(),
            &find(&ed, "Name of the question", AccessibleRole::TextInput),
        );
        press(ed.window(), &key(Key::Escape));
        settle();
        assert!(!ed.get_ask_open());
        assert!(r.editor_shown(), "Esc closed the bar, not the editor");
        assert_eq!(ed.get_content(), "Order 1234");
        // From another control of the bar too.
        click(
            ed.window(),
            &find(&ed, "Ask each time…", AccessibleRole::Button),
        );
        press(ed.window(), &key(Key::Tab));
        press(ed.window(), &key(Key::Escape));
        settle();
        assert!(!ed.get_ask_open());
        assert!(r.editor_shown());
    });
}

/// The bar grew by a row when the words turned out to be in the text twice, so the text moved under a dragging pointer.
#[test]
fn the_text_stays_still_while_the_ask_bar_changes() {
    on_ui_thread(|| {
        for narrow in [false, true] {
            let r = rig();
            let ed = new_text(&r, "Hi Sarah, bye Sarah");
            if narrow {
                // The button needs a line of its own above the text.
                ed.global::<SystemLook<'_>>().set_text_scale(2.25);
                ed.window().set_size(slint::LogicalSize::new(320.0, 3000.0));
            }
            let content = || {
                settle();
                find(&ed, "Content", AccessibleRole::TextInput).absolute_position()
            };
            let before = content();
            let button = find(&ed, "Ask each time…", AccessibleRole::Button).absolute_position();
            // Beside the label, or on the line above it: a label of large text is over 24 px high.
            assert_eq!(before.y - button.y > 60.0, narrow, "{button:?} {before:?}");
            ed.invoke_open_ask();
            assert!((content().y - before.y).abs() < 0.5, "nothing selected");
            ed.invoke_place_selection(3, 8);
            assert!((content().y - before.y).abs() < 0.5, "two places");
            find(&ed, "Also in 1 other place", AccessibleRole::Checkbox);
            ed.set_ask_name(" Customer ".into());
            ed.invoke_ask();
            assert_eq!(ed.get_ask_name(), "Customer");
        }
    });
}

#[test]
fn shift_tab_from_the_ask_bar_keeps_the_words_that_were_selected() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Sarah, bye Sarah");
        for _ in 0..5 {
            chord(ed.window(), &[Key::Shift], &key(Key::LeftArrow));
        }
        click(
            ed.window(),
            &find(&ed, "Ask each time…", AccessibleRole::Button),
        );
        settle();
        // Back over the controls of the bar until the text has the keyboard (it is the one that takes the letter).
        for _ in 0..2 {
            chord(ed.window(), &[Key::Shift], &key(Key::Tab));
            settle();
        }
        type_text(ed.window(), "Bob");
        assert_eq!(ed.get_content(), "Hi Sarah, bye Bob");
    });
}

#[test]
fn the_ask_button_is_one_shift_tab_from_the_selected_words() {
    on_ui_thread(|| {
        // Beside the label, and on its own line above it.
        for narrow in [false, true] {
            let r = rig();
            let ed = new_text(&r, "Hi Sarah, bye Sarah");
            if narrow {
                ed.global::<SystemLook<'_>>().set_text_scale(2.25);
                ed.window().set_size(slint::LogicalSize::new(320.0, 3000.0));
            }
            settle();
            for _ in 0..5 {
                chord(ed.window(), &[Key::Shift], &key(Key::LeftArrow));
            }
            // There and back: the words are still selected.
            chord(ed.window(), &[Key::Shift], &key(Key::Tab));
            settle();
            press(ed.window(), &key(Key::Tab));
            settle();
            type_text(ed.window(), "Sara");
            assert_eq!(ed.get_content(), "Hi Sarah, bye Sara", "narrow: {narrow}");
            for _ in 0..4 {
                chord(ed.window(), &[Key::Shift], &key(Key::LeftArrow));
            }
            chord(ed.window(), &[Key::Shift], &key(Key::Tab));
            settle();
            assert!(!ed.get_ask_open(), "narrow: {narrow}");
            press(ed.window(), &key(Key::Return));
            settle();
            assert!(ed.get_ask_open(), "narrow: {narrow}: Enter on the button");
            assert_eq!(ed.get_content(), "Hi Sarah, bye Sara", "narrow: {narrow}");
        }
    });
}

#[test]
fn code_stays_monospace_when_a_question_makes_it_a_template() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "ssh sarah@host");
        ed.set_kind_index(1);
        settle();
        let monospace = || (ed.get_kind_index() == 1) != ed.get_mono_flip();
        assert!(monospace());
        ed.invoke_place_selection(4, 9);
        ed.invoke_open_ask();
        ed.set_ask_name("User".into());
        ed.invoke_ask();
        settle();
        assert_eq!(ed.get_kind_index(), 3);
        assert!(monospace());
        click(ed.window(), &find(&ed, "Undo", AccessibleRole::Button));
        settle();
        assert_eq!(ed.get_kind_index(), 1);
        assert!(monospace());
    });
}

#[test]
fn the_words_are_filled_in_to_start_with_only_when_ticked() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Priya");
        let open = |ed: &ItemEditor| {
            ed.invoke_place_selection(3, 8);
            click(
                ed.window(),
                &find(ed, "Ask each time…", AccessibleRole::Button),
            );
            settle();
        };
        let tick = |ed: &ItemEditor| {
            find(
                ed,
                "Fill in “Priya” to start with",
                AccessibleRole::Checkbox,
            )
        };
        open(&ed);
        assert_eq!(tick(&ed).accessible_checked(), Some(false), "off at first");
        type_text(ed.window(), "Customer");
        click(ed.window(), &tick(&ed));
        settle();
        assert_eq!(tick(&ed).accessible_checked(), Some(true));
        click(
            ed.window(),
            &find(&ed, "Add question", AccessibleRole::Button),
        );
        settle();
        assert_eq!(ed.get_content(), "Hi {field:Customer|Priya}");
        find(
            &ed,
            "Snipdeck asks for “Customer” each time you use this item, and suggests “Priya”.",
            AccessibleRole::Text,
        );
        // The next question starts unticked again.
        click(ed.window(), &find(&ed, "Undo", AccessibleRole::Button));
        settle();
        open(&ed);
        assert_eq!(tick(&ed).accessible_checked(), Some(false));
    });
}

#[test]
fn ctrl_z_after_a_question_brings_back_the_text_and_the_kind() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Sarah");
        ed.invoke_place_selection(3, 8);
        click(
            ed.window(),
            &find(&ed, "Ask each time…", AccessibleRole::Button),
        );
        type_text(ed.window(), "Name");
        press(ed.window(), &key(Key::Return));
        settle();
        assert_eq!(ed.get_content(), "Hi {field:Name}");
        find(
            &ed,
            "Snipdeck asks for “Name” each time you use this item.",
            AccessibleRole::Text,
        );
        // Another question: the notice of the last one makes way for the bar.
        ed.invoke_open_ask();
        settle();
        assert!(missing(&ed, "Undo", AccessibleRole::Button));
        press(ed.window(), &key(Key::Escape));
        settle();
        find(&ed, "Undo", AccessibleRole::Button);
        chord(ed.window(), &[Key::Control], "z");
        settle();
        assert_eq!(ed.get_content(), "Hi Sarah");
        assert_eq!(ed.get_kind_index(), 0);
        assert!(r.editor_shown());
    });
}

#[test]
fn ctrl_z_after_typing_undoes_the_typing_and_not_the_question() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Sarah");
        ed.invoke_open_ask();
        ed.invoke_place_selection(3, 8);
        ed.set_ask_name("Name".into());
        ed.invoke_ask();
        settle();
        let asked = "Hi {field:Name}";
        assert_eq!(ed.get_content(), asked);
        type_text(ed.window(), "x");
        settle();
        assert_ne!(ed.get_content(), asked, "the letter went into the text");
        chord(ed.window(), &[Key::Control], "z");
        settle();
        assert_eq!(ed.get_content(), asked);
        assert_eq!(ed.get_kind_index(), 3, "still a template");
    });
}

#[test]
fn tab_with_a_word_selected_indents_the_line_and_ctrl_z_takes_it_back() {
    on_ui_thread(|| {
        for kind in [1, 3] {
            let r = rig();
            let ed = new_text(&r, "one two");
            ed.set_kind_index(kind);
            settle();
            for _ in 0..3 {
                chord(ed.window(), &[Key::Shift], &key(Key::LeftArrow));
            }
            press(ed.window(), &key(Key::Tab));
            settle();
            assert_eq!(ed.get_content(), "    one two", "kind {kind}");
            press(ed.window(), &key(Key::Tab));
            settle();
            assert_eq!(ed.get_content(), "        one two", "kind {kind}");
            // One Ctrl+Z takes the whole run of Tabs back, and the word is still selected.
            chord(ed.window(), &[Key::Control], "z");
            settle();
            assert_eq!(ed.get_content(), "one two", "kind {kind}");
            type_text(ed.window(), "x");
            assert_eq!(ed.get_content(), "one x", "kind {kind}");
        }
    });
}

#[test]
fn a_tab_after_a_tool_is_undone_to_the_text_the_tool_made() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "foo");
        ed.set_kind_index(1);
        settle();
        chord(ed.window(), &[Key::Shift], &key(Key::LeftArrow));
        press(ed.window(), &key(Key::Tab));
        settle();
        assert_eq!(ed.get_content(), "    foo");
        // Two tools that end at the text the Tab left: the next Tab is still a step of its own.
        for (from, to) in [("foo", "bar"), ("bar", "foo")] {
            ed.set_find_text(from.into());
            ed.set_replace_text(to.into());
            assert!(ed.invoke_replace_all_requested(from.into(), to.into(), 0));
        }
        ed.invoke_select_content(4, 7);
        press(ed.window(), &key(Key::Tab));
        settle();
        assert_eq!(ed.get_content(), "        foo");
        chord(ed.window(), &[Key::Control], "z");
        settle();
        assert_eq!(ed.get_content(), "    foo");
    });
}

#[test]
fn typing_between_two_tabs_makes_two_steps_of_them() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "one");
        ed.set_kind_index(1);
        settle();
        press(ed.window(), &key(Key::Tab));
        settle();
        type_text(ed.window(), "x");
        press(ed.window(), &key(Key::Tab));
        settle();
        assert_eq!(ed.get_content(), "one    x    ");
        chord(ed.window(), &[Key::Control], "z");
        settle();
        assert_eq!(ed.get_content(), "one    x");
    });
}

#[test]
fn escape_in_the_replace_field_gives_the_keyboard_back_to_the_text() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "one two");
        chord(ed.window(), &[Key::Control], "f");
        settle();
        ed.set_replace_open(true);
        settle();
        click(
            ed.window(),
            &find(&ed, "Replace with", AccessibleRole::TextInput),
        );
        press(ed.window(), &key(Key::Escape));
        settle();
        assert!(!ed.get_find_open());
        assert!(!ed.get_discard_open());
        type_text(ed.window(), "x");
        assert!(ed.get_content().contains('x'));
    });
}

#[test]
fn escape_in_the_text_closes_the_find_bar_before_it_leaves_the_editor() {
    on_ui_thread(|| {
        // In Code the first Esc only frees the Tab key.
        for (kind, first) in [(0, 0), (1, 1)] {
            let r = rig();
            let ed = new_text(&r, "one two");
            ed.set_kind_index(kind);
            settle();
            chord(ed.window(), &[Key::Control], "f");
            settle();
            assert!(ed.get_find_open());
            click(
                ed.window(),
                &find(&ed, "Content", AccessibleRole::TextInput),
            );
            for _ in 0..=first {
                press(ed.window(), &key(Key::Escape));
                settle();
            }
            assert!(!ed.get_find_open(), "kind {kind}");
            assert!(!ed.get_discard_open(), "kind {kind}: nothing is discarded");
            // The keyboard stays in the text, and the next Esc leaves as before.
            type_text(ed.window(), "x");
            assert!(ed.get_content().contains('x'), "kind {kind}");
            for _ in 0..=first {
                press(ed.window(), &key(Key::Escape));
                settle();
            }
            assert!(ed.get_discard_open(), "kind {kind}");
        }
    });
}

#[test]
fn undo_goes_away_when_a_placeholder_is_added_after_the_question() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Sarah");
        ed.invoke_open_ask();
        ed.invoke_place_selection(3, 8);
        ed.set_ask_name("Name".into());
        ed.invoke_ask();
        settle();
        assert_eq!(ed.get_content(), "Hi {field:Name}");
        find(&ed, "Undo", AccessibleRole::Button);
        ed.invoke_help_insert("{date}".into());
        settle();
        assert!(ed.get_content().contains("{date}"));
        assert!(
            missing(&ed, "Undo", AccessibleRole::Button),
            "it would take the date away too"
        );
    });
}

#[test]
fn ctrl_z_after_a_chip_that_follows_a_question_takes_back_only_the_chip() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Sarah");
        ed.invoke_open_ask();
        ed.invoke_place_selection(3, 8);
        ed.set_ask_name("Name".into());
        ed.invoke_ask();
        settle();
        let asked = ed.get_content();
        ed.invoke_help_insert("{date}".into());
        settle();
        assert_ne!(ed.get_content(), asked);
        chord(ed.window(), &[Key::Control], "z");
        settle();
        assert_eq!(ed.get_content(), asked);
        assert_eq!(ed.get_kind_index(), 3, "the question stays a template");
    });
}

#[test]
fn a_tool_that_changes_nothing_keeps_the_last_undo() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Sarah");
        ed.invoke_help_insert("{date}".into());
        settle();
        ed.set_replace_open(true);
        ed.invoke_open_find();
        settle();
        type_text(ed.window(), "Hi");
        click(
            ed.window(),
            &find(&ed, "Replace with", AccessibleRole::TextInput),
        );
        type_text(ed.window(), "Hi");
        click(
            ed.window(),
            &find(&ed, "Replace all", AccessibleRole::Button),
        );
        settle();
        assert!(ed.get_has_backup(), "the chip can still be taken back");
    });
}

#[test]
fn undoing_a_question_after_picking_code_again_gives_code_its_font_back() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Sarah");
        click(ed.window(), &find(&ed, "Code", AccessibleRole::RadioButton));
        ed.invoke_open_ask();
        ed.invoke_place_selection(3, 8);
        ed.set_ask_name("Name".into());
        ed.invoke_ask();
        settle();
        click(ed.window(), &find(&ed, "Code", AccessibleRole::RadioButton));
        ed.invoke_place_selection(0, 0);
        chord(ed.window(), &[Key::Control], "z");
        settle();
        assert_eq!(ed.get_content(), "Hi Sarah");
        assert!(!ed.get_mono_flip(), "Code is monospace again");
    });
}

#[test]
fn a_placeholder_chip_over_selected_words_makes_them_the_blank() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        click(
            ed.window(),
            &find(&ed, "Template", AccessibleRole::RadioButton),
        );
        click(
            ed.window(),
            &find(&ed, "Template text", AccessibleRole::TextInput),
        );
        type_text(ed.window(), "Hi Sarah");
        // "Sarah" is selected, and the chip is pressed.
        ed.invoke_place_selection(3, 8);
        click(
            ed.window(),
            &find(&ed, "Insert {field:Name}", AccessibleRole::Button),
        );
        assert_eq!(ed.get_content(), "Hi {field:Name}");
        // The blank's name is selected: typing gives it the label the fill form shows.
        type_text(ed.window(), "Customer");
        assert_eq!(ed.get_content(), "Hi {field:Customer}");

        // A chip pressed by mistake: Ctrl+Z right after it brings the text back.
        ed.invoke_place_selection(0, 2);
        click(
            ed.window(),
            &find(&ed, "Insert {date}", AccessibleRole::Button),
        );
        assert_eq!(ed.get_content(), "{date} {field:Customer}");
        chord(ed.window(), &[Key::Control], "z");
        assert_eq!(ed.get_content(), "Hi {field:Customer}");
        // What was selected is selected again: typing replaces it.
        type_text(ed.window(), "Yo");
        assert_eq!(ed.get_content(), "Yo {field:Customer}");

        // The keyboard way to a chip leaves the field, and the selection has to outlast that.
        ed.invoke_place_selection(0, 2);
        press(ed.window(), &key(Key::Escape));
        press(ed.window(), &key(Key::Tab));
        click(
            ed.window(),
            &find(
                &ed,
                "Insert {optional:Name}...{/optional}",
                AccessibleRole::Button,
            ),
        );
        assert_eq!(
            ed.get_content(),
            "{optional:Name}Yo{/optional} {field:Customer}"
        );
    });
}

#[test]
fn replace_changes_the_match_that_was_found_after_typing_the_replacement() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        click(
            ed.window(),
            &find(&ed, "Content", AccessibleRole::TextInput),
        );
        type_text(ed.window(), "cat one cat two cat");
        ed.set_replace_open(true);
        ed.invoke_open_find();
        settle();
        type_text(ed.window(), "cat");
        // Enter finds the first match; the replacement is typed in the other field.
        press(ed.window(), &key(Key::Return));
        settle();
        click(
            ed.window(),
            &find(&ed, "Replace with", AccessibleRole::TextInput),
        );
        type_text(ed.window(), "fox");
        let replace = find(&ed, "Replace this match", AccessibleRole::Button);
        click(ed.window(), &replace);
        assert_eq!(ed.get_content(), "fox one cat two cat");
        click(ed.window(), &replace);
        assert_eq!(ed.get_content(), "fox one fox two cat");
    });
}

#[test]
fn the_kept_selection_does_not_move_onto_another_text() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        click(
            ed.window(),
            &find(&ed, "Content", AccessibleRole::TextInput),
        );
        type_text(ed.window(), "cat one cat");
        ed.invoke_open_find();
        settle();
        type_text(ed.window(), "cat");
        let says = |text: &str| ElementHandle::find_by_accessible_label(&ed, text).count() > 0;
        press(ed.window(), &key(Key::Return));
        settle();
        assert!(says("1/2"));
        ed.invoke_open_find();
        settle();
        assert!(says("1/2"), "kept while the Find field has the keyboard");
        ed.set_content("cat two cat".into());
        settle();
        assert!(says("2 matches"), "nothing is selected in the new text");
    });
}

#[test]
fn ctrl_enter_saves_a_template_after_picking_the_kind_and_clicking_the_uuid_chip() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        let before = r.item_count();
        // The Template form is tall (a row per placeholder): picking it must not strand the keyboard
        // focus on a field that scrolled out of view, where the next key press drops it.
        click(
            ed.window(),
            &find(&ed, "Template", AccessibleRole::RadioButton),
        );
        type_text(ed.window(), "Ticket ");
        // The chip list is long: a person scrolls the form down to the chip (the wheel over the form).
        for _ in 0..40 {
            if ElementHandle::find_by_accessible_label(&ed, "Insert {uuid}")
                .any(|e| e.accessible_role() == Some(AccessibleRole::Button))
            {
                break;
            }
            ed.window()
                .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                    position: slint::LogicalPosition::new(160.0, 200.0),
                    delta_x: 0.0,
                    delta_y: -120.0,
                });
            settle();
        }
        click(
            ed.window(),
            &find(&ed, "Insert {uuid}", AccessibleRole::Button),
        );
        assert_eq!(ed.get_content(), "Ticket {uuid}");
        save(&ed);
        assert!(!r.editor_shown(), "Ctrl+Enter saved and closed the editor");
        assert_eq!(r.item_count(), before + 1);
    });
}

#[test]
fn a_link_without_a_scheme_is_refused_inline_and_a_good_one_saves() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        click(ed.window(), &find(&ed, "Link", AccessibleRole::RadioButton));
        assert_eq!(ed.get_kind_index(), 2);
        ed.set_content("example".into());
        ed.set_item_title("Page".into());
        settle();
        save(&ed);
        assert!(r.editor_shown(), "refused: the editor stays");
        assert_eq!(
            find(&ed, "Link", AccessibleRole::TextInput)
                .accessible_description()
                .as_deref(),
            Some("A link needs a scheme such as https://")
        );
        ed.set_content("https://example.com/page".into());
        // Typing clears the refusal (the host hears of the edit).
        type_text(ed.window(), "");
        save(&ed);
        assert!(
            r.editor_shown(),
            "the refusal stays until the field is edited"
        );
        title_first(&ed);
        type_text(ed.window(), "s");
        save(&ed);
        assert!(!r.editor_shown());
        let id = r.id("Pages");
        assert_eq!(
            r.ctl.borrow().store().item(id).expect("item").kind,
            ItemKind::Link
        );
    });
}

#[test]
fn a_link_that_reads_as_a_web_host_is_saved_with_https() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        ed.set_kind_index(2);
        ed.set_content("example.com/page".into());
        ed.set_item_title("Page".into());
        settle();
        save(&ed);
        assert!(!r.editor_shown(), "a host needs no scheme typed");
        assert_eq!(r.text(r.id("Page")), "https://example.com/page");
    });
}

#[test]
fn a_new_file_item_asks_for_a_path_and_saves_a_copy() {
    on_ui_thread(|| {
        let r = rig();
        let files = tempfile::tempdir().expect("dir");
        let path = files.path().join("notes.txt");
        fs::write(&path, b"file body").expect("write");
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        click(ed.window(), &find(&ed, "File", AccessibleRole::RadioButton));
        assert_eq!(ed.get_kind_index(), 5);
        assert!(!ed.get_can_browse(), "no file dialog off Windows");
        assert!(missing(&ed, "Browse for a file", AccessibleRole::Button));
        let field = find(&ed, "File", AccessibleRole::TextInput);
        // Saving with no path says so.
        save(&ed);
        assert!(r.editor_shown());
        assert_eq!(
            field.accessible_description().as_deref(),
            Some("Choose a file, or cancel.")
        );
        ed.set_source_path(path.to_str().expect("utf8").into());
        ed.set_item_title("Notes".into());
        settle();
        save(&ed);
        assert!(!r.editor_shown());
        let id = r.id("Notes");
        assert_eq!(
            r.ctl.borrow().store().item(id).expect("item").kind,
            ItemKind::File
        );
    });
}

#[test]
fn a_path_that_is_not_a_file_is_refused_with_the_reason() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        click(
            ed.window(),
            &find(&ed, "Image", AccessibleRole::RadioButton),
        );
        ed.set_source_path("/definitely/not/here.png".into());
        settle();
        save(&ed);
        assert!(r.editor_shown());
        assert_eq!(
            find(&ed, "Picture file", AccessibleRole::TextInput)
                .accessible_description()
                .as_deref(),
            Some("There is no file at that path.")
        );
    });
}

#[test]
fn browse_fills_the_path_from_the_file_dialog() {
    on_ui_thread(|| {
        let r = rig();
        let files = tempfile::tempdir().expect("dir");
        let path = files.path().join("pic.png");
        fs::write(&path, b"x").expect("write");
        r.ctl.borrow_mut().set_file_picker(Box::new(
            snipdeck_platform::file_dialog::FakeFilePicker::answering(Ok(Some(path.clone()))),
        ));
        menu(&r, "New item");
        let ed = r.ed();
        click(
            ed.window(),
            &find(&ed, "Image", AccessibleRole::RadioButton),
        );
        assert!(ed.get_can_browse());
        let browse = find(&ed, "Browse for a file", AccessibleRole::Button);
        click(ed.window(), &browse);
        assert_eq!(ed.get_source_path(), path.to_str().expect("utf8"));
        assert!(ed.get_dirty());
    });
}

#[test]
fn an_existing_image_item_takes_a_replacement_picture() {
    on_ui_thread(|| {
        let r = rig();
        let files = tempfile::tempdir().expect("dir");
        let bmp = |w: u32| {
            let path = files.path().join(format!("{w}.bmp"));
            image::RgbImage::from_pixel(w, 2, image::Rgb([10, 200, 30]))
                .save(&path)
                .expect("bmp");
            path.to_str().expect("utf8").to_owned()
        };
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        click(
            ed.window(),
            &find(&ed, "Image", AccessibleRole::RadioButton),
        );
        ed.set_source_path(bmp(4).into());
        ed.set_item_title("Logo".into());
        settle();
        save(&ed);
        assert!(!r.editor_shown());
        let id = r.id("Logo");
        r.ctl.borrow_mut().open_item_editor(id);
        r.editor.redraw();
        let ed = r.ed();
        assert_eq!(ed.get_source_path(), "");
        let field = find(&ed, "Replace picture", AccessibleRole::TextInput);
        let said = || {
            field
                .accessible_description()
                .unwrap_or_default()
                .to_string()
        };
        assert!(
            said().starts_with("Leave empty to keep this picture."),
            "{}",
            said()
        );
        ed.set_source_path(bmp(7).into());
        settle();
        assert!(
            said().starts_with("Saving replaces the picture"),
            "{}",
            said()
        );
        save(&ed);
        assert!(!r.editor_shown());
        r.ctl.borrow_mut().open_item_editor(id);
        r.editor.redraw();
        assert!(
            r.ed().get_attachment_detail().contains('7'),
            "the new width: {}",
            r.ed().get_attachment_detail()
        );
    });
}

// ---- Sensitive, large text ----------------------------------------------------------------

#[test]
fn a_sensitive_item_made_in_the_window_is_stored_encrypted_and_never_drafted() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        type_text(ed.window(), "Vault");
        ed.set_content("WINDOW-NEEDLE-4411".into());
        // Tall enough that Privacy, the last field under "More options", is in view.
        ed.window().set_size(slint::LogicalSize::new(560.0, 1400.0));
        settle();
        let toggle = find(&ed, "Sensitive item", AccessibleRole::Switch);
        click(ed.window(), &toggle);
        assert!(ed.get_sensitive());
        wait(AUTOSAVE_EVERY);
        wait(AUTOSAVE_EVERY);
        assert!(r.draft_files().is_empty(), "no draft while it is sensitive");
        save(&ed);
        assert!(!r.editor_shown());
        let id = r.id("Vault");
        assert!(r.ctl.borrow().store().item(id).expect("item").sensitive);
        assert_eq!(r.text(id), "WINDOW-NEEDLE-4411");
        assert!(r.ctl.borrow().store().key_ring_exists().expect("ring"));
        assert_no_plaintext(&r.data, &[b"WINDOW-NEEDLE-4411"]);
        // The Panel masks it.
        let row = r
            .panel
            .get_rows()
            .iter()
            .find(|row| row.title == "Vault")
            .expect("row");
        assert_eq!(row.preview, "");
    });
}

/// The demo library on disk in `data` with one text item over the editing cap in the first list.
fn with_big_item(data: &Path) -> (ItemId, String) {
    with_big_item_formatted(data, false)
}

/// The same, with an HTML format beside the text when `html`.
fn with_big_item_formatted(data: &Path, html: bool) -> (ItemId, String) {
    use snipdeck_core::{Format, Formats, Item, Placement};
    use snipdeck_store::{BlobStore, BoardRepo};
    let mut store = Store::open(data).expect("store");
    demo::seed(&mut store, now()).expect("seed");
    let list = store.all_items().expect("items")[0].list_id;
    let big = format!("{}{}", "0123456789\n".repeat(2500), "TAIL");
    let mut item = Item::new(list, "Giant".into(), ItemKind::Text, now());
    item.preview = Item::preview_of(&big, false);
    let content = store.put(big.clone().into_bytes()).expect("put");
    let mut formats = vec![Format::Text(content)];
    if html {
        formats.push(Format::Html(
            store
                .put(format!("<p>{big}</p>").into_bytes())
                .expect("put"),
        ));
    }
    store
        .insert_item(
            &item,
            &Formats::new(formats).expect("formats"),
            Placement::Last,
        )
        .expect("insert");
    let _ = store.boards().expect("boards");
    (item.id, big)
}

#[test]
fn the_formatting_notice_on_a_long_text_waits_for_a_change() {
    on_ui_thread(|| {
        let data = tempfile::tempdir().expect("dir");
        let (id, _) = with_big_item_formatted(data.path(), true);
        let r = rig_at(data.path(), &SharedProvider::new());
        r.ctl.borrow_mut().open_item_editor(id);
        r.editor.redraw();
        let ed = r.ed();
        assert!(ed.get_formatted());
        let notice = "Saving changed text removes the formatting.";
        assert!(ed.get_content_large());
        assert!(!ed.get_content_changed(), "untouched on open");
        assert!(
            missing(&ed, notice, AccessibleRole::Text),
            "no notice for text nobody typed in"
        );
        // Typing in the field, through the real `edited` wiring, brings the notice up.
        click(
            ed.window(),
            &find(&ed, "Content", AccessibleRole::TextInput),
        );
        type_text(ed.window(), "x");
        settle();
        assert!(ed.get_content_changed());
        let _ = find(&ed, notice, AccessibleRole::Text);
        // It stays when the typing is taken back: a long text is not kept whole beside the field,
        // so "same as saved" cannot be told cheaply, and the notice only warns.
        press(ed.window(), &key(Key::Backspace));
        settle();
        assert!(ed.get_content_changed());
    });
}

#[test]
fn text_over_16_kb_opens_in_parts_that_are_all_editable_and_saves_whole() {
    on_ui_thread(|| {
        let data = tempfile::tempdir().expect("dir");
        let (id, big) = with_big_item(data.path());
        let r = rig_at(data.path(), &SharedProvider::new());
        r.ctl.borrow_mut().open_item_editor(id);
        r.editor.redraw();
        let ed = r.ed();
        assert!(ed.get_content_large());
        let parts = ed.get_parts().row_count();
        assert_eq!(parts, 2, "27.5 KB is two parts");
        assert_eq!(ed.get_part_index(), 0);
        assert!(ed.get_content().len() <= 16 * 1024, "one part in the field");
        assert!(big.starts_with(ed.get_content().as_str()));
        let field = find(&ed, "Content", AccessibleRole::TextInput);
        assert_eq!(field.accessible_read_only(), Some(false), "editable");
        let size = ed.get_content_size().to_string();
        assert!(size.ends_with("KB"), "{size}");
        let notice = format!(
            "This text is {size}. It opens a part at a time, so typing stays fast; all the parts are saved together."
        );
        let _ = find(&ed, &notice, AccessibleRole::Text);
        let _ = find(&ed, "Part 1 of 2", AccessibleRole::Text);

        // The second part is reachable, and the tail is readable there.
        ed.invoke_part_requested(1);
        settle();
        assert_eq!(ed.get_part_index(), 1);
        assert!(ed.get_content().ends_with("TAIL"));
        let _ = find(&ed, "Part 2 of 2", AccessibleRole::Text);
        // Typing into a part changes it, and only it; the whole text is saved with the change.
        ed.invoke_focus_title();
        click(
            ed.window(),
            &find(&ed, "Content", AccessibleRole::TextInput),
        );
        type_text(ed.window(), "typed");
        assert!(ed.get_content().contains("typed"), "editable");
        ed.invoke_part_requested(0);
        settle();
        assert_eq!(ed.get_part_index(), 0);
        ed.set_item_title("Giant, renamed".into());
        ed.invoke_mark_dirty();
        save(&ed);
        assert!(
            !r.editor_shown(),
            "{:?}",
            r.ctl.borrow().item_editor_view().map(|v| (
                v.title_problem,
                v.content_problem,
                v.banner
            ))
        );
        let id = r.id("Giant, renamed");
        let saved = r.text(id);
        assert_eq!(saved.len(), big.len() + "typed".len());
        assert!(saved.ends_with("TAIL"));
        assert!(saved.starts_with("0123456789\n"));
        assert_eq!(
            saved.replacen("typed", "", 1),
            big,
            "only the typing changed"
        );
    });
}

// ---- Accessibility -----------------------------------------------------------------------------

#[test]
fn the_editor_fields_have_roles_labels_and_big_enough_targets() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        ed.window().set_size(slint::LogicalSize::new(640.0, 2000.0));
        for kind in 0..=5 {
            ed.set_kind_index(kind);
            settle();
            let _ = find(&ed, "Title", AccessibleRole::TextInput);
            let _ = find(&ed, "Save", AccessibleRole::Button);
            let _ = find(&ed, "Cancel", AccessibleRole::Button);
            let _ = find(&ed, "List", AccessibleRole::Combobox);
            let _ = find(&ed, "Sensitive item", AccessibleRole::Switch);
            let _ = find(&ed, "Kind", AccessibleRole::RadioGroup);
            match kind {
                0 | 1 => {
                    let _ = find(&ed, "Content", AccessibleRole::TextInput);
                }
                2 => {
                    let _ = find(&ed, "Link", AccessibleRole::TextInput);
                }
                3 => {
                    let _ = find(&ed, "Template text", AccessibleRole::TextInput);
                }
                4 => {
                    let _ = find(&ed, "Picture file", AccessibleRole::TextInput);
                }
                _ => {
                    let _ = find(&ed, "File", AccessibleRole::TextInput);
                }
            }
            for role in [
                AccessibleRole::Button,
                AccessibleRole::RadioButton,
                AccessibleRole::Switch,
                AccessibleRole::Combobox,
                AccessibleRole::TextInput,
            ] {
                let all = i_slint_backend_testing::ElementQuery::from_root(&ed)
                    .match_descendants()
                    .match_accessible_role(role)
                    .find_all();
                for e in all {
                    assert!(
                        e.accessible_label().is_some_and(|l| !l.is_empty()),
                        "kind {kind}: an unlabelled {role:?}"
                    );
                    let s = e.size();
                    assert!(
                        s.width >= 24.0 && s.height >= 24.0,
                        "kind {kind}: {role:?} {:?} is {}x{}",
                        e.accessible_label(),
                        s.width,
                        s.height
                    );
                }
            }
        }
        let _ = (&r.ctl, &r.data);
    });
}

#[test]
fn preview_shows_the_unsaved_item_from_the_button_and_ctrl_p_and_loses_nothing() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        assert!(!ed.get_preview_on(), "a fresh editor opens on the form");
        ed.set_kind_index(3);
        ed.set_item_title("".into());
        ed.set_content("Hi {field:Who}, on {date}".into());
        ed.set_label_index(2);
        let before = r.item_count();

        // The header button turns it on; the card is built from the typed, unsaved fields.
        let toggle = find(&ed, "Preview", AccessibleRole::Button);
        assert_eq!(toggle.accessible_checked(), Some(false));
        click(ed.window(), &toggle);
        assert!(ed.get_preview_on());
        assert_eq!(
            find(&ed, "Preview", AccessibleRole::Button).accessible_checked(),
            Some(true),
            "the toggle is spoken as checked while Preview is on"
        );
        assert_eq!(ed.get_preview_title(), "Hi …, on …");
        assert_eq!(ed.get_preview_excerpt(), "Hi {field:Who}, on {date}");
        assert!(
            ed.get_preview_expanded()
                .starts_with("Hi ‹Who›, on 2026-10-1"),
            "{}",
            ed.get_preview_expanded()
        );
        assert_eq!(ed.get_preview_link(), "");
        assert_eq!(r.item_count(), before, "previewing saves nothing");

        // Ctrl+P turns it off; every field is as it was and the item is still unsaved.
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        assert!(!ed.get_preview_on());
        assert_eq!(ed.get_content(), "Hi {field:Who}, on {date}");
        assert_eq!(ed.get_kind_index(), 3);
        assert_eq!(ed.get_label_index(), 2);

        // A change made after the first look shows on the next one; Ctrl+P also turns it on.
        ed.set_kind_index(2);
        ed.set_content("https://docs.example.com/a?b=1".into());
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        assert!(ed.get_preview_on());
        assert_eq!(ed.get_preview_link(), "docs.example.com");
        assert_eq!(ed.get_preview_expanded(), "");

        // Save still works from the preview (Ctrl+Enter), and a fresh editor starts on the form.
        save(&ed);
        assert!(!r.editor_shown());
        assert_eq!(r.item_count(), before + 1);
        menu(&r, "New item");
        assert!(!r.ed().get_preview_on());
    });
}

#[test]
fn a_save_refused_while_previewing_goes_back_to_the_form_and_shows_why() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        let before = r.item_count();

        // The window's own check: no text.
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        assert!(ed.get_preview_on());
        save(&ed);
        assert!(!ed.get_preview_on(), "a refused Save leaves Preview");
        assert!(r.editor_shown());
        assert_eq!(r.item_count(), before);

        // The host's check: a link with no scheme passes the window and is refused by Save.
        ed.set_kind_index(2);
        ed.set_content("docs".into());
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        assert!(ed.get_preview_on());
        assert_ne!(ed.get_preview_note(), "", "the preview already says why");
        save(&ed);
        assert!(!ed.get_preview_on(), "a host refusal leaves Preview too");
        assert_ne!(ed.get_content_error(), "");
        assert!(r.editor_shown());
        assert_eq!(r.item_count(), before);
    });
}

#[test]
fn ctrl_shift_p_does_not_toggle_preview_and_tags_close_when_it_opens() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        chord(ed.window(), &[Key::Control, Key::Shift], "P");
        settle();
        assert!(!ed.get_preview_on());
        ed.set_tags_open(true);
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        assert!(ed.get_preview_on());
        assert!(!ed.get_tags_open(), "the hidden chooser is closed");
    });
}

#[test]
fn preview_of_a_sensitive_item_never_shows_its_text() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        for (kind, text) in [
            (0, "hunter2-secret"),
            (2, "https://hunter2-secret.example/x"),
            (3, "pw {field:Who|hunter2-secret}"),
        ] {
            ed.set_kind_index(kind);
            ed.set_item_title("".into());
            ed.set_content(text.into());
            ed.set_sensitive(true);
            click(ed.window(), &find(&ed, "Preview", AccessibleRole::Button));
            assert!(
                ed.get_preview_on(),
                "kind {kind} err={:?} {:?} {:?}",
                ed.get_content_error(),
                ed.get_title_error(),
                ed.get_privacy_error()
            );
            for shown in [
                ed.get_preview_title(),
                ed.get_preview_excerpt(),
                ed.get_preview_expanded(),
                ed.get_preview_link(),
                ed.get_preview_note(),
            ] {
                assert!(!shown.contains("hunter2"), "kind {kind} shows {shown:?}");
            }
            click(ed.window(), &find(&ed, "Preview", AccessibleRole::Button));
            assert!(!ed.get_preview_on(), "kind {kind} did not turn off");
        }
    });
}

#[test]
fn leaving_preview_on_an_image_item_keeps_the_keyboard_in_the_window() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        ed.set_kind_index(4);
        settle();
        let toggle = find(&ed, "Preview", AccessibleRole::Button);
        click(ed.window(), &toggle);
        assert!(ed.get_preview_on());
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        assert!(!ed.get_preview_on());
        // Focus is somewhere in the window: Ctrl+P still reaches it, and Esc (nothing typed) closes the editor.
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        assert!(ed.get_preview_on(), "Ctrl+P still works after leaving");
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        press(ed.window(), &key(Key::Escape));
        settle();
        assert!(!r.editor_shown(), "Escape reached the editor");
    });
}

// A new text item now starts in Content (blind test 3 M20); these tests were written for the old Title-first start,
// so they put the keyboard in the Title as a click would.
fn title_first(ed: &ItemEditor) {
    click(ed.window(), &find(ed, "Title", AccessibleRole::TextInput));
}

// ---- Where the keyboard lands -------------------------------------------------------------------
// The test backend cannot say which element has the focus, so these type a letter and see which field took it.

fn preview_on(ed: &ItemEditor) {
    chord(ed.window(), &[Key::Alt], "p");
    settle();
    assert!(ed.get_preview_on());
}

#[test]
fn a_save_refused_in_preview_puts_the_keyboard_in_the_field_that_holds_the_error() {
    on_ui_thread(|| {
        // Content missing: the text field.
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        preview_on(&ed);
        save(&ed);
        assert!(!ed.get_preview_on());
        type_text(ed.window(), "x");
        assert_eq!(ed.get_content(), "x", "the text field has the focus");
        assert_eq!(ed.get_item_title(), "");

        // A title that is too long: the title field.
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        ed.set_content("body".into());
        ed.set_item_title("t".repeat(500).into());
        preview_on(&ed);
        save(&ed);
        assert!(!ed.get_preview_on());
        assert_ne!(ed.get_title_error(), "");
        type_text(ed.window(), "x");
        assert!(
            ed.get_item_title().ends_with('x'),
            "the title field has the focus"
        );
        assert_eq!(ed.get_content(), "body");

        // A missing file: the path field.
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        click(
            ed.window(),
            &find(&ed, "Image", AccessibleRole::RadioButton),
        );
        settle();
        preview_on(&ed);
        save(&ed);
        assert!(!ed.get_preview_on());
        type_text(ed.window(), "x");
        assert_eq!(ed.get_source_path(), "x", "the path field has the focus");
    });
}

#[test]
fn tab_walks_the_form_and_the_preview_without_a_trap() {
    const TABS: usize = 40;
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();

        // Preview off: a full walk reaches the text and the title, and the keyboard is still in the window.
        let (mut text_seen, mut title_seen) = (false, false);
        for _ in 0..TABS {
            press(ed.window(), &key(Key::Tab));
            type_text(ed.window(), "§");
            text_seen |= ed.get_content().contains('§');
            title_seen |= ed.get_item_title().contains('§');
        }
        assert!(
            text_seen && title_seen,
            "Tab reaches the text and the title"
        );
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        assert!(ed.get_preview_on(), "Ctrl+P still works after a full walk");

        // Preview on: one continuous walk each way edits nothing in the hidden form.
        let (content, title) = (ed.get_content(), ed.get_item_title());
        for _ in 0..TABS {
            press(ed.window(), &key(Key::Tab));
            type_text(ed.window(), "§");
        }
        for _ in 0..TABS {
            chord(ed.window(), &[Key::Shift], &key(Key::Tab));
            type_text(ed.window(), "§");
        }
        assert_eq!(
            (ed.get_content(), ed.get_item_title()),
            (content, title),
            "nothing was typed into the hidden form"
        );

        assert!(ed.get_preview_on());
        chord(ed.window(), &[Key::Alt], "p");
        settle();
        assert!(!ed.get_preview_on(), "Ctrl+P leaves Preview after the walk");

        // Back on the form the keyboard types into the first field.
        let before = ed.get_content().len() + ed.get_item_title().len();
        type_text(ed.window(), "y");
        assert_eq!(
            ed.get_content().len() + ed.get_item_title().len(),
            before + 1
        );
    });
}

#[test]
fn ctrl_p_preview_flips_survive_a_tab_depth_loop() {
    const TABS: usize = 40;
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        preview_on(&ed);
        // At every depth the keyboard is still in the window: open Preview (the focus starts on the toggle), press
        // Tab k times, and Ctrl+P must still leave Preview. Then the same with Shift+Tab.
        for shift in [false, true] {
            for k in 1..=TABS {
                assert!(ed.get_preview_on());
                for _ in 0..k {
                    if shift {
                        chord(ed.window(), &[Key::Shift], &key(Key::Tab));
                    } else {
                        press(ed.window(), &key(Key::Tab));
                    }
                }
                chord(ed.window(), &[Key::Alt], "p");
                settle();
                assert!(
                    !ed.get_preview_on(),
                    "Ctrl+P leaves Preview after {k} {}",
                    if shift { "Shift+Tab" } else { "Tab" }
                );
                chord(ed.window(), &[Key::Alt], "p");
                settle();
            }
        }
    });
}

#[test]
fn with_both_a_text_and_a_title_refused_the_text_gets_the_keyboard_first() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        ed.set_kind_index(2);
        ed.set_content("docs".into());
        ed.set_item_title("t".repeat(500).into());
        preview_on(&ed);
        save(&ed);
        assert!(!ed.get_preview_on());
        assert_ne!(ed.get_content_error(), "");
        assert_ne!(ed.get_title_error(), "");
        type_text(ed.window(), "x");
        assert_eq!(
            ed.get_content().len(),
            "docs".len() + 1,
            "the letter went into the text, the first error in reading order"
        );
        assert_eq!(ed.get_item_title().len(), 500);
    });
}

#[test]
fn a_focus_request_from_a_refused_image_does_not_reach_the_next_editor() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        click(
            ed.window(),
            &find(&ed, "Image", AccessibleRole::RadioButton),
        );
        settle();
        preview_on(&ed);
        save(&ed);
        assert_eq!(
            ed.get_source_focus_request(),
            1,
            "the refusal asked for the path field"
        );
        press(ed.window(), &key(Key::Escape));
        if ed.get_discard_open() {
            find(&ed, "Discard", AccessibleRole::Button).invoke_accessible_default_action();
        }
        settle();
        assert!(!r.editor_shown(), "the editor is closed");
        menu(&r, "New item");
        assert_eq!(
            r.ed().get_source_focus_request(),
            0,
            "a new editor starts with no request"
        );
    });
}

#[test]
fn the_preview_draws_the_main_tile_view_and_the_cards_panel_layout_the_user_has() {
    on_ui_thread(|| {
        let r = rig();
        {
            let mut ctl = r.ctl.borrow_mut();
            ctl.update_settings(|s| s.panel_layout = snipdeck_app::settings::PanelLayout::Cards);
            ctl.main_set_view(snipdeck_app::main_window::ViewMode::Tile);
        }
        menu(&r, "New item");
        let ed = r.ed();
        preview_on(&ed);
        assert_eq!(
            ed.get_preview_panel_layout(),
            snipdeck_ui::PanelLayout::Cards
        );
        assert_eq!(ed.get_preview_main_view(), snipdeck_ui::MainView::Tile);
    });
}

#[test]
fn trigger_clash_shows_an_error() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        type_text(ed.window(), "First");
        ed.set_content("one".into());
        ed.set_trigger(";sig".into());
        save(&ed);
        assert!(!r.editor_shown(), "a free trigger saves");

        menu(&r, "New item");
        let ed = r.ed();
        type_text(ed.window(), "Second");
        ed.set_content("two".into());
        ed.set_trigger(";sig".into());
        settle();
        save(&ed);
        assert!(r.editor_shown(), "refused: the editor stays");
        assert_eq!(
            ed.get_trigger_error().as_str(),
            "Another item already uses this trigger."
        );
        // A different code saves.
        ed.set_trigger(";sig2".into());
        settle();
        save(&ed);
        assert!(!r.editor_shown());
    });
}

#[test]
fn a_trigger_that_would_fire_inside_words_is_refused_and_a_lone_symbol_warned_under_the_field() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        // Tall enough that every field is on screen (off-screen ones are not in the tree).
        ed.window().set_size(slint::PhysicalSize::new(900, 2400));
        assert_eq!(ed.get_trigger_error().to_string(), "", "no error at first");
        assert_eq!(
            ed.get_trigger_warning().to_string(),
            "",
            "no warning at first"
        );
        // Fewer than three letters or digits fires inside ordinary words: refused, before Save.
        for code in ["a", "sg", "12"] {
            ed.set_trigger(code.into());
            ed.invoke_trigger_edited(code.into());
            settle();
            let error = ed.get_trigger_error().to_string();
            assert!(error.contains("fewer than 3"), "{code}: {error}");
        }
        // Announced, not only drawn: a text element carrying the error is in the tree.
        let _ = find(&ed, &ed.get_trigger_error(), AccessibleRole::Text);
        // A lone symbol is allowed but warned about, under the field; no error.
        ed.set_trigger(";".into());
        ed.invoke_trigger_edited(";".into());
        settle();
        assert_eq!(ed.get_trigger_error().to_string(), "");
        let warning = ed.get_trigger_warning().to_string();
        assert!(warning.contains("one-character"), "{warning}");
        let _ = find(&ed, &warning, AccessibleRole::Text);
        // A symbol with a letter, and three letters, are safe: neither error nor warning.
        for code in [";s", "sig"] {
            ed.set_trigger(code.into());
            ed.invoke_trigger_edited(code.into());
            settle();
            assert_eq!(ed.get_trigger_error().to_string(), "", "{code}");
            assert_eq!(ed.get_trigger_warning().to_string(), "", "{code}");
        }
        ed.set_trigger("".into());
        ed.invoke_trigger_edited("".into());
        settle();
        assert_eq!(ed.get_trigger_error().to_string(), "", "none either");
    });
}

#[test]
fn trigger_field_hidden_for_sensitive() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        // Tall enough that every field is on screen (off-screen ones are not in the tree).
        ed.window().set_size(slint::PhysicalSize::new(900, 2400));
        settle();
        assert!(!missing(&ed, "Trigger", AccessibleRole::TextInput));
        click(
            ed.window(),
            &find(&ed, "Sensitive item", AccessibleRole::Switch),
        );
        assert!(ed.get_sensitive());
        settle();
        assert!(missing(&ed, "Trigger", AccessibleRole::TextInput));
    });
}

#[test]
fn a_focus_request_left_by_a_refused_file_does_not_survive_opening_a_file_item() {
    on_ui_thread(|| {
        let r = rig();
        let files = tempfile::tempdir().expect("dir");
        let path = files.path().join("notes.txt");
        fs::write(&path, b"file body").expect("write");
        // A saved File item to open later.
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        click(ed.window(), &find(&ed, "File", AccessibleRole::RadioButton));
        ed.set_source_path(path.to_str().expect("utf8").into());
        ed.set_item_title("Notes".into());
        settle();
        save(&ed);
        assert!(!r.editor_shown());
        let id = r.id("Notes");

        // A new File item refused in Preview leaves a request for the path field.
        menu(&r, "New item");
        let ed = r.ed();
        title_first(&ed);
        click(ed.window(), &find(&ed, "File", AccessibleRole::RadioButton));
        settle();
        preview_on(&ed);
        save(&ed);
        assert_eq!(ed.get_source_focus_request(), 1);
        // Preview on again, and the editor closes that way (an open editor is raised, never refilled, so the
        // reused window is the next fill).
        preview_on(&ed);
        press(ed.window(), &key(Key::Escape));
        if ed.get_discard_open() {
            find(&ed, "Discard", AccessibleRole::Button).invoke_accessible_default_action();
        }
        settle();
        assert!(!r.editor_shown());

        // The saved File item opens with the same kind as the window had (so the kind change cannot clear the
        // request) and with Preview left on: only the fill can clear both.
        r.ctl.borrow_mut().open_item_editor(id);
        r.editor.redraw();
        settle();
        let ed = r.ed();
        assert_eq!(ed.get_kind_index(), 5);
        assert!(!ed.get_is_new());
        assert!(!ed.get_preview_on(), "a refill opens on the form");
        assert_eq!(ed.get_source_focus_request(), 0);
    });
}

// ---- Tags typed into "New tag" (blind test 2, H2) -------------------------------------------------

/// A tag typed into "New tag" and not confirmed with Enter is still made when Save is pressed.
#[test]
fn a_tag_typed_in_new_tag_and_not_entered_is_saved_with_the_item() {
    on_ui_thread(|| {
        let r = rig();
        menu(&r, "New item");
        let ed = r.ed();
        ed.set_item_title("Sign-off".into());
        ed.set_content("Kind regards,".into());
        ed.invoke_focus_new_tag();
        type_text(ed.window(), "signoff");
        assert_eq!(
            find(&ed, "New tag", AccessibleRole::TextInput)
                .accessible_value()
                .as_deref(),
            Some("signoff"),
            "the name is in the New tag field"
        );
        save(&ed);
        assert!(!r.editor_shown(), "the editor closed");
        let id = r.id("Sign-off");
        let ctl = r.ctl.borrow();
        let tags = snipdeck_store::TagRepo::tags(ctl.store()).expect("tags");
        let item = ctl.store().item(id).expect("item");
        let names: Vec<&str> = tags
            .iter()
            .filter(|t| item.tags.contains(&t.id))
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(names, ["signoff"]);
    });
}

/// "New tag..." on an editor that is already open raises it, opens More options and puts the
/// keyboard in the New tag field, as it does for a fresh editor.
#[test]
fn new_tag_on_an_editor_already_open_opens_more_options_and_focuses_the_field() {
    on_ui_thread(|| {
        let r = rig();
        r.ctl.borrow_mut().set_editor_more_open(false);
        let id = r.ctl.borrow().view().rows[0].id;
        r.ctl.borrow_mut().open_item_editor(id);
        r.editor.redraw();
        settle();
        let ed = r.ed();
        assert!(!ed.get_more_shown(), "More options starts closed");
        r.ctl.borrow_mut().open_item_editor_on_new_tag(id);
        r.editor.redraw();
        settle();
        assert!(ed.get_more_shown(), "More options is open");
        type_text(ed.window(), "zz");
        let field = find(&ed, "New tag", AccessibleRole::TextInput);
        assert_eq!(field.accessible_value().as_deref(), Some("zz"));
    });
}

/// "Tags... > New tag..." opens the editor with More options open (even when it was left closed)
/// and the keyboard in the New tag field, which says how to add the tag.
#[test]
fn the_tags_menus_new_tag_opens_the_editor_on_the_new_tag_field() {
    on_ui_thread(|| {
        let r = rig();
        r.ctl.borrow_mut().set_editor_more_open(false);
        r.panel.invoke_context_menu_requested(0, 0.0, 0.0);
        settle();
        let texts = |r: &Rig| -> Vec<String> {
            r.panel
                .get_item_menu_entries()
                .iter()
                .map(|e| e.text.to_string())
                .collect()
        };
        let at = texts(&r)
            .iter()
            .position(|t| t.starts_with("Tags"))
            .expect("a Tags row");
        r.panel
            .invoke_item_menu_activated(i32::try_from(at).expect("row index"));
        settle();
        let last = texts(&r).len() - 1;
        r.panel
            .invoke_item_menu_activated(i32::try_from(last).expect("row index"));
        settle();
        let ed = r.ed();
        assert!(ed.get_more_shown(), "More options is open");
        type_text(ed.window(), "zz");
        assert!(!ed.get_content().contains("zz"));
        let field = find(&ed, "New tag", AccessibleRole::TextInput);
        assert_eq!(field.accessible_value().as_deref(), Some("zz"));
        // The hint says what adds the tag.
        assert!(
            ElementHandle::find_by_accessible_label(&ed, "Add tag")
                .next()
                .is_some(),
            "an Add button next to the field"
        );
    });
}

/// "Rename" opens the editor with More options open and the keyboard in the Title field, also
/// on an editor that is already open (H7).
#[test]
fn rename_opens_more_options_and_focuses_the_title() {
    on_ui_thread(|| {
        let r = rig();
        r.ctl.borrow_mut().set_editor_more_open(false);
        let id = r.ctl.borrow().view().rows[0].id;
        r.ctl.borrow_mut().open_item_editor(id);
        r.editor.redraw();
        settle();
        let ed = r.ed();
        assert!(!ed.get_more_shown(), "More options starts closed");
        r.ctl.borrow_mut().open_item_editor_on_title(id);
        r.editor.redraw();
        settle();
        assert!(ed.get_more_shown(), "More options is open");
        type_text(ed.window(), "zz");
        let field = find(&ed, "Title", AccessibleRole::TextInput);
        assert!(
            field
                .accessible_value()
                .as_deref()
                .is_some_and(|v| v.ends_with("zz")),
            "the typing went into the Title"
        );
    });
}

/// Audit 7, I7-2: deleting a tag chip redraws the editor; the next chip, then "Choose tags", has the keyboard.
#[test]
fn deleting_tag_chips_keeps_the_keyboard_on_the_tags_row() {
    on_ui_thread(|| {
        let r = rig();
        let id = r.id("Thanks, received");
        r.ctl.borrow_mut().open_item_editor(id);
        r.editor.redraw();
        let ed = r.ed();
        ed.set_more_open(true);
        let ticked = |ed: &ItemEditor| -> Vec<String> {
            ed.get_tags()
                .iter()
                .filter(|t| t.checked)
                .map(|t| t.label.to_string())
                .collect()
        };
        for name in ["one", "two", "three"] {
            assert!(ed.invoke_tag_added(name.into()), "control: {name}");
        }
        settle();
        let tags = ticked(&ed);
        assert!(tags.len() >= 3, "{tags:?}");
        support::tab_to(ed.window(), &tags[0]);
        for next in tags[1..].iter().map(String::as_str).chain(["Choose tags"]) {
            // Held a little too long: it still takes one chip.
            support::hold(ed.window(), &key(Key::Delete));
            settle();
            assert_eq!(support::focus_label(ed.window()).as_deref(), Some(next));
        }
        assert_eq!(ticked(&ed), Vec::<String>::new());
    });
}

/// On a short screen the tags row sits below the part of the form in view: Tab still stops on each chip and brings it into
/// view, both down the form and along a row with more tags than fit.
#[test]
fn tab_reaches_tag_chips_that_are_scrolled_out_of_view() {
    on_ui_thread(|| {
        let r = rig();
        let id = r.id("Thanks, received");
        r.ctl.borrow_mut().open_item_editor(id);
        r.editor.redraw();
        let ed = r.ed();
        ed.set_more_open(true);
        let names: Vec<String> = (1..=9).map(|n| format!("a longer tag {n}")).collect();
        for name in &names {
            assert!(ed.invoke_tag_added(name.into()), "control: {name}");
        }
        ed.window().set_size(slint::LogicalSize::new(560.0, 480.0));
        settle();
        assert_eq!(
            ElementHandle::find_by_accessible_label(&ed, &names[0]).count(),
            0,
            "control: the row starts out of view"
        );
        let in_view = |name: &str| {
            let chip = ElementHandle::find_by_accessible_label(&ed, name)
                .next()
                .unwrap_or_else(|| panic!("{name} is out of view"));
            let (at, size) = (chip.absolute_position(), chip.size());
            let button = find(&ed, "Choose tags", AccessibleRole::Button).absolute_position();
            assert!(
                at.x >= 16.0 && at.x + size.width <= button.x,
                "{name} is cut off: {at:?} {size:?}, the button is at {button:?}"
            );
            assert!(at.y >= 0.0 && at.y + size.height <= 480.0, "{name}: {at:?}");
        };
        support::tab_to(ed.window(), &names[0]);
        settle();
        in_view(&names[0]);
        for name in &names[1..] {
            press(ed.window(), &key(Key::Tab));
            settle();
            assert_eq!(support::focus_label(ed.window()).as_ref(), Some(name));
            in_view(name);
        }
        // With one gone from the end, the row does not stay scrolled past what is left.
        press(ed.window(), &key(Key::Delete));
        settle();
        assert_eq!(support::focus_label(ed.window()).as_ref(), Some(&names[7]));
        in_view(&names[7]);
    });
}

/// The tags an item does not have take no room in its row, however many there are.
#[test]
fn tags_the_item_does_not_have_leave_no_gap_before_its_chips() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "text");
        ed.set_more_open(true);
        let mut tags: Vec<snipdeck_ui::ChoiceEntry> = (0..100)
            .map(|n| snipdeck_ui::ChoiceEntry {
                label: format!("other {n}").into(),
                ..Default::default()
            })
            .collect();
        for name in ["first", "second"] {
            tags.push(snipdeck_ui::ChoiceEntry {
                label: name.into(),
                checked: true,
                ..Default::default()
            });
        }
        ed.set_tags(slint::ModelRc::new(slint::VecModel::from(tags)));
        ed.set_tags_on(2);
        ed.window().set_size(slint::LogicalSize::new(560.0, 900.0));
        settle();
        let chip = |name: &str| {
            let chip = ElementHandle::find_by_accessible_label(&ed, name)
                .next()
                .unwrap_or_else(|| panic!("{name} is out of view"));
            (chip.absolute_position().x, chip.size().width)
        };
        let (first, width) = chip("first");
        assert!(
            (first - 16.0).abs() < 0.5,
            "at the start of the row: {first}"
        );
        let (second, _) = chip("second");
        assert!(
            (second - (first + width + 4.0)).abs() < 0.5,
            "4px apart: {second}"
        );
    });
}

#[test]
fn ctrl_z_after_a_chosen_suggestion_brings_back_what_was_typed() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi ");
        ed.set_kind_index(3);
        settle();
        type_text(ed.window(), "{dat");
        settle();
        press(ed.window(), &key(Key::Return));
        settle();
        assert_ne!(ed.get_content(), "Hi {dat", "a suggestion was taken");
        chord(ed.window(), &[Key::Control], "z");
        settle();
        assert_eq!(ed.get_content(), "Hi {dat");
    });
}

/// The kind of the item whose whole text is `text`.
fn kind_of(r: &Rig, text: &str) -> Option<ItemKind> {
    let items = r.ctl.borrow().store().all_items().expect("items");
    items
        .into_iter()
        .find(|i| r.text(i.id) == text)
        .map(|i| i.kind)
}

/// A new item holding "Hi Priya" with the Ask bar open over the selected "Priya".
fn asking_for_priya(r: &Rig) -> ItemEditor {
    let ed = new_text(r, "Hi Priya");
    ed.invoke_place_selection(3, 8);
    click(
        ed.window(),
        &find(&ed, "Ask each time…", AccessibleRole::Button),
    );
    settle();
    ed
}

fn click_save(ed: &ItemEditor) {
    click(ed.window(), &find(ed, "Save", AccessibleRole::Button));
}

#[test]
fn save_adds_the_question_typed_in_the_ask_bar() {
    on_ui_thread(|| {
        let r = rig();
        let ed = asking_for_priya(&r);
        type_text(ed.window(), "Customer");
        click_save(&ed);
        assert!(!r.editor_shown(), "saved and closed");
        assert_eq!(kind_of(&r, "Hi {field:Customer}"), Some(ItemKind::Template));
    });
}

#[test]
fn save_keeps_the_editor_open_while_the_question_has_no_name() {
    on_ui_thread(|| {
        let r = rig();
        let before = r.item_count();
        let ed = asking_for_priya(&r);
        click_save(&ed);
        assert!(r.editor_shown(), "the question is not dropped");
        assert_eq!(r.item_count(), before);
        assert!(!missing(
            &ed,
            "Give the question a name.",
            AccessibleRole::Text
        ));
        // The name field has the keyboard: the name and Ctrl+Enter finish the job.
        type_text(ed.window(), "Customer");
        chord(ed.window(), &[Key::Control], &key(Key::Return));
        settle();
        assert!(!r.editor_shown());
        assert_eq!(kind_of(&r, "Hi {field:Customer}"), Some(ItemKind::Template));
    });
}

#[test]
fn save_keeps_the_editor_open_while_the_question_has_no_words() {
    on_ui_thread(|| {
        let r = rig();
        let before = r.item_count();
        let ed = asking_for_priya(&r);
        type_text(ed.window(), "Customer");
        ed.invoke_place_selection(0, 0);
        settle();
        click_save(&ed);
        assert!(r.editor_shown(), "the question is not dropped");
        assert_eq!(r.item_count(), before);
        let refusal = "Not saved: select the words to ask for, or close this question.";
        assert!(!missing(&ed, refusal, AccessibleRole::Text));
        ed.invoke_place_selection(3, 8);
        settle();
        assert!(
            missing(&ed, refusal, AccessibleRole::Text),
            "it has its words"
        );
        click_save(&ed);
        assert!(!r.editor_shown());
        assert_eq!(kind_of(&r, "Hi {field:Customer}"), Some(ItemKind::Template));
    });
}

/// Review of 30231ef0: Ctrl+A after naming the question made Save turn the whole item into one blank.
#[test]
fn save_does_not_move_the_typed_question_to_other_words() {
    on_ui_thread(|| {
        let r = rig();
        let before = r.item_count();
        let ed = asking_for_priya(&r);
        type_text(ed.window(), "Customer");
        click(
            ed.window(),
            &find(&ed, "Content", AccessibleRole::TextInput),
        );
        chord(ed.window(), &[Key::Control], "a");
        settle();
        chord(ed.window(), &[Key::Control], "s");
        settle();
        assert!(r.editor_shown(), "the text is not turned into a blank");
        assert_eq!(ed.get_content(), "Hi Priya");
        assert_eq!(r.item_count(), before);
        let refusal =
            "Not saved: the selected words changed. Press Add question, or close this question.";
        assert!(!missing(&ed, refusal, AccessibleRole::Text));
        // Back on the words the name was typed for, Save adds the question.
        ed.invoke_place_selection(3, 8);
        settle();
        assert!(missing(&ed, refusal, AccessibleRole::Text));
        click_save(&ed);
        assert!(!r.editor_shown());
        assert_eq!(kind_of(&r, "Hi {field:Customer}"), Some(ItemKind::Template));
    });
}

/// A refused Save must be seen: at large text the Ask bar's line about it lies below the text, out of view.
#[test]
fn a_refused_save_scrolls_the_ask_bars_line_into_view() {
    on_ui_thread(|| {
        let no_words = "Not saved: select the words to ask for, or close this question.";
        let moved =
            "Not saved: the selected words changed. Press Add question, or close this question.";
        // From the text, and from the name field: there the text takes the focus and asks to be seen too.
        for (refusal, from_name) in [
            (no_words, false),
            (no_words, true),
            (moved, false),
            (moved, true),
        ] {
            let r = rig();
            let ed = asking_for_priya(&r);
            type_text(ed.window(), "Customer");
            if !from_name {
                click(
                    ed.window(),
                    &find(&ed, "Content", AccessibleRole::TextInput),
                );
            }
            match (refusal == moved, from_name) {
                (true, false) => chord(ed.window(), &[Key::Control], "a"),
                (true, true) => ed.invoke_place_selection(0, 8),
                (false, _) => ed.invoke_place_selection(0, 0),
            }
            // The window's least size at 225% text.
            ed.global::<SystemLook<'_>>().set_text_scale(2.25);
            ed.window().set_size(slint::LogicalSize::new(608.0, 540.0));
            settle();
            chord(ed.window(), &[Key::Control], "s");
            settle();
            // A line scrolled out of the form is not found.
            assert!(
                !missing(&ed, refusal, AccessibleRole::Text),
                "{refusal} (from the name: {from_name}): the line is out of view"
            );
            let line = find(&ed, refusal, AccessibleRole::Text);
            let footer = find(&ed, "Save", AccessibleRole::Button)
                .absolute_position()
                .y;
            let (top, bottom) = (
                line.absolute_position().y,
                line.absolute_position().y + line.size().height,
            );
            assert!(
                top >= 0.0 && bottom <= footer,
                "{refusal} (from the name: {from_name}): at {top}..{bottom}, the footer at {footer}"
            );
        }
    });
}

#[test]
fn save_is_not_held_up_by_an_ask_bar_with_nothing_in_it() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Priya");
        ed.invoke_open_ask();
        settle();
        click_save(&ed);
        assert!(!r.editor_shown());
        assert_eq!(kind_of(&r, "Hi Priya"), Some(ItemKind::Text));
    });
}

#[test]
fn the_ask_each_time_tip_does_not_lie_over_the_text() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Priya");
        let button = find(&ed, "Ask each time…", AccessibleRole::Button);
        let (at, size) = (button.absolute_position(), button.size());
        ed.window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(
                    at.x + size.width / 2.0,
                    at.y + size.height / 2.0,
                ),
            });
        for _ in 0..3 {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(600));
            settle();
        }
        let tip = find(
            &ed,
            "Select a part of the text that changes, such as a name. Snipdeck asks for it when you use the item.",
            AccessibleRole::Text,
        );
        let text = find(&ed, "Content", AccessibleRole::TextInput);
        let bottom = tip.absolute_position().y + tip.size().height;
        assert!(
            bottom <= text.absolute_position().y,
            "the tip ends at {bottom}, the text starts at {}",
            text.absolute_position().y
        );
    });
}

/// Where the line that says how Tab leaves the field ends, and where the buttons under the form start.
fn tab_hint(ed: &ItemEditor) -> Option<(f32, f32, f32)> {
    let field = find(ed, "Template text", AccessibleRole::TextInput);
    let hint = ElementHandle::find_by_element_id(ed, "ItemEditor::tab-hint").next()?;
    let top = hint.absolute_position().y;
    assert!(
        top >= field.absolute_position().y + field.size().height,
        "under the field"
    );
    let footer = find(ed, "Save", AccessibleRole::Button);
    Some((top, top + hint.size().height, footer.absolute_position().y))
}

#[test]
fn after_a_question_is_made_the_line_about_tab_is_in_view() {
    on_ui_thread(|| {
        let r = rig();
        let ed = new_text(&r, "Hi Sarah");
        for _ in 0..5 {
            chord(ed.window(), &[Key::Shift], &key(Key::LeftArrow));
        }
        click(
            ed.window(),
            &find(&ed, "Ask each time…", AccessibleRole::Button),
        );
        type_text(ed.window(), "Customer");
        press(ed.window(), &key(Key::Return));
        settle();
        // The item is a template now, where Tab indents: said before the first Tab.
        // The words are not suggested as the answer unless that is ticked.
        let asked = "Hi {field:Customer}";
        assert_eq!(ed.get_content(), asked);
        for tabs in 0..3 {
            let (top, bottom, footer) = tab_hint(&ed).expect("the line");
            assert!(bottom > top && bottom <= footer, "in view after {tabs}");
            press(ed.window(), &key(Key::Tab));
            settle();
        }
        // Whatever was selected is still there, and one Undo takes the Tabs back.
        assert_eq!(ed.get_content().replace("    ", ""), asked);
        chord(ed.window(), &[Key::Control], "z");
        settle();
        assert_eq!(ed.get_content(), asked);
        // The way out it names.
        press(ed.window(), &key(Key::Escape));
        press(ed.window(), &key(Key::Tab));
        settle();
        assert_eq!(ed.get_content(), asked);
    });
}
