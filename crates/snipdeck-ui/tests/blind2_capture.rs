//! Blind user test 2, templates and capture (`.claude/audit/blind2.md` H6). The quick box of the Panel
//! is driven with real key events; the frozen clock never moves on its own.

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::RefCell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, ElementRoot};
use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::{OnboardingWindow, PanelWindow, testing::Harness};

#[path = "support/mod.rs"]
mod support;
use support::{chord, key, press};

#[path = "support/editor_fixture.rs"]
mod editor;
#[path = "support/panel_fixture.rs"]
mod panel_fx;

/// The Panel with its quick box open, and the texts it was asked to save.
fn quick_box() -> (Harness<PanelWindow>, Rc<RefCell<Vec<String>>>) {
    let h = Harness::new(PanelWindow::new, 320, 560);
    panel_fx::populate(&h.component);
    h.component.set_selected_index(0);
    h.settle();
    let saved: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = Rc::clone(&saved);
    h.component.on_is_multi_line(|t| t.contains('\n'));
    h.component
        .on_quick_add_requested(move |text, _, _, _| log.borrow_mut().push(text.to_string()));
    h.component
        .set_quick_add_request(h.component.get_quick_add_request() + 1);
    h.settle();
    (h, saved)
}

// H6: Enter saves a one-line item; once the box holds a second line Enter is a new line, and Ctrl+Enter saves.
#[test]
fn enter_saves_one_line_but_is_a_new_line_in_several() {
    let (h, saved) = quick_box();
    let w = h.component.window();
    support::type_text(w, "Kind regards");
    press(w, &key(Key::Return));
    h.settle();
    assert_eq!(*saved.borrow(), ["Kind regards"], "Enter saved one line");

    h.component
        .set_quick_add_request(h.component.get_quick_add_request() + 1);
    h.settle();
    support::type_text(w, "Best,");
    chord(w, &[Key::Shift], &key(Key::Return));
    support::type_text(w, "Sam");
    press(w, &key(Key::Return));
    h.settle();
    assert_eq!(
        saved.borrow().len(),
        1,
        "Enter in a two-line box saved nothing"
    );
    support::type_text(w, "!");
    chord(w, &[Key::Control], &key(Key::Return));
    h.settle();
    assert_eq!(
        saved.borrow().get(1).map(String::as_str),
        Some("Best,\nSam\n!"),
        "Ctrl+Enter saved all the lines: {:?}",
        saved.borrow()
    );
}

/// Every distinct label or description on the window that contains `part` (the query repeats elements).
fn texts_with(ui: &impl ElementRoot, part: &str) -> Vec<String> {
    let mut found: Vec<String> = ElementQuery::from_root(ui)
        .match_descendants()
        .find_all()
        .into_iter()
        .flat_map(|e| {
            [
                e.accessible_label().map(|l| l.to_string()),
                e.accessible_description().map(|l| l.to_string()),
            ]
        })
        .flatten()
        .filter(|l| l.contains(part))
        .collect();
    found.sort();
    found.dedup();
    found
}

// M3: an empty search does not announce "N matches in all boards" (every item is not a match); a query does.
#[test]
fn an_empty_search_gives_no_count() {
    let h = Harness::new(PanelWindow::new, 320, 560);
    panel_fx::populate(&h.component);
    h.component.set_selected_index(0);
    h.settle();
    chord(h.component.window(), &[Key::Control], "f");
    h.settle();
    assert_eq!(
        texts_with(&h.component, "in all boards"),
        Vec::<String>::new(),
        "no count while the query is empty"
    );
    h.component.set_query("a".into());
    h.settle();
    assert_eq!(
        texts_with(&h.component, "in all boards").len(),
        1,
        "a query is counted"
    );
}

// L9: the Welcome tour names the real place of Import, and says what each of the four shortcuts does.
#[test]
fn the_welcome_tour_names_import_and_explains_the_shortcuts() {
    let h = Harness::new(OnboardingWindow::new, 560, 760);
    editor::onboarding(&h.component, 0);
    assert_eq!(
        texts_with(&h.component, "under Backups and your data").len(),
        1,
        "Import is under Backups and your data"
    );
    assert_eq!(texts_with(&h.component, "under Import").len(), 0);
    editor::onboarding(&h.component, 1);
    for part in [
        "Brings the Panel up",
        "finds an item and pastes it",
        "Saves what you copied last",
        "Pastes the next item of the paste stack",
    ] {
        assert_eq!(texts_with(&h.component, part).len(), 1, "{part}");
    }
}

