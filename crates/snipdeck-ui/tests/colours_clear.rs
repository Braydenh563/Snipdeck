//! The Colours tab's bulk actions (owner playtest 2026-12-20, #17): "Clear" beside Recently used and "Remove all"
//! beside Saved. Each is there only when its section has colours, sits inside the Panel and reports its click. Time
//! is never read.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::Cell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{ComponentHandle, ModelRc, VecModel, platform::WindowEvent};
use snipdeck_ui::{ColourFormatRow, ColourState, ColourSwatch, PanelWindow, testing::Harness};

#[path = "support/panel_fixture.rs"]
mod fixture;

const WIDTH: u32 = 260;
const WIDTH_PX: f32 = 260.0;

fn open() -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, WIDTH, 900);
    fixture::populate(&h.component);
    h.component.set_colours_available(true);
    h.component.invoke_open_colours();
    h
}

fn swatches(n: u8) -> ModelRc<ColourSwatch> {
    let chips: Vec<ColourSwatch> = (0..n)
        .map(|i| ColourSwatch {
            color: slint::Color::from_rgb_u8(i * 20, 80, 200),
            hex: format!("#{:02x}50c8", i * 20).into(),
            label: format!("#{:02x}50c8", i * 20).into(),
            translucent: false,
        })
        .collect();
    ModelRc::new(VecModel::from(chips))
}

fn click_swatch(h: &Harness<PanelWindow>, label: &'static str) {
    let chip = ElementQuery::from_root(&h.component)
        .match_predicate(move |e| e.accessible_label().as_deref() == Some(label))
        .find_first()
        .expect("a saved swatch");
    let (at, size) = (chip.absolute_position(), chip.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed {
            position,
            button: slint::platform::PointerEventButton::Left,
        },
        WindowEvent::PointerReleased {
            position,
            button: slint::platform::PointerEventButton::Left,
        },
    ] {
        h.component.window().dispatch_event(event);
    }
    h.settle();
}

fn press_on(h: &Harness<PanelWindow>, key: slint::platform::Key) {
    let text: slint::SharedString = char::from(key).to_string().into();
    h.component
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    h.component
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

/// The button names how many colours it takes (the strip shows 24, the list may hold more).
const REMOVE_ALL: &str = "Remove all 2 saved colours";

fn buttons(h: &Harness<PanelWindow>, label: &'static str) -> Vec<ElementHandle> {
    ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::Button)
        .match_predicate(move |e| e.accessible_label().as_deref() == Some(label))
        .find_all()
}

#[test]
fn clear_and_remove_all_show_only_with_colours_fit_the_panel_and_report_their_click() {
    let h = open();
    let state = h.component.global::<ColourState<'_>>();
    let _ = h.render_settled();
    assert_eq!(buttons(&h, "Clear").len(), 0, "no recents: no Clear");
    let remove_buttons = |h: &Harness<PanelWindow>| {
        ElementQuery::from_root(&h.component)
            .match_accessible_role(AccessibleRole::Button)
            .match_predicate(|e| {
                e.accessible_label()
                    .is_some_and(|l| l.starts_with("Remove"))
            })
            .find_all()
            .len()
    };
    assert_eq!(remove_buttons(&h), 0, "nothing saved: no Remove all");

    state.set_recents(swatches(3));
    state.set_saved(swatches(2));
    state.set_saved_count(2);
    let (cleared, removed) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let c = Rc::clone(&cleared);
    state.on_recents_cleared(move || c.set(c.get() + 1));
    let r = Rc::clone(&removed);
    state.on_saved_cleared(move || r.set(r.get() + 1));
    let _ = h.render_settled();

    for (label, tip) in [
        ("Clear", "Clear the recently used colours"),
        (REMOVE_ALL, "Move every colour saved here to the Trash"),
    ] {
        let found = buttons(&h, label);
        assert_eq!(found.len(), 1, "one {label}");
        let b = &found[0];
        let (at, size) = (b.absolute_position(), b.size());
        assert!(
            at.x >= 0.0 && at.x + size.width <= WIDTH_PX && size.height >= 24.0,
            "{label} lies in the Panel and is 24px tall or more: {at:?} {size:?}"
        );
        assert_eq!(b.accessible_description().as_deref(), Some(tip), "{label}");
        b.invoke_accessible_default_action();
    }
    assert_eq!((cleared.get(), removed.get()), (1, 1));
}

