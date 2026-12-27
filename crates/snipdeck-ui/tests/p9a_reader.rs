//! What a screen reader and the keyboard get in the Picker, the choosers and the grids (audit round 6, rows 4, 20 and
//! 70, and the audit of #274). Read from the accessible tree, as the platform adapter resolves it, not from Slint state.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use slint::{
    ComponentHandle, LogicalPosition, ModelRc, VecModel, platform::Key, platform::WindowEvent,
};
use snipdeck_ui::{
    ChooserNavGallery, ColourFormatRow, ColourState, ColourSwatch, ItemEditor, ItemKind,
    MonthGridGallery, PanelWindow, PickerScope, PickerWindow, SymbolGroup,
};

#[path = "support/mod.rs"]
mod support;
use support::{key, on_ui_thread, press, type_text};
#[path = "support/reader.rs"]
mod reader;
use reader::{focus_holder, live_texts, nodes, reader_focus};
#[path = "support/editor_fixture.rs"]
mod editor;
#[path = "support/main_fixture.rs"]
mod main_fx;
#[path = "support/panel_fixture.rs"]
mod panel_fx;
#[path = "support/picker_fixture.rs"]
mod picker_fx;

fn settle() {
    slint::platform::update_timers_and_animations();
}

/// As the adapter does before it reads the tree: rows and cells made by the last change exist.
fn settle_tree(window: &slint::Window) {
    settle();
    i_slint_core::window::WindowInner::from_pub(window).ensure_tree_instantiated();
}

fn spoken(window: &slint::Window) -> String {
    settle_tree(window);
    reader_focus(window).expect("something has the focus").label
}

// ---- Row 4: the Picker ------------------------------------------------------------------------------------------

fn picker() -> PickerWindow {
    let ui = PickerWindow::new().expect("picker");
    picker_fx::populate(&ui);
    ui.show().expect("show");
    settle();
    ui
}

#[test]
fn the_picker_says_which_result_is_selected_and_how_many_there_are() {
    on_ui_thread(|| {
        let ui = picker();
        picker_fx::set_rows(&ui, picker_fx::numbered_rows(30));
        settle();
        assert_eq!(live_texts(ui.window()), ["Snippet 01, 1 of 30"]);
        press(ui.window(), &key(Key::DownArrow));
        settle();
        assert_eq!(live_texts(ui.window()), ["Snippet 02, 2 of 30"]);
        // Far beyond the rows that exist: the list builds only the ones in view.
        for _ in 0..3 {
            press(ui.window(), &key(Key::PageDown));
        }
        settle();
        assert_eq!(live_texts(ui.window()), ["Snippet 26, 26 of 30"]);
    });
}

#[test]
fn the_picker_says_once_that_nothing_was_found() {
    on_ui_thread(|| {
        let ui = picker();
        type_text(ui.window(), "zzz");
        picker_fx::set_rows(&ui, Vec::new());
        settle();
        assert_eq!(live_texts(ui.window()), ["No matches"]);
        ui.invoke_reset();
        ui.set_scope(PickerScope::Pinned);
        settle();
        assert_eq!(live_texts(ui.window()), ["Nothing pinned yet"]);
    });
}

#[test]
fn a_change_of_scope_is_said_once_with_its_first_result() {
    on_ui_thread(|| {
        let ui = picker();
        picker_fx::set_rows(&ui, picker_fx::numbered_rows(3));
        settle();
        press(ui.window(), &key(Key::Tab));
        settle();
        assert_eq!(
            live_texts(ui.window()),
            ["This board: Snippet 01, 1 of 3"],
            "the same first row, another scope"
        );
        press(ui.window(), &key(Key::DownArrow));
        settle();
        assert_eq!(live_texts(ui.window()), ["Snippet 02, 2 of 3"]);
        press(ui.window(), &key(Key::Tab));
        settle();
        assert_eq!(live_texts(ui.window()), ["This list: Snippet 01, 1 of 3"]);
        type_text(ui.window(), "s");
        settle();
        assert_eq!(live_texts(ui.window()), ["Snippet 01, 1 of 3"]);
    });
}

#[test]
fn the_picker_never_speaks_the_text_of_a_hidden_row() {
    on_ui_thread(|| {
        let ui = picker();
        let rows = picker_fx::sample_rows();
        let at = rows
            .iter()
            .position(|r| r.kind == ItemKind::Sensitive)
            .expect("a sensitive row");
        ui.set_selected_index(i32::try_from(at).expect("small"));
        settle();
        let said = live_texts(ui.window()).join(" ");
        assert!(said.starts_with("Server password, "), "{said}");
        assert!(!said.contains("hunter2"), "{said}");
    });
}

