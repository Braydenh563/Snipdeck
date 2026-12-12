//! Blind test 4, the lows: each test pins one finding of `.claude/audit/blind4.md`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::Cell, rc::Rc};

use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::{OnboardingWindow, testing::Harness};

#[path = "support/mod.rs"]
mod support;
use support::{key, press};

#[path = "support/editor_fixture.rs"]
mod fixture;

/// L6: Esc on a later step of the tour neither goes back nor skips; on the first step it skips.
#[test]
fn l6_welcome_escape_does_not_step_back() {
    for (step, skips) in [(0, true), (2, false), (3, false)] {
        let h = Harness::new(OnboardingWindow::new, 560, 700);
        let ui = &h.component;
        fixture::onboarding(ui, step);
        h.settle();
        let back = Rc::new(Cell::new(false));
        let skip = Rc::new(Cell::new(false));
        let (b, s) = (back.clone(), skip.clone());
        ui.on_back_requested(move || b.set(true));
        ui.on_skip_requested(move || s.set(true));
        press(ui.window(), &key(Key::Escape));
        assert!(!back.get(), "step {step}: Esc went back");
        assert_eq!(skip.get(), skips, "step {step}: skip");
    }
}

/// L15: with Windows high contrast on, the Theme options are shown disabled.
#[test]
fn l15_theme_options_are_disabled_in_high_contrast() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    use snipdeck_ui::{SettingsPage, SystemLook, testing::Harness};
    for (hc, enabled) in [(false, true), (true, false)] {
        let h = Harness::new(SettingsPage::new, 640, 700);
        fixture::settings(&h.component);
        h.component.global::<SystemLook<'_>>().set_high_contrast(hc);
        h.settle();
        let light = ElementHandle::find_by_accessible_label(&h.component, "Light")
            .find(|e| e.accessible_role() == Some(AccessibleRole::RadioButton))
            .expect("Light radio");
        assert_eq!(light.accessible_enabled(), Some(enabled), "hc {hc}");
    }
}

use snipdeck_ui::layout::focus_label;

/// L11: choosing a section in "Jump to a section" shows that section and puts the keyboard on its first control,
/// never on a Reset button (the finding) and not back in the field (which scrolled the page back to it).
#[test]
fn l11_jump_to_a_section_puts_the_focus_on_its_first_control() {
    use i_slint_backend_testing::ElementHandle;
    use snipdeck_ui::{SettingsPage, testing::Harness};
    let h = Harness::new(SettingsPage::new, 640, 700);
    fixture::settings(&h.component);
    h.settle();
    let w = h.component.window();
    // Search settings has the focus on open; Tab goes to "Jump to a section".
    press(w, &key(Key::Tab));
    h.settle();
    assert_eq!(focus_label(w), "Jump to a section");
    // The third row is "Panel layout"; its first control is "Panel width".
    for k in [Key::DownArrow, Key::DownArrow, Key::DownArrow, Key::Return] {
        press(w, &key(k));
        h.settle();
    }
    h.settle();
    assert_eq!(focus_label(w), "Panel width", "after the jump");
    let y = ElementHandle::find_by_accessible_label(&h.component, "Panel width")
        .next()
        .map(|e| e.absolute_position().y);
    assert!(
        y.is_some_and(|y| (0.0..260.0).contains(&y)),
        "Panel layout is at the top of the page after the jump: {y:?}"
    );
}

/// L11 follow-up: the jump stays where it went. The window is short, so "Privacy" (a middle section) is far below
/// the fold and the page has room to scroll past it: a scroll back to the field would be seen as the section far down.
#[test]
fn l11_a_jump_is_not_scrolled_back_to_the_field() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    use snipdeck_ui::{SettingsPage, testing::Harness};
    let h = Harness::new(SettingsPage::new, 640, 420);
    fixture::settings(&h.component);
    h.settle();
    let w = h.component.window();
    // The page builds only what is near the viewport: the first control of Privacy is not there before the jump.
    let section_y = || {
        ElementHandle::find_by_accessible_label(&h.component, "Keep what you copy in Recent")
            .next()
            .map(|e| e.absolute_position().y)
    };
    assert_eq!(section_y(), None, "Privacy starts below the fold");
    press(w, &key(Key::Tab));
    h.settle();
    assert_eq!(focus_label(w), "Jump to a section");
    // Open the list and pick its "Privacy" row (by its default action: the open list is a window of its own).
    press(w, &key(Key::Return));
    h.settle();
    let row = ElementHandle::find_by_accessible_label(&h.component, "Privacy")
        .find(|e| e.accessible_role() == Some(AccessibleRole::ListItem))
        .expect("the open list has a Privacy row");
    row.invoke_accessible_default_action();
    h.settle();
    h.settle();
    assert_eq!(
        focus_label(w),
        "Keep what you copy in Recent",
        "after the jump"
    );
    let after = section_y();
    assert!(
        after.is_some_and(|y| (0.0..260.0).contains(&y)),
        "Privacy is at the top of the page after the jump: {after:?}"
    );
}

