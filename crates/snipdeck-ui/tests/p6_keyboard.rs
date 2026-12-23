//! Package 6 of `docs/plans/finish-2026-12-22.md`: the keyboard, contrast-theme and spoken-name rows, each
//! measured on the running window.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "test code: a failure is a failed test"
)]

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use i_slint_core::{
    accessibility::AccessibleStringProperty,
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{ComponentHandle, Model, ModelRc, VecModel, platform::Key};
use snipdeck_ui::{
    BoardEntry, BoardManager, ColourState, ListEntry, ListManager, MainSection, MainWindow,
    PanelWindow, RecentRow, SystemLook, testing::Harness,
};

#[path = "support/mod.rs"]
mod support;
use support::{key, press};

#[path = "support/main_fixture.rs"]
mod main_fx;
#[path = "support/panel_fixture.rs"]
mod panel_fx;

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

/// Presses Tab until `label` has the focus.
fn tab_to<C: ComponentHandle>(h: &Harness<C>, label: &str) {
    let mut seen = Vec::new();
    for _ in 0..80 {
        press(h.component.window(), &key(Key::Tab));
        h.settle();
        let now = focused(h.component.window());
        if now == label {
            return;
        }
        seen.push(now);
    }
    panic!("Tab never reaches {label:?}: {seen:?}");
}

fn panel() -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, 320, 560);
    panel_fx::populate(&h.component);
    h
}

fn main_window() -> Harness<MainWindow> {
    let h = Harness::new(MainWindow::new, 1100, 700);
    main_fx::populate(&h.component);
    h
}

const DISMISS: &str = "Dismiss this hint";

// ---- critic-hint-dismiss-focus-and-esc ----------------------------------------------------------------------

#[test]
fn esc_on_the_panel_hint_dismisses_it_and_the_focus_lands_in_the_search() {
    let h = panel();
    h.component.invoke_focus_search();
    h.settle();
    let search = focused(h.component.window());
    h.component.set_hint(0);
    h.settle();
    let (gone, closed) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (g, c, weak) = (gone.clone(), closed.clone(), h.component.as_weak());
    h.component.on_hint_dismissed(move || {
        g.set(g.get() + 1);
        weak.unwrap().set_hint(-1);
    });
    h.component.on_close_requested(move || c.set(c.get() + 1));
    tab_to(&h, DISMISS);
    press(h.component.window(), &key(Key::Escape));
    h.settle();
    assert_eq!((gone.get(), closed.get()), (1, 0));
    assert_eq!(focused(h.component.window()), search);
}

#[test]
fn esc_in_the_search_does_not_dismiss_a_hint_that_replaced_a_focused_one() {
    let h = panel();
    h.component.set_hint(0);
    h.settle();
    let gone = Rc::new(Cell::new(0));
    let g = gone.clone();
    h.component.on_hint_dismissed(move || g.set(g.get() + 1));
    tab_to(&h, DISMISS);
    // The surface the hint belonged to leaves, and later another hint comes.
    h.component.set_hint(-1);
    h.settle();
    h.component.invoke_focus_search();
    h.component.set_hint(1);
    h.settle();
    press(h.component.window(), &key(Key::Escape));
    h.settle();
    assert_eq!(gone.get(), 0);
}

#[test]
fn enter_on_the_panel_hint_close_button_leaves_the_focus_in_the_search() {
    let h = panel();
    h.component.invoke_focus_search();
    h.settle();
    let search = focused(h.component.window());
    h.component.set_hint(0);
    h.settle();
    let weak = h.component.as_weak();
    h.component
        .on_hint_dismissed(move || weak.unwrap().set_hint(-1));
    tab_to(&h, DISMISS);
    press(h.component.window(), &key(Key::Return));
    h.settle();
    assert_eq!(focused(h.component.window()), search);
}

#[test]
fn esc_and_enter_on_the_main_window_hint_hand_the_focus_to_the_items() {
    for k in [Key::Escape, Key::Return] {
        let h = main_window();
        h.component.invoke_focus_items();
        h.settle();
        let items = focused(h.component.window());
        h.component.set_hint(0);
        h.settle();
        let gone = Rc::new(Cell::new(0));
        let (g, weak) = (gone.clone(), h.component.as_weak());
        h.component.on_hint_dismissed(move || {
            g.set(g.get() + 1);
            weak.unwrap().set_hint(-1);
        });
        tab_to(&h, DISMISS);
        press(h.component.window(), &key(k));
        h.settle();
        assert_eq!(gone.get(), 1, "{k:?}");
        assert_eq!(focused(h.component.window()), items, "{k:?}");
    }
}

