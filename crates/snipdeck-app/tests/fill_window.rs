//! The real `TemplateFillWindow` bound to a `Controller` over the demo library: a prompted
//! template chosen in the Picker (or from the Panel) opens the form, the answers are typed
//! with key events, and Enter pastes the filled text. Time is mocked, never the real clock.
//! One process for this file (the testing platform is process-wide).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::RefCell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::{ComponentHandle, Global, Model, platform::Key, platform::WindowEvent};
use snipdeck_app::{
    binding::Binding,
    controller::{Controller, Effect, HelpTopic, Services},
    demo,
    fill_binding::FillUi,
    frame::{Monitor, Rect},
    host::{FakeTargets, FixedClock},
    picker_binding::{AnchorMemory, PickerUi},
    placement::FakePopups,
    settings::{HotkeyAction, Settings},
    toast_binding::ToastUi,
};
use snipdeck_core::{Content, Format, Formats, Inline, Timestamp, UseMode};
use snipdeck_platform::{
    payload::Data,
    route::ScreenRect,
    testing::{FakeClipboard, FakeKeyboard, FakeTiming},
    tray::TrayEvent,
};
use snipdeck_store::{ItemRepo, Store};
use snipdeck_ui::{FormTexts, PanelWindow, PickerWindow, TemplateFillWindow};

#[path = "support/mod.rs"]
mod support;
use support::{chord, key, on_ui_thread, press, type_text};

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;

struct Rig {
    ctl: Rc<RefCell<Ctl>>,
    binding: Binding,
    targets: FakeTargets,
    popups: Rc<FakePopups>,
    picker: PickerUi,
    fill: FillUi,
    #[allow(dead_code, reason = "bound for the life of the rig")]
    panel: PanelWindow,
    #[allow(dead_code, reason = "bound for the life of the rig")]
    toasts: ToastUi,
    #[allow(dead_code, reason = "recorded for the Panel binding")]
    effects: Rc<RefCell<Vec<Effect>>>,
}

fn now() -> Timestamp {
    "2026-10-17T10:30:00Z".parse().expect("timestamp")
}

fn rig() -> Rig {
    rig_on(demo::store(now()).expect("demo store"))
}

fn rig_on(store: Store) -> Rig {
    let targets = FakeTargets::new(Some(demo::target()));
    targets.set_caret(Some(ScreenRect {
        x: 400,
        y: 200,
        w: 2,
        h: 20,
    }));
    let services = Services {
        clipboard: FakeClipboard::default(),
        keyboard: FakeKeyboard::default(),
        timing: FakeTiming::default(),
    };
    let ctl = Rc::new(RefCell::new(
        Controller::new(
            store,
            services,
            Box::new(targets.clone()),
            Box::new(FixedClock::new(now())),
            Settings::default(),
        )
        .expect("controller"),
    ));
    let _ = ctl.borrow_mut().on_tray(TrayEvent::IconPresent(true));
    let panel = PanelWindow::new().expect("panel");
    let effects: Rc<RefCell<Vec<Effect>>> = Rc::default();
    let log = Rc::clone(&effects);
    let binding = Controller::bind(
        &ctl,
        &panel,
        std::rc::Rc::new(snipdeck_app::placement::NoPopups),
        move |e| log.borrow_mut().push(*e),
    );
    let popups = Rc::new(FakePopups::one(Monitor {
        taskbar: None,
        id: Monitor::id_of("DISPLAY1", 1920, 1080),
        work_area: Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1040,
        },
        scale: 1.0,
    }));
    popups.cursor.set(Some((900, 600)));
    let anchor = AnchorMemory::default();
    let picker = PickerUi::new(&ctl, popups.clone(), Rc::clone(&anchor));
    let fill = FillUi::new(&ctl, popups.clone(), anchor);
    let toasts = ToastUi::new(&ctl, popups.clone(), Rc::new(|| false));
    let _ = ctl.borrow_mut().hide();
    Rig {
        ctl,
        binding,
        targets,
        popups,
        picker,
        fill,
        panel,
        toasts,
        effects,
    }
}

impl Rig {
    /// Opens the Picker by its hotkey and chooses the invoice template; returns the form.
    fn open_form(&self, copy: bool) -> (PickerWindow, TemplateFillWindow) {
        self.binding.hotkey(HotkeyAction::Picker);
        slint::platform::update_timers_and_animations();
        let picker = self.picker.window().expect("picker");
        type_text(picker.window(), "invoice");
        assert_eq!(
            picker.get_rows().row_data(0).expect("row").title,
            "Invoice reminder"
        );
        if copy {
            chord(picker.window(), &[Key::Shift], &key(Key::Return));
        } else {
            press(picker.window(), &key(Key::Return));
        }
        slint::platform::update_timers_and_animations();
        (
            picker,
            self.fill.window().expect("the form's window was made"),
        )
    }
}