/// Carry-lows: every row of "Jump to a section" lands the keyboard on a real control of that section: not in the
/// field, not on a Reset button, not on nothing (`layout::land_on_first_control` walks on from a mark, so a section
/// whose first row had no control would land in the next one).
#[test]
fn every_settings_section_jump_lands_on_a_control() {
    use i_slint_backend_testing::{AccessibleRole, ElementHandle};
    use snipdeck_ui::{SettingsPage, testing::Harness};
    let open_list = |h: &Harness<SettingsPage>| {
        let w = h.component.window();
        press(w, &key(Key::Tab));
        h.settle();
        assert_eq!(focus_label(w), "Jump to a section");
        press(w, &key(Key::Return));
        h.settle();
    };
    // The options of the "Jump to a section" select in settings.slint, in order.
    let sections = [
        "Shortcuts",
        "Appearance",
        "Panel layout",
        "Opening the Panel",
        "Privacy",
        "Programs",
        "Typing",
        "Backups and your data",
        "Support",
    ];
    for name in sections {
        let h = Harness::new(SettingsPage::new, 640, 420);
        fixture::settings(&h.component);
        h.settle();
        open_list(&h);
        let row = ElementHandle::find_by_accessible_label(&h.component, name)
            .find(|e| e.accessible_role() == Some(AccessibleRole::ListItem))
            .unwrap_or_else(|| panic!("no {name:?} row"));
        row.invoke_accessible_default_action();
        h.settle();
        h.settle();
        let landed = focus_label(h.component.window());
        assert!(
            !landed.is_empty()
                && landed != "Jump to a section"
                && landed != "Search settings"
                && landed != name
                && !landed.starts_with("Help: ")
                && !landed.starts_with("Reset"),
            "{name}: the jump landed on {landed:?}"
        );
    }
}

/// L10 helpers: the Panel with 20 numbered rows, `sel` selected, in the given layout.
fn l10_panel(
    layout: snipdeck_ui::PanelLayout,
    sel: i32,
) -> snipdeck_ui::testing::Harness<snipdeck_ui::PanelWindow> {
    use snipdeck_ui::PanelWindow;
    #[path = "support/panel_fixture.rs"]
    mod panel_fixture;
    let h = Harness::new(PanelWindow::new, 320, 600);
    panel_fixture::populate(&h.component);
    h.component.set_layout(layout);
    panel_fixture::set_rows(&h.component, panel_fixture::numbered_rows(20));
    h.component.set_selected_index(sel);
    h.settle();
    h
}

/// Bottom edge of the lowest `ItemCard`, and of the list viewport.
fn l10_edges(ui: &snipdeck_ui::PanelWindow) -> (f32, f32) {
    use i_slint_backend_testing::ElementHandle;
    let last = ElementHandle::find_by_element_type_name(ui, "ItemCard")
        .map(|e| e.absolute_position().y + e.size().height)
        .fold(0.0_f32, f32::max);
    let viewport = ElementHandle::find_by_accessible_label(ui, "Items")
        .next()
        .expect("list");
    (
        last,
        viewport.absolute_position().y + viewport.size().height,
    )
}

fn l10_toast_top(ui: &snipdeck_ui::PanelWindow) -> f32 {
    use i_slint_backend_testing::ElementHandle;
    ElementHandle::find_by_element_type_name(ui, "Toast")
        .next()
        .expect("toast")
        .absolute_position()
        .y
}

/// L10: with the last row selected (the item just added), the toast does not cover it.
#[test]
fn l10_the_toast_does_not_cover_the_row_just_added() {
    let h = l10_panel(snipdeck_ui::PanelLayout::List, 19);
    h.component.set_toast_text("Saved to Work".into());
    h.settle();
    h.settle();
    let (last, vb) = l10_edges(&h.component);
    let top = l10_toast_top(&h.component);
    assert!(
        last <= top,
        "the toast covers the row: {last} > {top}; list bottom {vb}"
    );
}

/// L10: once the toast is gone the list does not keep a blank band under the last row.
#[test]
fn l10_no_blank_band_after_the_toast_clears() {
    let h = l10_panel(snipdeck_ui::PanelLayout::List, 19);
    h.component.set_toast_text("Saved to Work".into());
    h.settle();
    h.settle();
    h.component.set_toast_text("".into());
    h.settle();
    h.settle();
    let (last, list_bottom) = l10_edges(&h.component);
    assert!(
        list_bottom - last < 16.0,
        "blank band of {} px under the last row",
        list_bottom - last
    );
}

/// L10, Cards: the item just added sits in the last row group, which may be the left tile of a pair.
#[test]
fn l10_cards_the_toast_clears_the_last_group() {
    let h = l10_panel(snipdeck_ui::PanelLayout::Cards, 18);
    h.component.set_toast_text("Saved to Work".into());
    h.settle();
    h.settle();
    let (last, _) = l10_edges(&h.component);
    let top = l10_toast_top(&h.component);
    assert!(last <= top, "the toast covers the row: {last} > {top}");
}