// ---- Row 20: choosers, All lists, the calendar, the Colours grids -----------------------------------------------

#[test]
fn arrowing_in_a_chooser_speaks_the_row_under_the_highlight() {
    on_ui_thread(|| {
        let ui = ChooserNavGallery::new().expect("chooser");
        ui.show().expect("show");
        settle();
        assert_eq!(spoken(ui.window()), "Apple");
        press(ui.window(), &key(Key::DownArrow));
        settle();
        assert_eq!(spoken(ui.window()), "Apricot");
        press(ui.window(), &key(Key::End));
        settle();
        let last = reader_focus(ui.window()).expect("focus");
        assert_eq!(
            (last.role.as_str(), last.label.as_str()),
            ("ListItem", "Peach")
        );
    });
}

fn panel() -> PanelWindow {
    let ui = PanelWindow::new().expect("panel");
    panel_fx::populate(&ui);
    ui.set_colours_available(true);
    ui.set_symbols_available(true);
    ui.show().expect("show");
    ui.window().set_size(slint::LogicalSize::new(360.0, 560.0));
    settle();
    ui
}

/// Tabs on until the focus is held by the node `label`.
fn tab_to(ui: &PanelWindow, label: &str) {
    let mut met = Vec::new();
    for _ in 0..80 {
        let at = focus_holder(ui.window())
            .map(|n| n.label)
            .unwrap_or_default();
        if at == label {
            return;
        }
        met.push(at);
        press(ui.window(), &key(Key::Tab));
        settle();
    }
    panic!("Tab never reached {label}: {met:?}");
}

#[test]
fn arrowing_in_all_lists_speaks_every_row_past_the_separators() {
    on_ui_thread(|| {
        let ui = panel();
        ui.window().set_size(slint::LogicalSize::new(240.0, 560.0));
        settle();
        tab_to(&ui, "All lists");
        press(ui.window(), &key(Key::Return));
        settle();
        let count = nodes(ui.window())
            .iter()
            .filter(|n| n.role == "ListItem" && n.label == "New list")
            .count();
        assert_eq!(count, 1, "the menu is open");
        let (mut heard, mut places, mut ticked) = (Vec::new(), Vec::new(), Vec::new());
        press(ui.window(), &key(Key::Home));
        for _ in 0..40 {
            settle();
            let n = reader_focus(ui.window()).expect("focus");
            assert_eq!(n.role, "ListItem", "{n:?} after {heard:?}");
            if heard.contains(&n.label) {
                break;
            }
            // Its place counts the rows, not the lines drawn between them.
            places.push(n.place);
            ticked.extend((n.checked == "true").then(|| n.label.clone()));
            heard.push(n.label);
            press(ui.window(), &key(Key::DownArrow));
        }
        // The rows in the order they are drawn: nothing skipped, nothing said for its neighbour.
        assert_eq!(
            heard.last().map(String::as_str),
            Some("New list"),
            "{heard:?}"
        );
        let expected: Vec<String> = (0..heard.len())
            .map(|i| format!("{i}/{}", heard.len()))
            .collect();
        assert_eq!(places, expected, "{heard:?}");
        assert!(!ticked.is_empty(), "the current board or list is ticked");
        for list in ["Everyday", "Screenshots"] {
            assert!(heard.iter().any(|h| h == list), "{list} in {heard:?}");
        }
    });
}

#[test]
fn arrowing_in_the_calendar_speaks_the_whole_date() {
    on_ui_thread(|| {
        let ui = MonthGridGallery::new().expect("grid");
        ui.show().expect("show");
        settle();
        // Opens on today.
        assert_eq!(spoken(ui.window()), "October 17, 2026");
        // The day says its month: the heading does not say it as well.
        assert_eq!(live_texts(ui.window()), Vec::<String>::new());
        press(ui.window(), &key(Key::RightArrow));
        settle();
        assert_eq!(spoken(ui.window()), "October 18, 2026");
        press(ui.window(), &key(Key::Home));
        settle();
        assert_eq!(spoken(ui.window()), "October 1, 2026");
        press(ui.window(), &key(Key::LeftArrow));
        settle();
        assert_eq!(spoken(ui.window()), "September 30, 2026");
        press(ui.window(), &key(Key::PageDown));
        press(ui.window(), &key(Key::PageDown));
        settle();
        assert_eq!(spoken(ui.window()), "November 30, 2026");
        // Weeks that start on Sunday move the cells, not the answer.
        ui.set_sunday(true);
        settle();
        assert_eq!(spoken(ui.window()), "November 30, 2026");
    });
}