fn element(ui: &impl ComponentHandle, label: &str, role: AccessibleRole) -> ElementHandle {
    ElementHandle::find_by_accessible_label(ui, label)
        .find(|e| e.accessible_role() == Some(role))
        .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
}

#[test]
fn a_prompted_template_chosen_in_the_picker_opens_the_form_where_the_picker_was() {
    on_ui_thread(|| {
        let r = rig();
        let (picker, form) = r.open_form(false);
        assert!(
            !picker.window().is_visible(),
            "the Picker is off the screen"
        );
        assert!(form.window().is_visible());
        assert!(r.ctl.borrow().fill().is_some());
        assert!(
            r.ctl.borrow().services().keyboard.sent.is_empty(),
            "nothing pasted yet"
        );
        assert_eq!(form.get_template_title(), "Invoice reminder");
        let labels: Vec<String> = form
            .get_fields()
            .iter()
            .map(|f| f.label.to_string())
            .collect();
        assert_eq!(labels, ["Name", "Number"]);
        assert!(form.get_fields().iter().all(|f| f.required));
        assert_eq!(form.get_submit_label(), "Paste");
        // One caret line below the caret the Picker had; 440 logical wide.
        let at = r.fill.placed().expect("it was placed");
        assert_eq!((at.x, at.y, at.w), (400, 240, 440));
        assert_eq!(
            r.popups
                .calls
                .borrow()
                .iter()
                .filter(|c| **c == "attach")
                .count(),
            2,
            "the Picker's window and the form's window were each registered once"
        );
    });
}

#[test]
fn the_form_follows_the_picker_even_when_the_caret_can_no_longer_be_read() {
    on_ui_thread(|| {
        let r = rig();
        r.binding.hotkey(HotkeyAction::Picker);
        let picker = r.picker.window().expect("picker");
        // The Picker has the keyboard now, so the Target's caret is gone.
        r.targets.set_caret(None);
        type_text(picker.window(), "invoice");
        press(picker.window(), &key(Key::Return));
        let _ = r.fill.window().expect("form");
        let at = r.fill.placed().expect("it was placed");
        assert_eq!((at.x, at.y), (400, 240), "where the Picker was");
    });
}

#[test]
fn a_sensitive_template_previews_as_a_mask_and_never_its_text() {
    on_ui_thread(|| {
        let mut store = demo::store(now()).expect("demo store");
        let mut template = store
            .all_items()
            .expect("items")
            .into_iter()
            .find(|i| i.title == "Invoice reminder")
            .expect("the template");
        template.sensitive = true;
        template.preview.clear();
        store.update_item(&template, None).expect("mark sensitive");
        let r = rig_on(store);
        let (_, form) = r.open_form(false);
        assert_eq!(form.get_preview(), "\u{2022}".repeat(12));
        type_text(form.window(), "Alice");
        assert_eq!(
            form.get_preview(),
            "\u{2022}".repeat(12),
            "typing does not unmask it"
        );
    });
}

#[test]
fn typing_the_answers_updates_the_preview_and_enter_in_the_last_field_pastes() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        type_text(form.window(), "Alice");
        assert!(
            form.get_preview()
                .contains("Hi Alice, a gentle reminder that invoice ‹Number› is due"),
            "the preview follows what is typed: {}",
            form.get_preview()
        );
        press(form.window(), &key(Key::Return));
        type_text(form.window(), "1042");
        assert!(form.get_preview().contains("invoice 1042 is due"));
        assert_eq!(r.ctl.borrow().services().keyboard.sent.len(), 0);
        press(form.window(), &key(Key::Return));

        assert!(!form.window().is_visible(), "the form is off the screen");
        assert!(r.ctl.borrow().fill().is_none());
        let ctl = r.ctl.borrow();
        let Data::Text(text) = &ctl.services().clipboard.written[0].data()[0] else {
            panic!("text on the clipboard")
        };
        assert!(
            text.starts_with("Hi Alice, a gentle reminder that invoice 1042 is due on "),
            "the answers are in the pasted text: {text}"
        );
        assert_eq!(
            ctl.services().keyboard.sent.len(),
            1,
            "Ctrl+V went to the Target"
        );
        assert_eq!(
            r.targets.refocus_count(),
            2,
            "once when the Picker used the template, once for the paste"
        );
    });
}

#[test]
fn paste_next_brings_an_open_form_forward_with_what_was_typed() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        type_text(form.window(), "Alice");
        let activated = || {
            r.popups
                .calls
                .borrow()
                .iter()
                .filter(|c| **c == "activate")
                .count()
        };
        let before = activated();
        r.binding.hotkey(HotkeyAction::PasteNext);
        slint::platform::update_timers_and_animations();
        assert_eq!(activated(), before + 1, "the form takes the keyboard again");
        assert!(form.window().is_visible());
        type_text(form.window(), "!");
        assert!(
            form.get_preview().contains("Hi Alice!, a gentle"),
            "{}",
            form.get_preview()
        );
    });
}

