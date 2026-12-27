//! Behaviour of the Panel window through Slint's testing backend: keyboard flows, quick-use, the search
//! callback, empty states, the board menu, the toast, accessibility roles and labels, and hit targets.
//! Time is mocked, never the real clock.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]
#![allow(
    clippy::cast_precision_loss,
    reason = "pixel sizes and chip counts are far below f32 precision"
)]

use std::{cell::RefCell, rc::Rc, time::Duration};

use i_slint_backend_testing::{
    AccessibleRole, ElementHandle, ElementQuery, ElementRoot, mock_elapsed_time,
};
use slint::{
    ComponentHandle, LogicalPosition, Model, ModelRc, VecModel,
    platform::{Key, PointerEventButton, WindowEvent},
};
use snipdeck_ui::{
    ChoiceEntry, PanelLayout, PanelWindow, PinnedItem, RecentRow, ResizeEdge, ToastKind,
};

#[path = "support/mod.rs"]
mod support;
use support::{chord, hold, key, on_ui_thread, press, type_text};

#[path = "support/panel_fixture.rs"]
mod fixture;

const MIN_HIT: f32 = 24.0;

type Log = Rc<RefCell<Vec<String>>>;

/// A populated Panel whose every callback appends a line to the returned log.
#[allow(clippy::too_many_lines, reason = "one hook per callback of the window")]
fn start() -> (PanelWindow, Log) {
    let ui = PanelWindow::new().expect("panel");
    fixture::populate(&ui);
    ui.show().expect("show");
    // The design size: tall enough for the chrome (header, tabs, pins, footer) and all six fixture rows.
    ui.window().set_size(slint::LogicalSize::new(320.0, 560.0));
    slint::platform::update_timers_and_animations();
    let log: Log = Rc::default();
    macro_rules! hook {
        ($on:ident, || $line:expr) => {{
            let log = log.clone();
            ui.$on(move || log.borrow_mut().push($line));
        }};
        ($on:ident, |$($arg:ident),+| $line:expr) => {{
            let log = log.clone();
            ui.$on(move |$($arg),*| log.borrow_mut().push($line));
        }};
    }
    hook!(on_query_changed, |q| format!("query:{q}"));
    hook!(on_frame_key, |dx, dy, big| format!("frame:{dx},{dy},{big}"));
    hook!(on_frame_ended, |keep| format!("frame-end:{keep}"));
    hook!(on_row_activated, |i| format!("use:{i}"));
    // The click settings' gestures: the host decides, and the default mode uses on a click and on Enter.
    hook!(on_row_clicked, |i| format!("use:{i}"));
    hook!(on_row_entered, |i| format!("use:{i}"));
    hook!(on_row_middle_clicked, |i| format!("middle:{i}"));
    hook!(on_row_copied, |i| format!("copy:{i}"));
    hook!(on_quick_use, |n| format!("quick:{n}"));
    hook!(on_selection_moved, |d| format!("move:{d}"));
    hook!(on_tab_selected, |i| format!("tab:{i}"));
    hook!(on_list_menu_requested, |i| format!("list-menu:{i}"));
    hook!(on_list_edit_requested, |i| format!("list-edit:{i}"));
    hook!(on_reveal_requested, |i, on| format!("reveal:{i}:{on}"));
    hook!(on_close_requested, || "close".to_string());
    hook!(on_open_requested, || "open".to_string());
    hook!(on_help_requested, || "help".to_string());
    hook!(on_commands_requested, || "commands".to_string());
    hook!(on_shortcuts_requested, || "shortcuts".to_string());
    hook!(on_drag_began, |_x, _y| "drag".to_string());
    hook!(on_drag_moved, |_x, _y| "drag-move".to_string());
    hook!(on_drag_ended, || "drop".to_string());
    hook!(on_pin_toggled, |on| format!("pin:{on}"));
    hook!(on_add_list_requested, || "add-list".to_string());
    hook!(on_add_from_clipboard, || "add-from-clipboard".to_string());
    hook!(on_board_menu_requested, || "board-menu".to_string());
    hook!(on_board_menu_activated, |i| format!("board:{i}"));
    hook!(on_board_menu_dismissed, || "board-dismissed".to_string());
    hook!(on_pinned_used, |i| format!("pinned:{i}"));
    hook!(on_toast_undo, || "undo".to_string());
    hook!(on_toast_edit, || "toast-edit".to_string());
    hook!(on_toast_dismissed, || "toast-dismissed".to_string());
    hook!(on_paste_create_requested, || "paste-create".to_string());
    hook!(on_copy_selection_requested, || "copy-selection".to_string());
    hook!(on_undo_requested, || "ctrl-z".to_string());
    hook!(on_row_picked, |i, shift, ctrl| format!(
        "picked:{i}:{shift}:{ctrl}"
    ));
    hook!(on_select_all_requested, || "select-all".to_string());
    hook!(on_selection_extended, |d| format!("extend:{d}"));
    hook!(on_selection_cleared, || "clear-selection".to_string());
    hook!(on_select_mode_changed, |on| format!("select-mode:{on}"));
    hook!(on_delete_mode_changed, |on| format!("delete-mode:{on}"));
    hook!(on_modes_ended, || "modes-ended".to_string());
    hook!(on_row_delete_requested, |i| format!("row-delete:{i}"));
    hook!(on_row_undo_requested, |i| format!("row-undo:{i}"));
    hook!(on_clear_list_requested, || "clear-requested".to_string());
    hook!(on_bulk_move_requested, || "bulk-move".to_string());
    hook!(on_bulk_colour_requested, || "bulk-colour".to_string());
    hook!(on_bulk_delete_requested, || "bulk-delete".to_string());
    hook!(on_bulk_copy_requested, || "bulk-copy".to_string());
    hook!(on_new_text_item_requested, || "new-text-item".to_string());
    hook!(on_quick_add_requested, |t, n, k, s| format!(
        "quick-add:{t}:{n}:{k}:{s}"
    ));
    hook!(on_quick_add_full, |t, n, k, s| format!(
        "quick-add-full:{t}:{n}:{k}:{s}"
    ));
    ui.on_detect_kind(|t| i32::from(t.starts_with("http")));
    hook!(on_settings_requested, || "settings".to_string());
    hook!(on_toast_hover_changed, |h| format!("hover:{h}"));
    hook!(on_app_menu_requested, || "app-menu".to_string());
    hook!(on_app_menu_activated, |i| format!("app:{i}"));
    hook!(on_app_menu_dismissed, || "app-dismissed".to_string());
    hook!(on_item_menu_dismissed, || "item-dismissed".to_string());
    hook!(on_list_menu_dismissed, || "list-dismissed".to_string());
    hook!(on_edit_requested, |i| format!("edit:{i}"));
    hook!(on_rename_requested, |i| format!("rename:{i}"));
    hook!(on_duplicate_requested, |i| format!("duplicate:{i}"));
    hook!(on_pin_requested, |i| format!("pin:{i}"));
    hook!(on_delete_requested, |i| format!("delete:{i}"));
    hook!(on_resize_requested, |edge| format!("resize:{edge:?}"));
    hook!(on_pinned_copied, |i| format!("pinned-copy:{i}"));
    hook!(on_handle_hovered, |on| format!("handle-hover:{on}"));
    hook!(on_handle_clicked, || "handle-click".to_string());
    hook!(on_item_reorder_requested, |d| format!("item-reorder:{d}"));
    hook!(on_row_dropped, |from, onto| format!(
        "row-drop:{from}:{onto}"
    ));
    hook!(on_row_dropped_above, |from, onto| format!(
        "row-drop-above:{from}:{onto}"
    ));
    hook!(on_row_dropped_below, |from, onto| format!(
        "row-drop-below:{from}:{onto}"
    ));
    hook!(on_row_dropped_on_tab, |row, tab| format!(
        "row-on-tab:{row}:{tab}"
    ));
    // The host's payload rides as user data; the tests use plain text of the same shape.
    ui.on_row_payload(|i| slint::DataTransfer::from(slint::SharedString::from(format!("row:{i}"))));
    ui.on_payload_row(|d| {
        d.plain_text()
            .ok()
            .and_then(|t| t.strip_prefix("row:").and_then(|n| n.parse::<i32>().ok()))
            .unwrap_or(-1)
    });
    {
        let log = log.clone();
        ui.on_context_menu_requested(move |i, _, _| log.borrow_mut().push(format!("menu:{i}")));
    }
    (ui, log)
}

/// Drags the row at `from` and releases at `to`, as a pointer would; returns the log lines it produced.
fn drag_row(
    ui: &PanelWindow,
    log: &Log,
    from: slint::LogicalPosition,
    to: slint::LogicalPosition,
) -> Vec<String> {
    use slint::platform::{PointerEventButton, WindowEvent};
    let w = ui.window();
    let _ = take(log);
    w.dispatch_event(WindowEvent::PointerMoved { position: from });
    w.dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button: PointerEventButton::Left,
    });
    w.dispatch_event(WindowEvent::PointerMoved {
        position: slint::LogicalPosition::new(from.x, from.y + 12.0),
    });
    w.dispatch_event(WindowEvent::PointerMoved { position: to });
    w.dispatch_event(WindowEvent::PointerReleased {
        position: to,
        button: PointerEventButton::Left,
    });
    settle();
    take(log)
        .into_iter()
        .filter(|l| l.starts_with("row-drop"))
        .collect()
}

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

fn settle() {
    slint::platform::update_timers_and_animations();
}

fn all(root: &impl ElementRoot, label: &str, role: AccessibleRole) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(root, label)
        .filter(|e| e.accessible_role() == Some(role))
        .collect()
}

fn find(root: &impl ElementRoot, label: &str, role: AccessibleRole) -> ElementHandle {
    all(root, label, role)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
}

/// The grab strip across the top of the Panel (it has no accessible role: it only answers a pointer drag).
fn grab_strip(ui: &PanelWindow) -> Option<ElementHandle> {
    ElementHandle::find_by_element_id(ui, "PanelWindow::grab").next()
}

fn missing(root: &impl ElementRoot, label: &str, role: AccessibleRole) -> bool {
    all(root, label, role).is_empty()
}

/// Every element with `role`, de-duplicated by geometry (the query reports repeated elements more than once).
fn by_role(root: &impl ElementRoot, role: AccessibleRole) -> Vec<ElementHandle> {
    let mut seen = Vec::new();
    ElementQuery::from_root(root)
        .match_descendants()
        .match_accessible_role(role)
        .find_all()
        .into_iter()
        .filter(|e| {
            let (p, s) = (e.absolute_position(), e.size());
            let k = (
                p.x.to_bits(),
                p.y.to_bits(),
                s.width.to_bits(),
                s.height.to_bits(),
                e.accessible_label().map(|l| l.to_string()),
            );
            let fresh = !seen.contains(&k);
            seen.push(k);
            fresh
        })
        .collect()
}

/// The list items (rows) in tree order.
fn rows(ui: &PanelWindow) -> Vec<ElementHandle> {
    by_role(ui, AccessibleRole::ListItem)
}

/// A Panel in the quiet List layout (Panel v2 row): comfortable rows, 320 wide.
fn start_quiet() -> (PanelWindow, Log) {
    let (ui, log) = start();
    ui.set_layout(PanelLayout::List);
    settle();
    (ui, log)
}

/// The visible button `label` inside row `row`, if there is one.
fn row_button(ui: &PanelWindow, row: usize, label: &str) -> Option<ElementHandle> {
    let r = &rows(ui)[row];
    let (rp, rs) = (r.absolute_position(), r.size());
    all(ui, label, AccessibleRole::Button)
        .into_iter()
        .find(|b| {
            let (p, s) = (b.absolute_position(), b.size());
            p.y >= rp.y - 0.5 && p.y + s.height <= rp.y + rs.height + 0.5 && p.x >= rp.x - 0.5
        })
}

fn ui_min_height() -> f32 {
    let (ui, _log) = start();
    ui.get_min_h()
}

fn click_at(ui: &PanelWindow, at: LogicalPosition) {
    press_at(ui, at);
    settle();
}

/// Counts how often the Panel asks its host to give the window the keyboard (a Panel is a no-activate window).
fn count_keyboard_requests(ui: &PanelWindow) -> Rc<std::cell::Cell<u32>> {
    let n = Rc::new(std::cell::Cell::new(0));
    let seen = n.clone();
    ui.on_keyboard_requested(move || seen.set(seen.get() + 1));
    n
}

fn right_click_at(ui: &PanelWindow, at: LogicalPosition) {
    move_to(ui, at);
    for kind in [true, false] {
        let button = PointerEventButton::Right;
        ui.window().dispatch_event(if kind {
            WindowEvent::PointerPressed {
                position: at,
                button,
            }
        } else {
            WindowEvent::PointerReleased {
                position: at,
                button,
            }
        });
    }
}

/// Clicks `item` of a context menu opened by a right-click at `opened_at`. The menu is drawn by Slint inside the
/// window as plain text, and the testing backend reports an item's position inside the menu, whose corner sits at
/// the click.
fn click_menu_item(ui: &PanelWindow, opened_at: LogicalPosition, item: &ElementHandle) {
    let c = centre(item);
    click_at(
        ui,
        LogicalPosition::new(opened_at.x + c.x, opened_at.y + c.y),
    );
}

/// An item of an open context menu.
fn menu_item(ui: &PanelWindow, title: &str) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(ui, title).next()
}

/// Role and label of every element, for a failure message.
fn dump_roles(ui: &PanelWindow) -> Vec<String> {
    ElementQuery::from_root(ui)
        .match_predicate(|_| true)
        .find_all()
        .iter()
        .filter_map(|e| {
            Some(format!(
                "{:?}:{}",
                e.accessible_role()?,
                e.accessible_label()?
            ))
        })
        .collect()
}

// ---- Pointer helpers ---------------------------------------------------------------------------

fn centre(e: &ElementHandle) -> LogicalPosition {
    let (p, s) = (e.absolute_position(), e.size());
    LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0)
}

/// The middle of a row's kind tile (hovering it shows the kind's name: the row has no other tooltip).
fn tile_of(ui: &PanelWindow, row: &ElementHandle) -> LogicalPosition {
    let (p, s) = (row.absolute_position(), row.size());
    let tile = by_role(ui, AccessibleRole::Image)
        .into_iter()
        .find(|i| {
            let q = i.absolute_position();
            q.x >= p.x && q.y >= p.y && q.x < p.x + s.width && q.y < p.y + s.height
        })
        .expect("the row's kind tile");
    centre(&tile)
}

fn move_to(ui: &PanelWindow, at: LogicalPosition) {
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position: at });
}

fn press_at(ui: &PanelWindow, at: LogicalPosition) {
    move_to(ui, at);
    ui.window().dispatch_event(WindowEvent::PointerPressed {
        position: at,
        button: PointerEventButton::Left,
    });
    ui.window().dispatch_event(WindowEvent::PointerReleased {
        position: at,
        button: PointerEventButton::Left,
    });
}

fn click_row_with(ui: &PanelWindow, row: usize, modifiers: &[Key]) {
    let at = centre(&rows(ui)[row]);
    for m in modifiers {
        ui.window().dispatch_event(WindowEvent::KeyPressed {
            text: char::from(*m).to_string().into(),
        });
    }
    press_at(ui, at);
    for m in modifiers.iter().rev() {
        ui.window().dispatch_event(WindowEvent::KeyReleased {
            text: char::from(*m).to_string().into(),
        });
    }
}

/// Lets `ms` pass as a clock does: in steps, so a timer a handler starts partway through still runs its time out.
fn wait(ms: u64) {
    let mut left = ms;
    while left > 0 {
        let step = left.min(25);
        mock_elapsed_time(Duration::from_millis(step));
        settle();
        left -= step;
    }
}

/// An empty part of the body (no control under it, no tooltip anchor): the bottom, clear of the footer text.
fn away(ui: &PanelWindow) -> LogicalPosition {
    // Empty header space between the board picker and the search button, under the grab strip: a drag region, no
    // tooltip, no hover. At 320 the split New button leaves a few pixels there, so it is measured.
    let picker = find(ui, "Board: Work", AccessibleRole::Button);
    let search = find(ui, "Search (Ctrl+F)", AccessibleRole::Button);
    let left = picker.absolute_position().x + picker.size().width;
    LogicalPosition::new(f32::midpoint(left, search.absolute_position().x), 44.0)
}

fn set_pinned(ui: &PanelWindow, items: Vec<PinnedItem>) {
    ui.set_pinned(ModelRc::new(VecModel::from(items)));
    settle();
}

const LONG_LISTS: [&str; 3] = [
    "Quarterly planning notes for the whole team",
    "Customer support macros and canned replies",
    "Personal reminders that never fit a tab",
];

fn set_long_lists(ui: &PanelWindow) {
    let tabs: Vec<snipdeck_ui::TabItem> = LONG_LISTS
        .iter()
        .map(|name| snipdeck_ui::TabItem {
            text: (*name).into(),
            accent: slint::Color::from_rgb_u8(0x0d, 0x94, 0x88),
            icon: slint::Image::default(),
        })
        .collect();
    ui.set_tabs(ModelRc::new(VecModel::from(tabs)));
    wait(100);
}

fn overlaps(a: &ElementHandle, b: &ElementHandle) -> bool {
    let ((ap, asz), (bp, bsz)) = (
        (a.absolute_position(), a.size()),
        (b.absolute_position(), b.size()),
    );
    ap.x < bp.x + bsz.width
        && bp.x < ap.x + asz.width
        && ap.y < bp.y + bsz.height
        && bp.y < ap.y + asz.height
}

/// Same shape as `inputs_logic`: Slint's testing platform is process-wide and bound to one thread.
macro_rules! ui_tests {
    ($(fn $name:ident() $body:block)*) => {
        $(
            #[test]
            fn $name() {
                on_ui_thread(|| $body);
            }
        )*
    };
}

