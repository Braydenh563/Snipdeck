//! Audit round 7: the Picker at the width the app gives it.
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code"
)]

use i_slint_backend_testing::{AccessibleRole as Role, ElementQuery};
use slint::ComponentHandle;
use snipdeck_ui::testing::Harness;
use snipdeck_ui::{PickerScope, PickerWindow, SystemLook};

#[path = "support/picker_fixture.rs"]
mod fixture;
#[path = "support/panel_fixture.rs"]
mod panel;

struct English;
impl Drop for English {
    fn drop(&mut self) {
        let _ = slint::select_bundled_translation("");
    }
}

#[test]
fn i7_every_scope_chip_is_inside_the_window() {
    let _e = English;
    let _ = Harness::new(PickerWindow::new, 100, 100);
    let mut out = Vec::new();
    let mut seen = 0;
    for lang in ["", "de", "es", "fr", "ja", "pt-BR", "zh-Hans"] {
        slint::select_bundled_translation(lang).unwrap();
        for scale in [1.0_f32, 1.5, 2.25] {
            let h = Harness::new(PickerWindow::new, 560, 1400);
            h.component.global::<SystemLook<'_>>().set_text_scale(scale);
            fixture::populate(&h.component);
            let _ = h.render_settled();
            // The host opens the window this wide (snipdeck-app/src/picker_binding.rs).
            let width = h.component.get_fit_width();
            h.component
                .window()
                .set_size(slint::LogicalSize::new(width, 1400.0));
            // Not `render_settled`: at 560 the size does not change, and there is nothing new to draw.
            h.settle();
            for e in ElementQuery::from_root(&h.component)
                .match_descendants()
                .find_all()
            {
                if matches!(e.accessible_role(), Some(Role::Button | Role::Text))
                    && e.size().width > 0.5
                {
                    seen += 1;
                    let right = e.absolute_position().x + e.size().width;
                    if right > width + 0.5 {
                        out.push(format!(
                            "[{lang}] {scale}: {:?} ends at {right:.0}",
                            e.accessible_label().unwrap_or_default()
                        ));
                    }
                }
            }
        }
    }
    let mut once = Vec::new();
    for line in out {
        if !once.contains(&line) {
            once.push(line);
        }
    }
    let out = once.join("\n");
    assert!(seen > 100, "control: {seen}");
    assert!(out.is_empty(), "I7 past the window:\n{out}");
}

#[test]
fn i7_the_list_scope_does_not_speak_of_pinned_items() {
    let h = Harness::new(PickerWindow::new, 560, 800);
    fixture::set_rows(&h.component, Vec::new());
    h.component.set_query("zz".into());
    h.component.set_scope(PickerScope::List);
    let _ = h.render_settled();
    let said: Vec<String> = ElementQuery::from_root(&h.component)
        .match_descendants()
        .find_all()
        .into_iter()
        .filter_map(|e| e.accessible_label())
        .map(|l| l.to_string())
        .filter(|l| l.contains("matches"))
        .collect();
    assert!(!said.is_empty(), "control: a sentence is shown");
    assert!(
        !said.iter().any(|l| l.contains("pinned")),
        "I7 the scope is This list and the Picker says {said:?}"
    );
}

#[test]
fn i7_the_paste_stack_place_fits_its_mark() {
    use i_slint_backend_testing::ElementHandle;
    let mut wide = Vec::new();
    for scale in [1.0_f32, 2.25] {
        for place in [3, 12] {
            let h = Harness::new(snipdeck_ui::PanelWindow::new, 420, 700);
            h.component.global::<SystemLook<'_>>().set_text_scale(scale);
            let mut rows = panel::sample_rows();
            rows.truncate(1);
            rows[0].stack_position = place;
            panel::populate(&h.component);
            panel::set_rows(&h.component, rows);
            let _ = h.render_settled();
            let mark = ElementHandle::find_by_element_id(&h.component, "ItemCard::stack-mark-row")
                .next()
                .expect("control: the mark is drawn");
            let need: f32 = mark
                .query_descendants()
                .match_inherits("Text")
                .find_all()
                .iter()
                .map(|t| t.absolute_position().x + t.size().width)
                .fold(0.0, f32::max);
            let end = mark.absolute_position().x + mark.size().width;
            if need > end + 0.5 {
                wide.push(format!(
                    "{scale}: place {place} ends {:.0} px past the mark",
                    need - end
                ));
            }
        }
    }
    assert!(wide.is_empty(), "I7 {wide:?}");
}