#[test]
fn shift_enter_in_the_picker_makes_a_form_that_ends_in_a_copy() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(true);
        assert_eq!(form.get_submit_label(), "Copy");
        type_text(form.window(), "Bo");
        press(form.window(), &key(Key::Return));
        type_text(form.window(), "7");
        press(form.window(), &key(Key::Return));
        let ctl = r.ctl.borrow();
        assert!(
            ctl.services().keyboard.sent.is_empty(),
            "a copy sends no keys"
        );
        assert_eq!(ctl.services().clipboard.log, ["persistent:1"]);
        assert!(!form.window().is_visible());
    });
}

#[test]
fn a_required_field_left_empty_keeps_the_form_open_and_flags_it() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        type_text(form.window(), "Alice");
        press(form.window(), &key(Key::Return)); // to the Number field
        press(form.window(), &key(Key::Return)); // submit with Number empty
        assert!(form.window().is_visible(), "still open");
        assert!(form.get_showing_errors());
        assert!(r.ctl.borrow().fill().is_some());
        assert_eq!(r.ctl.borrow().services().keyboard.sent.len(), 0);
    });
}

/// Blind test 2, H4: after a failed paste the window stayed 297 px tall and the second field ran under the preview,
/// its "This field is required" out of sight. The window grows to its content when the errors show, and typing an
/// answer that clears them never shrinks it again (it jumped 297, 317, 297 px, moving Paste).
#[test]
fn the_form_grows_by_its_error_rows_and_does_not_shrink_while_open() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        let height = || {
            form.window()
                .size()
                .to_logical(form.window().scale_factor())
                .height
        };
        let before = height();
        chord(form.window(), &[Key::Control], &key(Key::Return)); // submit with every field empty
        slint::platform::update_timers_and_animations();
        assert!(form.get_showing_errors());
        let content = form.get_content_height();
        let flagged = height();
        assert!(
            flagged + 0.5 >= content && flagged > before,
            "the window is {flagged} px (was {before}), its content {content} px"
        );
        type_text(form.window(), "Alice");
        slint::platform::update_timers_and_animations();
        assert!(
            height() + 0.5 >= flagged,
            "typing shrank the window from {flagged} to {} px",
            height()
        );
    });
}

#[test]
fn escape_closes_the_form_and_the_target_gets_the_focus_back() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        // Using the template brought the Target forward once, before the form opened.
        let base = r.targets.refocus_count();
        press(form.window(), &key(Key::Escape));
        assert!(!form.window().is_visible());
        assert!(r.ctl.borrow().fill().is_none());
        assert_eq!(
            r.targets.refocus_count(),
            base + 1,
            "Esc hands the focus back"
        );
        assert_eq!(r.ctl.borrow().services().keyboard.sent.len(), 0);
        assert_eq!(r.ctl.borrow().services().clipboard.written.len(), 0);
    });
}

#[test]
fn f1_opens_the_user_guide_and_keeps_the_form_and_its_answers() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        type_text(form.window(), "Alice");
        let before = r.effects.borrow().len();
        press(form.window(), &key(Key::F1));
        assert_eq!(
            r.effects.borrow()[before..],
            [Effect::OpenHelp(HelpTopic::Guide)]
        );
        assert!(form.window().is_visible());
        assert_eq!(form.get_fields().row_data(0).expect("field").value, "Alice");
    });
}

#[test]
fn a_second_form_starts_with_fresh_fields() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        type_text(form.window(), "Alice");
        press(form.window(), &key(Key::Escape));
        let (_, form) = r.open_form(false);
        assert_eq!(form.get_fields().row_data(0).expect("field").value, "");
        assert!(!form.get_preview().contains("Alice"));
    });
}

#[test]
fn use_last_answers_fills_the_same_questions_again_and_keeps_what_was_typed() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        assert!(!form.get_offers_last(), "nothing was answered yet");
        type_text(form.window(), "Alice");
        press(form.window(), &key(Key::Return));
        type_text(form.window(), "1042");
        press(form.window(), &key(Key::Return));

        let (_, form) = r.open_form(false);
        let value = |at| form.get_fields().row_data(at).expect("field").value;
        assert_eq!(value(0), "", "nothing is filled in unasked");
        assert_eq!(form.get_last_answers(), "Name: Alice · Number: 1042");
        assert_eq!(form.get_last_answers_lines(), "Name: Alice\nNumber: 1042");
        type_text(form.window(), "Bob");
        assert_eq!(form.get_last_answers(), "Number: 1042");
        element(
            &form,
            "Use last answers: Number: 1042",
            AccessibleRole::Button,
        )
        .invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        assert_eq!((value(0).as_str(), value(1).as_str()), ("Bob", "1042"));
        assert!(form.get_preview().contains("Hi Bob"));
        assert!(form.get_preview().contains("invoice 1042 is due"));
        assert!(form.get_offers_last(), "the row stays, so nothing moves");
        assert!(!form.get_can_fill_last());
        // Nothing is open any more: the keyboard is behind the last answer, where Enter pastes.
        i_slint_core::properties::ChangeTracker::run_change_handlers();
        type_text(form.window(), "b");
        assert_eq!(value(1), "1042b", "added, not replaced");
        press(form.window(), &key(Key::Return));
        assert!(!form.window().is_visible());
    });
}

