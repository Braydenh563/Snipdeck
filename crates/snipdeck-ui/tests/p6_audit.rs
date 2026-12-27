//! Audit findings handed to package 6: keys typed into a Main group's name, arrows in the colour dialogs, and
//! Tab past the visible rows of the Tags window.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use i_slint_core::{
    accessibility::AccessibleStringProperty,
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{ComponentHandle, Model, ModelRc, VecModel, platform::Key};
use snipdeck_ui::{
    ChoiceEntry, ColourState, MainRow, MainWindow, PanelWindow, TagManager, testing::Harness,
};

#[path = "support/mod.rs"]
mod support;
use support::{key, press, type_text};

#[path = "support/main_fixture.rs"]
mod main_fx;

type Log = Rc<RefCell<Vec<String>>>;

/// The accessible name of what has the keyboard focus (its nearest accessible ancestor).
fn focused(window: &slint::Window) -> String {
    let mut cur: Option<ItemRc> = WindowInner::from_pub(window).focus_item.borrow().upgrade();
    while let Some(i) = cur {
        if i.is_accessible() {
            return i
                .accessible_string_property(AccessibleStringProperty::Label)
                .unwrap_or_default()
                .to_string();
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    String::new()
}

fn main_with_a_group() -> Harness<MainWindow> {
    let h = Harness::new(MainWindow::new, 1100, 700);
    main_fx::populate(&h.component);
    let mut rows: Vec<MainRow> = h.component.get_rows().iter().collect();
    rows.insert(
        0,
        MainRow {
            title: "Work".into(),
            is_header: true,
            group_count: 2,
            group_colour: -1,
            ..MainRow::default()
        },
    );
    h.component.set_rows(ModelRc::new(VecModel::from(rows)));
    h.settle();
    h
}

#[test]
fn a_slash_typed_into_a_main_group_name_stays_in_the_name() {
    let h = main_with_a_group();
    let log: Log = Rc::default();
    let l = log.clone();
    h.component
        .on_group_renamed(move |_, name| l.borrow_mut().push(name.to_string()));
    h.component.set_rename_row(0);
    h.component.set_rename_seq(1);
    h.settle();
    let w = h.component.window();
    type_text(w, "a/b");
    press(w, "\n");
    h.settle();
    assert_eq!(*log.borrow(), ["a/b"]);
}

#[test]
fn arrows_in_the_group_colour_dialog_move_and_enter_applies() {
    let h = main_with_a_group();
    let log: Log = Rc::default();
    let l = log.clone();
    h.component
        .on_group_colour_chosen(move |row, hue| l.borrow_mut().push(format!("{row}:{hue}")));
    h.component.invoke_open_group_colour(0);
    h.settle();
    let w = h.component.window();
    // The dialog itself has the keyboard when it opens; Tab goes to the colours.
    press(w, &key(Key::Tab));
    h.settle();
    press(w, &key(Key::RightArrow));
    press(w, &key(Key::RightArrow));
    h.settle();
    assert!(
        log.borrow().is_empty(),
        "an arrow applied: {:?}",
        log.borrow()
    );
    press(w, "\n");
    h.settle();
    assert_eq!(*log.borrow(), ["0:1"]);
}

/// The Tags window with 40 tags: far more than it shows at once.
fn many_tags() -> Harness<TagManager> {
    let h = Harness::new(TagManager::new, 420, 520);
    let tags: Vec<ChoiceEntry> = (0..40)
        .map(|i| ChoiceEntry {
            label: format!("t{i:02}").into(),
            ..ChoiceEntry::default()
        })
        .collect();
    h.component.set_tags(ModelRc::new(VecModel::from(tags)));
    h.settle();
    h
}

fn tab_until(window: &slint::Window, settle: impl Fn(), label: &str) {
    let mut last = String::new();
    for _ in 0..250 {
        press(window, &key(Key::Tab));
        settle();
        last = focused(window);
        if last == label {
            return;
        }
    }
    panic!("Tab never reaches {label:?}; it ends on {last:?}");
}

#[test]
fn tab_reaches_the_last_tag_of_a_long_list() {
    let h = many_tags();
    tab_until(h.component.window(), || h.settle(), "Delete tag t39");
}

/// After the user switched away and back, a press on an open Colours popup still asks for the keyboard (only a menu
/// or a sheet keeps what it has).
#[test]
fn a_press_on_an_open_colours_popup_asks_for_the_keyboard() {
    let asked = Rc::new(Cell::new(0));
    let h = Harness::new(PanelWindow::new, 320, 560);
    let ui = &h.component;
    let count = Rc::clone(&asked);
    ui.on_keyboard_requested(move || count.set(count.get() + 1));
    ui.set_colours_open(true);
    ui.global::<ColourState<'_>>().set_popup(1);
    ui.invoke_press_settled();
    assert_eq!(asked.get(), 1);
}

/// An empty list goes from its menu without a question, and is still named first (a cancelled question about
/// another list must not be what is deleted).
#[test]
fn deleting_an_empty_list_names_it_before_it_confirms() {
    let h = Harness::new(MainWindow::new, 1100, 700);
    main_fx::populate(&h.component);
    let mut lists = main_fx::lists();
    lists[2].count = 0;
    h.component.set_lists(ModelRc::new(VecModel::from(lists)));
    let log: Log = Rc::default();
    let l = log.clone();
    h.component
        .on_confirm_asked(move |kind, at| l.borrow_mut().push(format!("asked:{kind}:{at}")));
    let l = log.clone();
    h.component
        .on_list_delete_confirmed(move |at, _| l.borrow_mut().push(format!("delete:{at}")));
    let w = h.component.window();
    for _ in 0..40 {
        press(w, &key(Key::Tab));
        h.settle();
        if focused(w) == "Screenshots" || focused(w) == "All items" {
            break;
        }
    }
    press(w, &key(Key::Home));
    for _ in 0..6 {
        press(w, &key(Key::DownArrow));
    }
    press(w, &key(Key::Menu));
    h.settle();
    press(w, &key(Key::End));
    press(w, "\n");
    h.settle();
    assert_eq!(*log.borrow(), ["asked:1:2", "delete:2"]);
}

/// A name left by Tab is committed, and the window has its shortcuts again.
#[test]
fn leaving_a_group_name_by_tab_gives_the_window_its_keys_back() {
    let h = main_with_a_group();
    h.component.set_rename_row(0);
    h.component.set_rename_seq(1);
    h.settle();
    let w = h.component.window();
    h.component.invoke_focus_search();
    let search = focused(w);
    h.component.set_rename_seq(2);
    h.settle();
    // Tab leaves the field; go on until the keyboard is outside the items and the search.
    press(w, &key(Key::Tab));
    h.settle();
    for _ in 0..40 {
        if focused(w) == "All items" {
            break;
        }
        press(w, &key(Key::Tab));
        h.settle();
    }
    support::chord(w, &[Key::Control], "f");
    h.settle();
    assert_eq!(focused(w), search);
}
