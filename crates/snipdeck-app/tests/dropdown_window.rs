//! A drop-down list in its own window (Windows). Placed at the trigger's screen rectangle (under
//! it, over it at the bottom of the screen, kept on the monitor), in the look of its parent,
//! scrolled when taller than the room, given the keyboard, answering the field that opened it
//! through the window's `DropdownBridge` (a choice, or -1), and closed when the parent hides,
//! moves or is clicked. Every window that holds a `SelectField` is served.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{
    cell::{Cell, RefCell},
    path::Path,
    rc::Rc,
    time::Duration,
};

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use snipdeck_app::{
    dropdown_window::{
        DetachedDropdown, Restore, moves_the_field, place_dropdown, press_is_outside,
        trigger_screen_rect,
    },
    frame::{Monitor, Rect},
    placement::{FakePopups, PopupHost},
};
use snipdeck_ui as ui;

#[path = "support/mod.rs"]
mod support;
use support::{key, on_ui_thread, press};

const SCREEN: Rect = Rect {
    x: 0,
    y: 0,
    w: 1920,
    h: 1040,
};

fn popups(scale: f32) -> Rc<FakePopups> {
    Rc::new(FakePopups::one(Monitor {
        taskbar: None,
        id: Monitor::id_of("DISPLAY1", 1920, 1080),
        work_area: SCREEN,
        scale,
    }))
}

fn options() -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(vec![
        SharedString::from("One"),
        SharedString::from("Two"),
        SharedString::from("Three"),
    ]))
}

#[test]
fn the_trigger_rect_is_the_client_origin_plus_the_scaled_logical_rect() {
    let r = trigger_screen_rect((100, 50), 1.5, (10.0, 20.0, 200.0, 32.0));
    assert_eq!(
        r,
        Rect {
            x: 115,
            y: 80,
            w: 300,
            h: 48
        }
    );
    // A window on a monitor left of the primary has negative coordinates.
    let r = trigger_screen_rect((-1920, 0), 1.0, (8.0, 8.0, 100.0, 30.0));
    assert_eq!(r.x, -1912);
}

#[test]
fn the_list_opens_below_flips_above_and_stays_on_the_monitor() {
    let trigger = Rect {
        x: 400,
        y: 300,
        w: 200,
        h: 32,
    };
    let below = place_dropdown((200, 100), trigger, SCREEN, 4);
    assert_eq!((below.x, below.y, below.h), (400, 336, 100));
    // Past the window's edge is fine: only the monitor's work area bounds it.
    let low = Rect { y: 1000, ..trigger };
    let above = place_dropdown((200, 100), low, SCREEN, 4);
    assert_eq!(
        (above.y, above.h),
        (896, 100),
        "over the trigger: {above:?}"
    );
    let right = Rect { x: 1850, ..trigger };
    let kept = place_dropdown((200, 100), right, SCREEN, 4);
    assert_eq!(kept.x, 1720, "pulled back onto the monitor");
    // Taller than either side: the larger side, cut to it.
    let mid = Rect { y: 500, ..trigger };
    let cut = place_dropdown((200, 2000), mid, SCREEN, 4);
    // The room below: 1040 - (500 + 32 + 4).
    assert_eq!((cut.y, cut.h), (536, 504));
}

/// A Panel window (it holds the `DropdownBridge` global) served by a dropdown host.
fn served(host: &Rc<FakePopups>) -> (ui::PanelWindow, Rc<DetachedDropdown>) {
    let parent = ui::PanelWindow::new().expect("panel window");
    let dropdown = DetachedDropdown::new(host.clone());
    dropdown.bind(&parent, Restore::Target, |_| false);
    (parent, dropdown)
}

fn open(parent: &ui::PanelWindow, token: i32) {
    parent.global::<ui::DropdownBridge<'_>>().invoke_open(
        token,
        "Scheme".into(),
        options(),
        1,
        20.0,
        40.0,
        180.0,
        32.0,
    );
}

fn answer(parent: &ui::PanelWindow) -> (i32, i32, i32) {
    let b = parent.global::<ui::DropdownBridge<'_>>();
    (
        b.get_answer_serial(),
        b.get_answer_token(),
        b.get_answer_index(),
    )
}

