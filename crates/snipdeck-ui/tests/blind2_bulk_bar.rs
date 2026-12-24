//! Blind test 2, H9: with several items selected the Main window's bulk bar cut its own labels ("3 sele…", "Move to
//! l…", a tag icon with "…") in a 508 px bar. A button is either whole (label drawn at its natural width) or an icon
//! with its name as tooltip: never a label ending in "…".

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "geometry of a test frame"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use i_slint_core::{
    accessibility::AccessibleStringProperty,
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{ComponentHandle, ModelRc, VecModel, platform::Key};
use snipdeck_ui::{MainSection, MainWindow, SystemLook, testing::Harness};

#[path = "support/main_fixture.rs"]
mod fixture;
#[path = "support/mod.rs"]
mod support;
use support::{key, press, type_text};

const LABELS: [&str; 4] = ["Move to list…", "Tags…", "Pin", "Move to Trash"];

fn bulk_window(width: u32, scale: f32) -> Harness<MainWindow> {
    let h = Harness::new(MainWindow::new, width, 640);
    h.component.global::<SystemLook<'_>>().set_text_scale(scale);
    let _ = fixture::populate(&h.component);
    let rows: Vec<_> = fixture::sample_rows().into_iter().take(3).collect();
    fixture::set_rows(&h.component, rows);
    h.component.set_section(MainSection::List);
    h.component.set_section_index(1);
    h.component.set_selected_count(3);
    let _ = h.render_settled();
    h
}

/// The width of the drawn label inside the bulk-bar button called `name`, if it draws one.
fn label_width(h: &Harness<MainWindow>, name: &str) -> Option<f32> {
    let button = ElementHandle::find_by_accessible_label(&h.component, name)
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .unwrap_or_else(|| panic!("no button {name:?}"));
    let (bp, bs) = (button.absolute_position(), button.size());
    ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(AccessibleRole::Text)
        .find_all()
        .into_iter()
        .filter(|t| t.accessible_label().as_deref() == Some(name))
        .find(|t| {
            let p = t.absolute_position();
            p.x >= bp.x && p.x <= bp.x + bs.width && p.y >= bp.y && p.y <= bp.y + bs.height
        })
        .map(|t| t.size().width)
}

#[test]
fn a_bulk_bar_button_shows_its_whole_label_or_no_label() {
    for scale in [1.0_f32, 1.5] {
        let wide = bulk_window((1700.0 * scale) as u32, scale);
        let natural: Vec<f32> = LABELS
            .iter()
            .map(|l| {
                label_width(&wide, l).unwrap_or_else(|| panic!("no label {l:?} in a wide bar"))
            })
            .collect();
        for width in [740_u32, 860, 1040] {
            let width = (width as f32 * scale) as u32;
            let h = bulk_window(width, scale);
            for (label, full) in LABELS.iter().zip(&natural) {
                if let Some(w) = label_width(&h, label) {
                    assert!(
                        w >= full - 0.5,
                        "{width} px, {scale}x: {label:?} is drawn {w:.0} px wide, its text needs {full:.0}"
                    );
                }
            }
        }
    }
}

/// Role and label of what has the keyboard focus: the nearest accessible ancestor of the focus holder.
fn focus_name(h: &Harness<MainWindow>) -> (String, String) {
    let mut cur: Option<ItemRc> = WindowInner::from_pub(h.component.window())
        .focus_item
        .borrow()
        .upgrade();
    while let Some(i) = cur {
        if i.is_accessible() {
            let label = i
                .accessible_string_property(AccessibleStringProperty::Label)
                .unwrap_or_default();
            return (format!("{:?}", i.accessible_role()), label.to_string());
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    (String::new(), String::new())
}

fn button(h: &Harness<MainWindow>, name: &str) -> ElementHandle {
    ElementHandle::find_by_accessible_label(&h.component, name)
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .unwrap_or_else(|| panic!("no button {name:?}"))
}

/// H9: Tag > "New tag…" > a name > Enter left the popup open with the focus nowhere (the field that held it was gone):
/// Escape, Delete and Ctrl+Z reached nothing. The focus stays in the popup, Escape closes it and puts the focus back on
/// the Tags… button.
#[test]
fn creating_a_tag_in_the_bulk_popup_keeps_the_focus_and_escape_closes_it() {
    let h = bulk_window(1040, 1.0);
    let w = h.component.window();
    let tags = fixture::tags();
    h.component
        .set_tag_choices(ModelRc::new(VecModel::from(tags.clone())));
    button(&h, "Tags…").invoke_accessible_default_action();
    h.settle();
    assert!(h.component.get_menu_open(), "the Tags popup is open");
    button(&h, "New tag…").invoke_accessible_default_action();
    h.settle();
    type_text(w, "urgent");
    press(w, &key(Key::Return));
    h.settle();
    // The host created the tag and offers it.
    let mut more = tags;
    more.push(more[0].clone());
    h.component
        .set_tag_choices(ModelRc::new(VecModel::from(more)));
    h.settle();
    assert_eq!(
        focus_name(&h),
        ("List".to_string(), "Tags".to_string()),
        "the focus is in the popup after the tag was made"
    );
    press(w, &key(Key::Escape));
    h.settle();
    assert!(!h.component.get_menu_open(), "Escape closes the popup");
    assert_eq!(
        focus_name(&h),
        ("Button".to_string(), "Tags…".to_string()),
        "the focus is back on the Tags… button"
    );
}

/// With room to spare the buttons keep their labels (the icon-only form is for a narrow bar only).
#[test]
fn a_roomy_bar_keeps_every_label() {
    for (width, scale) in [(1300_u32, 1.0_f32), (1700, 1.0), (2550, 1.5)] {
        let h = bulk_window(width, scale);
        for label in LABELS {
            assert!(
                label_width(&h, label).is_some(),
                "{width} px, {scale}x: {label:?} lost its label in a roomy bar"
            );
        }
    }
}

/// Blind test 3: with some of the selected items pinned, the Pin button says it pins them all.
#[test]
fn a_mixed_pin_selection_says_pin_all() {
    let h = bulk_window(1300, 1.0);
    h.component.set_selection_some_pinned(true);
    let _ = h.render_settled();
    assert!(
        label_width(&h, "Pin all").is_some(),
        "mixed selection: Pin all"
    );
    h.component.set_selection_all_pinned(true);
    let _ = h.render_settled();
    assert!(label_width(&h, "Unpin").is_some(), "all pinned: Unpin");
}
