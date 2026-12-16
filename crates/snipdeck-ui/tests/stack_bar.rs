//! The Panel's paste stack bar (SPEC 5.1): what it says before and after the first paste, where the Paste next
//! chord appears, and its Paste next button. Goldens: `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test stack_bar`, then look at every PNG.

use std::{cell::Cell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::ComponentHandle;
use snipdeck_ui::{
    PanelWindow,
    testing::{Frame, Harness, assert_golden},
};

#[path = "support/panel_fixture.rs"]
mod fixture;

const SIZE: (u32, u32) = (320, 560);
/// The middles of the three buttons of the bar's second row, in the 320 x 560 Panel: Back, Paste next, Restart.
const BACK: (f32, f32) = (30.0, 545.0);
const BUTTON: (f32, f32) = (97.0, 545.0);
const RESTART: (f32, f32) = (173.0, 545.0);

fn click(h: &Harness<PanelWindow>, (x, y): (f32, f32)) {
    use slint::{LogicalPosition, platform::PointerEventButton, platform::WindowEvent};
    let position = LogicalPosition::new(x, y);
    let window = h.component.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}

fn panel(dark: bool) -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, SIZE.0, SIZE.1);
    h.component.set_dark(dark);
    fixture::populate(&h.component);
    h.component.set_target_name("Outlook".into());
    h.component.set_stack_visible(true);
    h.component.set_stack_count(3);
    h.component.set_stack_next_title("Thanks, received".into());
    h
}

fn render(h: &Harness<PanelWindow>) -> Frame {
    h.render_settled()
}

/// The bar's states at the Panel's narrowest width: marked, pasting, long titles, no chord, a failed chord, no Target,
/// a long chord, dark.
/// Each golden is the whole Panel; the bar is the tinted strip at the bottom.
#[test]
fn the_bar_names_the_chord_before_and_while_a_stack_runs() {
    let h = panel(false);
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    assert_golden("panel-stack-ready-light", &render(&h));
    h.component.set_stack_running(true);
    h.component.set_stack_position(1);
    h.component.set_stack_next_title("Thanks, received".into());
    assert_golden("panel-stack-running-light", &render(&h));
    h.component
        .set_stack_next_title("A very long title that has to be cut short somewhere".into());
    assert_golden("panel-stack-running-long-light", &render(&h));
}

/// After the last marked item is pasted the bar says so, not "4 of 3" with an empty title.
#[test]
fn the_bar_after_the_last_item_says_all_pasted() {
    let h = panel(false);
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    h.component.set_stack_running(true);
    h.component.set_stack_position(3);
    h.component.set_stack_next_title("".into());
    assert_golden("panel-stack-done-light", &render(&h));
}

#[test]
fn the_bar_without_a_chord_offers_settings() {
    let h = panel(false);
    assert_golden("panel-stack-nochord-light", &render(&h));
    let opened = Rc::new(Cell::new(0));
    let seen = opened.clone();
    h.component
        .on_settings_requested(move || seen.set(seen.get() + 1));
    // The line is the second of the two, above the row of buttons.
    let at = (60.0, f32::from(u16::try_from(SIZE.1).unwrap_or(0)) - 35.0);
    let click = |h: &Harness<PanelWindow>| click(h, at);
    click(&h);
    assert_eq!(opened.get(), 1, "the no-chord line opens Settings");
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    let _ = render(&h);
    click(&h);
    assert_eq!(opened.get(), 1, "with a chord the line is only text");
}

#[test]
fn a_chord_that_did_not_register_says_so_and_opens_settings() {
    let h = panel(false);
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    h.component.set_stack_chord_failed(true);
    assert_golden("panel-stack-failed-light", &render(&h));
}

#[test]
fn without_a_target_the_paste_next_button_is_off() {
    let h = panel(false);
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    h.component.set_target_name("".into());
    assert_golden("panel-stack-notarget-light", &render(&h));
}

#[test]
fn the_paste_next_button_fires_only_with_a_target() {
    let h = panel(false);
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    let fired = Rc::new(Cell::new(0));
    let seen = fired.clone();
    h.component
        .on_stack_pasted_next(move || seen.set(seen.get() + 1));
    let _ = render(&h);
    click(&h, BUTTON);
    assert_eq!(fired.get(), 1);
    h.component.set_target_name("".into());
    let _ = render(&h);
    click(&h, BUTTON);
    assert_eq!(fired.get(), 1, "disabled: no click gets through");
}