#[test]
fn binding_turns_the_bridge_on_and_opening_shows_a_placed_window() {
    on_ui_thread(|| {
        let host = popups(1.0);
        let (parent, dropdown) = served(&host);
        assert!(parent.global::<ui::DropdownBridge<'_>>().get_detached());
        open(&parent, 7);
        assert!(dropdown.is_open());
        let window = dropdown.window().expect("window");
        assert_eq!(window.get_label(), "Scheme");
        assert_eq!(
            window.get_hl(),
            1,
            "the highlight starts on the current option"
        );
        let frame = dropdown.placed().expect("placed on the fake monitor");
        let origin = parent.window().position();
        assert_eq!(frame.x, origin.x + 20);
        assert_eq!(frame.y, origin.y + 40 + 32 + 4, "4px under the trigger");
        assert_eq!(frame.w, 180);
    });
}

#[test]
fn arrows_and_enter_choose_and_answer_the_field() {
    on_ui_thread(|| {
        let host = popups(1.0);
        let (parent, dropdown) = served(&host);
        open(&parent, 3);
        let window = dropdown.window().expect("window");
        window
            .window()
            .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
        press(window.window(), &key(slint::platform::Key::DownArrow));
        press(window.window(), "\n");
        assert_eq!(answer(&parent), (1, 3, 2));
        assert!(!dropdown.is_open());
        assert!(
            host.calls.borrow().contains(&"release"),
            "the Panel's list gives the keyboard back to the Target"
        );
    });
}

#[test]
fn escape_closes_with_no_choice_and_a_new_open_answers_the_old_field() {
    on_ui_thread(|| {
        let host = popups(1.0);
        let (parent, dropdown) = served(&host);
        open(&parent, 1);
        let window = dropdown.window().expect("window");
        window
            .window()
            .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
        press(window.window(), &key(slint::platform::Key::Escape));
        assert_eq!(answer(&parent), (1, 1, -1));
        assert!(!dropdown.is_open());
        // A second field opens while the first is open: the first is told it closed.
        open(&parent, 2);
        open(&parent, 5);
        assert_eq!(answer(&parent), (2, 2, -1));
        assert!(dropdown.is_open());
        // The field closing its own list (a second click) closes it, answered with -1.
        parent.global::<ui::DropdownBridge<'_>>().invoke_close(5);
        assert_eq!(answer(&parent), (3, 5, -1));
        assert!(!dropdown.is_open());
    });
}

/// Moves the mock clock on, so timers (the list's watch on its parent, a zero-delay close) run.
fn tick(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
}

fn small_screen(height: u32) -> Rc<FakePopups> {
    Rc::new(FakePopups::one(Monitor {
        taskbar: None,
        id: Monitor::id_of("DISPLAY1", 1920, 1080),
        work_area: Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: height,
        },
        scale: 1.0,
    }))
}

fn many(n: usize) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        (0..n)
            .map(|i| SharedString::from(format!("Option {i}")))
            .collect::<Vec<_>>(),
    ))
}

fn activated(window: &ui::DropdownWindow) {
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));
}

#[test]
fn the_list_takes_the_look_of_its_parent() {
    on_ui_thread(|| {
        let (parent, dropdown) = served(&popups(1.0));
        parent.global::<ui::Palette<'_>>().set_dark(true);
        let look = parent.global::<ui::SystemLook<'_>>();
        look.set_high_contrast(true);
        look.set_accent_custom(true);
        look.set_text_scale(1.5);
        look.set_hc_window(slint::Color::from_rgb_u8(1, 2, 3));
        open(&parent, 1);
        let window = dropdown.window().expect("window");
        assert!(window.get_dark(), "dark");
        let list = window.global::<ui::SystemLook<'_>>();
        assert!(list.get_high_contrast(), "high contrast");
        assert!(list.get_accent_custom(), "accent");
        assert!((list.get_text_scale() - 1.5).abs() < 1e-6, "text size");
        assert_eq!(list.get_hc_window(), slint::Color::from_rgb_u8(1, 2, 3));
        // A larger text size makes the rows (and so the window) taller.
        let plain = {
            let (other, host) = served(&popups(1.0));
            open(&other, 1);
            host.window().expect("window").get_content_height()
        };
        assert!(
            window.get_content_height() > plain,
            "rows follow the text size"
        );
    });
}

#[test]
fn a_list_closes_when_the_parent_hides() {
    on_ui_thread(|| {
        let (parent, dropdown) = served(&popups(1.0));
        parent.show().expect("show");
        open(&parent, 4);
        tick(250);
        assert!(dropdown.is_open(), "a parent that stays put keeps the list");
        parent.hide().expect("hide");
        tick(150);
        tick(10);
        assert!(
            !dropdown.is_open(),
            "the Panel's auto-hide takes the list with it"
        );
        assert_eq!(answer(&parent), (1, 4, -1));
    });
}

