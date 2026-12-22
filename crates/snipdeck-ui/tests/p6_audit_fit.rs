//! UX audit of package 6: what did not fit at larger text sizes and in longer languages.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "pixel geometry of a test frame"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel, platform::Key};
use snipdeck_ui::{
    ChoiceEntry, MainWindow, OnboardingWindow, SettingsPage, SystemLook, TagManager,
    testing::Harness,
};

#[path = "support/mod.rs"]
mod support;
use support::{key, press};

#[path = "support/editor_fixture.rs"]
mod editor;
#[path = "support/main_fixture.rs"]
mod main_fx;

const LANGUAGES: [&str; 7] = ["", "de", "es", "fr", "ja", "pt-BR", "zh-Hans"];

fn language(code: &str) {
    let selected = slint::select_bundled_translation(code);
    assert!(code.is_empty() || selected.is_ok(), "{code} is bundled");
}

fn by_id<C: ComponentHandle + 'static>(c: &C, id: &str) -> Vec<ElementHandle> {
    ElementQuery::from_root(c).match_id(id).find_all()
}

fn buttons<C: ComponentHandle + 'static>(c: &C) -> Vec<ElementHandle> {
    ElementQuery::from_root(c)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .filter(|e| e.size().width > 0.0)
        .collect()
}

fn right(e: &ElementHandle) -> f32 {
    e.absolute_position().x + e.size().width
}

fn bottom(e: &ElementHandle) -> f32 {
    e.absolute_position().y + e.size().height
}

fn tags(width: u32, height: u32, scale: f32) -> Harness<TagManager> {
    let h = Harness::new(TagManager::new, width, height);
    h.component.global::<SystemLook<'_>>().set_text_scale(scale);
    h.component
        .set_tags(ModelRc::new(VecModel::from(vec![ChoiceEntry {
            label: "billing".into(),
            ..ChoiceEntry::default()
        }])));
    h.settle();
    h
}

#[test]
fn the_new_tag_field_and_its_buttons_fit_in_longer_languages() {
    let mut bad = Vec::new();
    for (code, scale) in [("fr", 1.25), ("de", 1.5), ("de", 2.25), ("fr", 2.25)] {
        let h = tags(440, 700, scale);
        language(code);
        let width = (h.component.get_min_window_width().ceil() as u32).max(440);
        drop(h);
        let h = tags(width, 900, scale);
        language(code);
        h.settle();
        let field = by_id(&h.component, "TagManager::new-field");
        let field = field.first().expect("the New tag field");
        if field.size().width < 100.0 * scale {
            bad.push(format!("{code} {scale}: field {}", field.size().width));
        }
        for b in buttons(&h.component) {
            if right(&b) > width as f32 + 0.5 {
                bad.push(format!(
                    "{code} {scale}: {:?} ends at {}",
                    b.accessible_label(),
                    right(&b)
                ));
            }
        }
    }
    language("");
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn tab_keeps_every_nest_place_inside_a_short_tags_window() {
    let h = tags(604, 520, 2.25);
    let names: Vec<SharedString> = (0..8).map(|i| format!("place {i}").into()).collect();
    h.component
        .set_nest_labels(ModelRc::new(VecModel::from(names)));
    h.component
        .set_nest_targets(ModelRc::new(VecModel::from((0..8).collect::<Vec<i32>>())));
    h.component.set_nest_index(0);
    h.settle();
    let w = h.component.window();
    for _ in 0..8 {
        press(w, &key(Key::Tab));
        h.settle();
    }
    let last = buttons(&h.component)
        .into_iter()
        .find(|b| b.accessible_label().as_deref() == Some("place 7"))
        .expect("the last place");
    assert!(
        bottom(&last) <= 520.0 && last.absolute_position().y >= 0.0,
        "{}..{}",
        last.absolute_position().y,
        bottom(&last)
    );
}

#[test]
fn a_dialog_grows_with_the_text_size() {
    let h = Harness::new(MainWindow::new, 1100, 700);
    main_fx::populate(&h.component);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    h.component.invoke_ask_empty_trash();
    h.settle();
    let widths: Vec<f32> = by_id(&h.component, "Dialog::card")
        .iter()
        .map(|c| c.size().width)
        .filter(|w| *w > 0.0)
        .collect();
    assert!(
        widths.iter().all(|w| *w >= 800.0) && !widths.is_empty(),
        "{widths:?}"
    );
}

#[test]
fn settings_choices_stay_inside_a_narrow_window_at_225_percent() {
    let size = 765;
    let h = Harness::new(SettingsPage::new, size, 16_000);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    editor::settings(&h.component);
    h.settle();
    // The two choices with a set width, by name.
    for name in ["Search field", "Open a docked Panel by"] {
        let found: Vec<f32> = ElementQuery::from_root(&h.component)
            .match_descendants()
            .find_all()
            .into_iter()
            .filter(|e| e.accessible_label().as_deref() == Some(name) && e.size().width > 0.0)
            .map(|e| right(&e))
            .collect();
        assert!(
            !found.is_empty() && found.iter().all(|r| *r <= 765.5),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn the_recent_question_is_on_screen_at_225_percent_in_every_language() {
    let mut bad = Vec::new();
    for code in LANGUAGES {
        let h = Harness::new(OnboardingWindow::new, 760, 672);
        h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
        editor::onboarding(&h.component, 0);
        language(code);
        h.settle();
        let view = by_id(&h.component, "OnboardingWindow::steps-scroll");
        let question = by_id(&h.component, "OnboardingWindow::keep-recent");
        let (view, q) = (
            view.first().expect("view"),
            question.first().expect("question"),
        );
        if bottom(q) + 4.0 > bottom(view) {
            bad.push(format!("{code}: ends {} in {}", bottom(q), bottom(view)));
        }
    }
    language("");
    assert!(bad.is_empty(), "{bad:?}");
}