#[test]
fn arrowing_in_the_colours_grids_speaks_the_colour_and_the_format() {
    on_ui_thread(|| {
        let ui = panel();
        let state = ui.global::<ColourState<'_>>();
        let format = |label: &str, value: &str| ColourFormatRow {
            label: label.into(),
            value: value.into(),
            is_default: label == "HEX",
            can_be_default: true,
        };
        state.set_formats(ModelRc::new(VecModel::from(vec![
            format("HEX", "#0050c8"),
            format("RGB", "rgb(0, 80, 200)"),
            format("Name", "blue"),
        ])));
        let chip = |label: &str| ColourSwatch {
            label: label.into(),
            hex: label.into(),
            ..ColourSwatch::default()
        };
        state.set_scheme(ModelRc::new(VecModel::from(vec![
            chip("#0050c8"),
            chip("#c87800"),
        ])));
        ui.invoke_open_colours();
        settle();
        // The format rows, and the grid of the colour scheme (named after it).
        for (group, first, last) in [
            ("Formats", "HEX, #0050c8", "Name, blue"),
            ("Complementary", "#0050c8", "#c87800"),
        ] {
            tab_to(&ui, group);
            assert_eq!(spoken(ui.window()), first, "{group}");
            press(ui.window(), &key(Key::End));
            settle();
            assert_eq!(spoken(ui.window()), last, "{group}");
            assert_eq!(
                reader_focus(ui.window()).expect("focus").role,
                "ListItem",
                "{group}"
            );
        }
    });
}

// ---- Row 70: the Symbols group strip ----------------------------------------------------------------------------

#[test]
fn the_symbols_group_strip_is_named_and_speaks_each_group() {
    on_ui_thread(|| {
        let ui = panel();
        let names = ["Joy", "Love", "Animals", "Actions", "Greetings"];
        ui.set_symbol_groups(ModelRc::new(VecModel::from(
            names
                .iter()
                .zip(0..)
                .map(|(n, group)| SymbolGroup {
                    label: (*n).into(),
                    group,
                })
                .collect::<Vec<_>>(),
        )));
        // Kaomoji: its groups are words, so the strip is one of text buttons.
        ui.set_symbol_kind(2);
        ui.invoke_open_symbols();
        settle_tree(ui.window());
        tab_to(&ui, "Symbol groups");
        for name in names {
            assert_eq!(spoken(ui.window()), name);
            let role = reader_focus(ui.window()).expect("focus").role;
            assert_eq!(role, "Button", "{name}");
            press(ui.window(), &key(Key::RightArrow));
            settle();
        }
        // A search leaves fewer groups than the one the keyboard was on.
        ui.set_symbol_groups(ModelRc::new(VecModel::from(vec![
            SymbolGroup {
                label: "Joy".into(),
                group: 0,
            },
            SymbolGroup {
                label: "Love".into(),
                group: 1,
            },
        ])));
        assert_eq!(spoken(ui.window()), "Love");
        press(ui.window(), &key(Key::LeftArrow));
        assert_eq!(spoken(ui.window()), "Joy");
    });
}

// ---- The audit of #274 ------------------------------------------------------------------------------------------

fn template_editor() -> ItemEditor {
    let ui = ItemEditor::new().expect("editor");
    editor::text_item(&ui);
    ui.set_kind_index(3);
    ui.show().expect("show");
    ui.window().set_size(slint::LogicalSize::new(560.0, 1400.0));
    settle();
    ui
}

#[test]
fn a_placeholder_chip_says_what_it_does_and_the_hint_is_in_the_tree() {
    on_ui_thread(|| {
        let ui = template_editor();
        let all = nodes(ui.window());
        let chips: Vec<_> = all
            .iter()
            .filter(|n| n.role == "Button" && n.label.starts_with("Insert {"))
            .collect();
        assert!(chips.len() > 4, "{chips:?}");
        for c in &chips {
            assert!(!c.description.is_empty(), "{} says nothing more", c.label);
        }
        assert!(
            all.iter().any(|n| n.label == "Placeholders"
                && n.description
                    .starts_with("Choose one to add it at the cursor")),
            "the group is named and carries the hint"
        );
    });
}