#[test]
fn what_moves_the_field_away_closes_the_list() {
    use slint::winit_030::winit::{
        dpi::{PhysicalPosition, PhysicalSize},
        event::WindowEvent,
    };
    assert!(moves_the_field(&WindowEvent::Moved(PhysicalPosition::new(
        1, 2
    ))));
    assert!(moves_the_field(&WindowEvent::Resized(PhysicalSize::new(
        9, 9
    ))));
    assert!(moves_the_field(&WindowEvent::Occluded(true)));
    assert!(moves_the_field(&WindowEvent::CloseRequested));
    assert!(moves_the_field(&WindowEvent::Focused(true)));
    assert!(!moves_the_field(&WindowEvent::Focused(false)));
    assert!(!moves_the_field(&WindowEvent::Occluded(false)));
}

#[test]
fn a_click_in_the_parent_closes_the_list_but_not_a_click_on_the_field() {
    on_ui_thread(|| {
        let (parent, dropdown) = served(&popups(1.0));
        // The field is at (20, 40), 180 x 32 (see `open`).
        assert!(press_is_outside((20.0, 40.0, 180.0, 32.0), (10.0, 45.0)));
        assert!(!press_is_outside((20.0, 40.0, 180.0, 32.0), (30.0, 45.0)));
        open(&parent, 1);
        dropdown.parent_pressed((30.0, 45.0));
        tick(10);
        assert!(dropdown.is_open(), "the field's own click closes it itself");
        dropdown.parent_pressed((500.0, 300.0));
        tick(10);
        assert!(
            !dropdown.is_open(),
            "a click elsewhere closes it even without the focus"
        );
        assert_eq!(answer(&parent), (1, 1, -1));
    });
}

#[test]
fn tab_closes_the_list_and_moves_on_from_the_field() {
    on_ui_thread(|| {
        let (parent, dropdown) = served(&popups(1.0));
        let moved = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&moved);
        dropdown.on_tab(move |back| seen.borrow_mut().push(back));
        for (token, tab) in [
            (1, slint::platform::Key::Tab),
            (2, slint::platform::Key::Backtab),
        ] {
            open(&parent, token);
            tick(10);
            let window = dropdown.window().expect("window");
            activated(&window);
            press(window.window(), &key(tab));
            assert!(!dropdown.is_open(), "Tab closes the list");
            assert_eq!(answer(&parent).1, token);
            assert_eq!(answer(&parent).2, -1, "nothing chosen");
            tick(300);
        }
        assert_eq!(*moved.borrow(), [false, true], "Tab on, Shift+Tab back");
    });
}

#[test]
fn escape_does_not_move_on() {
    on_ui_thread(|| {
        let (parent, dropdown) = served(&popups(1.0));
        let moved = Rc::new(Cell::new(false));
        let seen = Rc::clone(&moved);
        dropdown.on_tab(move |_| seen.set(true));
        open(&parent, 1);
        tick(10);
        let window = dropdown.window().expect("window");
        activated(&window);
        press(window.window(), &key(slint::platform::Key::Escape));
        assert!(!dropdown.is_open());
        assert!(!moved.get());
    });
}

#[test]
fn the_click_that_closed_a_list_does_not_open_it_again() {
    on_ui_thread(|| {
        let (parent, dropdown) = served(&popups(1.0));
        open(&parent, 1);
        dropdown.parent_pressed((500.0, 300.0));
        tick(10);
        assert!(!dropdown.is_open());
        // The same click's release toggles the field: the host answers it closed.
        open(&parent, 2);
        tick(10);
        assert!(!dropdown.is_open(), "not opened again by the same click");
        assert_eq!(answer(&parent), (2, 2, -1));
        tick(500);
        open(&parent, 3);
        assert!(dropdown.is_open(), "a later click opens it");
    });
}

#[test]
fn a_list_closed_from_outside_leaves_the_keyboard_alone() {
    on_ui_thread(|| {
        let host = popups(1.0);
        let parent = ui::PanelWindow::new().expect("panel window");
        let dropdown = DetachedDropdown::new(host.clone());
        dropdown.bind(&parent, Restore::Target, |_| true);
        open(&parent, 1);
        let before = host.calls.borrow().len();
        dropdown.dismiss();
        assert!(!dropdown.is_open());
        assert_eq!(
            host.calls.borrow().len(),
            before,
            "no activate or release: the user is elsewhere"
        );
    });
}

#[test]
fn a_click_on_another_field_opens_its_list_and_is_not_undone() {
    on_ui_thread(|| {
        let (parent, dropdown) = served(&popups(1.0));
        open(&parent, 1);
        // The press closes the list for token 1 a turn later; by then the click has opened token 2.
        dropdown.parent_pressed((500.0, 300.0));
        open(&parent, 2);
        tick(10);
        assert!(dropdown.is_open(), "the new list stays");
        assert_eq!(answer(&parent), (1, 1, -1), "only the old field was told");
    });
}