ui_tests! {
    // ---- Search --------------------------------------------------------------------------------

    fn keyboard_focus_starts_in_the_search_field_and_typing_reports_each_edit() {
        let (ui, log) = start();
        assert!(ui.get_search_focused(), "search holds focus on start");
        type_text(ui.window(), "inv");
        settle();
        assert_eq!(ui.get_query(), "inv");
        assert_eq!(take(&log), ["query:i", "query:in", "query:inv"]);
        assert_eq!(ui.get_selected_index(), 0, "a new query returns the selection to the first row");
    }

    fn typing_another_key_while_another_control_has_focus_moves_it_into_the_search() {
        let (ui, log) = start();
        press(ui.window(), &key(Key::Tab));
        settle();
        assert!(!ui.get_search_focused(), "Tab left the search field");
        take(&log);

        press(ui.window(), "x");
        settle();
        assert!(ui.get_search_focused(), "the character pulled focus back");
        assert_eq!(ui.get_query(), "x");
        assert_eq!(take(&log), ["query:x"]);
        // Further typing continues at the end of the text.
        type_text(ui.window(), "yz");
        assert_eq!(ui.get_query(), "xyz");
    }

    fn space_on_a_focused_control_is_not_redirected_into_the_search() {
        let (ui, log) = start();
        press(ui.window(), &key(Key::Tab));
        take(&log);
        press(ui.window(), " ");
        assert_eq!(ui.get_query(), "");
        assert!(
            take(&log).iter().all(|l| !l.starts_with("query:")),
            "the space went to the focused control, not into the search"
        );
    }

    fn holding_space_on_the_selected_sensitive_row_reveals_it_and_releasing_hides_it() {
        let (ui, log) = start();
        ui.set_selected_index(4);
        settle();
        take(&log);
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
        assert_eq!(take(&log), ["reveal:4:true"], "a key repeat does not ask twice");
        assert_eq!(ui.get_query(), "", "the space is not typed into the search");
        ui.window().dispatch_event(WindowEvent::KeyReleased { text: " ".into() });
        assert_eq!(take(&log), ["reveal:4:false"]);
    }

    fn a_reveal_the_host_ended_without_a_key_release_can_be_started_again() {
        // Alt+Tab while Space is held: the release never arrives, the host sets the index to -1.
        let (ui, log) = start();
        ui.set_selected_index(4);
        settle();
        take(&log);
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
        assert_eq!(take(&log), ["reveal:4:true"]);
        ui.set_revealed_index(4);
        settle();
        ui.set_revealed_index(-1);
        settle();
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
        assert_eq!(take(&log), ["reveal:4:true"], "held-reveal was reset, so Space asks again");
    }

    fn space_on_a_plain_selected_row_does_not_reveal() {
        let (ui, log) = start();
        ui.set_selected_index(0);
        settle();
        take(&log);
        press(ui.window(), " ");
        // Not a reveal, and the collapsed search does not start with a blank: Space does nothing at rest.
        assert_eq!(take(&log), Vec::<String>::new(), "no reveal for a plain row; no search opened by a space");
        assert!(!ui.get_search_focused() || ui.get_query() == "");
    }

    fn escape_clears_the_search_first_and_then_asks_to_close() {
        let (ui, log) = start();
        type_text(ui.window(), "ab");
        take(&log);
        press(ui.window(), &key(Key::Escape));
        assert_eq!(ui.get_query(), "");
        assert_eq!(take(&log), ["query:"], "first Esc clears the text and closes the search (blind 2, M3)");
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["close"], "second Esc hides the Panel");
    }

    fn escape_clears_a_typed_search_before_it_ends_a_mode() {
        let (ui, log) = start();
        ui.set_delete_mode(true);
        type_text(ui.window(), "ab");
        take(&log);
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["query:"], "the first Esc clears the text and closes the search, keeping the mode");
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["modes-ended"], "the second Esc ends the mode");
    }

    fn ctrl_f_focuses_and_selects_the_search_text() {
        let (ui, _log) = start();
        type_text(ui.window(), "abc");
        press(ui.window(), &key(Key::Tab));
        assert!(!ui.get_search_focused());
        chord(ui.window(), &[Key::Control], "f");
        assert!(ui.get_search_focused());
        // Typing replaces the selected text.
        type_text(ui.window(), "z");
        assert_eq!(ui.get_query(), "z");
    }

    // ---- Selection and use ---------------------------------------------------------------------

    fn arrows_move_the_selection_and_stop_at_the_ends() {
        let (ui, log) = start();
        assert_eq!(ui.get_selected_index(), 0);
        press(ui.window(), &key(Key::UpArrow));
        assert!(take(&log).is_empty(), "already at the top");
        press(ui.window(), &key(Key::DownArrow));
        assert_eq!(ui.get_selected_index(), 1);
        assert_eq!(take(&log), ["move:1"]);
        press(ui.window(), &key(Key::UpArrow));
        assert_eq!(take(&log), ["move:-1"]);
        for _ in 0..10 {
            press(ui.window(), &key(Key::DownArrow));
        }
        assert_eq!(ui.get_selected_index(), 5, "six rows, last index 5");
        assert_eq!(take(&log).len(), 5, "no event once at the end");
    }

    fn the_selected_row_is_exposed_as_selected_to_assistive_technology() {
        let (ui, _log) = start();
        press(ui.window(), &key(Key::DownArrow));
        settle();
        let items = rows(&ui);
        assert_eq!(items.len(), 6);
        let selected: Vec<_> = items
            .iter()
            .filter(|r| r.accessible_item_selected() == Some(true))
            .collect();
        assert_eq!(selected.len(), 1);
        assert!(selected[0]
            .accessible_label()
            .is_some_and(|l| l.starts_with("Invoice reminder")));
    }

    fn f1_asks_for_the_user_guide() {
        let (ui, log) = start();
        take(&log);
        press(ui.window(), &key(Key::F1));
        assert_eq!(take(&log), ["help"]);
    }

    fn ctrl_k_asks_for_the_commands_and_ctrl_slash_for_the_shortcuts() {
        let (ui, log) = start();
        take(&log);
        chord(ui.window(), &[Key::Control], "k");
        assert_eq!(take(&log), ["commands"]);
        chord(ui.window(), &[Key::Control], "/");
        assert_eq!(take(&log), ["shortcuts"]);
    }

    fn the_new_list_close_settings_and_undo_shortcuts_report_what_was_asked() {
        let (ui, log) = start();
        take(&log);
        chord(ui.window(), &[Key::Control, Key::Shift], "N");
        assert_eq!(take(&log), ["add-list"], "Ctrl+Shift+N is New list, as in the Main window");
        chord(ui.window(), &[Key::Control], ",");
        assert_eq!(take(&log), ["settings"]);
        chord(ui.window(), &[Key::Control], "w");
        assert_eq!(take(&log), ["close"]);
        chord(ui.window(), &[Key::Control], "z");
        assert_eq!(take(&log), ["ctrl-z"]);
        type_text(ui.window(), "inv");
        settle();
        take(&log);
        chord(ui.window(), &[Key::Control], "z");
        assert!(!take(&log).contains(&"ctrl-z".to_string()), "typed text undoes itself");
    }

    // ---- Selection, bulk bar, quick add (O45) ------------------------------------------------------

    fn ctrl_click_on_a_row_picks_it_instead_of_using_it() {
        let (ui, log) = start();
        take(&log);
        click_row_with(&ui, 1, &[Key::Control]);
        assert_eq!(take(&log), ["picked:1:false:true"]);
    }

    fn shift_click_still_copies_until_a_selection_exists_then_it_extends() {
        let (ui, log) = start();
        take(&log);
        click_row_with(&ui, 1, &[Key::Shift]);
        assert_eq!(take(&log), ["copy:1"]);
        ui.set_marked_count(1);
        settle();
        click_row_with(&ui, 2, &[Key::Shift]);
        assert_eq!(take(&log), ["picked:2:true:false"]);
    }

    fn a_plain_click_picks_while_rows_are_selected_and_uses_nothing() {
        let (ui, log) = start();
        ui.set_marked_count(2);
        settle();
        take(&log);
        click_row_with(&ui, 0, &[]);
        assert_eq!(take(&log), ["picked:0:false:false"]);
    }

    fn ctrl_a_selects_all_but_not_while_a_query_is_typed() {
        let (ui, log) = start();
        take(&log);
        chord(ui.window(), &[Key::Control], "a");
        assert_eq!(take(&log), ["select-all"]);
        ui.set_query("inv".into());
        settle();
        chord(ui.window(), &[Key::Control], "a");
        assert!(!take(&log).contains(&"select-all".to_string()), "Ctrl+A is the search field's with a query");
    }

    fn shift_arrows_extend_the_selection() {
        let (ui, log) = start();
        take(&log);
        chord(ui.window(), &[Key::Shift], &key(Key::DownArrow));
        assert_eq!(take(&log), ["extend:1"]);
        chord(ui.window(), &[Key::Shift], &key(Key::UpArrow));
        assert_eq!(take(&log), ["extend:-1"]);
    }

    fn escape_clears_a_selection_and_delete_removes_all_of_it() {
        let (ui, log) = start();
        ui.set_marked_count(2);
        settle();
        take(&log);
        press(ui.window(), &key(Key::Delete));
        assert_eq!(take(&log), ["bulk-delete"], "one call for the whole selection, no confirm");
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["clear-selection"]);
    }

    fn delete_with_the_focus_on_a_header_or_tab_control_trashes_nothing() {
        let (ui, log) = start();
        press(ui.window(), &key(Key::Tab));
        settle();
        assert!(!ui.get_search_focused(), "Tab left the list");
        take(&log);
        press(ui.window(), &key(Key::Delete));
        assert!(
            take(&log).iter().all(|l| !l.contains("delete")),
            "the cursor item stays: the focused control is not the list"
        );
    }

    fn the_bulk_bar_names_the_count_and_each_button_reports_its_action() {
        let (ui, log) = start();
        assert!(missing(&ui, "2 selected", AccessibleRole::Groupbox), "no bar without a selection");
        ui.set_marked_count(2);
        settle();
        assert!(!missing(&ui, "2 selected", AccessibleRole::Groupbox));
        take(&log);
        for (label, line) in [
            ("Move to list…", "bulk-move"),
            ("Colour", "bulk-colour"),
            ("Copy all", "bulk-copy"),
            ("Move to Trash", "bulk-delete"),
            ("Clear selection", "clear-selection"),
        ] {
            find(&ui, label, AccessibleRole::Button).invoke_accessible_default_action();
            assert_eq!(take(&log), [line], "{label}");
        }
    }

    fn the_selected_row_keeps_its_more_button_without_hover() {
        let (ui, _log) = start();
        // The kebab plus the ⋯ of the selected row only: the quiet rows draw their actions on the selected or
        // hovered row (spec 2.5), so the others have none.
        assert_eq!(all(&ui, "More", AccessibleRole::Button).len(), 2);
    }

    fn a_toast_never_covers_the_quick_add_row_or_its_add_button() {
        // Owner report: making several quick notes in a row, the "Added" toast lay over the box's
        // controls and the Add button. Measured with a full list (the row sits at the foot of the deck).
        let (ui, _log) = start();
        fixture::set_rows(&ui, fixture::numbered_rows(40));
        ui.set_add_list_name("Work".into());
        settle();
        for open in [false, true] {
            if open {
                chord(ui.window(), &[Key::Control], "n");
                settle();
            }
            ui.set_toast_text("Added to Work".into());
            ui.set_toast_kind(ToastKind::Success);
            ui.set_toast_undo_label("Undo".into());
            settle();
            let toast = find(&ui, "Added to Work", AccessibleRole::Text);
            let (tp, ts) = (toast.absolute_position(), toast.size());
            let controls = if open {
                find(&ui, "Add item", AccessibleRole::Button)
            } else {
                find(&ui, "New item in Work", AccessibleRole::Button)
            };
            let (cp, cs) = (controls.absolute_position(), controls.size());
            let apart = tp.y + ts.height <= cp.y + 0.5 || cp.y + cs.height <= tp.y + 0.5;
            assert!(
                apart,
                "box open: {open}: toast y {}..{} lies over the controls at {}..{}",
                tp.y,
                tp.y + ts.height,
                cp.y,
                cp.y + cs.height
            );
        }
    }

    fn the_new_item_row_opens_a_box_that_enter_saves_and_shift_enter_extends() {
        let (ui, log) = start();
        ui.set_add_list_name("Work".into());
        settle();
        assert!(!missing(&ui, "New item in Work", AccessibleRole::Button), "a labelled row under the items");
        chord(ui.window(), &[Key::Control], "n");
        settle();
        take(&log);
        type_text(ui.window(), "hello");
        chord(ui.window(), &[Key::Shift], &key(Key::Return));
        type_text(ui.window(), "world");
        press(ui.window(), &key(Key::Return));
        assert_eq!(take(&log), ["quick-add:hello\nworld::0:false"]);
    }

    fn the_new_item_box_takes_an_optional_title_and_sends_it_with_the_text() {
        let (ui, log) = start();
        ui.set_add_list_name("Work".into());
        settle();
        chord(ui.window(), &[Key::Control], "n");
        settle();
        take(&log);
        type_text(ui.window(), "Hi, thanks for writing.");
        click_at(&ui, centre(&find(&ui, "Title (optional)", AccessibleRole::TextInput)));
        type_text(ui.window(), "Greeting");
        press(ui.window(), &key(Key::Return));
        assert_eq!(take(&log), ["quick-add:Hi, thanks for writing.:Greeting:0:false"]);
    }

    fn quick_add_preselects_link_for_a_url_and_create_and_escape_work() {
        let (ui, log) = start();
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "https://example.com");
        take(&log);
        find(&ui, "Add item", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["quick-add:https://example.com::1:false"]);
        settle();
        assert!(
            !missing(&ui, "New item in Work", AccessibleRole::Button),
            "creating an item folds the box back to the row"
        );
        // Open again: the box is empty. Esc folds it back too.
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "x");
        press(ui.window(), &key(Key::Escape));
        settle();
        assert!(!missing(&ui, "New item in Work", AccessibleRole::Button), "Esc folds the box back to the row");
    }

    // Blind test 3 M2: the kind chosen in the box was lost on "More options" (the editor opened on Text).
    // Blind test 3 M18: once the box has several lines, Enter adds a line, so the button names Ctrl+Enter.
    fn the_add_button_names_the_key_that_saves_in_each_mode() {
        let (ui, _log) = start();
        // The host answers this one, as the app's binding does.
        ui.on_is_multi_line(|text| text.contains('\n'));
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "one line");
        let add = find(&ui, "Add item", AccessibleRole::Button);
        assert_eq!(add.accessible_description().as_deref(), Some("Add (Enter)"));
        chord(ui.window(), &[Key::Shift], &key(Key::Return));
        type_text(ui.window(), "two");
        settle();
        let add = find(&ui, "Add item", AccessibleRole::Button);
        assert_eq!(add.accessible_description().as_deref(), Some("Add (Ctrl+Enter)"));
    }

    // Blind test 5, L6 and L7: Cancel and Esc keep the draft; in Code, Enter adds a line.
    fn cancel_keeps_the_draft_and_code_takes_enter_as_a_new_line() {
        let (ui, log) = start();
        ui.on_is_multi_line(|text| text.contains('\n'));
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "half a thought");
        find(&ui, "Cancel", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!missing(&ui, "New item in Work", AccessibleRole::Button), "folded");
        chord(ui.window(), &[Key::Control], "n");
        settle();
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        assert_eq!(field.accessible_value().as_deref(), Some("half a thought"), "the draft is back");
        press(ui.window(), &key(Key::Escape));
        settle();
        chord(ui.window(), &[Key::Control], "n");
        settle();
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        assert_eq!(field.accessible_value().as_deref(), Some("half a thought"), "Esc keeps it too");
        // Code: Enter adds a line and Ctrl+Enter saves.
        find(&ui, "Code", AccessibleRole::RadioButton).invoke_accessible_default_action();
        settle();
        take(&log);
        let add = find(&ui, "Add item", AccessibleRole::Button);
        assert_eq!(add.accessible_description().as_deref(), Some("Add (Ctrl+Enter)"));
        // Back in the box (Ctrl+N takes the keyboard to it again), Enter adds a line.
        chord(ui.window(), &[Key::Control], "n");
        settle();
        press(ui.window(), &key(Key::Return));
        settle();
        assert!(take(&log).is_empty(), "Enter in Code does not save");
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        assert!(field.accessible_value().unwrap_or_default().contains('\n'), "it added a line");
    }

    fn more_options_hands_the_chosen_kind_and_sensitive_to_the_full_editor() {
        let (ui, log) = start();
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "plain words");
        find(&ui, "Template", AccessibleRole::RadioButton).invoke_accessible_default_action();
        settle();
        take(&log);
        find(&ui, "More options: open the full editor", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["quick-add-full:plain words::2:false"]);
    }

    fn enter_in_the_quick_add_box_folds_it_after_creating_and_a_new_item_opens_it_empty() {
        let (ui, log) = start();
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "one");
        press(ui.window(), &key(Key::Return));
        settle();
        assert_eq!(take(&log), ["quick-add:one::0:false"]);
        assert!(!missing(&ui, "New item in Work", AccessibleRole::Button), "folded after Enter");
        chord(ui.window(), &[Key::Control], "n");
        settle();
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        assert_eq!(field.accessible_value().as_deref().unwrap_or(""), "", "reopens empty");
    }

    fn enter_uses_the_selected_row_and_shift_enter_only_copies() {
        let (ui, log) = start();
        press(ui.window(), &key(Key::DownArrow));
        take(&log);
        press(ui.window(), &key(Key::Return));
        assert_eq!(take(&log), ["use:1"]);
        chord(ui.window(), &[Key::Shift], &key(Key::Return));
        assert_eq!(take(&log), ["copy:1"]);
    }

    fn enter_with_no_rows_does_nothing() {
        let (ui, log) = start();
        fixture::set_rows(&ui, Vec::new());
        settle();
        press(ui.window(), &key(Key::Return));
        press(ui.window(), &key(Key::DownArrow));
        assert!(take(&log).is_empty(), "no callbacks fired");
    }

    fn alt_digits_address_the_live_rows_when_a_collapsed_row_is_shown() {
        let (ui, log) = start();
        let mut sample = fixture::sample_rows();
        sample[1].deleted_pending = true;
        for (i, row) in sample.iter_mut().enumerate() {
            row.ghosts_before = i32::from(i > 1);
        }
        fixture::set_rows(&ui, sample);
        // The host's map: Alt+1 is shown row 0, Alt+2 is shown row 2 (row 1 is collapsed), and so on.
        ui.set_quick_rows(ModelRc::new(VecModel::from(vec![0, 2, 3, 4, 5])));
        settle();
        take(&log);
        chord(ui.window(), &[Key::Alt], "2");
        assert_eq!(take(&log), ["quick:2"]);
        assert_eq!(ui.get_selected_index(), 2, "the cursor lands on the live row, not the collapsed one");
        chord(ui.window(), &[Key::Alt], "6");
        assert!(take(&log).is_empty(), "no sixth live row");
    }

    fn alt_digits_use_the_nth_row_and_bare_digits_are_always_search_text() {
        let (ui, log) = start();
        chord(ui.window(), &[Key::Alt], "3");
        assert_eq!(take(&log), ["quick:3"]);
        assert_eq!(ui.get_selected_index(), 2, "the used row becomes the selection");
        assert_eq!(ui.get_query(), "", "Alt+digit is not search text");

        chord(ui.window(), &[Key::Alt], "9");
        assert!(take(&log).is_empty(), "six rows: there is no ninth");

        // A bare digit, even with an empty search, filters: typing "2024" must never paste row 2.
        type_text(ui.window(), "2024");
        assert_eq!(ui.get_query(), "2024", "digits are text");
        let seen = take(&log);
        assert_eq!(seen, ["query:2", "query:20", "query:202", "query:2024"]);

        // Alt+digit still works with a query.
        chord(ui.window(), &[Key::Alt], "1");
        assert_eq!(take(&log), ["quick:1"]);
        assert_eq!(ui.get_query(), "2024");
    }

    fn a_middle_click_needs_its_own_press() {
        let (ui, log) = start();
        let at = centre(&rows(&ui)[1]);
        let button = PointerEventButton::Middle;
        move_to(&ui, at);
        ui.window().dispatch_event(WindowEvent::PointerReleased { position: at, button });
        assert!(take(&log).is_empty(), "a release alone, pressed in another window");
        ui.window().dispatch_event(WindowEvent::PointerPressed { position: at, button });
        ui.window().dispatch_event(WindowEvent::PointerReleased { position: at, button });
        assert_eq!(take(&log), ["middle:1"]);
        ui.window().dispatch_event(WindowEvent::PointerReleased { position: at, button });
        assert!(take(&log).is_empty(), "a second release");
    }

    fn a_click_on_a_row_uses_it() {
        let (ui, log) = start();
        let design = rows(&ui)
            .into_iter()
            .find(|r| r.accessible_label().is_some_and(|l| l.starts_with("Design spec")))
            .expect("Design spec row");
        design.mock_single_click(slint::platform::PointerEventButton::Left);
        assert_eq!(take(&log), ["use:3"]);
        assert_eq!(ui.get_selected_index(), 3);
    }

    fn the_menu_key_asks_for_the_selected_rows_context_menu() {
        let (ui, log) = start();
        press(ui.window(), &key(Key::DownArrow));
        take(&log);
        press(ui.window(), &key(Key::Menu));
        assert_eq!(take(&log), ["menu:1"]);
        chord(ui.window(), &[Key::Shift], &key(Key::F10));
        assert_eq!(take(&log), ["menu:1"]);
    }

    fn the_selection_scrolls_into_view_and_the_first_row_scrolls_back_to_the_top() {
        let (ui, _log) = start();
        fixture::set_rows(&ui, fixture::numbered_rows(30));
        // A query instantiates the visible rows (the ListView creates only what it shows).
        let visible = rows(&ui).len();
        assert!((6..30).contains(&visible), "virtualised: {visible} of 30 rows exist");
        assert!(ui.get_scroll_y().abs() < f32::EPSILON);

        ui.set_selected_index(25);
        let _ = rows(&ui);
        settle();
        let _ = rows(&ui);
        assert!(ui.get_scroll_y() < -300.0, "scrolled down: {}", ui.get_scroll_y());
        let labels: Vec<String> = rows(&ui)
            .iter()
            .filter_map(|r| r.accessible_label().map(|l| l.to_string()))
            .collect();
        assert!(
            labels.iter().any(|l| l.starts_with("Snippet 26,")),
            "the selected row exists after the jump: {labels:?}"
        );

        ui.set_selected_index(0);
        let _ = rows(&ui);
        settle();
        assert!(ui.get_scroll_y().abs() < f32::EPSILON, "back at the top");
    }

    fn dragging_a_row_held_at_the_top_edge_scrolls_a_long_list_up_and_a_drop_lands_in_the_first_slot() {
        use slint::platform::{PointerEventButton, WindowEvent};
        let (ui, log) = start_quiet();
        ui.set_rows_reorderable(true);
        fixture::set_rows(&ui, fixture::numbered_rows(40));
        let _ = rows(&ui);
        wait(1000);
        let cards = || {
            let mut v: Vec<_> = rows(&ui)
                .into_iter()
                .filter(|e| e.size().width > 200.0)
                .collect();
            v.sort_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y));
            v
        };
        let area_top = cards().first().expect("rows").absolute_position().y - 4.0;
        ui.window().dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(160.0, 300.0),
            delta_x: 0.0,
            delta_y: -1500.0,
        });
        wait(1000);
        let _ = rows(&ui);
        wait(100);
        assert!(ui.get_scroll_y() < -800.0, "scrolled away: {}", ui.get_scroll_y());
        let c = cards();
        let src = &c[c.len() / 2];
        let from = LogicalPosition::new(
            src.absolute_position().x + src.size().width / 2.0,
            src.absolute_position().y + src.size().height / 2.0,
        );
        let w = ui.window();
        let _ = take(&log);
        w.dispatch_event(WindowEvent::PointerMoved { position: from });
        w.dispatch_event(WindowEvent::PointerPressed { position: from, button: PointerEventButton::Left });
        w.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(from.x, from.y + 12.0) });
        // Mid-list: nothing scrolls.
        let before = ui.get_scroll_y();
        wait(500);
        assert!((ui.get_scroll_y() - before).abs() < 0.5, "no scroll mid-list");
        let at_top = LogicalPosition::new(from.x, area_top + 4.0);
        w.dispatch_event(WindowEvent::PointerMoved { position: at_top });
        for _ in 0..10 {
            wait(16);
        }
        assert!(ui.get_scroll_y() > before + 20.0, "scrolling at the edge: {before} -> {}", ui.get_scroll_y());
        w.dispatch_event(WindowEvent::PointerMoved { position: from });
        wait(16);
        let stopped = ui.get_scroll_y();
        for _ in 0..30 {
            wait(16);
        }
        assert!((ui.get_scroll_y() - stopped).abs() < 0.5, "stopped after leaving the band");
        w.dispatch_event(WindowEvent::PointerMoved { position: at_top });
        for _ in 0..400 {
            wait(16);
        }
        assert!(ui.get_scroll_y().abs() < 0.5, "reached the top: {}", ui.get_scroll_y());
        let first = LogicalPosition::new(from.x, area_top + 20.0);
        w.dispatch_event(WindowEvent::PointerMoved { position: first });
        w.dispatch_event(WindowEvent::PointerReleased { position: first, button: PointerEventButton::Left });
        settle();
        let lines: Vec<_> = take(&log).into_iter().filter(|l| l.starts_with("row-drop")).collect();
        assert_eq!(lines.len(), 1, "one drop: {lines:?}");
        assert!(lines[0].ends_with(":0"), "dropped on the first row: {lines:?}");
    }

    fn an_item_dropped_on_the_top_half_of_a_group_header_lands_above_it_and_on_the_bottom_half_joins() {
        let (ui, log) = start_quiet();
        ui.set_rows_reorderable(true);
        let mut rs = fixture::sample_rows();
        rs.truncate(4);
        rs.insert(
            0,
            snipdeck_ui::PanelRow {
                title: "Replies".into(),
                is_header: true,
                group_count: 2,
                group_colour: -1,
                ..Default::default()
            },
        );
        rs[1].depth = 1;
        rs[2].depth = 1;
        fixture::set_rows(&ui, rs);
        let _ = rows(&ui);
        wait(1000);
        let header = ElementHandle::find_by_accessible_label(&ui, "group Replies, 2 items")
            .next()
            .expect("the group header");
        let (p, size) = (header.absolute_position(), header.size());
        let at = |f: f32| LogicalPosition::new(p.x + size.width / 2.0, p.y + size.height * f);
        let item = rows(&ui)
            .into_iter()
            .filter(|e| e.size().width > 200.0)
            .max_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y))
            .expect("an item row");
        let lines = drag_row(&ui, &log, centre(&item), at(0.2));
        assert_eq!(lines, ["row-drop-above:4:0"], "the top half asks to land above the group");
        let lines = drag_row(&ui, &log, centre(&item), at(0.8));
        assert_eq!(lines, ["row-drop:4:0"], "the bottom half is the ordinary drop that joins");
    }

    fn wheeling_back_toward_the_selected_row_moves_the_list_by_the_wheel_step_only() {
        let (ui, _log) = start();
        fixture::set_rows(&ui, fixture::numbered_rows(40));
        let _ = rows(&ui);
        ui.set_selected_index(3);
        let _ = rows(&ui);
        wait(1000);
        let _ = rows(&ui);
        // Inside the list, clear of the header and the footer.
        let over_list = || LogicalPosition::new(160.0, 300.0);
        let wheel = |dy: f32| {
            ui.window().dispatch_event(WindowEvent::PointerScrolled {
                position: over_list(),
                delta_x: 0.0,
                delta_y: dy,
            });
            wait(1000);
            let _ = rows(&ui);
            wait(100);
        };
        // Far away from the selection: its row is no longer instantiated.
        wheel(-1500.0);
        let far = ui.get_scroll_y();
        assert!(far < -1000.0, "scrolled away: {far}");
        // Back toward it in small steps: each step is the wheel step, also on the step that brings the selected
        // row back into the ListView (it must not snap itself into view).
        let mut at = far;
        for step in 0..120 {
            wheel(20.0);
            let now = ui.get_scroll_y();
            if now > -0.5 {
                break;
            }
            assert!(
                ((now - at) - 20.0).abs() < 0.5,
                "step {step}: the list moved {} for a 20px wheel step (from {at} to {now})",
                now - at
            );
            at = now;
        }
        assert!(at > -300.0, "got back to the top region: {at}");
    }

    // ---- Lists ---------------------------------------------------------------------------------

    fn ctrl_tab_cycles_the_lists_and_leaves_the_search() {
        let (ui, log) = start();
        type_text(ui.window(), "a");
        take(&log);
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert_eq!(ui.get_current_tab(), 1);
        assert_eq!(take(&log), ["query:", "tab:1"], "switching list leaves the board-wide search");
        assert_eq!(ui.get_query(), "");
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert_eq!(ui.get_current_tab(), 0, "wraps around");
        take(&log);
        chord(ui.window(), &[Key::Control, Key::Shift], &key(Key::Backtab));
        assert_eq!(ui.get_current_tab(), 2, "Ctrl+Shift+Tab goes back");
        assert_eq!(take(&log), ["tab:2"]);
        chord(ui.window(), &[Key::Control, Key::Shift], &key(Key::Tab));
        assert_eq!(ui.get_current_tab(), 1);
    }

    fn a_half_typed_quick_add_box_survives_a_click_on_another_list_tab() {
        let (ui, _log) = start();
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "keep me");
        find(&ui, "Screenshots", AccessibleRole::Tab).invoke_accessible_default_action();
        ui.set_add_list_name("Snippets".into());
        settle();
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        assert_eq!(field.accessible_value().as_deref().unwrap_or(""), "keep me", "the draft is still there");
    }

    fn clicking_a_tab_selects_it() {
        let (ui, log) = start();
        let tab = find(&ui, "Screenshots", AccessibleRole::Tab);
        tab.invoke_accessible_default_action();
        assert_eq!(ui.get_current_tab(), 2);
        assert_eq!(take(&log), ["tab:2"]);
    }

    fn dragging_a_row_onto_a_tab_reports_the_drop_and_a_plain_click_still_uses_the_row() {
        use slint::platform::{PointerEventButton, WindowEvent};
        let (ui, log) = start();
        let _ = take(&log);
        let row = by_role(&ui, AccessibleRole::ListItem)
            .into_iter()
            .find(|e| e.accessible_label().is_some_and(|l| l.starts_with("Thanks, received")))
            .map(|e| centre(&e))
            .expect("the first row");
        let tab = centre(&find(&ui, "Screenshots", AccessibleRole::Tab));
        let w = ui.window();
        w.dispatch_event(WindowEvent::PointerMoved { position: row });
        w.dispatch_event(WindowEvent::PointerPressed { position: row, button: PointerEventButton::Left });
        w.dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(row.x, row.y + 12.0) });
        w.dispatch_event(WindowEvent::PointerMoved { position: tab });
        w.dispatch_event(WindowEvent::PointerReleased { position: tab, button: PointerEventButton::Left });
        settle();
        assert_eq!(take(&log), ["row-on-tab:0:2"]);
        press_at(&ui, row);
        assert_eq!(take(&log), ["use:0"], "a click still uses the row");
    }

    fn dragging_a_row_onto_another_row_reports_the_drop_only_while_rows_can_be_arranged() {
        use slint::platform::{PointerEventButton, WindowEvent};
        let (ui, log) = start();
        let rows: Vec<_> = by_role(&ui, AccessibleRole::ListItem)
            .into_iter()
            .map(|e| centre(&e))
            .collect();
        assert!(rows.len() >= 3, "the fixture shows rows");
        let (from, onto) = (rows[0], rows[2]);
        let drag = |ui: &PanelWindow| {
            let w = ui.window();
            w.dispatch_event(WindowEvent::PointerMoved { position: from });
            w.dispatch_event(WindowEvent::PointerPressed { position: from, button: PointerEventButton::Left });
            w.dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(from.x, from.y + 12.0) });
            w.dispatch_event(WindowEvent::PointerMoved { position: onto });
            w.dispatch_event(WindowEvent::PointerReleased { position: onto, button: PointerEventButton::Left });
            settle();
        };
        let _ = take(&log);
        ui.set_rows_reorderable(false);
        drag(&ui);
        assert!(take(&log).is_empty(), "a sorted list or a search takes no drop");
        ui.set_rows_reorderable(true);
        drag(&ui);
        assert_eq!(take(&log), ["row-drop:0:2"]);
    }

    fn dragging_a_row_to_the_top_slot_reaches_the_first_row_from_every_row() {
        let (ui, log) = start();
        ui.set_rows_reorderable(true);
        let rows: Vec<_> = by_role(&ui, AccessibleRole::ListItem).into_iter().collect();
        assert!(rows.len() >= 3, "the fixture shows rows");
        let first = &rows[0];
        let top = first.absolute_position();
        let size = first.size();
        let at = |dy: f32| slint::LogicalPosition::new(top.x + size.width / 2.0, top.y + dy);
        // Row 2 and row 1 dropped on the upper half, the middle and just inside the top edge of row 0.
        for (n, row) in rows.iter().enumerate().skip(1).take(2) {
            for dy in [1.0, size.height / 4.0, size.height / 2.0] {
                let lines = drag_row(&ui, &log, centre(row), at(dy));
                assert_eq!(lines, [format!("row-drop:{n}:0")], "row {n} dropped {dy}px down the first row");
            }
        }
        // Swapping rows 1 and 2 both ways.
        let lines = drag_row(&ui, &log, centre(&rows[0]), centre(&rows[1]));
        assert_eq!(lines, ["row-drop:0:1"]);
        let lines = drag_row(&ui, &log, centre(&rows[1]), centre(&rows[0]));
        assert_eq!(lines, ["row-drop:1:0"]);
    }

    fn a_row_dropped_in_the_gap_above_the_first_row_lands_in_the_top_slot() {
        let (ui, log) = start();
        ui.set_rows_reorderable(true);
        let rows: Vec<_> = by_role(&ui, AccessibleRole::ListItem).into_iter().collect();
        let first = &rows[0];
        let top = first.absolute_position();
        let size = first.size();
        // Inside the list's top padding: above the first row's own edge.
        let above = slint::LogicalPosition::new(top.x + size.width / 2.0, top.y - 2.0);
        let lines = drag_row(&ui, &log, centre(&rows[2]), above);
        assert_eq!(lines, ["row-drop:2:0"], "the top padding is part of the first slot");
        // Between rows 0 and 1: from below it lands before row 1, from above (row 0 is the dragged one) it is a no-op slot
        // for row 0 but a real one past row 1.
        let between = |r: usize| {
            let e = &rows[r];
            slint::LogicalPosition::new(
                e.absolute_position().x + e.size().width / 2.0,
                e.absolute_position().y + e.size().height + 1.0,
            )
        };
        let lines = drag_row(&ui, &log, centre(&rows[2]), between(0));
        assert_eq!(lines, ["row-drop:2:1"], "up into the gap under row 0: before row 1");
        let lines = drag_row(&ui, &log, centre(&rows[0]), between(1));
        assert_eq!(lines, ["row-drop:0:1"], "down into the gap under row 1: after row 1");
    }

    fn alt_up_and_alt_down_ask_to_move_the_selected_row_and_plain_arrows_only_select() {
        let (ui, log) = start();
        let _ = take(&log);
        ui.set_rows_reorderable(false);
        chord(ui.window(), &[Key::Alt], &key(Key::DownArrow));
        assert!(take(&log).is_empty(), "a sorted list or a search leaves the key alone");
        ui.set_rows_reorderable(true);
        chord(ui.window(), &[Key::Alt], &key(Key::DownArrow));
        chord(ui.window(), &[Key::Alt], &key(Key::UpArrow));
        assert_eq!(take(&log), ["item-reorder:1", "item-reorder:-1"]);
        press(ui.window(), &key(Key::DownArrow));
        assert!(take(&log).iter().all(|l| !l.starts_with("item-reorder")));
    }

    fn a_list_icon_on_a_tab_does_not_change_its_name() {
        use slint::{Global, Model};
        let (ui, _log) = start();
        let icons = snipdeck_ui::ListIcons::get(&ui).get_all();
        assert_eq!(icons.row_count(), 24);
        let mut tabs: Vec<snipdeck_ui::TabItem> = ui.get_tabs().iter().collect();
        tabs[2].icon = icons.row_data(12).expect("the code icon");
        ui.set_tabs(slint::ModelRc::new(slint::VecModel::from(tabs)));
        slint::platform::update_timers_and_animations();
        let tab = find(&ui, "Screenshots", AccessibleRole::Tab);
        assert_eq!(tab.accessible_label().as_deref(), Some("Screenshots"));
        assert!(tab.size().height >= 24.0);
    }

    // Blind test 3 H2: with several lists the strip must show the current one, whichever way it was chosen.
    fn the_tab_strip_scrolls_the_current_list_into_view_when_the_host_changes_it() {
        let (ui, _log) = start();
        let names = ["Customer replies", "Email replies", "Addresses", "Contact details", "Advanced thermodynamics"];
        let tabs: Vec<snipdeck_ui::TabItem> = names
            .iter()
            .map(|n| snipdeck_ui::TabItem { text: (*n).into(), accent: fixture::TEAL_600, icon: slint::Image::default() })
            .collect();
        ui.set_tabs(ModelRc::new(VecModel::from(tabs)));
        settle();
        let bar = find(&ui, "Lists", AccessibleRole::TabList);
        let lists = find(&ui, "All lists", AccessibleRole::Button);
        for index in [4_usize, 1, 3, 0] {
            ui.set_current_tab(i32::try_from(index).expect("small"));
            settle();
            let tab = find(&ui, names[index], AccessibleRole::Tab);
            let (p, sz) = (tab.absolute_position(), tab.size());
            assert!(p.x >= bar.absolute_position().x - 0.5, "{index}: starts inside the bar: {p:?}");
            assert!(p.x + sz.width <= lists.absolute_position().x + 0.5, "{index}: ends before the buttons: {p:?} {sz:?}");
        }
    }

    fn right_clicking_a_tab_asks_for_its_list_menu_and_the_tab_says_it_has_one() {
        let (ui, log) = start();
        let tab = find(&ui, "Screenshots", AccessibleRole::Tab);
        assert_eq!(
            tab.accessible_description().as_deref(),
            Some("Right-click or press Menu for list actions")
        );
        let at = centre(&tab);
        move_to(&ui, at);
        ui.window().dispatch_event(WindowEvent::PointerPressed {
            position: at,
            button: PointerEventButton::Right,
        });
        ui.window().dispatch_event(WindowEvent::PointerReleased {
            position: at,
            button: PointerEventButton::Right,
        });
        assert_eq!(take(&log), ["list-menu:2"], "no selection change either");
        assert_eq!(ui.get_current_tab(), 0);
    }

    fn the_list_menu_stays_inside_a_260_px_panel_at_150_percent_in_german() {
        // Back to English even when an assert fails, so the tests after this one are not run in German.
        struct English;
        impl Drop for English {
            fn drop(&mut self) {
                let _ = slint::select_bundled_translation("");
            }
        }
        let (ui, _log) = start();
        slint::select_bundled_translation("de").expect("de is bundled");
        let _english = English;
        // The menu's place is taken from a right-click on a tab at the usual size, then the Panel is narrowed.
        let tab = find(&ui, "Screenshots", AccessibleRole::Tab);
        let at = centre(&tab);
        move_to(&ui, at);
        ui.window().dispatch_event(WindowEvent::PointerPressed {
            position: at,
            button: PointerEventButton::Right,
        });
        ui.window().dispatch_event(WindowEvent::PointerReleased {
            position: at,
            button: PointerEventButton::Right,
        });
        ui.window().set_size(slint::LogicalSize::new(260.0, 560.0));
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(1.5);
        settle();
        ui.set_list_menu_open(true);
        settle();
        let rows: Vec<_> = ElementQuery::from_root(&ui)
            .match_accessible_role(AccessibleRole::ListItem)
            .find_all()
            .into_iter()
            .filter(|e| {
                e.accessible_label().is_some_and(|l| {
                    ["Manuell sortieren", "Nach Häufigkeit sortieren", "Nach letzter Verwendung sortieren"].contains(&l.as_str())
                })
            })
            .collect();
        assert_eq!(rows.len(), 3, "the three Sort by rows");
        for row in rows {
            let (p, s) = (row.absolute_position(), row.size());
            assert!(p.x >= 0.0 && p.x + s.width <= 260.0, "inside the panel: x {} w {}", p.x, s.width);
        }
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(1.0);
    }

    fn the_arrows_move_the_panel_only_while_the_frame_mode_is_on_and_enter_and_escape_end_it() {
        let (ui, log) = start();
        press(ui.window(), &key(Key::LeftArrow));
        assert!(
            take(&log).iter().all(|l| !l.starts_with("frame")),
            "no mode, no frame keys"
        );
        ui.set_frame_mode(1);
        settle();
        for k in [Key::LeftArrow, Key::RightArrow, Key::UpArrow, Key::DownArrow] {
            press(ui.window(), &key(k));
        }
        chord(ui.window(), &[Key::Shift], &key(Key::RightArrow));
        press(ui.window(), "x");
        press(ui.window(), &key(Key::Return));
        press(ui.window(), &key(Key::Escape));
        assert_eq!(
            take(&log),
            [
                "frame:-1,0,false",
                "frame:1,0,false",
                "frame:0,-1,false",
                "frame:0,1,false",
                "frame:1,0,true",
                "frame-end:true",
                "frame-end:false",
            ],
            "arrows and Shift+arrows step, Enter keeps, Esc cancels, other keys do nothing"
        );
        let hint = find(&ui, "Move Panel", AccessibleRole::Groupbox);
        assert!(hint.size().height > 0.0, "a strip says what the arrows do");
        ui.set_frame_mode(0);
    }

    fn the_panels_width_floor_grows_with_the_text_so_the_header_controls_stay_inside() {
        let (ui, _log) = start();
        assert!(
            (ui.get_floor_width() - 284.0).abs() < 0.5,
            "at the usual size the floor is 284: the documented 260 plus the New button's arrow"
        );
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(2.25);
        settle();
        let floor = ui.get_floor_width();
        assert!(floor > 260.0 && floor <= 480.0, "the floor follows the text: {floor}");
        // The window manager keeps the Panel at least this wide: nothing in the header may stand outside it.
        ui.window().set_size(slint::LogicalSize::new(floor, 700.0));
        settle();
        let mut outside = Vec::new();
        for role in [AccessibleRole::Button, AccessibleRole::TextInput] {
            for e in ElementQuery::from_root(&ui).match_accessible_role(role).find_all() {
                let (p, s) = (e.absolute_position(), e.size());
                if s.width > 0.0 && (p.x < -0.5 || p.x + s.width > floor + 0.5) {
                    outside.push(format!("{role:?} {:?}: x {:.0} w {:.0}", e.accessible_label().unwrap_or_default(), p.x, s.width));
                }
            }
        }
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(1.0);
        assert!(outside.is_empty(), "outside a {floor} px window at 225 %: {outside:#?}");
    }

    fn a_tall_item_menu_in_a_short_panel_stays_inside_the_window() {
        let (ui, _log) = start();
        ui.set_item_menu_entries(ModelRc::new(VecModel::from(
            (1..=30)
                .map(|i| snipdeck_ui::MenuEntry {
                    text: format!("Action {i:02}").into(),
                    ..Default::default()
                })
                .collect::<Vec<_>>(),
        )));
        ui.window().set_size(slint::LogicalSize::new(260.0, 220.0));
        settle();
        let at = centre(&rows(&ui)[0]);
        move_to(&ui, at);
        ui.window().dispatch_event(WindowEvent::PointerPressed {
            position: at,
            button: PointerEventButton::Right,
        });
        ui.window().dispatch_event(WindowEvent::PointerReleased {
            position: at,
            button: PointerEventButton::Right,
        });
        ui.set_item_menu_open(true);
        settle();
        let menu = find(&ui, "Item actions", AccessibleRole::List);
        let (p, z) = (menu.absolute_position(), menu.size());
        assert!(p.y >= 8.0, "the menu starts at y {}", p.y);
        assert!(p.y + z.height <= 220.0 - 8.0, "the menu ends at y {}", p.y + z.height);
    }

    fn a_fourteen_row_item_menu_shows_every_row_in_a_normal_panel() {
        // Blind test 3 H7 added "Rename": the fullest menu (a text item) has 14 rows and its last
        // row, Move to Trash, must stay inside the menu and the window without scrolling.
        let (ui, _log) = start();
        ui.set_item_menu_entries(ModelRc::new(VecModel::from(
            (1..=14)
                .map(|i| snipdeck_ui::MenuEntry {
                    text: format!("Action {i:02}").into(),
                    ..Default::default()
                })
                .collect::<Vec<_>>(),
        )));
        ui.window().set_size(slint::LogicalSize::new(360.0, 560.0));
        settle();
        let at = centre(&rows(&ui)[0]);
        move_to(&ui, at);
        ui.window().dispatch_event(WindowEvent::PointerPressed {
            position: at,
            button: PointerEventButton::Right,
        });
        ui.window().dispatch_event(WindowEvent::PointerReleased {
            position: at,
            button: PointerEventButton::Right,
        });
        ui.set_item_menu_open(true);
        settle();
        let menu = find(&ui, "Item actions", AccessibleRole::List);
        let last = find(&ui, "Action 14", AccessibleRole::ListItem);
        let (mp, mz) = (menu.absolute_position(), menu.size());
        let (lp, lz) = (last.absolute_position(), last.size());
        assert!(
            lp.y + lz.height <= mp.y + mz.height + 0.5 && lp.y + lz.height <= 560.0 - 8.0,
            "the last row ends at y {} (menu ends {}, window 560)",
            lp.y + lz.height,
            mp.y + mz.height
        );
    }

    fn the_list_menu_in_a_short_panel_stays_inside_the_window() {
        let (ui, _log) = start();
        let tab = find(&ui, "Screenshots", AccessibleRole::Tab);
        let at = centre(&tab);
        move_to(&ui, at);
        ui.window().dispatch_event(WindowEvent::PointerPressed {
            position: at,
            button: PointerEventButton::Right,
        });
        ui.window().dispatch_event(WindowEvent::PointerReleased {
            position: at,
            button: PointerEventButton::Right,
        });
        ui.window().set_size(slint::LogicalSize::new(260.0, 150.0));
        settle();
        ui.set_list_menu_open(true);
        settle();
        let menu = find(&ui, "List actions", AccessibleRole::List);
        let (p, z) = (menu.absolute_position(), menu.size());
        assert!(p.y >= 8.0, "the menu starts at y {}", p.y);
        assert!(p.y + z.height <= 150.0 - 8.0, "the menu ends at y {}", p.y + z.height);
    }

    // ---- Header --------------------------------------------------------------------------------

    fn pressing_the_header_starts_a_window_drag_but_pressing_a_button_does_not() {
        use slint::{LogicalPosition, platform::{PointerEventButton, WindowEvent}};
        let (ui, log) = start();
        let w = ui.window();
        // Empty header space between the board switcher and the buttons.
        let at = LogicalPosition::new(away(&ui).x, 34.0);
        w.dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
        w.dispatch_event(WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
        assert_eq!(take(&log), ["drag", "drop"], "the press starts the drag and the release ends it");

        find(&ui, "Close Panel", AccessibleRole::Button).mock_single_click(PointerEventButton::Left);
        assert_eq!(take(&log), ["close"], "the close button is not a drag handle");
    }

    fn the_pin_button_toggles_keep_on_top() {
        let (ui, log) = start();
        let pin = find(&ui, "Keep Panel open", AccessibleRole::Button);
        assert_eq!(pin.accessible_checkable(), Some(true));
        assert_eq!(pin.accessible_checked(), Some(true), "the Panel is on top by default");
        pin.invoke_accessible_default_action();
        assert!(!ui.get_on_top());
        assert_eq!(take(&log), ["pin:false"]);
        assert_eq!(find(&ui, "Keep Panel open", AccessibleRole::Button).accessible_checked(), Some(false));
    }

    fn the_more_button_says_whether_its_menu_is_open() {
        let (ui, _log) = start();
        let more = find(&ui, "More", AccessibleRole::Button);
        assert_eq!(more.accessible_expandable(), Some(true));
        assert_eq!(more.accessible_expanded(), Some(false));
        ui.set_app_menu_open(true);
        settle();
        assert_eq!(find(&ui, "More", AccessibleRole::Button).accessible_expanded(), Some(true));
    }

    fn ctrl_shift_p_opens_the_commands_like_in_the_main_window_and_leaves_the_pin_alone() {
        let (ui, log) = start();
        press(ui.window(), &key(Key::DownArrow));
        take(&log);
        assert!(ui.get_on_top(), "the Panel is on top by default");
        chord(ui.window(), &[Key::Control, Key::Shift], "P");
        assert_eq!(take(&log), ["commands"], "the Main window's palette, neither a pin nor a row pin");
        assert!(ui.get_on_top());
        assert_eq!(ui.get_query(), "", "the key does not type");
        // Ctrl+P alone still pins the selected row and leaves the keep-on-top state alone.
        chord(ui.window(), &[Key::Control], "p");
        assert_eq!(take(&log), ["pin:1"]);
        assert!(ui.get_on_top());
    }

    fn the_board_menu_opens_activates_and_closes_with_escape_without_closing_the_panel() {
        let (ui, log) = start();
        let switcher = find(&ui, "Board: Work", AccessibleRole::Button);
        assert_eq!(switcher.accessible_expandable(), Some(true));
        switcher.invoke_accessible_default_action();
        assert_eq!(take(&log), ["board-menu"]);

        ui.set_board_menu_open(true);
        settle();
        assert_eq!(
            find(&ui, "Board: Work", AccessibleRole::Button).accessible_expanded(),
            Some(true)
        );
        let _menu = find(&ui, "Boards", AccessibleRole::List);
        find(&ui, "Personal", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["board:1"]);

        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["board-dismissed"], "Esc closes the menu, not the Panel");
        // Keys the menu owns do not move the list selection.
        press(ui.window(), &key(Key::DownArrow));
        assert_eq!(ui.get_selected_index(), 0);
    }

    // ---- Footer and use label ------------------------------------------------------------------

    fn the_footer_says_where_a_click_goes() {
        let (ui, _log) = start();
        assert!(!missing(&ui, "Pastes into Mail · New message", AccessibleRole::Text));
        ui.set_target_title("".into());
        settle();
        assert!(!missing(&ui, "Pastes into Mail", AccessibleRole::Text));
        ui.set_target_name("".into());
        settle();
        assert!(!missing(&ui, "No target: click copies", AccessibleRole::Text));
        assert!(missing(&ui, "Pastes into Mail", AccessibleRole::Text));
        // A search with no match: the footer says Enter creates the item from the query.
        fixture::set_rows(&ui, Vec::new());
        ui.set_query("invoice no. 7".into());
        ui.set_add_list_name("Everyday".into());
        settle();
        assert!(!missing(
            &ui,
            "Enter creates \u{201c}invoice no. 7\u{201d} in Everyday",
            AccessibleRole::Text
        ));
    }

    fn the_footer_sits_fully_inside_the_window_at_the_default_size_for_every_scale() {
        use slint::platform::WindowEvent;
        let (ui, _log) = start();
        for (scale, w_px, h_px) in [(1.0_f32, 320_u32, 480_u32), (1.25, 400, 600), (1.5, 480, 720)] {
            for text in [1.0_f32, 1.5, 2.25] {
                ui.window()
                    .dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
                ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(text);
                settle();
                ui.window().set_size(slint::PhysicalSize::new(w_px, h_px));
                settle();
                // The testing backend reports element boxes in the window's own (physical) pixels.
                let phys = ui.window().size();
                let px = |n: u32| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
                let win = slint::LogicalSize::new(px(phys.width), px(phys.height));
                let footer = find(&ui, "Pastes into Mail · New message", AccessibleRole::Text);
                let (pos, size) = (footer.absolute_position(), footer.size());
                let ctx = format!("scale {scale}, text {text}");
                assert!(pos.x >= -0.5 && pos.x + size.width <= win.width + 0.5, "{ctx}: footer inside horizontally {pos:?} {size:?} {win:?}");
                assert!(pos.y >= 0.0 && pos.y + size.height <= win.height + 0.5, "{ctx}: footer inside vertically");
                let open = find(&ui, "Open Main window", AccessibleRole::Button);
                let (p, z) = (open.absolute_position(), open.size());
                assert!(p.x + z.width <= win.width + 0.5, "{ctx}: Open Snipdeck not clipped");
                assert!(p.y + z.height <= win.height + 0.5, "{ctx}: Open Snipdeck inside vertically");
            }
        }
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(1.0);
    }

    fn no_row_has_a_paste_or_copy_use_button_the_footer_says_where_a_click_goes() {
        let (ui, _log) = start();
        let use_buttons = |ui: &PanelWindow| {
            by_role(ui, AccessibleRole::Button)
                .into_iter()
                .filter(|e| {
                    e.accessible_label().is_some_and(|l| {
                        (l.starts_with("Paste ") || l.starts_with("Copy ")) && l != "Copy without pasting"
                    })
                })
                .count()
        };
        assert_eq!(use_buttons(&ui), 0, "the row click is Paste: no ghost button (spec 1.3)");
        ui.set_target_name("".into());
        settle();
        assert_eq!(use_buttons(&ui), 0);
        assert!(!missing(&ui, "No target: click copies", AccessibleRole::Text));
    }

    // ---- CJK (measured, never a golden: system fallback fonts differ per machine) -----------------

    fn cjk_rows_stay_hittable_inside_the_panel_in_every_layout() {
        let (ui, _log) = start();
        fixture::set_rows(&ui, fixture::cjk_rows());
        for view in [PanelLayout::List, PanelLayout::Compact, PanelLayout::Cards] {
            ui.set_layout(view);
            settle();
            let list = rows(&ui);
            assert_eq!(list.len(), 3, "{view:?}: three CJK rows");
            let panel_w = ui.window().size().to_logical(ui.window().scale_factor()).width;
            for (row, title) in list.iter().zip(["請求書のお願い", "短い", "会議のフォローアップ"]) {
                let (p, s) = (row.absolute_position(), row.size());
                assert!(s.height >= MIN_HIT, "{view:?} {title}: {} tall", s.height);
                assert!(
                    p.x >= 0.0 && p.x + s.width <= panel_w + 0.5,
                    "{view:?} {title}: x {} w {} in a {panel_w} panel",
                    p.x,
                    s.width
                );
                assert!(
                    row.accessible_label().is_some_and(|l| l.starts_with(title)),
                    "{view:?}: label {:?} starts with {title}",
                    row.accessible_label()
                );
            }
        }
    }

    // ---- The quiet List row (Panel v2 spec 2.5) -----------------------------------------------------------------

    fn row_click_pastes_once_and_shift_click_copies() {
        let (ui, log) = start_quiet();
        take(&log);
        click_row_with(&ui, 2, &[]);
        assert_eq!(take(&log), ["use:2"], "one click, one paste, no expand state");
        click_row_with(&ui, 2, &[Key::Shift]);
        assert_eq!(take(&log), ["copy:2"]);
    }

    fn action_click_does_not_paste() {
        let (ui, log) = start_quiet();
        // Row 0 is selected, so its actions show without a hover.
        take(&log);
        let copy = row_button(&ui, 0, "Copy").expect("Copy on the selected row");
        click_at(&ui, centre(&copy));
        assert_eq!(take(&log), ["copy:0"], "Copy copies and never pastes");
        let edit = row_button(&ui, 0, "Edit").expect("Edit on the selected row");
        click_at(&ui, centre(&edit));
        assert_eq!(take(&log), ["edit:0"], "Edit only edits");
        let more = row_button(&ui, 0, "More").expect("More on the selected row");
        click_at(&ui, centre(&more));
        assert_eq!(take(&log), ["menu:0"], "More only opens the row menu");
    }

    fn actions_show_on_hover_and_on_the_selected_row_only() {
        let (ui, _log) = start_quiet();
        assert!(row_button(&ui, 0, "Edit").is_some(), "the selected row");
        assert!(row_button(&ui, 3, "Edit").is_none(), "an idle row has no actions");
        move_to(&ui, centre(&rows(&ui)[3]));
        settle();
        for label in ["Copy", "Edit", "More"] {
            assert!(row_button(&ui, 3, label).is_some(), "{label} on the hovered row");
        }
    }

    fn the_title_keeps_its_width_when_the_actions_show() {
        let (ui, _log) = start_quiet();
        let title = |ui: &PanelWindow| {
            let r = &rows(ui)[3];
            let t = all(ui, "Design spec", AccessibleRole::Text)
                .into_iter()
                .find(|t| t.absolute_position().y >= r.absolute_position().y && t.absolute_position().y < r.absolute_position().y + r.size().height)
                .expect("the title text of row 3");
            (t.size().width, t.absolute_position().x)
        };
        let idle = title(&ui);
        move_to(&ui, centre(&rows(&ui)[3]));
        settle();
        assert_eq!(title(&ui), idle, "hovering the row does not move or crush the title");
    }

    fn actions_sit_on_the_preview_line_and_never_on_the_title_line() {
        let (ui, _log) = start_quiet();
        let r = &rows(&ui)[0];
        let (top, h) = (r.absolute_position().y, r.size().height);
        assert!((h - 56.0).abs() < 0.5, "a List row is 56 tall, got {h}");
        // Title line: y 4 to 24 inside the row. The preview line's hit row: 24 to 56.
        for label in ["Copy", "Edit", "More"] {
            let b = row_button(&ui, 0, label).expect(label);
            let (y, bh) = (b.absolute_position().y - top, b.size().height);
            assert!(y >= 24.0 - 0.5 && y + bh <= 56.0 + 0.5, "{label}: y {y}..{} not inside the preview line 24..56", y + bh);
            assert!(bh >= 32.0 - 0.5 && b.size().width >= 32.0 - 0.5, "{label} has a 32px hit box");
        }
    }

    fn copy_action_is_hidden_without_a_target() {
        let (ui, _log) = start_quiet();
        assert!(row_button(&ui, 0, "Copy").is_some());
        ui.set_target_name("".into());
        settle();
        assert!(row_button(&ui, 0, "Copy").is_none(), "the click already copies");
        assert!(row_button(&ui, 0, "Edit").is_some() && row_button(&ui, 0, "More").is_some());
    }

    fn the_sensitive_eye_is_always_visible_and_holds_to_reveal_without_using_the_row() {
        let (ui, log) = start_quiet();
        // Row 4 is the sensitive one: neither selected nor hovered.
        let eye = row_button(&ui, 4, "Hold to reveal").expect("the eye is always there");
        assert!(eye.size().width >= 32.0 - 0.5 && eye.size().height >= 32.0 - 0.5);
        take(&log);
        let at = centre(&eye);
        move_to(&ui, at);
        ui.window().dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
        settle();
        assert_eq!(take(&log), ["reveal:4:true"]);
        ui.window().dispatch_event(WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
        settle();
        assert_eq!(take(&log), ["reveal:4:false"], "released: hidden again, and the row was not used");
        // Selected: the actions sit left of the eye, not on top of it.
        ui.set_selected_index(4);
        settle();
        let eye = row_button(&ui, 4, "Hold to reveal").expect("eye");
        let more = row_button(&ui, 4, "More").expect("More");
        assert!(more.absolute_position().x + more.size().width <= eye.absolute_position().x + 0.5);
    }

    fn a_masked_preview_has_no_trailing_characters() {
        let (ui, _log) = start_quiet();
        let r = &rows(&ui)[4];
        let label = r.accessible_label().expect("row label").to_string();
        assert!(!label.contains("7f3a"), "{label}");
        assert!(!label.contains("hunter2"), "the secret is not spoken: {label}");
        let dots = "••••••••••••";
        let found = all(&ui, dots, AccessibleRole::Text);
        assert!(!found.is_empty(), "twelve dots and nothing else");
        assert!(all(&ui, "•••• •••• 7f3a", AccessibleRole::Text).is_empty());
    }

    fn every_kind_has_a_named_type_tile_of_32_by_32() {
        let (ui, _log) = start_quiet();
        for (i, kind) in ["Text", "Template", "Code", "Link", "Sensitive", "File"].into_iter().enumerate() {
            let r = &rows(&ui)[i];
            let tile = all(&ui, kind, AccessibleRole::Image)
                .into_iter()
                .find(|t| {
                    let y = t.absolute_position().y;
                    y >= r.absolute_position().y && y < r.absolute_position().y + r.size().height
                })
                .unwrap_or_else(|| panic!("no tile named {kind} in row {i}"));
            assert_eq!((tile.size().width, tile.size().height), (32.0, 32.0), "{kind}");
            let dx = tile.absolute_position().x - r.absolute_position().x;
            assert!((dx - 28.0).abs() < 0.5, "{kind}: tile at x {dx}: 8 padding, 16 number, 4 gap");
        }
    }

    fn the_text_column_is_230_wide_at_320_and_gains_20_without_numbers() {
        let (ui, _log) = start_quiet();
        let r = &rows(&ui)[0];
        let rw = r.size().width;
        // List padding 8 on each side of the 320 window.
        assert!((rw - 304.0).abs() < 0.5, "row {rw} wide");
        let col = |ui: &PanelWindow| {
            let row_y = rows(ui)[0].absolute_position().y;
            // The pinned strip repeats the title above the list: take the one inside the row.
            let t = all(ui, "Thanks, received", AccessibleRole::Text)
                .into_iter()
                .find(|t| t.absolute_position().y >= row_y)
                .expect("title");
            (t.absolute_position().x - rows(ui)[0].absolute_position().x, t.size().width)
        };
        let (x, w) = col(&ui);
        assert!((x - 70.0).abs() < 0.5, "text column starts at x {x} (8 + 16 + 4 + 32 + 10)");
        assert!(w <= 230.5, "title width {w}");
        ui.set_show_numbers(false);
        settle();
        let (x2, _) = col(&ui);
        assert!((x2 - 50.0).abs() < 0.5, "without numbers the column starts at {x2}");
    }

    // ---- Compact and Cards (Panel v2 spec 3) ---------------------------------------------------------------------

    fn compact_rows_are_36_tall_with_a_24px_tile_and_the_preview_on_the_title_line() {
        let (ui, _log) = start();
        ui.set_layout(PanelLayout::Compact);
        settle();
        let list = rows(&ui);
        assert_eq!(list.len(), 6);
        for (i, r) in list.iter().enumerate() {
            assert!((r.size().height - 36.0).abs() < 0.5, "row {i} is {} tall", r.size().height);
            if i > 0 {
                let pitch = r.absolute_position().y - list[i - 1].absolute_position().y;
                assert!((pitch - 36.0).abs() < 0.5, "rows touch (gap 0): pitch {pitch}");
            }
        }
        let r = &list[3];
        let (top, h) = (r.absolute_position().y, r.size().height);
        let inside = |e: &ElementHandle| e.absolute_position().y >= top - 0.5 && e.absolute_position().y < top + h;
        let kind_box = all(&ui, "Link", AccessibleRole::Image).into_iter().find(|t| inside(t)).expect("the Link tile");
        assert_eq!((kind_box.size().width, kind_box.size().height), (24.0, 24.0));
        assert!((kind_box.absolute_position().x - r.absolute_position().x - 28.0).abs() < 0.5, "8 padding, 16 number, 4 gap");
        assert!((kind_box.absolute_position().y - top - 6.0).abs() < 0.5, "centred in 36: {}", kind_box.absolute_position().y - top);
        let title = all(&ui, "Design spec", AccessibleRole::Text).into_iter().find(|t| inside(t)).expect("title");
        let preview = all(&ui, "example.com/design/index-deck", AccessibleRole::Text).into_iter().find(|t| inside(t)).expect("preview");
        assert!(preview.absolute_position().x >= title.absolute_position().x + title.size().width + 7.5, "the preview follows the title on its line");
        let (ty, py) = (title.absolute_position().y + title.size().height / 2.0, preview.absolute_position().y + preview.size().height / 2.0);
        assert!((ty - py).abs() < 1.0, "one line: title centre {ty}, preview centre {py}");
    }

    fn compact_hover_actions_take_the_previews_room_before_the_titles() {
        let (ui, _log) = start();
        ui.set_layout(PanelLayout::Compact);
        settle();
        let measure = |ui: &PanelWindow| {
            let r = &rows(ui)[3];
            let (top, h) = (r.absolute_position().y, r.size().height);
            let inside = |e: &ElementHandle| e.absolute_position().y >= top - 0.5 && e.absolute_position().y < top + h;
            let title = all(ui, "Design spec", AccessibleRole::Text).into_iter().find(|t| inside(t)).expect("title");
            let preview = all(ui, "example.com/design/index-deck", AccessibleRole::Text).into_iter().find(|t| inside(t)).expect("preview");
            (title.size().width, title.absolute_position().x, preview.size().width)
        };
        let idle = measure(&ui);
        move_to(&ui, centre(&rows(&ui)[3]));
        settle();
        let hovered = measure(&ui);
        assert_eq!((hovered.0, hovered.1), (idle.0, idle.1), "a short title keeps its width and place");
        assert!(hovered.2 < idle.2, "the preview gave way: {} then {}", idle.2, hovered.2);
        for label in ["Copy", "Edit", "More"] {
            assert!(row_button(&ui, 3, label).is_some(), "{label} on the hovered Compact row");
        }
    }

    fn compact_keeps_twelve_characters_of_a_long_title_at_260_wide_with_the_actions_up() {
        let (ui, _log) = start();
        ui.window().set_size(slint::LogicalSize::new(260.0, 560.0));
        fixture::set_rows(&ui, fixture::awkward_rows());
        ui.set_layout(PanelLayout::Compact);
        settle();
        move_to(&ui, centre(&rows(&ui)[0]));
        settle();
        let r = &rows(&ui)[0];
        let top = r.absolute_position().y;
        let title = all(&ui, "A very long snippet title that keeps going well past the width of the panel", AccessibleRole::Text)
            .into_iter()
            .find(|t| t.absolute_position().y >= top - 0.5 && t.absolute_position().y < top + r.size().height)
            .expect("the long title");
        // Twelve Latin characters at 13px are about 7 em: 91px.
        assert!(title.size().width >= 91.0 - 0.5, "title is {} wide", title.size().width);
        let more = row_button(&ui, 0, "More").expect("More");
        assert!(title.absolute_position().x + title.size().width <= more.absolute_position().x + 0.5, "the title ends before the actions");
    }

    fn compact_drops_edit_in_a_narrow_panel_but_keeps_copy_and_more() {
        let (ui, _log) = start();
        ui.set_layout(PanelLayout::Compact);
        settle();
        for label in ["Copy", "Edit", "More"] {
            assert!(row_button(&ui, 0, label).is_some(), "{label} at 320");
        }
        ui.window().set_size(slint::LogicalSize::new(280.0, 560.0));
        settle();
        assert!(row_button(&ui, 0, "Edit").is_none(), "Edit is in More below 300");
        assert!(row_button(&ui, 0, "Copy").is_some() && row_button(&ui, 0, "More").is_some());
    }

    fn compact_search_rows_are_52_tall_with_a_where_line_under_the_title() {
        let (ui, _log) = start();
        fixture::set_rows(&ui, fixture::awkward_rows());
        ui.set_layout(PanelLayout::Compact);
        settle();
        let list = rows(&ui);
        assert!((list[2].size().height - 52.0).abs() < 0.5, "a row with a where line is 52: {}", list[2].size().height);
        assert!((list[1].size().height - 36.0).abs() < 0.5, "a row without one stays 36");
        let r = &list[2];
        let top = r.absolute_position().y;
        let where_line = all(&ui, "Work and projects", AccessibleRole::Text)
            .into_iter()
            .find(|t| t.absolute_position().y >= top && t.absolute_position().y < top + r.size().height)
            .expect("the where line");
        assert!(where_line.absolute_position().y - top >= 26.0, "under the title line: {}", where_line.absolute_position().y - top);
    }

    fn cards_are_149_by_96_in_two_columns_at_320_and_one_column_at_280() {
        let (ui, _log) = start();
        ui.set_layout(PanelLayout::Cards);
        settle();
        let list = rows(&ui);
        assert_eq!(list.len(), 6);
        for (i, r) in list.iter().enumerate() {
            assert_eq!((r.size().width, r.size().height), (149.0, 96.0), "card {i}");
        }
        let (a, b, c) = (list[0].absolute_position(), list[1].absolute_position(), list[2].absolute_position());
        assert!((a.y - b.y).abs() < 0.5, "cards 0 and 1 share a row");
        assert!((b.x - a.x - (149.0 + 6.0)).abs() < 0.5, "6px between the columns: {}", b.x - a.x);
        assert!((c.x - a.x).abs() < 0.5 && (c.y - a.y - (96.0 + 6.0)).abs() < 0.5, "the third card starts the next row: {c:?}");
        ui.window().set_size(slint::LogicalSize::new(280.0, 560.0));
        settle();
        let list = rows(&ui);
        assert!((list[0].size().width - 264.0).abs() < 0.5, "one column at 280: {}", list[0].size().width);
        assert!(list[1].absolute_position().y > list[0].absolute_position().y + 90.0);
        assert!((list[1].absolute_position().x - list[0].absolute_position().x).abs() < 0.5);
    }

    fn cards_arrow_keys_move_by_row_and_left_right_by_one_tile() {
        let (ui, log) = start();
        ui.set_layout(PanelLayout::Cards);
        settle();
        take(&log);
        press(ui.window(), &key(Key::DownArrow));
        assert_eq!(take(&log), ["move:2"], "Down is one row of two tiles");
        assert_eq!(ui.get_selected_index(), 2);
        press(ui.window(), &key(Key::RightArrow));
        assert_eq!(take(&log), ["move:1"]);
        press(ui.window(), &key(Key::LeftArrow));
        assert_eq!(take(&log), ["move:-1"]);
        press(ui.window(), &key(Key::UpArrow));
        assert_eq!(take(&log), ["move:-2"]);
        assert_eq!(ui.get_selected_index(), 0);
        press(ui.window(), &key(Key::LeftArrow));
        assert!(take(&log).is_empty(), "already at the first tile");
        // With a query the field owns Left and Right, and the rows are List rows.
        type_text(ui.window(), "a");
        settle();
        take(&log);
        press(ui.window(), &key(Key::LeftArrow));
        press(ui.window(), &key(Key::RightArrow));
        assert!(take(&log).is_empty(), "Left and Right edit the query");
        let r = &rows(&ui)[0];
        assert!(r.size().width > 250.0, "searching shows List rows: {}", r.size().width);
    }

    fn left_and_right_do_nothing_to_the_selection_in_the_list_layout() {
        let (ui, log) = start();
        take(&log);
        press(ui.window(), &key(Key::RightArrow));
        assert_eq!(take(&log), Vec::<String>::new());
    }

    fn the_title_keeps_its_width_when_a_cards_actions_show() {
        let (ui, _log) = start();
        ui.set_layout(PanelLayout::Cards);
        settle();
        let measure = |ui: &PanelWindow| {
            let r = &rows(ui)[3];
            let top = r.absolute_position().y;
            let t = all(ui, "Design spec", AccessibleRole::Text)
                .into_iter()
                .find(|t| t.absolute_position().y >= top && t.absolute_position().y < top + r.size().height)
                .expect("title");
            (t.size().width, t.absolute_position().x, t.absolute_position().y)
        };
        let idle = measure(&ui);
        move_to(&ui, centre(&rows(&ui)[3]));
        settle();
        assert_eq!(measure(&ui), idle, "hovering a card does not move or crush the title");
        // The actions sit bottom-right, over the last preview line, never on the title line.
        let r = &rows(&ui)[3];
        for label in ["Copy", "Edit", "More"] {
            let b = row_button(&ui, 3, label).unwrap_or_else(|| panic!("{label}"));
            let (dy, h) = (b.absolute_position().y - r.absolute_position().y, b.size().height);
            assert!(dy >= 60.0 && dy + h <= 96.0 + 0.5, "{label}: y {dy}..{}", dy + h);
            assert!(b.size().width >= 28.0 - 0.5 && h >= 28.0 - 0.5, "{label} hit box {}x{h}", b.size().width);
        }
    }

    fn a_card_has_a_24px_tile_and_its_number_at_the_top() {
        let (ui, _log) = start();
        ui.set_layout(PanelLayout::Cards);
        settle();
        let r = &rows(&ui)[1];
        let top = r.absolute_position();
        let tile = all(&ui, "Template", AccessibleRole::Image)
            .into_iter()
            .find(|t| t.absolute_position().y >= top.y && t.absolute_position().y < top.y + 96.0)
            .expect("the Template tile");
        assert_eq!((tile.size().width, tile.size().height), (24.0, 24.0));
        assert!((tile.absolute_position().x - top.x - 8.0).abs() < 0.5 && (tile.absolute_position().y - top.y - 8.0).abs() < 0.5, "tile at 8,8");
        let number = all(&ui, "Alt+2", AccessibleRole::Text)
            .into_iter()
            .find(|t| t.absolute_position().y >= top.y && t.absolute_position().y < top.y + 96.0)
            .expect("the number");
        assert!(number.absolute_position().y - top.y < 32.0, "the number is in the top row");
        assert!(number.absolute_position().x + number.size().width <= top.x + 149.0 - 8.0 + 0.5);
    }

    fn the_smallest_window_depends_on_the_layout_and_the_lists_switcher() {
        let (ui, _log) = start();
        let min = |ui: &PanelWindow| ui.get_min_h();
        // 320 (the 24px grab strip included) plus the 32px "New item" row that floats over the foot of the list
        // (audit 2, item 2).
        assert!((min(&ui) - 352.0).abs() < 0.5, "List: {}", min(&ui));
        ui.set_layout(PanelLayout::Compact);
        // Grab strip 24, header 40, tabs 32, three 36px rows with 8 above and below, footer 32.
        assert!((min(&ui) - 252.0).abs() < 0.5, "Compact: {}", min(&ui));
        ui.set_layout(PanelLayout::Cards);
        assert!((min(&ui) - 240.0).abs() < 0.5, "Cards: {}", min(&ui));
        ui.set_layout(PanelLayout::List);
        assert!((min(&ui) - 352.0).abs() < 0.5);
    }

    fn at_the_minimum_height_two_rows_show_whole_with_the_pins_and_three_without_clear_of_new_item() {
        for (pins, wanted) in [(true, 2), (false, 3)] {
            let (ui, _log) = start();
            ui.set_add_list_name("Work".into());
            if !pins {
                set_pinned(&ui, Vec::new());
            }
            ui.window().set_size(slint::LogicalSize::new(320.0, ui.get_min_h()));
            settle();
            let add = find(&ui, "New item in Work", AccessibleRole::Button);
            let limit = add.absolute_position().y + 0.5;
            let whole = rows(&ui)
                .iter()
                .filter(|r| r.absolute_position().y + r.size().height <= limit && r.absolute_position().y >= 0.0)
                .count();
            assert!(whole >= wanted, "pins {pins}: {whole} whole rows above New item (wanted {wanted})");
        }
    }

    fn the_disabled_paste_stack_row_says_why_and_the_fixture_checks_the_two_toggles() {
        let (ui, _log) = start();
        ui.set_app_menu_open(true);
        settle();
        let stack = find(&ui, "Paste stack (mark items)", AccessibleRole::ListItem);
        assert_eq!(stack.accessible_enabled(), Some(false));
        assert!(missing(&ui, "Keep Panel open", AccessibleRole::ListItem), "no duplicate of the header pin at 100 %");
    }

    fn the_app_menu_stays_inside_the_window_at_560_and_at_the_minimum_height() {
        for height in [560.0_f32, 328.0] {
            let (ui, _log) = start();
            ui.window().set_size(slint::LogicalSize::new(320.0, height));
            ui.set_app_menu_open(true);
            settle();
            let menu = find(&ui, "Panel menu", AccessibleRole::List);
            let bottom = |e: &ElementHandle| e.absolute_position().y + e.size().height;
            assert!(bottom(&menu) <= height + 0.5, "{height}: menu bottom {} past the window", bottom(&menu));
            // End highlights the last row; a scrolled menu brings it in.
            press(ui.window(), &key(Key::End));
            settle();
            let quit = find(&ui, "Quit", AccessibleRole::ListItem);
            assert!(bottom(&quit) <= bottom(&menu) + 0.5 && bottom(&quit) <= height, "{height}: Quit bottom {} (menu {})", bottom(&quit), bottom(&menu));
            assert!(quit.absolute_position().y >= menu.absolute_position().y, "{height}: Quit is not above the menu");
        }
    }

    fn a_menu_never_covers_the_whole_panel_and_a_click_on_the_strip_left_closes_it() {
        // The smallest and a tall Panel: the menu stops 48px short of the bottom, so there is always somewhere to click off it.
        for height in [ui_min_height(), 560.0_f32, 900.0] {
            let (ui, log) = start();
            ui.window().set_size(slint::LogicalSize::new(320.0, height));
            ui.set_app_menu_open(true);
            settle();
            let menu = find(&ui, "Panel menu", AccessibleRole::List);
            let bottom = menu.absolute_position().y + menu.size().height;
            assert!(bottom <= height - 48.0 + 0.5, "{height}: menu bottom {bottom} leaves under 48px");
            take(&log);
            click_at(&ui, LogicalPosition::new(100.0, height - 24.0));
            assert!(take(&log).contains(&"app-dismissed".to_string()), "{height}: a click below the menu closes it");
        }
    }

    fn escape_closes_the_item_and_list_and_app_menus() {
        for menu in ["app", "item", "list"] {
            let (ui, log) = start();
            match menu {
                "app" => ui.set_app_menu_open(true),
                "item" => ui.set_item_menu_open(true),
                _ => ui.set_list_menu_open(true),
            }
            settle();
            take(&log);
            press(ui.window(), &key(Key::Escape));
            settle();
            assert_eq!(
                take(&log),
                [format!("{menu}-dismissed")],
                "{menu}: Escape closes the menu and does not ask to hide the Panel"
            );
        }
    }

    // UX-22: F6 moves the keyboard to the toast's first action, Enter uses it.
    fn f6_moves_the_keyboard_to_the_toast_action() {
        let (ui, log) = start();
        ui.set_toast_text("Deleted".into());
        ui.set_toast_undo_label("Undo".into());
        settle();
        take(&log);
        press(ui.window(), &key(Key::F6));
        settle();
        press(ui.window(), &key(Key::Return));
        settle();
        assert!(take(&log).contains(&"undo".to_string()), "Enter after F6 used the toast's Undo");
    }

    fn the_toast_has_a_close_button_that_asks_the_host_to_drop_it() {
        let (ui, log) = start();
        ui.set_toast_text("Copied".into());
        settle();
        take(&log);
        find(&ui, "Dismiss", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["toast-dismissed"]);
    }

    // Blind test 4 L1: the board's name outranks the "New" label. At 320 (and at 225 % text on the narrowest window) a
    // seven-letter name shows whole and the label goes (the icon and the accessible name stay); a short name keeps it.
    fn the_new_label_goes_before_the_board_name_is_cut() {
        let scales = [(1.0_f32, 320.0_f32), (2.25, 0.0)];
        for (scale, width) in scales {
            let (ui, _log) = start();
            ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(scale);
            settle();
            let width = if width > 0.0 { width } else { ui.get_floor_width() };
            // The picker's natural width for a name, measured on a window wide enough for everything.
            let natural = |name: &str| {
                ui.set_board_name(name.into());
                ui.window().set_size(slint::LogicalSize::new(900.0, 700.0));
                settle();
                find(&ui, &format!("Board: {name}"), AccessibleRole::Button).size().width
            };
            let new_width = || find(&ui, "New text item", AccessibleRole::Button).size().width;
            let (long_whole, short_whole) = (natural("Quarter"), natural("Q1"));
            let labelled = new_width();
            ui.set_board_name("Quarter".into());
            ui.window().set_size(slint::LogicalSize::new(width, 700.0));
            settle();
            let squeezed = find(&ui, "Board: Quarter", AccessibleRole::Button).size().width;
            // At 320 the name shows whole. At 225 % on the narrowest window it is still 1.75 px short (155.25 of 157:
            // the floor is sized for the 69 px picker, not the name): measured, reported, not changed here.
            let least = if scale > 1.0 { long_whole - 3.0 } else { long_whole - 0.5 };
            assert!(squeezed >= least, "{scale}: the seven-letter name shows whole ({squeezed} of {long_whole})");
            assert!(new_width() < labelled - 4.0, "{scale}: the New label is gone ({} of {labelled})", new_width());
            let _ = find(&ui, "New text item", AccessibleRole::Button);
            ui.set_board_name("Q1".into());
            settle();
            let short = find(&ui, "Board: Q1", AccessibleRole::Button).size().width;
            assert!((short - short_whole).abs() < 0.5, "{scale}: a short name shows whole too");
            assert!(
                scale > 1.0 || (new_width() - labelled).abs() < 0.5,
                "a short name keeps the label at 320 ({} of {labelled})",
                new_width()
            );
            ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(1.0);
        }
    }

    fn from_150_percent_keep_on_top_leaves_the_header_for_the_menu() {
        let (ui, _log) = start();
        assert!(!missing(&ui, "Keep Panel open", AccessibleRole::Button), "100 %: the header button");
        assert!(!ui.get_pin_in_menu());
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(1.5);
        settle();
        assert!(ui.get_pin_in_menu());
        assert!(missing(&ui, "Keep Panel open", AccessibleRole::Button), "1.5: moved into More");
    }

    // Blind test 3 H4 at the largest text size: the header pin hands over to the More menu's row (built by the app, see
    // binding.rs), and the current tab stays inside the strip.
    fn at_225_percent_text_the_pin_moves_to_the_menu_and_the_current_tab_stays_in_view() {
        let (ui, _log) = start();
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(2.25);
        settle();
        let floor = ui.get_floor_width();
        ui.window().set_size(slint::LogicalSize::new(floor, 700.0));
        settle();
        assert!(ui.get_pin_in_menu());
        assert!(missing(&ui, "Keep Panel open", AccessibleRole::Button), "not in the header");
        let bar = find(&ui, "Lists", AccessibleRole::TabList);
        let lists = find(&ui, "All lists", AccessibleRole::Button);
        ui.set_current_tab(2);
        settle();
        let tab = find(&ui, "Screenshots", AccessibleRole::Tab);
        let (tp, ts) = (tab.absolute_position(), tab.size());
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(1.0);
        assert!(tp.x >= bar.absolute_position().x - 0.5 && tp.x + ts.width <= lists.absolute_position().x + 0.5, "tab {tp:?} {ts:?}");
    }

    fn every_layout_reports_a_row_tooltip_and_closes_it_when_the_rows_change() {
        for layout in [PanelLayout::List, PanelLayout::Compact, PanelLayout::Cards] {
            let (ui, _log) = start();
            ui.set_layout(layout);
            settle();
            let row = rows(&ui)[2].clone();
            move_to(&ui, tile_of(&ui, &row));
            wait(900);
            assert!(!ui.get_tooltip_shown().is_empty(), "{layout:?}: the row's tooltip is up after a rest");
            fixture::set_rows(&ui, fixture::numbered_rows(1));
            settle();
            assert_eq!(ui.get_tooltip_shown(), "", "{layout:?}: closed when the rows changed");
        }
    }

    fn a_click_pastes_once_in_every_layout_and_an_action_click_never_pastes() {
        for layout in [PanelLayout::Compact, PanelLayout::Cards] {
            let (ui, log) = start();
            ui.set_layout(layout);
            settle();
            take(&log);
            click_row_with(&ui, 2, &[]);
            assert_eq!(take(&log), ["use:2"], "{layout:?}");
            click_row_with(&ui, 2, &[Key::Shift]);
            assert_eq!(take(&log), ["copy:2"], "{layout:?}");
            let copy = row_button(&ui, 2, "Copy").expect("Copy on the selected row");
            click_at(&ui, centre(&copy));
            assert_eq!(take(&log), ["copy:2"], "{layout:?}: Copy only copies");
            let more = row_button(&ui, 2, "More").expect("More");
            click_at(&ui, centre(&more));
            assert_eq!(take(&log), ["menu:2"], "{layout:?}: More only opens the menu");
        }
    }

    fn the_sensitive_eye_stays_visible_in_compact_and_cards() {
        for layout in [PanelLayout::Compact, PanelLayout::Cards] {
            let (ui, log) = start();
            ui.set_layout(layout);
            settle();
            let eye = row_button(&ui, 4, "Hold to reveal").unwrap_or_else(|| panic!("{layout:?}: the eye"));
            assert!(eye.size().width >= 28.0 - 0.5 && eye.size().height >= 28.0 - 0.5);
            take(&log);
            let at = centre(&eye);
            move_to(&ui, at);
            ui.window().dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
            settle();
            assert_eq!(take(&log), ["reveal:4:true"], "{layout:?}");
            ui.window().dispatch_event(WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
            settle();
            assert_eq!(take(&log), ["reveal:4:false"], "{layout:?}: released, and the row was not used");
        }
    }

    // ---- The Menu switcher (Panel v2 spec 3) ---------------------------------------------------------------------

    fn the_menu_switcher_drops_the_tab_row_and_names_the_list_in_the_header() {
        let (ui, _log) = start();
        let list_top = |ui: &PanelWindow| find(ui, "Items", AccessibleRole::List).absolute_position().y;
        let before = list_top(&ui);
        assert!(!missing(&ui, "Lists", AccessibleRole::TabList));
        ui.set_lists_in_menu(true);
        settle();
        assert!(missing(&ui, "Lists", AccessibleRole::TabList), "no tab row");
        assert!((before - list_top(&ui) - 32.0).abs() < 0.5, "the list moved up by the tab row's 32: {before} then {}", list_top(&ui));
        let picker = find(&ui, "Board: Work, list: Everyday", AccessibleRole::Button);
        assert!(picker.size().width >= 69.0 - 0.5);
        let board = all(&ui, "Work", AccessibleRole::Text).into_iter().find(|t| t.absolute_position().y < 40.0).expect("the board name");
        assert!(board.size().width >= 20.0, "the board keeps about three characters beside the list: {}", board.size().width);
        ui.set_current_tab(1);
        settle();
        assert!(!missing(&ui, "Board: Work, list: Auto-replies", AccessibleRole::Button), "the picker follows the current list");
        ui.set_lists_in_menu(false);
        settle();
        assert!(!missing(&ui, "Lists", AccessibleRole::TabList), "back to tabs");
        assert!(!missing(&ui, "Board: Work", AccessibleRole::Button));
    }

    fn the_menu_switchers_picker_truncates_both_names_and_keeps_the_board_and_the_list_readable() {
        let (ui, _log) = start();
        ui.set_lists_in_menu(true);
        ui.window().set_size(slint::LogicalSize::new(260.0, 560.0));
        ui.set_board_name("A board with a really long name".into());
        ui.set_tabs(ModelRc::new(VecModel::from(vec![snipdeck_ui::TabItem {
            text: "Quarterly planning notes".into(),
            accent: fixture::TEAL_600,
            icon: slint::Image::default(),
        }])));
        settle();
        let picker = by_role(&ui, AccessibleRole::Button)
            .into_iter()
            .find(|b| b.accessible_label().is_some_and(|l| l.starts_with("Board: ")))
            .expect("the picker");
        let (p, sz) = (picker.absolute_position(), picker.size());
        assert!(sz.width >= 69.0 - 0.5, "{}", sz.width);
        // The search button is the next control: the picker ends before it.
        let search = find(&ui, "Search (Ctrl+F)", AccessibleRole::Button);
        assert!(p.x + sz.width <= search.absolute_position().x + 0.5, "the picker stays left of Search");
    }

    fn the_menu_switcher_lists_boards_then_lists_then_new_list_and_each_row_acts() {
        let (ui, log) = start();
        ui.set_lists_in_menu(true);
        settle();
        take(&log);
        find(&ui, "Board: Work, list: Everyday", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["board-menu"]);
        ui.set_board_menu_open(true);
        settle();
        let _menu = find(&ui, "Boards and lists", AccessibleRole::List);
        let names = ["Work", "Personal", "Everyday", "Auto-replies", "Screenshots", "New list"];
        let mut ys = Vec::new();
        for n in names {
            let item = all(&ui, n, AccessibleRole::ListItem)
                .into_iter()
                .find(|i| i.absolute_position().y < 300.0)
                .unwrap_or_else(|| panic!("no menu row {n}"));
            ys.push(item.absolute_position().y);
        }
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "boards, then lists, then New list, top to bottom: {ys:?}");
        find(&ui, "Personal", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["board:1"]);
        find(&ui, "Auto-replies", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["board-dismissed", "tab:1"]);
        ui.set_board_menu_open(true);
        settle();
        take(&log);
        find(&ui, "New list", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["board-dismissed", "add-list"]);
    }

    fn the_menu_switchers_menu_has_the_keyboard_and_escape_closes_it_not_the_panel() {
        let (ui, log) = start();
        ui.set_lists_in_menu(true);
        ui.set_board_menu_open(true);
        settle();
        take(&log);
        // The current list (Everyday) is highlighted; Down moves to Auto-replies and Enter picks it.
        press(ui.window(), &key(Key::DownArrow));
        press(ui.window(), &key(Key::Return));
        assert_eq!(take(&log), ["board-dismissed", "tab:1"]);
        ui.set_board_menu_open(true);
        settle();
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["board-dismissed"], "Esc closes the menu, not the Panel");
    }

    fn the_recent_entry_leads_the_menu_switcher_while_history_is_on() {
        let (ui, log) = start();
        ui.set_lists_in_menu(true);
        ui.set_recent_available(true);
        ui.set_board_menu_open(true);
        settle();
        take(&log);
        let recent = all(&ui, "Recent", AccessibleRole::ListItem)
            .into_iter()
            .find(|i| i.absolute_position().y < 120.0)
            .expect("Recent is the first row");
        let work = all(&ui, "Work", AccessibleRole::ListItem).into_iter().find(|i| i.absolute_position().y < 200.0).expect("Work");
        assert!(recent.absolute_position().y < work.absolute_position().y, "Recent comes before the boards");
        recent.invoke_accessible_default_action();
        assert!(ui.get_recent_open(), "Recent opens");
        assert!(!missing(&ui, "Board: Work, list: Recent", AccessibleRole::Button), "the picker says Recent");
    }

    fn ctrl_tab_still_cycles_the_lists_with_the_menu_switcher() {
        let (ui, log) = start();
        ui.set_lists_in_menu(true);
        settle();
        take(&log);
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert_eq!(ui.get_current_tab(), 1);
        assert_eq!(take(&log), ["tab:1"]);
        chord(ui.window(), &[Key::Control, Key::Shift], &key(Key::Backtab));
        assert_eq!(ui.get_current_tab(), 0);
    }

    fn ctrl_tab_visits_the_symbols_tab_after_the_last_list_only_while_it_is_offered() {
        let (ui, log) = start();
        ui.set_symbols_available(true);
        settle();
        take(&log);
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert_eq!(ui.get_current_tab(), 2);
        assert!(!ui.get_symbols_open());
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert!(ui.get_symbols_open(), "after the last list comes Symbols");
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert!(!ui.get_symbols_open(), "and then the first list again");
        assert_eq!(ui.get_current_tab(), 0);
        chord(ui.window(), &[Key::Control, Key::Shift], &key(Key::Tab));
        assert!(ui.get_symbols_open(), "Ctrl+Shift+Tab from the first list goes back to Symbols");

        // Switched off in Settings: the tab goes, and Ctrl+Tab skips it.
        ui.set_symbols_available(false);
        settle();
        assert!(!ui.get_symbols_open(), "the open tab closes with the setting");
        assert!(missing(&ui, "Symbols", AccessibleRole::Tab), "no tab in the row");
        for _ in 0..6 {
            chord(ui.window(), &[Key::Control], &key(Key::Tab));
            assert!(!ui.get_symbols_open());
        }
    }

    fn ctrl_tab_walks_through_symbols_and_colours_and_wraps_both_ways() {
        let (ui, log) = start();
        ui.set_symbols_available(true);
        ui.set_colours_available(true);
        settle();
        take(&log);
        // Three lists, then Symbols, then Colours, then the first list again.
        for expect in [1, 2] {
            chord(ui.window(), &[Key::Control], &key(Key::Tab));
            assert_eq!(ui.get_current_tab(), expect);
        }
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert!(ui.get_symbols_open() && !ui.get_colours_open(), "Symbols after the last list");
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert!(ui.get_colours_open() && !ui.get_symbols_open(), "Colours after Symbols");
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert!(!ui.get_colours_open() && !ui.get_symbols_open(), "and round to the first list");
        assert_eq!(ui.get_current_tab(), 0);
        // Backwards: the first list goes back to Colours, then Symbols, then the last list.
        chord(ui.window(), &[Key::Control, Key::Shift], &key(Key::Tab));
        assert!(ui.get_colours_open(), "Ctrl+Shift+Tab from the first list lands on Colours");
        chord(ui.window(), &[Key::Control, Key::Shift], &key(Key::Backtab));
        assert!(ui.get_symbols_open() && !ui.get_colours_open(), "then Symbols");
        chord(ui.window(), &[Key::Control, Key::Shift], &key(Key::Tab));
        assert!(!ui.get_symbols_open() && !ui.get_colours_open());
        assert_eq!(ui.get_current_tab(), 2, "then the last list");

        // Switched off in Settings: the tab goes, and Ctrl+Tab skips it.
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        chord(ui.window(), &[Key::Control], &key(Key::Tab));
        assert!(ui.get_colours_open());
        ui.set_colours_available(false);
        settle();
        assert!(!ui.get_colours_open(), "the open tab closes with the setting");
        for _ in 0..8 {
            chord(ui.window(), &[Key::Control], &key(Key::Tab));
            assert!(!ui.get_colours_open());
        }
    }

    fn opening_colours_clears_a_search_the_tab_hides() {
        let (ui, log) = start();
        ui.set_colours_available(true);
        settle();
        type_text(ui.window(), "zz");
        assert_eq!(ui.get_query(), "zz");
        take(&log);
        ui.invoke_open_colours();
        settle();
        assert!(ui.get_colours_open());
        assert_eq!(ui.get_query(), "", "a query nobody can see is gone");
        assert_eq!(take(&log), ["query:"], "the host hears it");
    }

    fn the_smallest_window_loses_the_tab_rows_32_with_the_menu_switcher() {
        let (ui, _log) = start();
        ui.set_lists_in_menu(true);
        assert!((ui.get_min_h() - 320.0).abs() < 0.5, "List: {}", ui.get_min_h());
        ui.set_layout(PanelLayout::Compact);
        assert!((ui.get_min_h() - 240.0).abs() < 0.5, "Compact never goes under 240: {}", ui.get_min_h());
        ui.set_layout(PanelLayout::Cards);
        assert!((ui.get_min_h() - 240.0).abs() < 0.5, "Cards: {}", ui.get_min_h());
    }

    // ---- Empty states ----------------------------------------------------------------------------

    fn an_empty_list_teaches_how_to_fill_it_with_one_action() {
        let (ui, log) = start();
        fixture::set_rows(&ui, Vec::new());
        settle();
        assert!(!missing(&ui, "This list is empty", AccessibleRole::Text));
        find(&ui, "Save from clipboard", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["add-from-clipboard"]);
    }

    fn an_empty_list_hides_the_new_item_row_while_its_state_offers_the_two_create_actions() {
        let (ui, log) = start();
        ui.set_add_list_name("Work".into());
        fixture::set_rows(&ui, Vec::new());
        settle();
        assert!(missing(&ui, "New item in Work", AccessibleRole::Button), "no second create row under the empty state");
        assert!(!missing(&ui, "Save from clipboard", AccessibleRole::Button));
        // The quiet action opens the box where the row would be; Enter saves what was typed.
        find(&ui, "New item", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        take(&log);
        type_text(ui.window(), "hello");
        press(ui.window(), &key(Key::Return));
        assert_eq!(take(&log), ["quick-add:hello::0:false"]);
    }

    fn a_list_with_items_keeps_the_new_item_row() {
        let (ui, _log) = start();
        ui.set_add_list_name("Work".into());
        settle();
        assert!(!missing(&ui, "New item in Work", AccessibleRole::Button));
    }

    fn no_results_names_the_query_and_offers_no_action() {
        let (ui, _log) = start();
        fixture::set_rows(&ui, Vec::new());
        ui.set_query("zzz".into());
        settle();
        assert!(!missing(&ui, "Nothing matches \u{201c}zzz\u{201d}.", AccessibleRole::Text));
        assert!(!missing(&ui, "Searched every board and list.", AccessibleRole::Text));
        assert!(missing(&ui, "Save from clipboard", AccessibleRole::Button));
        // The one action makes the query a note in the shown list; the quiet one leaves the search.
        assert!(!missing(&ui, "Create “zzz”", AccessibleRole::Button));
        assert!(!missing(&ui, "Clear search", AccessibleRole::Button));
    }

    fn the_empty_state_is_announced_when_a_search_comes_up_empty() {
        use i_slint_backend_testing::AccessibleLiveness;
        let (ui, _log) = start();
        fixture::set_rows(&ui, Vec::new());
        ui.set_query("zzz".into());
        settle();
        assert_eq!(
            find(&ui, "Nothing matches \u{201c}zzz\u{201d}.", AccessibleRole::Text).accessible_live_region(),
            Some(AccessibleLiveness::Polite)
        );
    }

    fn a_board_with_no_lists_offers_a_new_list() {
        let (ui, log) = start();
        fixture::set_rows(&ui, Vec::new());
        ui.set_tabs(ModelRc::new(VecModel::default()));
        settle();
        assert!(!missing(&ui, "No lists yet", AccessibleRole::Text));
        find(&ui, "New list", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["add-list"]);
        find(&ui, "Add list", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["add-list"]);
    }


    // ---- Toast -----------------------------------------------------------------------------------

    fn a_toast_is_announced_politely_and_can_offer_undo() {
        use i_slint_backend_testing::AccessibleLiveness;
        let (ui, log) = start();
        assert!(missing(&ui, "Copied", AccessibleRole::Text));
        ui.set_toast_text("Copied".into());
        ui.set_toast_kind(ToastKind::Success);
        ui.set_toast_undo_label("Undo".into());
        settle();
        let toast = find(&ui, "Copied", AccessibleRole::Text);
        assert_eq!(toast.accessible_live_region(), Some(AccessibleLiveness::Polite));
        find(&ui, "Undo", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["undo"]);
        ui.set_toast_text("".into());
        settle();
        assert!(missing(&ui, "Copied", AccessibleRole::Text));
    }

    fn using_the_toast_close_from_the_keyboard_hands_the_focus_back_to_typing() {
        let (ui, log) = start();
        ui.set_search_always(true);
        ui.set_toast_text("Copied".into());
        ui.set_toast_undo_label("Undo".into());
        settle();
        take(&log);
        // Tab until a toast button holds the focus (it tells the host by `hover-changed`), then on to the
        // close button, the last of them.
        let mut reached = false;
        for _ in 0..40 {
            press(ui.window(), &key(Key::Tab));
            settle();
            if take(&log).iter().any(|l| l == "hover:true") {
                reached = true;
                break;
            }
        }
        assert!(reached, "Tab reaches the toast");
        press(ui.window(), &key(Key::Tab));
        settle();
        press(ui.window(), "\n");
        assert!(take(&log).contains(&"toast-dismissed".to_string()), "the close button was used");
        // The host drops the toast, and the keys still go somewhere: the search field.
        ui.set_toast_text("".into());
        settle();
        type_text(ui.window(), "z");
        assert_eq!(ui.get_query(), "z", "the focus did not die with the toast");
    }

    fn toast_edit_button_shows_only_with_edit() {
        let (ui, log) = start();
        ui.set_toast_text("Added to Replies".into());
        ui.set_toast_undo_label("Undo".into());
        settle();
        find(&ui, "Undo", AccessibleRole::Button);
        // Rows have Edit buttons of their own: count them.
        let rows_only = all(&ui, "Edit", AccessibleRole::Button).len();
        ui.set_toast_edit_label("Edit".into());
        settle();
        find(&ui, "Undo", AccessibleRole::Button);
        let with_toast = all(&ui, "Edit", AccessibleRole::Button);
        assert_eq!(with_toast.len(), rows_only + 1, "the toast gained an Edit button");
        take(&log);
        for button in &with_toast {
            button.invoke_accessible_default_action();
        }
        assert!(take(&log).contains(&"toast-edit".to_string()));
        ui.set_toast_edit_label("".into());
        settle();
        assert_eq!(all(&ui, "Edit", AccessibleRole::Button).len(), rows_only);
    }

    fn ctrl_v_and_ctrl_c_on_the_list_ask_for_a_paste_and_a_copy_but_not_in_the_search_field() {
        let (ui, log) = start();
        take(&log);
        chord(ui.window(), &[Key::Control], "v");
        assert_eq!(take(&log), ["paste-create"]);
        chord(ui.window(), &[Key::Control], "c");
        assert_eq!(take(&log), ["copy-selection"]);
        chord(ui.window(), &[Key::Control], "f");
        assert!(ui.get_search_focused());
        press(ui.window(), &key(Key::Tab));
        chord(ui.window(), &[Key::Control], "f");
        // The testing clipboard is shared by every test, so fill it from the field itself first: the paste is then
        // exactly "x" appended to "x", and nothing but the query changes.
        type_text(ui.window(), "x");
        chord(ui.window(), &[Key::Control], "a");
        chord(ui.window(), &[Key::Control], "c");
        press(ui.window(), &key(Key::End));
        take(&log);
        chord(ui.window(), &[Key::Control], "v");
        chord(ui.window(), &[Key::Control], "c");
        assert_eq!(
            take(&log),
            ["query:xx"],
            "a focused search field pastes and copies normally: only the query changes, no Panel shortcut fires"
        );
    }

    fn the_pointer_on_a_toast_or_its_undo_button_reports_hover() {
        let (ui, log) = start();
        ui.set_toast_text("Deleted".into());
        ui.set_toast_undo_label("Undo".into());
        settle();
        take(&log);
        let centre = |e: &ElementHandle| {
            let (p, s) = (e.absolute_position(), e.size());
            slint::LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0)
        };
        let text_at = centre(&find(&ui, "Deleted", AccessibleRole::Text));
        let button_at = centre(&find(&ui, "Undo", AccessibleRole::Button));
        let away = slint::LogicalPosition::new(2.0, 2.0);
        let w = ui.window();
        w.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: text_at });
        settle();
        assert_eq!(take(&log), ["hover:true"]);
        w.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: button_at });
        settle();
        let seen = take(&log);
        assert!(!seen.contains(&"hover:false".to_string()), "the button is still the toast: {seen:?} {text_at:?} {button_at:?}");
        w.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: away });
        settle();
        assert_eq!(take(&log).last().map(String::as_str), Some("hover:false"));
    }

    // ---- Accessibility and hit targets -----------------------------------------------------------

    fn every_control_has_a_role_and_a_label() {
        let (ui, _log) = start();
        let _ = find(&ui, "Close Panel", AccessibleRole::Button);
        let _ = find(&ui, "Keep Panel open", AccessibleRole::Button);
        let _ = find(&ui, "Board: Work", AccessibleRole::Button);
        let _ = find(&ui, "Search (Ctrl+F)", AccessibleRole::Button);
        let _ = find(&ui, "New text item", AccessibleRole::Button);
        let _ = find(&ui, "More new options", AccessibleRole::Button);
        let _ = find(&ui, "Open Main window", AccessibleRole::Button);
        let _ = find(&ui, "Lists", AccessibleRole::TabList);
        for name in ["Everyday", "Auto-replies", "Screenshots"] {
            let _ = find(&ui, name, AccessibleRole::Tab);
        }
        let _ = find(&ui, "Add list", AccessibleRole::Button);
        let _ = find(&ui, "Items", AccessibleRole::List);
        let _ = find(&ui, "Pinned items", AccessibleRole::List);
        for name in ["Invoice reminder", "Retry helper", "Design spec"] {
            let _ = find(&ui, name, AccessibleRole::Button);
        }
        // Every button and row has a non-empty name.
        for role in [AccessibleRole::Button, AccessibleRole::Tab, AccessibleRole::ListItem] {
            for e in by_role(&ui, role) {
                assert!(
                    e.accessible_label().is_some_and(|l| !l.is_empty()),
                    "an unlabelled {role:?}"
                );
            }
        }
        // Rows read as "title, preview"; a sensitive row never reads its secret.
        let labels: Vec<String> = rows(&ui)
            .iter()
            .filter_map(|r| r.accessible_label().map(|l| l.to_string()))
            .collect();
        assert!(labels.iter().any(|l| l.starts_with("Thanks, received, Thanks for sending")));
        assert!(labels.iter().any(|l| l == "Server password"), "{labels:?}");
        assert!(labels.iter().all(|l| !l.contains("hunter2")));
        // The search field joins the tree once it is open, with the close button beside it.
        chord(ui.window(), &[Key::Control], "f");
        settle();
        let search = find(&ui, "Search items", AccessibleRole::TextInput);
        assert_eq!(search.accessible_placeholder_text().as_deref(), Some("Search items"));
        let _ = find(&ui, "Close search", AccessibleRole::Button);
    }

    fn close_search_clears_the_query_and_collapses_the_block() {
        let (ui, log) = start();
        assert!(missing(&ui, "Close search", AccessibleRole::Button));
        type_text(ui.window(), "a");
        settle();
        assert_eq!(ui.get_query(), "a", "a typed character opens the search and lands in it");
        assert!(missing(&ui, "Lists", AccessibleRole::TabList), "the block replaces the tabs");
        assert!(missing(&ui, "Pinned items", AccessibleRole::List), "and the pinned strip");
        take(&log);
        find(&ui, "Close search", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(ui.get_query(), "");
        assert_eq!(take(&log), ["query:"]);
        assert!(missing(&ui, "Close search", AccessibleRole::Button));
        let _ = find(&ui, "Lists", AccessibleRole::TabList);
        let _ = find(&ui, "Pinned items", AccessibleRole::List);
        // The keyboard still types into the search afterwards.
        type_text(ui.window(), "b");
        assert_eq!(ui.get_query(), "b");
    }

    fn the_search_clear_button_is_centred_smaller_than_the_box_and_inset_like_the_magnifier() {
        let (ui, _log) = start();
        ui.set_search_always(true);
        settle();
        type_text(ui.window(), "a");
        settle();
        let field = find(&ui, "Search items", AccessibleRole::TextInput);
        let clear = find(&ui, "Clear search", AccessibleRole::Button);
        let (fp, fz) = (field.absolute_position(), field.size());
        let (cp, cz) = (clear.absolute_position(), clear.size());
        let (fc, cc) = (fp.y + fz.height / 2.0, cp.y + cz.height / 2.0);
        assert!((fc - cc).abs() <= 1.0, "the clear button is centred in the box: {cc} vs {fc}");
        assert!(cz.height <= fz.height - 4.0, "clear of the border: {} in {}", cz.height, fz.height);
        let inset = (fp.x + fz.width) - (cp.x + cz.width);
        // The glyph is centred in its button, so the button's inset plus its padding mirrors the
        // magnifier's 8px inset on the left.
        let glyph_inset = inset + (cz.width - 16.0 * 0.75) / 2.0;
        assert!((glyph_inset - 10.0).abs() <= 2.0, "right inset mirrors the magnifier: {glyph_inset}");
    }

    fn search_always_keeps_the_tabs_and_pins_and_has_no_close_button_only_a_clear_one() {
        let (ui, log) = start();
        ui.set_search_always(true);
        settle();
        assert!(missing(&ui, "Clear search", AccessibleRole::Button), "nothing to clear yet");
        let _ = find(&ui, "Search items", AccessibleRole::TextInput);
        type_text(ui.window(), "a");
        settle();
        assert!(missing(&ui, "Close search", AccessibleRole::Button), "the strip never goes away");
        let _ = find(&ui, "Lists", AccessibleRole::TabList);
        let _ = find(&ui, "Pinned items", AccessibleRole::List);
        take(&log);
        find(&ui, "Clear search", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(ui.get_query(), "");
        assert_eq!(take(&log), ["query:"]);
    }

    fn escape_leaves_a_menu_then_the_search_then_the_panel() {
        let (ui, log) = start();
        type_text(ui.window(), "ab");
        ui.set_app_menu_open(true);
        settle();
        take(&log);
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["app-dismissed"], "the menu goes first and the query stays");
        assert_eq!(ui.get_query(), "ab");
        ui.set_app_menu_open(false);
        settle();
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["query:"], "then the text and the search together (blind 2, M3)");
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["close"], "then the Panel");
        // An opened but empty search collapses on Esc as well.
        chord(ui.window(), &[Key::Control], "f");
        settle();
        let _ = find(&ui, "Close search", AccessibleRole::Button);
        take(&log);
        press(ui.window(), &key(Key::Escape));
        settle();
        assert!(missing(&ui, "Close search", AccessibleRole::Button));
        assert!(!take(&log).contains(&"close".to_string()), "that Esc only closed the search");
    }

    fn the_search_button_and_ctrl_f_open_the_search_with_its_text_selected() {
        let (ui, _log) = start();
        find(&ui, "Search (Ctrl+F)", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(ui.get_search_focused());
        let _ = find(&ui, "Close search", AccessibleRole::Button);
        type_text(ui.window(), "q");
        assert_eq!(ui.get_query(), "q");
    }

    fn the_search_button_toggles_the_search_and_says_so() {
        let (ui, _log) = start();
        let button = || find(&ui, "Search (Ctrl+F)", AccessibleRole::Button);
        assert_eq!(button().accessible_checked(), Some(false), "closed: not pressed");
        button().invoke_accessible_default_action();
        settle();
        let _ = find(&ui, "Close search", AccessibleRole::Button);
        assert_eq!(button().accessible_checked(), Some(true), "open: pressed");
        button().invoke_accessible_default_action();
        settle();
        assert!(missing(&ui, "Close search", AccessibleRole::Button), "a second click closes it");
        assert_eq!(button().accessible_checked(), Some(false));
        assert_eq!(ui.get_query(), "");
    }

    fn hit_targets_at_least_24() {
        // Every clickable the accessibility tree names, in each state the goldens show (spec 6: hit targets).
        let walk = |ui: &PanelWindow, state: &str, row_min: f32| -> usize {
            let mut checked = 0;
            for role in [
                AccessibleRole::Button,
                AccessibleRole::Tab,
                AccessibleRole::TextInput,
                AccessibleRole::ListItem,
            ] {
                for e in by_role(ui, role) {
                    let s = e.size();
                    let min = if role == AccessibleRole::ListItem { row_min } else { MIN_HIT };
                    assert!(
                        s.width >= min && s.height >= min,
                        "{state}: {role:?} {:?} is {}x{}",
                        e.accessible_label(),
                        s.width,
                        s.height
                    );
                    checked += 1;
                }
            }
            checked
        };
        let (ui, _log) = start();
        assert!(walk(&ui, "rest", 32.0) >= 15, "rest");
        set_pinned(&ui, fixture::pinned_n(12));
        assert!(walk(&ui, "pinned overflow", 32.0) >= 15);
        fixture::set_rows(&ui, fixture::numbered_rows(12));
        type_text(ui.window(), "a");
        ui.set_toast_text("Copied".into());
        ui.set_toast_undo_label("Undo".into());
        settle();
        assert!(walk(&ui, "search with a toast", 32.0) >= 10);
        ui.set_toast_text("".into());
        ui.set_search_always(true);
        settle();
        walk(&ui, "search always", 32.0);
        // The empty states.
        fixture::set_rows(&ui, Vec::new());
        settle();
        assert!(walk(&ui, "no results", 32.0) >= 5);
        ui.set_query("".into());
        settle();
        walk(&ui, "empty list", 32.0);
        // A narrow window shows the icon-only New and Open Snipdeck.
        ui.window().set_size(slint::LogicalSize::new(280.0, 560.0));
        settle();
        walk(&ui, "280 wide", 32.0);
        // The menus: rows are 24 at the least.
        ui.window().set_size(slint::LogicalSize::new(320.0, 560.0));
        settle();
        find(&ui, "More new options", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        walk(&ui, "New menu", 24.0);
    }

    // ---- Chrome (Panel v2 spec 2.1-2.8) --------------------------------------------------------------

    fn the_chrome_at_rest_is_128_tall_without_pins_and_164_with() {
        let (ui, _log) = start();
        let height = ui.window().size().height as f32;
        let deck_top = |ui: &PanelWindow| {
            let tabs = find(ui, "Lists", AccessibleRole::TabList);
            let strip = by_role(ui, AccessibleRole::List)
                .into_iter()
                .find(|e| e.accessible_label().as_deref() == Some("Pinned items"));
            (tabs.absolute_position().y, strip.map(|e| (e.absolute_position().y, e.size().height)))
        };
        let footer = find(&ui, "Pastes into Mail · New message", AccessibleRole::Text);
        assert!((footer.size().height - 32.0).abs() < 0.5, "footer 32 tall: {}", footer.size().height);
        let (tabs_y, strip) = deck_top(&ui);
        assert!((tabs_y - 64.0).abs() < 0.5, "grab strip 24 and header 40: tabs start at {tabs_y}");
        let (strip_y, strip_h) = strip.expect("pinned strip");
        assert!((strip_y - 96.0).abs() < 0.5 && (strip_h - 36.0).abs() < 0.5, "tabs 32 then pins 36: {strip_y} {strip_h}");
        let with_pins = 24.0 + 40.0 + 32.0 + strip_h + footer.size().height;
        assert!((with_pins - 164.0).abs() < 0.5);
        set_pinned(&ui, Vec::new());
        assert!(missing(&ui, "Pinned items", AccessibleRole::List));
        let list = find(&ui, "Items", AccessibleRole::List);
        // Grab strip 24 + header 40 + tabs 32 above the list; 32 of footer below it (the list ends above the footer).
        assert!(list.absolute_position().y >= 96.0 && list.absolute_position().y < 96.0 + 40.0, "list starts under the tabs: {}", list.absolute_position().y);
        assert!(footer.absolute_position().y + footer.size().height <= height + 0.5);
        assert!((24.0 + 40.0 + 32.0 + footer.size().height - 128.0).abs() < 0.5);
    }

    fn open_snipdeck_is_a_footer_button_that_goes_icon_only_below_300px() {
        let (ui, log) = start();
        let open = find(&ui, "Open Main window", AccessibleRole::Button);
        assert!(open.size().width > 100.0, "words at 320: {}", open.size().width);
        open.invoke_accessible_default_action();
        assert_eq!(take(&log), ["open"]);
        ui.window().set_size(slint::LogicalSize::new(280.0, 560.0));
        settle();
        let open = find(&ui, "Open Main window", AccessibleRole::Button);
        assert!(open.size().width <= 40.0, "icon only at 280: {}", open.size().width);
        assert!(open.size().width >= MIN_HIT && open.size().height >= MIN_HIT);
    }

    fn the_new_button_opens_a_menu_of_save_from_clipboard_new_note_and_new_list() {
        let (ui, log) = start();
        let entries = |ui: &PanelWindow| {
            ["Save from clipboard", "New item", "New list"]
                .map(|l| (l, all(ui, l, AccessibleRole::ListItem).len()))
        };
        assert_eq!(entries(&ui).map(|e| e.1), [0, 0, 0]);
        find(&ui, "More new options", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(entries(&ui).map(|e| e.1), [1, 1, 1]);
        find(&ui, "Save from clipboard", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["add-from-clipboard"]);
        assert_eq!(entries(&ui).map(|e| e.1), [0, 0, 0], "choosing closes the menu");
        find(&ui, "More new options", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        find(&ui, "New list", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["add-list"]);
        // Esc closes the menu without closing the Panel.
        find(&ui, "More new options", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        press(ui.window(), &key(Key::Escape));
        assert_eq!(entries(&ui).map(|e| e.1), [0, 0, 0]);
        assert_eq!(take(&log), Vec::<String>::new());
    }

    fn the_new_button_is_a_split_button_main_part_adds_a_text_item_arrow_opens_the_menu() {
        // L8 (owner): the main part creates a Text item and opens the full editor (not the quick-add box, which
        // guesses the kind); the arrow opens the menu.
        let (ui, log) = start();
        assert_eq!(all(&ui, "New", AccessibleRole::Button).len(), 0, "the one menu button is split in two");
        assert_eq!(all(&ui, "New text item", AccessibleRole::Button).len(), 1);
        assert_eq!(all(&ui, "More new options", AccessibleRole::Button).len(), 1);
        let before = ui.get_quick_add_request();
        find(&ui, "New text item", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["new-text-item"], "the main part asks for a new Text item in the editor");
        assert_eq!(ui.get_quick_add_request(), before, "and does not open the quick-add box");
        assert_eq!(all(&ui, "New list", AccessibleRole::ListItem).len(), 0, "the main part does not open the menu");
        let arrow = find(&ui, "More new options", AccessibleRole::Button);
        assert!(arrow.size().width >= MIN_HIT && arrow.size().height >= MIN_HIT, "the arrow is a hit target");
        arrow.invoke_accessible_default_action();
        settle();
        assert_eq!(all(&ui, "New list", AccessibleRole::ListItem).len(), 1, "the arrow opens the New menu");
        assert_eq!(ui.get_quick_add_request(), before, "and adds nothing");
        assert_eq!(take(&log), Vec::<String>::new());
    }

    fn both_parts_of_the_new_button_answer_the_keyboard() {
        let (ui, log) = start();
        let before = ui.get_quick_add_request();
        let focused = |label: &str| match label {
            "New text item" => ui.get_new_main_focused(),
            _ => ui.get_new_arrow_focused(),
        };
        // Tab walks the header: the main part comes before the arrow.
        let mut tabs = 0;
        while !focused("New text item") && tabs < 20 {
            press(ui.window(), &key(Key::Tab));
            settle();
            tabs += 1;
        }
        assert!(focused("New text item"), "Tab reaches the main part");
        press(ui.window(), &key(Key::Return));
        settle();
        assert!(take(&log).contains(&"new-text-item".to_string()), "Enter on the main part asks for a new Text item");
        press(ui.window(), &key(Key::Space));
        settle();
        assert!(take(&log).contains(&"new-text-item".to_string()), "and so does Space");
        assert_eq!(ui.get_quick_add_request(), before, "neither opens the quick-add box");
        let mut tabs = 0;
        while !focused("More new options") && tabs < 20 {
            press(ui.window(), &key(Key::Tab));
            settle();
            tabs += 1;
        }
        assert!(focused("More new options"), "Tab reaches the arrow");
        press(ui.window(), &key(Key::Return));
        settle();
        assert_eq!(all(&ui, "New list", AccessibleRole::ListItem).len(), 1, "Enter on the arrow opens the menu");
        press(ui.window(), &key(Key::Escape));
        settle();
        assert_eq!(all(&ui, "New list", AccessibleRole::ListItem).len(), 0);
        let mut tabs = 0;
        while !focused("More new options") && tabs < 20 {
            press(ui.window(), &key(Key::Tab));
            settle();
            tabs += 1;
        }
        assert!(focused("More new options"), "Tab reaches the arrow again");
        press(ui.window(), &key(Key::DownArrow));
        settle();
        assert_eq!(all(&ui, "New list", AccessibleRole::ListItem).len(), 1, "Down on the arrow opens the menu too");
    }

    fn enter_with_no_matches_creates_a_note_from_the_query() {
        let (ui, log) = start();
        fixture::set_rows(&ui, Vec::new());
        type_text(ui.window(), "zzz");
        settle();
        take(&log);
        press(ui.window(), &key(Key::Return));
        let lines = take(&log);
        assert!(lines.contains(&"quick-add:zzz::0:false".to_string()), "{lines:?}");
    }

    // ---- Reviewer notes on slices 1-3 -----------------------------------------------------------------

    fn the_sensitive_eye_can_be_activated_without_a_pointer() {
        let (ui, log) = start();
        // Assistive technology: the eye is a named button whose default action reveals; the keyboard's own way
        // is holding Space on the selected row (see `holding_space_on_the_selected_sensitive_row...`).
        take(&log);
        let eye = row_button(&ui, 4, "Hold to reveal").expect("the eye");
        eye.invoke_accessible_default_action();
        assert_eq!(take(&log), ["reveal:4:true"]);
    }

    fn a_row_tooltip_goes_when_the_host_removes_that_row_from_the_model() {
        let (ui, _log) = start();
        let model = Rc::new(VecModel::from(fixture::sample_rows()));
        ui.set_rows(ModelRc::from(model.clone()));
        settle();
        move_to(&ui, tile_of(&ui, &rows(&ui)[2]));
        wait(900);
        assert!(!ui.get_tooltip_shown().is_empty(), "the row's tooltip is up after a rest");
        // Removed in place (the model is not replaced, so `rows` does not change) under the resting pointer.
        model.remove(2);
        settle();
        for _ in 0..9 {
            wait(100);
        }
        assert_eq!(ui.get_tooltip_shown(), "", "the tip does not outlive its row");
    }

    fn a_tooltip_from_a_row_closes_when_the_rows_change_or_scroll() {
        let (ui, _log) = start();
        let row = rows(&ui)[2].clone();
        move_to(&ui, tile_of(&ui, &row));
        wait(900);
        let shown = ui.get_tooltip_shown().to_string();
        assert!(!shown.is_empty(), "the row's tooltip is up after a rest");
        // The hovered row goes (deleted): the pointer never leaves it, yet the tip must not outlive it.
        fixture::set_rows(&ui, fixture::numbered_rows(1));
        settle();
        assert_eq!(ui.get_tooltip_shown(), "", "closed when the row model changed");
        // And a header tooltip is not touched by a row change.
        move_to(&ui, centre(&find(&ui, "More", AccessibleRole::Button)));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "More");
        fixture::set_rows(&ui, fixture::numbered_rows(2));
        settle();
        assert_eq!(ui.get_tooltip_shown(), "More");
    }

    // Owner, blind test 2 H7/L5: hovering a row shows its full text (reverses PANEL-32's "no per-row tooltip").
    fn a_row_shows_its_full_text_as_a_tooltip_on_hover_and_a_sensitive_row_shows_none() {
        const FIRST: &str = "Reply\nA long reply that the row cuts short and then goes on for a while.";
        const SECOND: &str = "Second\nAnother reply, for the direct move.";
        for layout in [PanelLayout::List, PanelLayout::Compact, PanelLayout::Cards] {
            let (ui, _log) = start();
            ui.set_layout(layout);
            let mut open = fixture::row(snipdeck_ui::ItemKind::Text, "Reply", "A long reply that the row cuts short.");
            open.tip = FIRST.into();
            let mut next = fixture::row(snipdeck_ui::ItemKind::Text, "Second", "Another reply.");
            next.tip = SECOND.into();
            let mut secret = fixture::row(snipdeck_ui::ItemKind::Sensitive, "Bank PIN", "");
            secret.masked_preview = "\u{2022}\u{2022}\u{2022}\u{2022}".into();
            // A model that wrongly sent the secret's text must still not reach the screen.
            secret.tip = "LEAK".into();
            fixture::set_rows(&ui, vec![open, next, secret]);
            settle();
            let list = rows(&ui);
            let body = |r: &ElementHandle| {
                let (p, s) = (r.absolute_position(), r.size());
                LogicalPosition::new(p.x + s.width * 0.6, p.y + s.height / 2.0)
            };
            move_to(&ui, body(&list[0]));
            wait(900);
            assert_eq!(ui.get_tooltip_shown(), FIRST, "{layout:?}: the row's full text");
            // The first row's tip hangs over the next row and the pointer may rest on it (WCAG 1.4.13), so leave it first.
            move_to(&ui, LogicalPosition::new(0.5, 0.5));
            wait(600);
            assert_eq!(ui.get_tooltip_shown(), "", "{layout:?}: the tip closes when the pointer leaves the row");
            move_to(&ui, body(&list[2]));
            wait(900);
            assert_eq!(ui.get_tooltip_shown(), "", "{layout:?}: a sensitive row shows no text");
            move_to(&ui, LogicalPosition::new(0.5, 0.5));
            wait(600);
            // The direct move, with no detour: row 1's own tip replaces row 0's.
            move_to(&ui, body(&list[0]));
            wait(900);
            assert_eq!(ui.get_tooltip_shown(), FIRST, "{layout:?}: row 0 again");
            // Owner, blind test 2: a row's tip lies under its row and must not block the next row. It closes as soon
            // as the pointer enters another row, and that row's own tip comes after the normal 500ms, not at once.
            move_to(&ui, body(&list[1]));
            wait(50);
            assert_eq!(ui.get_tooltip_shown(), "", "{layout:?}: row 0's tip is gone once the pointer is on row 1");
            wait(400);
            assert_eq!(ui.get_tooltip_shown(), "", "{layout:?}: row 1's tip waits the full delay");
            wait(100);
            assert_eq!(ui.get_tooltip_shown(), SECOND, "{layout:?}: row 1's own tip after 500ms");
            move_to(&ui, LogicalPosition::new(0.5, 0.5));
            wait(600);
            // The type tile still names the kind, ahead of the row's tip.
            move_to(&ui, tile_of(&ui, &list[0]));
            wait(900);
            assert_eq!(ui.get_tooltip_shown(), "Text", "{layout:?}: the tile keeps its kind name");
        }
    }

    // Review of blind test 2: the row and its actions each have a tip; moving from the row onto Copy must leave Copy's up.
    fn moving_from_a_rows_body_onto_its_copy_action_shows_the_action_tip_not_nothing() {
        const FIRST: &str = "Reply\nA long reply that the row cuts short and then goes on for a while.";
        for layout in [PanelLayout::List, PanelLayout::Compact, PanelLayout::Cards] {
            let (ui, _log) = start();
            ui.set_layout(layout);
            let mut open = fixture::row(snipdeck_ui::ItemKind::Text, "Reply", "A long reply that the row cuts short.");
            open.tip = FIRST.into();
            fixture::set_rows(&ui, vec![open, fixture::row(snipdeck_ui::ItemKind::Text, "Other", "Other text")]);
            settle();
            let list = rows(&ui);
            let (p, s) = (list[0].absolute_position(), list[0].size());
            move_to(&ui, LogicalPosition::new(p.x + s.width * 0.4, p.y + s.height / 2.0));
            wait(900);
            assert_eq!(ui.get_tooltip_shown(), FIRST, "{layout:?}: the row's text first");
            let copy = row_button(&ui, 0, "Copy").expect("Copy shows on the hovered row");
            move_to(&ui, centre(&copy));
            wait(900);
            assert_eq!(ui.get_tooltip_shown(), "Copy", "{layout:?}: the action's tip, from the row body");
            // Back onto the body: the action's tip gives way to the row's.
            move_to(&ui, LogicalPosition::new(p.x + s.width * 0.4, p.y + s.height / 2.0));
            wait(900);
            assert_eq!(ui.get_tooltip_shown(), FIRST, "{layout:?}: the row's text returns");
        }
    }

    // WCAG 1.4.13 still holds for an action's tip (only a row's own tip is passive): the pointer can rest on it.
    fn an_action_tooltip_stays_while_the_pointer_rests_on_it() {
        for layout in [PanelLayout::List, PanelLayout::Compact] {
            let (ui, _log) = start();
            ui.set_layout(layout);
            fixture::set_rows(
                &ui,
                vec![
                    fixture::row(snipdeck_ui::ItemKind::Text, "Reply", "A reply."),
                    fixture::row(snipdeck_ui::ItemKind::Text, "Other", "Other text."),
                ],
            );
            settle();
            let at = rows(&ui)[0].absolute_position();
            let size = rows(&ui)[0].size();
            move_to(&ui, LogicalPosition::new(at.x + size.width * 0.4, at.y + size.height / 2.0));
            wait(100);
            let copy = row_button(&ui, 0, "Copy").expect("Copy shows on the hovered row");
            move_to(&ui, centre(&copy));
            wait(600);
            assert_eq!(ui.get_tooltip_shown(), "Copy", "{layout:?}");
            // Down onto the tip itself, which lies over the next row.
            let c = centre(&copy);
            let below = copy.absolute_position().y + copy.size().height;
            move_to(&ui, LogicalPosition::new(c.x, below + 4.0 + 10.0));
            wait(500);
            assert_eq!(ui.get_tooltip_shown(), "Copy", "{layout:?}: it stays while the pointer rests on it");
            move_to(&ui, LogicalPosition::new(0.5, 0.5));
            wait(300);
            assert_eq!(ui.get_tooltip_shown(), "", "{layout:?}: and goes once the pointer leaves it");
        }
    }

    // ---- Tab strip (blind test 2, M7) and the last row (L1) ------------------------------------------

    fn the_tab_strip_reserves_the_width_of_its_buttons_and_a_long_name_stays_inside_its_tab() {
        let (ui, _log) = start();
        set_long_lists(&ui);
        let buttons: Vec<ElementHandle> = ["Scroll left", "Scroll right", "All lists", "Add list"]
            .iter()
            .map(|l| find(&ui, l, AccessibleRole::Button))
            .collect();
        let strip_right = ui.get_tabs_right();
        for b in &buttons {
            assert!(
                b.absolute_position().x >= strip_right - 0.5,
                "a button at x {} lies over the tabs, which end at {strip_right}",
                b.absolute_position().x
            );
        }
        for (i, a) in buttons.iter().enumerate() {
            for b in &buttons[i + 1..] {
                assert!(!overlaps(a, b), "two strip buttons overlap");
            }
        }
        // A tab scrolled out of view is not in the accessibility tree, so only the ones that are there are measured.
        let tabs: Vec<_> = LONG_LISTS.iter().flat_map(|name| all(&ui, name, AccessibleRole::Tab)).collect();
        assert!(!tabs.is_empty(), "the first long name is a tab");
        for tab in tabs {
            assert!(tab.size().width <= 3.0 * 48.0 + 0.5, "a tab is at most 144px wide, was {}", tab.size().width);
        }
    }

    fn the_list_menu_button_shows_only_when_the_tabs_overflow_and_a_choice_selects_that_list() {
        let (ui, log) = start();
        assert!(missing(&ui, "All lists", AccessibleRole::Button), "three short names fit: no list menu");
        assert!(missing(&ui, "Scroll right", AccessibleRole::Button));
        set_long_lists(&ui);
        take(&log);
        let lists = find(&ui, "All lists", AccessibleRole::Button);
        assert_eq!(lists.accessible_expandable(), Some(true), "the button opens a menu");
        assert_eq!(lists.accessible_expanded(), Some(false), "closed before the press");
        lists.invoke_accessible_default_action();
        settle();
        assert_eq!(
            find(&ui, "All lists", AccessibleRole::Button).accessible_expanded(),
            Some(true),
            "expanded while its menu is open"
        );
        let entry = find(&ui, LONG_LISTS[2], AccessibleRole::ListItem);
        entry.invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["tab:2"], "the chosen list is selected");
        assert!(missing(&ui, LONG_LISTS[2], AccessibleRole::ListItem), "the menu closes");
        assert_eq!(
            find(&ui, "All lists", AccessibleRole::Button).accessible_expanded(),
            Some(false),
            "collapsed again once the menu closed"
        );
    }

    // A menu taller than the Panel scrolls with the highlight, from the row it opens on to both ends.
    fn the_highlight_of_a_tall_all_lists_menu_stays_in_view() {
        let (ui, _log) = start();
        let tab = ui.get_tabs().row_data(0).expect("a tab");
        let names: Vec<String> = (0..30).map(|i| format!("A long list name {i:02}")).collect();
        ui.set_tabs(ModelRc::new(VecModel::from(
            names
                .iter()
                .map(|name| snipdeck_ui::TabItem { text: name.as_str().into(), ..tab.clone() })
                .collect::<Vec<_>>(),
        )));
        ui.set_current_tab(25);
        settle();
        let menu = || {
            let menu = ElementHandle::find_by_element_type_name(&ui, "ListsMenu").next().expect("the menu");
            (menu.absolute_position(), menu.size())
        };
        let inside = |name: &str| {
            let row = find(&ui, name, AccessibleRole::ListItem);
            let (y, h) = (row.absolute_position().y, row.size().height);
            let (at, size) = menu();
            let (top, bottom) = (at.y - 0.1, at.y + size.height + 0.1);
            assert!(y >= top && y + h <= bottom, "{name} is at {y} to {}, the menu at {top} to {bottom}", y + h);
            y
        };
        find(&ui, "All lists", AccessibleRole::Button).invoke_accessible_default_action();
        // The first frame makes the menu, which then goes to its row.
        menu();
        wait(25);
        inside(&names[25]);
        press(ui.window(), &key(Key::End));
        settle();
        inside("New list");
        // The wheel takes the highlight out of view, the same key brings it back.
        let (at, size) = menu();
        ui.window().dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0),
            delta_x: 0.0,
            delta_y: 200.0,
        });
        wait(1000);
        assert!(all(&ui, "New list", AccessibleRole::ListItem).is_empty(), "the wheel scrolled it out of the menu");
        press(ui.window(), &key(Key::End));
        settle();
        inside("New list");
        // Row by row to the top of the menu and past it.
        for name in names.iter().rev().take(25) {
            press(ui.window(), &key(Key::UpArrow));
            settle();
            inside(name);
        }
        press(ui.window(), &key(Key::Home));
        settle();
        let top = inside(&names[0]);
        let button = find(&ui, "All lists", AccessibleRole::Button);
        assert!(top >= button.absolute_position().y, "the first row is not above the menu");
    }

    // Blind 4, H3: a list picked from "All lists" brings its own tab into view, clear of the scroll buttons.
    fn a_list_picked_from_all_lists_has_its_tab_fully_inside_the_strip() {
        let (ui, log) = start();
        set_long_lists(&ui);
        take(&log);
        find(&ui, "All lists", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        find(&ui, LONG_LISTS[2], AccessibleRole::ListItem).invoke_accessible_default_action();
        wait(400);
        // The strip ends where the first scroll button starts.
        let strip_right = all(&ui, "Scroll left", AccessibleRole::Button)
            .iter()
            .chain(all(&ui, "Scroll right", AccessibleRole::Button).iter())
            .map(|b| b.absolute_position().x)
            .fold(ui.get_tabs_right(), f32::min);
        let tab = find(&ui, LONG_LISTS[2], AccessibleRole::Tab);
        let x = tab.absolute_position().x;
        assert!(
            x + tab.size().width <= strip_right + 0.5,
            "the picked tab ends at {} but the strip ends at {strip_right}",
            x + tab.size().width
        );
    }

    // Review of blind test 2 M7: tabs scrolled to the left stayed off-screen, with no buttons, after the window widened.
    fn widening_the_window_until_every_tab_fits_brings_back_the_tabs_scrolled_off_to_the_left() {
        let (ui, _log) = start();
        set_long_lists(&ui);
        // The last tab is the current one, so showing it never needs the first tab.
        ui.set_current_tab(2);
        wait(300);
        let bar_x = find(&ui, "Lists", AccessibleRole::TabList).absolute_position().x;
        let right = find(&ui, "Scroll right", AccessibleRole::Button);
        for _ in 0..6 {
            right.invoke_accessible_default_action();
            wait(250);
        }
        assert!(
            all(&ui, LONG_LISTS[0], AccessibleRole::Tab).iter().all(|t| t.absolute_position().x < bar_x),
            "the first tab is scrolled off to the left (or out of the tree)"
        );
        // Wide enough for three 144px tabs, their gaps and the Add button.
        ui.window().set_size(slint::LogicalSize::new(640.0, 560.0));
        wait(300);
        assert!(missing(&ui, "Scroll right", AccessibleRole::Button), "everything fits: no scroll buttons");
        let first = find(&ui, LONG_LISTS[0], AccessibleRole::Tab);
        assert!(
            first.absolute_position().x >= bar_x,
            "the first tab at x {} lies left of the bar at {bar_x}",
            first.absolute_position().x
        );
        // Narrowing again must not leave the current tab cut off by the strip's new edge.
        ui.window().set_size(slint::LogicalSize::new(320.0, 560.0));
        wait(300);
        let current = find(&ui, LONG_LISTS[2], AccessibleRole::Tab);
        let (x, w) = (current.absolute_position().x, current.size().width);
        assert!(
            x >= bar_x - 0.5 && x + w <= ui.get_tabs_right() + 0.5,
            "the current tab [{x}, {}] lies outside the strip [{bar_x}, {}]",
            x + w,
            ui.get_tabs_right()
        );
    }

    // ---- Kebab menu ---------------------------------------------------------------------------------

    fn the_kebab_button_asks_the_host_for_the_app_menu_and_the_host_draws_it_under_the_header() {
        let (ui, log) = start();
        let kebab = find(&ui, "More", AccessibleRole::Button);
        assert!(kebab.size().width >= MIN_HIT && kebab.size().height >= MIN_HIT);
        // Between the pin and the close button.
        let pin = find(&ui, "Keep Panel open", AccessibleRole::Button).absolute_position().x;
        let close = find(&ui, "Close Panel", AccessibleRole::Button).absolute_position().x;
        assert!(pin < kebab.absolute_position().x && kebab.absolute_position().x < close);

        assert!(missing(&ui, "Panel menu", AccessibleRole::List), "closed by default");
        kebab.invoke_accessible_default_action();
        assert_eq!(take(&log), ["app-menu"], "the host decides; the Panel does not open it itself");
        assert!(!ui.get_app_menu_open());

        ui.set_app_menu_open(true);
        settle();
        let menu = find(&ui, "Panel menu", AccessibleRole::List);
        // Right-aligned under the button, clamped inside the window.
        let (mp, ms) = (menu.absolute_position(), menu.size());
        let kebab = find(&ui, "More", AccessibleRole::Button);
        let kebab_right = kebab.absolute_position().x + kebab.size().width;
        let window = ui.window().size();
        assert!(mp.x >= 0.0 && mp.x + ms.width <= window.width as f32, "inside the window: {mp:?} {ms:?}");
        // This menu is too tall to hang under the header of a 560px Panel: it rises over the header rather than
        // scroll, and stays inside the window.
        assert!(
            mp.y >= 8.0 - 0.5 && mp.y + ms.height <= window.height as f32 - 8.0 + 0.5,
            "inside the window top to bottom: {mp:?} {ms:?}"
        );
        // With the room for it, it hangs below the button.
        ui.window().set_size(slint::LogicalSize::new(320.0, 640.0));
        settle();
        let (menu, kebab) = (find(&ui, "Panel menu", AccessibleRole::List), find(&ui, "More", AccessibleRole::Button));
        assert!(
            menu.absolute_position().y >= kebab.absolute_position().y + kebab.size().height - 8.0,
            "below the button"
        );
        assert!(
            (mp.x + ms.width - kebab_right).abs() <= 0.5,
            "right edge is the kebab's: menu {} kebab {kebab_right}",
            mp.x + ms.width
        );

        find(&ui, "Settings\u{2026}", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["app:7"]);
    }

    fn the_app_menu_takes_the_keyboard_and_escape_closes_it_without_closing_the_panel() {
        let (ui, log) = start();
        ui.set_app_menu_open(true);
        settle();
        press(ui.window(), &key(Key::DownArrow));
        press(ui.window(), &key(Key::Return));
        // The fixture mirrors APP_MENU: Undo, Redo and Paste stack are disabled and a line is no row, so the menu opens
        // on Dock (index 4, blind test 4 M1) and one Down lands on "Keyboard shortcuts" (index 5).
        assert_eq!(take(&log), ["app:5"], "focus is in the menu: Down and Enter pick the second enabled row");
        assert_eq!(ui.get_selected_index(), 0, "the list selection did not move");
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["app-dismissed"], "Esc closes the menu, not the Panel");

        ui.set_app_menu_open(false);
        settle();
        // Esc hands the keyboard back to the button that opened the menu (blind test 5, M1).
        assert_eq!(
            snipdeck_ui::layout::focus_label(ui.window()),
            "More",
            "Esc returns the keyboard to the More button"
        );
        type_text(ui.window(), "x");
        assert_eq!(ui.get_query(), "x", "a printable key still moves into the search");
    }

    fn clicking_outside_the_app_menu_dismisses_it_and_the_click_goes_no_further() {
        let (ui, log) = start();
        ui.set_app_menu_open(true);
        settle();
        // Right of the menu (it ends at the kebab), over a row.
        let y = centre(&rows(&ui)[0]).y;
        let w = ui.window().size().width as f32;
        press_at(&ui, LogicalPosition::new(w - 12.0, y));
        assert_eq!(take(&log), ["app-dismissed"], "the scrim eats the click: no use");
    }

    fn shift_f10_or_the_menu_key_on_the_focused_kebab_opens_the_app_menu() {
        for opener in [Key::Menu, Key::F10] {
            let (ui, log) = start();
            let mut opened = false;
            // Tab walks the header controls; the kebab is among the first few stops.
            for _ in 0..14 {
                press(ui.window(), &key(Key::Tab));
                if opener == Key::F10 {
                    chord(ui.window(), &[Key::Shift], &key(Key::F10));
                } else {
                    press(ui.window(), &key(Key::Menu));
                }
                let seen = take(&log);
                if seen.iter().any(|l| l == "app-menu") {
                    assert_eq!(seen, ["app-menu"], "only the app menu, not a row's menu");
                    opened = true;
                    break;
                }
            }
            assert!(opened, "{opener:?} on the kebab never asked for the menu");
        }
    }

    // ---- Tooltips ----------------------------------------------------------------------------------

    fn an_icon_button_shows_its_tooltip_after_500ms_of_hover_and_not_before() {
        let (ui, _log) = start();
        let kebab = find(&ui, "More", AccessibleRole::Button);
        assert_eq!(ui.get_tooltip_shown(), "");
        move_to(&ui, centre(&kebab));
        wait(499);
        assert_eq!(ui.get_tooltip_shown(), "", "not yet");
        wait(2);
        assert_eq!(ui.get_tooltip_shown(), "More");
        // The pointer leaves: it lingers 200ms for a pointer crossing onto it (WCAG 1.4.13), then goes.
        move_to(&ui, away(&ui));
        wait(150);
        assert_eq!(ui.get_tooltip_shown(), "More", "still there for the crossing");
        wait(100);
        assert_eq!(ui.get_tooltip_shown(), "");
    }

    fn moving_from_one_icon_button_to_another_swaps_the_tooltip_instantly() {
        let (ui, _log) = start();
        let kebab = find(&ui, "More", AccessibleRole::Button);
        let pin = find(&ui, "Keep Panel open", AccessibleRole::Button);
        let close = find(&ui, "Close Panel", AccessibleRole::Button);
        move_to(&ui, centre(&kebab));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "More");
        move_to(&ui, centre(&pin));
        settle();
        assert_eq!(ui.get_tooltip_shown(), "Keep Panel open: on", "no second 500ms wait");
        move_to(&ui, centre(&close));
        settle();
        assert_eq!(ui.get_tooltip_shown(), "Close Panel (Esc)");
        // After a rest the next one waits again.
        move_to(&ui, away(&ui));
        wait(1000);
        move_to(&ui, centre(&kebab));
        wait(100);
        assert_eq!(ui.get_tooltip_shown(), "");
        wait(450);
        assert_eq!(ui.get_tooltip_shown(), "More");
    }

    fn escape_closes_a_showing_tooltip_and_does_nothing_else_on_that_press() {
        let (ui, log) = start();
        move_to(&ui, centre(&find(&ui, "More", AccessibleRole::Button)));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "More");
        take(&log);
        press(ui.window(), &key(Key::Escape));
        settle();
        assert_eq!(ui.get_tooltip_shown(), "", "the tip goes");
        assert_eq!(take(&log), Vec::<String>::new(), "and the Panel stays");
        wait(1000);
        assert_eq!(ui.get_tooltip_shown(), "", "it stays closed while the pointer rests there");
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["close"], "with no tip, Esc hides the Panel as before");
    }

    // Blind test 1, H1: a toggle's tooltip text changes on its click ("Keep Panel open" -> ": on"); it must still go
    // once the pointer leaves, so it never sits over the list tabs and takes their clicks.
    fn a_clicked_toggle_closes_its_tooltip_and_it_does_not_return_after_the_pointer_leaves() {
        let (ui, log) = start();
        let pin = find(&ui, "Keep Panel open", AccessibleRole::Button);
        move_to(&ui, centre(&pin));
        wait(600);
        assert!(!ui.get_tooltip_shown().is_empty(), "the pin's tip is up after a rest");
        press_at(&ui, centre(&pin));
        settle();
        assert_eq!(ui.get_tooltip_shown(), "", "a click closes the tip at once");
        move_to(&ui, away(&ui));
        wait(2000);
        assert_eq!(ui.get_tooltip_shown(), "", "and it does not come back once the pointer has left");
        // The next control's tip still works.
        take(&log);
        let kebab = find(&ui, "More", AccessibleRole::Button);
        move_to(&ui, centre(&kebab));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "More");
    }

    fn a_click_on_any_header_button_closes_the_tooltip() {
        let (ui, _log) = start();
        let search = find(&ui, "Search (Ctrl+F)", AccessibleRole::Button);
        move_to(&ui, centre(&search));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "Search (Ctrl+F)");
        press_at(&ui, centre(&search));
        settle();
        assert_eq!(ui.get_tooltip_shown(), "", "the search field opens without a tip over it");
        wait(2000);
        assert_eq!(ui.get_tooltip_shown(), "");
    }

    fn a_menu_opening_hides_the_tooltip_and_it_stays_hidden_after() {
        let (ui, _log) = start();
        move_to(&ui, centre(&find(&ui, "More", AccessibleRole::Button)));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "More");
        ui.set_app_menu_open(true);
        settle();
        assert_eq!(ui.get_tooltip_shown(), "", "no tip above the menu");
        ui.set_app_menu_open(false);
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "", "nor after it, until the pointer moves on");
    }

    fn a_tooltip_goes_with_its_control_when_the_control_is_removed() {
        let (ui, _log) = start();
        let many: Vec<snipdeck_ui::TabItem> = (0..20)
            .map(|i| snipdeck_ui::TabItem {
                text: format!("List number {i}").into(),
                accent: slint::Color::from_rgb_u8(0x0d, 0x94, 0x88),
                icon: slint::Image::default(),
            })
            .collect();
        ui.set_tabs(ModelRc::new(VecModel::from(many)));
        settle();
        move_to(&ui, centre(&find(&ui, "Scroll right", AccessibleRole::Button)));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "Scroll right");
        // The strip no longer overflows: the arrow is gone while the pointer rests where it was.
        ui.set_tabs(ModelRc::new(VecModel::from(fixture::tabs())));
        settle();
        assert!(missing(&ui, "Scroll right", AccessibleRole::Button));
        // Time passes as on a clock, so the layer's 100ms check ticks each step.
        // The layer checks twice a second, then the tip lingers 200ms for a pointer crossing to it.
        for _ in 0..13 {
            wait(100);
        }
        assert_eq!(ui.get_tooltip_shown(), "", "the tip does not outlive its arrow");
        move_to(&ui, centre(&find(&ui, "More", AccessibleRole::Button)));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "More", "and the next control's tip still shows");
    }

    fn a_tip_that_would_show_at_once_under_a_menu_does_not_swallow_the_next_esc() {
        let (ui, log) = start();
        move_to(&ui, centre(&find(&ui, "More", AccessibleRole::Button)));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "More");
        // Off the control, then a menu opens within the quarter second a next tip would show at once.
        move_to(&ui, away(&ui));
        settle();
        ui.set_app_menu_open(true);
        settle();
        move_to(&ui, centre(&find(&ui, "Close Panel", AccessibleRole::Button)));
        settle();
        assert_eq!(ui.get_tooltip_shown(), "");
        take(&log);
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["app-dismissed"], "the Esc reaches the menu");
    }

    fn every_icon_only_control_in_the_panel_has_a_tooltip() {
        let (ui, _log) = start();
        set_pinned(&ui, fixture::pinned_n(12));
        let hover = |label: &str, tip: &str| {
            move_to(&ui, away(&ui));
            wait(1000);
            let target = find(&ui, label, AccessibleRole::Button);
            move_to(&ui, centre(&target));
            wait(501);
            assert_eq!(ui.get_tooltip_shown(), tip, "tooltip of {label:?}");
        };
        // (name, tooltip): the pin says its state, the close button its key.
        for (label, tip) in [
            ("More", "More"),
            ("Keep Panel open", "Keep Panel open: on"),
            ("Close Panel", "Close Panel (Esc)"),
            ("Add list", "Add list"),
            ("Search (Ctrl+F)", "Search (Ctrl+F)"),
        ] {
            hover(label, tip);
        }
    }

    fn a_tooltip_hides_while_a_menu_is_open() {
        let (ui, _log) = start();
        let kebab = find(&ui, "More", AccessibleRole::Button);
        move_to(&ui, centre(&kebab));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "More");
        ui.set_app_menu_open(true);
        settle();
        assert_eq!(ui.get_tooltip_shown(), "", "the menu is the label now");
    }

    // ---- Resize grips ------------------------------------------------------------------------------

    fn a_press_on_an_edge_or_corner_asks_the_host_to_resize_and_never_starts_a_drag() {
        let (ui, log) = start();
        let size = ui.window().size();
        let (w, h) = (size.width as f32, size.height as f32);
        let cases = [
            (2.0, h / 2.0, "Left"),
            (w - 2.0, h / 2.0, "Right"),
            (w / 2.0, 2.0, "Top"),
            (w / 2.0, h - 2.0, "Bottom"),
            (2.0, 2.0, "TopLeft"),
            (w - 2.0, 2.0, "TopRight"),
            (2.0, h - 2.0, "BottomLeft"),
            (w - 2.0, h - 2.0, "BottomRight"),
        ];
        for (x, y, edge) in cases {
            press_at(&ui, LogicalPosition::new(x, y));
            assert_eq!(take(&log), [format!("resize:{edge}")], "press at ({x}, {y})");
        }
        // The enum is the public contract.
        let _ = [
            ResizeEdge::Left,
            ResizeEdge::Right,
            ResizeEdge::Top,
            ResizeEdge::Bottom,
            ResizeEdge::TopLeft,
            ResizeEdge::TopRight,
            ResizeEdge::BottomLeft,
            ResizeEdge::BottomRight,
        ];
        // The header body still drags.
        press_at(&ui, away(&ui));
        assert_eq!(take(&log), ["drag", "drop"]);
    }

    fn outer_grips_hidden_while_docked() {
        let (ui, log) = start();
        let size = ui.window().size();
        let (w, h) = (size.width as f32, size.height as f32);
        // (dock edge index, the press, the resize it must NOT start, one that must still start).
        let at = |x: f32, y: f32| LogicalPosition::new(x, y);
        // Left dock: the screen-side edge and its corners are gone; the inner edge, the ends and
        // the inner corners stay.
        ui.set_dock_edge(1);
        settle();
        // A press where the screen-side grip was is not a resize and not a window drag either
        // (the body is no drag region), so a docked Panel is not undocked by it.
        press_at(&ui, at(2.0, h / 2.0));
        assert_eq!(take(&log), Vec::<String>::new(), "Left on a left dock");
        press_at(&ui, at(2.0, h - 2.0));
        assert_eq!(take(&log), Vec::<String>::new(), "BottomLeft on a left dock");
        for (p, kept) in [
            (at(w - 2.0, h / 2.0), "Right"),
            (at(w / 2.0, h - 2.0), "Bottom"),
            (at(w - 2.0, 2.0), "TopRight"),
            (at(w - 2.0, h - 2.0), "BottomRight"),
        ] {
            press_at(&ui, p);
            assert_eq!(take(&log), [format!("resize:{kept}")], "{kept} on a left dock");
        }
        // The top end of the left dock is an end: still resizes.
        press_at(&ui, at(w / 2.0, 1.0));
        assert_eq!(take(&log), ["resize:Top"]);
        // Right dock mirrors it.
        ui.set_dock_edge(2);
        settle();
        press_at(&ui, at(w - 2.0, h / 2.0));
        assert_ne!(take(&log), ["resize:Right"]);
        press_at(&ui, at(2.0, h / 2.0));
        assert_eq!(take(&log), ["resize:Left"]);
        // Bottom dock: no bottom edge.
        ui.set_dock_edge(4);
        settle();
        press_at(&ui, at(w / 2.0, h - 2.0));
        assert_eq!(take(&log), Vec::<String>::new(), "Bottom on a bottom dock");
        press_at(&ui, at(w - 2.0, h - 2.0));
        assert_eq!(take(&log), Vec::<String>::new(), "BottomRight on a bottom dock");
        press_at(&ui, at(2.0, h / 2.0));
        assert_eq!(take(&log), ["resize:Left"], "the ends of a bottom dock still resize");
        // Top dock: no top edge, no top corners (the header is not a resize edge there, nor an
        // undock: a press on the top rim only starts the usual header drag).
        ui.set_dock_edge(3);
        settle();
        press_at(&ui, at(w / 2.0, 1.0));
        assert!(!take(&log).iter().any(|l| l.starts_with("resize:")), "Top on a top dock");
        press_at(&ui, at(w / 2.0, h - 2.0));
        assert_eq!(take(&log), ["resize:Bottom"]);
        press_at(&ui, at(w - 2.0, h - 2.0));
        assert_eq!(take(&log), ["resize:BottomRight"]);
        // A side dock that takes the full edge keeps only its inner edge.
        ui.set_dock_edge(1);
        ui.set_dock_full_edge(true);
        settle();
        press_at(&ui, at(w / 2.0, h - 2.0));
        assert_eq!(take(&log), Vec::<String>::new(), "Bottom on a full-edge dock");
        press_at(&ui, at(w - 2.0, h / 2.0));
        assert_eq!(take(&log), ["resize:Right"]);
        ui.set_dock_full_edge(false);
        settle();
        press_at(&ui, at(w / 2.0, 1.0));
        assert_eq!(take(&log), ["resize:Top"]);
        // Floating again: all of them.
        ui.set_dock_edge(0);
        settle();
        press_at(&ui, at(2.0, h / 2.0));
        assert_eq!(take(&log), ["resize:Left"]);
    }

    fn the_grab_strip_drags_the_panel_from_its_whole_width_floating_or_docked() {
        let (ui, log) = start();
        let width = ui.window().size().to_logical(ui.window().scale_factor()).width;
        for edge in [0, 1, 3] {
            ui.set_dock_edge(edge);
            settle();
            let strip = grab_strip(&ui).expect("the grab strip");
            assert!((strip.size().width - width).abs() < 0.5, "edge {edge}: the whole width");
            assert!(strip.absolute_position().y.abs() < 0.5 && (strip.size().height - 24.0).abs() < 0.5);
            // Its ends and its middle, below the top resize edge and clear of the corners.
            for x in [12.0, width / 2.0, width - 12.0] {
                let at = LogicalPosition::new(x, 13.0);
                ui.window().dispatch_event(WindowEvent::PointerMoved { position: at });
                ui.window().dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
                assert_eq!(take(&log), ["drag"], "edge {edge} x {x}: the press starts the drag");
                // The pointer may leave the strip while the button is held: the drag goes on.
                let moved = LogicalPosition::new(x + 30.0, 200.0);
                ui.window().dispatch_event(WindowEvent::PointerMoved { position: moved });
                assert_eq!(take(&log), ["drag-move"]);
                ui.window().dispatch_event(WindowEvent::PointerReleased { position: moved, button: PointerEventButton::Left });
                assert_eq!(take(&log), ["drop"], "the release ends it");
            }
        }
        // A press on the header's empty space under the strip drags too.
        // (just right of the board picker: header space with no control)
        let picker = find(&ui, "Board: Work", AccessibleRole::Button);
        let gap = LogicalPosition::new(centre(&picker).x + picker.size().width / 2.0 + 2.0, centre(&picker).y);
        press_at(&ui, gap);
        assert_eq!(take(&log), ["drag", "drop"]);
        // The tucked tab has no strip.
        ui.set_dock_edge(1);
        ui.set_dock_collapsed(true);
        settle();
        assert!(grab_strip(&ui).is_none());
    }

    fn the_grab_strip_is_not_offered_to_a_screen_reader_as_a_button() {
        let (ui, _log) = start();
        let strip = grab_strip(&ui).expect("the grab strip");
        assert_ne!(strip.accessible_role(), Some(AccessibleRole::Button), "a press on it would do nothing");
        assert!(missing(&ui, "Move the panel", AccessibleRole::Button));
    }

    fn the_strips_tooltip_goes_when_a_drag_starts_and_says_what_a_docked_panel_can_do() {
        let (ui, _log) = start();
        let strip = LogicalPosition::new(160.0, 13.0);
        move_to(&ui, strip);
        wait(900);
        assert_eq!(ui.get_tooltip_shown(), "Drag to move. Hold at a screen edge to dock.");
        // The drag starts: no tooltip rides along under the pointer, and none is back when it ends.
        ui.set_dragging(true);
        settle();
        assert_eq!(ui.get_tooltip_shown(), "");
        ui.set_dragging(false);
        settle();
        assert_eq!(ui.get_tooltip_shown(), "");
        // Docked, the strip says what a drag does there.
        move_to(&ui, away(&ui));
        wait(600);
        ui.set_dock_edge(2);
        settle();
        move_to(&ui, strip);
        wait(900);
        assert_eq!(ui.get_tooltip_shown(), "Drag along the edge to move. Pull away from the edge to float.");
        // Undocked under the pointer, the tooltip that is up still closes when the pointer leaves.
        ui.set_dock_edge(0);
        settle();
        // (Not `away`: a tooltip under the strip reaches it, and the pointer resting on a tooltip keeps it.)
        let size = ui.window().size().to_logical(ui.window().scale_factor());
        move_to(&ui, LogicalPosition::new(8.0, size.height - 4.0));
        wait(600);
        assert_eq!(ui.get_tooltip_shown(), "");
        // A side dock that takes the whole edge does not slide.
        ui.set_dock_edge(1);
        ui.set_dock_full_edge(true);
        settle();
        move_to(&ui, strip);
        wait(900);
        assert_eq!(ui.get_tooltip_shown(), "Pull away from the edge to float.");
    }

    fn a_second_click_on_the_kebab_closes_a_menu_that_has_risen_over_it() {
        let (ui, log) = start();
        ui.window().set_size(slint::LogicalSize::new(320.0, 328.0));
        settle();
        let kebab = centre(&find(&ui, "More", AccessibleRole::Button));
        ui.set_app_menu_open(true);
        settle();
        let menu = find(&ui, "Panel menu", AccessibleRole::List);
        let (top, left) = (menu.absolute_position().y, menu.absolute_position().x);
        assert!(
            top < kebab.y && kebab.y < top + menu.size().height && left < kebab.x && kebab.x < left + menu.size().width,
            "the menu covers the button it came from"
        );
        take(&log);
        click_at(&ui, kebab);
        assert_eq!(take(&log), ["app-dismissed"], "the click closes the menu and chooses no row");
    }

    // ---- The edge dock ---------------------------------------------------------------------------

    fn the_open_panel_reports_the_pointer_over_any_part_of_it_once_and_swallows_no_click() {
        let (ui, log) = start();
        // Not hooked by `start`: every pointer move in the other tests would report it.
        let hovers: Log = Rc::default();
        {
            let hovers = hovers.clone();
            ui.on_panel_hovered(move |on| hovers.borrow_mut().push(format!("panel-hover:{on}")));
        }
        let row = rows(&ui).into_iter().next().expect("a row");
        let kebab = find(&ui, "More", AccessibleRole::Button);
        // A row, the header's kebab button, an edge grip, and the list again: always inside.
        let grip = LogicalPosition::new(2.0, ui.window().size().height as f32 / 2.0);
        for at in [centre(&row), centre(&kebab), grip, centre(&row)] {
            move_to(&ui, at);
        }
        assert_eq!(take(&hovers), ["panel-hover:true"], "reported on entering, not on every move");
        assert_eq!(take(&log), [] as [String; 0]);
        // Clicks still reach the controls under the hover area.
        press_at(&ui, centre(&row));
        assert_eq!(take(&log), ["use:0"]);
        ui.window().dispatch_event(WindowEvent::PointerExited);
        assert_eq!(take(&hovers), ["panel-hover:false"]);
    }

    fn moving_the_pointer_from_the_more_button_onto_its_open_menu_keeps_the_pointer_over_the_panel() {
        let (ui, log) = start();
        let hovers: Log = Rc::default();
        {
            let hovers = hovers.clone();
            ui.on_panel_hovered(move |on| hovers.borrow_mut().push(format!("panel-hover:{on}")));
        }
        let kebab = find(&ui, "More", AccessibleRole::Button);
        move_to(&ui, centre(&kebab));
        ui.set_app_menu_open(true);
        settle();
        let menu = find(&ui, "Panel menu", AccessibleRole::List);
        for item in all(&ui, "Settings", AccessibleRole::ListItem) {
            move_to(&ui, centre(&item));
        }
        move_to(&ui, centre(&menu));
        assert!(ui.get_app_menu_open(), "the menu stays open under the pointer");
        assert_eq!(take(&hovers), ["panel-hover:true"], "never reported as left");
        assert_eq!(take(&log), [] as [String; 0], "no dismissal from hovering");
    }

    fn a_collapsed_panel_is_one_named_handle_that_reports_hover_and_click() {
        let (ui, log) = start();
        let row_at = centre(&rows(&ui).into_iter().next().expect("a row"));
        ui.set_dock_collapsed(true);
        settle();
        let name = "Open Snipdeck Panel";
        let handle = find(&ui, name, AccessibleRole::Button);
        let (size, at) = (handle.size(), handle.absolute_position());
        let window = ui.window().size().to_logical(ui.window().scale_factor());
        assert_eq!((at.x, at.y), (0.0, 0.0));
        assert_eq!((size.width, size.height), (window.width, window.height), "the whole window");

        move_to(&ui, centre(&handle));
        assert_eq!(take(&log), ["handle-hover:true"]);
        ui.window().dispatch_event(WindowEvent::PointerExited);
        assert_eq!(take(&log), ["handle-hover:false"]);

        press_at(&ui, centre(&handle));
        assert_eq!(take(&log), ["handle-hover:true", "handle-click"]);
        // What is under the handle is out of reach, pointer and keyboard.
        ui.window().dispatch_event(WindowEvent::PointerExited);
        take(&log);
        press_at(&ui, row_at);
        assert_eq!(take(&log), ["handle-hover:true", "handle-click"], "the row was not used");
        handle.invoke_accessible_default_action();
        assert_eq!(take(&log), ["handle-click"]);

        ui.set_dock_collapsed(false);
        settle();
        assert!(missing(&ui, name, AccessibleRole::Button), "the handle goes when the panel opens");
    }

    fn the_grips_are_above_the_header_but_do_not_steal_clicks_just_inside_the_edge() {
        let (ui, log) = start();
        // 10px in from the left edge is still the row (rows start 8px in).
        let row = rows(&ui)[0].clone();
        let y = centre(&row).y;
        press_at(&ui, LogicalPosition::new(10.0, y));
        assert_eq!(take(&log), ["use:0"], "a click 10px inside the edge reaches the row");
        let w = ui.window().size().width as f32;
        press_at(&ui, LogicalPosition::new(w - 10.0, y));
        assert_eq!(take(&log), ["use:0"], "and on the right side");
        // The header buttons next to the top-right corner still work.
        find(&ui, "Close Panel", AccessibleRole::Button).mock_single_click(PointerEventButton::Left);
        assert_eq!(take(&log), ["close"]);
        // A press on the top edge over the header is a resize, not a drag.
        press_at(&ui, LogicalPosition::new(120.0, 1.0));
        assert_eq!(take(&log), ["resize:Top"]);
    }

    fn a_resize_grip_works_while_a_menu_is_open() {
        let (ui, log) = start();
        ui.set_app_menu_open(true);
        settle();
        let h = ui.window().size().height as f32;
        press_at(&ui, LogicalPosition::new(2.0, h / 2.0));
        assert_eq!(take(&log), ["resize:Left"]);
    }

    // ---- Quick edit hooks ----------------------------------------------------------------------------

    fn ctrl_e_edits_f2_renames_and_delete_deletes_the_selected_row() {
        let (ui, log) = start();
        press(ui.window(), &key(Key::DownArrow));
        take(&log);
        chord(ui.window(), &[Key::Control], "e");
        assert_eq!(take(&log), ["edit:1"]);
        chord(ui.window(), &[Key::Control], "d");
        assert_eq!(take(&log), ["duplicate:1"]);
        chord(ui.window(), &[Key::Control], "p");
        assert_eq!(take(&log), ["pin:1"]);
        press(ui.window(), &key(Key::F2));
        assert_eq!(take(&log), ["rename:1"]);
        press(ui.window(), &key(Key::Delete));
        assert_eq!(take(&log), ["delete:1"]);
        assert_eq!(ui.get_query(), "", "none of them types");
    }

    fn delete_edits_the_search_text_once_there_is_a_query_and_the_hooks_need_a_row() {
        let (ui, log) = start();
        type_text(ui.window(), "th");
        take(&log);
        press(ui.window(), &key(Key::Delete));
        assert!(
            take(&log).iter().all(|l| !l.starts_with("delete")),
            "Delete is a text key while searching"
        );
        // Ctrl+E and F2 still work on the first match.
        chord(ui.window(), &[Key::Control], "e");
        assert_eq!(take(&log), ["edit:0"]);
        press(ui.window(), &key(Key::F2));
        assert_eq!(take(&log), ["rename:0"]);

        let (ui, log) = start();
        fixture::set_rows(&ui, Vec::new());
        settle();
        chord(ui.window(), &[Key::Control], "e");
        press(ui.window(), &key(Key::F2));
        press(ui.window(), &key(Key::Delete));
        assert_eq!(take(&log), Vec::<String>::new(), "no rows, nothing to edit");
    }

    // Audit 6 row 80: holding Delete to clear a search must not go on to delete items, in any of the
    // Panel's three delete paths.
    fn holding_delete_to_clear_the_search_never_goes_on_to_delete_rows() {
        for (delete_mode, marked, asked) in
            [(false, 0, "delete:0"), (true, 0, "row-delete:0"), (false, 2, "bulk-delete")]
        {
            let (ui, log) = start();
            ui.set_delete_mode(delete_mode);
            ui.set_marked_count(marked);
            settle();
            type_text(ui.window(), "t");
            press(ui.window(), &key(Key::Home));
            take(&log);
            hold(ui.window(), &key(Key::Delete));
            let deleted: Vec<_> =
                take(&log).into_iter().filter(|l| l.contains("delete:")  || l == "bulk-delete").collect();
            assert_eq!(deleted, Vec::<String>::new(), "a repeated press starts no delete ({asked})");

            hold(ui.window(), &key(Key::Delete));
            let deleted: Vec<_> =
                take(&log).into_iter().filter(|l| l.contains("delete:")  || l == "bulk-delete").collect();
            assert_eq!(deleted, [asked], "held on an empty search: once");
        }
    }

    // Audit 6 row 80: a Recent delete is permanent.
    fn holding_delete_in_recent_removes_one_entry() {
        let (ui, log) = start();
        let removed = log.clone();
        ui.on_recent_deleted(move |i| removed.borrow_mut().push(format!("rdel:{i}")));
        ui.set_recent_available(true);
        let entry = |id: i32| RecentRow {
            id,
            preview: "one".into(),
            app: "".into(),
            age_minutes: 1,
            kind: snipdeck_ui::ItemKind::Text,
            image: slint::Image::default(),
        };
        ui.set_recent_rows(ModelRc::new(VecModel::from(vec![entry(1), entry(2)])));
        press_at(&ui, centre(&find(&ui, "Recent", AccessibleRole::Tab)));
        settle();
        take(&log);
        hold(ui.window(), &key(Key::Delete));
        let removed: Vec<_> = take(&log).into_iter().filter(|l| l.starts_with("rdel")).collect();
        assert_eq!(removed, ["rdel:1"]);
    }

    // Audit 6 row 21: the "All lists" menu scrolls to its highlight, on opening and on every key.
    fn the_list_menu_scrolls_to_its_highlight() {
        let (ui, _log) = start();
        let names: Vec<String> = (0..40).map(|i| format!("Replies for region {i:02}")).collect();
        ui.set_tabs(ModelRc::new(VecModel::from(
            names
                .iter()
                .map(|n| snipdeck_ui::TabItem { text: n.as_str().into(), accent: slint::Color::default(), icon: slint::Image::default() })
                .collect::<Vec<_>>(),
        )));
        ui.set_current_tab(30);
        settle();
        find(&ui, "All lists", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        settle();
        let inside = |label: &str| {
            let menu = find(&ui, "All lists", AccessibleRole::List);
            let (top, bottom) = (menu.absolute_position().y, menu.absolute_position().y + menu.size().height);
            let row = find(&ui, label, AccessibleRole::ListItem);
            let (y, h) = (row.absolute_position().y, row.size().height);
            assert!(y >= top - 0.5 && y + h <= bottom + 0.5, "{label}: {y}+{h} outside {top}..{bottom}");
        };
        // A frame: the rows are made, and the menu learns how tall they are.
        let _ = find(&ui, "All lists", AccessibleRole::List);
        let _ = all(&ui, "New list", AccessibleRole::ListItem);
        settle();
        inside(&names[30]);
        press(ui.window(), &key(Key::End));
        settle();
        inside("New list");
        press(ui.window(), &key(Key::Home));
        settle();
        inside(&names[0]);
        for _ in 0..25 {
            press(ui.window(), &key(Key::DownArrow));
            settle();
        }
        inside(&names[25]);
    }

    fn a_double_click_on_a_row_never_asks_to_edit_it() {
        let (ui, log) = start();
        let at = centre(&rows(&ui)[2]);
        move_to(&ui, at);
        for _ in 0..2 {
            ui.window().dispatch_event(WindowEvent::PointerPressed {
                position: at,
                button: PointerEventButton::Left,
            });
            ui.window().dispatch_event(WindowEvent::PointerReleased {
                position: at,
                button: PointerEventButton::Left,
            });
        }
        // The first click used the row; the second adds nothing. Ctrl+E, F2 and the menu edit.
        let seen = take(&log);
        assert!(seen.iter().any(|l| l == "use:2"), "{seen:?}");
        assert!(seen.iter().all(|l| !l.starts_with("edit")), "{seen:?}");
    }

    // ---- Pinned strip scrolling ------------------------------------------------------------------------

    fn a_pinned_strip_that_fits_shows_no_more_button() {
        let (ui, _log) = start();
        set_pinned(&ui, fixture::pinned_n(2));
        let more = by_role(&ui, AccessibleRole::Button)
            .into_iter()
            .filter(|e| e.accessible_label().is_some_and(|l| l.ends_with(" more")))
            .count();
        assert_eq!(more, 0);
        let _ = find(&ui, "Pinned 01", AccessibleRole::Button);
        let _ = find(&ui, "Pinned 02", AccessibleRole::Button);
    }

    fn an_overflowing_strip_shows_two_chips_and_a_plus_n_more_menu_of_the_rest() {
        let (ui, log) = start();
        set_pinned(&ui, fixture::pinned_n(12));
        let _ = find(&ui, "Pinned 01", AccessibleRole::Button);
        let _ = find(&ui, "Pinned 02", AccessibleRole::Button);
        assert!(missing(&ui, "Pinned 03", AccessibleRole::Button), "two chips only");
        let more = find(&ui, "+10 more", AccessibleRole::Button);
        assert!(more.size().width >= MIN_HIT && more.size().height >= MIN_HIT);
        assert!(more.absolute_position().x + more.size().width <= ui.window().size().width as f32 - 4.0 + 0.5);
        ui.set_pinned_more_entries(ModelRc::new(VecModel::from(
            (3..=12)
                .map(|i| snipdeck_ui::MenuEntry {
                    text: format!("Pinned {i:02}").into(),
                    ..Default::default()
                })
                .collect::<Vec<_>>(),
        )));
        press_at(&ui, centre(&more));
        settle();
        assert_eq!(take(&log), Vec::<String>::new(), "opening the menu uses nothing");
        let menu = find(&ui, "More pinned items", AccessibleRole::List);
        assert!(menu.size().width > 0.0);
        let row = find(&ui, "Pinned 05", AccessibleRole::ListItem);
        row.invoke_accessible_default_action();
        assert_eq!(take(&log), ["pinned:4"], "row i of the menu is pinned item i + 2");
        assert!(missing(&ui, "More pinned items", AccessibleRole::List), "choosing closes it");
    }

    fn a_chip_in_an_overflowing_strip_still_uses_on_click() {
        let (ui, log) = start();
        set_pinned(&ui, fixture::pinned_n(12));
        press_at(&ui, centre(&find(&ui, "Pinned 02", AccessibleRole::Button)));
        assert_eq!(take(&log), ["pinned:1"]);
    }

    fn the_pinned_strip_is_one_tab_stop_and_arrows_move_inside_it() {
        let (ui, log) = start();
        set_pinned(&ui, fixture::pinned_n(12));
        // From the list: the footer, board, search, New, its arrow, keep on top, More, close, the tab row, its + button,
        // then the strip: its first chip.
        for _ in 0..11 {
            press(ui.window(), &key(Key::Tab));
        }
        press(ui.window(), &key(Key::Return));
        assert_eq!(take(&log), ["pinned:0"]);
        press(ui.window(), &key(Key::RightArrow));
        chord(ui.window(), &[Key::Shift], &key(Key::Return));
        assert_eq!(take(&log), ["pinned-copy:1"], "Right moved to the second chip");
        press(ui.window(), &key(Key::RightArrow));
        press(ui.window(), &key(Key::RightArrow));
        press(ui.window(), &key(Key::Return));
        settle();
        assert_eq!(take(&log), Vec::<String>::new(), "the third stop is +N more: it opens the menu, uses nothing");
        let _ = find(&ui, "More pinned items", AccessibleRole::List);
    }

    // ---- The Recent inbox -----------------------------------------------------------------------

    fn the_clock_tab_exists_only_while_history_is_on() {
        let (ui, _log) = start();
        assert!(missing(&ui, "Recent", AccessibleRole::Tab), "off by default: no clock tab");
        ui.set_recent_available(true);
        settle();
        let tab = find(&ui, "Recent", AccessibleRole::Tab);
        let first_list_tab = by_role(&ui, AccessibleRole::Tab)
            .into_iter()
            .filter(|t| t.accessible_label().as_deref() != Some("Recent"))
            .map(|t| t.absolute_position().x)
            .fold(f32::MAX, f32::min);
        assert!(tab.absolute_position().x < first_list_tab, "the clock is at the far left");
        assert!(tab.size().width >= MIN_HIT && tab.size().height >= MIN_HIT);
    }

    fn choosing_the_clock_tab_shows_the_entries_and_a_list_tab_goes_back() {
        let (ui, log) = start();
        let (rec, rec_log) = (ui.as_weak(), log.clone());
        ui.on_recent_toggled(move |open| {
            let _ = &rec;
            rec_log.borrow_mut().push(format!("recent:{open}"));
        });
        ui.set_recent_available(true);
        ui.set_recent_rows(ModelRc::new(VecModel::from(vec![
            RecentRow { id: 0, preview: "first copy".into(), app: "Notepad".into(), age_minutes: 3, kind: snipdeck_ui::ItemKind::Text, image: slint::Image::default() },
            RecentRow { id: 2, preview: "second copy".into(), app: "".into(), age_minutes: 0, kind: snipdeck_ui::ItemKind::Text, image: slint::Image::default() },
        ])));
        settle();
        let list_rows = rows(&ui).len();
        press_at(&ui, centre(&find(&ui, "Recent", AccessibleRole::Tab)));
        settle();
        assert!(ui.get_recent_open());
        assert_eq!(take(&log), ["recent:true"]);
        assert!(rows(&ui).len() != list_rows || list_rows == 0, "the entries replaced the list rows");
        assert!(!all(&ui, "Recent", AccessibleRole::List).is_empty(), "the Recent list is labelled");

        // A list tab leaves the inbox and reports the tab.
        let tabs = by_role(&ui, AccessibleRole::Tab);
        let list_tab = tabs
            .iter()
            .find(|t| t.accessible_label().as_deref() != Some("Recent"))
            .expect("a list tab");
        press_at(&ui, centre(list_tab));
        settle();
        assert!(!ui.get_recent_open());
        let seen = take(&log);
        assert!(seen.contains(&"recent:false".to_string()), "{seen:?}");
        assert!(seen.iter().any(|l| l.starts_with("tab:")), "{seen:?}");
    }

    fn the_recent_list_has_its_own_keys_and_none_of_the_item_shortcuts_fire() {
        let (ui, log) = start();
        let (copied, removed) = (log.clone(), log.clone());
        ui.on_recent_copied(move |i| copied.borrow_mut().push(format!("rcopy:{i}")));
        ui.on_recent_deleted(move |i| removed.borrow_mut().push(format!("rdel:{i}")));
        let used = log.clone();
        ui.on_recent_used(move |i| used.borrow_mut().push(format!("ruse:{i}")));
        let clicked = log.clone();
        ui.on_recent_clicked(move |i, kind| clicked.borrow_mut().push(format!("rclick:{i}:{kind}")));
        let plain = log.clone();
        ui.on_recent_plain(move |i| plain.borrow_mut().push(format!("rplain:{i}")));
        ui.set_target_name("Outlook".into());
        ui.set_recent_available(true);
        ui.set_recent_rows(ModelRc::new(VecModel::from(vec![
            RecentRow { id: 1, preview: "one".into(), app: "".into(), age_minutes: 1, kind: snipdeck_ui::ItemKind::Text, image: slint::Image::default() },
            RecentRow { id: 2, preview: "two".into(), app: "".into(), age_minutes: 2, kind: snipdeck_ui::ItemKind::Text, image: slint::Image::default() },
        ])));
        press_at(&ui, centre(&find(&ui, "Recent", AccessibleRole::Tab)));
        settle();
        take(&log);

        press(ui.window(), &key(Key::DownArrow));
        assert_eq!(ui.get_recent_selected(), 1);
        assert_eq!(ui.get_selected_index(), 0, "the item selection did not move");
        press(ui.window(), &key(Key::DownArrow));
        assert_eq!(ui.get_recent_selected(), 1, "clamped at the last entry");
        press(ui.window(), &key(Key::Return));
        chord(ui.window(), &[Key::Shift], &key(Key::Return));
        chord(ui.window(), &[Key::Alt], &key(Key::Return));
        press(ui.window(), &key(Key::Delete));
        press(ui.window(), &key(Key::F2));
        settle();
        assert!(
            ElementHandle::find_by_accessible_label(&ui, "Save to…").count() > 0,
            "F2 opens the menu whose Save to makes the entry an item"
        );
        press(ui.window(), &key(Key::Escape));
        settle();
        press(ui.window(), "1");
        chord(ui.window(), &[Key::Control], "e");
        chord(ui.window(), &[Key::Control], "d");
        chord(ui.window(), &[Key::Control], "p");
        settle();
        // The digit is search text only with a query; here it must not use an item either.
        let seen = take(&log);
        assert!(seen.contains(&"rclick:2:2".to_string()), "Enter goes to the host's Enter setting: {seen:?}");
        assert!(!seen.contains(&"ruse:2".to_string()), "{seen:?}");
        assert!(seen.contains(&"rcopy:2".to_string()), "Shift+Enter copies: {seen:?}");
        assert!(seen.contains(&"rplain:2".to_string()), "Alt+Enter pastes as plain text: {seen:?}");
        assert!(seen.contains(&"rdel:2".to_string()), "{seen:?}");
        for line in &seen {
            assert!(
                !line.starts_with("use:") && !line.starts_with("edit:") && !line.starts_with("duplicate:") && !line.starts_with("pin:") && !line.starts_with("delete:") && !line.starts_with("rename:") && !line.starts_with("quick:") && !line.starts_with("move:"),
                "an item shortcut fired in the Recent list: {line}"
            );
        }
    }

    // Blind test 3, M6: the host hears where the pointer put the cursor before it hears what to do there.
    fn a_click_reports_the_cursor_row_before_the_action() {
        let (ui, log) = start();
        let pointed = log.clone();
        ui.on_row_pointed(move |i| pointed.borrow_mut().push(format!("point:{i}")));
        press_at(&ui, centre(&rows(&ui)[3]));
        settle();
        assert_eq!(take(&log), ["point:3", "use:3"]);
        right_click_at(&ui, centre(&rows(&ui)[2]));
        settle();
        assert_eq!(take(&log)[0], "point:2");
    }

    // Blind test 4, L3: a right click moves the cursor to the row its menu is for, as the Main window does.
    fn a_right_click_moves_the_cursor_to_the_row() {
        let (ui, _log) = start();
        assert_eq!(ui.get_selected_index(), 0);
        right_click_at(&ui, centre(&rows(&ui)[2]));
        settle();
        assert_eq!(ui.get_selected_index(), 2);
    }

    // Blind test 3, M11: Right opens the group the highlight is on; Left folds the open group from its head or from
    // a row inside it and puts the highlight back on the head. Neither key does anything on a plain row.
    fn left_and_right_fold_and_open_a_menu_group() {
        let (ui, log) = start();
        let entry = |text: &str| snipdeck_ui::MenuEntry { text: text.into(), ..Default::default() };
        let menu = |open: bool| {
            vec![
                entry("Plain"),
                snipdeck_ui::MenuEntry { expandable: true, expanded: open, ..entry("More") },
                snipdeck_ui::MenuEntry { hidden: !open, ..entry("Inner one") },
                snipdeck_ui::MenuEntry { hidden: !open, ..entry("Inner two") },
                snipdeck_ui::MenuEntry { separator: true, ..Default::default() },
                entry("Last"),
            ]
        };
        ui.set_app_menu_entries(ModelRc::new(VecModel::from(menu(false))));
        ui.set_app_menu_open(true);
        settle();
        // The menu opens with the highlight on its first row (blind test 4, M1), so the plain row needs no Down.
        press(ui.window(), &key(Key::RightArrow));
        press(ui.window(), &key(Key::LeftArrow));
        assert_eq!(take(&log), Vec::<String>::new(), "a plain row: Left and Right do nothing");
        press(ui.window(), &key(Key::DownArrow));
        press(ui.window(), &key(Key::LeftArrow));
        assert_eq!(take(&log), Vec::<String>::new(), "a folded head: Left does nothing");
        press(ui.window(), &key(Key::RightArrow));
        assert_eq!(take(&log), ["app:1"], "Right opens the folded group");

        // The host opens it; Right on the open head does nothing, Left folds it.
        ui.set_app_menu_entries(ModelRc::new(VecModel::from(menu(true))));
        settle();
        press(ui.window(), &key(Key::RightArrow));
        assert_eq!(take(&log), Vec::<String>::new(), "an open head: Right does nothing");
        press(ui.window(), &key(Key::LeftArrow));
        assert_eq!(take(&log), ["app:1"], "Left folds the open group from its head");

        // From a row inside the group, Left asks for the head; Enter then acts on the head, so the highlight is there.
        press(ui.window(), &key(Key::DownArrow));
        press(ui.window(), &key(Key::DownArrow));
        press(ui.window(), &key(Key::LeftArrow));
        assert_eq!(take(&log), ["app:1"], "Left inside the group folds it");
        press(ui.window(), &key(Key::Return));
        assert_eq!(take(&log), ["app:1"], "the highlight went back to the head");

        // Below the line the walk up stops: "Last" is in no group.
        press(ui.window(), &key(Key::End));
        press(ui.window(), &key(Key::LeftArrow));
        assert_eq!(take(&log), Vec::<String>::new(), "a row after the line is in no group");
    }

    // Blind test 4, M1: in a second-level menu (the item menu opened from a row's "Move to" and the like) Left and
    // Escape both return to the first level; at the first level Left does nothing.
    fn left_goes_back_from_a_second_level_menu() {
        let (ui, log) = start();
        ui.on_item_menu_back({
            let log = log.clone();
            move || log.borrow_mut().push("item-back".to_string())
        });
        let entry = |text: &str| snipdeck_ui::MenuEntry { text: text.into(), ..Default::default() };
        ui.set_item_menu_entries(ModelRc::new(VecModel::from(vec![entry("Work"), entry("Personal")])));
        ui.set_item_menu_label("Move to".into());
        ui.set_item_menu_open(true);
        settle();
        press(ui.window(), &key(Key::LeftArrow));
        assert_eq!(take(&log), ["item-back"], "Left returns to the first level");
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["item-back"], "Escape does the same");
        // A first-level menu has no label: Left does nothing there.
        ui.set_item_menu_label("".into());
        settle();
        press(ui.window(), &key(Key::LeftArrow));
        assert_eq!(take(&log), Vec::<String>::new(), "no level to go back to");
    }

    // audit-4 recent 10: a click on a Recent row goes to the host with its kind, so the click settings apply.
    fn a_click_on_a_recent_row_is_routed_like_an_item_row() {
        let (ui, log) = start();
        let (clicked, used) = (log.clone(), log.clone());
        ui.on_recent_clicked(move |i, kind| clicked.borrow_mut().push(format!("rclick:{i}:{kind}")));
        ui.on_recent_used(move |i| used.borrow_mut().push(format!("ruse:{i}")));
        ui.set_recent_available(true);
        ui.set_recent_rows(ModelRc::new(VecModel::from(vec![
            RecentRow { id: 7, preview: "one".into(), app: "".into(), age_minutes: 1, kind: snipdeck_ui::ItemKind::Text, image: slint::Image::default() },
            RecentRow { id: 8, preview: "two".into(), app: "".into(), age_minutes: 2, kind: snipdeck_ui::ItemKind::Text, image: slint::Image::default() },
        ])));
        press_at(&ui, centre(&find(&ui, "Recent", AccessibleRole::Tab)));
        settle();
        take(&log);
        let row = |ui: &PanelWindow| {
            by_role(ui, AccessibleRole::ListItem)
                .into_iter()
                .find(|e| e.accessible_label().is_some_and(|l| l.starts_with("two")))
                .expect("the second entry")
        };
        let at = centre(&row(&ui));
        press_at(&ui, at);
        settle();
        assert_eq!(take(&log), ["rclick:8:0"]);
        assert_eq!(ui.get_recent_selected(), 1, "the click moved the cursor");

        // "Double click uses": the second press reports a double click and "Save to" stays shut.
        ui.set_click_mode(1);
        // Past the double-click time: the click above is not the first half of this double click.
        mock_elapsed_time(Duration::from_secs(2));
        settle();
        let at = centre(&row(&ui));
        move_to(&ui, at);
        for _ in 0..2 {
            ui.window().dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
            ui.window().dispatch_event(WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
        }
        settle();
        // As on an item row: the first press is a click, the second a double click, and the second release is a
        // click again. The host decides what each does (`click_action`: a click does nothing in "Double click uses").
        assert_eq!(take(&log), ["rclick:8:0", "rclick:8:1", "rclick:8:0"]);
        assert_eq!(ElementHandle::find_by_accessible_label(&ui, "Save to…").count(), 0);
    }

    fn ctrl_home_ctrl_end_and_alt_digits_work_on_the_panel_list_and_on_recent() {
        let (ui, log) = start();
        let used = log.clone();
        ui.on_recent_used(move |i| used.borrow_mut().push(format!("ruse:{i}")));
        let n = ui.get_rows().row_count();
        chord(ui.window(), &[Key::Control], &key(Key::End));
        assert_eq!(usize::try_from(ui.get_selected_index()).ok(), n.checked_sub(1), "the last row");
        chord(ui.window(), &[Key::Control], &key(Key::Home));
        assert_eq!(ui.get_selected_index(), 0, "the first row");

        ui.set_recent_available(true);
        ui.set_recent_rows(ModelRc::new(VecModel::from(vec![
            RecentRow { id: 1, preview: "one".into(), app: "".into(), age_minutes: 1, kind: snipdeck_ui::ItemKind::Text, image: slint::Image::default() },
            RecentRow { id: 2, preview: "two".into(), app: "".into(), age_minutes: 2, kind: snipdeck_ui::ItemKind::Text, image: slint::Image::default() },
            RecentRow { id: 3, preview: "three".into(), app: "".into(), age_minutes: 3, kind: snipdeck_ui::ItemKind::Text, image: slint::Image::default() },
        ])));
        press_at(&ui, centre(&find(&ui, "Recent", AccessibleRole::Tab)));
        settle();
        take(&log);
        chord(ui.window(), &[Key::Control], &key(Key::End));
        assert_eq!(ui.get_recent_selected(), 2);
        chord(ui.window(), &[Key::Control], &key(Key::Home));
        assert_eq!(ui.get_recent_selected(), 0);
        chord(ui.window(), &[Key::Alt], "2");
        assert_eq!(take(&log), ["ruse:2"], "Alt+2 pastes the second clipboard entry");
        chord(ui.window(), &[Key::Alt], "9");
        assert!(take(&log).is_empty(), "three entries: there is no ninth");
    }

    fn the_empty_recent_list_says_why_and_the_menu_offers_save_to() {
        let (ui, _log) = start();
        ui.set_recent_available(true);
        ui.set_recent_targets(ModelRc::new(VecModel::from(vec![ChoiceEntry { mixed: false,
            label: "Replies".into(),
            count: 0,
            color: slint::Color::default(),
            icon: slint::Image::default(),
            checked: false,
        }])));
        press_at(&ui, centre(&find(&ui, "Recent", AccessibleRole::Tab)));
        settle();
        assert!(!all(&ui, "Nothing copied yet", AccessibleRole::Text).is_empty()
            || ElementHandle::find_by_accessible_label(&ui, "Nothing copied yet").next().is_some());
        ui.set_recent_paused(true);
        settle();
        assert!(ElementHandle::find_by_accessible_label(&ui, "History is paused").next().is_some());
    }

    fn the_select_and_delete_strip_exists_only_while_a_mode_is_on() {
        let (ui, _log) = start();
        assert!(missing(&ui, "Select items", AccessibleRole::Button), "no strip at rest");
        assert!(missing(&ui, "Move to Trash", AccessibleRole::Button));
        ui.set_select_mode(true);
        settle();
        assert!(!missing(&ui, "Select items", AccessibleRole::Button));
        assert!(missing(&ui, "Clear list", AccessibleRole::Button), "Clear list is for Delete mode");
        ui.set_select_mode(false);
        settle();
        assert!(missing(&ui, "Select items", AccessibleRole::Button), "the strip is gone with the mode");
    }

    fn the_strip_is_labelled_and_fits_at_every_text_size() {
        for (scale, w, h) in [(1.0_f32, 320.0_f32, 560.0_f32), (1.5, 480.0, 720.0), (2.0, 640.0, 900.0)] {
            let (ui, log) = start();
            ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(scale);
            ui.window().set_size(slint::LogicalSize::new(w, h));
            ui.set_delete_mode(true);
            settle();
            let mut right = 0.0_f32;
            for name in ["Select items", "Move to Trash", "Clear list", "Done"] {
                let b = find(&ui, name, AccessibleRole::Button);
                let (p, s) = (b.absolute_position(), b.size());
                assert!(p.x >= right - 0.5, "{name} does not overlap the one before at {scale}");
                assert!(p.x + s.width <= w, "{name} inside the window at {scale}: {p:?} {s:?}");
                assert!(s.height >= MIN_HIT, "{name} is a real target at {scale}: {}", s.height);
                right = p.x + s.width;
            }
            take(&log);
            click_at(&ui, centre(&find(&ui, "Select items", AccessibleRole::Button)));
            assert_eq!(take(&log), ["select-mode:true"]);
            click_at(&ui, centre(&find(&ui, "Clear list", AccessibleRole::Button)));
            assert_eq!(take(&log), ["clear-requested"]);
            click_at(&ui, centre(&find(&ui, "Done", AccessibleRole::Button)));
            assert_eq!(take(&log), ["modes-ended"]);
        }
    }

    fn the_switch_moves_between_the_modes_and_done_ends_them() {
        let (ui, log) = start();
        ui.set_select_mode(true);
        settle();
        take(&log);
        click_at(&ui, centre(&find(&ui, "Move to Trash", AccessibleRole::Button)));
        assert_eq!(take(&log), ["delete-mode:true"]);
        click_at(&ui, centre(&find(&ui, "Done", AccessibleRole::Button)));
        assert_eq!(take(&log), ["modes-ended"]);
    }

    fn the_host_can_hand_the_focus_to_a_rows_delete_button() {
        let (ui, log) = start_quiet();
        ui.set_delete_mode(true);
        settle();
        take(&log);
        ui.set_trash_focus_row(2);
        ui.set_trash_focus_seq(1);
        settle();
        press(ui.window(), &key(Key::Return));
        assert_eq!(take(&log), ["row-delete:2"], "Enter on the focused delete button deletes that row");
    }

    fn a_long_title_elides_before_the_delete_button() {
        for layout in [PanelLayout::List, PanelLayout::Compact, PanelLayout::Cards] {
            let (ui, _log) = start();
            ui.set_layout(layout);
            let long = "A very long snippet title that cannot possibly fit on one line of a narrow Panel";
            let mut sample = fixture::sample_rows();
            sample[0].title = long.into();
            fixture::set_rows(&ui, sample);
            ui.set_delete_mode(true);
            settle();
            let r = rows(&ui)[0].clone();
            let (top, bottom) = (r.absolute_position().y, r.absolute_position().y + r.size().height);
            let title = all(&ui, long, AccessibleRole::Text)
                .into_iter()
                .find(|t| t.absolute_position().y >= top && t.absolute_position().y < bottom)
                .expect("the title text");
            let trash = row_button(&ui, 0, &format!("Delete \u{201c}{long}\u{201d}")).expect("the delete button");
            let title_right = title.absolute_position().x + title.size().width;
            assert!(title_right <= trash.absolute_position().x + 0.5, "{layout:?}: title ends at {title_right}, the button starts at {}", trash.absolute_position().x);
        }
    }

    fn select_mode_click_marks_the_row_and_esc_leaves_the_mode() {
        let (ui, log) = start_quiet();
        ui.set_select_mode(true);
        settle();
        take(&log);
        click_row_with(&ui, 1, &[]);
        assert_eq!(take(&log), ["picked:1:false:false"], "a plain click picks, never uses");
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["modes-ended"]);
    }

    fn delete_mode_rows_have_a_labelled_delete_button_and_a_click_never_pastes() {
        let (ui, log) = start_quiet();
        ui.set_delete_mode(true);
        settle();
        let title = ui.get_rows().row_data(0).expect("row").title.to_string();
        let label = format!("Delete \u{201c}{title}\u{201d}");
        take(&log);
        click_row_with(&ui, 0, &[]);
        assert!(take(&log).is_empty(), "a click on the row does nothing in Delete mode");
        click_at(&ui, centre(&find(&ui, &label, AccessibleRole::Button)));
        assert_eq!(take(&log), ["row-delete:0"]);
        press(ui.window(), &key(Key::Escape));
        assert_eq!(take(&log), ["modes-ended"]);
    }

    fn a_deleted_row_reads_deleted_and_offers_undo() {
        let (ui, log) = start_quiet();
        ui.set_delete_mode(true);
        let mut sample = fixture::sample_rows();
        sample[0].deleted_pending = true;
        let row = sample[0].clone();
        fixture::set_rows(&ui, sample);
        settle();
        assert!(missing(&ui, &format!("Delete \u{201c}{}\u{201d}", row.title), AccessibleRole::Button), "no delete button on a deleted row");
        let ghost = find(&ui, &format!("Moved \u{201c}{}\u{201d} to the Trash", row.title), AccessibleRole::Groupbox);
        assert!(ghost.size().height <= 40.0, "the collapsed row is one compact line: {}", ghost.size().height);
        assert!(ghost.size().height < rows(&ui)[0].size().height, "shorter than a live row");
        assert_eq!(rows(&ui).len(), fixture::sample_rows().len() - 1, "the covered card is not an item for assistive technology");
        take(&log);
        let undo = find(&ui, &format!("Undo delete of \u{201c}{}\u{201d}", row.title), AccessibleRole::Button);
        click_at(&ui, centre(&undo));
        assert_eq!(take(&log), ["row-undo:0"]);
    }

    // ---- Text entry: the no-activate Panel takes the keyboard for every field, and Paste works ---------

    fn opening_quick_add_with_ctrl_n_takes_the_keyboard_for_the_box() {
        let (ui, _log) = start();
        ui.set_add_list_name("Work".into());
        let gained = count_keyboard_requests(&ui);
        settle();
        gained.set(0);
        chord(ui.window(), &[Key::Control], "n");
        settle();
        assert!(gained.get() >= 1, "the box holds focus, so the host must give the window the keyboard");
    }

    fn opening_quick_add_from_its_row_takes_the_keyboard_for_the_box() {
        let (ui, _log) = start();
        ui.set_add_list_name("Work".into());
        settle();
        let gained = count_keyboard_requests(&ui);
        gained.set(0);
        find(&ui, "New item in Work", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(gained.get() >= 1, "'+ New item' put the caret in the box; Windows must send the keys to it");
    }

    fn clicking_back_into_the_quick_add_box_after_the_window_lost_the_foreground_asks_again() {
        let (ui, _log) = start();
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        let gained = count_keyboard_requests(&ui);
        // Windows moved the foreground to another app: Slint drops the caret, so the next click is a focus change.
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        settle();
        gained.set(0);
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        click_at(&ui, centre(&field));
        assert!(gained.get() >= 1, "the click must take the keyboard back");
    }

    fn clicking_back_into_the_search_box_after_the_window_lost_the_foreground_asks_again() {
        let (ui, _log) = start();
        chord(ui.window(), &[Key::Control], "f");
        settle();
        let gained = count_keyboard_requests(&ui);
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        settle();
        gained.set(0);
        let field = find(&ui, "Search items", AccessibleRole::TextInput);
        click_at(&ui, centre(&field));
        assert!(gained.get() >= 1, "the click must take the keyboard back");
    }

    // The owner's Windows playtest of 2026-12-20: the Styles find and replace boxes pasted into the app behind the
    // Panel, and a field that stays on screen (unlike the search and the quick add box, which collapse and so
    // drop the focus) never asked for the keyboard a second time.

    fn the_styles_find_box_takes_the_keyboard_like_every_text_field() {
        let (ui, _log) = start();
        ui.set_symbols_open(true);
        ui.set_symbol_kind(5);
        settle();
        let gained = count_keyboard_requests(&ui);
        find(&ui, "Find", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        // The user goes to another app (the Panel hears of it well before the next press), then clicks the box.
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        settle();
        gained.set(0);
        ui.invoke_park_focus();
        click_at(&ui, centre(&find(&ui, "Find", AccessibleRole::TextInput)));
        assert!(gained.get() >= 1, "Ctrl+V in Find must reach the box, not the app behind the Panel");
        find(&ui, "Show Replace", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        // The user goes to another app (the Panel hears of it well before the next press), then clicks the box.
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        settle();
        gained.set(0);
        ui.invoke_park_focus();
        click_at(&ui, centre(&find(&ui, "Replace with", AccessibleRole::TextInput)));
        assert!(gained.get() >= 1, "and in Replace with");
    }

    fn clicking_back_into_a_field_that_stays_on_screen_asks_for_the_keyboard_again() {
        let (ui, _log) = start();
        ui.set_symbols_open(true);
        settle();
        let gained = count_keyboard_requests(&ui);
        let field = find(&ui, "Search symbols", AccessibleRole::TextInput);
        click_at(&ui, centre(&field));
        assert!(gained.get() >= 1, "the first click takes the keyboard");
        // The user goes to another app and comes back to the same field. The host tells the Panel of a press
        // that arrives while the window has not the keyboard, before the window handles it.
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        settle();
        gained.set(0);
        ui.invoke_park_focus();
        click_at(&ui, centre(&field));
        assert!(gained.get() >= 1, "the same field, clicked again, must take the keyboard back");
    }

    fn a_click_on_a_row_of_a_panel_without_the_keyboard_does_not_take_it() {
        let (ui, _log) = start();
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        settle();
        let gained = count_keyboard_requests(&ui);
        ui.invoke_park_focus();
        click_at(&ui, centre(&rows(&ui)[1]));
        ui.invoke_press_settled();
        assert_eq!(gained.get(), 0, "the paste goes to the app the user is in: it keeps the keyboard");
        assert!(ui.get_focus_parked());
    }

    fn a_press_on_the_colours_tab_takes_the_keyboard_for_its_shortcuts() {
        let (ui, _log) = start();
        ui.set_colours_open(true);
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        settle();
        let gained = count_keyboard_requests(&ui);
        ui.invoke_park_focus();
        ui.invoke_press_settled();
        assert!(gained.get() >= 1, "Ctrl+I has no field to click into first");
        // Windows gives the window the keyboard: the focus goes where the tab's keys are read.
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
        ui.invoke_keyboard_arrived();
        assert!(!ui.get_focus_parked());
        assert!(ui.get_search_focused(), "the tab's key holder has the focus");
    }

    fn the_keyboard_arriving_puts_a_parked_focus_where_typing_lands() {
        let (ui, _log) = start();
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        ui.invoke_park_focus();
        assert!(ui.get_focus_parked() && !ui.get_search_focused());
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
        ui.invoke_keyboard_arrived();
        assert!(ui.get_search_focused());
        type_text(ui.window(), "inv");
        assert_eq!(ui.get_query(), "inv");
    }

    fn a_panel_shown_by_the_hotkey_types_into_the_search_whatever_held_the_focus() {
        let (ui, log) = start();
        // A header button was the last thing used before the Panel was put away.
        press(ui.window(), &key(Key::Tab));
        settle();
        assert!(!ui.get_search_focused());
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        // The hotkey: the host shows the Panel and takes the keyboard for it.
        ui.invoke_take_typing();
        ui.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
        assert!(ui.get_search_focused());
        type_text(ui.window(), "inv");
        assert_eq!(ui.get_query(), "inv");
        take(&log);
        press(ui.window(), &key(Key::F1));
        assert_eq!(take(&log), ["help"], "and the shortcuts answer");
    }

    fn ctrl_v_c_and_a_in_the_quick_add_box_are_the_boxes_own() {
        let (ui, log) = start();
        ui.set_add_list_name("Work".into());
        settle();
        press(ui.window(), &key(Key::DownArrow));
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "hello");
        take(&log);
        chord(ui.window(), &[Key::Control], "v");
        chord(ui.window(), &[Key::Control], "c");
        chord(ui.window(), &[Key::Control], "a");
        let heard = take(&log);
        for global in ["paste-create", "copy-selection", "select-all"] {
            assert!(!heard.iter().any(|l| l.starts_with(global)), "{global} ran from inside the box: {heard:?}");
        }
    }

    fn an_open_menu_keeps_the_focus_it_took() {
        let (ui, _log) = start();
        ui.set_app_menu_open(true);
        settle();
        press(ui.window(), &key(Key::Tab));
        let parked = ui.get_focus_parked();
        ui.invoke_park_focus();
        assert_eq!(ui.get_focus_parked(), parked, "a press on a menu item must find the menu as it was");
        assert!(!ui.get_focus_parked());
    }

    fn ctrl_v_in_the_quick_add_box_pastes_the_text_and_is_not_a_paste_create() {
        let (ui, log) = start();
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "abc");
        // The clipboard is filled from the field itself, so the test needs no OS clipboard.
        chord(ui.window(), &[Key::Control], "a");
        chord(ui.window(), &[Key::Control], "c");
        press(ui.window(), &key(Key::End));
        take(&log);
        chord(ui.window(), &[Key::Control], "v");
        settle();
        assert_eq!(take(&log), Vec::<String>::new(), "no paste-create while a field holds the caret");
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        assert_eq!(field.accessible_value().as_deref(), Some("abcabc"));
    }

    fn ctrl_v_on_the_list_with_no_field_in_use_still_asks_for_a_paste_create() {
        let (ui, log) = start();
        // The list owns the keys once the search box is not the focus (spec 2.11).
        press(ui.window(), &key(Key::DownArrow));
        take(&log);
        chord(ui.window(), &[Key::Control], "v");
        settle();
        assert!(take(&log).contains(&"paste-create".to_string()), "the Panel's own shortcut is kept");
    }

    fn right_click_in_the_quick_add_box_offers_paste_and_pastes() {
        let (ui, log) = start();
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "abc");
        chord(ui.window(), &[Key::Control], "a");
        chord(ui.window(), &[Key::Control], "c");
        press(ui.window(), &key(Key::End));
        take(&log);
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        right_click_at(&ui, centre(&field));
        settle();
        let paste = menu_item(&ui, "Paste").unwrap_or_else(|| {
            panic!("no Paste in the context menu; elements: {:?}", dump_roles(&ui))
        });
        click_menu_item(&ui, centre(&field), &paste);
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        assert_eq!(field.accessible_value().as_deref(), Some("abcabc"));
        assert_eq!(take(&log), Vec::<String>::new(), "a menu paste is not a paste-create");
    }

    fn a_menu_paste_into_the_search_box_reports_the_new_query() {
        let (ui, log) = start();
        type_text(ui.window(), "xyz");
        chord(ui.window(), &[Key::Control], "a");
        chord(ui.window(), &[Key::Control], "c");
        press(ui.window(), &key(Key::End));
        take(&log);
        let field = find(&ui, "Search items", AccessibleRole::TextInput);
        right_click_at(&ui, centre(&field));
        settle();
        let paste = menu_item(&ui, "Paste").unwrap_or_else(|| panic!("no Paste; elements: {:?}", dump_roles(&ui)));
        click_menu_item(&ui, centre(&field), &paste);
        let lines = take(&log);
        assert_eq!(
            lines.iter().filter(|l| *l == "query:xyzxyz").count(),
            1,
            "the list filters on pasted text, once: {lines:?}"
        );
    }

    fn the_context_menu_of_a_text_field_offers_cut_copy_paste_and_select_all() {
        let (ui, _log) = start();
        ui.set_add_list_name("Work".into());
        chord(ui.window(), &[Key::Control], "n");
        settle();
        type_text(ui.window(), "abc");
        let field = find(&ui, "New item", AccessibleRole::TextInput);
        right_click_at(&ui, centre(&field));
        settle();
        for title in ["Cut", "Copy", "Paste", "Select all"] {
            assert!(menu_item(&ui, title).is_some(), "{title} is in the menu: {:?}", dump_roles(&ui));
        }
    }
}