#[test]
fn tab_into_a_long_text_keeps_the_caret_and_into_a_name_selects_it() {
    on_ui_thread(|| {
        let ui = ItemEditor::new().expect("editor");
        editor::text_item(&ui);
        ui.set_content("First line\nSecond line".into());
        ui.set_item_title("Old name".into());
        ui.set_more_open(true);
        ui.show().expect("show");
        settle();
        let to = |label: &str| {
            for _ in 0..60 {
                if focus_holder(ui.window()).is_some_and(|n| n.label == label) {
                    return;
                }
                press(ui.window(), &key(Key::Tab));
                settle();
            }
            panic!("Tab never reached {label}: {:?}", focus_holder(ui.window()));
        };
        to("Title");
        to("Content");
        type_text(ui.window(), "x");
        settle();
        let content = ui.get_content();
        assert_eq!(
            content.len(),
            "First line\nSecond line".len() + 1,
            "{content:?}"
        );
        to("Title");
        type_text(ui.window(), "New");
        settle();
        assert_eq!(ui.get_item_title(), "New");
    });
}

// Reported by hand once and never confirmed: the wheel over the form took the keyboard from the field.
#[test]
fn the_wheel_does_not_take_the_keyboard_from_the_field() {
    on_ui_thread(|| {
        let ui = ItemEditor::new().expect("editor");
        editor::text_item(&ui);
        ui.show().expect("show");
        ui.window().set_size(slint::LogicalSize::new(480.0, 420.0));
        settle();
        let before = focus_holder(ui.window()).expect("the editor opens with the focus in a field");
        for step in [-300.0, -300.0, -2000.0, 2000.0] {
            ui.window().dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(240.0, 200.0),
                delta_x: 0.0,
                delta_y: step,
            });
            settle();
            let now = focus_holder(ui.window()).expect("still focused");
            assert_eq!(now.label, before.label, "after a scroll by {step}");
        }
    });
}

// ---- Groups (blind round 7, M15 and L5) ---------------------------------------------------------------------------

#[test]
fn the_panel_list_says_whether_the_group_under_the_cursor_is_folded() {
    on_ui_thread(|| {
        let ui = PanelWindow::new().expect("panel");
        panel_fx::populate(&ui);
        ui.show().expect("show");
        let with_header = |folded: bool| {
            let mut rows = panel_fx::sample_rows();
            rows.truncate(3);
            rows.insert(
                0,
                snipdeck_ui::PanelRow {
                    title: "Work".into(),
                    is_header: true,
                    group_count: 2,
                    group_colour: -1,
                    group_collapsed: folded,
                    ..Default::default()
                },
            );
            rows
        };
        panel_fx::set_rows(&ui, with_header(false));
        ui.set_selected_index(0);
        let says = |ui: &PanelWindow, text: &str| {
            settle_tree(ui.window());
            nodes(ui.window()).iter().any(|n| n.value == text)
        };
        assert!(says(&ui, "group Work, 2 items, unfolded"));
        panel_fx::set_rows(&ui, with_header(true));
        ui.set_selected_index(0);
        assert!(says(&ui, "group Work, 2 items, folded"));
        // An item is still said by its title alone.
        ui.set_selected_index(1);
        let title = panel_fx::sample_rows()[0].title.to_string();
        assert!(says(&ui, &title));
    });
}

#[test]
fn the_main_list_says_whether_the_group_is_folded_and_has_a_new_group_at_once() {
    on_ui_thread(|| {
        let ui = snipdeck_ui::MainWindow::new().expect("main");
        main_fx::populate(&ui);
        ui.show().expect("show");
        settle_tree(ui.window());
        let mut rows = main_fx::sample_rows();
        rows.truncate(3);
        let model = std::rc::Rc::new(VecModel::from(rows));
        ui.set_rows(ModelRc::from(model.clone()));
        settle_tree(ui.window());
        // The row becomes a header in place, as the host does it: no new list, no other list opened.
        let header = |folded: bool| snipdeck_ui::MainRow {
            title: "Work".into(),
            is_header: true,
            group_count: 2,
            group_colour: -1,
            group_collapsed: folded,
            ..Default::default()
        };
        slint::Model::set_row_data(&*model, 0, header(false));
        ui.set_has_groups(true);
        settle_tree(ui.window());
        let all = nodes(ui.window());
        assert!(
            all.iter()
                .any(|n| n.role == "Button" && n.label == "group Work, 2 items"),
            "the header is in the tree"
        );
        assert!(
            all.iter()
                .any(|n| n.value == "group Work, 2 items, unfolded")
        );
        slint::Model::set_row_data(&*model, 0, header(true));
        settle_tree(ui.window());
        assert!(
            nodes(ui.window())
                .iter()
                .any(|n| n.value == "group Work, 2 items, folded")
        );
        // Delete acts on the highlighted items, also with the cursor on a header: their number is said.
        ui.set_selected_count(2);
        settle_tree(ui.window());
        assert!(
            nodes(ui.window())
                .iter()
                .any(|n| n.value == "group Work, 2 items, folded, 2 selected")
        );
    });
}