#[test]
fn a_list_taller_than_the_room_scrolls_with_the_highlight() {
    on_ui_thread(|| {
        // 200 px of screen: the trigger at y 40 leaves about 120 px under it.
        let host = small_screen(200);
        let (parent, dropdown) = served(&host);
        parent.global::<ui::DropdownBridge<'_>>().invoke_open(
            9,
            "Many".into(),
            many(20),
            0,
            20.0,
            40.0,
            180.0,
            32.0,
        );
        let window = dropdown.window().expect("window");
        let frame = dropdown.placed().expect("placed");
        assert!(frame.h < 200, "cut to the room: {frame:?}");
        activated(&window);
        assert!(window.get_scroll_y().abs() < 0.01);
        press(window.window(), &key(slint::platform::Key::End));
        assert_eq!(window.get_hl(), 19);
        assert!(
            window.get_scroll_y() < -300.0,
            "the last row is in view: {}",
            window.get_scroll_y()
        );
        press(window.window(), &key(slint::platform::Key::Home));
        assert_eq!(window.get_hl(), 0);
        assert!(window.get_scroll_y().abs() < 0.01, "back to the top");
        press(window.window(), &key(slint::platform::Key::DownArrow));
        press(window.window(), "\n");
        assert_eq!(answer(&parent), (1, 9, 1));
    });
}

#[test]
fn a_list_for_the_current_row_far_down_opens_scrolled_to_it() {
    on_ui_thread(|| {
        let host = small_screen(200);
        let (parent, dropdown) = served(&host);
        parent.global::<ui::DropdownBridge<'_>>().invoke_open(
            9,
            "Many".into(),
            many(20),
            15,
            20.0,
            40.0,
            180.0,
            32.0,
        );
        let window = dropdown.window().expect("window");
        assert_eq!(window.get_hl(), 15);
        assert!(
            window.get_scroll_y() < -300.0,
            "scrolled to the current row"
        );
    });
}

/// A host that notes whether the list was still on screen when the keyboard was given back.
struct Probe {
    inner: FakePopups,
    list: RefCell<Option<ui::DropdownWindow>>,
    visible_at_release: Cell<Option<bool>>,
}

impl PopupHost for Probe {
    fn attach(&self, window: &slint::Window) {
        self.inner.attach(window);
    }
    fn activate(&self, window: &slint::Window) -> bool {
        self.inner.activate(window)
    }
    fn release(&self) {
        self.visible_at_release
            .set(self.list.borrow().as_ref().map(|w| w.window().is_visible()));
        self.inner.release();
    }
    fn cursor(&self) -> Option<(i32, i32)> {
        self.inner.cursor()
    }
    fn monitor_at(&self, x: i32, y: i32) -> Option<Monitor> {
        self.inner.monitor_at(x, y)
    }
}

#[test]
fn the_keyboard_goes_back_while_the_list_still_holds_the_foreground() {
    on_ui_thread(|| {
        let probe = Rc::new(Probe {
            inner: FakePopups::one(Monitor {
                taskbar: None,
                id: Monitor::id_of("DISPLAY1", 1920, 1080),
                work_area: SCREEN,
                scale: 1.0,
            }),
            list: RefCell::new(None),
            visible_at_release: Cell::new(None),
        });
        let parent = ui::PanelWindow::new().expect("panel window");
        let dropdown = DetachedDropdown::new(probe.clone());
        dropdown.bind(&parent, Restore::Target, |_| false);
        open(&parent, 1);
        let window = dropdown.window().expect("window");
        *probe.list.borrow_mut() = Some(window.clone_strong());
        activated(&window);
        press(window.window(), &key(slint::platform::Key::Escape));
        assert_eq!(
            probe.visible_at_release.get(),
            Some(true),
            "hiding first would leave the next window to Windows"
        );
    });
}

#[test]
fn the_panel_takes_the_keyboard_back_when_its_search_box_held_it() {
    on_ui_thread(|| {
        let host = popups(1.0);
        let parent = ui::PanelWindow::new().expect("panel window");
        let dropdown = DetachedDropdown::new(host.clone());
        dropdown.bind(&parent, Restore::Target, |_| true);
        open(&parent, 1);
        tick(10);
        let window = dropdown.window().expect("window");
        activated(&window);
        let activations = |h: &FakePopups| {
            h.calls
                .borrow()
                .iter()
                .filter(|c| **c == "activate")
                .count()
        };
        let before = activations(&host);
        press(window.window(), &key(slint::platform::Key::Escape));
        assert_eq!(
            activations(&host),
            before + 1,
            "the Panel is activated again"
        );
        assert!(
            !host.calls.borrow().contains(&"release"),
            "the keyboard stays with the Panel, not the Target"
        );
    });
}