/// The button states how many colours the list holds, not how many swatches the strip draws.
#[test]
fn remove_all_names_the_whole_count() {
    let h = open();
    let state = h.component.global::<ColourState<'_>>();
    state.set_saved(swatches(3));
    state.set_saved_count(37);
    let _ = h.render_settled();
    assert_eq!(buttons(&h, "Remove all 37 saved colours").len(), 1);
    state.set_saved_count(1);
    let _ = h.render_settled();
    assert_eq!(buttons(&h, "Remove 1 saved colour").len(), 1);
}

/// Review (ux-auditor): in a 260px Panel at 150% text with a long count in the longest languages the action drops under
/// the title, so the title keeps its room and the button its whole label.
#[test]
fn the_remove_all_label_leaves_the_saved_title_readable_when_narrow_large_and_translated() {
    for lang in ["", "de", "fr"] {
        // The source language needs no selecting before any other was selected.
        let selected = slint::select_bundled_translation(lang);
        assert!(selected.is_ok() || lang.is_empty(), "{lang}: {selected:?}");
        let h = open();
        h.component
            .global::<snipdeck_ui::SystemLook<'_>>()
            .set_text_scale(1.5);
        let state = h.component.global::<ColourState<'_>>();
        state.set_saved(swatches(3));
        state.set_saved_count(1234);
        let _ = h.render_settled();
        let buttons: Vec<_> = ElementQuery::from_root(&h.component)
            .match_accessible_role(AccessibleRole::Button)
            .match_predicate(|e| {
                e.accessible_label().is_some_and(|l| {
                    l.contains("1234")
                        && (l.contains("saved")
                            || l.contains("gespeicherten")
                            || l.contains("enregistrées"))
                })
            })
            .find_all();
        assert_eq!(buttons.len(), 1, "{lang}: one Remove all, named in full");
        let b = &buttons[0];
        let title = ElementQuery::from_root(&h.component)
            .match_predicate(move |e| {
                e.accessible_label().is_some_and(|l| {
                    l == "Saved" || l == "Gespeichert" || l == "Enregistrées" || l == "Enregistrés"
                })
            })
            .find_all();
        let w = title.first().map_or(0.0, |t| t.size().width);
        assert!(title.len() == 1, "{lang}: the Saved title is there");
        assert!(w >= 60.0, "{lang}: the title keeps {w}px");
        let at = b.absolute_position();
        assert!(
            at.x >= 0.0 && at.x + b.size().width <= WIDTH_PX,
            "{lang}: the button lies in the Panel: {at:?} {:?}",
            b.size()
        );
    }
    slint::select_bundled_translation("").ok();
}

/// Remove all takes its own button away with the last saved colour: the keyboard must land on a stop that is still
/// there (review of #17), here the format rows, where Enter uses the first row.
#[test]
fn after_remove_all_the_keyboard_is_on_the_format_rows() {
    let h = open();
    let state = h.component.global::<ColourState<'_>>();
    state.set_saved(swatches(2));
    state.set_saved_count(2);
    state.set_formats(ModelRc::new(VecModel::from(vec![ColourFormatRow {
        label: "HEX".into(),
        value: "#0050c8".into(),
        is_default: true,
        can_be_default: true,
    }])));
    let weak = h.component.as_weak();
    state.on_saved_cleared(move || {
        let ui = weak.unwrap();
        ui.global::<ColourState<'_>>().set_saved(swatches(0));
        ui.global::<ColourState<'_>>().set_saved_count(0);
    });
    let used = Rc::new(Cell::new(-1));
    let u = Rc::clone(&used);
    state.on_format_used(move |i| u.set(i));
    let _ = h.render_settled();

    buttons(&h, REMOVE_ALL)[0].invoke_accessible_default_action();
    let _ = h.render_settled();
    assert_eq!(buttons(&h, REMOVE_ALL).len(), 0, "the button went");
    for event in [
        WindowEvent::KeyPressed { text: "\n".into() },
        WindowEvent::KeyReleased { text: "\n".into() },
    ] {
        h.component.window().dispatch_event(event);
    }
    assert_eq!(used.get(), 0, "Enter reached the first format row");
}

/// Audit 6 row 80: a held Delete on a swatch removes one colour, not one per repeat.
#[test]
fn holding_delete_on_a_swatch_removes_one_colour() {
    let h = open();
    let state = h.component.global::<ColourState<'_>>();
    state.set_saved(swatches(3));
    state.set_saved_count(3);
    let removed = Rc::new(Cell::new(0));
    let r = Rc::clone(&removed);
    state.on_swatch_removed(move |_, _| r.set(r.get() + 1));
    let _ = h.render_settled();
    // A click on the second swatch puts the keyboard on the saved strip.
    click_swatch(&h, "#1450c8");
    let delete: slint::SharedString = char::from(slint::platform::Key::Delete).to_string().into();
    for event in [
        WindowEvent::KeyPressed {
            text: delete.clone(),
        },
        WindowEvent::KeyPressRepeated {
            text: delete.clone(),
        },
        WindowEvent::KeyPressRepeated {
            text: delete.clone(),
        },
        WindowEvent::KeyReleased {
            text: delete.clone(),
        },
    ] {
        h.component.window().dispatch_event(event);
    }
    assert_eq!(removed.get(), 1);
}