// ---- critic-manager-row-invisible-high-contrast -------------------------------------------------------------

const HC_HIGHLIGHT: [u8; 3] = [0x1A, 0xEB, 0xFF];

fn highlight_pixels_in_row<C: ComponentHandle>(h: &Harness<C>, label: &str) -> usize {
    let row = ElementHandle::find_by_accessible_label(&h.component, label)
        .find(|e| e.accessible_role() == Some(AccessibleRole::ListItem))
        .expect("the row");
    let (p, s) = (row.absolute_position(), row.size());
    h.component.window().request_redraw();
    let frame = h.render();
    (p.y as u32..(p.y + s.height) as u32)
        .flat_map(|y| (p.x as u32..(p.x + s.width) as u32).map(move |x| (x, y)))
        .filter(|&(x, y)| frame.pixel(x, y) == HC_HIGHLIGHT)
        .count()
}

#[test]
fn in_a_contrast_theme_the_current_row_of_manage_lists_is_marked() {
    let h = Harness::new(ListManager::new, 560, 480);
    let entry = |name: &str| ListEntry {
        name: name.into(),
        ..Default::default()
    };
    h.component.set_lists(ModelRc::new(VecModel::from(vec![
        entry("one"),
        entry("two"),
    ])));
    h.component
        .global::<SystemLook<'_>>()
        .set_high_contrast(true);
    h.settle();
    let current = highlight_pixels_in_row(&h, "one");
    let other = highlight_pixels_in_row(&h, "two");
    assert!(
        current > 500 && other < 50,
        "current {current}, other {other}"
    );
}

#[test]
fn in_a_contrast_theme_the_current_row_of_manage_boards_is_marked() {
    let h = Harness::new(BoardManager::new, 560, 480);
    let entry = |name: &str| BoardEntry {
        name: name.into(),
        ..Default::default()
    };
    h.component.set_boards(ModelRc::new(VecModel::from(vec![
        entry("one"),
        entry("two"),
    ])));
    h.component
        .global::<SystemLook<'_>>()
        .set_high_contrast(true);
    h.settle();
    let current = highlight_pixels_in_row(&h, "one");
    let other = highlight_pixels_in_row(&h, "two");
    assert!(
        current > 500 && other < 50,
        "current {current}, other {other}"
    );
}

// ---- critic-lock-mark-dead-button ---------------------------------------------------------------------------

/// The mark is a button in both states, and does what its name says in each.
#[test]
fn the_lock_mark_is_a_button_that_unlocks_or_locks() {
    let h = panel();
    let asked: Rc<RefCell<Vec<&str>>> = Rc::default();
    let (l, u) = (asked.clone(), asked.clone());
    h.component
        .on_lock_requested(move || l.borrow_mut().push("lock"));
    h.component
        .on_unlock_requested(move || u.borrow_mut().push("unlock"));
    for (state, name) in [
        (2, "Unlock"),
        (1, "Sensitive items are unlocked. Click to lock them now."),
    ] {
        h.component.set_library_lock(state);
        h.settle();
        let mark: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, name).collect();
        assert_eq!(mark.len(), 1, "{name}");
        assert_eq!(mark[0].accessible_role(), Some(AccessibleRole::Button));
        mark[0].invoke_accessible_default_action();
    }
    assert_eq!(*asked.borrow(), ["unlock", "lock"]);
}

// ---- critic-paste-next-link-not-tab-stop, critic-stack-bar-plural -------------------------------------------

#[test]
fn set_a_paste_next_shortcut_is_a_tab_stop_of_full_height() {
    let h = panel();
    h.component.set_stack_visible(true);
    h.component.set_stack_count(3);
    h.component.set_stack_chord("".into());
    h.settle();
    let opened = Rc::new(Cell::new(0));
    let o = opened.clone();
    h.component
        .on_settings_requested(move || o.set(o.get() + 1));
    let label = "Set a Paste next shortcut in Settings";
    tab_to(&h, label);
    let button = ElementHandle::find_by_accessible_label(&h.component, label)
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .expect("a button");
    assert!(button.size().height >= 24.0, "{}", button.size().height);
    press(h.component.window(), &key(Key::Return));
    h.settle();
    assert_eq!(opened.get(), 1);
}