// M6: choosing Template in the quick box shows how a blank is written.
#[test]
fn the_quick_box_shows_the_blank_syntax_once_template_is_chosen() {
    let (h, _saved) = quick_box();
    let hint = "Use {field:Name} for a blank to fill in each time.";
    assert_eq!(
        texts_with(&h.component, hint).len(),
        0,
        "not for plain text"
    );
    let template = ElementHandle::find_by_accessible_label(&h.component, "Template")
        .find(|e| e.accessible_role() == Some(AccessibleRole::RadioButton))
        .expect("the Template choice");
    let y_before = template.absolute_position().y;
    template.invoke_accessible_default_action();
    h.settle();
    assert_eq!(
        texts_with(&h.component, hint).len(),
        1,
        "the syntax is shown"
    );
    // The hint sits under the Kind row: the choice just clicked does not move out from under the pointer.
    let y_after = ElementHandle::find_by_accessible_label(&h.component, "Template")
        .find(|e| e.accessible_role() == Some(AccessibleRole::RadioButton))
        .expect("the Template choice")
        .absolute_position()
        .y;
    assert!(
        (y_after - y_before).abs() < 0.5,
        "the Kind row moved from y {y_before} to {y_after} when the hint appeared"
    );
}

// M6: Text chosen but the text has a blank: the box offers to make it a template, and the button does.
#[test]
fn a_blank_in_text_offers_to_make_it_a_template() {
    let (h, _saved) = quick_box();
    h.component
        .on_detect_kind(|t| if t.contains("{field:") { 2 } else { 0 });
    let w = h.component.window();
    support::type_text(w, "Hi {field:Name}");
    ElementHandle::find_by_accessible_label(&h.component, "Text")
        .find(|e| e.accessible_role() == Some(AccessibleRole::RadioButton))
        .expect("the Text choice")
        .invoke_accessible_default_action();
    h.settle();
    let offer = "Make it a template";
    assert_eq!(texts_with(&h.component, offer).len(), 1, "the offer shows");
    ElementHandle::find_by_accessible_label(&h.component, offer)
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .expect("the button")
        .invoke_accessible_default_action();
    h.settle();
    assert_eq!(
        texts_with(&h.component, offer).len(),
        0,
        "the offer is gone"
    );
    assert_eq!(
        texts_with(&h.component, "Use {field:Name} for a blank").len(),
        1,
        "it is a template now"
    );
}

// Blind test 3 Low: code typed in the quick box is drawn in the code font, as in the editor. The same
// "iiiiiiiiii" is narrower in the proportional font than in the monospace one, so the ink of the field's
// first line reaches further right.
#[test]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "pixel positions of a small test window are small and positive"
)]
fn code_in_the_quick_box_is_drawn_in_a_monospace_font() {
    let ink_right = |kind: i32| {
        let (h, _saved) = quick_box();
        h.component.on_detect_kind(move |_| kind);
        support::type_text(h.component.window(), "iiiiiiiiiiiiiiii");
        let frame = h.render_settled();
        let field = ElementHandle::find_by_accessible_label(&h.component, "New item")
            .find(|e| e.accessible_role() == Some(AccessibleRole::TextInput))
            .expect("the box's text field");
        let (pos, size) = (field.absolute_position(), field.size());
        let scale = h.component.window().scale_factor();
        let left = (pos.x * scale) as u32;
        let right_edge = ((pos.x + size.width) * scale) as u32;
        let top = (pos.y * scale) as u32;
        let bottom = ((pos.y + size.height.min(30.0)) * scale) as u32;
        let mut right = 0;
        for row in top..bottom.min(frame.height) {
            for col in left..right_edge.min(frame.width) {
                let [red, green, blue] = frame.pixel(col, row);
                if u32::from(red) + u32::from(green) + u32::from(blue) < 300 {
                    right = right.max(col);
                }
            }
        }
        right
    };
    let (code, plain) = (ink_right(3), ink_right(0));
    assert!(
        code > plain + 10,
        "the Code kind uses the monospace font: ink ends at {code} (Code) vs {plain} (Text)"
    );
}
