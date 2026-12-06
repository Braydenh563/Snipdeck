//! Audit 4 M11/M12: in "Manage lists" and "Manage boards" the keyboard cursor stays in view after Home,
//! End, Page Up and Page Down, and F2 or Delete act only when the list itself has the focus (not when a
//! button in the window has it).

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::Cell, rc::Rc};

use slint::{ComponentHandle, ModelRc, VecModel};
use snipdeck_ui::{BoardEntry, BoardManager, ListEntry, ListManager, testing::Harness};

#[path = "support/mod.rs"]
mod support;
use slint::platform::Key;
use support::{key, press};

const ROWS: usize = 60;

#[test]
fn lists_cursor_follows_page_and_end_keys() {
    let h = Harness::new(ListManager::new, 560, 480);
    let m = &h.component;
    m.set_lists(ModelRc::new(VecModel::from(vec![
        ListEntry::default();
        ROWS
    ])));
    h.settle();
    let in_view = |m: &ListManager| {
        let top = m.get_cursor() as f32 * m.get_row_h();
        top + m.get_scroll_y() >= -0.5
            && top + m.get_row_h() + m.get_scroll_y() <= m.get_view_h() + 0.5
    };
    for k in [
        Key::End,
        Key::PageUp,
        Key::Home,
        Key::PageDown,
        Key::PageDown,
        Key::End,
    ] {
        press(h.component.window(), &key(k));
        h.settle();
        assert!(
            in_view(&h.component),
            "{k:?}: cursor {} out of view",
            h.component.get_cursor()
        );
    }
    assert_eq!(h.component.get_cursor(), ROWS as i32 - 1);
}

#[test]
fn boards_cursor_follows_page_and_end_keys() {
    let h = Harness::new(BoardManager::new, 560, 480);
    let m = &h.component;
    m.set_boards(ModelRc::new(VecModel::from(vec![
        BoardEntry::default();
        ROWS
    ])));
    h.settle();
    for k in [Key::End, Key::Home, Key::PageDown, Key::End] {
        press(h.component.window(), &key(k));
        h.settle();
        let m = &h.component;
        let top = m.get_cursor() as f32 * m.get_row_h();
        assert!(
            top + m.get_scroll_y() >= -0.5
                && top + m.get_row_h() + m.get_scroll_y() <= m.get_view_h() + 0.5,
            "{k:?}: cursor {} out of view",
            m.get_cursor()
        );
    }
}

#[test]
fn f2_edits_only_when_the_list_has_focus() {
    let h = Harness::new(ListManager::new, 560, 480);
    h.component
        .set_lists(ModelRc::new(VecModel::from(vec![ListEntry::default(); 3])));
    h.settle();
    let edits = Rc::new(Cell::new(0));
    let e = Rc::clone(&edits);
    h.component.on_edit_requested(move |_| e.set(e.get() + 1));
    press(h.component.window(), &key(Key::F2));
    assert_eq!(edits.get(), 1, "F2 on the list edits the row");
    // Tab moves the focus to a button: F2 there must not edit a row.
    press(h.component.window(), &key(Key::Tab));
    press(h.component.window(), &key(Key::F2));
    assert_eq!(edits.get(), 1, "F2 on a button edits nothing");
}

/// Blind 4 H4: the toast of a board deleted elsewhere (the board editor) shows in Manage boards too.
#[test]
fn boards_window_shows_the_hosts_toast() {
    let h = Harness::new(BoardManager::new, 560, 480);
    let m = &h.component;
    m.set_boards(ModelRc::new(VecModel::from(vec![BoardEntry::default(); 2])));
    h.settle();
    let before = h.render_settled();
    m.set_toast_text("Deleted board “Work”".into());
    m.set_toast_undo_label("Undo".into());
    let after = h.render_settled();
    let (w, hgt) = (560_u32, 480_u32);
    let differs = (hgt - 70..hgt - 10)
        .flat_map(|y| (150..w - 150).map(move |x| (x, y)))
        .any(|(x, y)| before.pixel(x, y) != after.pixel(x, y));
    assert!(differs, "no toast was drawn in the Manage boards window");
}