/// What the host writes reaches a box the user already typed in: it is what gets pasted.
#[test]
fn a_box_that_was_edited_still_shows_the_last_answer() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        type_text(form.window(), "Alice");
        press(form.window(), &key(Key::Return));
        type_text(form.window(), "1042");
        press(form.window(), &key(Key::Return));
        let (_, form) = r.open_form(false);
        type_text(form.window(), "x");
        press(form.window(), &key(Key::Backspace));
        element(
            &form,
            "Use last answers: Name: Alice · Number: 1042",
            AccessibleRole::Button,
        )
        .invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        i_slint_core::properties::ChangeTracker::run_change_handlers();
        let shown = element(&form, "Name, Required", AccessibleRole::TextInput).accessible_value();
        assert_eq!(shown.as_deref(), Some("Alice"));
        assert!(form.get_preview().contains("Hi Alice"));
    });
}

/// The same for the drawn kinds, a date box typed in and emptied first; the boxes and the answers agree.
#[test]
fn last_answers_show_in_a_choice_a_date_and_a_tick_box() {
    on_ui_thread(|| {
        let r = rig_asking("{choice:Size|S|M|L} {pickdate:Due|%F}{optional:PS} thanks{/optional}");
        let (_, form) = r.open_form(false);
        press(form.window(), &key(Key::DownArrow));
        form.invoke_focus_field(1);
        slint::platform::update_timers_and_animations();
        type_text(form.window(), "2026-12-01");
        form.invoke_focus_field(2);
        slint::platform::update_timers_and_animations();
        press(form.window(), " ");
        form.invoke_submitted(form.get_fields());

        let (_, form) = r.open_form(false);
        form.invoke_focus_field(1);
        slint::platform::update_timers_and_animations();
        type_text(form.window(), "2");
        press(form.window(), &key(Key::Backspace));
        assert!(!form.get_preview().contains("thanks"));
        form.invoke_last_answers_requested();
        slint::platform::update_timers_and_animations();
        i_slint_core::properties::ChangeTracker::run_change_handlers();
        let checked = |label: &str, role| element(&form, label, role).accessible_checked();
        assert_eq!(checked("M", AccessibleRole::RadioButton), Some(true));
        assert_eq!(checked("S", AccessibleRole::RadioButton), Some(false));
        assert_eq!(checked("PS", AccessibleRole::Checkbox), Some(true));
        let due = element(&form, "Due", AccessibleRole::TextInput).accessible_value();
        assert_eq!(due.as_deref(), Some(&*pc_dates().write(2026, 12, 1)));
        assert_eq!(form.get_preview(), "M 2026-12-01 thanks");
    });
}

/// The template used again while its form was open: the window is the same one, the form is new.
#[test]
fn a_new_form_in_the_same_window_shows_no_errors_yet() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        form.invoke_submit();
        assert!(form.get_showing_errors());
        let template = r.ctl.borrow().fill().expect("a form").item();
        let _ = r.ctl.borrow_mut().use_item(template, UseMode::Paste);
        // Any event draws the new form.
        form.invoke_answer_changed(0, "".into());
        assert!(!form.get_showing_errors());
    });
}

/// "Use last answers" took the choice of a user who had clicked, or pressed Enter on, the option already chosen.
#[test]
fn an_option_chosen_again_is_not_replaced_by_the_last_answer() {
    on_ui_thread(|| {
        let r = rig_asking("{choice:Size|S|M|L} {field:Name|Sam}");
        let (_, form) = r.open_form(false);
        press(form.window(), &key(Key::DownArrow));
        form.invoke_submitted(form.get_fields());
        for enter in [false, true] {
            let (_, form) = r.open_form(false);
            assert_eq!(form.get_last_answers(), "Size: M");
            if enter {
                press(form.window(), &key(Key::Return));
            } else {
                element(&form, "S", AccessibleRole::RadioButton).invoke_accessible_default_action();
            }
            assert_eq!(form.get_last_answers(), "", "Enter: {enter}");
            form.invoke_cancelled();
        }
    });
}

#[test]
fn the_form_exposes_roles_and_labels_to_assistive_technology() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        let fields = element(&form, "Fields", AccessibleRole::Groupbox);
        assert_eq!(fields.accessible_label().as_deref(), Some("Fields"));
        let preview = element(&form, "Preview", AccessibleRole::Groupbox);
        assert_eq!(preview.accessible_label().as_deref(), Some("Preview"));
        let insert = element(&form, "Paste", AccessibleRole::Button);
        assert_eq!(insert.accessible_label().as_deref(), Some("Paste"));
    });
}