#[test]
fn the_bar_with_a_long_chord_and_in_the_dark_theme() {
    let h = panel(false);
    h.component.set_stack_chord("Ctrl+Shift+Space".into());
    assert_golden("panel-stack-longchord-light", &render(&h));
    let h = panel(true);
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    h.component.set_stack_running(true);
    h.component.set_stack_next_title("Thanks, received".into());
    assert_golden("panel-stack-running-dark", &render(&h));
}

/// Back and Restart go back and start over only once something was pasted; Paste next is the middle button.
#[test]
fn back_and_restart_are_off_at_the_first_item_and_fire_after_it() {
    let h = panel(false);
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    let back = Rc::new(Cell::new(0));
    let restart = Rc::new(Cell::new(0));
    let (b, r) = (back.clone(), restart.clone());
    h.component.on_stack_back(move || b.set(b.get() + 1));
    h.component.on_stack_restart(move || r.set(r.get() + 1));
    let _ = render(&h);
    click(&h, BACK);
    click(&h, RESTART);
    assert_eq!((back.get(), restart.get()), (0, 0), "item 1: both are off");
    h.component.set_stack_running(true);
    h.component.set_stack_position(1);
    let _ = render(&h);
    click(&h, BACK);
    assert_eq!((back.get(), restart.get()), (1, 0));
    click(&h, RESTART);
    assert_eq!((back.get(), restart.get()), (1, 1));
}

/// The bar is two text lines and a row of buttons tall, and a chord line does not change that.
#[test]
fn the_bar_height_does_not_depend_on_the_chord() {
    let h = panel(false);
    let without = render(&h);
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    let with = render(&h);
    let tint = |f: &Frame, y: u32| f.pixel(2, y);
    // The strip is the run of rows above the bottom edge that wear the bar's tint at x = 2.
    let bar_height = |f: &Frame| {
        let bottom = tint(f, f.height - 2);
        (0..f.height - 1)
            .rev()
            .take_while(|y| tint(f, *y) == bottom)
            .count()
    };
    assert_eq!(
        bar_height(&with),
        63,
        "rows of tint above the window's 1 px bottom edge"
    );
    assert_eq!(bar_height(&with), bar_height(&without));
}

/// A screen reader hears why Paste next is off, not just that it is: the group's label carries the reason.
#[test]
fn the_group_label_says_why_paste_next_is_off() {
    let group = |h: &Harness<PanelWindow>, label: &str| {
        ElementHandle::find_by_accessible_label(&h.component, label)
            .find(|e| e.accessible_role() == Some(AccessibleRole::Groupbox))
            .is_some()
    };
    let with_target = "Paste stack, item 1 of 3, next: Thanks, received, into Outlook. Press Ctrl+Shift+U in your app to paste the next item";
    let h = panel(false);
    h.component.set_stack_chord("Ctrl+Shift+U".into());
    let _ = render(&h);
    assert!(
        group(&h, with_target),
        "with a Target there is no reason to give"
    );
    h.component.set_target_name("".into());
    let _ = render(&h);
    let without = "Paste stack, item 1 of 3, next: Thanks, received. Press Ctrl+Shift+U in your app to paste the next item. Switch to the app you want to paste into first";
    assert!(group(&h, without), "without one the label says what to do");
}

fn press_key(h: &Harness<PanelWindow>, text: slint::SharedString) {
    use slint::platform::WindowEvent;
    let window = h.component.window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Audit 5 M11: Clear (or End stack) takes the bar, and the button that held the keyboard focus, away. The keys go
/// back to the search field instead of nowhere.
#[test]
fn clearing_the_stack_with_the_keyboard_hands_the_focus_to_the_search_field() {
    use slint::platform::Key;
    let h = panel(false);
    let ended = Rc::new(Cell::new(0));
    let (e, weak) = (ended.clone(), h.component.as_weak());
    h.component.on_stack_ended(move || {
        e.set(e.get() + 1);
        if let Some(panel) = weak.upgrade() {
            panel.set_stack_visible(false);
        }
    });
    h.settle();
    // Walk the Tab stops, pressing Space on each one until the bar's Clear button ends the stack.
    for _ in 0..60 {
        if ended.get() > 0 {
            break;
        }
        press_key(&h, slint::SharedString::from(Key::Tab));
        h.settle();
        press_key(&h, " ".into());
        h.settle();
    }
    assert_eq!(ended.get(), 1, "Space on the Clear button ended the stack");
    assert!(
        h.component.get_search_focused(),
        "after the bar went, the keys are in the search field"
    );
}
