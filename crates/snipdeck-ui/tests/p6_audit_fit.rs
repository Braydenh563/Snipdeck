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
    ChoiceEntry, MainWindow, OnboardingWindow, PanelWindow, SettingsPage, SystemLook, TagManager,
    ToastKind,
    testing::{Harness, assert_golden},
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
    // At the window's own smallest width, which is narrower than it opens.
    for (code, scale) in LANGUAGES
        .iter()
        .flat_map(|code| [1.0, 1.25, 1.5, 2.25].map(|scale| (*code, scale)))
    {
        let h = tags(440, 700, scale);
        language(code);
        let min_width = h.component.get_min_window_width().ceil();
        drop(h);
        let h = tags(min_width as u32, 900, scale);
        language(code);
        h.settle();
        let field = by_id(&h.component, "TagManager::new-field");
        let field = field.first().expect("the New tag field");
        if field.size().width < 100.0 * scale {
            bad.push(format!("{code} {scale}: field {}", field.size().width));
        }
        for b in buttons(&h.component) {
            if right(&b) > min_width + 0.5 {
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
fn tab_keeps_every_nest_place_inside_its_list_in_a_short_tags_window() {
    let names: Vec<SharedString> = (0..8).map(|i| format!("place {i}").into()).collect();
    for list in ["TagManager::nest-list", "TagManager::under-list"] {
        let h = tags(604, 520, 2.25);
        if list == "TagManager::nest-list" {
            h.component
                .set_nest_labels(ModelRc::new(VecModel::from(names.clone())));
            h.component
                .set_nest_targets(ModelRc::new(VecModel::from((0..8).collect::<Vec<i32>>())));
            h.component.set_nest_index(0);
        } else {
            h.component
                .set_paths(ModelRc::new(VecModel::from(names.clone())));
            h.component.set_options_open(true);
        }
        h.settle();
        let w = h.component.window();
        let mut seen = false;
        for _ in 0..24 {
            press(w, &key(Key::Tab));
            h.settle();
            let view = by_id(&h.component, list);
            let view = view.first().expect("the list");
            seen |= buttons(&h.component).iter().any(|b| {
                b.accessible_label().as_deref() == Some("place 7")
                    // With its focus ring, drawn 4px outside it.
                    && b.absolute_position().y - 4.0 >= view.absolute_position().y - 0.5
                    && bottom(b) + 4.0 <= bottom(view) + 0.5
            });
        }
        assert!(
            seen,
            "{list}: Tab never showed the last place inside the list"
        );
    }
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

/// Four choices that do not fit side by side become a drop-down instead of cut-off words.
#[test]
fn a_choice_too_long_for_its_row_becomes_a_drop_down() {
    for (code, scale, name, dropped) in [
        ("", 1.0, "Open a docked Panel by", false),
        ("", 2.25, "Open a docked Panel by", false),
        ("de", 2.25, "Angedocktes Panel öffnen durch", true),
    ] {
        let h = Harness::new(SettingsPage::new, 765, 16_000);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        editor::settings(&h.component);
        language(code);
        h.settle();
        let boxes = ElementQuery::from_root(&h.component)
            .match_accessible_role(AccessibleRole::Combobox)
            .find_all()
            .into_iter()
            .filter(|e| e.accessible_label().as_deref() == Some(name))
            .count();
        assert_eq!(boxes > 0, dropped, "{code:?} {scale}");
    }
    language("");
}

#[test]
fn a_toast_with_two_buttons_keeps_its_message_readable() {
    let message = "Deine Zwischenablage wurde nicht geändert, weil das Ziel geschlossen ist";
    let mut bad = Vec::new();
    let mut check = |at: &str,
                     texts: Vec<ElementHandle>,
                     buttons: Vec<ElementHandle>,
                     scale: f32,
                     window: f32| {
        let width = texts.first().map_or(0.0, |t| t.size().width);
        // A narrow Panel gives what it has beside the ×.
        if width < f32::min(130.0 * scale, 180.0) {
            bad.push(format!("{at}: the message is {width} wide"));
        }
        let text = texts.first();
        for b in buttons {
            if text.is_some_and(|t| {
                let (tp, bp) = (t.absolute_position(), b.absolute_position());
                right(t) > bp.x + 0.5
                    && right(&b) > tp.x + 0.5
                    && bottom(t) > bp.y + 0.5
                    && bottom(&b) > tp.y + 0.5
            }) {
                bad.push(format!(
                    "{at}: {:?} covers the message",
                    b.accessible_label()
                ));
            }
            if right(&b) > window + 0.5 || b.absolute_position().x < -0.5 {
                bad.push(format!(
                    "{at}: {:?} is outside the window",
                    b.accessible_label()
                ));
            }
        }
    };
    for scale in [1.0, 2.25] {
        let h = Harness::new(PanelWindow::new, 260, 700);
        language("de");
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        h.settle();
        h.component.set_toast_text(message.into());
        h.component.set_toast_undo_label("Rückgängig".into());
        h.component.set_toast_edit_label("Bearbeiten".into());
        h.settle();
        check(
            &format!("panel {scale}"),
            by_id(&h.component, "Toast::message"),
            buttons(&h.component)
                .into_iter()
                .filter(|b| {
                    matches!(
                        b.accessible_label().as_deref(),
                        Some("Rückgängig" | "Bearbeiten")
                    )
                })
                .collect(),
            scale,
            260.0,
        );
    }
    let h = Harness::new(MainWindow::new, 1100, 700);
    main_fx::populate(&h.component);
    language("de");
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    h.component.set_toast_text(message.into());
    h.component.set_toast_undo_label("Rückgängig".into());
    h.component.set_toast_edit_label("Bearbeiten".into());
    h.settle();
    check(
        "main 2.25",
        by_id(&h.component, "Toast::message"),
        buttons(&h.component)
            .into_iter()
            .filter(|b| {
                matches!(
                    b.accessible_label().as_deref(),
                    Some("Rückgängig" | "Bearbeiten")
                )
            })
            .collect(),
        2.25,
        1100.0,
    );
    language("");
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn a_short_toast_with_room_keeps_its_buttons_beside_the_message() {
    let mut bad = Vec::new();
    // Sizes whose icon width is not a whole binary fraction, where rounding once tipped the buttons under.
    for scale in [1.06, 1.07, 1.15, 1.23, 1.31, 1.4] {
        let h = Harness::new(MainWindow::new, 1100, 700);
        main_fx::populate(&h.component);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        h.component.set_toast_kind(ToastKind::Success);
        h.component.set_toast_text("Added".into());
        h.component.set_toast_undo_label("Undo".into());
        h.component.set_toast_edit_label("Edit".into());
        h.settle();
        let message = by_id(&h.component, "Toast::message");
        let message = message.first().expect("the message");
        let (top, end) = (message.absolute_position().y, bottom(message));
        let own: Vec<_> = buttons(&h.component)
            .into_iter()
            .filter(|b| {
                matches!(b.accessible_label().as_deref(), Some("Undo" | "Edit"))
                    && b.absolute_position().y > 500.0
            })
            .collect();
        assert_eq!(own.len(), 2, "{scale}: the toast's two buttons");
        for b in own {
            let middle = b.absolute_position().y + b.size().height / 2.0;
            if middle < top || middle > end {
                bad.push(format!(
                    "{scale}: {:?} at {middle}, the message {top}..{end}",
                    b.accessible_label()
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// The third tour step in the smallest window the hub asked about: the footer is clear of the cards scrolled under it.
#[test]
fn tour_step_three_in_a_small_window() {
    for lang in ["de", "es", "fr"] {
        let h = Harness::new(OnboardingWindow::new, 420, 238);
        language(lang);
        editor::onboarding(&h.component, 2);
        assert_golden(&format!("onboarding-tour3-min-{lang}"), &h.render_settled());
    }
    language("");
}

#[test]
fn page_down_reads_the_welcome_step_to_its_end() {
    let h = Harness::new(OnboardingWindow::new, 760, 672);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    editor::onboarding(&h.component, 0);
    h.settle();
    let why = || {
        let found = ElementQuery::from_root(&h.component)
            .match_descendants()
            .find_all()
            .into_iter()
            .find(|e| {
                e.accessible_label()
                    .is_some_and(|l| l == "Bring your items")
            });
        let view = by_id(&h.component, "OnboardingWindow::steps-scroll");
        let view = view.first().expect("view");
        found.is_some_and(|e| bottom(&e) <= bottom(view) + 0.5)
    };
    assert!(!why(), "the step's last part starts below the fold");
    for _ in 0..8 {
        press(h.component.window(), &key(Key::PageDown));
        h.settle();
    }
    assert!(why(), "Page Down never brought the step's end in");

    // The next step starts at its top, not where this one was left.
    let labels = |c: &OnboardingWindow| {
        ElementQuery::from_root(c)
            .match_descendants()
            .find_all()
            .into_iter()
            .filter_map(|e| Some((e.accessible_label()?.to_string(), e.absolute_position().y)))
            .collect::<Vec<_>>()
    };
    editor::onboarding(&h.component, 1);
    h.settle();
    let fresh = Harness::new(OnboardingWindow::new, 760, 672);
    fresh
        .component
        .global::<SystemLook<'_>>()
        .set_text_scale(2.25);
    editor::onboarding(&fresh.component, 1);
    fresh.settle();
    assert_eq!(
        labels(&h.component),
        labels(&fresh.component),
        "step 2 after paging step 1"
    );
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
        // The explanation is under the choice, so the choice has to say it too.
        let said = question
            .first()
            .and_then(ElementHandle::accessible_description)
            .unwrap_or_default();
        if said.len() < 40 {
            bad.push(format!("{code}: the question is described as {said:?}"));
        }
        if bottom(q) + 4.0 > bottom(view) {
            bad.push(format!("{code}: ends {} in {}", bottom(q), bottom(view)));
        }
    }
    language("");
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn a_long_toast_is_not_squeezed_beside_its_buttons() {
    let mut bad = Vec::new();
    for width in (320..=400).step_by(8) {
        for (undo, edit) in [("Undo", "Edit"), ("Rückgängig", "Bearbeiten")] {
            let h = Harness::new(PanelWindow::new, width, 520);
            h.component.set_toast_text(
                "The list was moved to another board and its items went with it".into(),
            );
            h.component.set_toast_undo_label(undo.into());
            h.component.set_toast_edit_label(edit.into());
            h.settle();
            let message = by_id(&h.component, "Toast::message");
            let w = message.first().expect("the message").size().width;
            // Ten text sizes: narrower, a sentence runs down the toast a word or two at a time.
            if w < 130.0 {
                bad.push(format!("{width}, {undo}: the message is {w} wide"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