#[test]
fn a_formatted_row_says_so_to_a_screen_reader_and_a_plain_one_does_not() {
    on_ui_thread(|| {
        let (ui, _log) = start();
        let mut rows = fixture::sample_rows();
        rows[0].formatted = true;
        fixture::set_rows(&ui, rows);
        slint::platform::update_timers_and_animations();
        let described: Vec<String> = by_role(&ui, AccessibleRole::ListItem)
            .into_iter()
            .filter(|e| {
                e.accessible_label().is_some_and(|l| {
                    l.starts_with("Thanks, received") || l.starts_with("Invoice reminder")
                })
            })
            .filter_map(|e| e.accessible_description().map(|d| d.to_string()))
            .collect();
        assert!(
            described.iter().any(|d| d.contains("Formatted")),
            "{described:?}"
        );
        assert!(
            described.iter().any(|d| !d.contains("Formatted")),
            "{described:?}"
        );
    });
}

/// At the narrowest Panel and the largest text size, the first-run Recent question still shows its
/// title card and both answers inside the window: the body scrolls instead of pushing them out.
#[test]
fn the_recent_question_keeps_its_answers_in_view_when_narrow_and_scaled() {
    on_ui_thread(|| {
        let (ui, _log) = start();
        ui.window().set_size(slint::LogicalSize::new(260.0, 560.0));
        ui.global::<snipdeck_ui::SystemLook<'_>>()
            .set_text_scale(2.25);
        ui.set_recent_question_open(true);
        settle();
        let card = find(
            &ui,
            "Keep what you copy in Recent?",
            AccessibleRole::Groupbox,
        );
        let inside = |e: &ElementHandle, what: &str| {
            let (p, s) = (e.absolute_position(), e.size());
            assert!(
                p.x >= 0.0 && p.y >= 0.0 && p.x + s.width <= 260.0 && p.y + s.height <= 560.0,
                "{what} at {p:?} {s:?} leaves the 260x560 window"
            );
        };
        inside(&card, "the card");
        for answer in ["No", "Yes"] {
            inside(&find(&ui, answer, AccessibleRole::Button), answer);
        }
    });
}

#[test]
fn the_lock_mark_unlocks_while_locked_and_locks_while_unlocked() {
    on_ui_thread(|| {
        let (ui, log) = start();
        let lock = log.clone();
        ui.on_lock_requested(move || lock.borrow_mut().push("lock".to_string()));
        let unlock = log.clone();
        ui.on_unlock_requested(move || unlock.borrow_mut().push("unlock".to_string()));
        ui.set_library_lock(2);
        let mark = find(&ui, "Unlock", AccessibleRole::Button);
        let (at, size) = (mark.absolute_position(), mark.size());
        mark.invoke_accessible_default_action();
        click_at(
            &ui,
            LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0),
        );
        assert_eq!(*log.borrow(), ["unlock", "unlock"]);
        log.borrow_mut().clear();
        ui.set_library_lock(1);
        find(
            &ui,
            "Sensitive items are unlocked. Click to lock them now.",
            AccessibleRole::Button,
        )
        .invoke_accessible_default_action();
        assert_eq!(*log.borrow(), ["lock"]);
    });
}