#[test]
fn a_stack_of_one_item_does_not_say_all_one() {
    let h = panel();
    h.component.set_stack_visible(true);
    h.component.set_stack_count(1);
    h.component.set_stack_position(1);
    h.component.set_stack_chord("Ctrl+Alt+V".into());
    h.settle();
    let names: Vec<String> = ElementHandle::find_by_element_type_name(&h.component, "Rectangle")
        .filter_map(|e| e.accessible_label())
        .map(|l| l.to_string())
        .filter(|l| l.contains("pasted"))
        .collect();
    assert!(
        names.iter().any(|n| n.starts_with("1 item pasted")),
        "{names:?}"
    );
}

// ---- critic-recent-page-step --------------------------------------------------------------------------------

#[test]
fn page_down_in_recent_steps_one_screen_of_recent_rows() {
    let h = main_window();
    h.component
        .set_rows(ModelRc::new(VecModel::from(Vec::new())));
    let entry = |id: i32| RecentRow {
        id,
        preview: format!("row {id}").into(),
        age_minutes: 1,
        ..Default::default()
    };
    h.component.set_recent_on(true);
    h.component.set_recent_rows(ModelRc::new(VecModel::from(
        (1..=80).map(entry).collect::<Vec<_>>(),
    )));
    h.component.set_section(MainSection::Recent);
    h.component.invoke_focus_items();
    h.settle();
    let list = ElementHandle::find_by_accessible_label(&h.component, "Recent")
        .find(|e| e.accessible_role() == Some(AccessibleRole::List))
        .expect("the Recent list");
    // The distance from one row to the next: the label's own box is only as tall as its text.
    let top = |label: &str| {
        ElementHandle::find_by_accessible_label(&h.component, label)
            .next()
            .expect("the row")
            .absolute_position()
            .y
    };
    let screen = (list.size().height / (top("row 2") - top("row 1"))).floor() as i32;
    press(h.component.window(), &key(Key::PageDown));
    h.settle();
    // Enter copies the current row: its id says where the cursor is (row N has id N).
    let copied = Rc::new(Cell::new(0));
    let c = copied.clone();
    h.component.on_recent_copied(move |id| c.set(id));
    press(h.component.window(), &key(Key::Return));
    h.settle();
    let step = copied.get() - 1;
    assert!(
        step >= screen - 2 && step <= screen,
        "Page Down moved {step} rows, a screen holds {screen}"
    );
    assert_eq!(h.component.get_recent_rows().row_count(), 80);
}

// ---- critic-segmented-outline-contrast ----------------------------------------------------------------------

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let lum = |p: [u8; 3]| {
        let lin = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[2])
    };
    (lum(a).max(lum(b)) + 0.05) / (lum(a).min(lum(b)) + 0.05)
}

#[test]
fn the_segmented_control_outline_reaches_three_to_one() {
    use snipdeck_ui::OnboardingWindow;
    for dark in [false, true] {
        let h = Harness::new(OnboardingWindow::new, 560, 700);
        h.component.set_dark(dark);
        h.component.set_step(0);
        h.settle();
        let group = ElementHandle::find_by_element_type_name(&h.component, "Segmented")
            .next()
            .expect("a segmented control");
        let (p, s) = (group.absolute_position(), group.size());
        h.component.window().request_redraw();
        let frame = h.render();
        let y = (p.y + s.height / 2.0) as u32;
        let line = frame.pixel(p.x as u32, y);
        let outside = frame.pixel(p.x as u32 - 3, y);
        let ratio = contrast(line, outside);
        assert!(
            ratio >= 3.0,
            "dark {dark}: {ratio:.2} ({line:?} on {outside:?})"
        );
    }
}

// ---- playtest-colours-dropdown-focus-steal ------------------------------------------------------------------

#[test]
fn showing_the_panel_does_not_take_the_keyboard_from_an_open_colours_drop_down() {
    let h = panel();
    h.component.set_colours_available(true);
    h.component.invoke_open_colours();
    h.settle();
    tab_to(&h, "Values as");
    press(h.component.window(), &key(Key::Return));
    h.settle();
    assert!(h.component.global::<ColourState<'_>>().get_dropdown_open());
    let open = focused(h.component.window());
    // The hotkey (or the tray) shows the Panel again, and a press lands on it.
    h.component.invoke_take_typing();
    h.component.invoke_park_focus();
    h.settle();
    assert!(!h.component.get_focus_parked());
    assert_eq!(focused(h.component.window()), open);
    assert!(h.component.global::<ColourState<'_>>().get_dropdown_open());
}