/// How a date box asks for and writes a day on this PC (Windows' regional format; ISO elsewhere).
fn pc_dates() -> snipdeck_core::template::DateStyle {
    snipdeck_app::usecase::template_locale(&Settings::default().language).date
}

/// The invoice template, rewritten to ask for one of each richer kind: a multi-line body, a
/// date and a tick box.
fn rich_rig() -> Rig {
    rig_asking("{multiline:Body}\nDue {pickdate:Due|%F}{optional:PS}\nP.S. thanks{/optional}")
}

/// The invoice template with `text` in its place.
fn rig_asking(text: &str) -> Rig {
    let mut store = demo::store(now()).expect("demo store");
    let mut template = store
        .all_items()
        .expect("items")
        .into_iter()
        .find(|i| i.title == "Invoice reminder")
        .expect("the template");
    template.preview = text.into();
    let content = Content::Inline(Inline::new(text.as_bytes().to_vec()).expect("inline"));
    let formats = Formats::new(vec![Format::Text(content)]).expect("formats");
    store
        .update_item(&template, Some(&formats))
        .expect("rewrite");
    rig_on(store)
}

fn rich_form() -> (Rig, PickerWindow, TemplateFillWindow) {
    let r = rich_rig();
    let (picker, form) = r.open_form(false);
    (r, picker, form)
}