/// Every window that holds a `SelectField` is served: the bridge is on, a list opens in its own window
/// and Esc answers the field.
fn serves<P>(make: impl FnOnce() -> P)
where
    P: ComponentHandle + 'static,
    for<'a> ui::DropdownBridge<'a>: slint::Global<'a, P>,
    for<'a> ui::SystemLook<'a>: slint::Global<'a, P>,
    for<'a> ui::Palette<'a>: slint::Global<'a, P>,
    for<'a> ui::Fonts<'a>: slint::Global<'a, P>,
{
    let parent = make();
    let dropdown = DetachedDropdown::new(popups(1.0));
    dropdown.bind(&parent, Restore::Parent, |_| false);
    let bridge = parent.global::<ui::DropdownBridge<'_>>();
    assert!(bridge.get_detached());
    bridge.invoke_open(1, "Field".into(), options(), 0, 20.0, 40.0, 180.0, 32.0);
    assert!(dropdown.is_open());
    let window = dropdown.window().expect("window");
    activated(&window);
    press(window.window(), &key(slint::platform::Key::Escape));
    assert!(!dropdown.is_open());
    let b = parent.global::<ui::DropdownBridge<'_>>();
    assert_eq!((b.get_answer_token(), b.get_answer_index()), (1, -1));
}

#[test]
fn every_window_with_a_select_field_can_be_served() {
    on_ui_thread(|| {
        serves(|| ui::PanelWindow::new().expect("panel"));
        serves(|| ui::SettingsPage::new().expect("settings"));
        serves(|| ui::ItemEditor::new().expect("item editor"));
        serves(|| ui::ListEditor::new().expect("list editor"));
        serves(|| ui::BoardEditor::new().expect("board editor"));
        serves(|| ui::ListManager::new().expect("list manager"));
        serves(|| ui::BoardManager::new().expect("board manager"));
    });
}

fn read_all(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).expect("dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            read_all(&path, out);
        } else if path.extension().is_some_and(|e| e == "slint" || e == "rs") {
            let text = std::fs::read_to_string(&path).expect("read");
            out.push((path.to_string_lossy().replace('\\', "/"), text));
        }
    }
}

#[test]
fn all_22_select_fields_are_detachable_and_their_windows_are_wired() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut ui_files = Vec::new();
    read_all(&root.join("snipdeck-ui/ui"), &mut ui_files);
    let count = |suffix: &str| {
        ui_files
            .iter()
            .filter(|(p, _)| p.ends_with(suffix))
            .map(|(_, t)| t.matches("SelectField {").count())
            .sum::<usize>()
    };
    // The windows the fields live in, each wired below. Gallery windows are not the app.
    let served = [
        ("/settings.slint", 10),
        ("/editors.slint", 6),
        ("/colours.slint", 2),
        ("/list_manager.slint", 1),
        ("/board_manager.slint", 1),
    ];
    for (file, n) in served {
        assert_eq!(count(file), n, "{file}");
    }
    assert_eq!(count("/gallery/forms.slint"), 2);
    let total: usize = ui_files
        .iter()
        .map(|(_, t)| t.matches("SelectField {").count())
        .sum();
    assert_eq!(
        total, 22,
        "a new SelectField: serve its window and update this list"
    );
    assert!(
        ui_files.iter().all(|(_, t)| !t.contains("may-detach")),
        "every field detaches where the host offers it: there is no per-field switch"
    );
    let mut rs_files = Vec::new();
    read_all(&root.join("snipdeck-app/src"), &mut rs_files);
    let uses = |suffix: &str, call: &str| {
        rs_files
            .iter()
            .filter(|(p, _)| p.ends_with(suffix))
            .map(|(_, t)| t.matches(call).count())
            .sum::<usize>()
    };
    assert_eq!(
        uses("/binding.rs", ".bind_on_windows("),
        1,
        "Panel (Colours)"
    );
    assert_eq!(
        uses("/settings_binding.rs", "serve_regular("),
        1,
        "Settings"
    );
    assert_eq!(
        uses("/editor_binding.rs", "serve_regular("),
        1,
        "item editor"
    );
    assert_eq!(
        uses("/main_binding.rs", "serve_regular("),
        3,
        "list editor, board editor, board manager"
    );
    assert_eq!(
        uses("/main_binding/list_manager.rs", "serve_regular("),
        1,
        "list manager"
    );
}