/// Audit 6 row 81: deleting the last saved colour by key takes its grid away; the keyboard goes on to the format rows.
#[test]
fn after_deleting_the_last_saved_colour_the_keyboard_is_on_the_format_rows() {
    let h = open();
    let state = h.component.global::<ColourState<'_>>();
    state.set_saved(swatches(1));
    state.set_saved_count(1);
    state.set_formats(ModelRc::new(VecModel::from(vec![ColourFormatRow {
        label: "HEX".into(),
        value: "#0050c8".into(),
        is_default: true,
        can_be_default: true,
    }])));
    let weak = h.component.as_weak();
    state.on_swatch_removed(move |_, _| {
        let ui = weak.unwrap();
        ui.global::<ColourState<'_>>().set_saved(swatches(0));
        ui.global::<ColourState<'_>>().set_saved_count(0);
    });
    let used = Rc::new(Cell::new(-1));
    let u = Rc::clone(&used);
    state.on_format_used(move |i| u.set(i));
    let _ = h.render_settled();
    click_swatch(&h, "#0050c8");
    press_on(&h, slint::platform::Key::Delete);
    let _ = h.render_settled();
    press_on(&h, slint::platform::Key::Return);
    assert_eq!(used.get(), 0, "Enter reached the first format row");
}

/// A Remove all that moved nothing (a failed move) leaves the button and the keyboard where they were.
#[test]
fn a_remove_all_that_changes_nothing_keeps_the_keyboard_off_the_format_rows() {
    let h = open();
    let state = h.component.global::<ColourState<'_>>();
    state.set_saved(swatches(2));
    state.set_saved_count(2);
    state.set_formats(ModelRc::new(VecModel::from(vec![ColourFormatRow {
        label: "HEX".into(),
        value: "#0050c8".into(),
        is_default: true,
        can_be_default: true,
    }])));
    let used = Rc::new(Cell::new(-1));
    let u = Rc::clone(&used);
    state.on_format_used(move |i| u.set(i));
    let _ = h.render_settled();

    buttons(&h, REMOVE_ALL)[0].invoke_accessible_default_action();
    h.settle();
    assert_eq!(
        buttons(&h, REMOVE_ALL).len(),
        1,
        "the colours are still there"
    );
    for event in [
        WindowEvent::KeyPressed { text: "\n".into() },
        WindowEvent::KeyReleased { text: "\n".into() },
    ] {
        h.component.window().dispatch_event(event);
    }
    assert_eq!(used.get(), -1, "Enter did not reach a format row");
}

/// A button let go of here that was pressed in another window (Windows sends the release here), or a second release.
#[test]
fn a_release_without_a_press_uses_no_colour() {
    let h = open();
    let state = h.component.global::<ColourState<'_>>();
    state.set_saved(swatches(2));
    state.set_saved_count(2);
    state.set_formats(ModelRc::new(VecModel::from(vec![ColourFormatRow {
        label: "HEX".into(),
        value: "#0050c8".into(),
        is_default: true,
        can_be_default: true,
    }])));
    let used = Rc::new(Cell::new(0));
    let u = Rc::clone(&used);
    state.on_swatch_used(move |_, _| u.set(u.get() + 1));
    let u = Rc::clone(&used);
    state.on_format_used(move |_| u.set(u.get() + 1));
    let u = Rc::clone(&used);
    state.on_surface_moved(move |_, _, done| u.set(u.get() + i32::from(done)));
    let _ = h.render_settled();
    let button = slint::platform::PointerEventButton::Left;
    let window = h.component.window();
    for label in ["#1450c8", "HEX, #0050c8", "Saturation and brightness"] {
        let target = ElementQuery::from_root(&h.component)
            .match_predicate(move |e| e.accessible_label().as_deref() == Some(label))
            .find_first()
            .expect(label);
        let (at, size) = (target.absolute_position(), target.size());
        let position =
            slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        used.set(0);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        assert_eq!(used.get(), 0, "no press at all: {label}");
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        assert_eq!(used.get(), 1, "a click: {label}");
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        assert_eq!(used.get(), 1, "a second release: {label}");
    }
}