/// Blind test 3, low #12: the form kept the month grid's height after the grid closed. A closed grid gives its room
/// back; the rule that error rows never shrink the form (H4) stays.
#[test]
fn the_form_gives_the_height_back_when_the_month_grid_closes() {
    on_ui_thread(|| {
        let (_r, _picker, form) = rich_form();
        let height = || {
            form.window()
                .size()
                .to_logical(form.window().scale_factor())
                .height
        };
        // No frame is drawn here, and Slint runs `changed` handlers (the form's "my height changed") with a frame.
        // A frame also visits the element tree, and that is what makes a conditional element (the month grid): until
        // then the content's height does not know about it (measured: 410 before the visit, 650 after).
        let settle = || {
            for _ in 0..2 {
                slint::platform::update_timers_and_animations();
                snipdeck_ui::layout::force_layout(form.window());
                i_slint_core::properties::ChangeTracker::run_change_handlers();
            }
        };
        settle();
        let before = height();
        assert!(
            before + 0.5 >= form.get_content_height(),
            "the form opens at its content's height: {before} of {}",
            form.get_content_height()
        );
        element(&form, "Pick a date", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        let open = height();
        assert!(
            open > before + 100.0,
            "the month grid makes the form taller: {before} -> {open}"
        );
        press(form.window(), &key(Key::Escape)); // closes the grid, not the form
        settle();
        assert!(form.window().is_visible());
        assert!(
            (height() - before).abs() < 0.5,
            "the form is {} px after the grid closed (was {before}, {open} with the grid)",
            height()
        );
    });
}

#[test]
fn multiline_enter_adds_a_line() {
    on_ui_thread(|| {
        let (_r, _p, form) = rich_form();
        type_text(form.window(), "one");
        press(form.window(), &key(Key::Return));
        type_text(form.window(), "two");
        assert!(form.window().is_visible(), "Enter did not submit");
        let fields = form.get_fields();
        assert_eq!(fields.row_data(0).expect("field").value, "one\ntwo");
        assert!(form.get_preview().starts_with("one\ntwo\nDue "));
        // Ctrl+Enter submits from inside the box.
        chord(form.window(), &[Key::Control], &key(Key::Return));
        assert!(!form.window().is_visible(), "Ctrl+Enter pasted");
    });
}

#[test]
fn toggle_field_shows_a_check_box() {
    on_ui_thread(|| {
        let (_r, _p, form) = rich_form();
        // Focus brings the toggle into view if the fields scroll.
        form.invoke_focus_field(2);
        slint::platform::update_timers_and_animations();
        let tick = element(&form, "PS", AccessibleRole::Checkbox);
        assert_eq!(tick.accessible_checked(), Some(false));
        assert!(!form.get_preview().contains("P.S."));
        press(form.window(), " ");
        assert_eq!(tick.accessible_checked(), Some(true));
        assert_eq!(form.get_fields().row_data(2).expect("field").value, "true");
        assert!(form.get_preview().ends_with("P.S. thanks"));
        press(form.window(), " ");
        assert_eq!(form.get_fields().row_data(2).expect("field").value, "");
        assert!(!form.get_preview().contains("P.S."));
    });
}

/// A day picked after another was typed went into the pasted text while the box went on showing the typed one.
#[test]
fn a_picked_day_replaces_the_typed_one_in_the_box_too() {
    on_ui_thread(|| {
        let (_r, _p, form) = rich_form();
        form.invoke_focus_field(1);
        slint::platform::update_timers_and_animations();
        type_text(form.window(), "2026-12-01");
        let shown = || element(&form, "Due", AccessibleRole::TextInput).accessible_value();
        assert_eq!(shown().as_deref(), Some("2026-12-01"));
        form.invoke_date_picked(1, 2026, 12, 3);
        let answer = form.get_fields().row_data(1).expect("field").value;
        assert!(form.get_preview().contains("Due 2026-12-03"));
        assert_eq!(shown(), Some(answer.clone()), "the box shows the answer");
        assert_ne!(answer, "2026-12-01");
        // Typing still goes the other way (the focus selects what is there).
        form.invoke_focus_field(1);
        slint::platform::update_timers_and_animations();
        type_text(form.window(), "2026-12-09");
        assert_eq!(shown().as_deref(), Some("2026-12-09"));
        assert!(form.get_preview().contains("Due 2026-12-09"));
    });
}

/// The same for a tick box and a choice: what is drawn is the row's answer, also after the user has changed it.
#[test]
fn a_changed_tick_or_choice_still_follows_its_row() {
    on_ui_thread(|| {
        let r = rig_asking("{choice:Size|S|M|L}{optional:PS} thanks{/optional}");
        let (_picker, form) = r.open_form(false);
        press(form.window(), &key(Key::DownArrow));
        form.invoke_focus_field(1);
        slint::platform::update_timers_and_animations();
        press(form.window(), " ");
        i_slint_core::properties::ChangeTracker::run_change_handlers();
        press(form.window(), " ");
        i_slint_core::properties::ChangeTracker::run_change_handlers();
        let checked = |label: &str, role| element(&form, label, role).accessible_checked();
        assert_eq!(checked("M", AccessibleRole::RadioButton), Some(true));
        assert_eq!(checked("PS", AccessibleRole::Checkbox), Some(false));
        let rows = form.get_fields();
        let mut size = rows.row_data(0).expect("size");
        assert_eq!((size.choice_index, size.value.as_str()), (1, "M"));
        size.choice_index = 2;
        size.value = "L".into();
        rows.set_row_data(0, size);
        let mut tick = rows.row_data(1).expect("tick");
        tick.value = "true".into();
        rows.set_row_data(1, tick);
        // Slint runs `changed` handlers with a frame, and no frame is drawn here.
        i_slint_core::properties::ChangeTracker::run_change_handlers();
        assert_eq!(checked("L", AccessibleRole::RadioButton), Some(true));
        assert_eq!(checked("M", AccessibleRole::RadioButton), Some(false));
        assert_eq!(checked("PS", AccessibleRole::Checkbox), Some(true));
    });
}

#[test]
fn a_choice_with_nothing_chosen_waits_for_a_pick_before_it_pastes() {
    on_ui_thread(|| {
        let r = rig_asking("See you {choose:Day|Friday|Monday}.");
        let (_picker, form) = r.open_form(false);
        let checked =
            |label: &str| element(&form, label, AccessibleRole::RadioButton).accessible_checked();
        assert_eq!(checked("Friday"), Some(false));
        assert_eq!(checked("Monday"), Some(false));
        assert_eq!(form.get_preview(), "See you \u{2039}Day\u{203a}.");
        press(form.window(), &key(Key::Return));
        slint::platform::update_timers_and_animations();
        assert!(form.window().is_visible(), "nothing to paste yet");
        assert!(form.get_showing_errors());
        assert_eq!(r.ctl.borrow().services().keyboard.sent.len(), 0);
        press(form.window(), &key(Key::DownArrow));
        slint::platform::update_timers_and_animations();
        assert_eq!(checked("Friday"), Some(true));
        press(form.window(), &key(Key::Return));
        slint::platform::update_timers_and_animations();
        assert!(!form.window().is_visible());
        let ctl = r.ctl.borrow();
        let Data::Text(text) = &ctl.services().clipboard.written[0].data()[0] else {
            panic!("text on the clipboard")
        };
        assert_eq!(text, "See you Friday.");
    });
}

#[test]
fn a_required_field_with_only_spaces_is_flagged_and_focused_and_nothing_is_pasted() {
    on_ui_thread(|| {
        let (_r, _p, form) = rich_form();
        // The window's own check only sees an empty string; the controller trims.
        type_text(form.window(), "   ");
        form.invoke_submit();
        slint::platform::update_timers_and_animations();
        assert!(form.window().is_visible(), "the form stays open");
        let field = form.get_fields().row_data(0).expect("field");
        assert_eq!(field.value.as_str(), "   ");
        assert_eq!(
            field.error.as_str(),
            FormTexts::get(&form).invoke_field_required().as_str(),
            "the spaces-only field says it is required"
        );
    });
}

/// The text the last use put on the clipboard.
fn used_text(r: &Rig) -> String {
    let ctl = r.ctl.borrow();
    let Data::Text(text) = &ctl.services().clipboard.written[0].data()[0] else {
        panic!("text on the clipboard")
    };
    text.clone()
}

fn error_of(form: &TemplateFillWindow, at: usize) -> String {
    form.get_fields().row_data(at).expect("field").error.into()
}

fn submit_by_keys(form: &TemplateFillWindow) {
    chord(form.window(), &[Key::Control], &key(Key::Return));
    slint::platform::update_timers_and_animations();
}

/// Presses Enter (with `modifiers`) and holds it until the system has repeated the key twice.
fn hold_enter(form: &TemplateFillWindow, modifiers: &[Key]) {
    let window = form.window();
    let send = |event| {
        window.dispatch_event(event);
        slint::platform::update_timers_and_animations();
    };
    for m in modifiers {
        send(WindowEvent::KeyPressed {
            text: key(*m).into(),
        });
    }
    let enter: slint::SharedString = key(Key::Return).into();
    send(WindowEvent::KeyPressed {
        text: enter.clone(),
    });
    for _ in 0..2 {
        send(WindowEvent::KeyPressRepeated {
            text: enter.clone(),
        });
    }
    send(WindowEvent::KeyReleased { text: enter });
    for m in modifiers {
        send(WindowEvent::KeyReleased {
            text: key(*m).into(),
        });
    }
}

/// Review of M22: the first press marked the box and its own key repeat sent it.
#[test]
fn a_held_enter_marks_an_emptied_field_and_does_not_send_it() {
    for modifiers in [&[Key::Control][..], &[]] {
        on_ui_thread(move || {
            let r = rig_asking("Ship to {field:City|Leeds}");
            let (_picker, form) = r.open_form(false);
            press(form.window(), &key(Key::Delete));
            slint::platform::update_timers_and_animations();
            hold_enter(&form, modifiers);
            assert!(
                form.window().is_visible(),
                "{modifiers:?}: marked, not sent"
            );
            assert_eq!(
                r.ctl.borrow().services().clipboard.log,
                Vec::<String>::new()
            );
            let marked = FormTexts::get(&form).invoke_field_emptied();
            assert_eq!(error_of(&form, 0), marked.as_str());
            // Let go and pressed again, it sends.
            press(form.window(), &key(Key::Return));
            slint::platform::update_timers_and_animations();
            assert!(!form.window().is_visible(), "{modifiers:?}");
            assert_eq!(used_text(&r), "Ship to ");
        });
    }
}

/// Blind round 7, M22: `{field:City|Leeds}`, the box cleared, Ctrl+Enter pasted "Ship to " with no word.
#[test]
fn a_suggestion_the_user_deleted_is_marked_first_and_a_second_enter_pastes_it_empty() {
    for second in [false, true] {
        on_ui_thread(move || {
            let r = rig_asking("Ship to {field:City|Leeds}");
            let (_picker, form) = r.open_form(false);
            // The suggestion is selected when the form opens.
            press(form.window(), &key(Key::Delete));
            slint::platform::update_timers_and_animations();
            assert_eq!(form.get_fields().row_data(0).expect("field").value, "");
            submit_by_keys(&form);
            assert!(form.window().is_visible(), "marked, not pasted");
            assert_eq!(
                r.ctl.borrow().services().clipboard.log,
                Vec::<String>::new()
            );
            assert_eq!(r.ctl.borrow().services().keyboard.sent.len(), 0);
            let marked = FormTexts::get(&form).invoke_field_emptied();
            assert_eq!(error_of(&form, 0), marked.as_str());
            element(&form, marked.as_str(), AccessibleRole::Text);
            assert_eq!(form.get_preview(), "Ship to \u{2039}City\u{203a}");
            if second {
                submit_by_keys(&form);
            } else {
                press(form.window(), &key(Key::Return));
                slint::platform::update_timers_and_animations();
            }
            assert!(!form.window().is_visible(), "empty on purpose");
            assert_eq!(used_text(&r), "Ship to ");
        });
    }
}

#[test]
fn enter_on_a_marked_field_pastes_also_when_it_is_not_the_last_one() {
    on_ui_thread(|| {
        let r = rig_asking("{field:City|Leeds}, {field:Zip|LS1}");
        let (_picker, form) = r.open_form(false);
        press(form.window(), &key(Key::Delete));
        submit_by_keys(&form);
        assert!(form.window().is_visible());
        assert_eq!(error_of(&form, 1), "", "only the emptied box is marked");
        press(form.window(), &key(Key::Return));
        slint::platform::update_timers_and_animations();
        assert!(!form.window().is_visible());
        assert_eq!(used_text(&r), ", LS1");
    });
}

#[test]
fn a_box_emptied_again_after_typing_is_marked_again() {
    on_ui_thread(|| {
        let r = rig_asking("Ship to {field:City|Leeds}");
        let (_picker, form) = r.open_form(false);
        press(form.window(), &key(Key::Delete));
        submit_by_keys(&form);
        type_text(form.window(), "York");
        chord(form.window(), &[Key::Control], "a");
        press(form.window(), &key(Key::Delete));
        slint::platform::update_timers_and_animations();
        assert_eq!(error_of(&form, 0), "");
        submit_by_keys(&form);
        assert!(form.window().is_visible(), "a new blank, marked anew");
        assert_eq!(
            error_of(&form, 0),
            FormTexts::get(&form).invoke_field_emptied().as_str()
        );
        assert_eq!(r.ctl.borrow().services().keyboard.sent.len(), 0);
    });
}

/// What the template itself leaves open is sent on the first Ctrl+Enter, as before.
#[test]
fn a_blank_the_template_allows_to_be_empty_is_not_marked() {
    on_ui_thread(|| {
        let r = rig_asking("To {field:CC|}.");
        let (_picker, form) = r.open_form(false);
        type_text(form.window(), "x");
        press(form.window(), &key(Key::Backspace));
        submit_by_keys(&form);
        assert!(!form.window().is_visible());
        assert_eq!(used_text(&r), "To .");
    });
}

/// Audit round 6, B F5: Enter on the field before a switched-off last one walked to Cancel.
#[test]
fn enter_passes_a_switched_off_last_field_and_pastes() {
    on_ui_thread(|| {
        let r = rig_asking("Hi {field:Name}{optional:Why}, because {field:Reason}{/optional}.");
        let (_p, form) = r.open_form(false);
        type_text(form.window(), "Alice");
        press(form.window(), &key(Key::Return));
        // The option stays off, so Reason is switched off and there is nowhere left to go.
        press(form.window(), &key(Key::Return));
        assert!(!form.window().is_visible(), "submitted");
        assert_eq!(r.ctl.borrow().services().keyboard.sent.len(), 1, "pasted");
    });
}

#[test]
fn enter_on_a_toggle_moves_on_without_flipping_it() {
    on_ui_thread(|| {
        let (r, _p, form) = rich_form();
        type_text(form.window(), "hello");
        form.invoke_focus_field(2);
        slint::platform::update_timers_and_animations();
        press(form.window(), "\n");
        // The toggle is the last field: Enter submits the form, unticked, as on any last field.
        assert!(
            !form.window().is_visible(),
            "Enter on the last field submits"
        );
        assert!(r.ctl.borrow().fill().is_none());
    });
}

#[test]
fn a_bad_date_is_flagged_on_its_field_and_keeps_the_form_open() {
    on_ui_thread(|| {
        let (r, _p, form) = rich_form();
        type_text(form.window(), "hello");
        form.invoke_focus_field(1);
        slint::platform::update_timers_and_animations();
        type_text(form.window(), "2026-02-30");
        chord(form.window(), &[Key::Control], &key(Key::Return));
        assert!(form.window().is_visible(), "still open");
        assert!(r.ctl.borrow().fill().is_some());
        let error = form.get_fields().row_data(1).expect("field").error;
        assert!(error.contains(&pc_dates().hint()), "{error}");
        assert_eq!(r.ctl.borrow().services().keyboard.sent.len(), 0);
        // The flagged field is focused with its text selected: typing replaces it, which clears the
        // error, and a real day goes through.
        type_text(form.window(), "2026-02-28");
        assert_eq!(form.get_fields().row_data(1).expect("field").error, "");
        chord(form.window(), &[Key::Control], &key(Key::Return));
        assert!(!form.window().is_visible());
    });
}

/// Blind test 2, M16: a closed form stayed in the accessibility tree with its last preview. Closed (Esc or a paste),
/// the window is let go of and made again on the next open; the answers are not kept.
#[test]
fn a_closed_form_window_is_dropped_and_made_again_on_the_next_open() {
    on_ui_thread(|| {
        let r = rig();
        let (_, form) = r.open_form(false);
        let weak = form.as_weak();
        press(form.window(), &key(Key::Escape));
        drop(form);
        slint::platform::update_timers_and_animations();
        assert!(r.fill.window().is_none(), "Esc lets go of the form");
        assert!(weak.upgrade().is_none(), "the window itself is gone");

        let (_, form) = r.open_form(false);
        assert!(form.window().is_visible(), "made again");
        assert_eq!(form.get_fields().row_data(0).expect("field").value, "");
        let weak = form.as_weak();
        type_text(form.window(), "Alice");
        press(form.window(), &key(Key::Return));
        type_text(form.window(), "1042");
        press(form.window(), &key(Key::Return));
        drop(form);
        slint::platform::update_timers_and_animations();
        assert!(r.fill.window().is_none(), "a finished form is let go of");
        assert!(weak.upgrade().is_none());
    });
}
